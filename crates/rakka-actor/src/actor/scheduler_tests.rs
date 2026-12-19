// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/SchedulerSpec.scala (Apache-2.0).
//! The one-shot `withScheduler` cases of `SchedulerSpec` (AC-SCH-008.3 A1-A5): the test moves the clock and answers every wait.
//! Substituted: the dispatcher (`localEC`, on the timer thread) and the receiver (`TestProbe`); not in the last, real one.

use std::cell::RefCell;
use std::fmt;
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind, panic_any};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::errors::{ActorError, ErrorClass};
use crate::actor::failure::Failure;
use crate::actor::fault::{Throwable, throw};
use crate::actor::guardian_failure_tests::{ErrorRecorder, record_errors, record_errors_on};
use crate::actor::pekko_names_tests::{old, text_of};
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::scheduler::{
    Cancellable, CloseError, InternalTask, ParkWaiter, Scheduler, TimerHooks, Waiter,
};
use crate::actor::system::{ActorSystem, Settings, TerminationError, TerminationFuture};
use crate::actor::termination::TerminationCallbacks;
use crate::actor::{ActorPath, Address};
use crate::config::Config;
use crate::dispatch::dispatcher::{Dispatcher, Executor, Rejected, Task};
use crate::dispatch::message_queue::{Envelope, MailboxType, MessageQueue, UnboundedMailbox};
use crate::dispatch::sysmsg::{SystemMessage, Terminated};
use crate::dispatch::turn::TurnPolicy;
use crate::event::{Channel, ErrorEvent, EventStream};
use crate::util::clock::Clock;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

const WAIT: Duration = Duration::from_secs(5);
/// `step = TickDuration`.
const STEP: Duration = Duration::from_millis(10);

fn nanos(duration: Duration) -> i64 {
    i64::try_from(duration.as_nanos()).unwrap()
}

/// The `clock` and `waitNanos` overrides of `withScheduler`: a wait is reported and lasts until the test answers it with the
/// time that passed. Once the driver is gone, waits return at once.
struct ManualTime {
    now: AtomicI64,
    link: Mutex<(Sender<i64>, Receiver<i64>)>,
}

impl Clock for ManualTime {
    fn current_time(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }

    fn earlier_time(&self, duration_nanos: i64) -> i64 {
        self.current_time().wrapping_sub(duration_nanos)
    }
}

impl Waiter for ManualTime {
    fn wait_nanos(&self, nanos: i64) {
        let link = self.link.lock().unwrap(); // only the timer thread takes it
        link.0.send(nanos).ok();
        if let Ok(passed) = link.1.recv() {
            self.now.fetch_add(passed, Ordering::SeqCst); // wraps around, like the `Long` of Pekko
        }
    }
}

/// `Driver`.
struct Driver {
    wakes: Sender<i64>,
    waits: Receiver<i64>,
}

impl Driver {
    fn new(start: i64) -> (Driver, Arc<ManualTime>) {
        let (waits_tx, waits) = channel();
        let (wakes, wakes_rx) = channel();
        let time = Arc::new(ManualTime {
            now: AtomicI64::new(start),
            link: Mutex::new((waits_tx, wakes_rx)),
        });
        (Driver { wakes, waits }, time)
    }

    /// `driver.close()`: waits return at once, so the timer is never left waiting when the scheduler joins it.
    fn close(&mut self) {
        self.wakes = channel().0;
    }

    fn wake_up(&self, passed: Duration) {
        self.wakes.send(nanos(passed)).unwrap();
    }

    fn next_wait(&self) -> i64 {
        self.waits.recv_timeout(WAIT).expect("the timer waits")
    }

    fn expect_wait(&self, duration: Duration) {
        assert_eq!(self.next_wait(), nanos(duration));
    }

    fn wake_up_expecting(&self, passed: Duration, wait: Duration) {
        self.wake_up(passed);
        self.expect_wait(wait);
    }
}

/// `localEC`, counting the tasks it is given.
struct OnTheTimerThread(Arc<AtomicUsize>);

impl Executor for OnTheTimerThread {
    fn execute(&self, _cell: Arc<crate::actor::cell::ActorCell>) -> Result<(), Rejected> {
        Err(Rejected)
    }

    fn run(&self, task: Task) -> Result<(), Rejected> {
        self.0.fetch_add(1, Ordering::SeqCst);
        task();
        Ok(())
    }

    fn shutdown(&self) {}
}

/// `TestProbe`: a reference that records the texts told to it.
struct ProbeRef(ActorPath, Mutex<Sender<String>>, Arc<ProbeControl>);

/// How a test changes the probe: whether it counts as terminated, and what runs once inside its next send.
#[derive(Default)]
struct ProbeControl {
    terminated: AtomicBool,
    during_send: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl InternalActorRef for ProbeRef {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        let text = msg.downcast_ref::<String>().expect("a text").clone();
        self.1.lock().unwrap().send(text).ok();
        let hook = self.2.during_send.lock().unwrap().take();
        if let Some(hook) = hook {
            hook();
        }
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        self.2.terminated.load(Ordering::SeqCst)
    }
}

/// `withScheduler`: a scheduler on manual time whose timer has asked for its first wait.
struct Fixture {
    scheduler: Arc<Scheduler>,
    driver: Driver,
    target: ActorRef,
    received: Receiver<String>,
    probe: Arc<ProbeControl>,
    errors: Arc<ErrorRecorder>,
    events: Arc<EventStream>,
    error_events: Arc<ErrorEvents>,
    dispatched: Arc<AtomicUsize>,
    /// The threads of [`close_in_background`](Fixture::close_in_background), joined once the driver is closed.
    closers: Vec<JoinHandle<()>>,
}

impl Fixture {
    fn new(start: i64, start_tick: i32, ticks_per_wheel: usize) -> Fixture {
        Fixture::with_tick(start, start_tick, ticks_per_wheel, STEP)
    }

    /// A scheduler whose `tick-duration` is `tick`.
    fn with_tick(start: i64, start_tick: i32, ticks_per_wheel: usize, tick: Duration) -> Fixture {
        Fixture::with(
            start,
            start_tick,
            ticks_per_wheel,
            tick,
            Duration::from_secs(5),
        )
    }

    /// A scheduler whose `tick-duration` is `tick` and whose `shutdown-timeout` is `shutdown_timeout`.
    fn with(
        start: i64,
        start_tick: i32,
        ticks_per_wheel: usize,
        tick: Duration,
        shutdown_timeout: Duration,
    ) -> Fixture {
        let (driver, time) = Driver::new(start);
        let clock: Arc<dyn Clock> = time.clone();
        let turns = TurnPolicy::new(1, Duration::ZERO);
        let dispatched = Arc::new(AtomicUsize::new(0));
        let executor = Arc::new(OnTheTimerThread(dispatched.clone()));
        let dispatcher = Dispatcher::with_executor(executor, turns, clock);
        let events = EventStream::new();
        let stream = events.clone();
        let errors = record_errors_on(&events);
        let root = ActorPath::root(Address::local("pekko", "manual"));
        let error_events = Arc::new(ErrorEvents(root, Mutex::default(), None));
        events.subscribe(&ActorRef(error_events.clone()), Channel::Error);
        let hooks = TimerHooks {
            start_tick,
            ticks_per_wheel,
            tick_nanos: nanos(tick),
            shutdown_timeout,
            ..TimerHooks::new(time.clone(), time)
        };
        let scheduler = Arc::new(Scheduler::start("manual", dispatcher, stream, hooks));
        let (tx, received) = channel();
        let path = ActorPath::root(Address::local("pekko", "manual")).new_child("probe", 0);
        let probe = Arc::new(ProbeControl::default());
        let target = ActorRef(Arc::new(ProbeRef(path, Mutex::new(tx), probe.clone())));
        driver.next_wait();
        Fixture {
            scheduler,
            driver,
            target,
            received,
            probe,
            errors,
            events,
            error_events,
            dispatched,
            closers: Vec::new(),
        }
    }

    /// `close()` on a thread named `closer`, which sends what it returned to `closed`.
    fn close_in_background(&mut self, closed: &Sender<Result<(), CloseError>>) {
        let (closed, scheduler) = (closed.clone(), self.scheduler.clone());
        let closer = std::thread::Builder::new().name("closer".to_owned());
        let closer = closer.spawn(move || closed.send(scheduler.close()).unwrap_or(()));
        self.closers.push(closer.unwrap());
    }

    fn repeat(&self, initial_delay: Duration, delay: Duration) -> Cancellable {
        let text = "tick".to_string();
        self.scheduler
            .schedule_with_fixed_delay(initial_delay, delay, &self.target, text, None)
            .unwrap()
    }

    fn at_rate(&self, initial_delay: Duration, interval: Duration) -> Cancellable {
        let text = "tick".to_string();
        self.scheduler
            .schedule_at_fixed_rate(initial_delay, interval, &self.target, text, None)
            .unwrap()
    }

    /// The sends of the next `ticks` ticks, one at a time.
    fn sends_in(&self, ticks: usize) -> usize {
        (0..ticks)
            .map(|_| {
                self.driver.wake_up_expecting(STEP, STEP);
                self.received.try_iter().count()
            })
            .sum()
    }

    /// The sends of each wake-up of the scenario of `SCH-MC-01`: four of one tick, one of ten, six of one tick.
    fn sends_per_wake(&self) -> Vec<usize> {
        [1, 1, 1, 1, 10, 1, 1, 1, 1, 1, 1]
            .into_iter()
            .map(|ticks| {
                self.driver.wake_up_expecting(STEP * ticks, STEP);
                self.received.try_iter().count()
            })
            .collect()
    }

    /// One tick per entry: how many sends each of the next ticks makes.
    fn expect_ticks(&self, sends: &[usize]) {
        for (tick, &count) in sends.iter().enumerate() {
            self.driver.wake_up_expecting(STEP, STEP);
            let received = self.received.try_iter().count();
            assert_eq!(received, count, "tick {tick}");
        }
    }

    fn schedule(&self, delay: Duration, text: &str) {
        let (target, text) = (&self.target, text.to_string());
        self.scheduler
            .schedule_once(delay, target, text, None)
            .unwrap();
    }

    /// `schedule_task`, which must be accepted.
    fn schedule_task(&self, delay_nanos: i64, task: InternalTask) -> Cancellable {
        self.scheduler.schedule_task(delay_nanos, task).unwrap()
    }

    /// Exactly what reached the probe before the wait the timer is in now.
    fn expect(&self, texts: &[&str]) {
        assert_eq!(self.received.try_iter().collect::<Vec<_>>(), texts);
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.driver.close();
        for closer in self.closers.drain(..) {
            let _ = closer.join(); // a panic there is not a second one here, which would abort
        }
        let _ = self.scheduler.close();
    }
}

#[test]
fn one_wake_up_executes_the_jobs_of_several_expired_buckets() {
    let fixture = Fixture::new(0, 0, 32);
    for i in 0..4 {
        fixture.schedule(STEP / 2 + STEP * i, "hello");
    }
    fixture.expect(&[]);
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture
        .driver
        .wake_up_expecting(STEP * 4 + STEP / 2, STEP / 2);
    fixture.expect(&["hello"; 4]);
}

#[test]
fn jobs_are_properly_deferred_even_when_the_timer_thread_oversleeps() {
    let fixture = Fixture::new(0, 0, 32);
    fixture.schedule(STEP * 3, "hello");
    for passed in [STEP * 5, STEP * 2] {
        fixture.driver.wake_up_expecting(passed, STEP);
        fixture.expect(&[]);
    }
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.expect(&["hello"]);
}

/// Four jobs half a tick apart from the ticks arrive one per wake-up.
fn one_job_per_wake_up(fixture: &Fixture) {
    for i in 0..4 {
        fixture.schedule(STEP / 2 + STEP * i, "hello");
    }
    fixture.expect(&[]);
    fixture.driver.wake_up_expecting(STEP, STEP);
    for _ in 0..4 {
        fixture.expect(&[]);
        fixture.driver.wake_up_expecting(STEP, STEP);
        fixture.expect(&["hello"]);
    }
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.expect(&[]);
}

#[test]
fn wheel_rounds_wrap_around_correctly() {
    one_job_per_wake_up(&Fixture::new(0, 0, 2));
}

#[test]
fn jobs_are_executed_correctly_when_the_clock_wraps_around() {
    one_job_per_wake_up(&Fixture::new(i64::MAX - 200_000_000, 0, 32));
}

