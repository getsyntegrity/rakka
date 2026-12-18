// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:226-234, actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:677-681 and actor-tests/src/test/scala/org/apache/pekko/actor/dispatch/ActorModelSpec.scala:423-456 (Apache-2.0).
//! A thrown `java.lang.InterruptedException`, with real actors. Only what is observable without the interrupt flag of a JVM
//! thread, which has no counterpart here (Owner, 2026-11-28). Expected values: Pekko 2.0.0, `cases/scenario-interrupted.jsonl`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Jvm;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{
    Directive, OneForOneStrategy, SupervisorStrategy, default_decider,
};
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, ErrorEvent};

const INTERRUPTED: &str = "java.lang.InterruptedException";
const WRAPPER: &str = "org.apache.pekko.actor.ActorInterruptedException";
const INITIALIZATION: &str = "org.apache.pekko.actor.ActorInitializationException";

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

fn interrupted(message: Option<&str>) -> Throwable {
    Throwable::new(INTERRUPTED, message)
}

/// Where a [`Child`] throws.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Receive,
    Factory,
    PreStart,
    PostStop,
}

/// Reports `received <text>` and `post-stop`; throws `thrown` where `at` says, `Receive` meaning on "boom".
struct Child {
    at: At,
    thrown: Throwable,
    seen: Sender<String>,
}
impl Actor for Child {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        if self.at == At::PreStart {
            throw(self.thrown.clone());
        }
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.seen.send("post-stop".to_owned()).unwrap();
        if self.at == At::PostStop {
            throw(self.thrown.clone());
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let text = *msg.downcast_ref::<&str>().unwrap();
        self.seen.send(format!("received {text}")).unwrap();
        if text == "boom" && self.at == At::Receive {
            throw(self.thrown.clone());
        }
        Ok(Handled::Yes)
    }
}

/// The parent of one [`Child`]: it passes on every cause it decides about, and the `Terminated` of the child.
struct Parent {
    child: Props,
    born: Sender<ActorRef>,
    decided: Sender<Jvm>,
    seen: Sender<String>,
    decide: fn(&Failure) -> Directive,
}
impl Actor for Parent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = ctx.actor_of(self.child.clone()).unwrap();
        ctx.watch(&child)?;
        self.born.send(child).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (decided, decide) = (self.decided.clone(), self.decide);
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            decided.send(Jvm::of(cause)).unwrap();
            decide(cause)
        })
        .into()
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<Terminated>() {
            self.seen.send("terminated".to_owned()).unwrap();
        }
        Ok(Handled::Yes)
    }
}

struct Family {
    system: RunningSystem,
    child: ActorRef,
    decided: Receiver<Jvm>,
    seen: Receiver<String>,
}

fn family(name: &str, at: At, thrown: Throwable, decide: fn(&Failure) -> Directive) -> Family {
    let system = RunningSystem::create(name);
    let (born, child) = channel();
    let (decided, decisions) = channel();
    let (seen, events) = channel();
    let child_seen = seen.clone();
    let props = Props::new(move || {
        if at == At::Factory {
            throw(thrown.clone());
        }
        Child {
            at,
            thrown: thrown.clone(),
            seen: child_seen.clone(),
        }
    });
    system
        .actor_of(Props::new(move || Parent {
            child: props.clone(),
            born: born.clone(),
            decided: decided.clone(),
            seen: seen.clone(),
            decide,
        }))
        .unwrap();
    Family {
        child: next(&child),
        system,
        decided: decisions,
        seen: events,
    }
}

/// `ActorModelSpec` "continue to process messages when a thread gets interrupted and throws an exception" (`:423-456`):
/// the failure reaches the supervisor wrapped, and the actor goes on after the default restart.
#[test]
fn an_interrupted_receive_reaches_the_supervisor_wrapped_and_the_actor_goes_on() {
    let declared = Throwable::new("a.LocalInterrupt", Some("Ping!"))
        .with_superclasses(["java.lang.InterruptedException"]);
    for (name, thrown) in [
        ("t-ie-receive", interrupted(Some("Ping!"))),
        ("t-ie-silent", interrupted(None)),
        ("t-ie-declared", declared),
    ] {
        let family = family(name, At::Receive, thrown.clone(), default_decider);

        family.child.tell("boom", None);
        family.child.tell("next", None);

        let cause = next(&family.decided);
        assert_eq!(cause.class(), WRAPPER, "{name}");
        assert_eq!(cause.message(), thrown.message(), "{name}");
        assert_eq!(cause.cause(), Some(&Jvm::from(&thrown)), "{name}");
        assert!(cause.is_a("java.lang.RuntimeException"), "{name}");
        assert!(cause.is_a("org.apache.pekko.PekkoException"), "{name}");
        assert!(!cause.is_a(INTERRUPTED), "{name}");
        for expected in ["received boom", "post-stop", "received next"] {
            assert_eq!(next(&family.seen), expected, "{name}");
        }
        drop(family.system);
    }
}

