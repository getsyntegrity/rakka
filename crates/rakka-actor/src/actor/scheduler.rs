// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Scheduler.scala, actor/src/main/scala/org/apache/pekko/actor/LightArrayRevolverScheduler.scala and actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala (Apache-2.0).
//! `system.scheduler`: scheduling of messages, once, with a fixed delay or at a fixed rate, on the revolving wheel driven by
//! one thread per actor system. Not here yet: tasks that are not messages (`Runnable`, `SchedulerTask`, `TaskRunOnClose`), a
//! pluggable implementation and the replacement of a failed timer thread.
//!
//! Q-SCH-1 (a): the timer thread takes its time from the system's `Clock` (`NanoClock` in production) and waits through a
//! `Waiter` ([`TimerHooks`]). Both seams are internal: replacing the scheduler from outside the crate is AC-SCH-010.

use std::any::Any;
use std::error::Error;
use std::fmt;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::drop_guarded;
use crate::actor::errors::{ActorError, ErrorClass};
use crate::actor::failure::Failure;
use crate::actor::props::AnyMessage;
use crate::actor::system::Promise;
use crate::actor::timer_wheel::{Entry, TimerTask, Wheel, round_up};
use crate::dispatch::dispatcher::Dispatcher;
use crate::event::{Activity, ErrorEvent, EventStream};
use crate::util::clock::Clock;

/// `pekko.scheduler.tick-duration` (10 ms) and `ticks-per-wheel` (512), the `reference.conf` defaults.
const TICK_NANOS: i64 = 10_000_000;
const TICKS_PER_WHEEL: usize = 512;

/// `waitNanos`: how the timer thread waits for its next tick.
pub(crate) trait Waiter: Send + Sync {
    /// Returns after `nanos`: [`Scheduler::close`] does not cut it short (Q-SCH-12 (a)).
    fn wait_nanos(&self, nanos: i64);
}

/// The `Waiter` of production: `Thread.sleep`, which no unpark ends early.
pub(crate) struct ParkWaiter;

impl Waiter for ParkWaiter {
    fn wait_nanos(&self, nanos: i64) {
        thread::sleep(Duration::from_nanos(u64::try_from(nanos).unwrap_or(0)));
    }
}

/// What `LightArrayRevolverScheduler` lets a subclass replace (`clock`, `waitNanos`, `startTick`), and `ticks-per-wheel`.
pub(crate) struct TimerHooks {
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) waiter: Arc<dyn Waiter>,
    pub(crate) start_tick: i32,
    pub(crate) ticks_per_wheel: usize,
    /// `TickDuration`, in nanoseconds.
    pub(crate) tick_nanos: i64,
    /// `getShutdownTimeout`: how long `close()` waits for the timer thread.
    pub(crate) shutdown_timeout: Duration,
}

impl TimerHooks {
    /// The defaults of the wheel around the given time.
    pub(crate) fn new(clock: Arc<dyn Clock>, waiter: Arc<dyn Waiter>) -> TimerHooks {
        TimerHooks {
            clock,
            waiter,
            start_tick: 0,
            ticks_per_wheel: TICKS_PER_WHEEL,
            tick_nanos: TICK_NANOS,
            shutdown_timeout: Duration::from_secs(5),
        }
    }
}

/// `receiver ! message`, still to be done.
struct Delivery {
    target: ActorRef,
    message: AnyMessage,
    sender: Option<ActorRef>,
    /// Set when the send is repeated.
    repeat: Option<Arc<Repetition>>,
}

impl Delivery {
    fn new<M: Any + Send + Sync>(
        target: &ActorRef,
        message: M,
        sender: Option<&ActorRef>,
        repeat: Option<Arc<Repetition>>,
    ) -> Delivery {
        Delivery {
            target: target.clone(),
            message: Arc::new(message),
            sender: sender.cloned(),
            repeat,
        }
    }
}

/// What the wheel holds: a send, or a task of the system that runs on the timer thread.
enum Job {
    Send(Delivery),
    #[cfg_attr(not(test), expect(dead_code, reason = "shutdownAction of S-B1"))]
    Run(InternalTask),
}

