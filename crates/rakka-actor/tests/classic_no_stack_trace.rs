// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala:177,281-284 and actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala:215-245 (Apache-2.0).
//! Q-CELL-11: a decider classifies the `Kill` and the death pact by `scala.util.control.NoStackTrace`. Expected values:
//! Pekko 2.0.0 (cases `nst-*`). Tree: `g` (resumes anything) -> `p` (the first class the cause is a subtype of decides, else
//! `Escalate`) -> the children.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{RunningSystem, settle_for_absence, snapshot_of, wait_until};
use jvm_view::Jvm;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::actor::supervision::Directive::{self, Restart, Resume, Stop};
use rakka_actor::actor::supervision::{OneForOneStrategy, SupervisorStrategy};

const TRAIT: &str = "scala.util.control.NoStackTrace";
const KILLED: &str = "org.apache.pekko.actor.ActorKilledException";
const PACT: &str = "org.apache.pekko.actor.DeathPactException";
const PEKKO: &str = "org.apache.pekko.PekkoException";
const RUNTIME: &str = "java.lang.RuntimeException";

type Log = Arc<Mutex<Vec<String>>>;
type Match = Vec<(&'static str, Directive)>;
type Refs = Arc<Mutex<Vec<ActorRef>>>;

/// Logs its starts, stops and strings with the number of the instance; throws on "boom" and watches the refs it is told.
struct Child(Log, usize);

impl Child {
    fn log(&self, what: &str) {
        self.0.lock().unwrap().push(format!("{what} {}", self.1));
    }
}

impl Actor for Child {
    fn pre_start(&mut self, _c: &mut ActorContext) -> Result<(), Failure> {
        self.log("started");
        Ok(())
    }
    fn post_stop(&mut self, _c: &mut ActorContext) -> Result<(), Failure> {
        self.log("stopped");
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(watched) = msg.downcast_ref::<ActorRef>() {
            ctx.watch(watched)?;
            self.log("watching");
            return Ok(Handled::Yes);
        }
        let Some(text) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No); // `Terminated`: the death pact
        };
        if *text == "boom" {
            throw(Throwable::illegal_state("boom"));
        }
        self.log(text);
        Ok(Handled::Yes)
    }
}

/// Creates its children, whose refs it hands out, and stops the one it is sent the name of.
struct Supervisor(SupervisorStrategy, Vec<(&'static str, Props)>, Refs);

impl Actor for Supervisor {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for (name, props) in &self.1 {
            let created = ctx.actor_of_named(props.clone(), name).unwrap();
            self.2.lock().unwrap().push(created);
        }
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(name) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No);
        };
        ctx.stop(&ctx.child(name).expect("the child to stop"));
        Ok(Handled::Yes)
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.0.clone()
    }
}

fn recording(
    decisions: &Log,
    decide: impl Fn(&Failure) -> Directive + Send + Sync + 'static,
) -> SupervisorStrategy {
    let decisions = decisions.clone();
    OneForOneStrategy::new(-1, move |cause: &Failure| {
        let directive = decide(cause);
        let line = format!("{} {directive:?}", Jvm::of(cause).class());
        decisions.lock().unwrap().push(line);
        directive
    })
    .into()
}

fn child(log: &Log) -> Props {
    let (log, instances) = (log.clone(), Arc::new(AtomicUsize::new(0)));
    Props::new(move || Child(log.clone(), instances.fetch_add(1, Ordering::SeqCst) + 1))
}

struct Tree {
    _system: RunningSystem,
    p: ActorRef,
    /// what `g` was asked about
    escalated: Log,
    decisions: Log,
    first: (ActorRef, Log),
    second: (ActorRef, Log),
}

fn tree(order: Match) -> Tree {
    let system = RunningSystem::create("sys");
    let (decisions, escalated) = (Log::default(), Log::default());
    let strategy = recording(&decisions, move |cause: &Failure| {
        let found = order.iter().find(|(class, _)| Jvm::of(cause).is_a(class));
        found.map_or(Directive::Escalate, |(_, directive)| *directive)
    });
    let logs = [Log::default(), Log::default()];
    let children = vec![("first", child(&logs[0])), ("second", child(&logs[1]))];
    let (made_by_g, made_by_p) = (Refs::default(), Refs::default());
    let refs = made_by_p.clone();
    let p = Props::new(move || Supervisor(strategy.clone(), children.clone(), refs.clone()));
    let top = recording(&escalated, |_| Resume);
    let refs = made_by_g.clone();
    let g = Props::new(move || Supervisor(top.clone(), vec![("p", p.clone())], refs.clone()));
    system.actor_of_named(g, "g").unwrap();
    for log in &logs {
        wait_until("a child started", || snapshot_of(log) == ["started 1"]);
    }
    let (p, made) = (
        made_by_g.lock().unwrap()[0].clone(),
        made_by_p.lock().unwrap().clone(),
    );
    let [first_log, second_log] = logs;
    Tree {
        p,
        first: (made[0].clone(), first_log),
        second: (made[1].clone(), second_log),
        _system: system,
        escalated,
        decisions,
    }
}

