// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/dispatch/MailboxConfigSpec.scala:279-329 (Apache-2.0).
//! `SingleConsumerOnlyMailboxVerificationSpec`: two actors ping-pong 2,000,000 messages with `throughput = 1`, which makes the
//! mailbox be scheduled once per message, and both stop. Ported for the unbounded and the bounded single consumer mailbox.
//!
//! The spec's `within(30.seconds)` measures throughput, which here depends on the machine's load (about one cross-thread
//! hand-off per message, `docs/evidence/mailbox-single-consumer.md`). So the default tests assert the behaviour, and fail when
//! the ping pong stops making progress; the 30 s are asserted by the `#[ignore]`d measurements, run on a quiet machine with
//! `cargo test -p rakka-actor --test classic_single_consumer_mailbox -- --ignored --test-threads=1 --nocapture`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::Settings;
use rakka_actor::dispatch::Terminated;
use rakka_actor::dispatch::bounded_node_queue::NonBlockingBoundedMailbox;
use rakka_actor::dispatch::single_consumer_mailbox::SingleConsumerOnlyUnboundedMailbox;

const TOTAL: usize = 2_000_000;

/// How often the delivery count is sampled; a sample that did not grow means the ping pong stalled, which is reported about
/// one to two periods after the last delivery.
const SAMPLE_PERIOD: Duration = Duration::from_secs(10);

/// Absolute bound on one scenario. It is not the spec's 30 s: it only stops a degraded run that still delivers (the `test` and
/// `coverage` gates set no timeout of their own) and reports it as a timeout, never as a pass. The 30 s are measured apart.
const MAX_DURATION: Duration = Duration::from_secs(120);

/// What one sample of a running ping pong says.
#[derive(Debug, PartialEq, Eq)]
enum Watch {
    Running,
    NoProgress { delivered: usize },
    TimedOut { delivered: usize },
}

/// Why a ping pong run failed.
#[derive(Debug, PartialEq, Eq)]
enum Failure {
    NoProgress { delivered: usize },
    TimedOut { delivered: usize },
    Incomplete { delivered: usize },
    RunnerLost,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::NoProgress { delivered } => {
                write!(
                    f,
                    "ping pong made no progress after {delivered} of {TOTAL} pings"
                )
            }
            Failure::TimedOut { delivered } => {
                write!(f, "ping pong timed out after {delivered} of {TOTAL} pings")
            }
            Failure::Incomplete { delivered } => {
                write!(
                    f,
                    "runner stopped with {delivered} deliveries instead of {TOTAL}"
                )
            }
            Failure::RunnerLost => write!(f, "the runner was dropped without stopping"),
        }
    }
}

/// Judges the delivery count sampled while the runner has not stopped yet.
struct ProgressWatch {
    max_duration: Duration,
    previous: usize,
}

impl ProgressWatch {
    fn new(max_duration: Duration) -> Self {
        Self {
            max_duration,
            previous: 0,
        }
    }

    /// A run that reached the maximum duration timed out whatever it delivered; otherwise the count must have grown since the
    /// previous sample.
    fn sample(&mut self, delivered: usize, elapsed: Duration) -> Watch {
        if elapsed >= self.max_duration {
            return Watch::TimedOut { delivered };
        }
        let grew = delivered > self.previous;
        self.previous = delivered;
        if grew {
            Watch::Running
        } else {
            Watch::NoProgress { delivered }
        }
    }
}

/// The runner stopped: every ping must have been delivered, no more and no fewer.
fn check_finished(delivered: usize) -> Result<(), Failure> {
    if delivered == TOTAL {
        Ok(())
    } else {
        Err(Failure::Incomplete { delivered })
    }
}

struct Ping;

/// Answers every ping to its sender and stops after `TOTAL / 2` of them.
struct Player {
    remaining: usize,
    delivered: Arc<AtomicUsize>,
}

