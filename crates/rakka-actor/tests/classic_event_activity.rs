// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala (Apache-2.0).
//! An error event says what its reporter was doing, with the failures involved as data: no reader has to take them out of a sentence
//! (ADR-0002, "Diagnostics").

#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;

use jvm_view::Thrown;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::failure::{Failure, FailureKind};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::event::{Activity, Channel, ErrorEvent};

struct Errors(Sender<ErrorEvent>);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let _ = self
            .0
            .send(msg.downcast_ref::<ErrorEvent>().unwrap().clone());
        Ok(Handled::Yes)
    }
}

/// Fails its first `pre_start`, and every message it gets.
struct Child(Arc<AtomicBool>);
impl Actor for Child {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        if !self.0.swap(true, Ordering::SeqCst) {
            return Err(Thrown::illegal_state("first start").raised());
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Err(Thrown::illegal_state("message").raised())
    }
}

struct Boss(Directive);
impl Actor for Boss {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let started = Arc::new(AtomicBool::new(false));
        let child = Props::new(move || Child(started.clone()));
        let child = ctx.actor_of_named(child, "child").unwrap();
        child.tell("go", None);
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let directive = self.0;
        OneForOneStrategy::new(-1, move |_: &Failure| directive).into()
    }
}

fn errors_of_a_child(system: &str, directive: Directive) -> Receiver<ErrorEvent> {
    let system = ActorSystem::create(system).unwrap();
    let (tell, told) = channel();
    let tell = Mutex::new(tell);
    let listener = Props::new(move || Errors(tell.lock().unwrap().clone()));
    let listener = system.actor_of_named(listener, "errors").unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    system
        .actor_of_named(Props::new(move || Boss(directive)), "boss")
        .unwrap();
    told
}

fn next(errors: &Receiver<ErrorEvent>) -> ErrorEvent {
    errors
        .recv_timeout(Duration::from_secs(5))
        .expect("an error event")
}

#[test]
fn a_resume_that_becomes_a_creation_names_the_directive_and_the_failure() {
    let errors = errors_of_a_child("activity-create", Directive::Resume);
    let Activity::IntoCreate { directive, failure } = next(&errors).activity else {
        panic!("another activity");
    };
    assert_eq!(directive, Directive::Resume);
    let failure = failure.unwrap();
    let FailureKind::Initialization { cause, .. } = failure.kind() else {
        panic!("another failure: {failure}");
    };
    assert!(cause.to_string().contains("first start"));
}

#[test]
fn a_supervised_failure_is_told_apart_from_a_change_of_directive() {
    let errors = errors_of_a_child("activity-restart", Directive::Restart);
    assert!(matches!(next(&errors).activity, Activity::Supervising));
    let changed = next(&errors).activity;
    assert!(matches!(
        changed,
        Activity::IntoCreate {
            directive: Directive::Restart,
            ..
        }
    ));
}
