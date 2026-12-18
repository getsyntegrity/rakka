// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRefProvider.scala:322-381 and 485-529 (Apache-2.0).
//! A failed guardian. The root guardian stops it, which ends the system, and the guardians keep their children if they are ever restarted.
//! The expected lines are the ones the Pekko 2.0.0 JVM printed (`MBX-GRD-02..04` of `cases/oracle-only/mailbox.golden`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::actor::ActorPath;
use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::failure::Failure;
use crate::actor::fault::{Throwable, throw};
use crate::actor::pekko_names_tests::{class_of, published};
use crate::actor::props::Handled;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Kill, Props};
use crate::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategies};
use crate::actor::system::{ActorSystem, Settings};
use crate::dispatch::sysmsg::SystemMessage;
use crate::event::{Channel, ErrorEvent, EventStream};

const ORACLE_GOLDEN: &str = include_str!("../../../../cases/oracle-only/mailbox.golden");
const WAIT: Duration = Duration::from_secs(10);

fn recorded(case: &str) -> &'static str {
    ORACLE_GOLDEN
        .lines()
        .find(|line| line.starts_with(case))
        .and_then(|line| line.split_once(" -> "))
        .map(|(_, observed)| observed)
        .expect("the golden has the case")
}

fn wait_until(what: &str, condition: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Every `Error` published, as `logSource|logClass|cause class|message`. It is not an actor, so no suspended or stopped guardian hides
/// an error (the oracle uses a `FunctionRef` for the same reason).
pub(crate) struct ErrorRecorder {
    path: ActorPath,
    pub(crate) errors: Mutex<Vec<String>>,
}

impl InternalActorRef for ErrorRecorder {
    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            self.errors.lock().unwrap().push(format!(
                "{}|{}|{}|{}",
                error.log_source,
                error.log_class,
                class_of(error.cause.as_ref()),
                published(error)
            ));
        }
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        false
    }
}

#[derive(Default)]
pub(crate) struct Seen {
    started: AtomicUsize,
    restarted: AtomicUsize,
    pub(crate) stopped: Mutex<Vec<String>>,
}

/// The oracle's `Tree`: records its life; with a child name it creates that child when it starts.
struct Tree {
    seen: Arc<Seen>,
    child: Option<&'static str>,
}

impl Actor for Tree {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.seen.started.fetch_add(1, Ordering::SeqCst);
        if let Some(name) = self.child.filter(|name| ctx.child(name).is_none()) {
            ctx.actor_of_named(tree(&self.seen, None), name).unwrap();
        }
        Ok(())
    }
    fn post_restart(&mut self, _ctx: &mut ActorContext, _reason: &Failure) -> Result<(), Failure> {
        self.seen.restarted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let name = ctx.self_ref().path().name().to_owned();
        self.seen.stopped.lock().unwrap().push(name);
        Ok(())
    }
}

pub(crate) fn tree(seen: &Arc<Seen>, child: Option<&'static str>) -> Props {
    let seen = seen.clone();
    Props::new(move || Tree {
        seen: seen.clone(),
        child,
    })
}

pub(crate) fn record_errors(system: &ActorSystem) -> Arc<ErrorRecorder> {
    record_errors_on(system.event_stream())
}

pub(crate) fn record_errors_on(events: &EventStream) -> Arc<ErrorRecorder> {
    let path = ActorPath::from_string("pekko://mbx/system/recorder").unwrap();
    let recorder = Arc::new(ErrorRecorder {
        path,
        errors: Mutex::default(),
    });
    events.subscribe(&ActorRef(recorder.clone()), Channel::Error);
    recorder
}

/// `/user/a` with its child `c`, both started.
pub(crate) fn tree_under_user(system: &ActorSystem) -> Arc<Seen> {
    let seen = Arc::new(Seen::default());
    system.actor_of_named(tree(&seen, Some("c")), "a").unwrap();
    wait_until("the two actors to start", || {
        seen.started.load(Ordering::SeqCst) == 2
    });
    seen
}

/// `Kill` to the guardian at `path`, with `/user/a` and its child alive, until the system terminates.
fn line_after_killing(path: &str) -> String {
    let system = ActorSystem::create("mbx").unwrap();
    let recorder = record_errors(&system);
    let seen = tree_under_user(&system);
    system.actor_selection(path).unwrap().tell(Kill, None);
    line_after_termination(&system, &recorder, &seen)
}

/// What the oracle's `afterTermination` prints once the system has terminated.
fn line_after_termination(system: &ActorSystem, recorder: &ErrorRecorder, seen: &Seen) -> String {
    let terminated = system
        .when_terminated()
        .wait(WAIT)
        .expect("ended")
        .expect("terminated normally");
    format!(
        "errors=[{}] stopped=[{}] terminated={} existenceConfirmed={}",
        recorder.errors.lock().unwrap().join(", "),
        seen.stopped.lock().unwrap().join(", "),
        terminated.actor.path(),
        terminated.existence_confirmed
    )
}

