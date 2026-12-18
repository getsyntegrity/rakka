// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala (Apache-2.0).
//! The data the runtime's exceptions carry (Q-DW-5, alternative (b)), as a decider reads it, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Jvm;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::Throwable;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::actor::supervision::{OneForOneStrategy, SupervisorStrategy, default_decider};
use rakka_actor::dispatch::Terminated;

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

#[derive(Debug)]
enum Seen {
    Decided(Jvm),
    Terminated(ActorRef),
}

struct Silent;
impl Actor for Silent {}

/// Asks the supervisor for a child.
struct Spawn(Props, Sender<ActorRef>);

/// The default decider, which first reports the cause it was given (the spec's `handleFailure` override).
struct Supervisor(Sender<Seen>);
impl Actor for Supervisor {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let seen = self.0.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            seen.send(Seen::Decided(Jvm::of(cause))).unwrap();
            default_decider(cause)
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(Spawn(props, born)) = msg.downcast_ref::<Spawn>() else {
            return Ok(Handled::No);
        };
        born.send(ctx.actor_of(props.clone()).unwrap()).unwrap();
        Ok(Handled::Yes)
    }
}

/// Watches `subject`. With `report` it is the spec's `testActor`; without it, the spec's `EmptyWatcher`.
struct Watcher {
    subject: ActorRef,
    watching: Sender<()>,
    report: Option<Sender<Seen>>,
}
impl Actor for Watcher {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.subject)?;
        self.watching.send(()).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match (&self.report, msg.downcast_ref::<Terminated>()) {
            (Some(report), Some(t)) => {
                report.send(Seen::Terminated(t.actor.clone())).unwrap();
                Ok(Handled::Yes)
            }
            _ => Ok(Handled::No),
        }
    }
}

fn watcher(subject: &ActorRef, watching: &Sender<()>, report: Option<Sender<Seen>>) -> Props {
    let (subject, watching) = (subject.clone(), watching.clone());
    Props::new(move || Watcher {
        subject: subject.clone(),
        watching: watching.clone(),
        report: report.clone(),
    })
}

/// Carrying references does not take away what a `Throwable` is to `catch_unwind` and to threads.
#[test]
fn a_throwable_stays_unwind_safe_and_shareable() {
    fn keeps<T: std::panic::UnwindSafe + std::panic::RefUnwindSafe + Send + Sync>() {}
    keeps::<Throwable>();
}

/// `DeathWatchSpec` "fail a monitor which does not handle Terminated()" (`:215-245`): `DeathPactException(\`failed\`)`.
#[test]
fn the_death_pact_a_decider_sees_names_the_actor_that_died() {
    let system = RunningSystem::create("t-payload-pact");
    let (seen, order) = channel();
    let reports = seen.clone();
    let supervisor = system
        .actor_of(Props::new(move || Supervisor(reports.clone())))
        .unwrap();
    let child = |props| {
        let (born, child) = channel();
        supervisor.tell(Spawn(props, born), None);
        next(&child)
    };
    let (watching, ready) = channel();
    let failed = child(Props::new(|| Silent));
    let brother = child(watcher(&failed, &watching, None));
    next(&ready);
    let _observer = system
        .actor_of(watcher(&brother, &watching, Some(seen.clone())))
        .unwrap();
    next(&ready);

    failed.tell(Kill, None);

    let Seen::Decided(killed) = next(&order) else {
        panic!("the kill is decided first");
    };
    assert_eq!(
        killed.class(),
        "org.apache.pekko.actor.ActorKilledException"
    );
    assert_eq!(killed.dead(), None);
    let Seen::Decided(pact) = next(&order) else {
        panic!("the death pact is decided second");
    };
    assert_eq!(pact.class(), "org.apache.pekko.actor.DeathPactException");
    assert_eq!(pact.dead(), Some(&failed));
    assert_ne!(pact.dead(), Some(&brother));
    // like the case class, the value is the actor that died: equality and `Debug` see it, a copy keeps it
    assert_eq!(pact.clone(), pact);
    assert_ne!(
        pact,
        Jvm::from(&Throwable::new(pact.class(), pact.message()))
    );
    let Seen::Terminated(stopped) = next(&order) else {
        panic!("the brother stops");
    };
    assert_eq!(stopped, brother);
}
