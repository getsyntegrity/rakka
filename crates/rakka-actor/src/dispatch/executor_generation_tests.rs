// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala and actor/src/main/scala/org/apache/pekko/dispatch/ThreadPoolBuilder.scala (Apache-2.0).
//! Executor recreation (AC-DSP-001, S-B0): `Dispatcher.shutdown` swaps in a fresh `LazyExecutorServiceDelegate` and shuts the old one
//! down (`Dispatcher.scala:52-63,135-139`); the next use of the dispatcher creates a new executor. A dispatcher alone, tasks only.
//! Substituted boundary in all but the first test: the executor, made by a factory that keeps every generation it created.

use crate::actor::cell::ActorCell;
use crate::dispatch::dispatcher::{Dispatcher, Executor, Rejected, Task};
use crate::dispatch::turn::TurnPolicy;
use crate::util::clock::NanoClock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(10);

fn turn_policy() -> TurnPolicy {
    TurnPolicy::new(5, Duration::ZERO)
}

/// The production pool: after `shutdown` the dispatcher is not dead, its next task runs on the threads of a new pool.
#[test]
fn a_shut_down_pool_dispatcher_runs_its_next_task_on_a_new_pool() {
    let dispatcher = Dispatcher::start_with("t-recreate", 2, turn_policy(), Arc::new(NanoClock))
        .expect("worker threads");
    dispatcher.shutdown().expect("replaced");
    let (ran, runs) = channel();
    let accepted = dispatcher.run(Box::new(move || ran.send(()).unwrap()));
    assert_eq!(accepted, Ok(()), "the next generation accepts the task");
    assert_eq!(runs.recv_timeout(LIMIT), Ok(()));
    dispatcher.shutdown().expect("replaced");
}

/// One executor generation: runs each task at once on the submitting thread and, once shut down, refuses tasks as the pool does.
/// `before_run` runs inside the next `run`, before the executor looks at whether it is shut down.
#[derive(Default)]
struct Generation {
    ran: AtomicUsize,
    shut_down: AtomicBool,
    before_run: Mutex<Option<Task>>,
}

impl Generation {
    /// Tasks it ran, and whether it is shut down.
    fn state(&self) -> (usize, bool) {
        let ran = self.ran.load(Ordering::SeqCst);
        (ran, self.shut_down.load(Ordering::SeqCst))
    }
}

impl Executor for Generation {
    fn execute(&self, _cell: Arc<ActorCell>) -> Result<(), Rejected> {
        Err(Rejected)
    }

    fn run(&self, task: Task) -> Result<(), Rejected> {
        let before = self.before_run.lock().unwrap().take();
        if let Some(before) = before {
            before();
        }
        if self.shut_down.load(Ordering::SeqCst) {
            return Err(Rejected);
        }
        task();
        self.ran.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn shutdown(&self) {
        self.shut_down.store(true, Ordering::SeqCst);
    }
}

/// Every generation the factory created, in order of creation.
#[derive(Default)]
struct Generations(Mutex<Vec<Arc<Generation>>>);

impl Generations {
    /// A dispatcher whose executors this factory makes.
    fn dispatcher(self: &Arc<Self>) -> Arc<Dispatcher> {
        let generations = self.clone();
        let factory = move || {
            let generation = Arc::new(Generation::default());
            generations.0.lock().unwrap().push(generation.clone());
            Ok(generation as Arc<dyn Executor>)
        };
        Dispatcher::with_factory(factory, turn_policy(), Arc::new(NanoClock))
    }

    fn nth(&self, n: usize) -> Arc<Generation> {
        self.0.lock().unwrap()[n].clone()
    }

