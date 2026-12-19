// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala and actor-tests/src/test/scala/org/apache/pekko/actor/ReceiveTimeoutSpec.scala (Apache-2.0).
//! The receive timeout across restarts, repeated creations and stop (AC-CELL-007.3, AC-CELL-017).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{RunningSystem, owned_strings, snapshot_of, wait_until};
use jvm_view::Thrown;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props, ReceiveTimeout};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::event::{Channel, DeadLetter};

type Log = Arc<Mutex<Vec<String>>>;

const SHORT: Duration = Duration::from_millis(200);
/// Long enough for a timeout of [`SHORT`] to have fired, used to observe that none does.
const QUIET: Duration = Duration::from_millis(600);

/// Records every `ReceiveTimeout` (as "timeout <ms>") and text message, then applies what the message asks of the timeout.
#[derive(Clone)]
struct Recorder {
    log: Log,
}

impl Recorder {
    fn new(log: &Log) -> Recorder {
        Recorder { log: log.clone() }
    }
}

impl Actor for Recorder {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let seen = if let Some(received) = msg.downcast_ref::<ReceiveTimeout>() {
            ctx.set_receive_timeout(None);
            format!("timeout {}", received.timeout.as_millis())
        } else if let Some(text) = msg.downcast_ref::<&str>() {
            match *text {
                "set" => ctx.set_receive_timeout(Some(Duration::from_millis(500))),
                "stop" => {
                    ctx.set_receive_timeout(Some(SHORT));
                    let me = ctx.self_ref();
                    ctx.stop(&me);
                }
                _ => {}
            }
            (*text).to_owned()
        } else {
            return Ok(Handled::No);
        };
        self.log.lock().unwrap().push(seen);
        Ok(Handled::Yes)
    }
}

/// A child that fails on "crash"; its parent restarts it. `set_when_restarted` is `ReceiveTimeoutSpec`'s `RestartingChild`.
#[derive(Clone)]
struct Restarting {
    inner: Recorder,
    set_when_restarted: bool,
    restarted: Arc<AtomicBool>,
}

impl Actor for Restarting {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        if self.restarted.load(Ordering::SeqCst) {
            self.inner.log.lock().unwrap().push("restarting".to_owned());
            if self.set_when_restarted {
                ctx.set_receive_timeout(Some(SHORT));
            }
        }
        Ok(())
    }

    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.downcast_ref::<&str>() == Some(&"crash") {
            self.restarted.store(true, Ordering::SeqCst);
            return Err(Thrown::illegal_state("boom").raised());
        }
        self.inner.receive(ctx, msg)
    }
}

/// Creates the child and forwards to it.
struct RestartingParent {
    child: Restarting,
    child_ref: Option<ActorRef>,
}

impl Actor for RestartingParent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = self.child.clone();
        self.child_ref = Some(ctx.actor_of(Props::new(move || child.clone())).unwrap());
        Ok(())
    }

    fn supervisor_strategy(&self) -> SupervisorStrategy {
        OneForOneStrategy::new(-1, |_: &Failure| Directive::Restart).into()
    }

    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        ctx.forward(self.child_ref.as_ref().unwrap(), msg.clone());
        Ok(Handled::Yes)
    }
}

fn restarting(system: &RunningSystem, child: Restarting) -> ActorRef {
    let props = Props::new(move || RestartingParent {
        child: child.clone(),
        child_ref: None,
    });
    system.actor_of(props).unwrap()
}

/// `ReceiveTimeoutSpec`: "get the timeout when scheduled immediately on restart".
#[test]
fn a_timeout_set_while_restarting_is_scheduled() {
    let system = RunningSystem::create("t-rt-restart-set");
    let log = Log::default();
    let parent = restarting(
        &system,
        Restarting {
            inner: Recorder::new(&log),
            set_when_restarted: true,
            restarted: Arc::default(),
        },
    );
    parent.tell("crash", None);
    wait_until("timeout", || snapshot_of(&log).len() >= 2);
    assert_eq!(
        snapshot_of(&log),
        owned_strings(&["restarting", "timeout 200"])
    );
}

