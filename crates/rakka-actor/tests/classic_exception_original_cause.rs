// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala, actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorHierarchySpec.scala (Apache-2.0).
//! `originalCause` of the restart exceptions and the `OriginalRestartException` extractor, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::{Jvm, Thrown};

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::event::{Channel, ErrorEvent};

const PRE_RESTART: &str = "org.apache.pekko.actor.PreRestartException";
const POST_RESTART: &str = "org.apache.pekko.actor.PostRestartException";

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// Asks the supervisor for a child.
struct Spawn(Props, Sender<ActorRef>);

/// `OneForOneStrategy(3)(classOf[Exception] :: Nil)`, which first reports the cause it was given.
struct Supervisor(Sender<Jvm>);
impl Actor for Supervisor {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let decided = self.0.clone();
        OneForOneStrategy::new(3, move |cause: &Failure| {
            decided.send(Jvm::of(cause)).unwrap();
            Directive::Restart
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(Spawn(props, born)) = msg.downcast_ref::<Spawn>() else {
            return Ok(Handled::No);
        };
        born.send(ctx.actor_of(props.clone()).unwrap()).unwrap();
        Ok(Handled::Yes)
    }
}

fn supervised(system: &RunningSystem, props: Props) -> (ActorRef, Receiver<Jvm>) {
    let (decided, decisions) = channel();
    let supervisor = system
        .actor_of(Props::new(move || Supervisor(decided.clone())))
        .unwrap();
    let (born, child) = channel();
    supervisor.tell(Spawn(props, born), None);
    (next(&child), decisions)
}

enum Command {
    Ping(Sender<()>),
    Die,
}

fn expected() -> Thrown {
    Thrown::new("java.lang.RuntimeException", Some("Expected"))
}

fn dont_wanna() -> Thrown {
    Thrown::illegal_state("Don't wanna!")
}

/// The spec's dying actor: instance `init` fails to be made when `init % 3 == 1` and fails `preRestart` when
/// `init % 3 == 0`.
struct Dying(usize);
impl Actor for Dying {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        if self.0.is_multiple_of(3) {
            return Err(dont_wanna().raised());
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<Command>() {
            Some(Command::Ping(pong)) => pong.send(()).unwrap(),
            Some(Command::Die) => return Err(expected().raised()),
            None => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

struct Errors(Sender<ErrorEvent>);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            self.0.send(error.clone()).unwrap();
        }
        Ok(Handled::Yes)
    }
}

/// `SupervisorSpec` "attempt restart when exception during restart" (`:421-460`).
#[test]
fn a_restart_that_fails_is_attempted_again_and_each_failure_is_logged_once() {
    let system = RunningSystem::create("t-restart-fails");
    let (errors, published) = channel();
    let listener = system
        .actor_of(Props::new(move || Errors(errors.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    let inits = Arc::new(AtomicUsize::new(0));
    let made = inits.clone();
    let dying = Props::try_new(move |_| {
        let init = made.fetch_add(1, Ordering::SeqCst);
        if init % 3 == 1 {
            return Err(dont_wanna().raised());
        }
        Ok(Dying(init))
    });
    let (child, decisions) = supervised(&system, dying);

    child.tell(Command::Die, None);
    let (pong, answered) = channel();
    child.tell(Command::Ping(pong), None);
    next(&answered);

    assert_eq!(inits.load(Ordering::SeqCst), 3);
    // three errors in all: the failure, the `preRestart` that failed and the instance that was not made
    let reported: Vec<_> = (0..3)
        .map(|_| next(&published))
        .map(|error| {
            (
                jvm_view::cause(&error).class().to_owned(),
                jvm_view::message(&error).unwrap(),
            )
        })
        .collect();
    for (class, message) in [
        ("java.lang.RuntimeException", "Expected"),
        (PRE_RESTART, "Don't wanna!"),
        (POST_RESTART, "Don't wanna!"),
    ] {
        let found = |report: &&(String, String)| report.0 == class && report.1 == message;
        assert_eq!(reported.iter().filter(found).count(), 1, "{reported:?}");
    }
    assert!(published.try_recv().is_err(), "no other error");
    // what the supervisor decided about carries the failure that caused the restart
    assert_eq!(next(&decisions), Jvm::from(&expected()));
    let post = next(&decisions);
    assert_eq!(post.class(), POST_RESTART);
    assert_eq!(post.actor(), Some(&child));
    assert_eq!(post.original_cause(), Some(&Jvm::from(&expected())));
    assert_eq!(post.cause(), Some(&Jvm::from(&dont_wanna())));
}

/// Fails on a message and then in the first two `postRestart`s.
struct FailsTwoRestarts(Arc<AtomicUsize>);
impl Actor for FailsTwoRestarts {
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        if self.0.fetch_add(1, Ordering::SeqCst) < 2 {
            return Err(Thrown::illegal_state("post-restart").raised());
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Err(Thrown::illegal_state("boom").raised())
    }
}

/// `OriginalRestartException` (`Actor.scala:253-268`, used by `SupervisorHierarchySpec.scala:435`): through nested
/// `PostRestartException`s down to the first failure.
#[test]
fn the_original_restart_cause_is_found_through_nested_restart_failures() {
    let system = RunningSystem::create("t-original-cause");
    let restarts = Arc::new(AtomicUsize::new(0));
    let props = Props::new(move || FailsTwoRestarts(restarts.clone()));
    let (child, decisions) = supervised(&system, props);

    child.tell("fail", None);

    let boom = next(&decisions);
    assert_eq!(boom, Jvm::from(&Thrown::illegal_state("boom")));
    assert_eq!(boom.original_cause(), None);
    assert_eq!(boom.original_restart_cause(), None);
    let first = next(&decisions);
    assert_eq!(first.original_cause(), Some(&boom));
    assert_eq!(first.original_restart_cause(), Some(&boom));
    let second = next(&decisions);
    assert_eq!(second.original_cause(), Some(&first));
    assert_eq!(second.original_restart_cause(), Some(&boom));
    assert_ne!(first, second);
}