#[test]
fn ticks_wrap_around_correctly() {
    const EVENTS: u32 = 40;
    let fixture = Fixture::new(0, i32::MAX - 100, 32);
    let target_ticks = (i32::MAX - 40 + 20) as u32;
    fixture.driver.wake_up_expecting(STEP * target_ticks, STEP);
    for i in 0..EVENTS {
        fixture.schedule(STEP / 2 + STEP * i, &format!("hello-{i}"));
    }
    fixture.expect(&[]);
    fixture.driver.wake_up_expecting(STEP, STEP);
    for i in 0..EVENTS {
        fixture.driver.wake_up_expecting(STEP, STEP);
        fixture.expect(&[&format!("hello-{i}")]);
    }
}

#[test]
fn a_fixed_delay_message_is_sent_after_the_initial_delay_and_then_every_delay() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.repeat(STEP * 3, STEP * 2);
    fixture.expect_ticks(&[0, 0, 0, 1, 0, 1, 0, 1]);
    assert!(!task.is_cancelled());
}

#[test]
fn a_fixed_delay_does_not_catch_up_after_the_timer_oversleeps() {
    let fixture = Fixture::new(0, 0, 32);
    let _task = fixture.repeat(STEP * 3, STEP * 2);
    fixture.expect_ticks(&[0, 0, 0, 1]);
    // five ticks pass at once: two periods are over, one message is sent and the delay counts from that send
    fixture.driver.wake_up_expecting(STEP * 5, STEP);
    fixture.expect(&["tick"]);
    fixture.expect_ticks(&[0, 1]);
}

#[test]
fn cancelling_a_repetition_stops_it_and_only_the_first_cancel_succeeds() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.repeat(STEP, STEP);
    fixture.expect_ticks(&[0, 1, 1]);
    let copy = task.clone();
    assert_eq!((task.cancel(), copy.is_cancelled()), (true, true));
    assert_eq!((copy.cancel(), task.is_cancelled()), (false, true));
    fixture.expect_ticks(&[0, 0, 0]);
}

#[test]
fn a_zero_initial_delay_sends_at_once_and_the_repetition_can_still_be_cancelled() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.repeat(Duration::ZERO, STEP * 2);
    fixture.expect(&["tick"]);
    fixture.expect_ticks(&[0, 0, 1, 0, 1]);
    assert!(task.cancel());
    fixture.expect_ticks(&[0, 0, 0]);
}

#[test]
fn a_cancel_during_the_send_prevents_the_next_one() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.repeat(STEP, STEP);
    let (handle, (result, cancelled)) = (task.clone(), channel());
    *fixture.probe.during_send.lock().unwrap() = Some(Box::new(move || {
        result.send(handle.cancel()).unwrap();
    }));
    fixture.expect_ticks(&[0, 1, 0, 0]);
    assert_eq!(cancelled.try_recv(), Ok(true));
}

#[test]
fn a_send_that_panics_ends_the_repetition() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.repeat(STEP, STEP);
    *fixture.probe.during_send.lock().unwrap() = Some(Box::new(|| panic!("the send fails")));
    fixture.expect_ticks(&[0, 1, 0, 0]);
    assert!(!task.is_cancelled());
}

#[test]
fn a_terminated_target_is_sent_to_once_and_ends_the_repetition() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.repeat(STEP, STEP);
    fixture.expect_ticks(&[0, 1]);
    fixture.probe.terminated.store(true, Ordering::SeqCst);
    fixture.expect_ticks(&[1, 0, 0]);
    // as `AtomicCancellable`: it ended by itself, so it is not cancelled until somebody cancels it
    assert!(!task.is_cancelled());
    assert_eq!((task.cancel(), task.is_cancelled()), (true, true));
    assert!(!task.cancel());
}

// `scheduleAtFixedRate` (`LightArrayRevolverScheduler.scala:134-170`). The first send is due after the initial delay and the
// next ones every interval after that due time, whatever the time of the sends: with an initial delay of 3 ticks and an interval
// of 2, the sends are due at ticks 3, 5, 7, 9, 11, 13, 15, 17 and 19.

#[test]
fn a_fixed_rate_message_is_sent_once_per_interval() {
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.at_rate(STEP * 3, STEP * 2);
    assert_eq!(fixture.sends_in(3), 0);
    // twenty ticks later: the send of tick 4 (due at 3) and those due at ticks 5, 7, ... 23
    assert_eq!(fixture.sends_in(20), 11);
    assert!(!task.is_cancelled());
}

/// The line of `cases/oracle-only/scheduler.golden` that the Pekko 2.0.0 JVM printed for `SCH-MC-01`, with the scheduler on a
/// manual clock as `SchedulerSpec.withScheduler` makes it.
#[test]
fn a_fixed_rate_makes_up_for_the_sends_missed_while_the_timer_overslept() {
    let (rate, delay) = (Fixture::new(0, 0, 32), Fixture::new(0, 0, 32));
    let _at_rate = rate.at_rate(STEP * 3, STEP * 2);
    let _with_delay = delay.repeat(STEP * 3, STEP * 2);
    let observed = format!(
        "fixed rate {:?} | fixed delay {:?}",
        rate.sends_per_wake(),
        delay.sends_per_wake()
    );
    assert_eq!(observed, golden("SCH-MC-01 "));
}

/// What the Pekko 2.0.0 JVM printed for the case `id` of `SchedulerOracle`, from `cases/oracle-only/scheduler.golden`.
fn golden(id: &str) -> &'static str {
    include_str!("../../../../cases/oracle-only/scheduler.golden")
        .lines()
        .find(|line| line.starts_with(id))
        .and_then(|line| line.split_once(" -> "))
        .unwrap_or_else(|| panic!("the golden has {id}"))
        .1
}

#[test]
fn cancelling_a_fixed_rate_repetition_stops_it_and_only_the_first_cancel_succeeds() {
    // `SchedulerSpec.scala:332-346`: cancelled after the initial delay and before the interval, one send
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.at_rate(STEP * 3, STEP * 10);
    assert_eq!(fixture.sends_in(5), 1);
    let copy = task.clone();
    assert_eq!((task.cancel(), copy.is_cancelled()), (true, true));
    assert_eq!((copy.cancel(), task.is_cancelled()), (false, true));
    assert_eq!(fixture.sends_in(30), 0);
}

#[test]
fn a_fixed_rate_repetition_cancelled_during_the_initial_delay_never_sends() {
    // `SchedulerSpec.scala:316-330`
    let fixture = Fixture::new(0, 0, 32);
    let task = fixture.at_rate(STEP * 3, STEP);
    assert_eq!(fixture.sends_in(1), 0);
    assert!(task.cancel());
    assert_eq!(fixture.sends_in(10), 0);
}

struct Forward(Mutex<Sender<&'static str>>);

impl Actor for Forward {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(text) = msg.downcast_ref::<&'static str>() {
            self.0.lock().unwrap().send(text).ok();
        }
        Ok(Handled::Yes)
    }
}

/// A system on manual time, terminated when the test ends, also by a failure.
struct ManualSystem(ActorSystem, Driver);

impl Drop for ManualSystem {
    fn drop(&mut self) {
        self.1.close();
        self.0.terminate().wait(WAIT);
    }
}

#[test]
fn the_already_cancelled_task_is_cancelled_and_cancelling_it_never_succeeds() {
    // the values of the recording sc-0014 (SCH-CA-01)
    let task = Cancellable::ALREADY_CANCELLED;
    assert!(task.is_cancelled());
    assert!(!task.cancel());
    assert!(task.is_cancelled());
    let copy = task.clone();
    assert!(!copy.cancel());
    assert!(copy.is_cancelled());
}

#[test]
fn the_scheduler_of_a_system_runs_on_the_clock_and_waiter_injected_into_it() {
    let (driver, time) = Driver::new(0);
    let system =
        ActorSystem::create_with_time("injected", Settings::default(), time.clone(), time).unwrap();
    let system = ManualSystem(system, driver);
    let (system, driver) = (&system.0, &system.1);
    let (tx, rx) = channel();
    let props = Props::new(move || Forward(Mutex::new(tx.clone())));
    let target = system.actor_of_named(props, "target").unwrap();
    driver.expect_wait(STEP);
    let scheduler = system.scheduler();
    scheduler
        .schedule_once(STEP * 3, &target, "hello", None)
        .unwrap();
    driver.wake_up_expecting(STEP, STEP);
    assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
    driver.wake_up_expecting(STEP * 3, STEP);
    assert_eq!(rx.recv_timeout(WAIT), Ok("hello"));
}

/// The wake-ups of one tick each after which `delay` has been delivered, counting from the first.
fn ticks_until_delivered(tick: Duration, delay: Duration) -> usize {
    let fixture = Fixture::with_tick(0, 0, 32, tick);
    fixture.schedule(delay, "hello");
    (1..=8)
        .find(|_| {
            fixture.driver.wake_up_expecting(tick, tick);
            fixture.received.try_iter().count() == 1
        })
        .expect("delivered within eight ticks")
}

#[test]
fn a_delay_is_rounded_up_to_the_configured_tick_duration() {
    // AC-SCH-008.2: 1.5 ticks is two ticks, whatever the tick (`roundUp`)
    let two_ticks = ticks_until_delivered(STEP, STEP * 2);
    assert_eq!(ticks_until_delivered(STEP, STEP * 3 / 2), two_ticks);
    let tick = Duration::from_millis(20);
    assert_eq!(
        ticks_until_delivered(tick, Duration::from_millis(25)),
        two_ticks
    );
    assert_eq!(
        ticks_until_delivered(tick, Duration::from_millis(40)),
        two_ticks
    );
    let tick = Duration::from_millis(1);
    assert_eq!(
        ticks_until_delivered(tick, Duration::from_micros(1500)),
        two_ticks
    );
}

#[test]
fn the_longest_delay_is_int_max_ticks_of_the_configured_tick_duration() {
    // `checkMaxDelay`: 1 ms ticks reach 2147483 s (`tickNanos * Int.MaxValue / 1e9 - 1`), 10 ms ticks ten times as far
    let fixture = Fixture::with_tick(0, 0, 32, Duration::from_millis(1));
    let schedule = |seconds| {
        fixture
            .scheduler
            .schedule_once(Duration::from_secs(seconds), &fixture.target, "late", None)
    };
    assert!(schedule(2_147_483).is_ok());
    let error = schedule(2_147_484).unwrap_err();
    assert_eq!(
        error.message(),
        "Task scheduled with [2147484] seconds delay, which is too far in future, maximum delay is [2147482] seconds"
    );
}

/// An internal task whose failure on time is sent to `reported`.
fn task(
    on_close: bool,
    body: impl FnOnce() + Send + 'static,
    reported: &Sender<Failure>,
) -> InternalTask {
    let reported = reported.clone();
    InternalTask {
        run: Box::new(move || {
            body();
            ControlFlow::Continue(())
        }),
        report_failure: Box::new(move |cause| reported.send(cause).unwrap()),
        on_close,
    }
}

/// The class and text of a refusal.
fn refusal(result: Result<Cancellable, ActorError>) -> Option<(ErrorClass, String)> {
    let error = result.err()?;
    Some((error.class(), error.message().to_owned()))
}

const SHUT_DOWN: &str = "cannot enqueue after timer shutdown";

fn thread_name() -> Option<String> {
    std::thread::current().name().map(str::to_owned)
}