/// The same spec with its sequence: two interruptions between messages, none of which is lost. Its `ask`s are tells here
/// (the replies of the interrupting messages come from the actor itself, not from supervision). Written after the code.
#[test]
fn messages_between_two_interruptions_are_all_processed() {
    let ping = interrupted(Some("Ping!"));
    let family = family("t-ie-spec", At::Receive, ping.clone(), default_decider);
    let sent = ["foo", "bar", "boom", "foo2", "boom", "bar2"];

    for text in sent {
        family.child.tell(text, None);
    }

    for _ in 0..2 {
        let cause = next(&family.decided);
        assert_eq!(cause.class(), WRAPPER);
        assert_eq!(cause.cause().and_then(Jvm::message), Some("Ping!"));
    }
    let mut received = Vec::new();
    while received.len() < sent.len() {
        if let Some(text) = next(&family.seen).strip_prefix("received ") {
            received.push(text.to_owned());
        }
    }
    assert_eq!(received, sent);
}

/// `ActorCell.create`: the actor was never made,so the default decider stops it and nothing post-stops.
#[test]
fn an_interrupted_creation_fails_the_initialization_and_stops_the_actor() {
    for (name, at) in [
        ("t-ie-factory", At::Factory),
        ("t-ie-prestart", At::PreStart),
    ] {
        let family = family(name, at, interrupted(Some("hook")), default_decider);

        let failure = next(&family.decided);

        assert_eq!(failure.class(), INITIALIZATION, "{name}");
        let path = family.child.path();
        let text = format!("{path}: interruption during creation");
        assert_eq!(failure.message(), Some(text.as_str()), "{name}");
        assert_eq!(
            failure.cause(),
            Some(&Jvm::from(&interrupted(Some("hook")))),
            "{name}"
        );
        assert_eq!(failure.actor(), Some(&family.child), "{name}");
        assert_eq!(next(&family.seen), "terminated", "{name}"); // and no `post-stop` before it
    }
}

/// `setFailedFatally` leaves no perpetrator, so `faultCreate` refuses to make the actor again (`assert(perpetrator == self)`).
#[test]
fn an_interrupted_creation_is_not_made_again_by_resume_or_restart() {
    fn resume(cause: &Failure) -> Directive {
        match Jvm::of(cause).class() {
            INITIALIZATION => Directive::Resume,
            _ => Directive::Stop,
        }
    }
    fn restart(cause: &Failure) -> Directive {
        match Jvm::of(cause).class() {
            INITIALIZATION => Directive::Restart,
            _ => Directive::Stop,
        }
    }
    for (name, directive, decide) in [
        ("t-ie-resumed", "Resume", resume as fn(&Failure) -> _),
        ("t-ie-restarted", "Recreate", restart),
    ] {
        let family = family(name, At::PreStart, interrupted(Some("hook")), decide);
        let failure = next(&family.decided);
        assert_eq!(failure.class(), INITIALIZATION, "{name}: {directive}");

        let refused = next(&family.decided);

        assert_eq!(refused.class(), "java.lang.AssertionError", "{name}");
        assert_eq!(refused.message(), Some("assertion failed"), "{name}");
        assert_eq!(next(&family.seen), "terminated", "{name}");
    }
}

struct Errors(Sender<(Jvm, Option<String>)>);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            let report = (jvm_view::cause(error), jvm_view::message(error));
            self.0.send(report).unwrap();
        }
        Ok(Handled::Yes)
    }
}

/// `finishTerminate`: an interrupted `postStop` is logged like any other and the termination goes on. Characterisation:
/// it held before `InterruptedException` had a meaning of its own here.
#[test]
fn an_interrupted_post_stop_is_logged_and_the_actor_terminates() {
    let family = family(
        "t-ie-poststop",
        At::PostStop,
        interrupted(Some("hook")),
        default_decider,
    );
    let (reports, errors) = channel();
    let listener = family
        .system
        .actor_of(Props::new(move || Errors(reports.clone())))
        .unwrap();
    family
        .system
        .event_stream()
        .subscribe(&listener, Channel::Error);

    family.system.stop(&family.child);

    assert_eq!(next(&family.seen), "post-stop");
    assert_eq!(next(&family.seen), "terminated");
    let hook = Some("hook".to_owned());
    assert_eq!(next(&errors), (Jvm::from(&interrupted(Some("hook"))), hook));
}
