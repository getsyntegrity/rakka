// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/ActorRefSpec.scala, actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorSpec.scala, actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorHierarchySpec.scala, actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorMiscSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/Supervisor.scala (Apache-2.0).
//! Supervision assertions of Pekko's specs with real actors, written after the code (parity evidence, not TDD tests).
//! The specs' `withinTimeRange` has no Rust counterpart yet (AC-SUP-006.2); no test here comes near a restart limit.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Jvm;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::actor::supervision::{
    AllForOneStrategy, Directive, OneForOneStrategy, SupervisorStrategy,
};
use rakka_actor::event::{Channel, ErrorEvent};

const EXCEPTION_MESSAGE: &str = "Expected exception; to test fault-tolerance";

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// The next `count` entries, sorted, after which nothing else shows up for a short while.
fn exactly(receiver: &Receiver<String>, count: usize) -> Vec<String> {
    let mut entries: Vec<String> = (0..count).map(|_| next(receiver)).collect();
    let extra = receiver.recv_timeout(Duration::from_millis(150));
    assert!(extra.is_err(), "unexpected {extra:?} after {entries:?}");
    entries.sort();
    entries
}

/// Asks a [`Keeper`] for a child and sends back its reference.
struct Spawn(Props, Sender<ActorRef>);

/// The specs' `Supervisor` and `CountDownActor`: creates the children it is asked for, keeps them over a restart and reports its restarts.
#[derive(Clone)]
struct Keeper {
    name: &'static str,
    strategy: SupervisorStrategy,
    restarted: Sender<String>,
}

impl Keeper {
    fn props(
        name: &'static str,
        strategy: SupervisorStrategy,
        restarted: &Sender<String>,
    ) -> Props {
        let keeper = Keeper {
            name,
            strategy,
            restarted: restarted.clone(),
        };
        Props::new(move || keeper.clone())
    }
}

impl Actor for Keeper {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.strategy.clone()
    }
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.restarted.send(self.name.to_string()).unwrap();
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(Spawn(props, born)) = msg.downcast_ref::<Spawn>() else {
            return Ok(Handled::No);
        };
        born.send(ctx.actor_of(props.clone()).unwrap()).unwrap();
        Ok(Handled::Yes)
    }
}

fn child_of(parent: &ActorRef, props: Props) -> ActorRef {
    let (born, child) = channel();
    parent.tell(Spawn(props, born), None);
    next(&child)
}

fn one_for_one(max: i32, directive: Directive) -> SupervisorStrategy {
    OneForOneStrategy::new(max, move |_: &Failure| directive).into()
}

fn all_for_one(max: i32, directive: Directive) -> SupervisorStrategy {
    AllForOneStrategy::new(max, move |_: &Failure| directive).into()
}

struct Hooked(Sender<String>);

impl Actor for Hooked {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.0.send("pre-restart".into()).unwrap();
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.send("post-restart".into()).unwrap();
        Ok(())
    }
}

/// `ActorRefSpec` "restart when Kill:ed" (AC-CELL-012).
#[test]
fn a_killed_actor_under_a_restarting_supervisor_runs_both_restart_hooks() {
    let system = RunningSystem::create("t-kill-restart");
    let (hooks, seen) = channel();
    let (ignored, _restarts) = channel();
    let boss = Keeper::props("boss", one_for_one(2, Directive::Restart), &ignored);
    let boss = system.actor_of(boss).unwrap();
    let child = child_of(&boss, Props::new(move || Hooked(hooks.clone())));

    child.tell(Kill, None);

    assert_eq!(exactly(&seen, 2), ["post-restart", "pre-restart"]);
}

/// `SupervisorSpec.PingPongActor`.
struct PingPong(&'static str, Sender<String>);

impl Actor for PingPong {
    fn post_restart(&mut self, _: &mut ActorContext, reason: &Failure) -> Result<(), Failure> {
        let reason = Jvm::of(reason).message().unwrap_or_default().to_string();
        self.1.send(format!("{}:{reason}", self.0)).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(pong) = msg.downcast_ref::<Sender<()>>() {
            pong.send(()).unwrap();
        } else {
            throw(Throwable::new(
                "java.lang.RuntimeException",
                Some(EXCEPTION_MESSAGE),
            ));
        }
        Ok(Handled::Yes)
    }
}

fn ping_pong(parent: &ActorRef, name: &'static str, restarted: &Sender<String>) -> ActorRef {
    let restarted = restarted.clone();
    child_of(
        parent,
        Props::new(move || PingPong(name, restarted.clone())),
    )
}

/// ping all, kill the second, see all three restart with its failure, ping all again.
fn call_kill_call(actors: &[ActorRef; 3], restarts: &Receiver<String>) {
    let ping_all = || {
        for actor in actors {
            let (pong, answered) = channel::<()>();
            actor.tell(pong, None);
            next(&answered);
        }
    };
    ping_all();
    actors[1].tell("die", None);
    let expected = ["one", "three", "two"].map(|name| format!("{name}:{EXCEPTION_MESSAGE}"));
    assert_eq!(exactly(restarts, 3), expected);
    ping_all();
}

/// `SupervisorSpec.PingPongActor` as the single-actor specs observe it: what it is told and why it restarted go to one probe.
struct ProbedPingPong(Sender<String>);

impl Actor for ProbedPingPong {
    fn post_restart(&mut self, _: &mut ActorContext, reason: &Failure) -> Result<(), Failure> {
        let reason = Jvm::of(reason).message().unwrap_or_default().to_string();
        self.0.send(reason).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"ping") => self.0.send("ping".into()).unwrap(),
            _ => throw(Throwable::new(
                "java.lang.RuntimeException",
                Some(EXCEPTION_MESSAGE),
            )),
        }
        Ok(Handled::Yes)
    }
}