#[test]
fn a_due_internal_task_runs_on_the_timer_thread_and_reports_its_own_failure() {
    // `LightArrayRevolverScheduler.scala:183,403-411`, `AbstractDispatcher.scala:247-250`
    let fixture = Fixture::new(0, 0, 32);
    let (reported, failures) = channel();
    let (ran_on, ran) = channel();
    let first: Task = Box::new(move || ran_on.send(thread_name()).unwrap());
    let late = Throwable::new("java.lang.Error", Some("late"));
    let fails: Task = Box::new(move || panic_any(late));
    let later = Arc::new(AtomicBool::new(false));
    let flag = later.clone();
    let last: Task = Box::new(move || flag.store(true, Ordering::SeqCst));
    for (ticks, body) in [(1, first), (2, fails), (3, last)] {
        let internal = task(ticks == 1, body, &reported);
        // one nanosecond past `ticks - 1` whole ticks: `roundUp` makes it due on tick `ticks`, never earlier
        fixture.schedule_task(nanos(STEP * (ticks - 1)) + 1, internal);
    }
    let next_tick = || {
        fixture.expect_ticks(&[0]);
        let cause = failures.try_recv().ok();
        let cause = cause.map(|c| (old(Some(&c)).class.clone(), old(Some(&c)).message.clone()));
        (ran.try_recv().ok(), cause, later.load(Ordering::SeqCst))
    };
    let on_timer = Some(Some("manual-scheduler-1".to_owned()));
    let reported_late = Some(("java.lang.Error".to_owned(), Some("late".to_owned())));
    assert_eq!(next_tick(), (None, None, false), "tick 0");
    assert_eq!(next_tick(), (on_timer, None, false), "tick 1");
    assert_eq!(next_tick(), (None, reported_late, false), "tick 2");
    assert_eq!(
        next_tick(),
        (None, None, true),
        "tick 3: runs after a failure"
    );
    fixture.expect_ticks(&[0; 4]);
    assert!(fixture.errors.errors.lock().unwrap().is_empty());
    assert_eq!(fixture.dispatched.load(Ordering::SeqCst), 0);
}

#[test]
fn a_delay_of_zero_or_less_runs_on_the_caller_and_a_closed_scheduler_refuses_every_delay() {
    // `LightArrayRevolverScheduler.scala:181-186,223-226,256-265`
    let mut fixture = Fixture::new(0, 0, 32);
    let (reported, failures) = channel();
    let minus_one_ms = -nanos(Duration::from_millis(1));
    for delay in [0, minus_one_ms] {
        let (ran_on, ran) = channel();
        let scheduler = fixture.scheduler.clone();
        let body = move || {
            let lock_free = scheduler.queue_lock_is_free();
            ran_on.send((thread_name(), lock_free)).unwrap();
        };
        fixture.schedule_task(delay, task(false, body, &reported));
        assert_eq!(ran.try_recv(), Ok((thread_name(), true)), "delay {delay}");
    }
    let panics = task(false, || panic!("now"), &reported);
    let outcome = catch_unwind(AssertUnwindSafe(|| fixture.schedule_task(0, panics)));
    let panic = outcome.expect_err("the panic reaches the caller");
    assert_eq!(panic.downcast_ref::<&str>(), Some(&"now"));
    assert!(failures.try_recv().is_err(), "not reported");
    assert_eq!(fixture.dispatched.load(Ordering::SeqCst), 0);
    fixture.driver.close();
    fixture.scheduler.close().unwrap();
    let refused_ran = Arc::new(AtomicBool::new(false));
    for delay in [0, minus_one_ms, nanos(Duration::from_secs(1))] {
        let flag = refused_ran.clone();
        let refused = task(true, move || flag.store(true, Ordering::SeqCst), &reported);
        let result = fixture.scheduler.schedule_task(delay, refused);
        let expected = Some((ErrorClass::IllegalState, SHUT_DOWN.to_owned()));
        assert_eq!(refusal(result), expected, "delay {delay}");
        assert!(
            !refused_ran.load(Ordering::SeqCst),
            "a refused task never runs, delay {delay}"
        );
    }
}

/// The `Error` events published while a test runs, whole; then it throws what it was given, if anything.
struct ErrorEvents(ActorPath, Mutex<Vec<ErrorEvent>>, Option<Throwable>);

/// `L1`, the report of the failed timer thread: the only event a thrower of [`ErrorEvents`] throws on.
fn is_timer_failure(event: &ErrorEvent) -> bool {
    event.message.as_deref() == Some("exception on LARS\u{2019} timer thread")
}

fn timer_failures(published: &[ErrorEvent]) -> usize {
    published
        .iter()
        .filter(|event| is_timer_failure(event))
        .count()
}

