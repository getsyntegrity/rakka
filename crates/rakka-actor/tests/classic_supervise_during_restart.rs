// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala and actor/src/main/scala/org/apache/pekko/dispatch/sysmsg/SystemMessage.scala (Apache-2.0).
//! `Supervise` does not wait for a restart (AC-CELL-013.2): it is handled while the actor waits for its children to die, so a child
//! that `pre_restart` makes and stops is still a known child then. The expectations are those of the case
//! `rc-supervise-mid-restart` recorded from Pekko 2.0.0. Every wait is bounded.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, Handled, Props, default_pre_restart,
};
use rakka_actor::event::{Channel, ErrorEvent};

/// Reports its `post_stop`.
struct Brief(Sender<String>);

impl Actor for Brief {
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.0.send("child post-stop".to_owned()).unwrap();
        Ok(())
    }
}

/// Fails on every message. Its `pre_restart` makes a child, which the default part then stops.
struct Failing(Sender<String>);

impl Actor for Failing {
    fn pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        r: &Failure,
        m: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        let log = self.0.clone();
        let child = Props::new(move || Brief(log.clone()));
        ctx.actor_of_named(child, "x").unwrap();
        default_pre_restart(self, ctx, r, m)
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.send("restarted".to_owned()).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::illegal_state("boom"));
    }
}

struct Errors(Sender<String>);

impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(error) = msg.downcast_ref::<ErrorEvent>() else {
            return Ok(Handled::No);
        };
        self.0
            .send(jvm_view::message(error).clone().unwrap())
            .unwrap();
        Ok(Handled::Yes)
    }
}

fn next(receiver: &Receiver<String>) -> String {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

#[test]
fn a_child_made_and_stopped_in_pre_restart_is_known_when_its_supervise_arrives() {
    let system = RunningSystem::create("t-supervise-mid-restart");
    let (errors, published) = channel();
    let collector = system
        .actor_of(Props::new(move || Errors(errors.clone())))
        .unwrap();
    system.event_stream().subscribe(&collector, Channel::Error);
    let (log, logged) = channel();
    let actor = system
        .actor_of_named(Props::new(move || Failing(log.clone())), "p")
        .unwrap();

    for _ in 0..2 {
        actor.tell("boom", None);
        // the restart waits for the child, so the child is gone before the new instance exists
        assert_eq!(next(&logged), "child post-stop");
        assert_eq!(next(&logged), "restarted");
    }

    // only the supervisor's two reports: a `Supervise` that had waited would be reported between them, its child being gone
    assert_eq!([next(&published), next(&published)], ["boom", "boom"]);
}
