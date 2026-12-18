// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/ActorLifeCycleSpec.scala, actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/ActorRefSpec.scala (Apache-2.0).
//! What the specs assert about a creation that fails (AC-CELL-002.2), with real actors; ported after the behaviour existed: parity
//! evidence, not TDD tests. The specs' `ask` is replaced by `tell` plus a channel and `withinTimeRange` has no counterpart yet
//! (AC-SUP-006.2). The same supervision is recorded from Pekko 2.0.0 as `cf-prestart-retries` and `cf-prestart-restart-ok`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Jvm;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::event::{Channel, ErrorEvent};

const INITIALIZATION: &str = "org.apache.pekko.actor.ActorInitializationException";

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// The specs' supervisors: one child made in `preStart`, sent every message the supervisor gets. A failed creation is answered
/// `Restart`, anything else `otherwise`.
struct Supervisor {
    child: Props,
    max: i32,
    otherwise: Directive,
    made: Option<rakka_actor::actor::ActorRef>,
}

impl Actor for Supervisor {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let otherwise = self.otherwise;
        OneForOneStrategy::new(self.max, move |cause: &Failure| {
            if Jvm::of(cause).is_a(INITIALIZATION) {
                Directive::Restart
            } else {
                otherwise
            }
        })
        .into()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.made = Some(ctx.actor_of_named(self.child.clone(), "child").unwrap());
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        ctx.forward(self.made.as_ref().unwrap(), msg.clone());
        Ok(Handled::Yes)
    }
}

fn supervisor(child: Props, max: i32, otherwise: Directive) -> Props {
    Props::new(move || Supervisor {
        child: child.clone(),
        max,
        otherwise,
        made: None,
    })
}

/// A child whose `preStart` throws while its generation is below `failures`; it reports each `preStart` and answers `ping`.
struct Child {
    generation: usize,
    failures: usize,
    out: Sender<String>,
}

impl Child {
    fn props(failures: usize, out: Sender<String>) -> Props {
        let generations = Arc::new(AtomicUsize::new(0));
        Props::new(move || Child {
            generation: generations.fetch_add(1, Ordering::SeqCst),
            failures,
            out: out.clone(),
        })
    }
}

impl Actor for Child {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.out
            .send(format!("preStart {}", self.generation))
            .unwrap();
        if self.generation < self.failures {
            throw(Throwable::new(
                "java.lang.Exception",
                Some("test exception"),
            ));
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.out.send("pong".to_owned()).unwrap();
        Ok(Handled::Yes)
    }
}

/// "not break supervisor strategy due to unhandled exception in preStart" (`ActorLifeCycleSpec.scala:165-190`).
#[test]
fn a_pre_start_that_always_throws_is_retried_three_times() {
    let system = RunningSystem::create("t-creation-retries");
    let (out, seen) = channel();
    let child = Child::props(usize::MAX, out);
    system
        .actor_of(supervisor(child, 3, Directive::Escalate))
        .unwrap();
    for generation in 0..=3 {
        assert_eq!(next(&seen), format!("preStart {generation}"));
    }
    let more = seen.recv_timeout(Duration::from_millis(300));
    assert!(more.is_err(), "unexpected {more:?}");
}

/// "supervise exceptions on child actor initialize" (`SupervisorSpec.scala:546-569`, `Child` at `:98-107`).
#[test]
fn a_custom_restart_of_a_failed_creation_gives_a_working_second_child() {
    let system = RunningSystem::create("t-creation-restart");
    let (out, seen) = channel();
    let parent = system
        .actor_of_named(
            supervisor(Child::props(1, out), -1, Directive::Stop),
            "parent",
        )
        .unwrap();
    parent.tell("ping", None);
    assert_eq!(
        [next(&seen), next(&seen), next(&seen)],
        ["preStart 0", "preStart 1", "pong"]
    );
}

struct Errors(Sender<(String, Option<String>)>);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            let text = jvm_view::cause(error).message().map(str::to_owned);
            self.0
                .send((jvm_view::cause(error).class().to_owned(), text))
                .unwrap();
        }
        Ok(Handled::Yes)
    }
}

struct Unmade;
impl Actor for Unmade {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

/// "insert its path in a ActorInitializationException" (`ActorRefSpec.scala:277-286`).
#[test]
fn the_message_of_the_exception_starts_with_the_path_of_the_actor() {
    let system = RunningSystem::create("t-creation-path");
    let (out, errors) = channel();
    let listener = system
        .actor_of(Props::new(move || Errors(out.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    let failing = Props::new(|| -> Unmade { throw(Throwable::illegal_state("ctor")) });
    system.actor_of_named(failing, "failingActor").unwrap();
    let (class, message) = next(&errors);
    assert_eq!(class, INITIALIZATION);
    let expected = "pekko://t-creation-path/user/failingActor: exception during creation, root cause message: [ctor]";
    assert_eq!(message.as_deref(), Some(expected));
    let more = errors.recv_timeout(Duration::from_millis(300));
    assert!(more.is_err(), "unexpected {more:?}");
}
