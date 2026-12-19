// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/Children.scala (Apache-2.0).
//! `systemInvoke`'s stash (`ActorCell.scala:499-553`): the state of a cell and the order in which what it deferred comes back.
//! Characterisation of existing behaviour (no RED). They create a real system and cells, so they are integration tests; they deviate
//! from `docs/testing-policy.md` §4 by living under `src/`, because the batch of system messages one turn drains is only controllable with the crate's test executor and
//! `send_system`. Substituted boundary: the executor, and the `Failed` messages are sent by the test instead of by failing children.

use super::*;
use crate::actor::async_creation_tests::{Fixture, Log, joined};
use crate::actor::children::{Children, SuspendReason};
use crate::actor::failure::Failure;
use crate::actor::pekko_names_tests::{illegal_state, named_error};
use crate::actor::props::Handled;
use crate::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use std::collections::BTreeMap;

type Born = Arc<Mutex<Vec<ActorRef>>>;

/// On `"go"` makes the children `first`, `second` and `dying`; `preRestart` stops `dying` only, and the decider logs each cause.
struct Parent(Log, Born);

impl Actor for Parent {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let log = self.0.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            let message = named_error(Some(cause)).message.clone().unwrap_or_default();
            log.lock().unwrap().push(format!("decides {message}"));
            Directive::Resume
        })
        .into()
    }
    fn pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.0.lock().unwrap().push("preRestart".to_owned());
        ctx.stop(&self.1.lock().unwrap()[2]);
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.lock().unwrap().push("postRestart".to_owned());
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        for name in ["first", "second", "dying"] {
            let child = Props::new(|| crate::actor::async_creation_tests::Idle);
            let child = ctx.actor_of_named(child, name).unwrap();
            self.1.lock().unwrap().push(child);
        }
        Ok(Handled::Yes)
    }
}

struct Waiting {
    fixture: Fixture,
    parent: ActorRef,
    children: Vec<ActorRef>,
    log: Log,
}

impl Waiting {
    /// A parent that was suspended `suspensions` times and then told to restart: it waits for `dying`, whose turn has not run.
    fn restart(system_name: &str, suspensions: usize) -> Waiting {
        let fixture = Fixture::in_system(system_name);
        let (log, born) = (Log::default(), Born::default());
        let props = {
            let (log, born) = (log.clone(), born.clone());
            Props::new(move || Parent(log.clone(), born.clone()))
        };
        let parent = fixture.system.actor_of_named(props, "parent").unwrap();
        let parent = fixture.started("parent", parent);
        parent.tell("go", None);
        fixture.executor.run_until_idle();
        let children = born.lock().unwrap().clone();
        for _ in 0..suspensions {
            parent.send_system(SystemMessage::Suspend);
        }
        let cause = illegal_state("restart");
        parent.send_system(SystemMessage::Recreate { cause });
        let waiting = Waiting {
            fixture,
            parent,
            children,
            log,
        };
        waiting.turn_of("parent");
        assert_eq!(joined(&waiting.log), "preRestart");
        waiting
    }

    fn turn_of(&self, name: &str) {
        self.fixture.executor.run_next_of(name);
    }

    fn failed(&self, child: usize, message: &str) {
        self.parent.send_system(SystemMessage::Failed {
            child: self.children[child].clone(),
            cause: illegal_state(message),
        });
    }
}

/// The deferred messages run as soon as the state goes down, before the rest of the batch and in arrival order
/// (`rest.reversePrepend(unstashAll())`, `ActorCell.scala:546-548`).
#[test]
fn deferred_failures_run_in_arrival_order_before_the_rest_of_the_batch() {
    let waiting = Waiting::restart("t-stash-order", 1);
    waiting.failed(0, "first");
    waiting.failed(1, "second");
    waiting.turn_of("parent");
    assert_eq!(joined(&waiting.log), "preRestart", "both are deferred");
    // `dying` terminates: the parent now finds its death and, behind it in the same batch, one more failure
    waiting.turn_of("dying");
    waiting.failed(0, "third");
    waiting.turn_of("parent");
    assert_eq!(
        joined(&waiting.log),
        "preRestart, postRestart, decides first, decides second, decides third"
    );
}

/// Each state defers a subset of the one above it (`ActorCell.scala:546-548`): a restart that ends in a still suspended cell takes the
/// stash back and defers the `Failed` again, until the `Resume` that lifts the last suspension.
#[test]
fn a_failure_deferred_while_waiting_stays_deferred_while_the_cell_is_still_suspended() {
    let waiting = Waiting::restart("t-stash-states", 2);
    waiting.failed(0, "late");
    waiting.turn_of("parent");
    waiting.turn_of("dying");
    waiting.turn_of("parent");
    assert_eq!(joined(&waiting.log), "preRestart, postRestart");
    waiting
        .parent
        .send_system(SystemMessage::Resume { cause: None });
    waiting.turn_of("parent");
    assert_eq!(
        joined(&waiting.log),
        "preRestart, postRestart, decides late"
    );
}

/// The way down from waiting stops at suspended (`ActorCell.scala:546-548`): what is deferred only while waiting, a `Resume`, is
/// taken back there and runs. A cell that took the stash back only on reaching the default state would stay suspended for ever.
#[test]
fn a_resume_deferred_while_waiting_runs_when_the_restart_ends_still_suspended() {
    let waiting = Waiting::restart("t-stash-resume", 2);
    waiting
        .parent
        .send_system(SystemMessage::Resume { cause: None });
    waiting.failed(0, "late");
    waiting.turn_of("parent");
    assert_eq!(joined(&waiting.log), "preRestart", "both are deferred");
    waiting.turn_of("dying");
    waiting.turn_of("parent");
    assert_eq!(
        joined(&waiting.log),
        "preRestart, postRestart, decides late"
    );
}

/// Hands out the cell of the actor from its factory.
struct Holder;
impl Actor for Holder {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

/// `calculateState` (`ActorCell.scala:501-504`): waiting for the children of a `Recreation` or a `Creation` comes before the
/// suspension of the mailbox; every other container leaves the mailbox to say.
#[test]
fn the_state_is_waiting_only_for_a_recreation_or_a_creation() {
    let fixture = Fixture::in_system("t-stash-calculate");
    let born: Arc<Mutex<Option<Arc<ActorCell>>>> = Arc::default();
    let props = {
        let born = born.clone();
        Props::new_with_context(move |ctx: &mut ActorContext| {
            *born.lock().unwrap() = Some(ctx.cell.clone());
            Holder
        })
    };
    let actor = fixture.system.actor_of_named(props, "holder").unwrap();
    fixture.started("holder", actor);
    let cell = born.lock().unwrap().take().expect("created");
    let state_with = |reason: Option<SuspendReason>| {
        *cell.children.lock().unwrap() = match reason {
            Some(reason) => Children::Terminating {
                c: BTreeMap::new(),
                to_die: Vec::new(),
                reason,
            },
            None => Children::Empty,
        };
        cell.delivery_state()
    };
    let table = || {
        [
            state_with(None),
            state_with(Some(SuspendReason::UserRequest)),
            state_with(Some(SuspendReason::Termination)),
            state_with(Some(SuspendReason::Recreation)),
            state_with(Some(SuspendReason::Creation)),
        ]
    };
    use DeliveryState::{Default, Suspended, WaitingForChildren as Waiting};
    assert_eq!(table(), [Default, Default, Default, Waiting, Waiting]);
    cell.status.suspend();
    assert_eq!(table(), [Suspended, Suspended, Suspended, Waiting, Waiting]);
    cell.status.resume();
    state_with(None); // so that the actor can terminate
}
