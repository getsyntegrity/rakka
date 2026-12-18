// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/ReceiveTimeout.scala, actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala (Apache-2.0).
//! A receive timeout the scheduler refuses, and a handler slower than its timeout (AC-CELL-017).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{Gate, RunningSystem, owned_strings, settle_for_absence, snapshot_of, wait_until};

use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props, ReceiveTimeout};
use rakka_actor::actor::system::Settings;
use rakka_actor::event::{Channel, ErrorEvent};

type Log = Arc<Mutex<Vec<String>>>;

/// More ticks of 10 ms than the scheduler can count.
const TOO_LONG: Duration = Duration::from_secs(30_000_000);
const REFUSED: &str = "Task scheduled with [30000000] seconds delay, which is too far in future, maximum delay is [21474835] seconds";

/// Records what happens to it. "big" asks for [`TOO_LONG`], "block" waits for the gate, "crash" fails it.
#[derive(Clone, Default)]
struct Probe {
    name: &'static str,
    log: Log,
    gate: Arc<Gate>,
    in_pre_start: Option<Duration>,
    in_post_restart: Option<Duration>,
}

impl Probe {
    fn record(&self, what: &str) {
        let entry = format!("{}{what}", self.name);
        self.log.lock().unwrap().push(entry);
    }
}

impl Actor for Probe {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.record("pre-start");
        if self.in_pre_start.is_some() {
            ctx.set_receive_timeout(self.in_pre_start);
        }
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        ctx.set_receive_timeout(self.in_post_restart);
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.record("post-stop");
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<ReceiveTimeout>() {
            ctx.set_receive_timeout(None);
            self.record("timeout");
            return Ok(Handled::Yes);
        }
        let text = msg.downcast_ref::<&str>().copied().unwrap_or("?");
        self.record(text);
        match text {
            "big" => ctx.set_receive_timeout(Some(TOO_LONG)),
            "block" => self.gate.hold_until_released(),
            "crash" => throw(Throwable::illegal_state("crash")),
            _ => {}
        }
        Ok(Handled::Yes)
    }
}

/// Records every published error as the class of its cause and its message.
struct Errors(Log);

impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(error) = msg.downcast_ref::<ErrorEvent>() else {
            return Ok(Handled::No);
        };
        let class = jvm_view::cause(error)
            .class()
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_owned();
        let message = jvm_view::message(error).clone().unwrap_or_default();
        self.0.lock().unwrap().push(format!("{class}: {message}"));
        Ok(Handled::Yes)
    }
}

fn errors_of(system: &RunningSystem) -> Log {
    let errors = Log::default();
    let published = errors.clone();
    let listener = system
        .actor_of(Props::new(move || Errors(published.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    errors
}

fn spawn(system: &RunningSystem, probe: &Probe) -> ActorRef {
    let probe = probe.clone();
    system.actor_of(Props::new(move || probe.clone())).unwrap()
}

#[test]
fn a_refused_timeout_set_in_pre_start_fails_the_creation() {
    let system = RunningSystem::create("t-rt-big-create");
    let errors = errors_of(&system);
    let probe = Probe {
        in_pre_start: Some(TOO_LONG),
        ..Probe::default()
    };
    spawn(&system, &probe);
    wait_until("failure", || !snapshot_of(&errors).is_empty());
    settle_for_absence();
    let failed = format!("ActorInitializationException: {REFUSED}");
    assert_eq!(snapshot_of(&errors), [failed]);
    // the instance is dropped as one whose `preStart` threw: no `postStop`
    assert_eq!(snapshot_of(&probe.log), owned_strings(&["pre-start"]));
}

#[test]
fn a_refused_timeout_set_while_restarting_fails_the_restart() {
    let system = RunningSystem::create("t-rt-big-restart");
    let errors = errors_of(&system);
    let probe = Probe {
        in_post_restart: Some(TOO_LONG),
        ..Probe::default()
    };
    spawn(&system, &probe).tell("crash", None);
    wait_until("both failures", || snapshot_of(&errors).len() >= 2);
    let failed = format!("PostRestartException: {REFUSED}");
    assert_eq!(
        snapshot_of(&errors),
        ["IllegalStateException: crash".to_owned(), failed]
    );
}

/// What the scheduler throws after a message leaves the turn: the dispatcher thread reports it and the actor goes on.
#[test]
fn a_refused_timeout_after_a_message_ends_the_turn_and_is_reported_as_uncaught() {
    let settings = Settings {
        parallelism: 1,
        throughput: 10,
        ..Settings::default()
    };
    let system = RunningSystem::create_with_settings("t-rt-big-turn", settings);
    let errors = errors_of(&system);
    let holder = Probe {
        name: "holder:",
        ..Probe::default()
    };
    let named = |name| Probe {
        name,
        ..holder.clone()
    };
    let holding = spawn(&system, &holder);
    let (refused, other) = (
        spawn(&system, &named("refused:")),
        spawn(&system, &named("other:")),
    );
    wait_until("started", || snapshot_of(&holder.log).len() >= 3);
    holding.tell("block", None);
    wait_until("the only thread busy", || holder.gate.entered());
    refused.tell("big", None);
    refused.tell("one", None);
    other.tell("next", None);
    holder.gate.release();
    wait_until("both reported", || snapshot_of(&errors).len() >= 2);
    // the rest of the mailbox waited behind the actor that was already scheduled
    assert_eq!(
        snapshot_of(&holder.log)[3..],
        ["holder:block", "refused:big", "other:next", "refused:one"]
    );
    let uncaught = "IllegalArgumentException: Uncaught error from thread [t-rt-big-turn-pekko.actor.default-dispatcher-";
    let errors = snapshot_of(&errors);
    assert!(
        errors.len() == 2 && errors.iter().all(|e| e.starts_with(uncaught)),
        "{errors:?}"
    );
}

/// The wait stops when a message starts: a handler that takes longer leaves no `ReceiveTimeout` behind in the mailbox.
#[test]
fn no_timeout_is_queued_behind_a_handler_slower_than_it() {
    let system = RunningSystem::create("t-rt-slow");
    let probe = Probe {
        in_pre_start: Some(Duration::from_millis(500)),
        ..Probe::default()
    };
    let actor = spawn(&system, &probe);
    actor.tell("block", None);
    wait_until("blocked", || probe.gate.entered());
    std::thread::sleep(Duration::from_millis(900));
    actor.tell("next", None); // behind a timeout, if one had been queued
    probe.gate.release();
    wait_until("timeout", || snapshot_of(&probe.log).len() >= 4);
    assert_eq!(
        snapshot_of(&probe.log),
        owned_strings(&["pre-start", "block", "next", "timeout"])
    );
}