#[test]
fn a_killed_user_guardian_is_logged_and_stopped_by_the_root_and_the_system_terminates() {
    assert_eq!(line_after_killing("/user"), recorded("MBX-GRD-02"));
}

/// `/user/d` throws `Exception("hello")` on any message.
struct Dies;

impl Actor for Dies {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::new("java.lang.Exception", Some("hello")))
    }
}

/// Throws `Exception("hello")` on any message and counts its restarts.
struct CountsRestarts(Arc<AtomicUsize>);

impl Actor for CountsRestarts {
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::new("java.lang.Exception", Some("hello")))
    }
}

/// The configured strategy is `/user`'s only: `systemGuardianStrategy` is the default one (ActorRefProvider.scala:534-539).
#[test]
fn the_system_guardian_keeps_the_default_strategy_when_the_user_guardian_is_configured() {
    let settings = Settings {
        guardian_supervisor_strategy: SupervisorStrategies::STOPPING.to_owned(),
        ..Settings::default()
    };
    let system = ActorSystem::create_with_settings("sys-default", settings).unwrap();
    let restarts = Arc::new(AtomicUsize::new(0));
    let counted = restarts.clone();
    let system_guardian = system.0.system_guardian.get().expect("initialised");
    let props = Props::new(move || CountsRestarts(counted.clone()));
    let system_child = system_guardian
        .attach_child(props, Some("child"), true)
        .unwrap();
    let user_child = system.actor_of(Props::new(|| Dies)).unwrap();

    system_child.tell("die", None);
    user_child.tell("die", None);

    wait_until("a restart under /system and a stop under /user", || {
        restarts.load(Ordering::SeqCst) == 1 && user_child.is_terminated()
    });
    assert!(!system_child.is_terminated());
}

#[test]
fn an_escalating_guardian_strategy_has_the_root_log_and_stop_the_user_guardian() {
    let mut settings = Settings::default();
    settings.supervisor_strategies.register("escalate", || {
        OneForOneStrategy::new(-1, |_| Directive::Escalate).into()
    });
    settings.guardian_supervisor_strategy = "escalate".to_owned();
    let system = ActorSystem::create_with_settings("mbx", settings).unwrap();
    let recorder = record_errors(&system);
    let seen = tree_under_user(&system);
    let dies = system.actor_of_named(Props::new(|| Dies), "d").unwrap();
    dies.tell("die", None);
    assert_eq!(
        line_after_termination(&system, &recorder, &seen),
        recorded("MBX-GRD-05")
    );
}

#[test]
fn a_killed_system_guardian_is_logged_and_stopped_by_the_root_and_the_system_terminates() {
    assert_eq!(line_after_killing("/system"), recorded("MBX-GRD-04"));
}

#[test]
fn a_killed_root_guardian_is_logged_by_the_bubble_walker_and_the_system_never_reports_termination()
{
    let system = ActorSystem::create("mbx").unwrap();
    let recorder = record_errors(&system);
    let seen = tree_under_user(&system);
    system.actor_selection("/").unwrap().tell(Kill, None);
    wait_until("the tree to stop", || {
        seen.stopped.lock().unwrap().len() == 2
    });
    std::thread::sleep(Duration::from_millis(100)); // a bounded wait for an absence, as the oracle does
    let observed = format!(
        "errors=[{}] stopped=[{}] whenTerminated={}",
        recorder.errors.lock().unwrap().join(", "),
        seen.stopped.lock().unwrap().join(", "),
        system.when_terminated().is_completed()
    );
    // the system never terminates by itself, so the test closes the dispatchers
    system
        .0
        .walker
        .get()
        .expect("a walker")
        .shut_down_dispatchers();
    assert_eq!(observed, recorded("MBX-GRD-03"));
}

/// `Guardian.preRestart` and `SystemGuardian.preRestart` are empty ("guardian MUST NOT lose its children during restart"). The root
/// never restarts them, so the `Suspend` and `Recreate` of a restart are sent directly (without the `Suspend` the restart
/// fails the assertion of `faultRecreate`).
#[test]
fn a_restarted_user_or_system_guardian_keeps_its_children() {
    let system = ActorSystem::create("keeps").unwrap();
    for guardian in [&system.0.guardian, &system.0.system_guardian] {
        let guardian = guardian.get().expect("initialised");
        let seen = Arc::new(Seen::default());
        let child = guardian
            .attach_child(tree(&seen, None), Some("child"), true)
            .unwrap();
        wait_until("the child to start", || {
            seen.started.load(Ordering::SeqCst) == 1
        });
        guardian.self_ref().send_system(SystemMessage::Suspend);
        guardian.self_ref().send_system(SystemMessage::Recreate {
            cause: Throwable::illegal_state("restart").into(),
        });
        wait_until("the child to be restarted or stopped", || {
            seen.restarted.load(Ordering::SeqCst) == 1 || child.is_terminated()
        });
        assert!(
            !child.is_terminated(),
            "{} lost its child",
            guardian.self_ref().path()
        );
    }
    system.terminate().wait(WAIT).expect("ended").expect("ok");
}
