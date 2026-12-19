// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:293-297 and actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-148 (Apache-2.0).
//! The send of a survivor's restart throws (AC-CELL-007.4). Case `MBX-RS-01` of `cases/oracle-only/mailbox.golden`, printed by
//! the Pekko 2.0.0 JVM, where a user executor throws; here the internal executor of the tests does, and the same script is
//! compared with the golden line. `MBX-RS-02` (the report of that send throws too) is pending.

use crate::actor::actor_ref::ActorRef;
use crate::actor::cell::ActorCell;
use crate::actor::failure::Failure;
use crate::actor::pekko_names_tests::illegal_state;
use crate::actor::pekko_names_tests::{class_of, published};
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::system::{ActorSystem, Settings};
use crate::dispatch::dispatcher::{Executor, Rejected, ThreadPool};
use crate::event::{Activity, Channel, ErrorEvent};
use crate::util::clock::NanoClock;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ORACLE_GOLDEN: &str = include_str!("../../../../cases/oracle-only/mailbox.golden");

type Log = Arc<Mutex<Vec<String>>>;
type Thrower = Box<dyn FnOnce() + Send>;

/// Once armed, throws from the next `execute` of the actor `a`.
struct ThrowsOnce {
    pool: ThreadPool,
    armed: Arc<Mutex<Option<Thrower>>>,
}

impl Executor for ThrowsOnce {
    fn execute(&self, cell: Arc<ActorCell>) -> Result<(), Rejected> {
        if cell.self_ref().path().name() == "a" {
            let thrower = self.armed.lock().unwrap().take();
            if let Some(throw_it) = thrower {
                throw_it();
            }
        }
        self.pool.execute(cell)
    }
    fn shutdown(&self) {
        self.pool.shutdown();
    }
}

#[derive(Clone, Default)]
struct Script {
    log: Log,
    errors: Log,
    armed: Arc<Mutex<Option<Thrower>>>,
    thrower: Arc<Mutex<Option<Thrower>>>,
    first_child: Arc<Mutex<Option<ActorRef>>>,
}

/// Keeps its children across the restart; its `post_restart` arms the executor once `a` is idle again, so the next task submitted
/// for `a` is the one of its own restart.
struct RsParent(Script);

impl Actor for RsParent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for name in ["a", "b"] {
            let log = self.0.log.clone();
            let props = Props::new(move || RsChild(name, log.clone()));
            let child = ctx.actor_of_named(props, name).unwrap();
            if name == "a" {
                *self.0.first_child.lock().unwrap() = Some(child);
            }
        }
        Ok(())
    }
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        let a = ctx.child("a").unwrap();
        wait_until("a suspended and idle", || {
            a.mailbox_view().contains("scheduled=false suspendCount=1 ") && !a.has_system_messages()
        });
        self.0.log.lock().unwrap().push("p:restarted".into());
        *self.0.armed.lock().unwrap() = self.0.thrower.lock().unwrap().take();
        Ok(())
    }
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"boom") => return Err(illegal_state("boom")),
            Some(&"ping") => self.0.log.lock().unwrap().push("p:pong".into()),
            _ => {}
        }
        Ok(Handled::Yes)
    }
}

struct RsChild(&'static str, Log);

impl Actor for RsChild {
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.1.lock().unwrap().push(format!("{}:restarted", self.0));
        Ok(())
    }
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

/// `logSource|cause class|log class|message` of every error, with the uid of a reference masked, as the oracle's listener does.
struct RsErrors(Log);

impl Actor for RsErrors {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            let log_class = error.log_class.rsplit(['.', ':']).next().unwrap();
            let mut message = published(error);
            if let Some((reference, _uid)) = message.split_once('#') {
                message = format!("{reference}#uid]");
            }
            self.0.lock().unwrap().push(format!(
                "{}|{}|{log_class}|{message}",
                error.log_source,
                class_of(error.cause.as_ref())
            ));
        }
        Ok(Handled::Yes)
    }
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// `/user/p` fails and restarts, keeping `a` and `b`; `thrower` runs inside the executor, in the send of `a`'s restart.
fn restart_send_throws(thrower: Thrower) -> String {
    let script = Script::default();
    *script.thrower.lock().unwrap() = Some(thrower);
    let executor = Arc::new(ThrowsOnce {
        pool: ThreadPool::start("restart-send", 4),
        armed: script.armed.clone(),
    });
    let system = ActorSystem::create_with_executor(
        "mbx",
        Settings::default(),
        Arc::new(NanoClock),
        executor,
    )
    .unwrap();
    let errors = script.errors.clone();
    let listener = system
        .actor_of(Props::new(move || RsErrors(errors.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    let shared = script.clone();
    let parent = system
        .actor_of_named(Props::new(move || RsParent(shared.clone())), "p")
        .unwrap();
    let logged = |entry: &str| script.log.lock().unwrap().iter().any(|e| e == entry);
    wait_until("the children", || {
        script.first_child.lock().unwrap().is_some()
    });
    parent.tell("boom", None);
    wait_until("b restarted", || logged("b:restarted"));
    parent.tell("ping", None);
    wait_until("the parent to answer", || logged("p:pong"));
    // published after everything the parent's turns published: once it arrives, nothing else is on its way
    system.event_stream().publish_error(ErrorEvent {
        cause: Some(illegal_state("marker")),
        log_source: "marker".into(),
        log_class: "marker".into(),
        message: Some("marker".into()),
        activity: Activity::Other,
    });
    let marker = |e: &String| e.starts_with("marker|");
    wait_until("the marker", || {
        script.errors.lock().unwrap().iter().any(marker)
    });
    let mut errors = script.errors.lock().unwrap().clone();
    errors.retain(|e| !marker(e));
    let mut log = script.log.lock().unwrap().clone();
    log.sort();
    let a = script.first_child.lock().unwrap().clone().unwrap();
    // `a` stays scheduled for ever, as in Pekko, so the termination is only started
    let _ = system.terminate();
    format!(
        "errors=[{}] log=[{}] | a: {} systemPending={}",
        errors.join(", "),
        log.join(", "),
        a.mailbox_view(),
        a.has_system_messages()
    )
}

fn recorded(case: &str) -> &'static str {
    ORACLE_GOLDEN
        .lines()
        .find(|line| line.starts_with(case))
        .and_then(|line| line.split_once(" -> "))
        .map(|(_, observed)| observed)
        .expect("the golden has the case")
}

#[test]
fn a_restart_send_the_executor_throws_from_is_reported_by_that_send_and_the_others_restart() {
    let observed = restart_send_throws(Box::new(|| panic!("execute")));
    // what the executor throws is a panic here, which Pekko names as the `RuntimeException` that stands for it (ADR-0002)
    let expected = recorded("MBX-RS-01").replace(
        "a|java.lang.IllegalStateException|RsChild|swallowing",
        "a|java.lang.RuntimeException|RsChild|swallowing",
    );
    assert_eq!(observed, expected);
}