/// A `Runnable` scheduled by the system itself on the inline `ExecutionContext` of `scheduleShutdownAction`.
pub(crate) struct InternalTask {
    /// `Break(cause)` is what ends the closing of the scheduler (Q-SCH-15): the tasks after it do not run and the termination fails with `cause`.
    pub(crate) run: Box<dyn FnOnce() -> ControlFlow<Failure> + Send>,
    /// `ec.reportFailure`: where a panic of `run`, or its `Break` when it runs on time, goes.
    pub(crate) report_failure: Box<dyn FnOnce(Failure) + Send>,
    /// `Scheduler.TaskRunOnClose`: run by `close()` when still pending.
    pub(crate) on_close: bool,
}

/// When the send after the one just made is due.
enum Pace {
    /// `scheduleWithFixedDelay`: the same wait, in ticks, after every send.
    FixedDelay { ticks: i32 },
    /// `scheduleAtFixedRate`: one send every interval counted from when the first was due, making up for what was late.
    FixedRate {
        interval_nanos: i64,
        tick_nanos: i64,
        /// The clock reading at which the latest send was due.
        due: AtomicI64,
        clock: Arc<dyn Clock>,
    },
}

impl Pace {
    /// The ticks to wait, asked once after each send.
    fn ticks_to_next_send(&self) -> i32 {
        match self {
            Pace::FixedDelay { ticks } => *ticks,
            Pace::FixedRate {
                interval_nanos,
                tick_nanos,
                due,
                clock,
            } => {
                // `clock() - getAndAdd(delay)`, wrapping like the `Long`s of Pekko
                let was_due = due.fetch_add(*interval_nanos, Ordering::SeqCst);
                let drift = clock.current_time().wrapping_sub(was_due);
                // not rounded up to the tick: less than a tick is zero ticks, sent when the timer next looks at its queue
                let wait = interval_nanos.wrapping_sub(drift).max(1);
                i32::try_from(wait / tick_nanos).unwrap_or(i32::MAX)
            }
        }
    }
}

/// The `AtomicCancellable` of a repeated send.
struct Repetition {
    queue: Arc<Mutex<Queue>>,
    pace: Pace,
    /// `None` once cancelled. Otherwise the send that waits for its tick, if there is one: a weak reference, so that what
    /// the wheel discards when the scheduler closes is dropped even while a handle is alive.
    waiting: Mutex<Option<Weak<TimerTask<Job>>>>,
}

impl Repetition {
    /// `swap(schedule(...))`: unless it was cancelled or the scheduler closed, `delivery` waits for the next send.
    fn schedule_next(&self, delivery: Delivery) {
        let task = TimerTask::new(Job::Send(delivery));
        let mut waiting = self.waiting.lock().unwrap();
        if waiting.is_none() {
            drop(waiting);
            drop_guarded(task);
            return;
        }
        *waiting = Some(Arc::downgrade(&task));
        drop(waiting);
        let entry = Entry {
            ticks: self.pace.ticks_to_next_send(),
            task,
        };
        let mut queue = self.queue.lock().unwrap();
        if queue.closed {
            drop(queue);
            drop_guarded(entry);
        } else {
            queue.new.push(entry);
        }
    }

    /// True for the first call, also when the repetition had already ended by itself.
    fn cancel(&self) -> bool {
        let waiting = self.waiting.lock().unwrap().take();
        let Some(waiting) = waiting else {
            return false;
        };
        // the message is dropped here, with no lock held
        drop_guarded(waiting.upgrade().and_then(|task| task.cancel()));
        true
    }
}

