// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala and actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala (Apache-2.0).
//! The siblings of a failed child under `AllForOneStrategy` (AC-SUP-007) and the reuse of a child's name (AC-CELL-015.1).
//! The behaviour existed: these are characterization tests, not TDD ones.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Thrown;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{
    AllForOneStrategy, ChildRestartStats, Directive, SupervisedChildren, SupervisorHooks,
    SupervisorStrategy,
};
use rakka_actor::dispatch::Terminated;

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// Its `post_stop` reports and waits to be released.
struct SlowToStop(Sender<String>, Arc<Mutex<Receiver<()>>>);

impl Actor for SlowToStop {
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        let _ = self.0.send("grandchild stopping".to_owned());
        next(&self.1.lock().unwrap());
        Ok(())
    }
}

/// The healthy sibling: it has a child that is slow to stop, so its restart waits.
struct Healthy(Sender<String>, Props);

impl Actor for Healthy {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.actor_of_named(self.1.clone(), "grandchild").unwrap();
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.send("healthy restarted".to_owned()).unwrap();
        self.pre_start(ctx)
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.0.send("healthy pong".to_owned()).unwrap();
        Ok(Handled::Yes)
    }
}

struct Failing;

impl Actor for Failing {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Err(Thrown::illegal_state("boom").raised())
    }
}

struct Pair(Props, Sender<ActorRef>);

impl Actor for Pair {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        AllForOneStrategy::new(-1, |_| Directive::Restart).into()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let failing = ctx.actor_of_named(Props::new(|| Failing), "failing");
        self.1.send(failing.unwrap()).unwrap();
        let healthy = ctx.actor_of_named(self.0.clone(), "healthy");
        self.1.send(healthy.unwrap()).unwrap();
        Ok(())
    }
}

/// `restartChild(suspendFirst = true)` for a child that did not fail: what it is told while its restart waits is kept for
/// the new instance.
#[test]
fn a_healthy_sibling_is_suspended_before_it_is_restarted() {
    let system = RunningSystem::create("all-for-one-suspends");
    let (events_in, events) = channel();
    let (release, released) = channel();
    let released = Arc::new(Mutex::new(released));
    let (stopping, gate) = (events_in.clone(), released.clone());
    let grandchild = Props::new(move || SlowToStop(stopping.clone(), gate.clone()));
    let reports = events_in.clone();
    let healthy = Props::new(move || Healthy(reports.clone(), grandchild.clone()));
    let (born_in, born) = channel();
    system
        .actor_of_named(
            Props::new(move || Pair(healthy.clone(), born_in.clone())),
            "pair",
        )
        .unwrap();
    let (failing, healthy) = (next(&born), next(&born));
    failing.tell("fail", None);
    assert_eq!(next(&events), "grandchild stopping");
    healthy.tell("ping", None);
    let early = events.recv_timeout(Duration::from_millis(200));
    assert!(early.is_err(), "processed while it restarts: {early:?}");
    release.send(()).unwrap();
    assert_eq!(next(&events), "healthy restarted");
    assert_eq!(next(&events), "healthy pong");
    release.send(()).unwrap(); // the new grandchild, when the system stops
}

/// Reports the order of the children a strategy is given.
struct ReportsOrder(Sender<Vec<String>>);

impl SupervisorHooks for ReportsOrder {
    fn decide(&self, _: &mut ActorContext, _: &Failure) -> Result<Directive, Failure> {
        Ok(Directive::Restart)
    }
    fn process_failure(
        &self,
        _: &mut ActorContext,
        _: bool,
        _: &ActorRef,
        _: &Failure,
        _: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        let names = |actors: Vec<ActorRef>| {
            let name = |actor: &ActorRef| actor.path().name().to_owned();
            actors.iter().map(name).collect::<Vec<_>>()
        };
        let of_stats = children.stats();
        let of_stats = of_stats.iter().map(|stats| stats.child().clone());
        self.0.send(names(children.refs())).unwrap();
        self.0.send(names(of_stats.collect())).unwrap();
        Ok(())
    }
}

struct Three(SupervisorStrategy, Sender<ActorRef>);

impl Actor for Three {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.0.clone()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for name in ["c", "a", "b"] {
            let child = ctx.actor_of_named(Props::new(|| Failing), name);
            self.1.send(child.unwrap()).unwrap();
        }
        Ok(())
    }
}

/// The children are walked in the order of their names (the `TreeMap` of Pekko's container).
#[test]
fn a_strategy_walks_the_children_in_name_order() {
    let system = RunningSystem::create("all-for-one-order");
    let (seen_in, seen) = channel();
    let strategy = SupervisorStrategy::custom(ReportsOrder(seen_in));
    let (born_in, born) = channel();
    let props = Props::new(move || Three(strategy.clone(), born_in.clone()));
    system.actor_of_named(props, "three").unwrap();
    next(&born).tell("fail", None);
    assert_eq!(next(&seen), ["a", "b", "c"]);
    assert_eq!(next(&seen), ["a", "b", "c"]);
}

struct StopsItself;

impl Actor for StopsItself {
    fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        let me = ctx.self_ref();
        ctx.stop(&me);
        Ok(Handled::Yes)
    }
}

/// `NKOTBWatcher`.
struct NameReuser(Sender<String>);

impl Actor for NameReuser {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if !msg.is::<&str>() {
            return Ok(Handled::No);
        }
        let kid = ctx.actor_of_named(Props::new(|| StopsItself), "kid");
        let kid = kid.unwrap();
        ctx.watch(&kid)?;
        ctx.forward(&kid, msg.clone());
        ctx.become_behavior(move |actor: &mut NameReuser, ctx, msg| {
            let Some(terminated) = msg.downcast_ref::<Terminated>() else {
                return Ok(Handled::No);
            };
            assert_eq!(terminated.actor, kid);
            actor.0.send("GREEN".to_owned()).unwrap();
            ctx.unbecome()?;
            Ok(Handled::Yes)
        });
        Ok(Handled::Yes)
    }
}

/// DeathWatchSpec "be able to watch a child with the same name after the old died".
#[test]
fn a_child_with_the_name_of_a_dead_one_can_be_made_and_watched() {
    let system = RunningSystem::create("name-reuse");
    let (green_in, green) = channel();
    let parent = system
        .actor_of_named(Props::new(move || NameReuser(green_in.clone())), "parent")
        .unwrap();
    for _ in 0..2 {
        parent.tell("NKOTB", None);
        assert_eq!(next(&green), "GREEN");
    }
}
