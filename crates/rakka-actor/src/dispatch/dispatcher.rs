// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala and actor/src/main/scala/org/apache/pekko/dispatch/Mailbox.scala (Apache-2.0).
//! The default dispatcher: an executor that runs mailboxes (by default a fixed pool of threads).
//! (Pekko's default is a fork-join pool with `parallelism-min = 8`; scheduling policy is not observable.)

use crate::actor::cell::ActorCell;
use crate::dispatch::turn::TurnPolicy;
use crate::util::clock::Clock;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

/// `java.util.concurrent.RejectedExecutionException`: the executor did not accept the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rejected;

/// The part of `ExecutorService` the dispatcher uses: run one mailbox turn, or refuse. A seam so that tests can make the executor
/// fail deterministically; the dispatcher's own pool is the only implementation outside tests.
pub(crate) trait Executor: Send + Sync {
    /// `executorService.execute(mailbox)`.
    fn execute(&self, cell: Arc<ActorCell>) -> Result<(), Rejected>;
    /// `executionContext.execute(runnable)`: a task that is not a mailbox turn. The test doubles run no such task.
    fn run(&self, _task: Task) -> Result<(), Rejected> {
        Err(Rejected)
    }
    /// Lets the workers finish what is queued and exit; later `execute` calls are rejected.
    fn shutdown(&self);
    /// Whether `shutdown` ran, for the tests that check a system cleaned up its threads.
    #[cfg(test)]
    fn is_shut_down(&self) -> bool {
        false
    }
}

pub(crate) type Task = Box<dyn FnOnce() + Send>;

enum Job {
    Mailbox(Arc<ActorCell>),
    Task(Task),
}

/// The state of a pool, under one mutex. A `true` from `push` or `pop` obliges the caller to notify one sleeper. Only one
/// notification is on its way at a time, because waking a thread costs far more than a mailbox turn: whenever the lock is
/// free, no job waits, or no worker sleeps, or one is waking (it notifies the next if jobs remain).
pub(crate) struct RunQueue<T> {
    jobs: VecDeque<T>,
    workers: usize,
    sleepers: usize,
    waking: bool,
    pub(crate) closed: bool,
}

impl<T> RunQueue<T> {
    pub(crate) fn new(workers: usize) -> Self {
        let (jobs, sleepers, waking, closed) = Default::default();
        RunQueue {
            jobs,
            workers,
            sleepers,
            waking,
            closed,
        }
    }

    /// Queues `job`; a closed queue hands it back, so that the caller drops it outside the lock.
    pub(crate) fn push(&mut self, job: T) -> Result<bool, T> {
        if self.closed {
            return Err(job);
        }
        self.jobs.push_back(job);
        Ok(self.claim_wake())
    }

    pub(crate) fn pop(&mut self) -> Option<(T, bool)> {
        let job = self.jobs.pop_front()?;
        Some((job, self.claim_wake()))
    }

    fn claim_wake(&mut self) -> bool {
        let wake = !self.waking && self.sleepers > 0 && !self.jobs.is_empty();
        self.waking |= wake;
        wake
    }

    /// The calling worker is about to wait, or (`wake_up`) stopped waiting, notified or not.
    pub(crate) fn sleep(&mut self) {
        self.sleepers += 1;
    }

    pub(crate) fn wake_up(&mut self) {
        self.sleepers -= 1;
        self.waking = false;
    }

    /// A worker thread died. With none left the queue closes and gives back what nobody will run.
    pub(crate) fn lose_worker(&mut self) -> VecDeque<T> {
        self.workers -= 1;
        if self.workers > 0 {
            return VecDeque::new();
        }
        self.closed = true;
        std::mem::take(&mut self.jobs)
    }
}

struct SharedQueue {
    queue: Mutex<RunQueue<Job>>,
    notified: Condvar,
}

impl SharedQueue {
    /// Waits for the next job; `None` once the queue is closed and empty.
    fn next_job(&self) -> Option<Job> {
        let mut queue = self.queue.lock().unwrap();
        loop {
            if let Some((job, wake)) = queue.pop() {
                drop(queue);
                if wake {
                    self.notified.notify_one();
                }
                return Some(job);
            }
            if queue.closed {
                return None;
            }
            queue.sleep();
            queue = self.notified.wait(queue).unwrap();
            queue.wake_up();
        }
    }
}