/// `ec.execute(task)`: the send happens on the default dispatcher, so a mailbox that blocks its sender does not stop the timer.
/// A dispatcher that has shut down refuses, and the message is dropped. An internal task runs here, on the timer thread, and
/// a panic goes to its `report_failure` (`LightArrayRevolverScheduler.scala:403-411`).
fn execute(dispatcher: &Dispatcher, job: Job) {
    let delivery = match job {
        Job::Send(delivery) => delivery,
        Job::Run(task) => {
            match catch_unwind(AssertUnwindSafe(task.run)) {
                Ok(ControlFlow::Continue(())) => {}
                Ok(ControlFlow::Break(cause)) => (task.report_failure)(cause),
                Err(panic) => (task.report_failure)(Failure::panicked(panic)),
            }
            return;
        }
    };
    let send = Box::new(move || {
        let Some(repeat) = delivery.repeat.clone() else {
            return delivery.target.tell_any(delivery.message, delivery.sender);
        };
        let (message, sender) = (delivery.message.clone(), delivery.sender.clone());
        delivery.target.tell_any(message, sender);
        // `receiver.isTerminated` ends the repetition, after the send; so does a send that panics
        if delivery.target.is_terminated() {
            drop_guarded(delivery);
        } else {
            repeat.schedule_next(delivery);
        }
    });
    // a refused task is dropped inside `run`, and with it a message whose `Drop` may panic
    drop_guarded(catch_unwind(AssertUnwindSafe(|| dispatcher.run(send))));
}

/// `Cancellable` of a scheduled message. Dropping it does not cancel; clones share the task.
#[derive(Clone)]
pub struct Cancellable(Handle);

#[derive(Clone)]
enum Handle {
    /// Sent at once: `NotCancellable`.
    Sent,
    /// No task at all: [`Cancellable::ALREADY_CANCELLED`].
    AlreadyCancelled,
    Once(Arc<TimerTask<Job>>),
    Repeated(Arc<Repetition>),
}

impl Cancellable {
    /// `Cancellable.alreadyCancelled`: it stands for no task, is cancelled and its `cancel` never succeeds.
    pub const ALREADY_CANCELLED: Cancellable = Cancellable(Handle::AlreadyCancelled);

    /// True only for the call that cancelled. For a message scheduled once: false once cancelled, once sent and for a delay
    /// of zero. For a repeated message: true for the first call, even when the repetition had already ended by itself or a
    /// send is under way (which still happens).
    pub fn cancel(&self) -> bool {
        match &self.0 {
            Handle::Sent | Handle::AlreadyCancelled => false,
            // the message is dropped here, with no lock held
            Handle::Once(task) => task.cancel().is_some(),
            Handle::Repeated(repetition) => repetition.cancel(),
        }
    }

    /// True only after a successful [`Cancellable::cancel`], and for [`Cancellable::ALREADY_CANCELLED`].
    pub fn is_cancelled(&self) -> bool {
        match &self.0 {
            Handle::Sent => false,
            Handle::AlreadyCancelled => true,
            Handle::Once(task) => task.is_cancelled(),
            Handle::Repeated(repetition) => repetition.waiting.lock().unwrap().is_none(),
        }
    }
}

impl fmt::Debug for Cancellable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cancellable(is_cancelled: {})", self.is_cancelled())
    }
}

#[derive(Default)]
struct Queue {
    /// Tasks the timer thread has not placed in the wheel yet.
    new: Vec<Entry<Job>>,
    closed: bool,
}

/// `Scheduler`: reached through `ActorSystem::scheduler`.
pub struct Scheduler {
    queue: Arc<Mutex<Queue>>,
    dispatcher: Arc<Dispatcher>,
    clock: Arc<dyn Clock>,
    /// `TickDuration`, in nanoseconds.
    tick_nanos: i64,
    /// Its `clearAll`: what was pending when it stopped.
    thread: Mutex<Option<JoinHandle<Pending>>>,
    /// The `stopped` promise: completed once the timer thread is done.
    stopped: Arc<Promise<()>>,
    /// `getShutdownTimeout`.
    shutdown_timeout: Duration,
    /// The system's `log`, where a failure on close goes.
    events: Arc<EventStream>,
    /// `ActorSystemImpl(<name>)`, the source of the system's `log`.
    log_source: String,
}