    fn seen(&self) -> Vec<(usize, bool)> {
        self.0.lock().unwrap().iter().map(|g| g.state()).collect()
    }
}

fn task() -> Task {
    Box::new(|| {})
}

/// `shutdown` shuts the current generation down and puts in its place one that is created only when next used (`Dispatcher.scala:
/// 135-139`; the executor is a `lazy val`, `:53`).
#[test]
fn shutdown_replaces_the_executor_by_one_created_at_its_next_use() {
    let generations = Arc::new(Generations::default());
    let dispatcher = generations.dispatcher();
    assert_eq!(dispatcher.run(task()), Ok(()));
    dispatcher.shutdown().expect("replaced");
    assert_eq!(
        generations.seen(),
        [(1, true)],
        "the replacement is not created yet"
    );
    assert_eq!(dispatcher.run(task()), Ok(()));
    assert_eq!(generations.seen(), [(1, true), (1, false)]);
}

/// `es.shutdown()` is `executor.shutdown()` (`ThreadPoolBuilder.scala:281`): a generation never used is created to be shut down.
#[test]
fn shutting_down_a_generation_never_used_creates_it_and_shuts_it_down() {
    let generations = Arc::new(Generations::default());
    let dispatcher = generations.dispatcher();
    assert_eq!(dispatcher.run(task()), Ok(()));
    dispatcher.shutdown().expect("replaced");
    dispatcher.shutdown().expect("replaced");
    assert_eq!(generations.seen(), [(1, true), (0, true)]);
    assert_eq!(dispatcher.run(task()), Ok(()));
    assert_eq!(generations.seen(), [(1, true), (0, true), (1, false)]);
}

/// The `lazy val` is initialised once: tasks submitted together to a generation not created yet all run on one executor.
#[test]
fn concurrent_first_uses_of_a_generation_create_one_executor() {
    const SUBMITTERS: usize = 8;
    let generations = Arc::new(Generations::default());
    let dispatcher = generations.dispatcher();
    assert_eq!(dispatcher.run(task()), Ok(()));
    dispatcher.shutdown().expect("replaced");
    let start = Arc::new(Barrier::new(SUBMITTERS));
    let submitters: Vec<_> = (0..SUBMITTERS)
        .map(|_| {
            let (dispatcher, start) = (dispatcher.clone(), start.clone());
            thread::spawn(move || {
                start.wait();
                dispatcher.run(task())
            })
        })
        .collect();
    for submitter in submitters {
        assert_eq!(submitter.join().unwrap(), Ok(()));
    }
    assert_eq!(generations.seen(), [(1, true), (SUBMITTERS, false)]);
}

/// A submission that took the current generation just before `shutdown` replaced it is refused by that generation; the next one (the
/// retry of `registerForExecution` and `executeTask`, `Dispatcher.scala:100-118,146-156`) goes to the new generation. Hangs if the
/// dispatcher holds its own lock while it submits.
#[test]
fn a_task_refused_by_a_generation_replaced_meanwhile_is_accepted_by_the_next_one() {
    let generations = Arc::new(Generations::default());
    let dispatcher = generations.dispatcher();
    assert_eq!(dispatcher.run(task()), Ok(()));
    let replacing = Arc::downgrade(&dispatcher);
    let replace = move || {
        let dispatcher = replacing.upgrade().expect("alive");
        dispatcher.shutdown().expect("replaced");
    };
    *generations.nth(0).before_run.lock().unwrap() = Some(Box::new(replace));
    assert_eq!(dispatcher.run(task()), Err(Rejected));
    assert_eq!(dispatcher.run(task()), Ok(()));
    assert_eq!(generations.seen(), [(1, true), (1, false)]);
}

/// A generation whose creation fails stays uncreated: the use that needed it is refused and the next use creates it (an initialiser
/// of a `lazy val` that throws runs again at the next access; Q-DSP-11 (a)).
#[test]
fn a_generation_whose_creation_failed_is_created_at_the_next_use() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = attempts.clone();
    let factory = move || -> std::io::Result<Arc<dyn Executor>> {
        match counted.fetch_add(1, Ordering::SeqCst) {
            1 => Err(std::io::Error::other("no more threads")),
            _ => Ok(Arc::new(Generation::default())),
        }
    };
    let dispatcher = Dispatcher::with_factory(factory, turn_policy(), Arc::new(NanoClock));
    assert_eq!(dispatcher.run(task()), Ok(()));
    dispatcher.shutdown().expect("replaced");
    assert_eq!(dispatcher.run(task()), Err(Rejected), "its creation failed");
    assert_eq!(dispatcher.run(task()), Ok(()), "created at the next use");
    assert_eq!(attempts.load(Ordering::SeqCst), 3);
}