/// Held by a worker thread: only a panic ends one before the queue is closed and empty.
struct Worker(Arc<SharedQueue>);

impl Drop for Worker {
    fn drop(&mut self) {
        if thread::panicking() {
            // dropped after the lock is released: the `Drop` of a job may submit another one
            let abandoned = self.0.queue.lock().unwrap().lose_worker();
            drop(abandoned);
        }
    }
}

/// Creates one worker thread.
pub(crate) fn spawn_worker(thread: thread::Builder, work: Task) -> std::io::Result<()> {
    #[cfg(test)]
    if spawn_faults::refuses() {
        return Err(std::io::Error::other("no more threads"));
    }
    thread.spawn(work).map(drop)
}

/// Makes [`spawn_worker`] fail on the calling thread, so that a test needs no thread limit of the process.
#[cfg(test)]
pub(crate) mod spawn_faults {
    use std::cell::Cell;

    thread_local! {
        static ALLOWED: Cell<Option<usize>> = const { Cell::new(None) };
    }

    /// Only `allowed` more workers can be created by this thread; `None` is no limit.
    pub(crate) fn allow(allowed: Option<usize>) {
        ALLOWED.set(allowed);
    }

    pub(super) fn refuses() -> bool {
        match ALLOWED.get() {
            Some(0) => true,
            Some(left) => {
                ALLOWED.set(Some(left - 1));
                false
            }
            None => false,
        }
    }
}

/// A fixed pool of threads fed by an unbounded queue. It rejects only once it has been shut down, like a Java pool does.
pub(crate) struct ThreadPool {
    shared: Arc<SharedQueue>,
}

impl ThreadPool {
    #[cfg(test)]
    pub(crate) fn start(system_name: &str, parallelism: usize) -> ThreadPool {
        Self::start_spawning(system_name, parallelism, spawn_worker).expect("worker threads")
    }

    /// A pool whose threads `spawn` creates. A thread that cannot be created is the error.
    pub(crate) fn start_spawning(
        system_name: &str,
        parallelism: usize,
        mut spawn: impl FnMut(thread::Builder, Task) -> std::io::Result<()>,
    ) -> std::io::Result<ThreadPool> {
        let parallelism = parallelism.max(1);
        // built before any thread: if a spawn fails, it is dropped and the started workers exit
        let pool = ThreadPool {
            shared: Arc::new(SharedQueue {
                queue: Mutex::new(RunQueue::new(parallelism)),
                notified: Condvar::new(),
            }),
        };
        for i in 0..parallelism {
            let worker = Worker(pool.shared.clone());
            let thread = thread::Builder::new()
                .name(format!("{system_name}-pekko.actor.default-dispatcher-{i}"));
            let work = move || {
                let worker = worker; // the whole guard lives as long as the thread
                while let Some(job) = worker.0.next_job() {
                    match job {
                        Job::Mailbox(cell) => ActorCell::run_mailbox(&cell),
                        // a task that panics (a `Drop` of the user) must not take the thread with it
                        Job::Task(task) => drop(catch_unwind(AssertUnwindSafe(task))),
                    }
                }
            };
            spawn(thread, Box::new(work))?;
        }
        Ok(pool)
    }

    #[cfg(test)]
    pub(crate) fn sleeping_workers(&self) -> usize {
        self.shared.queue.lock().unwrap().sleepers
    }
}

