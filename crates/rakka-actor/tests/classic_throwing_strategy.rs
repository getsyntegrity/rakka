// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala (Apache-2.0).
//! A `supervisor_strategy` that panics fails the supervisor itself (`handleFailure`, `handleChildTerminated`) instead of
//! being replaced by the default one. The other paths are the cases `st-*` recorded from Pekko 2.0.0.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::event::{Channel, ErrorEvent};

/// Resumes its child, a [`Parent`], and reports what that one failed with.
struct Top(Sender<String>, Sender<ActorRef>);

impl Actor for Top {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let born = self.1.clone();
        ctx.actor_of_named(Props::new(move || Parent(born.clone())), "p")
            .unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let seen = self.0.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            seen.send(cause.to_string()).unwrap();
            Directive::Resume
        })
        .into()
    }
}

/// Its strategy panics; it has one child, which fails on any message.
struct Parent(Sender<ActorRef>);

impl Actor for Parent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = ctx.actor_of_named(Props::new(|| Child), "c").unwrap();
        self.0.send(child).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        throw(Throwable::illegal_state("strategy"));
    }
}

struct Child;

impl Actor for Child {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::illegal_state("boom"));
    }
}

/// Hands the `Error`s published by anything under `top` to the test.
struct Probe(Sender<String>);

impl Actor for Probe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>()
            && error.log_source.ends_with("/top/p")
        {
            let message = jvm_view::message(error).unwrap_or_else(|| "null".to_owned());
            self.0
                .send(format!("{}|{message}", jvm_view::cause(error)))
                .unwrap();
        }
        Ok(Handled::Yes)
    }
}

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// The running system, the grandchild, and what `top` decided about.
fn start(name: &str) -> (RunningSystem, ActorRef, Receiver<String>) {
    let system = RunningSystem::create(name);
    let (decided, decisions) = channel();
    let (born, child) = channel();
    let top = Props::new(move || Top(decided.clone(), born.clone()));
    system.actor_of_named(top, "top").unwrap();
    let child = next(&child);
    (system, child, decisions)
}

#[test]
fn a_strategy_that_panics_on_a_child_failure_fails_the_supervisor_with_what_it_threw() {
    let (_system, child, decisions) = start("t-strategy-failed");
    child.tell("go", None);
    assert_eq!(
        next(&decisions),
        "java.lang.IllegalStateException: strategy"
    );
}

#[test]
fn a_strategy_that_panics_on_a_child_termination_is_published_and_fails_the_supervisor() {
    let (system, child, decisions) = start("t-strategy-terminated");
    let (sender, errors) = channel();
    let probe = system
        .actor_of(Props::new(move || Probe(sender.clone())))
        .unwrap();
    system.event_stream().subscribe(&probe, Channel::Error);
    system.stop(&child);
    assert_eq!(
        next(&errors),
        "java.lang.IllegalStateException: strategy|handleChildTerminated failed"
    );
    assert_eq!(
        next(&decisions),
        "java.lang.IllegalStateException: strategy"
    );
}
