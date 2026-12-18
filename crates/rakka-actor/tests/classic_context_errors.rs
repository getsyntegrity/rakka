// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/DeathWatch.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! What an actor asks of its context and cannot have is a typed error it can handle; with `?` it is the failure of the actor, as the
//! exception is in Pekko. A factory fails by returning an error.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::{Failure, FailureKind};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::actor::{UnbecomeError, WatchError, WrongActorType};

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

struct Idle;
impl Actor for Idle {}

/// Creates one child, tells it `"go"` and reports what it fails with.
struct Reports(Props, Sender<Failure>);
impl Actor for Reports {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.actor_of(self.0.clone())?.tell("go", None);
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let failed = self.1.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            failed.send(cause.clone()).unwrap();
            Directive::Stop
        })
        .into()
    }
}

fn failure_of(child: Props) -> Failure {
    let system = RunningSystem::create("context-errors");
    let (failed, failures) = channel();
    let parent = Props::new(move || Reports(child.clone(), failed.clone()));
    system.actor_of(parent).unwrap();
    next(&failures)
}

struct WatchesTwice(Sender<WatchError>);
impl Actor for WatchesTwice {
    fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        let subject = ctx.actor_of_named(Props::new(|| Idle), "subject")?;
        ctx.watch_with(&subject, "first")?;
        ctx.watch_with(&subject, "first")?;
        self.0.send(ctx.watch(&subject).unwrap_err())?;
        ctx.watch_with(&subject, "second")?;
        Ok(Handled::Yes)
    }
}

#[test]
fn watching_again_with_another_message_is_an_error_the_actor_can_handle_or_fail_with() {
    let (handled, seen) = channel();
    let failure = failure_of(Props::new(move || WatchesTwice(handled.clone())));
    let handled = next(&seen);
    assert_eq!(handled.subject.path().name(), "subject");
    assert_eq!((&*handled.previous, &*handled.new), ("Some(first)", "None"));
    let failed: &WatchError = failure.downcast_ref().expect("a watch error");
    assert_eq!(failed.subject, handled.subject);
    assert_eq!(failed.new, "Some(second)");
}

#[test]
fn unbecome_without_an_actor_is_an_error_of_the_factory() {
    let failure = failure_of(Props::try_new(|ctx| {
        ctx.unbecome()?;
        Ok(Idle)
    }));
    let FailureKind::Initialization { cause, .. } = failure.kind() else {
        panic!("another kind: {failure}");
    };
    assert!(cause.downcast_ref::<UnbecomeError>().is_some());
}

#[derive(Debug, PartialEq)]
struct NoResource;
impl fmt::Display for NoResource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no resource")
    }
}
impl std::error::Error for NoResource {}

#[test]
fn an_error_returned_by_a_factory_fails_the_creation_with_it() {
    let failure = failure_of(Props::try_new(|_| -> Result<Idle, Failure> {
        Err(NoResource.into())
    }));
    let FailureKind::Initialization { cause, .. } = failure.kind() else {
        panic!("another kind: {failure}");
    };
    assert_eq!(cause.downcast_ref(), Some(&NoResource));
}

struct BecomesAnother;
impl Actor for BecomesAnother {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.become_behavior(|_: &mut Idle, _, _| Ok(Handled::Yes));
        Ok(())
    }
}

#[test]
fn a_behavior_of_another_actor_type_fails_the_actor_with_both_types() {
    let failure = failure_of(Props::new(|| BecomesAnother));
    let wrong: &WrongActorType = failure.downcast_ref().expect("a wrong type");
    assert!(wrong.actor.ends_with("BecomesAnother"));
    assert!(wrong.wanted.ends_with("Idle"));
}