impl Scheduler {
    pub(crate) fn start(
        system_name: &str,
        dispatcher: Arc<Dispatcher>,
        events: Arc<EventStream>,
        hooks: TimerHooks,
    ) -> Scheduler {
        let queue = Arc::new(Mutex::new(Queue::default()));
        let (timer_queue, timer_dispatcher) = (queue.clone(), dispatcher.clone());
        let (clock, tick_nanos) = (hooks.clock.clone(), hooks.tick_nanos);
        let shutdown_timeout = hooks.shutdown_timeout;
        let stopped = Promise::new();
        let log_source = format!("{SYSTEM_CLASS}({system_name})");
        let (done, log, source) = (stopped.clone(), events.clone(), log_source.clone());
        let mut wheel = Wheel::new(
            hooks.clock.current_time(),
            hooks.tick_nanos,
            hooks.ticks_per_wheel,
            hooks.start_tick,
        );
        let thread = thread::Builder::new()
            .name(format!("{system_name}-scheduler-1"))
            .spawn(move || {
                let ran = catch_unwind(AssertUnwindSafe(|| {
                    run_timer(&mut wheel, &timer_queue, &timer_dispatcher, &hooks)
                }));
                if let Err(panic) = ran {
                    let cause = Failure::panicked(panic);
                    let published = catch_unwind(AssertUnwindSafe(|| {
                        publish_timer_failure(&log, source, cause)
                    }));
                    // `log.error` has no `try` (`LightArrayRevolverScheduler.scala:310-311`): what leaves it skips `stopped`
                    if let Err(escaped) = published {
                        drop_guarded(escaped);
                        release(&mut wheel);
                        return Pending(Vec::new());
                    }
                    // shortcut: Pekko starts another thread here, S-C2-B
                    if !timer_queue.lock().unwrap().closed {
                        release(&mut wheel);
                        done.complete(());
                        return Pending(Vec::new());
                    }
                }
                // `clearAll`: the wheel, then the queue, not what is set aside; `close()` decides what runs
                let new = std::mem::take(&mut timer_queue.lock().unwrap().new);
                let pending = wheel.clear().into_iter().chain(new).collect();
                release(&mut wheel);
                done.complete(());
                Pending(pending)
            })
            .expect("spawn scheduler thread");
        Scheduler {
            queue,
            dispatcher,
            clock,
            tick_nanos,
            thread: Mutex::new(Some(thread)),
            stopped,
            shutdown_timeout,
            events,
            log_source,
        }
    }

    /// `maxFrequency`: the most sends per second the wheel can make, one per tick (`1.second / TickDuration`).
    pub fn max_frequency(&self) -> f64 {
        1_000_000_000.0 / self.tick_nanos as f64
    }

    /// `scheduleOnce(delay, receiver, message)`: `target ! message` once, after `delay` rounded up to the next tick (`tick-duration`),
    /// never earlier. A zero delay sends at once. Fails with `IllegalStateException` once the system has terminated, and
    /// with `IllegalArgumentException` for a delay of more than `Int.MaxValue` ticks.
    pub fn schedule_once<M: Any + Send + Sync>(
        &self,
        delay: Duration,
        target: &ActorRef,
        message: M,
        sender: Option<&ActorRef>,
    ) -> Result<Cancellable, ActorError> {
        let delivery = Delivery::new(target, message, sender, None);
        let delay_nanos = rounded_nanos(delay, self.tick_nanos);
        let task = self.enqueue(delay_nanos, Job::Send(delivery))?;
        Ok(Cancellable(task.map_or(Handle::Sent, Handle::Once)))
    }

    /// `schedule(delay, runnable)(inlineEC)` of the system: `task` runs on the timer thread once `delay_nanos` (rounded up
    /// to the tick) has passed, or at once on the caller, its panic not caught, for a delay of zero or less.
    #[cfg_attr(not(test), expect(dead_code, reason = "shutdownAction of S-B1"))]
    pub(crate) fn schedule_task(
        &self,
        delay_nanos: i64,
        task: InternalTask,
    ) -> Result<Cancellable, ActorError> {
        let delay_nanos = round_up(delay_nanos, self.tick_nanos);
        let task = self.enqueue(delay_nanos, Job::Run(task))?;
        Ok(Cancellable(task.map_or(Handle::Sent, Handle::Once)))
    }

