// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSystem.scala:771-778,939-942 and actor-tests/src/test/scala/org/apache/pekko/actor/LocalActorRefProviderSpec.scala:109-129 (Apache-2.0).
//! `systemActorOf`, and the `Props` a terminated actor no longer retains. Expected values are those of the recorded cases
//! `sl-system-actor-*` and `sl-props-released`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, wait_until};

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::ErrorClass;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;

const WAIT: Duration = Duration::from_secs(10);

/// Says its name when it stops.
struct Stops(Sender<String>);

impl Actor for Stops {
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let name = ctx.self_ref().path().name().to_owned();
        self.0.send(name).unwrap();
        Ok(())
    }
}

fn stops(says: &Sender<String>) -> Props {
    let says = says.clone();
    Props::new_with_context(move |_| Stops(says.clone()))
}

#[test]
fn a_system_actor_lives_under_the_system_guardian() {
    let system = RunningSystem::create("system-actor");
    let (says, stopped) = channel();
    let actor = system.system_actor_of(stops(&says), "mine").unwrap();
    assert_eq!(actor.path().to_string(), "pekko://system-actor/system/mine");
    assert_eq!(actor.path().parent(), *system.system_guardian().path());
    let duplicate = system.system_actor_of(stops(&says), "mine").unwrap_err();
    assert_eq!(duplicate.class(), ErrorClass::InvalidActorName);
    system.stop(&actor);
    assert_eq!(stopped.recv_timeout(WAIT).unwrap(), "mine");
}

#[test]
fn system_actors_stop_after_the_user_actors() {
    let system = ActorSystem::create("system-last").unwrap();
    let (says, stopped) = channel();
    system.system_actor_of(stops(&says), "last").unwrap();
    system.actor_of_named(stops(&says), "first").unwrap();
    system.terminate().wait(WAIT).unwrap().unwrap();
    let order: Vec<String> = stopped.try_iter().collect();
    assert_eq!(order, ["first", "last"]);
}

/// Holds what its factory captured, and makes a child from other captures.
struct Holds;

impl Actor for Holds {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

fn holding(captured: &Arc<()>) -> Props {
    let captured = captured.clone();
    Props::new_with_context(move |_| {
        let _ = &captured;
        Holds
    })
}

#[test]
fn a_terminated_actor_does_not_retain_its_props() {
    let system = RunningSystem::create("released-props");
    let captured = Arc::new(());
    // `system.actorOf` and `context.actorOf` make their cells differently
    let top: ActorRef = system.actor_of(holding(&captured)).unwrap();
    let (made, child) = channel();
    let in_child = captured.clone();
    let parent = system
        .actor_of(Props::new_with_context(move |ctx| {
            made.send(ctx.actor_of(holding(&in_child)).unwrap())
                .unwrap();
            Holds
        }))
        .unwrap();
    let child = child.recv_timeout(WAIT).unwrap();
    wait_until("both actors hold the capture", || {
        Arc::strong_count(&captured) > 1
    });
    system.stop(&top);
    system.stop(&parent);
    // the references are still alive; only the factory of `parent`, gone with it, and the two props held the capture
    wait_until("the props are released", || {
        Arc::strong_count(&captured) == 1
    });
    assert!(top.is_terminated() && child.is_terminated());
}
