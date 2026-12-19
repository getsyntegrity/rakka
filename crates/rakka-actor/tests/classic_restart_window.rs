// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/RestartStrategySpec.scala (Apache-2.0).
//! `withinTimeRange` of the restart limit with real actors (AC-SUP-006.2). The specs' waits are kept: the behaviour is about time.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Thrown;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::sleep;
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{
    AllForOneStrategy, Directive, OneForOneStrategy, SupervisorStrategy,
};

#[derive(Clone)]
struct Employee(&'static str, Sender<String>);

impl Employee {
    fn report(&self, event: &str) {
        let _ = self.1.send(format!("{} {event}", self.0));
    }
}

impl Actor for Employee {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.report("restarted");
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.report("stopped");
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Err(Thrown::new("java.lang.RuntimeException", Some("Crashing...")).raised())
    }
}

struct Boss(
    SupervisorStrategy,
    Vec<&'static str>,
    Sender<String>,
    Sender<ActorRef>,
);

impl Actor for Boss {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.0.clone()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for name in &self.1 {
            let employee = Employee(name, self.2.clone());
            let child = ctx
                .actor_of_named(Props::new(move || employee.clone()), name)
                .unwrap();
            self.3.send(child).unwrap();
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::No)
    }
}

fn restarts() -> OneForOneStrategy {
    OneForOneStrategy::new(-1, |_| Directive::Restart)
}

struct Office {
    _system: RunningSystem,
    employees: Vec<ActorRef>,
    events: Receiver<String>,
}

fn office(name: &str, strategy: SupervisorStrategy, children: &[&'static str]) -> Office {
    let system = RunningSystem::create(name);
    let (events_in, events) = channel();
    let (refs_in, refs) = channel();
    let names = children.to_vec();
    system
        .actor_of_named(
            Props::new(move || {
                Boss(
                    strategy.clone(),
                    names.clone(),
                    events_in.clone(),
                    refs_in.clone(),
                )
            }),
            "boss",
        )
        .unwrap();
    let employees = children
        .iter()
        .map(|_| refs.recv_timeout(Duration::from_secs(10)).expect("child"))
        .collect();
    Office {
        _system: system,
        employees,
        events,
    }
}

impl Office {
    fn crash(&self, child: usize) {
        self.employees[child].tell("crash", None);
    }
    fn next(&self) -> String {
        self.events
            .recv_timeout(Duration::from_secs(10))
            .expect("an event")
    }
    fn expect(&self, wanted: &[&str]) {
        for event in wanted {
            assert_eq!(&self.next(), event);
        }
    }
}

/// RestartStrategySpec "stays dead after max restarts within time range".
#[test]
fn the_restart_beyond_the_limit_inside_the_window_stops_the_child() {
    let strategy = restarts()
        .with_max_nr_of_retries(2)
        .with_within_time_range(Duration::from_secs(60));
    let office = office("window-limit", strategy.into(), &["a"]);
    for _ in 0..3 {
        office.crash(0);
    }
    office.expect(&["a restarted", "a restarted", "a stopped"]);
}

/// RestartStrategySpec "restarts after number of crashes not within time range".
#[test]
fn a_closed_window_starts_the_count_again() {
    let strategy = restarts()
        .with_max_nr_of_retries(2)
        .with_within_time_range(Duration::from_millis(500));
    let office = office("window-reset", strategy.into(), &["a"]);
    office.crash(0);
    office.crash(0);
    office.expect(&["a restarted", "a restarted"]);
    sleep(Duration::from_millis(700));
    office.crash(0);
    office.crash(0);
    office.expect(&["a restarted", "a restarted"]);
    office.crash(0);
    office.expect(&["a stopped"]);
}

/// RestartStrategySpec "not restarted within time range": a window and no limit allows one restart.
#[test]
fn a_window_without_a_limit_allows_one_restart() {
    let strategy = restarts().with_within_time_range(Duration::from_secs(60));
    let office = office("window-only", strategy.into(), &["a"]);
    office.crash(0);
    office.crash(0);
    office.expect(&["a restarted", "a stopped"]);
}

/// RestartStrategySpec "not restarted after max retries": without a window, time passing gives nothing back.
#[test]
fn without_a_window_the_count_is_never_reset() {
    let strategy = restarts().with_max_nr_of_retries(1);
    let office = office("window-none", strategy.into(), &["a"]);
    office.crash(0);
    office.expect(&["a restarted"]);
    sleep(Duration::from_millis(100));
    office.crash(0);
    office.expect(&["a stopped"]);
}

#[test]
fn all_for_one_applies_the_window_rule_to_every_child() {
    let strategy = AllForOneStrategy::new(1, |_| Directive::Restart)
        .with_within_time_range(Duration::from_secs(60));
    let office = office("window-all", strategy.into(), &["a", "b"]);
    for outcome in ["restarted", "stopped"] {
        office.crash(0);
        let mut seen = [office.next(), office.next()];
        seen.sort();
        assert_eq!(seen, [format!("a {outcome}"), format!("b {outcome}")]);
    }
}