#[test]
fn the_setting_belongs_to_the_actor_and_outlives_a_restart() {
    let system = RunningSystem::create("t-rt-restart-kept");
    let log = Log::default();
    let parent = restarting(
        &system,
        Restarting {
            inner: Recorder::new(&log),
            set_when_restarted: false,
            restarted: Arc::default(),
        },
    );
    parent.tell("set", None);
    parent.tell("crash", None);
    wait_until("timeout", || snapshot_of(&log).len() >= 3);
    assert_eq!(
        snapshot_of(&log),
        owned_strings(&["set", "restarting", "timeout 500"])
    );
}

/// `ReceiveTimeoutSpec`: "Will cancel receive timeout task if stopped".
#[test]
fn stopping_cancels_the_pending_timeout() {
    let system = RunningSystem::create("t-rt-stop");
    let dead: Log = Log::default();
    let listener = system
        .actor_of(Props::new({
            let dead = dead.clone();
            move || DeadLetterListener(dead.clone())
        }))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::DeadLetter);
    let log = Log::default();
    let recorder = Recorder::new(&log);
    let actor = system
        .actor_of(Props::new(move || recorder.clone()))
        .unwrap();
    actor.tell("stop", None);
    wait_until("stop", || !snapshot_of(&log).is_empty());
    std::thread::sleep(QUIET);
    assert_eq!(snapshot_of(&dead), Vec::<String>::new());
    assert_eq!(snapshot_of(&log), owned_strings(&["stop"]));
}

struct DeadLetterListener(Log);

impl Actor for DeadLetterListener {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(dead) = msg.downcast_ref::<DeadLetter>() else {
            return Ok(Handled::No);
        };
        let what = if dead.message.is::<ReceiveTimeout>() {
            "ReceiveTimeout"
        } else {
            "other"
        };
        self.0.lock().unwrap().push(what.to_owned());
        Ok(Handled::Yes)
    }
}

/// `faultCreate` turns the timeout off: what the failed creation had set does not reach the instance made in its place.
#[test]
fn creating_again_after_a_failed_creation_forgets_the_timeout() {
    struct FailsFirst {
        failed: Arc<AtomicBool>,
        inner: Recorder,
    }
    impl Actor for FailsFirst {
        fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
            if !self.failed.swap(true, Ordering::SeqCst) {
                ctx.set_receive_timeout(Some(SHORT));
                return Err(Thrown::illegal_state("init").raised());
            }
            self.inner.log.lock().unwrap().push("started".to_owned());
            Ok(())
        }
        fn receive(
            &mut self,
            ctx: &mut ActorContext,
            msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            self.inner.receive(ctx, msg)
        }
    }
    struct Restarts(Arc<AtomicBool>, Log);
    impl Actor for Restarts {
        fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
            let (failed, log) = (self.0.clone(), self.1.clone());
            ctx.actor_of(Props::new(move || FailsFirst {
                failed: failed.clone(),
                inner: Recorder::new(&log),
            }))
            .unwrap();
            Ok(())
        }
        fn supervisor_strategy(&self) -> SupervisorStrategy {
            OneForOneStrategy::new(-1, |_: &Failure| Directive::Restart).into()
        }
    }
    let system = RunningSystem::create("t-rt-create");
    let (failed, log) = (Arc::new(AtomicBool::new(false)), Log::default());
    let parent_log = log.clone();
    system
        .actor_of(Props::new(move || {
            Restarts(failed.clone(), parent_log.clone())
        }))
        .unwrap();
    wait_until("started", || !snapshot_of(&log).is_empty());
    std::thread::sleep(QUIET);
    assert_eq!(snapshot_of(&log), owned_strings(&["started"]));
}