fn reaches(log: &Log, expected: &[&str]) {
    wait_until("the log", || snapshot_of(log).len() >= expected.len());
    settle_for_absence();
    assert_eq!(snapshot_of(log), expected);
}

/// What a child shows after `directive` and then "next".
fn after(directive: Directive) -> &'static [&'static str] {
    match directive {
        Resume => &["next 1"],
        Restart => &["stopped 1", "started 2", "next 2"],
        _ => &["stopped 1"],
    }
}

/// `(the decider's cases in order, what it answers)`; `other` is the class of the failure that does not happen.
fn orders(own: &'static str, other: &'static str) -> Vec<(Match, Directive)> {
    vec![
        (vec![(TRAIT, Resume)], Resume),
        (vec![(TRAIT, Restart)], Restart),
        (vec![(TRAIT, Stop)], Stop),
        (vec![(TRAIT, Resume), (own, Stop)], Resume),
        (vec![(own, Stop), (TRAIT, Resume)], Stop),
        (vec![(PEKKO, Stop), (TRAIT, Resume)], Stop),
        (vec![(RUNTIME, Stop), (TRAIT, Resume)], Stop),
        (vec![(TRAIT, Resume), (RUNTIME, Stop)], Resume),
        (vec![(other, Stop), (TRAIT, Resume)], Resume),
    ]
}

#[test]
fn a_decider_classifies_the_kill_as_a_no_stack_trace_in_the_order_of_its_cases() {
    for (order, directive) in orders(KILLED, PACT) {
        let t = tree(order.clone());
        let (killed, log) = &t.first;
        killed.tell(Kill, None);
        let decided = format!("{KILLED} {directive:?}");
        reaches(&t.decisions, &[&decided]);
        killed.tell("next", None);
        let mut expected = vec!["started 1"];
        expected.extend(after(directive));
        reaches(log, &expected);
        assert!(snapshot_of(&t.escalated).is_empty(), "{order:?}");
    }
}

#[test]
fn a_decider_classifies_the_death_pact_as_a_no_stack_trace_in_the_order_of_its_cases() {
    for (order, directive) in orders(PACT, KILLED) {
        let t = tree(order.clone());
        let (watcher, log) = &t.second;
        watcher.tell(t.first.0.clone(), None);
        reaches(log, &["started 1", "watching 1"]);
        t.p.tell("first", None);
        let decided = format!("{PACT} {directive:?}");
        reaches(&t.decisions, &[&decided]);
        watcher.tell("next", None);
        let mut expected = vec!["started 1", "watching 1"];
        expected.extend(after(directive));
        reaches(log, &expected);
        assert!(snapshot_of(&t.escalated).is_empty(), "{order:?}");
    }
}

/// `DeathWatchSpec` "fail a monitor which does not handle Terminated()", decided by the trait alone (`nst-kill-then-pact`).
#[test]
fn the_kill_comes_before_the_death_pact_it_causes() {
    let t = tree(vec![(TRAIT, Stop)]);
    t.second.0.tell(t.first.0.clone(), None);
    reaches(&t.second.1, &["started 1", "watching 1"]);
    t.first.0.tell(Kill, None);
    let decided = [format!("{KILLED} Stop"), format!("{PACT} Stop")];
    reaches(&t.decisions, &[&decided[0], &decided[1]]);
    reaches(&t.first.1, &["started 1", "stopped 1"]);
    reaches(&t.second.1, &["started 1", "watching 1", "stopped 1"]);
}

/// `nst-state-unmarked`: what is no `NoStackTrace` passes a decider that only knows the trait.
#[test]
fn another_failure_is_not_a_no_stack_trace() {
    let t = tree(vec![(TRAIT, Stop)]);
    let (failing, log) = &t.first;
    failing.tell("boom", None);
    let class = "java.lang.IllegalStateException";
    reaches(&t.decisions, &[&format!("{class} Escalate")]);
    reaches(&t.escalated, &[&format!("{class} Resume")]);
    failing.tell("next", None);
    reaches(log, &["started 1", "next 1"]);
}