impl InternalActorRef for ErrorEvents {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        if let Some(event) = msg.downcast_ref::<ErrorEvent>() {
            self.1.lock().unwrap().push(event.clone());
            if let Some(thrown) = self.2.as_ref().filter(|_| is_timer_failure(event)) {
                throw(thrown.clone());
            }
        }
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

/// An internal task that counts its runs.
fn counted(on_close: bool, runs: &Arc<AtomicUsize>, reported: &Sender<Failure>) -> InternalTask {
    let runs = runs.clone();
    let body = move || {
        runs.fetch_add(1, Ordering::SeqCst);
    };
    task(on_close, body, reported)
}

const ONE_SECOND: i64 = 1_000_000_000;

#[test]
fn close_runs_once_only_the_pending_run_on_close_tasks_of_the_wheel_and_of_the_queue() {
    // TA: `LightArrayRevolverScheduler.scala:188-218`, `SchedulerSpec.scala:684-697`, Q-SCH-8 (a)
    let fixture = Fixture::new(0, 0, 32);
    let (reported, failures) = channel();
    let runs: Vec<Arc<AtomicUsize>> = (0..6).map(|_| Arc::default()).collect();
    // a run-on-close task, an ordinary one, a cancelled run-on-close one and a message, all due in a second
    let schedule_all = |first: usize, text: &str| {
        let accept = |on_close, index: usize| {
            fixture.schedule_task(ONE_SECOND, counted(on_close, &runs[index], &reported))
        };
        let (on_close, ordinary) = (accept(true, first), accept(false, first + 1));
        let cancelled = accept(true, first + 2);
        assert!(cancelled.cancel());
        fixture.schedule(Duration::from_secs(1), text);
        (on_close, ordinary, cancelled)
    };
    let in_wheel = schedule_all(0, "wheel message");
    fixture.schedule(STEP, "trigger");
    fixture.driver.wake_up_expecting(STEP, STEP);
    // the timer sends "trigger" while it advances, and is held there, past its last look at the queue, until close begins
    let scheduler = fixture.scheduler.clone();
    let hold: Box<dyn FnOnce() + Send> = Box::new(move || {
        until_closing(&scheduler);
    });
    *fixture.probe.during_send.lock().unwrap() = Some(hold);
    fixture.driver.wake_up(STEP);
    assert_eq!(
        fixture.received.recv_timeout(WAIT).as_deref(),
        Ok("trigger")
    );
    let in_queue = schedule_all(3, "queue message");
    fixture.scheduler.close().unwrap();
    fixture.scheduler.close().unwrap();
    let counts: Vec<usize> = runs.iter().map(|r| r.load(Ordering::SeqCst)).collect();
    assert_eq!(
        counts,
        [1, 0, 0, 1, 0, 0],
        "wheel then queue: run-on-close, ordinary, cancelled"
    );
    for (on_close, ordinary, cancelled) in [in_wheel, in_queue] {
        assert_eq!(
            (on_close.is_cancelled(), on_close.cancel()),
            (false, false),
            "executed"
        );
        assert_eq!(
            (ordinary.is_cancelled(), ordinary.cancel()),
            (false, true),
            "discarded"
        );
        assert_eq!(
            (cancelled.is_cancelled(), cancelled.cancel()),
            (true, false),
            "cancelled"
        );
    }
    fixture.expect(&[]);
    assert!(failures.try_recv().is_err());
    assert_eq!(
        fixture.dispatched.load(Ordering::SeqCst),
        1,
        "only the trigger"
    );
}

#[test]
fn every_task_accepted_while_the_scheduler_closes_runs_and_then_200_are_refused() {
    // TB: `SchedulerSpec.scala:661-682` (A2), Q-SCH-8 (a). The submitter ends only after it has seen the closure.
    let mut fixture = Fixture::new(0, 0, 32);
    const CAP: usize = 1_000_000;
    let runs = Arc::new(AtomicUsize::new(0));
    let (first_tx, first_accepted) = channel();
    let (scheduler, counter) = (fixture.scheduler.clone(), runs.clone());
    let submitter = std::thread::spawn(move || {
        let (reported, _failures) = channel();
        let (mut accepted, mut refusals) = (0, Vec::new());
        while refusals.len() < 200 && accepted < CAP {
            let delay = nanos(Duration::from_millis(100));
            let result = scheduler.schedule_task(delay, counted(true, &counter, &reported));
            match refusal(result) {
                None => {
                    accepted += 1;
                    if accepted == 1 {
                        first_tx.send(()).unwrap();
                    }
                }
                Some(refused) => refusals.push(refused),
            }
        }
        (accepted, refusals)
    });
    first_accepted.recv_timeout(WAIT).unwrap();
    fixture.driver.close();
    fixture.scheduler.close().unwrap();
    let (accepted, refusals) = submitter.join().unwrap();
    assert!(accepted < CAP);
    assert_eq!(
        runs.load(Ordering::SeqCst),
        accepted,
        "accepted == executed"
    );
    assert_eq!(
        refusals,
        vec![(ErrorClass::IllegalState, SHUT_DOWN.to_owned()); 200]
    );
}

/// A task that cancels its own handle when it runs, and reports what `cancel` said.
fn cancelling_itself(
    fixture: &Fixture,
    on_close: bool,
    delay: i64,
) -> (Cancellable, Receiver<bool>, Arc<AtomicUsize>) {
    let slot: Arc<Mutex<Option<Cancellable>>> = Arc::default();
    let (said_tx, said) = channel();
    let runs = Arc::new(AtomicUsize::new(0));
    let (own, count) = (slot.clone(), runs.clone());
    let body = move || {
        count.fetch_add(1, Ordering::SeqCst);
        said_tx
            .send(own.lock().unwrap().as_ref().unwrap().cancel())
            .unwrap();
    };
    let handle = fixture.schedule_task(delay, task(on_close, body, &channel().0));
    *slot.lock().unwrap() = Some(handle.clone());
    (handle, said, runs)
}

#[test]
fn a_task_cancelling_itself_while_it_runs_on_time_or_on_close_is_told_false() {
    // TC: `LightArrayRevolverScheduler.scala:413-421`, Q-SCH-8 (a). The due part guards what S-B0'a1 already does.
    let mut fixture = Fixture::new(0, 0, 32);
    let (due, due_said, due_runs) = cancelling_itself(&fixture, false, nanos(STEP));
    let (closing, closing_said, closing_runs) = cancelling_itself(&fixture, true, ONE_SECOND);
    fixture.expect_ticks(&[0, 0]);
    assert_eq!(due_said.try_recv(), Ok(false), "on time");
    fixture.driver.close();
    fixture.scheduler.close().unwrap();
    fixture.scheduler.close().unwrap();
    assert_eq!(closing_said.try_recv(), Ok(false), "on close");
    for (handle, runs) in [(due, due_runs), (closing, closing_runs)] {
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!((handle.is_cancelled(), handle.cancel()), (false, false));
    }
}

#[test]
fn failures_on_close_are_logged_by_the_system_and_the_next_tasks_still_run() {
    // TD: `LightArrayRevolverScheduler.scala:190-197`, `ActorSystem.scala:992-994,1177-1185`
    let mut fixture = Fixture::new(0, 0, 32);
    let (reported, failures) = channel();
    let root = Throwable::new("java.io.IOException", Some("root"));
    let first = Throwable::new("java.lang.IllegalStateException", Some("first")).with_cause(root);
    let second = Throwable::new("java.lang.RuntimeException", None);
    let order: Arc<Mutex<Vec<&'static str>>> = Arc::default();
    let bodies = [
        ("first", Some(first.clone())),
        ("second", Some(second.clone())),
        ("third", None),
    ];
    for (name, thrown) in bodies {
        let seen = order.clone();
        let body = move || {
            seen.lock().unwrap().push(name);
            if let Some(thrown) = thrown {
                throw(thrown);
            }
        };
        fixture.schedule_task(ONE_SECOND, task(true, body, &reported));
    }
    fixture.driver.close();
    fixture.scheduler.close().unwrap();
    assert_eq!(*order.lock().unwrap(), ["first", "second", "third"]);
    let logged = |event: &ErrorEvent| {
        let (source, class) = (&event.log_source, &event.log_class);
        let message = event.message.as_deref().unwrap_or("null");
        let cause = old(event.cause.as_ref());
        format!("{source}|{class}|{message}|{cause}")
    };
    let published = fixture.error_events.1.lock().unwrap();
    let published: Vec<_> = published.iter().map(logged).collect();
    let source = "org.apache.pekko.actor.ActorSystemImpl(manual)";
    let class = "org.apache.pekko.actor.ActorSystemImpl";
    let message = "exception while executing timer task";
    assert_eq!(
        published,
        [&first, &second].map(|cause| format!("{source}|{class}|{message}|{cause}"))
    );
    assert!(
        failures.try_recv().is_err(),
        "not the task's report_failure"
    );
}

#[test]
fn close_runs_its_tasks_on_the_caller_with_no_lock_held_and_refuses_what_they_schedule() {
    // TG: `LightArrayRevolverScheduler.scala:188-199,223-229`
    let mut fixture = Fixture::new(0, 0, 32);
    let (seen_tx, seen) = channel();
    let nested_ran = Arc::new(AtomicBool::new(false));
    let (scheduler, flag) = (fixture.scheduler.clone(), nested_ran.clone());
    let body = move || {
        let lock_free = scheduler.queue_lock_is_free();
        // a held lock would deadlock the nested call: only made when the lock is free
        let nested = lock_free.then(|| {
            [ONE_SECOND, 0].map(|delay| {
                let flag = flag.clone();
                let nested = task(
                    true,
                    move || flag.store(true, Ordering::SeqCst),
                    &channel().0,
                );
                refusal(scheduler.schedule_task(delay, nested))
            })
        });
        seen_tx.send((thread_name(), lock_free, nested)).unwrap();
    };
    fixture.schedule_task(ONE_SECOND, task(true, body, &channel().0));
    fixture.driver.close();
    fixture.scheduler.close().unwrap();
    let refused = Some((ErrorClass::IllegalState, SHUT_DOWN.to_owned()));
    let expected = (thread_name(), true, Some([refused.clone(), refused]));
    assert_eq!(seen.try_recv(), Ok(expected));
    assert!(!nested_ran.load(Ordering::SeqCst));
}

/// Until `close()` has begun, bounded by `WAIT`: what the scheduler refuses then. The probes accepted before are ordinary tasks a
/// second away, which never run.
fn until_closing(scheduler: &Scheduler) -> Option<(ErrorClass, String)> {
    let deadline = Instant::now() + WAIT;
    loop {
        let probe = task(false, || {}, &channel().0);
        let refused = refusal(scheduler.schedule_task(ONE_SECOND, probe));
        if refused.is_some() || Instant::now() > deadline {
            return refused;
        }
        std::thread::yield_now();
    }
}

/// An internal task that sends the name of the thread it runs on.
fn ran_on(on_close: bool, seen: &Sender<Option<String>>) -> InternalTask {
    let seen = seen.clone();
    task(
        on_close,
        move || seen.send(thread_name()).unwrap(),
        &channel().0,
    )
}

#[test]
fn the_production_wait_lasts_its_time_even_if_the_timer_thread_is_unparked() {
    // Q-SCH-12 (a): `waitNanos` sleeps (`LightArrayRevolverScheduler.scala:118-125`), so `close()` cannot cut it short
    std::thread::current().unpark();
    let started = Instant::now();
    ParkWaiter.wait_nanos(nanos(STEP * 5));
    assert!(
        started.elapsed() >= STEP * 5,
        "woken after {:?}",
        started.elapsed()
    );
}

#[test]
fn a_close_during_a_wait_lets_the_wait_end_and_stops_before_the_bucket_it_waited_for() {
    // Q-SCH-12 (a): `LightArrayRevolverScheduler.scala:330-336,364-369`, the stop check right after `waitNanos`; `:255-265`, a
    // concurrent close gets `Nil` at once
    let mut fixture = Fixture::new(0, 0, 32);
    let (seen_tx, seen) = channel();
    let on_close = fixture.schedule_task(nanos(STEP), ran_on(true, &seen_tx));
    let ordinary = fixture.schedule_task(nanos(STEP), ran_on(false, &seen_tx));
    let text = "pending".to_owned();
    let message = fixture
        .scheduler
        .schedule_once(STEP, &fixture.target, text, None);
    fixture.driver.wake_up_expecting(STEP, STEP);
    let (closed_tx, closed) = channel();
    fixture.close_in_background(&closed_tx);
    let refused = Some((ErrorClass::IllegalState, SHUT_DOWN.to_owned()));
    assert_eq!(
        until_closing(&fixture.scheduler),
        refused,
        "refused once close() began"
    );
    fixture.close_in_background(&closed_tx);
    assert_eq!(
        closed.recv_timeout(WAIT),
        Ok(Ok(())),
        "one close returns at once"
    );
    assert_eq!(seen.try_recv(), Err(TryRecvError::Empty), "nothing ran yet");
    fixture.driver.wake_up(STEP);
    assert_eq!(
        closed.recv_timeout(WAIT),
        Ok(Ok(())),
        "the other once the wait ended"
    );
    fixture.expect(&[]);
    let ran: Vec<_> = seen.try_iter().collect();
    assert_eq!(
        ran,
        [Some("closer".to_owned())],
        "only the run-on-close task, on close"
    );
    let discarded = (false, true);
    assert_eq!((ordinary.is_cancelled(), ordinary.cancel()), discarded);
    let message = message.unwrap();
    assert_eq!((message.is_cancelled(), message.cancel()), discarded);
    assert_eq!((on_close.is_cancelled(), on_close.cancel()), (false, false));
}

#[test]
fn a_close_that_begins_inside_a_bucket_lets_the_rest_of_it_run_on_the_timer_thread() {
    // `LightArrayRevolverScheduler.scala:344-364`: the whole bucket is executed before `stopped` is read
    let fixture = Fixture::new(0, 0, 4);
    let ((entered_tx, entered), (seen_tx, seen)) = (channel(), channel());
    let scheduler = fixture.scheduler.clone();
    let holding = move || {
        entered_tx.send(()).unwrap();
        seen_tx.send(until_closing(&scheduler)).unwrap();
    };
    let _ = fixture.schedule_task(nanos(STEP), task(false, holding, &channel().0));
    let (ran_tx, ran) = channel();
    let _ = fixture.schedule_task(nanos(STEP), ran_on(false, &ran_tx));
    let next_bucket = fixture.schedule_task(nanos(STEP * 2), ran_on(false, &ran_tx));
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.driver.wake_up(STEP);
    entered.recv_timeout(WAIT).expect("the bucket has begun");
    assert_eq!(fixture.scheduler.close(), Ok(()));
    let refused = Some((ErrorClass::IllegalState, SHUT_DOWN.to_owned()));
    assert_eq!(seen.try_recv(), Ok(refused), "close() began inside it");
    let ran: Vec<_> = ran.try_iter().collect();
    assert_eq!(ran, [Some("manual-scheduler-1".to_owned())]);
    let discarded = (false, true);
    assert_eq!(
        (next_bucket.is_cancelled(), next_bucket.cancel()),
        discarded
    );
}

/// Sends once dropped, so a test sees a task released.
struct OnDrop(Sender<()>);

impl Drop for OnDrop {
    fn drop(&mut self) {
        self.0.send(()).unwrap_or(());
    }
}

#[test]
fn past_the_shutdown_timeout_close_fails_and_the_late_timer_releases_its_tasks_unrun() {
    // `LightArrayRevolverScheduler.scala:199,255-265`: `Await.result` throws, nothing pending runs, a later close gets `Nil`
    let mut fixture = Fixture::with(0, 0, 32, STEP, Duration::from_millis(250));
    let (released_tx, released) = channel();
    let (runs, released_by) = (Arc::new(AtomicUsize::new(0)), OnDrop(released_tx));
    let counter = runs.clone();
    let body = move || {
        let _released_by = released_by;
        counter.fetch_add(1, Ordering::SeqCst);
    };
    let _ = fixture.schedule_task(ONE_SECOND, task(true, body, &channel().0));
    let (closed_tx, closed) = channel();
    fixture.close_in_background(&closed_tx);
    let timeout = CloseError::TimedOut(Duration::from_millis(250));
    assert_eq!(closed.recv_timeout(WAIT), Ok(Err(timeout)));
    assert_eq!(
        fixture.scheduler.close(),
        Ok(()),
        "a later close does nothing"
    );
    fixture.driver.close(); // the wait ends late and the timer stops
    assert_eq!(
        released.recv_timeout(WAIT),
        Ok(()),
        "the pending task is released"
    );
    assert_eq!(runs.load(Ordering::SeqCst), 0, "and never run");
}

#[test]
fn a_close_that_times_out_is_reported_and_the_system_still_terminates() {
    // `ActorSystem.scala:1093,1193-1196`: `stopScheduler` is a termination callback, so `andThen` reports it (`:1354`)
    let (driver, time) = Driver::new(0);
    let timeout = Duration::from_millis(250);
    let settings = Settings {
        scheduler_shutdown_timeout: timeout,
        ..Settings::default()
    };
    let system = ActorSystem::create_with_time("closing", settings, time.clone(), time).unwrap();
    let recorder = record_errors(&system);
    let system = ManualSystem(system, driver);
    system.1.next_wait(); // never answered
    let terminated = system.0.terminate().wait(WAIT);
    assert!(matches!(terminated, Some(Ok(_))), "{terminated:?}");
    let dispatcher = "org.apache.pekko.dispatch.Dispatcher";
    let cause = "java.util.concurrent.TimeoutException|Future timed out after [250 milliseconds]";
    let expected = format!("{dispatcher}|{dispatcher}|{cause}");
    assert_eq!(*recorder.errors.lock().unwrap(), [expected]);
}

/// Each reported error as Pekko's stdout logger prints it, and whether `whenTerminated` had completed when it was reported.
struct Reports(ActorPath, TerminationFuture, Mutex<Vec<String>>);

impl InternalActorRef for Reports {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            let cause = text_of(error.cause.as_ref().expect("a cause"));
            let message = error.message.as_deref().unwrap_or("null");
            let completed = self.1.is_completed();
            self.2.lock().unwrap().push(format!(
                "source={} message={message} cause={cause} terminatedWhenReported={completed}",
                error.log_source
            ));
        }
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

/// `SchedulerOracle.closeTimesOut`: a system with `shutdown-timeout = timeout`, terminated while an internal task holds its
/// timer thread and another one is pending; the timer is released once `whenTerminated` completed.
fn close_times_out(timeout: &str) -> String {
    let config = format!("pekko.scheduler.shutdown-timeout = {timeout}");
    let config = Config::parse_string(&config).unwrap();
    let system = ActorSystem::create_from_config("closing", config).unwrap();
    let path = ActorPath::root(Address::local("pekko", "closing")).new_child("reports", 0);
    let reports = Arc::new(Reports(path, system.when_terminated(), Mutex::default()));
    let (events, scheduler) = (system.event_stream(), system.scheduler());
    events.subscribe(&ActorRef(reports.clone()), Channel::Error);
    let (entered_tx, entered) = channel();
    let (release, hold) = channel::<()>();
    let holding = move || {
        entered_tx.send(()).unwrap();
        let _ = hold.recv_timeout(WAIT); // also ends once `release` is dropped, by a failure too
    };
    let _ = scheduler
        .schedule_task(nanos(STEP), task(false, holding, &channel().0))
        .unwrap();
    entered
        .recv_timeout(WAIT)
        .expect("the timer runs the holding task");
    let (ran, (released_tx, released)) = (Arc::new(AtomicBool::new(false)), channel());
    let (flag, released_by) = (ran.clone(), OnDrop(released_tx));
    let pending = move || {
        let _released_by = released_by;
        flag.store(true, Ordering::SeqCst);
    };
    let _ = scheduler
        .schedule_task(nanos(STEP), task(false, pending, &channel().0))
        .unwrap();
    let terminated = matches!(system.terminate().wait(WAIT), Some(Ok(_)));
    drop(release);
    assert_eq!(
        released.recv_timeout(WAIT),
        Ok(()),
        "the late timer releases the pending task"
    );
    let reports = reports.2.lock().unwrap();
    format!(
        "reports={} {} terminated={terminated} pendingRan={}",
        reports.len(),
        reports.join(" ; "),
        ran.load(Ordering::SeqCst)
    )
}

#[test]
fn a_close_past_the_shutdown_timeout_is_reported_before_termination_completes_as_in_pekko() {
    // `LightArrayRevolverScheduler.scala:199`, `ActorSystem.scala:1093,1354`: the lines Pekko 2.0.0 printed for `SCH-ST-*`
    for (id, timeout) in [
        ("SCH-ST-01 ", "250ms"),
        ("SCH-ST-02 ", "1ms"),
        ("SCH-ST-03 ", "0s"),
    ] {
        assert_eq!(close_times_out(timeout), golden(id), "{id}");
    }
}

/// Says it is dropped, then panics: what a task whose destructor panics holds.
struct PanicsOnDrop(Sender<()>);

impl Drop for PanicsOnDrop {
    fn drop(&mut self) {
        self.0.send(()).unwrap_or(());
        panic!("the destructor of a pending task");
    }
}

thread_local! {
    /// Dropped when the thread that set it ends, after what that thread returned was dropped.
    static UNTIL_THE_THREAD_ENDS: RefCell<Option<OnDrop>> = const { RefCell::new(None) };
}

const IN_CHILD_PROCESS: &str = "RAKKA_SCHEDULER_TESTS_CHILD";

#[test]
fn a_timed_out_close_releases_tasks_whose_destructors_panic_and_the_process_survives() {
    // the late timer drops each task under its own guard: unguarded, std aborts the process, so the scenario runs in a child
    if std::env::var_os(IN_CHILD_PROCESS).is_none() {
        let name = "actor::scheduler_tests::a_timed_out_close_releases_tasks_whose_destructors_panic_and_the_process_survives";
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(IN_CHILD_PROCESS, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&child.stderr);
        assert!(child.status.success(), "{}: {said}", child.status);
        // a filter that matches no test succeeds too: the scenario must have run
        let ran = String::from_utf8_lossy(&child.stdout);
        assert!(ran.contains("running 1 test\n"), "{ran}");
        return;
    }
    let mut fixture = Fixture::with(0, 0, 32, STEP, Duration::ZERO);
    let (ended_tx, ended) = channel();
    let mark = move || {
        UNTIL_THE_THREAD_ENDS.with(|slot| *slot.borrow_mut() = Some(OnDrop(ended_tx)));
    };
    let _ = fixture.schedule_task(1, task(false, mark, &channel().0));
    fixture.expect_ticks(&[0, 0]); // the timer thread ran `mark` on tick 1
    let (released_tx, released) = channel();
    let runs = Arc::new(AtomicUsize::new(0));
    for _ in 0..2 {
        let (counter, panics) = (runs.clone(), PanicsOnDrop(released_tx.clone()));
        let body = move || {
            let _panics = panics;
            counter.fetch_add(1, Ordering::SeqCst);
        };
        let _ = fixture.schedule_task(ONE_SECOND, task(true, body, &channel().0));
    }
    let (closed_tx, closed) = channel();
    fixture.close_in_background(&closed_tx);
    assert!(
        matches!(closed.recv_timeout(WAIT), Ok(Err(_))),
        "close() times out at once"
    );
    fixture.driver.close(); // the wait ends late and the timer stops
    for which in ["first", "second"] {
        assert_eq!(
            released.recv_timeout(WAIT),
            Ok(()),
            "the {which} pending task is released"
        );
    }
    // only now can the test end: unguarded, the abort happens before the timer thread ends
    assert_eq!(ended.recv_timeout(WAIT), Ok(()), "the timer thread ended");
    assert_eq!(runs.load(Ordering::SeqCst), 0, "and no task ran");
}

/// What a pending task does once it runs, after it recorded its name.
#[derive(Clone)]
enum Does {
    /// A panic, which is reported and lets the next task run.
    Panics(Throwable),
    /// `Break`: the closing ends with this reason, and the tasks after it do not run (Q-SCH-15).
    Breaks(Throwable),
}

/// The reason the oracle's tasks give for ending the closing; the JVM class that names it is written by the tests that compare.
fn interruption() -> Throwable {
    Throwable::new("java.lang.InterruptedException", Some("stop"))
}

/// An internal task that does `does` after `before` ran.
fn flow_task(
    on_close: bool,
    before: impl FnOnce() + Send + 'static,
    does: Option<Does>,
) -> InternalTask {
    InternalTask {
        run: Box::new(move || {
            before();
            match does {
                None => ControlFlow::Continue(()),
                Some(Does::Panics(thrown)) => throw(thrown),
                Some(Does::Breaks(reason)) => {
                    ControlFlow::Break(crate::actor::cell::thrown(reason))
                }
            }
        }),
        report_failure: Box::new(|_| ()),
        on_close,
    }
}

/// Run-on-close tasks, one per body, pending in `fixture`; each records its name, then does what it is given. Returns the
/// names in the order they ran, and a guard that only the tasks that were never run or dropped keep alive.
fn pending_bodies(
    fixture: &Fixture,
    bodies: &[(&'static str, Option<Does>)],
) -> (Arc<Mutex<Vec<&'static str>>>, Arc<()>) {
    let (order, guard) = (Arc::new(Mutex::new(Vec::new())), Arc::new(()));
    for (name, does) in bodies.iter().cloned() {
        let (seen, held) = (order.clone(), guard.clone());
        let before = move || {
            let _held = held;
            seen.lock().unwrap().push(name);
        };
        fixture.schedule_task(ONE_SECOND, flow_task(true, before, does));
    }
    (order, guard)
}

#[test]
fn a_task_that_has_nothing_to_report_returns_continue_and_the_next_tasks_still_run() {
    // TH, Q-SCH-17 (a): `case _: SchedulerException => // ignore terminated actors` has no producer; what it ignored is a `Continue`
    let mut fixture = Fixture::new(0, 0, 32);
    let bodies = [("first", None), ("terminated", None), ("third", None)];
    let (order, _guard) = pending_bodies(&fixture, &bodies);
    fixture.driver.close();
    assert_eq!(fixture.scheduler.close(), Ok(()));
    assert_eq!(*order.lock().unwrap(), ["first", "terminated", "third"]);
    assert!(fixture.error_events.1.lock().unwrap().is_empty());
}

#[test]
fn a_task_that_breaks_ends_the_close_with_its_cause_and_a_second_close_does_nothing() {
    // TI, Q-SCH-15: `case e: InterruptedException => throw e`: `close()` fails and the rest is not run
    let mut fixture = Fixture::new(0, 0, 32);
    let bodies = [
        ("first", None),
        ("breaks", Some(Does::Breaks(interruption()))),
        ("never", None),
        ("never either", None),
    ];
    let (order, guard) = pending_bodies(&fixture, &bodies);
    fixture.driver.close();
    let stopped = CloseError::Stopped(crate::actor::cell::thrown(interruption()));
    assert_eq!(fixture.scheduler.close(), Err(stopped));
    assert_eq!(*order.lock().unwrap(), ["first", "breaks"]);
    assert_eq!(Arc::strong_count(&guard), 1, "what did not run is released");
    assert_eq!(fixture.scheduler.close(), Ok(()));
    assert!(fixture.error_events.1.lock().unwrap().is_empty());
}

#[test]
fn an_aborted_close_releases_a_task_whose_destructor_panics_and_keeps_its_cause() {
    // M-1 of the independent review, a regression test added after GREEN: it has no RED. One panicking destructor, so an
    // unguarded release unwinds out of `close()` instead of aborting the process
    let mut fixture = Fixture::new(0, 0, 32);
    let breaks = flow_task(true, || (), Some(Does::Breaks(interruption())));
    fixture.schedule_task(ONE_SECOND, breaks);
    let (released_tx, released) = channel();
    let runs = Arc::new(AtomicUsize::new(0));
    let (counter, panics) = (runs.clone(), PanicsOnDrop(released_tx));
    let body = move || {
        let _panics = panics;
        counter.fetch_add(1, Ordering::SeqCst);
    };
    fixture.schedule_task(ONE_SECOND, task(true, body, &channel().0));
    fixture.driver.close();
    let stopped = CloseError::Stopped(crate::actor::cell::thrown(interruption()));
    assert_eq!(fixture.scheduler.close(), Err(stopped));
    assert_eq!(released.try_recv(), Ok(()), "the pending task is released");
    assert_eq!(runs.load(Ordering::SeqCst), 0, "and not run");
}

#[test]
fn a_panic_on_close_is_reported_whatever_it_is_called_and_the_next_tasks_run() {
    // TJ, Q-SCH-16 (a): the fatal list of the JVM is gone, so what it aborted for is one more panic of a task
    let mut fixture = Fixture::new(0, 0, 32);
    let error = Throwable::new("java.lang.Error", Some("error"));
    let fatal = Throwable::new("java.lang.VirtualMachineError", Some("fatal"));
    let bodies = [
        ("error", Some(Does::Panics(error.clone()))),
        ("fatal", Some(Does::Panics(fatal.clone()))),
        ("last", None),
    ];
    let (order, _guard) = pending_bodies(&fixture, &bodies);
    fixture.driver.close();
    assert_eq!(fixture.scheduler.close(), Ok(()));
    assert_eq!(*order.lock().unwrap(), ["error", "fatal", "last"]);
    let events = fixture.error_events.1.lock().unwrap();
    let causes: Vec<_> = events.iter().map(|e| old(e.cause.as_ref())).collect();
    assert_eq!(causes, [&error, &fatal]);
}

/// What `tracing` reports, one line per event: `LEVEL target field=value ...`.
#[derive(Clone, Default)]
struct Diagnostics(Arc<Mutex<Vec<String>>>);

struct Fields(String);

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl Subscriber for Diagnostics {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        let mut fields = Fields(format!("{} {}", metadata.level(), metadata.target()));
        event.record(&mut fields);
        self.0.lock().unwrap().push(fields.0);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

#[test]
fn only_a_non_fatal_failure_on_close_is_a_tracing_error_with_its_cause() {
    // TL: `scala:192-193`. The subscriber is that of this thread, the one `close()` runs the tasks on. `tracing` caches a
    // callsite's interest per process: another test's `close()` can cache `never` meanwhile, so TL runs alone in a child
    if std::env::var_os(IN_CHILD_PROCESS).is_none() {
        let name = "actor::scheduler_tests::only_a_non_fatal_failure_on_close_is_a_tracing_error_with_its_cause";
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(IN_CHILD_PROCESS, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&child.stderr);
        assert!(child.status.success(), "{}: {said}", child.status);
        let ran = String::from_utf8_lossy(&child.stdout);
        assert!(ran.contains("running 1 test\n"), "{ran}");
        return;
    }
    let mut fixture = Fixture::new(0, 0, 32);
    let bodies = [
        (
            "failed",
            Some(Does::Panics(Throwable::illegal_state("boom"))),
        ),
        ("terminated", None),
        ("last", None),
    ];
    let (order, _guard) = pending_bodies(&fixture, &bodies);
    fixture.driver.close();
    let diagnostics = Diagnostics::default();
    let closed =
        tracing::subscriber::with_default(diagnostics.clone(), || fixture.scheduler.close());
    assert_eq!(closed, Ok(()));
    assert_eq!(*order.lock().unwrap(), ["failed", "terminated", "last"]);
    let lines = diagnostics.0.lock().unwrap();
    assert_eq!(lines.len(), 1, "{lines:?}");
    let expected =
        "ERROR rakka_actor::actor::scheduler message=exception while executing timer task";
    assert!(lines[0].starts_with(expected), "{}", lines[0]);
    let cause = "java.lang.IllegalStateException: boom";
    assert!(lines[0].contains(cause), "{}", lines[0]);
}

/// A real system terminated with the tasks, `(name, thrown, on_close)`, pending an hour away. Returns the names in the order
/// they ran, the errors published on its event stream and what `whenTerminated` got, which every observer must agree on.
fn terminate_with_pending(
    tasks: &[(&'static str, Option<Does>, bool)],
) -> (
    Vec<&'static str>,
    Vec<ErrorEvent>,
    Result<Terminated, TerminationError>,
) {
    let system = ActorSystem::create("closing").unwrap();
    let path = ActorPath::root(Address::local("pekko", "closing")).new_child("errors", 0);
    let errors = Arc::new(ErrorEvents(path, Mutex::default(), None));
    let events = system.event_stream();
    events.subscribe(&ActorRef(errors.clone()), Channel::Error);
    let order = Arc::new(Mutex::new(Vec::new()));
    for (name, does, on_close) in tasks.iter().cloned() {
        let seen = order.clone();
        let before = move || seen.lock().unwrap().push(name);
        let delay = nanos(Duration::from_secs(3600));
        let task = flow_task(on_close, before, does);
        let _ = system.scheduler().schedule_task(delay, task).unwrap();
    }
    let outcome = system.terminate().wait(WAIT).expect("close() is over");
    let again = system
        .when_terminated()
        .wait(WAIT)
        .expect("stays completed");
    assert_eq!(
        outcome.as_ref().err().map(ToString::to_string),
        again.as_ref().err().map(ToString::to_string)
    );
    let published = errors.1.lock().unwrap().clone();
    let ran = order.lock().unwrap().clone();
    (ran, published, outcome)
}

#[test]
fn closing_a_real_system_publishes_each_non_fatal_failure_and_no_scheduler_exception() {
    // TK1: the tasks of `SCH-RC-01`, without its `reports`, and the publication that `SCH-RC-03` of the oracle observes
    let root = Throwable::new("java.lang.RuntimeException", Some("root"));
    let boom = Throwable::illegal_state("boom").with_cause(root);
    let (mut ran, published, outcome) = terminate_with_pending(&[
        ("A", None, true),
        ("B", Some(Does::Panics(boom.clone())), true),
        // Q-SCH-17 (a): the task that Pekko ignores with a `SchedulerException` returns `Continue`
        ("C", None, true),
        ("D", None, true),
        ("E", None, false),
    ]);
    ran.sort_unstable();
    let ordinary_ran = ran.contains(&"E");
    ran.retain(|name| *name != "E");
    let scheduler_part = format!("ran=[{}] ordinaryRan={ordinary_ran}", ran.join(", "));
    let (compared, rest) = golden("SCH-RC-01").split_once(" reports=").unwrap();
    assert_eq!(scheduler_part, compared);
    assert!(rest.ends_with("terminated=true"), "{rest}");
    assert!(outcome.is_ok(), "{outcome:?}");

    let ignored = published
        .iter()
        .filter(|e| old(e.cause.as_ref()).is_a("org.apache.pekko.actor.SchedulerException"));
    let mut outcome = format!(
        "{scheduler_part} errors={} forSchedulerException={}",
        published.len(),
        ignored.count()
    );
    for event in &published {
        let message = event.message.as_deref().unwrap_or("null");
        let cause = old(event.cause.as_ref());
        outcome += &format!(" message={message} cause={cause}");
        if let Some(of_cause) = cause.cause() {
            outcome += &format!(" causeOfCause={of_cause}");
        }
    }
    // the source is the logger of the oracle's case; identity is equality of values in Rust, asserted below
    let observed = golden("SCH-RC-03")
        .replace(" source=SCH-RC-03", "")
        .replace(" sameInstance=true", "");
    assert_eq!(outcome, observed);
    assert_eq!(*old(published[0].cause.as_ref()), boom);
}

#[test]
fn closing_a_real_system_stops_running_tasks_after_a_break_as_pekko_does_after_an_interruption() {
    // TK2: `SCH-RC-02`, only what is the scheduler's: all three throw, so one runs whatever the order
    let (ran, published, outcome) = terminate_with_pending(&[
        ("I1", Some(Does::Breaks(interruption())), true),
        ("I2", Some(Does::Breaks(interruption())), true),
        ("I3", Some(Does::Breaks(interruption())), true),
    ]);
    let (compared, rest) = golden("SCH-RC-02").split_once(" reports=").unwrap();
    assert_eq!(format!("ranOfTasks={}/3", ran.len()), compared);
    let failure = outcome.expect_err("`whenTerminated` fails");
    assert_eq!(chain(&failure), recorded_termination_failure());
    let (reports, _) = rest.split_once(' ').unwrap();
    assert_eq!(published.len().to_string(), reports);
    assert_eq!(published.len(), 0, "{published:?}");
}

/// Each link of the failure of `whenTerminated` as the oracle prints it: `SimpleName[message]`. The class of the wrapper is written
/// here, by the test that compares with the oracle; the others are read from the text of the cause, `class: message`.
fn chain(failure: &TerminationError) -> String {
    let causes = std::iter::successors(std::error::Error::source(failure), |link| link.source())
        .map(|link| {
            let text = link.to_string();
            let (class, message) = text.split_once(": ").unwrap_or((&text, "null"));
            format!("{}[{message}]", class.rsplit('.').next().unwrap())
        });
    std::iter::once("ExecutionException[Boxed Exception]".to_owned())
        .chain(causes)
        .collect::<Vec<_>>()
        .join(" <- ")
}

/// What `whenTerminated` of `SCH-RC-02` holds. The first link the oracle prints is not part of it: it is what
/// `CompletableFuture.get` of the oracle adds around the failure.
fn recorded_termination_failure() -> &'static str {
    let (_, printed) = golden("SCH-RC-02")
        .split_once("terminated=failed <- ")
        .unwrap();
    printed.split_once(" <- ").unwrap().1
}

/// The `TerminationCallbacks` of a scheduler on manual time, with no callback registered, so that `provider_terminated` runs
/// on the calling thread, after `thrown` was left pending to run on close. Returns what `whenTerminated` got and the errors
/// published.
fn stop_after_provider(
    breaks: Throwable,
    provider: impl FnOnce(ActorRef) -> Result<Terminated, TerminationError>,
) -> (Result<Terminated, TerminationError>, Vec<ErrorEvent>) {
    let mut fixture = Fixture::new(0, 0, 32);
    let (_order, _guard) = pending_bodies(&fixture, &[("pending", Some(Does::Breaks(breaks)))]);
    let (_, time) = Driver::new(0);
    let executor = Arc::new(OnTheTimerThread(Arc::default()));
    let turns = TurnPolicy::new(1, Duration::ZERO);
    let dispatcher = Dispatcher::with_executor(executor, turns, time);
    let events = EventStream::new();
    let published = Arc::new(ErrorEvents(
        ActorPath::root(Address::local("pekko", "stop")),
        Mutex::default(),
        None,
    ));
    events.subscribe(&ActorRef(published.clone()), Channel::Error);
    let callbacks = TerminationCallbacks::new(dispatcher, fixture.scheduler.clone(), events);
    fixture.driver.close();
    callbacks.provider_terminated(provider(fixture.target.clone()));
    let outcome = callbacks.done().wait(Duration::ZERO).expect("completed");
    let errors = published.1.lock().unwrap().clone();
    (outcome, errors)
}

fn terminated_normally(actor: ActorRef) -> Result<Terminated, TerminationError> {
    Ok(Terminated {
        actor,
        existence_confirmed: true,
        address_terminated: true,
    })
}

#[test]
fn a_scheduler_stop_that_breaks_fails_when_terminated_with_the_original_cause() {
    // `ActorSystem.scala:1093,1193-1194,1354`: `andThen` does not catch an `InterruptedException`, so the future fails
    let (outcome, _published) = stop_after_provider(interruption(), terminated_normally);
    let failure = outcome.expect_err("`whenTerminated` fails");
    assert!(matches!(failure, TerminationError::SchedulerStopped(_)));
    assert_eq!(chain(&failure), recorded_termination_failure());
    let cause = std::error::Error::source(&failure).expect("the cause is its source");
    assert_eq!(cause.to_string(), interruption().to_string());
    // the link `CompletableFuture.get` of the oracle adds spells the wrapper's class in full; the test writes it
    let (_, printed) = golden("SCH-RC-02")
        .split_once("terminated=failed <- ExecutionException[")
        .unwrap();
    let (recorded, _) = printed.split_once(']').unwrap();
    assert_eq!(
        "java.util.concurrent.ExecutionException: Boxed Exception",
        recorded
    );
}

#[test]
fn a_scheduler_stop_that_breaks_publishes_no_error_event() {
    // the failure goes to `whenTerminated`, not to `reportFailure` of the dispatcher: `SCH-RC-02` has `reports=0`
    let (_outcome, published) = stop_after_provider(interruption(), terminated_normally);
    assert_eq!(published.len(), 0, "{published:?}");
}

#[test]
fn a_scheduler_stop_that_breaks_replaces_a_failure_the_provider_already_had() {
    // `ActorSystem.scala:1354`: what `andThen` does not catch is the result of the future, whatever it held before
    let (outcome, _published) = stop_after_provider(interruption(), |_| {
        let guardian = crate::actor::cell::thrown(Throwable::illegal_state("guardian failed"));
        Err(TerminationError::guardian_failed(guardian))
    });
    let failure = outcome.expect_err("`whenTerminated` fails");
    assert!(matches!(failure, TerminationError::SchedulerStopped(_)));
    let cause = std::error::Error::source(&failure).expect("the cause is its source");
    assert_eq!(cause.to_string(), interruption().to_string());
}

/// What `close()` left of the scenario of `SCH-TR-02`.
struct FailedClose {
    closed: Result<(), CloseError>,
    /// What ran, sorted as the oracle prints it.
    ran: Vec<&'static str>,
    on_the_caller: bool,
    /// `P`, then `O`.
    left: [Cancellable; 2],
    /// Receives once the timer thread ended.
    ended: Receiver<()>,
}

type Runs = Arc<Mutex<Vec<(&'static str, Option<String>)>>>;

/// `K1` ends the timer thread once `close()` has begun, with a task in each place `clearAll` may or may not look at.
fn fail_once_close_has_begun(fixture: &Fixture) -> FailedClose {
    let runs: Runs = Arc::default();
    let recorded = |name, on_close| recording(&runs, name, on_close);
    let schedule = |ticks: u32, task| fixture.schedule_task(nanos(STEP * ticks), task);
    let apart = schedule(5, recorded("P", true));
    let (started, running) = channel();
    let (scheduler, queued) = (fixture.scheduler.clone(), recorded("Q", true));
    let (ended_tx, ended) = channel();
    let run = move || {
        UNTIL_THE_THREAD_ENDS.with(|slot| *slot.borrow_mut() = Some(OnDrop(ended_tx)));
        scheduler.schedule_task(nanos(STEP), queued).unwrap();
        started.send(()).unwrap();
        until_closing(&scheduler);
        throw(Throwable::new("java.lang.RuntimeException", Some("root-1")));
    };
    let killer = InternalTask {
        run: Box::new(move || {
            run();
            ControlFlow::Continue(())
        }),
        report_failure: Box::new(|cause| {
            throw(Throwable::illegal_state("killer-1").with_cause(old(Some(&cause)).clone()))
        }),
        on_close: false,
    };
    schedule(1, killer);
    schedule(1, recorded("R", true));
    schedule(2, recorded("F", true));
    let ordinary = schedule(2, recorded("O", false));
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.driver.wake_up(STEP);
    running.recv_timeout(WAIT).expect("K1 runs");
    let closed = fixture.scheduler.close();
    let runs = runs.lock().unwrap();
    let mut ran: Vec<&str> = runs.iter().map(|(name, _)| *name).collect();
    ran.sort_unstable();
    FailedClose {
        closed,
        ran,
        on_the_caller: runs.iter().all(|(_, thread)| *thread == thread_name()),
        left: [apart, ordinary],
        ended,
    }
}

/// An internal task that records its name and the thread it runs on.
fn recording(runs: &Runs, name: &'static str, on_close: bool) -> InternalTask {
    let seen = runs.clone();
    let body = move || seen.lock().unwrap().push((name, thread_name()));
    task(on_close, body, &channel().0)
}

/// What the Pekko 2.0.0 JVM printed for `SCH-TR-*`, up to its evidence, with the address of the manual scheduler.
fn recovery_golden(id: &str) -> String {
    let (compared, _) = golden(id).split_once(" | evidence: ").unwrap();
    compared.replace("(recovery)", "(manual)")
}

/// How `close()` ended, as `SchedulerOracle.closeScheduler` prints it.
fn close_line(closed: &Result<(), CloseError>) -> String {
    match closed {
        Ok(()) => "ok".to_owned(),
        // the JVM class of the timeout is written here, by the test that compares with the oracle
        Err(error @ CloseError::TimedOut(_)) => format!("ERR TimeoutException [{error}]"),
        Err(error) => format!("ERR {error}"),
    }
}

/// `SchedulerOracle.Recovery.handle`; it cancels the task.
fn handle_line(name: &str, handle: &Cancellable) -> String {
    format!(
        "{name} isCancelled={} cancel={} isCancelled={} cancel={} isCancelled={}",
        handle.is_cancelled(),
        handle.cancel(),
        handle.is_cancelled(),
        handle.cancel(),
        handle.is_cancelled()
    )
}

/// The errors of `SchedulerOracle.Recovery.report`, for a timer thread that `K1` ended.
fn errors_line(published: &[ErrorEvent]) -> String {
    let root = Throwable::new("java.lang.RuntimeException", Some("root-1"));
    let thrown = Throwable::illegal_state("killer-1").with_cause(root);
    let mut line = format!("errors={}", published.len());
    for event in published {
        let (cause, message) = (
            old(event.cause.as_ref()),
            event.message.as_deref().unwrap_or("null"),
        );
        let of_cause = cause.cause().map_or("none".to_owned(), ToString::to_string);
        line += &format!(
            " [source={} class={} message={} cause={cause} causeOfCause={of_cause} sameInstance={}]",
            event.log_source,
            event.log_class,
            message.replace('\u{2019}', "\\u2019"),
            *cause == thrown
        );
    }
    line
}

/// The compared part of a `SCH-TR` line for what `close()` left, with `before_errors` between the handles and the errors.
fn closing_line(fixture: &Fixture, failed: &FailedClose, before_errors: &str) -> String {
    let error = failed.closed.as_ref().err().map(ToString::to_string);
    let mut line = format!(
        "ranOnClose=[{}] onTheCaller={} close={}",
        failed.ran.join(", "),
        failed.on_the_caller,
        error.as_deref().unwrap_or("ok")
    );
    for (name, handle) in ["P", "O"].iter().zip(&failed.left) {
        line += &format!(" | {}", handle_line(name, handle));
    }
    let published = fixture.error_events.1.lock().unwrap().clone();
    line + before_errors + &format!(" | {}", errors_line(&published))
}

#[test]
fn a_timer_thread_that_fails_once_close_has_begun_hands_over_what_is_pending() {
    // `LightArrayRevolverScheduler.scala:307-327`, `SCH-TR-02`
    let fixture = Fixture::new(0, 0, 4);
    let failed = fail_once_close_has_begun(&fixture);
    let line = closing_line(&fixture, &failed, "");
    let (compared, _) = golden("SCH-TR-02").split_once(" | evidence: ").unwrap();
    assert_eq!(line, compared.replace("(recovery)", "(manual)"));
}

/// Holds the start of an actor made by `actorOf`: its mailbox is made by `point` on the guardian's turn, so until the gate
/// opens the reference is still unstarted (`RepointableActorRef.scala:112-135`). `actorOf` itself never makes the mailbox, the
/// props name its type.
struct StartGate {
    opened: Mutex<bool>,
    changed: Condvar,
}

impl StartGate {
    fn closed() -> Arc<StartGate> {
        Arc::new(StartGate {
            opened: Mutex::new(false),
            changed: Condvar::new(),
        })
    }

    fn open(&self) {
        *self.opened.lock().unwrap() = true;
        self.changed.notify_all();
    }

    fn hold(&self) {
        let opened = self.opened.lock().unwrap();
        drop(self.changed.wait_while(opened, |opened| !*opened).unwrap());
    }
}

/// Opens its gate when the test ends, also by a failure, so that the guardian is never left holding.
struct OpensOnDrop(Arc<StartGate>);

impl Drop for OpensOnDrop {
    fn drop(&mut self) {
        self.0.open();
    }
}

/// A user's queue that takes nothing: it throws what it holds, or panics plainly.
struct RefusingQueue(Option<Throwable>, Option<Arc<StartGate>>);

impl MessageQueue for RefusingQueue {
    fn enqueue(&self, _receiver: &ActorRef, _envelope: Envelope) -> bool {
        match &self.0 {
            Some(thrown) => throw(thrown.clone()),
            None => panic!("enqueue fails"),
        }
    }
    fn dequeue(&self) -> Option<Envelope> {
        None
    }
    fn number_of_messages(&self) -> usize {
        0
    }
    fn has_messages(&self) -> bool {
        false
    }
    fn clean_up(&self, _owner: &ActorRef, _dead_letters: &dyn MessageQueue) {}
}

impl MailboxType for RefusingQueue {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        if let Some(gate) = &self.1 {
            gate.hold();
        }
        Box::new(RefusingQueue(self.0.clone(), None))
    }
}

/// Hands each `ErrorEvent` it receives to the test over a channel, with the name of the thread that published it, so that
/// the test waits for the report instead of polling.
struct ReportedEvents(ActorPath, Mutex<Sender<(ErrorEvent, Option<String>)>>);

impl InternalActorRef for ReportedEvents {
    fn path(&self) -> &ActorPath {
        &self.0
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        if let Some(event) = msg.downcast_ref::<ErrorEvent>() {
            self.1
                .lock()
                .unwrap()
                .send((event.clone(), thread_name()))
                .ok();
        }
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

/// The name of the timer thread of the scheduler of `Fixture`.
const TIMER_THREAD: &str = "manual-scheduler-1";

/// The two failures of a subscriber's queue that its cell absorbs, and what each is reported as (`Dispatch.scala:136-148`).
fn absorbed_failures() -> [(Option<Throwable>, &'static str); 2] {
    [
        (None, "swallowing exception during message send"),
        (
            Some(interruption()),
            "swallowing exception during message send",
        ),
    ]
}

/// Waits until `point` has made the real cell, handed it what was sent while the reference was unstarted, and installed it
/// (`replaceWith`'s `finally { swapCell(cell) }`, `RepointableActorRef.scala:112-135`): `is_started` turns true only then.
/// A bounded wait for a state, as `until_closing`.
fn until_started(subscriber: &ActorRef) {
    let reference = subscriber
        .0
        .as_repointable()
        .expect("made by an asynchronous `actorOf`");
    let deadline = Instant::now() + WAIT;
    while !reference.is_started() {
        assert!(Instant::now() < deadline, "the subscriber is installed");
        std::thread::yield_now();
    }
}

/// A subscriber of `Error` events whose queue refuses everything, in a system of its own whose `Error` events the test reads.
struct RefusingSubscriber {
    /// Declared first so that it is dropped, and the gate opened, before the system is.
    _opens_at_the_end: Option<OpensOnDrop>,
    system: ActorSystem,
    subscriber: ActorRef,
    reported: Receiver<(ErrorEvent, Option<String>)>,
}

impl RefusingSubscriber {
    fn new(thrown: Option<Throwable>, gate: Option<Arc<StartGate>>) -> RefusingSubscriber {
        let system = ActorSystem::create("subscriber").unwrap();
        let path = ActorPath::root(Address::local("pekko", "subscriber"));
        let (reported_tx, reported) = channel();
        let reports = Arc::new(ReportedEvents(path, Mutex::new(reported_tx)));
        system
            .event_stream()
            .subscribe(&ActorRef(reports), Channel::Error);
        let opens_at_the_end = gate.clone().map(OpensOnDrop);
        let props = Props::new(|| Forward(Mutex::new(channel().0)))
            .with_mailbox(RefusingQueue(thrown, gate));
        let subscriber = system.actor_of(props).unwrap();
        RefusingSubscriber {
            _opens_at_the_end: opens_at_the_end,
            system,
            subscriber,
            reported,
        }
    }

    /// Waits until `point` has made the real cell, handed it what was sent while the reference was unstarted, and installed it
    /// (`replaceWith`'s `finally { swapCell(cell) }`, `RepointableActorRef.scala:112-135`): `is_started` turns true only then.
    /// A bounded wait for a state, as `until_closing`.
    fn until_started(&self) {
        until_started(&self.subscriber);
    }

    /// The report is the one of the subscriber's own failure: its exact message and the source it is attributed to.
    fn assert_is_its_report(&self, event: &ErrorEvent, report: &str) {
        assert_eq!(
            (event.message.as_deref(), event.log_source.as_str()),
            (Some(report), self.subscriber.path().to_string().as_str())
        );
    }

    /// The system ends within the bound and successfully, and only then is the absence of a second report asserted.
    fn assert_no_second_report(self, report: &str) {
        let terminated = self.system.terminate().wait(WAIT);
        terminated
            .expect("the system terminates within the bound")
            .expect("the system terminates successfully");
        // the sender is held by the event stream, so an empty channel is "no second report", not a disconnection
        let after_termination = self.reported.try_recv().map(|(event, _)| event.message);
        assert_eq!(
            after_termination,
            Err(TryRecvError::Empty),
            "{report}: exactly one report"
        );
    }
}

/// Contract A, an unstarted subscriber. `L1` is published by the timer thread while the reference is still unstarted: the
/// reference queues it, so no report exists. Once the guardian points the reference, the queued `L1` is handed to the real
/// cell on the guardian's turn, the enqueue fails there and the report is made there, which the test awaits.
#[test]
fn a_non_fatal_failure_of_a_subscriber_does_not_change_the_hand_over() {
    // `Dispatch.scala:136-148`: the cell of the subscriber absorbs it. Upstream source evidence: no golden covers it.
    // `RepointableActorRef.scala:112-135`: `pre_start` does not show that the reference was pointed.
    for (thrown, report) in absorbed_failures() {
        let fixture = Fixture::new(0, 0, 4);
        let gate = StartGate::closed();
        let refusing = RefusingSubscriber::new(thrown, Some(gate.clone()));
        fixture
            .events
            .subscribe(&refusing.subscriber, Channel::Error);
        let failed = fail_once_close_has_begun(&fixture);
        let handed_over = (failed.closed, failed.ran);
        assert_eq!(handed_over, (Ok(()), vec!["F", "Q", "R"]), "{report}");
        let before_opening = refusing.reported.try_recv().map(|(event, _)| event.message);
        assert_eq!(
            before_opening,
            Err(TryRecvError::Empty),
            "{report}: no report while unstarted"
        );
        gate.open();
        // positive control: without it the test would pass with a queue that never failed
        let (event, thread) = refusing
            .reported
            .recv_timeout(WAIT)
            .expect("the subscriber reports its failure");
        refusing.assert_is_its_report(&event, report);
        assert_ne!(thread.as_deref(), Some(TIMER_THREAD), "{report}");
        refusing.assert_no_second_report(report);
    }
}

/// Contract B, a started subscriber. `L1` is published by the timer thread to a reference that is installed, so the enqueue fails
/// on the timer thread, which reports it before it stops, and `close()` waits for the timer thread (`LightArrayRevolverScheduler
/// .scala:307-327`, `Dispatch.scala:172-179`, `AbstractDispatcher.scala:91-103`). Nothing is awaited: the report is there when
/// `close()` returns.
#[test]
fn a_non_fatal_failure_of_a_started_subscriber_is_reported_before_close_returns() {
    for (thrown, report) in absorbed_failures() {
        let fixture = Fixture::new(0, 0, 4);
        let refusing = RefusingSubscriber::new(thrown, None);
        refusing.until_started();
        fixture
            .events
            .subscribe(&refusing.subscriber, Channel::Error);
        let failed = fail_once_close_has_begun(&fixture);
        let handed_over = (failed.closed, failed.ran);
        assert_eq!(handed_over, (Ok(()), vec!["F", "Q", "R"]), "{report}");
        let (event, thread) = refusing
            .reported
            .try_recv()
            .expect("the report is made before close() returns");
        refusing.assert_is_its_report(&event, report);
        assert_eq!(thread.as_deref(), Some(TIMER_THREAD), "{report}");
        refusing.assert_no_second_report(report);
    }
}

/// A subscriber with no cell lets `thrown` out of the publication of `L1`. Upstream source evidence, no golden: no `try`
/// around `log.error` (`LightArrayRevolverScheduler.scala:310-311`); `FunctionRef.!` catches nothing (`ActorRef.scala:868-873`).
fn close_times_out_when_thrown(thrown: Throwable) -> String {
    let fixture = Fixture::with(0, 0, 4, STEP, Duration::from_millis(250));
    let path = ActorPath::root(Address::local("pekko", "manual")).new_child("thrower", 0);
    let thrower = Arc::new(ErrorEvents(path, Mutex::default(), Some(thrown)));
    let subscriber = ActorRef(thrower.clone());
    fixture.events.subscribe(&subscriber, Channel::Error);
    let failed = fail_once_close_has_begun(&fixture);
    let timed_out = CloseError::TimedOut(Duration::from_millis(250));
    assert_eq!(failed.closed, Err(timed_out));
    assert_eq!(thrower.1.lock().unwrap().len(), 1, "L1 reached it");
    assert!(failed.ran.is_empty(), "{:?}", failed.ran);
    assert_eq!(
        failed.left.each_ref().map(Cancellable::is_cancelled),
        [false; 2]
    );
    let second = fixture.scheduler.close();
    failed
        .ended
        .recv_timeout(WAIT)
        .expect("the timer thread ends");
    let published = thrower.1.lock().unwrap().clone();
    format!(
        "close={} | second close={} | L1 received={} | timer=ended | ran=[{}] | {} | {} | {}",
        close_line(&failed.closed),
        close_line(&second),
        timer_failures(&published),
        failed.ran.join(", "),
        handle_line("P", &failed.left[0]),
        handle_line("O", &failed.left[1]),
        errors_line(&published)
    )
}

#[test]
fn a_fatal_failure_of_a_subscriber_leaves_close_waiting_until_it_times_out() {
    let fatal = Throwable::new("java.lang.OutOfMemoryError", Some("fatal"));
    let fatal = fatal.with_superclasses(["java.lang.VirtualMachineError"]);
    let line = close_times_out_when_thrown(fatal);
    assert_eq!(line, recovery_golden("SCH-TR-07 "));
}

#[test]
fn a_non_fatal_failure_that_leaves_the_publication_leaves_close_waiting_until_it_times_out() {
    let plain = Throwable::new("java.lang.RuntimeException", Some("plain"));
    let line = close_times_out_when_thrown(plain);
    assert_eq!(line, recovery_golden("SCH-TR-06 "));
}

#[test]
fn a_publication_failure_before_close_is_asked_times_out_the_first_close_and_not_the_second() {
    // `LightArrayRevolverScheduler.scala:309-311`: what leaves `log.error` skips `stopped.get`, so no thread replaces this one
    // and `stopped` stays unset; `:255-265`: the first `close()` awaits a promise nobody completes, a later one gets `Nil`
    let fixture = Fixture::with(0, 0, 4, STEP, Duration::from_millis(250));
    let path = ActorPath::root(Address::local("pekko", "manual")).new_child("thrower", 0);
    let thrown = Throwable::new("java.lang.RuntimeException", Some("plain"));
    let thrower = Arc::new(ErrorEvents(path, Mutex::default(), Some(thrown)));
    let subscriber = ActorRef(thrower.clone());
    fixture.events.subscribe(&subscriber, Channel::Error);
    let (ended_tx, ended) = channel();
    let run = move || {
        UNTIL_THE_THREAD_ENDS.with(|slot| *slot.borrow_mut() = Some(OnDrop(ended_tx)));
        throw(Throwable::new("java.lang.RuntimeException", Some("root-1")));
    };
    let killer = InternalTask {
        run: Box::new(move || {
            run();
            ControlFlow::Continue(())
        }),
        report_failure: Box::new(|cause| throw(old(Some(&cause)).clone())),
        on_close: false,
    };
    fixture.schedule_task(nanos(STEP), killer);
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.driver.wake_up(STEP);
    // no `close()` yet: the timer thread has to be gone before the first one
    ended.recv_timeout(WAIT).expect("the timer thread ends");
    let never_stopped = CloseError::TimedOut(Duration::from_millis(250));
    assert_eq!(fixture.scheduler.close(), Err(never_stopped));
    assert_eq!(thrower.1.lock().unwrap().len(), 1, "L1 reached it");
    assert_eq!(fixture.scheduler.close(), Ok(()));
}

#[test]
fn a_failure_before_any_close_leaves_the_scheduler_as_in_pekko() {
    // `LightArrayRevolverScheduler.scala:255-265,307-327`, `SCH-TR-05`
    let fixture = Fixture::with(0, 0, 4, STEP, Duration::from_millis(250));
    let path = ActorPath::root(Address::local("pekko", "manual")).new_child("thrower", 0);
    let plain = Throwable::new("java.lang.RuntimeException", Some("plain"));
    let thrower = Arc::new(ErrorEvents(path, Mutex::default(), Some(plain)));
    let subscriber = ActorRef(thrower.clone());
    fixture.events.subscribe(&subscriber, Channel::Error);
    let runs: Runs = Arc::default();
    let (ended_tx, ended) = channel();
    let run = move || {
        UNTIL_THE_THREAD_ENDS.with(|slot| *slot.borrow_mut() = Some(OnDrop(ended_tx)));
        throw(Throwable::new("java.lang.RuntimeException", Some("root-1")));
    };
    let killer = InternalTask {
        run: Box::new(move || {
            run();
            ControlFlow::Continue(())
        }),
        report_failure: Box::new(|cause| {
            throw(Throwable::illegal_state("killer-1").with_cause(old(Some(&cause)).clone()))
        }),
        on_close: false,
    };
    fixture.schedule_task(nanos(STEP), killer);
    let apart = fixture.schedule_task(nanos(STEP * 5), recording(&runs, "P", true));
    let ordinary = fixture.schedule_task(nanos(STEP * 2), recording(&runs, "O", false));
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.driver.wake_up(STEP);
    ended.recv_timeout(WAIT).expect("the timer thread ends");
    let late = recording(&runs, "late", false);
    let late = match fixture.scheduler.schedule_task(nanos(STEP), late) {
        Ok(_) => "accepted".to_owned(),
        Err(refused) => format!("ERR {refused:?}"),
    };
    let first = fixture.scheduler.close();
    let second = fixture.scheduler.close();
    let published = thrower.1.lock().unwrap().clone();
    let ran: Vec<&str> = runs.lock().unwrap().iter().map(|(name, _)| *name).collect();
    let line = format!(
        "timer=ended | late={late} | first close={} | second close={} | L1 received={} | ran=[{}] | {} | {} | {}",
        close_line(&first),
        close_line(&second),
        timer_failures(&published),
        ran.join(", "),
        handle_line("P", &apart),
        handle_line("O", &ordinary),
        errors_line(&published)
    );
    assert_eq!(line, recovery_golden("SCH-TR-05 "));
}

#[test]
fn close_hands_over_the_wheel_and_then_the_queue_in_the_order_of_pekko() {
    // `LightArrayRevolverScheduler.scala:274-282`, `SCH-TR-10`: `ran` is compared as it ran
    let fixture = Fixture::new(0, 0, 4);
    let runs: Runs = Arc::default();
    let schedule = |ticks: u32, name| {
        fixture.schedule_task(nanos(STEP * ticks), recording(&runs, name, true));
    };
    schedule(2, "F");
    schedule(4, "Y");
    let (started, running) = channel();
    let scheduler = fixture.scheduler.clone();
    let queued = [recording(&runs, "Q1", true), recording(&runs, "Q2", true)];
    let run = move || {
        for task in queued {
            scheduler.schedule_task(nanos(STEP), task).unwrap();
        }
        started.send(()).unwrap();
        until_closing(&scheduler);
        throw(Throwable::new("java.lang.RuntimeException", Some("root-1")));
    };
    let killer = InternalTask {
        run: Box::new(move || {
            run();
            ControlFlow::Continue(())
        }),
        report_failure: Box::new(|cause| {
            throw(Throwable::illegal_state("killer-1").with_cause(old(Some(&cause)).clone()))
        }),
        on_close: false,
    };
    fixture.schedule_task(nanos(STEP), killer);
    schedule(1, "R1");
    schedule(3, "W");
    schedule(1, "R2");
    fixture.driver.wake_up_expecting(STEP, STEP);
    fixture.driver.wake_up(STEP);
    running.recv_timeout(WAIT).expect("K1 runs");
    let closed = fixture.scheduler.close();
    let runs = runs.lock().unwrap();
    let ran: Vec<&str> = runs.iter().map(|(name, _)| *name).collect();
    let published = fixture.error_events.1.lock().unwrap().clone();
    let line = format!(
        "ran=[{}] onTheCaller={} close={} | {}",
        ran.join(", "),
        runs.iter().all(|(_, thread)| *thread == thread_name()),
        close_line(&closed),
        errors_line(&published)
    );
    assert_eq!(line, recovery_golden("SCH-TR-10 "));
}

/// A user's mailbox type whose queue throws `thrown` only when handed `L1`, counting those attempts in `attempts`.
#[derive(Clone)]
struct FailsOnTimerFailure {
    thrown: Throwable,
    attempts: Arc<AtomicUsize>,
}

struct FailsOnTimerFailureQueue(FailsOnTimerFailure, Box<dyn MessageQueue>);

impl MessageQueue for FailsOnTimerFailureQueue {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        let event = envelope.message.downcast_ref::<ErrorEvent>();
        let from_the_system = event.is_some_and(|e| {
            e.log_source
                .starts_with("org.apache.pekko.actor.ActorSystemImpl")
        });
        let timer_thread_message = Some("exception on LARS\u{2019} timer thread");
        let l1 =
            from_the_system && event.is_some_and(|e| e.message.as_deref() == timer_thread_message);
        if l1 {
            self.0.attempts.fetch_add(1, Ordering::SeqCst);
            throw(self.0.thrown.clone());
        }
        self.1.enqueue(receiver, envelope)
    }
    fn dequeue(&self) -> Option<Envelope> {
        self.1.dequeue()
    }
    fn number_of_messages(&self) -> usize {
        self.1.number_of_messages()
    }
    fn has_messages(&self) -> bool {
        self.1.has_messages()
    }
    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue) {
        self.1.clean_up(owner, dead_letters);
    }
}

impl MailboxType for FailsOnTimerFailure {
    fn create(&self, dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        let rest = MailboxType::create(&UnboundedMailbox, dead_letters);
        Box::new(FailsOnTimerFailureQueue(self.clone(), rest))
    }
}

/// The scenario of `SCH-TR-08` and `SCH-TR-09`: the queue of the subscriber `thrower` throws `thrown` when handed `L1`.
fn compare_with_a_failing_queue(id: &str, thrown: Throwable) {
    let fixture = Fixture::new(0, 0, 4);
    let system = ActorSystem::create("subscriber").unwrap();
    let path = ActorPath::root(Address::local("pekko", "subscriber"));
    let reports = Arc::new(ErrorEvents(path, Mutex::default(), None));
    let events = system.event_stream();
    events.subscribe(&ActorRef(reports.clone()), Channel::Error);
    let attempts = Arc::new(AtomicUsize::new(0));
    let mailbox = FailsOnTimerFailure {
        thrown,
        attempts: attempts.clone(),
    };
    let props = Props::new(|| Forward(Mutex::new(channel().0))).with_mailbox(mailbox);
    let subscriber = system.actor_of_named(props, "thrower").unwrap();
    until_started(&subscriber); // so that `L1` is enqueued, and fails, on the timer thread
    fixture.events.subscribe(&subscriber, Channel::Error);
    let failed = fail_once_close_has_begun(&fixture);
    let enqueued = format!(" | enqueued L1={}", attempts.load(Ordering::SeqCst));
    let mut line = closing_line(&fixture, &failed, &enqueued);
    let mut said = reports.1.lock().unwrap().clone();
    said.retain(|event| event.log_source.ends_with("/user/thrower"));
    line += &format!(" | dispatch={}", said.len());
    for event in &said {
        let cause = old(event.cause.as_ref());
        let of_cause = cause.cause().map_or("none".to_owned(), ToString::to_string);
        // Pekko tells an interrupted send apart in the sentence; here the cause does
        let message = match cause.class() {
            "java.lang.InterruptedException" => Some("interrupted during message send"),
            _ => event.message.as_deref(),
        };
        line += &format!(
            " [source={} message={} cause={cause} causeOfCause={of_cause}]",
            event.log_source,
            message.unwrap_or("null"),
        );
    }
    let terminated = system.terminate().wait(WAIT);
    assert!(matches!(terminated, Some(Ok(_))), "{terminated:?}");
    let (compared, _) = golden(id).split_once(" | evidence: ").unwrap();
    let expected = compared
        .replace("(recovery)", "(manual)")
        .replace("source=pekko://recovery/", "source=pekko://subscriber/");
    assert_eq!(line, expected, "{id}");
}

#[test]
fn a_subscriber_whose_queue_fails_on_the_timer_failure_is_reported_as_in_pekko() {
    // `dungeon/Dispatch.scala` `handleException`, `SCH-TR-08`
    let thrown = Throwable::new("java.lang.RuntimeException", Some("enqueue fails"));
    compare_with_a_failing_queue("SCH-TR-08", thrown);
}

#[test]
fn a_subscriber_whose_queue_is_interrupted_on_the_timer_failure_is_reported_as_in_pekko() {
    // `dungeon/Dispatch.scala` `handleException`, `SCH-TR-09`
    compare_with_a_failing_queue("SCH-TR-09", interruption());
}
