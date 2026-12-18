// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala (Apache-2.0).
//! `DeathWatchSpec.scala:144-151`, "notify with one Terminated message when an Actor is already dead": the watch is started
//! right after the `PoisonPill`, without waiting for the actor to stop, so it may reach a live or a closed mailbox.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, settle_for_absence, snapshot_of, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, PoisonPill, Props};
use rakka_actor::dispatch::Terminated;

type Log = Arc<Mutex<Vec<ActorRef>>>;

struct Empty;

impl Actor for Empty {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

/// Watches `terminal` as it starts and records whom each `Terminated` names.
struct StartsWatching {
    terminal: ActorRef,
    terminated: Log,
}

impl Actor for StartsWatching {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.terminal)?;
        Ok(())
    }

    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(terminated) = msg.downcast_ref::<Terminated>() else {
            return Ok(Handled::No);
        };
        let actor = terminated.actor.clone();
        self.terminated.lock().unwrap().push(actor);
        Ok(Handled::Yes)
    }
}

#[test]
fn notify_with_one_terminated_message_when_an_actor_is_already_dead() {
    let system = RunningSystem::create("already-dead");
    let mut watches = Vec::new();
    for _ in 0..50 {
        let terminal = system.actor_of(Props::new(|| Empty)).unwrap();
        terminal.tell(PoisonPill, None);

        let terminated = Log::default();
        let (watched, recorded) = (terminal.clone(), terminated.clone());
        system
            .actor_of(Props::new(move || StartsWatching {
                terminal: watched.clone(),
                terminated: recorded.clone(),
            }))
            .unwrap();

        wait_until("the Terminated", || !terminated.lock().unwrap().is_empty());
        watches.push((terminal, terminated));
    }
    settle_for_absence(); // a second Terminated would have arrived by now
    for (terminal, terminated) in watches {
        assert!(snapshot_of(&terminated) == [terminal]);
    }
}