/// `SupervisorSpec.singleActorOneForOne`.
fn single_actor_one_for_one(system: &RunningSystem) -> (ActorRef, Receiver<String>) {
    let (probe, seen) = channel();
    let (ignored, _restarts) = channel();
    let supervisor = Keeper::props("supervisor", one_for_one(3, Directive::Restart), &ignored);
    let supervisor = system.actor_of(supervisor).unwrap();
    let child = child_of(
        &supervisor,
        Props::new(move || ProbedPingPong(probe.clone())),
    );
    (child, seen)
}

/// `SupervisorSpec` "call-kill-call single actor OneForOne" (AC-SUP-001).
#[test]
fn a_restarted_actor_answers_the_call_that_follows_its_kill() {
    let system = RunningSystem::create("t-call-kill-call");
    let (pingpong, seen) = single_actor_one_for_one(&system);

    pingpong.tell("ping", None);
    assert_eq!(next(&seen), "ping");
    pingpong.tell("die", None);
    assert_eq!(next(&seen), EXCEPTION_MESSAGE);
    pingpong.tell("ping", None);
    assert_eq!(next(&seen), "ping");
}

/// `SupervisorSpec` "one-way call-kill-call single actor OneForOne" (AC-SUP-001).
#[test]
fn messages_sent_around_a_failure_are_processed_in_the_order_sent() {
    let system = RunningSystem::create("t-one-way-call-kill-call");
    let (pingpong, seen) = single_actor_one_for_one(&system);

    for message in ["ping", "die", "ping"] {
        pingpong.tell(message, None);
    }

    let observed = [next(&seen), next(&seen), next(&seen)];
    assert_eq!(observed, ["ping", EXCEPTION_MESSAGE, "ping"]);
}

/// `SupervisorSpec` "(call-kill-call) kill multiple actors AllForOne" (AC-SUP-007).
#[test]
fn all_for_one_restarts_all_three_children_when_one_fails() {
    let system = RunningSystem::create("t-all-for-one");
    let (restarted, restarts) = channel();
    let (ignored, _supervisors) = channel();
    let top = Keeper::props("top", all_for_one(3, Directive::Restart), &ignored);
    let top = system.actor_of(top).unwrap();
    let actors = ["one", "two", "three"].map(|name| ping_pong(&top, name, &restarted));
    call_kill_call(&actors, &restarts);
}

/// `SupervisorSpec` "restart killed actors in nested supervisor hierarchy" (AC-SUP-007): the middle supervisor decides nothing, so it
/// escalates and the top one restarts both of its children.
#[test]
fn all_for_one_restarts_a_nested_hierarchy_when_the_inner_supervisor_escalates() {
    let system = RunningSystem::create("t-all-for-one-nested");
    let (restarted, restarts) = channel();
    let (supervisor_restarted, supervisors) = channel();
    let top = all_for_one(3, Directive::Restart);
    let top = system
        .actor_of(Keeper::props("top", top, &supervisor_restarted))
        .unwrap();
    let one = ping_pong(&top, "one", &restarted);
    let middle = all_for_one(3, Directive::Escalate);
    let middle = child_of(&top, Keeper::props("middle", middle, &supervisor_restarted));
    let two = ping_pong(&middle, "two", &restarted);
    let three = ping_pong(&middle, "three", &restarted);

    call_kill_call(&[one, two, three], &restarts);

    assert_eq!(exactly(&supervisors, 1), ["middle"]);
}

/// `SupervisorHierarchySpec` "restart manager and workers in AllForOne" (AC-SUP-007).
#[test]
fn an_escalating_manager_is_restarted_together_with_its_workers() {
    let system = RunningSystem::create("t-manager-workers");
    let (restarted, restarts) = channel();
    let boss = Keeper::props("boss", one_for_one(-1, Directive::Restart), &restarted);
    let boss = system.actor_of(boss).unwrap();
    let manager = all_for_one(-1, Directive::Escalate);
    let manager = child_of(&boss, Keeper::props("manager", manager, &restarted));
    let workers = ["w1", "w2", "w3"].map(|name| {
        let worker = Keeper::props(name, SupervisorStrategy::default(), &restarted);
        child_of(&manager, worker)
    });

    workers[0].tell(Kill, None);

    assert_eq!(exactly(&restarts, 4), ["manager", "w1", "w2", "w3"]);
}