    #[cfg(test)]
    pub(crate) fn queue_lock_is_free(&self) -> bool {
        self.queue.try_lock().is_ok()
    }

    /// `scheduleWithFixedDelay(initialDelay, delay, receiver, message)`: `target ! message` after `initial_delay`, then again
    /// `delay` after each send, both rounded up to the tick; delays that pile up are not made up for. A zero initial delay
    /// sends at once. It ends when cancelled, when the system of this scheduler terminates, when the target is found
    /// terminated after a send (that message is a dead letter) or when a send panics.
    ///
    /// Fails with `IllegalArgumentException` for a `delay` of zero or more than `Int.MaxValue` ticks, and then as
    /// [`Scheduler::schedule_once`] does for `initial_delay`.
    pub fn schedule_with_fixed_delay<M: Any + Send + Sync>(
        &self,
        initial_delay: Duration,
        delay: Duration,
        target: &ActorRef,
        message: M,
        sender: Option<&ActorRef>,
    ) -> Result<Cancellable, ActorError> {
        let ticks = period_ticks(delay, self.tick_nanos)?;
        let delivery = Delivery::new(target, message, sender, None);
        self.repeat(Pace::FixedDelay { ticks }, initial_delay, delivery)
    }

    /// `scheduleAtFixedRate(initialDelay, interval, receiver, message)`: `target ! message` after `initial_delay`, then once
    /// every `interval` counted from when the first send was due, so that sends that were late are made up for, in a burst
    /// when the timer overslept. It ends, and fails, as [`Scheduler::schedule_with_fixed_delay`] does.
    pub fn schedule_at_fixed_rate<M: Any + Send + Sync>(
        &self,
        initial_delay: Duration,
        interval: Duration,
        target: &ActorRef,
        message: M,
        sender: Option<&ActorRef>,
    ) -> Result<Cancellable, ActorError> {
        period_ticks(interval, self.tick_nanos)?;
        // both fit: the interval has at most `Int.MaxValue` ticks, and an initial delay too far is refused below
        let nanos = |delay: Duration| i64::try_from(delay.as_nanos()).unwrap_or(i64::MAX);
        let first_due = self.clock.current_time().wrapping_add(nanos(initial_delay));
        let pace = Pace::FixedRate {
            interval_nanos: nanos(interval),
            tick_nanos: self.tick_nanos,
            due: AtomicI64::new(first_due),
            clock: self.clock.clone(),
        };
        let delivery = Delivery::new(target, message, sender, None);
        self.repeat(pace, initial_delay, delivery)
    }

    fn repeat(
        &self,
        pace: Pace,
        initial_delay: Duration,
        mut delivery: Delivery,
    ) -> Result<Cancellable, ActorError> {
        let repetition = Arc::new(Repetition {
            queue: self.queue.clone(),
            pace,
            waiting: Mutex::new(Some(Weak::new())),
        });
        delivery.repeat = Some(repetition.clone());
        let delay_nanos = rounded_nanos(initial_delay, self.tick_nanos);
        self.enqueue(delay_nanos, Job::Send(delivery))?;
        Ok(Cancellable(Handle::Repeated(repetition)))
    }

    /// `schedule`: the task that waits for `delay_nanos` (already rounded), or `None` when it was done at once: a send handed
    /// to the dispatcher, an internal task run on the caller. A `job` that is refused is dropped after the lock of the queue
    /// is released (parameters outlive locals).
    fn enqueue(
        &self,
        delay_nanos: i64,
        job: Job,
    ) -> Result<Option<Arc<TimerTask<Job>>>, ActorError> {
        let mut queue = self.queue.lock().unwrap();
        if queue.closed {
            return Err(ActorError::new(
                ErrorClass::IllegalState,
                "cannot enqueue after timer shutdown",
            ));
        }
        if delay_nanos <= 0 {
            drop(queue);
            match job {
                job @ Job::Send(_) => execute(&self.dispatcher, job),
                // on the caller: a panic is not caught, and what the task breaks with is reported
                Job::Run(task) => {
                    if let ControlFlow::Break(cause) = (task.run)() {
                        (task.report_failure)(cause);
                    }
                }
            }
            return Ok(None);
        }
        let Ok(ticks) = i32::try_from(delay_nanos / self.tick_nanos) else {
            return Err(too_far(delay_nanos, self.tick_nanos));
        };
        let repeat = match &job {
            Job::Send(delivery) => delivery.repeat.clone(),
            Job::Run(_) => None,
        };
        let task = TimerTask::new(job);
        // before the timer thread can see the task, which would overwrite it with the next one
        if let Some(repeat) = repeat {
            *repeat.waiting.lock().unwrap() = Some(Arc::downgrade(&task));
        }
        queue.new.push(Entry {
            ticks,
            task: task.clone(),
        });
        Ok(Some(task))
    }