impl Actor for Player {
    fn receive(
        &mut self,
        ctx: &mut ActorContext,
        msg: &AnyMessage,
    ) -> Result<Handled, failure::Failure> {
        if !msg.is::<Ping>() {
            return Ok(Handled::No);
        }
        self.remaining -= 1;
        self.delivered.fetch_add(1, Ordering::Relaxed);
        ctx.sender().tell(Ping, Some(&ctx.self_ref()));
        if self.remaining == 0 {
            ctx.stop(&ctx.self_ref());
        }
        Ok(Handled::Yes)
    }
}

/// Creates the two players and serves the first ping; stops once both have terminated, and reports its own stop.
struct Runner {
    players: Props,
    refs: Vec<ActorRef>,
    terminated: usize,
    stopped: Sender<()>,
}

impl Actor for Runner {
    fn receive(
        &mut self,
        ctx: &mut ActorContext,
        msg: &AnyMessage,
    ) -> Result<Handled, failure::Failure> {
        if msg.is::<Ping>() && self.refs.is_empty() {
            for _ in 0..2 {
                let player = ctx.actor_of(self.players.clone()).expect("a player");
                ctx.watch(&player)?;
                self.refs.push(player);
            }
            self.refs[0].tell(Ping, Some(&self.refs[1]));
        } else if msg.is::<Terminated>() {
            self.terminated += 1;
            if self.terminated == 2 {
                ctx.stop(&ctx.self_ref());
            }
        }
        Ok(Handled::Yes)
    }

    /// `expectTerminated(runner)` of the spec: the runner itself ends.
    fn post_stop(&mut self, _ctx: &mut ActorContext) -> Result<(), failure::Failure> {
        let _ = self.stopped.send(());
        Ok(())
    }
}

/// Runs the spec's scenario until the runner stops, checks that every ping was delivered and returns how long it took.
fn pathological_ping_pong(name: &str, select_mailbox: impl Fn(Props) -> Props) -> Duration {
    let settings = Settings {
        throughput: 1,
        ..Settings::default()
    };
    let system = RunningSystem::create_with_settings(name, settings);
    let delivered = Arc::new(AtomicUsize::new(0));
    let players = select_mailbox(Props::new({
        let delivered = delivered.clone();
        move || Player {
            remaining: TOTAL / 2,
            delivered: delivered.clone(),
        }
    }));
    let (stopped, runner_stopped) = channel();
    let runner_props = Props::new(move || Runner {
        players: players.clone(),
        refs: Vec::new(),
        terminated: 0,
        stopped: stopped.clone(),
    });
    let runner = system.actor_of_named(runner_props, "runner").unwrap();
    let started = Instant::now();
    runner.tell(Ping, None);
    let mut watch = ProgressWatch::new(MAX_DURATION);
    let outcome = loop {
        match runner_stopped.recv_timeout(SAMPLE_PERIOD) {
            Ok(()) => break check_finished(delivered.load(Ordering::Relaxed)),
            Err(RecvTimeoutError::Disconnected) => break Err(Failure::RunnerLost),
            Err(RecvTimeoutError::Timeout) => {
                match watch.sample(delivered.load(Ordering::Relaxed), started.elapsed()) {
                    Watch::Running => {}
                    Watch::NoProgress { delivered } => {
                        break Err(Failure::NoProgress { delivered });
                    }
                    Watch::TimedOut { delivered } => break Err(Failure::TimedOut { delivered }),
                }
            }
        }
    };
    let elapsed = started.elapsed();
    if let Err(failure) = outcome {
        panic!("{name}: {failure} ({elapsed:?})");
    }
    eprintln!("{name}: {TOTAL} pings in {elapsed:?}");
    elapsed
}

fn unbounded_ping_pong(name: &str) -> Duration {
    pathological_ping_pong(name, |props| {
        props.with_mailbox(SingleConsumerOnlyUnboundedMailbox)
    })
}