/// A replacement shuts its generation down even if it was never used, so it creates it (`Dispatcher.scala:135-139`): when that
/// creation throws, `shutdown` throws the failure after the replacement, and the next use creates the new generation.
#[test]
fn shutdown_reports_the_failed_creation_of_the_unused_generation() {
    let attempts = Arc::new(AtomicUsize::new(0));
    let counted = attempts.clone();
    let factory = move || -> std::io::Result<Arc<dyn Executor>> {
        match counted.fetch_add(1, Ordering::SeqCst) {
            0 => Err(std::io::Error::other("no more threads")),
            _ => Ok(Arc::new(Generation::default())),
        }
    };
    let dispatcher = Dispatcher::with_factory(factory, turn_policy(), Arc::new(NanoClock));
    let failure = dispatcher.shutdown().expect_err("not created");
    assert_eq!(failure.to_string(), "no more threads");
    assert_eq!(dispatcher.run(task()), Ok(()), "created at the next use");
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
}

/// The order a race can take, forced by the `before_run` hook inside a submission: a reusable `shutdown`, the definitive one, then
/// another reusable one. After the definitive one no generation is created, not even the unused one a reusable `shutdown` creates.
#[test]
fn a_reusable_shutdown_after_the_definitive_one_creates_no_generation() {
    let generations = Arc::new(Generations::default());
    let dispatcher = generations.dispatcher();
    assert_eq!(dispatcher.run(task()), Ok(()));
    let shutting = Arc::downgrade(&dispatcher);
    let interleave = move || {
        let dispatcher = shutting.upgrade().expect("alive");
        dispatcher.shutdown().expect("replaced");
        dispatcher.shutdown_for_good();
        dispatcher.shutdown().expect("nothing to create");
    };
    *generations.nth(0).before_run.lock().unwrap() = Some(Box::new(interleave));
    assert_eq!(dispatcher.run(task()), Err(Rejected));
    assert_eq!(dispatcher.run(task()), Err(Rejected));
    assert_eq!(generations.seen(), [(1, true)]);
}

/// Submissions and replacements race with the definitive shutdown of the termination (Q-DSP-10 (a)): once it returns no generation
/// is created any more and every use is refused, and every generation created before it is shut down. A stress test: it can miss a
/// race, it cannot report a false one; it is the only test of the creation of an unused generation under the lock.
#[test]
fn after_the_shutdown_for_good_no_generation_is_created_and_every_created_one_is_shut_down() {
    const RACERS: usize = 4;
    let generations = Arc::new(Generations::default());
    let dispatcher = generations.dispatcher();
    let start = Arc::new(Barrier::new(RACERS + 1));
    let racers: Vec<_> = (0..RACERS)
        .map(|racer| {
            let (dispatcher, start) = (dispatcher.clone(), start.clone());
            thread::spawn(move || {
                start.wait();
                for _ in 0..200 {
                    match racer % 2 {
                        0 => dispatcher.shutdown().expect("replaced"),
                        _ => drop(dispatcher.run(task())),
                    }
                }
            })
        })
        .collect();
    start.wait();
    dispatcher.shutdown_for_good();
    let created = generations.seen().len();
    for racer in racers {
        racer.join().unwrap();
    }
    assert_eq!(dispatcher.run(task()), Err(Rejected));
    let seen = generations.seen();
    assert_eq!(
        seen.len(),
        created,
        "no generation after the shutdown for good"
    );
    assert!(seen.iter().all(|&(_, shut_down)| shut_down), "{seen:?}");
}

/// The generations of the production pool share one thread counter, as Pekko's share their `MonitorableThreadFactory`
/// (`ThreadPoolBuilder.scala:240-251`): a new pool does not reuse the thread names of the one it replaced.
#[test]
fn the_threads_of_a_new_generation_keep_counting_their_names() {
    let dispatcher = Dispatcher::start_with("t-names", 1, turn_policy(), Arc::new(NanoClock))
        .expect("worker threads");
    let thread_name = || {
        let (sent, name) = channel();
        let send = move || {
            sent.send(thread::current().name().map(str::to_owned))
                .unwrap()
        };
        assert_eq!(dispatcher.run(Box::new(send)), Ok(()));
        name.recv_timeout(LIMIT).unwrap().expect("a named thread")
    };
    assert_eq!(thread_name(), "t-names-pekko.actor.default-dispatcher-0");
    dispatcher.shutdown().expect("replaced");
    assert_eq!(thread_name(), "t-names-pekko.actor.default-dispatcher-1");
    dispatcher.shutdown_for_good();
}
