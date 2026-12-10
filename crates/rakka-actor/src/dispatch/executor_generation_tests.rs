// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Dispatcher.scala and actor/src/main/scala/org/apache/pekko/dispatch/ThreadPoolBuilder.scala (Apache-2.0).
//! Executor recreation (AC-DSP-001, S-B0): `Dispatcher.shutdown` swaps in a fresh `LazyExecutorServiceDelegate` and shuts the old one
//! down (`Dispatcher.scala:52-63,135-139`); the next use of the dispatcher creates a new executor. A dispatcher alone, tasks only.

use crate::dispatch::dispatcher::Dispatcher;
use crate::dispatch::turn::TurnPolicy;
use crate::util::clock::NanoClock;
use std::sync::Arc;
use std::sync::mpsc::channel;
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
    dispatcher.shutdown();
    let (ran, runs) = channel();
    let accepted = dispatcher.run(Box::new(move || ran.send(()).unwrap()));
    assert_eq!(accepted, Ok(()), "the next generation accepts the task");
    assert_eq!(runs.recv_timeout(LIMIT), Ok(()));
    dispatcher.shutdown();
}