    /// `close()`: stops the timer thread, then runs on the caller, with no lock held, the pending run-on-close tasks of
    /// the wheel and of the queue, in that order; the rest is discarded, and a handle can still cancel it. A task that
    /// panics is logged and the next one runs; one that breaks ends the closing, runs none of the rest and is the error
    /// returned (Q-SCH-15). Only the first call does anything. Called before `whenTerminated` completes. Past
    /// `shutdown-timeout` it fails with [`CloseError::TimedOut`] and runs nothing.
    pub(crate) fn close(&self) -> Result<(), CloseError> {
        self.queue.lock().unwrap().closed = true;
        let Some(thread) = self.thread.lock().unwrap().take() else {
            return Ok(());
        };
        if self.stopped.wait(self.shutdown_timeout).is_none() {
            return Err(CloseError::TimedOut(self.shutdown_timeout));
        }
        let pending = match thread.join() {
            Ok(mut pending) => std::mem::take(&mut pending.0),
            Err(panic) => {
                drop_guarded(panic);
                Vec::new()
            }
        };
        let mut pending = pending.into_iter();
        while let Some(entry) = pending.next() {
            // Q-SCH-8 (a): claimed, not read, so a concurrent cancel either wins or is told false
            let claimed = entry
                .task
                .claim_if(|job| matches!(job, Job::Run(task) if task.on_close));
            drop_guarded(entry);
            let Some(Job::Run(task)) = claimed else {
                continue;
            };
            let cause = match catch_unwind(AssertUnwindSafe(task.run)) {
                Ok(ControlFlow::Continue(())) => continue,
                Ok(ControlFlow::Break(cause)) => {
                    pending.for_each(drop_guarded);
                    return Err(CloseError::Stopped(cause));
                }
                Err(panic) => Failure::panicked(panic),
            };
            tracing::error!(error = %cause, "exception while executing timer task");
            self.events.publish_error(ErrorEvent {
                cause: Some(cause),
                log_source: self.log_source.clone(),
                log_class: SYSTEM_CLASS.to_owned(),
                message: Some("exception while executing timer task".to_owned()),
                activity: Activity::Other,
            });
        }
        Ok(())
    }
}

/// What the timer left pending, released one guard each by whoever lets go of it last: a late timer, once `close()`
/// timed out.
struct Pending(Vec<Entry<Job>>);

impl Drop for Pending {
    fn drop(&mut self) {
        self.0.drain(..).for_each(drop_guarded);
    }
}

/// Releases everything the wheel still holds, one guard each: a wheel is never dropped with entries in it.
fn release(wheel: &mut Wheel<Job>) {
    drop(Pending(wheel.clear()));
    drop(Pending(wheel.take_set_aside()));
}

/// `log.error(t, "exception on LARS’ timer thread")` of the system's `log`.
fn publish_timer_failure(events: &EventStream, log_source: String, cause: Failure) {
    events.publish_error(ErrorEvent {
        cause: Some(cause),
        log_source,
        log_class: SYSTEM_CLASS.to_owned(),
        message: Some("exception on LARS\u{2019} timer thread".to_owned()),
        activity: Activity::Other,
    });
}