impl ThreadPool {
    fn submit(&self, job: Job) -> Result<(), Rejected> {
        // the lock is released at the end of this statement, before a refused job is dropped
        let pushed = self.shared.queue.lock().unwrap().push(job);
        let wake = pushed.map_err(|_refused| Rejected)?;
        if wake {
            self.shared.notified.notify_one();
        }
        Ok(())
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Executor for ThreadPool {
    fn execute(&self, cell: Arc<ActorCell>) -> Result<(), Rejected> {
        self.submit(Job::Mailbox(cell))
    }

    fn run(&self, task: Task) -> Result<(), Rejected> {
        self.submit(Job::Task(task))
    }

    fn shutdown(&self) {
        self.shared.queue.lock().unwrap().closed = true;
        self.shared.notified.notify_all();
    }

    #[cfg(test)]
    fn is_shut_down(&self) -> bool {
        self.shared.queue.lock().unwrap().closed
    }
}

/// Makes the executor of each generation (`ExecutorServiceFactory.createExecutorService`).
type ExecutorFactory = Box<dyn Fn() -> std::io::Result<Arc<dyn Executor>> + Send + Sync>;

/// The current executor generation (`executorServiceDelegate`, `Dispatcher.scala:52-63`).
struct Generation {
    /// `None` until the first use of this generation creates it (the `lazy val executor`).
    executor: Option<Arc<dyn Executor>>,
    /// No generation follows this one: `shutdown` leaves it, shut down, in place. True from the start for one injected executor,
    /// and after `shutdown_for_good`.
    last: bool,
}

pub(crate) struct Dispatcher {
    /// `None` for one injected executor, which has no next generation.
    factory: Option<ExecutorFactory>,
    generation: Mutex<Generation>,
    /// `throughput` and `throughput-deadline-time` of this dispatcher: what its mailboxes may do in one turn.
    turn_policy: TurnPolicy,
    /// `System.nanoTime` in Pekko; injected so that tests can move it by hand.
    clock: Arc<dyn Clock>,
    /// `inhabitants`: actors registered and not yet unregistered (`AbstractDispatcher.scala:158-172`). Changed only by
    /// `register`/`unregister`.
    pub(crate) inhabitants: AtomicI64,
    /// `<call> <actor>` for each call of `suspend`/`resume`/`register`/`unregister`: the counters of Pekko's `MessageDispatcherInterceptor`
    /// (`ActorModelSpec.scala:144-152`), so that a test sees that the cell went through its dispatcher.
    #[cfg(test)]
    pub(crate) calls: Mutex<Vec<String>>,
}

impl Dispatcher {
    pub fn start_with(
        system_name: &str,
        parallelism: usize,
        turn_policy: TurnPolicy,
        clock: Arc<dyn Clock>,
    ) -> std::io::Result<Arc<Dispatcher>> {
        let (system_name, numbers) = (system_name.to_owned(), AtomicUsize::new(0));
        let pool = move || -> std::io::Result<Arc<dyn Executor>> {
            let pool = ThreadPool::start_spawning(&system_name, parallelism, |thread, work| {
                // one counter for every generation, as they share one `MonitorableThreadFactory` (`ThreadPoolBuilder.scala:240-251`)
                let number = numbers.fetch_add(1, Ordering::Relaxed);
                let name = format!("{system_name}-pekko.actor.default-dispatcher-{number}");
                spawn_worker(thread.name(name), work)
            })?;
            Ok(Arc::new(pool))
        };
        let dispatcher = Self::with_factory(pool, turn_policy, clock);
        // Q-DSP-11 (a): the first generation is created with the dispatcher, so that missing threads fail its creation
        dispatcher.first_generation()?;
        Ok(dispatcher)
    }

    /// Creates the first generation now. Q-DSP-11 (a): only the generations after a `shutdown` are created at their first use.
    pub(crate) fn first_generation(&self) -> std::io::Result<()> {
        self.executor().map(drop)
    }

    /// One executor for the whole life of the dispatcher: once shut down it refuses everything that follows.
    pub fn with_executor(
        executor: Arc<dyn Executor>,
        turn_policy: TurnPolicy,
        clock: Arc<dyn Clock>,
    ) -> Arc<Dispatcher> {
        Self::new(None, Some(executor), turn_policy, clock)
    }

    /// A new executor from `factory` at the first use after each `shutdown`; no generation is created here.
    pub(crate) fn with_factory(
        factory: impl Fn() -> std::io::Result<Arc<dyn Executor>> + Send + Sync + 'static,
        turn_policy: TurnPolicy,
        clock: Arc<dyn Clock>,
    ) -> Arc<Dispatcher> {
        Self::new(Some(Box::new(factory)), None, turn_policy, clock)
    }

    fn new(
        factory: Option<ExecutorFactory>,
        executor: Option<Arc<dyn Executor>>,
        turn_policy: TurnPolicy,
        clock: Arc<dyn Clock>,
    ) -> Arc<Dispatcher> {
        let last = factory.is_none();
        Arc::new(Dispatcher {
            factory,
            generation: Mutex::new(Generation { executor, last }),
            turn_policy,
            clock,
            inhabitants: AtomicI64::new(0),
            #[cfg(test)]
            calls: Mutex::default(),
        })
    }

    pub fn turn_policy(&self) -> TurnPolicy {
        self.turn_policy
    }

    pub fn clock(&self) -> &dyn Clock {
        &*self.clock
    }

    /// `inhabitants` (a volatile read).
    #[cfg(test)]
    pub(crate) fn inhabitants(&self) -> i64 {
        self.inhabitants.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// The clock itself, for another dispatcher of the same system.
    pub(crate) fn shared_clock(&self) -> Arc<dyn Clock> {
        self.clock.clone()
    }

    /// The executor of the current generation, created now if this is its first use (the `lazy val` initialiser: one creation under
    /// concurrent first uses). A creation that fails leaves the generation uncreated, so the next use retries.
    fn executor(&self) -> std::io::Result<Arc<dyn Executor>> {
        let mut generation = self.generation.lock().unwrap();
        if let Some(executor) = &generation.executor {
            return Ok(executor.clone());
        }
        let factory = self.factory.as_ref().filter(|_| !generation.last);
        let factory = factory.ok_or_else(|| std::io::Error::other("shut down for good"))?;
        let executor = factory()?;
        generation.executor = Some(executor.clone());
        Ok(executor)
    }

    /// `executorService.execute(mbox)`. The lock is released before the executor is called: a generation replaced meanwhile refuses.
    pub fn execute(&self, cell: Arc<ActorCell>) -> Result<(), Rejected> {
        self.executor().map_err(|_| Rejected)?.execute(cell)
    }

    /// Runs a task on the pool.
    pub fn run(&self, task: Task) -> Result<(), Rejected> {
        self.executor().map_err(|_| Rejected)?.run(task)
    }

    /// `shutdown` (`Dispatcher.scala:135-139`): puts an uncreated generation in place of the current one, then shuts the replaced
    /// one down. One injected executor is only shut down.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "called by the shutdownAction of S-B1")
    )]
    pub fn shutdown(&self) -> std::io::Result<()> {
        let replaced = {
            let mut generation = self.generation.lock().unwrap();
            if generation.last {
                generation.executor.clone()
            } else {
                // `es.shutdown()` is `executor.shutdown()` (`ThreadPoolBuilder.scala:281`): a generation never used is created to be
                // shut down, and a failed creation is thrown after the replacement. Under the lock, so that none is created once
                // `shutdown_for_good` has taken it.
                match generation.executor.take() {
                    Some(executor) => Some(executor),
                    None => self.factory.as_ref().map(|factory| factory()).transpose()?,
                }
            }
        };
        if let Some(executor) = replaced {
            executor.shutdown();
        }
        Ok(())
    }

    /// Shuts the current generation down and lets no other follow. Q-DSP-10 (a): the shutdowns at termination stay definitive until
    /// S-B2 replaces them by Pekko's deferred `shutdownAction`.
    pub(crate) fn shutdown_for_good(&self) {
        let current = {
            let mut generation = self.generation.lock().unwrap();
            generation.last = true;
            generation.executor.clone()
        };
        if let Some(executor) = current {
            executor.shutdown();
        }
    }

    /// Whether the current generation is shut down; an uncreated one is not, unless none can follow.
    #[cfg(test)]
    pub(crate) fn is_shut_down(&self) -> bool {
        let generation = self.generation.lock().unwrap();
        let executor = generation.executor.as_ref();
        executor.map_or(generation.last, |executor| executor.is_shut_down())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::clock::NanoClock;
    use std::time::Duration;

    #[test]
    fn shutdown_is_idempotent() {
        let d = Dispatcher::start_with(
            "t-dispatch",
            2,
            TurnPolicy::new(5, Duration::ZERO),
            Arc::new(NanoClock),
        )
        .expect("worker threads");
        d.shutdown().expect("nothing to create");
        d.shutdown().expect("an unused generation is created");
    }
}

/// The turn limits with real actors and a clock the test moves by hand (twin of oracle case `MBX-SC-02`, which needs 60 ms
/// sleeps against a 30 ms deadline: here each message "takes" 60 ms of fake time and no thread sleeps).
#[cfg(test)]
mod turn_limits_with_real_actors {
    use crate::actor::failure::Failure;
    use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
    use crate::actor::system::{ActorSystem, Settings};
    use crate::dispatch::turn::test_clock::ManualClock;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    type Log = Arc<Mutex<Vec<String>>>;

    /// Occupies the only dispatcher thread until released, so everything sent meanwhile is queued behind it.
    struct Gate {
        entered: Sender<()>,
        release: Mutex<Receiver<()>>,
    }
    impl Actor for Gate {
        fn receive(
            &mut self,
            _ctx: &mut ActorContext,
            _msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            self.entered.send(()).unwrap();
            self.release.lock().unwrap().recv().unwrap();
            Ok(Handled::Yes)
        }
    }

    /// What the test sends to learn that an actor is fully installed: only a message taken from the real mailbox proves that the
    /// hand-over of everything sent before has finished.
    const READY: &str = "ready";

    /// Logs `r:<text>` and lets `each` of fake time pass while it "works".
    struct Works {
        log: Log,
        clock: Arc<ManualClock>,
        each: Duration,
        ready: Sender<()>,
    }
    impl Actor for Works {
        fn receive(
            &mut self,
            _ctx: &mut ActorContext,
            msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            let Some(text) = msg.downcast_ref::<String>() else {
                return Ok(Handled::No);
            };
            if text == READY {
                self.ready.send(()).unwrap();
                return Ok(Handled::Yes);
            }
            self.log.lock().unwrap().push(format!("r:{text}"));
            self.clock.advance(self.each);
            Ok(Handled::Yes)
        }
    }

    fn wait_until(condition: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !condition() {
            assert!(Instant::now() < deadline, "condition not reached");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// `x1..x3` then `y1..y3` are queued on two actors behind a blocked one, on a single thread; returns the processing order.
    fn interleaving(throughput: usize, deadline: Duration, each: Duration) -> Vec<String> {
        let clock = Arc::new(ManualClock::new(0));
        let settings = Settings {
            parallelism: 1,
            throughput,
            throughput_deadline_time: deadline,
            ..Settings::default()
        };
        let system = ActorSystem::create_with_clock("turns", settings, clock.clone()).unwrap();
        let log: Log = Log::default();
        let (entered_tx, entered_rx) = channel();
        let (release_tx, release_rx) = channel();
        let gate = Mutex::new(Some((entered_tx, release_rx)));
        let blocker = system
            .actor_of(Props::new(move || {
                let (entered, release) = gate.lock().unwrap().take().expect("one instance");
                Gate {
                    entered,
                    release: Mutex::new(release),
                }
            }))
            .unwrap();
        let (ready_tx, ready_rx) = channel();
        let works = |name: &str| {
            let (log, clock, ready) = (log.clone(), clock.clone(), ready_tx.clone());
            system
                .actor_of_named(
                    Props::new(move || Works {
                        log: log.clone(),
                        clock: clock.clone(),
                        each,
                        ready: ready.clone(),
                    }),
                    name,
                )
                .unwrap()
        };
        let (x, y) = (works("x"), works("y"));
        // `actorOf` is asynchronous: the guardian attaches each actor to the dispatcher in its own turn and then hands over what was
        // sent meanwhile. Both must have processed a message from their real mailbox before the only thread is occupied, or the order
        // in which they join its queue depends on that race.
        for actor in [&x, &y] {
            actor.tell(READY.to_owned(), None);
        }
        for _ in 0..2 {
            ready_rx
                .recv_timeout(Duration::from_secs(10))
                .expect("x and y are installed");
        }
        blocker.tell("block".to_owned(), None);
        entered_rx.recv().unwrap();
        for i in 1..=3 {
            x.tell(format!("x{i}"), None);
        }
        for i in 1..=3 {
            y.tell(format!("y{i}"), None);
        }
        release_tx.send(()).unwrap();
        wait_until(|| log.lock().unwrap().len() == 6);
        let order = log.lock().unwrap().clone();
        system
            .terminate()
            .wait(Duration::from_secs(10))
            .unwrap()
            .expect("terminated normally");
        order
    }

    #[test]
    fn a_deadline_that_every_message_exceeds_alternates_the_actors_one_message_at_a_time() {
        let order = interleaving(100, Duration::from_millis(30), Duration::from_millis(60));
        assert_eq!(order, ["r:x1", "r:y1", "r:x2", "r:y2", "r:x3", "r:y3"]);
    }

    #[test]
    fn without_a_deadline_the_throughput_alone_sets_the_block_size() {
        let order = interleaving(2, Duration::ZERO, Duration::from_secs(3600));
        assert_eq!(order, ["r:x1", "r:x2", "r:y1", "r:y2", "r:x3", "r:y3"]);
    }

    #[test]
    fn a_deadline_that_no_message_reaches_leaves_the_throughput_as_the_limit() {
        let order = interleaving(2, Duration::from_secs(10), Duration::from_millis(1));
        assert_eq!(order, ["r:x1", "r:x2", "r:y1", "r:y2", "r:x3", "r:y3"]);
    }

    /// Occupies the thread like [`Gate`] and logs `r:block` once released (the oracle's `Block` message).
    struct LoggingGate {
        entered: Sender<()>,
        release: Mutex<Receiver<()>>,
        log: Log,
    }
    impl Actor for LoggingGate {
        fn receive(
            &mut self,
            _ctx: &mut ActorContext,
            msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            if msg.downcast_ref::<String>().map(String::as_str) != Some("block") {
                self.log.lock().unwrap().push("r:other".to_owned());
                return Ok(Handled::Yes);
            }
            self.entered.send(()).unwrap();
            self.release.lock().unwrap().recv().unwrap();
            self.log.lock().unwrap().push("r:block".to_owned());
            Ok(Handled::Yes)
        }
    }

    /// Collects the text of every dead letter.
    struct DeadLetterTexts(Log);
    impl Actor for DeadLetterTexts {
        fn receive(
            &mut self,
            _ctx: &mut ActorContext,
            msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            let Some(dead) = msg.downcast_ref::<crate::event::DeadLetter>() else {
                return Ok(Handled::No);
            };
            let text = dead.message.downcast_ref::<String>().cloned();
            self.0.lock().unwrap().push(text.unwrap_or_default());
            Ok(Handled::Yes)
        }
    }

    /// Twin of oracle case `MBX-SC-03` (the line printed by the Pekko 2.0.0 JVM): an actor that is suspended while its mailbox holds
    /// work ends its turn idle, does not schedule itself again, keeps the work queued, and a later stop sends that work to dead letters.
    #[test]
    fn a_suspended_actor_with_queued_work_does_not_reschedule_itself() {
        use crate::dispatch::sysmsg::SystemMessage;
        let settings = Settings {
            parallelism: 1,
            ..Settings::default()
        };
        let clock = Arc::new(ManualClock::new(0));
        let system = ActorSystem::create_with_clock("sc03", settings, clock).unwrap();
        let (log, dead): (Log, Log) = Default::default();
        let recorder = system
            .actor_of(Props::new({
                let dead = dead.clone();
                move || DeadLetterTexts(dead.clone())
            }))
            .unwrap();
        system
            .event_stream()
            .subscribe(&recorder, crate::event::Channel::DeadLetter);
        let (entered_tx, entered_rx) = channel();
        let (release_tx, release_rx) = channel();
        let gate = Mutex::new(Some((entered_tx, release_rx)));
        let actor = system
            .actor_of(Props::new({
                let log = log.clone();
                move || {
                    let (entered, release) = gate.lock().unwrap().take().expect("one instance");
                    LoggingGate {
                        entered,
                        release: Mutex::new(release),
                        log: log.clone(),
                    }
                }
            }))
            .unwrap();

        actor.tell("block".to_owned(), None);
        entered_rx.recv().unwrap();
        for text in ["u2", "u3", "u4"] {
            actor.tell(text.to_owned(), None);
        }
        actor.send_system(SystemMessage::Suspend);
        release_tx.send(()).unwrap();
        wait_until(|| actor.mailbox_view().contains("scheduled=false"));
        let suspended = format!(
            "suspendedWithWork: {} log=[{}]",
            actor.mailbox_view(),
            log.lock().unwrap().join(", ")
        );
        system.stop(&actor);
        wait_until(|| actor.is_terminated() && dead.lock().unwrap().len() == 3);
        let observed = format!(
            "{suspended} | afterStop deadLetters=[{}]",
            dead.lock().unwrap().join(", ")
        );
        system
            .terminate()
            .wait(Duration::from_secs(10))
            .unwrap()
            .expect("terminated normally");

        let golden = include_str!("../../../../cases/oracle-only/mailbox.golden");
        let recorded = golden
            .lines()
            .find(|line| line.starts_with("MBX-SC-03 "))
            .and_then(|line| line.split_once(" -> "))
            .map(|(_, observed)| observed)
            .expect("the golden has MBX-SC-03");
        assert_eq!(observed, recorded);
    }
}