fn bounded_ping_pong(name: &str) -> Duration {
    let bounded = NonBlockingBoundedMailbox::new(1).expect("a capacity of one");
    pathological_ping_pong(name, move |props| props.with_mailbox(bounded))
}

#[test]
fn pathological_ping_pong_for_the_unbounded_single_consumer_mailbox() {
    unbounded_ping_pong("mbxsc-unbounded");
}

#[test]
fn pathological_ping_pong_for_the_bounded_single_consumer_mailbox() {
    bounded_ping_pong("mbxsc-bounded");
}

/// `within(30.seconds)` of the spec.
const SPEC_TIME_LIMIT: Duration = Duration::from_secs(30);

#[test]
#[ignore = "performance measurement: depends on the machine's load, run it explicitly"]
fn throughput_of_the_unbounded_ping_pong_is_within_the_thirty_seconds_of_the_spec() {
    let elapsed = unbounded_ping_pong("mbxsc-unbounded-timed");
    assert!(elapsed < SPEC_TIME_LIMIT, "took {elapsed:?}");
}

#[test]
#[ignore = "performance measurement: depends on the machine's load, run it explicitly"]
fn throughput_of_the_bounded_ping_pong_is_within_the_thirty_seconds_of_the_spec() {
    let elapsed = bounded_ping_pong("mbxsc-bounded-timed");
    assert!(elapsed < SPEC_TIME_LIMIT, "took {elapsed:?}");
}

#[cfg(test)]
mod progress_watch {
    use super::*;

    const LIMIT: Duration = Duration::from_secs(100);

    fn watch() -> ProgressWatch {
        ProgressWatch::new(LIMIT)
    }

    #[test]
    fn a_growing_delivery_count_keeps_the_run_going() {
        let mut watch = watch();
        assert_eq!(watch.sample(10, Duration::from_secs(10)), Watch::Running);
        assert_eq!(watch.sample(11, Duration::from_secs(20)), Watch::Running);
    }

    #[test]
    fn a_slow_run_that_still_delivers_is_not_a_failure() {
        let mut watch = watch();
        let just_before_the_limit = LIMIT - Duration::from_secs(1);
        assert_eq!(watch.sample(1, just_before_the_limit), Watch::Running);
    }

    #[test]
    fn a_count_that_did_not_grow_is_no_progress() {
        let mut watch = watch();
        watch.sample(5, Duration::from_secs(10));
        assert_eq!(
            watch.sample(5, Duration::from_secs(20)),
            Watch::NoProgress { delivered: 5 }
        );
    }

    #[test]
    fn no_delivery_at_all_is_no_progress() {
        assert_eq!(
            watch().sample(0, Duration::from_secs(10)),
            Watch::NoProgress { delivered: 0 }
        );
    }

    #[test]
    fn a_run_that_reaches_the_limit_times_out_even_while_it_delivers() {
        let mut watch = watch();
        assert_eq!(watch.sample(7, LIMIT), Watch::TimedOut { delivered: 7 });
    }

    #[test]
    fn a_run_that_reaches_the_limit_without_delivering_times_out_rather_than_stalls() {
        assert_eq!(watch().sample(0, LIMIT), Watch::TimedOut { delivered: 0 });
    }

    #[test]
    fn every_ping_delivered_and_the_runner_stopped_is_accepted() {
        assert_eq!(check_finished(TOTAL), Ok(()));
    }

    #[test]
    fn a_runner_that_stopped_with_missing_deliveries_is_rejected() {
        assert_eq!(
            check_finished(TOTAL - 1),
            Err(Failure::Incomplete {
                delivered: TOTAL - 1
            })
        );
    }

    #[test]
    fn more_deliveries_than_pings_is_rejected() {
        assert_eq!(
            check_finished(TOTAL + 1),
            Err(Failure::Incomplete {
                delivered: TOTAL + 1
            })
        );
    }
}