/// Why `close()` did not finish its work.
#[derive(Debug, Clone)]
pub(crate) enum CloseError {
    /// `Await.result` past `shutdown-timeout`; nothing ran.
    TimedOut(Duration),
    /// A pending task asked to stop the closing (Q-SCH-15), with its reason. No task of the system breaks until S-B1, which is the producer.
    Stopped(Failure),
}

impl fmt::Display for CloseError {
    /// The timeout reads as Scala prints a `FiniteDuration`, in whole milliseconds.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut(timeout) => {
                let millis = timeout.as_millis();
                let plural = if millis == 1 { "" } else { "s" };
                write!(f, "Future timed out after [{millis} millisecond{plural}]")
            }
            Self::Stopped(_) => f.write_str("a task stopped the closing of the scheduler"),
        }
    }
}

/// For tests: two errors are the same when they read the same.
#[cfg(test)]
impl PartialEq for CloseError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::TimedOut(a), Self::TimedOut(b)) => a == b,
            (Self::Stopped(a), Self::Stopped(b)) => a.to_string() == b.to_string(),
            _ => false,
        }
    }
}

impl Error for CloseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Stopped(cause) => Some(cause.as_error()),
            Self::TimedOut(_) => None,
        }
    }
}

/// The class of the system's `log`.
const SYSTEM_CLASS: &str = "org.apache.pekko.actor.ActorSystemImpl";

/// `checkPeriod`, then `checkMaxDelay`: the ticks of a period rounded up.
fn period_ticks(period: Duration, tick_nanos: i64) -> Result<i32, ActorError> {
    if period.is_zero() {
        return Err(ActorError::new(
            ErrorClass::IllegalArgument,
            "Task scheduled with [0] seconds delay, which means creating an infinite loop. The expected delay must be greater than 0.",
        ));
    }
    let nanos = rounded_nanos(period, tick_nanos);
    i32::try_from(nanos / tick_nanos).map_err(|_| too_far(nanos, tick_nanos))
}

/// `roundUp` of a delay, saturated to the `Long` nanoseconds of Pekko.
fn rounded_nanos(delay: Duration, tick_nanos: i64) -> i64 {
    let delay_nanos = i64::try_from(delay.as_nanos()).unwrap_or(i64::MAX);
    round_up(delay_nanos, tick_nanos)
}

/// `checkMaxDelay`.
fn too_far(delay_nanos: i64, tick_nanos: i64) -> ActorError {
    const NANOS_PER_SECOND: i64 = 1_000_000_000;
    let seconds = delay_nanos / NANOS_PER_SECOND;
    let maximum = tick_nanos * i64::from(i32::MAX) / NANOS_PER_SECOND - 1;
    ActorError::new(
        ErrorClass::IllegalArgument,
        format!(
            "Task scheduled with [{seconds}] seconds delay, which is too far in future, maximum delay is [{maximum}] seconds"
        ),
    )
}

/// The timer thread (`nextTick`), until the scheduler closes.
fn run_timer(
    wheel: &mut Wheel<Job>,
    queue: &Mutex<Queue>,
    dispatcher: &Dispatcher,
    hooks: &TimerHooks,
) {
    let clock = &*hooks.clock;
    let run = |task: Arc<TimerTask<Job>>| {
        if let Some(job) = task.take_to_execute() {
            execute(dispatcher, job);
        }
    };
    loop {
        let now = clock.current_time();
        let sleep = wheel.sleep_nanos(now);
        if sleep > 0 {
            // `checkQueue`: until nothing is left, so what an execution adds is seen in the same pass (a fixed rate that is
            // behind adds a task that is already due)
            loop {
                let new = std::mem::take(&mut queue.lock().unwrap().new);
                if new.is_empty() {
                    break;
                }
                wheel.place(now, new).into_iter().for_each(run);
            }
            hooks.waiter.wait_nanos(sleep);
        } else {
            // the whole bucket before `closed` is read, never between two of its tasks
            while let Some(task) = wheel.advance() {
                run(task);
            }
        }
        // Q-SCH-12 (a): right after the wait or the bucket, so a close during a wait skips the bucket it waited for
        if queue.lock().unwrap().closed {
            break;
        }
    }
}