/// The specs' `testActor`: records the text it is told.
struct Probe(Sender<String>);

impl Actor for Probe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(text) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No);
        };
        self.0.send(text.to_string()).unwrap();
        Ok(Handled::Yes)
    }
}

#[derive(Clone, Default)]
struct Creation {
    attempts: Arc<AtomicUsize>,
    pre_starts: Arc<AtomicUsize>,
    post_restarts: Arc<AtomicUsize>,
}

struct Echo(Creation);

impl Actor for Echo {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.0.pre_starts.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.0.post_restarts.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        ctx.sender().tell_any(msg.clone(), None);
        Ok(Handled::Yes)
    }
}

/// The spec's `workingChild`: takes every message and does nothing.
struct Swallows;

impl Actor for Swallows {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

struct FailResumer(Creation, ActorRef);

impl FailResumer {
    /// The spec's constructor: makes `failChild`, whose own constructor fails five times and makes `workingChild` on the third and
    /// sixth attempts, so each next attempt needs the child of the failed one gone to take the name again.
    fn new(ctx: &mut ActorContext, creation: Creation) -> FailResumer {
        let for_child = creation.clone();
        let failing = Props::new_with_context(move |ctx| {
            let attempt = for_child.attempts.fetch_add(1, Ordering::SeqCst) + 1;
            if attempt <= 6 && attempt.is_multiple_of(3) {
                ctx.actor_of_named(Props::new(|| Swallows), "workingChild")
                    .unwrap();
            }
            if attempt < 6 {
                throw(Throwable::new(
                    "java.lang.IllegalArgumentException",
                    Some("OH NO!"),
                ));
            }
            Echo(for_child.clone())
        });
        let child = ctx.actor_of_named(failing, "failChild").unwrap();
        FailResumer(creation, child)
    }
}

impl Actor for FailResumer {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let attempts = self.0.attempts.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            if Jvm::of(cause).class() != "org.apache.pekko.actor.ActorInitializationException" {
                Directive::Escalate
            } else if attempts.load(Ordering::SeqCst).is_multiple_of(2) {
                Directive::Resume
            } else {
                Directive::Restart
            }
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        ctx.forward(&self.1, msg.clone());
        Ok(Handled::Yes)
    }
}

/// `SupervisorHierarchySpec` "handle failure in creation when supervision strategy returns Resume and Restart"
/// (`:863-914`; AC-SUP-011, AC-CELL-013.2).
#[test]
fn a_creation_that_fails_five_times_ends_in_one_instance() {
    let system = RunningSystem::create("t-creation-retries");
    let (received, replies) = channel();
    let test_actor = system
        .actor_of(Props::new(move || Probe(received.clone())))
        .unwrap();
    let creation = Creation::default();
    let for_resumer = creation.clone();
    let resumer = system
        .actor_of_named(
            Props::new_with_context(move |ctx| FailResumer::new(ctx, for_resumer.clone())),
            "failResumer",
        )
        .unwrap();

    resumer.tell("blahonga", Some(&test_actor));

    assert_eq!(next(&replies), "blahonga");
    assert_eq!(creation.attempts.load(Ordering::SeqCst), 6);
    assert_eq!(creation.pre_starts.load(Ordering::SeqCst), 1);
    assert_eq!(creation.post_restarts.load(Ordering::SeqCst), 0);
}

/// The spec's anonymous actor: `bob` made in the constructor, `preStart` reported, every message thrown.
struct Bobs(Sender<String>);

impl Actor for Bobs {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.0.send("preStart".into()).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let text = msg.downcast_ref::<&str>().expect("a text");
        throw(Throwable::new("java.lang.Exception", Some(text)))
    }
}

/// Records the text of each `Error` published.
struct ErrorTexts(Sender<String>);

impl Actor for ErrorTexts {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(error) = msg.downcast_ref::<ErrorEvent>() else {
            return Ok(Handled::No);
        };
        self.0
            .send(jvm_view::message(error).clone().unwrap_or_default())
            .unwrap();
        Ok(Handled::Yes)
    }
}

/// `SupervisorMiscSpec` "be able to create named children in its constructor" (`:86-99`; AC-CELL-002.1, AC-CELL-007.2).
#[test]
fn an_actor_with_a_named_child_made_in_its_constructor_restarts() {
    let system = RunningSystem::create("t-ctor-named-child");
    let (reported, errors) = channel();
    let collector = system
        .actor_of(Props::new(move || ErrorTexts(reported.clone())))
        .unwrap();
    system.event_stream().subscribe(&collector, Channel::Error);
    let (started, pre_starts) = channel();
    let actor = system
        .actor_of(Props::new_with_context(move |ctx| {
            ctx.actor_of_named(Props::new(|| Swallows), "bob").unwrap();
            Bobs(started.clone())
        }))
        .unwrap();

    actor.tell("weird message", None);

    assert_eq!(next(&pre_starts), "preStart");
    assert_eq!(next(&pre_starts), "preStart");
    assert_eq!(exactly(&errors, 1), ["weird message"]);
    assert!(!actor.is_terminated());
}
