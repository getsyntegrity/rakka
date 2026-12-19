// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/RestartStrategySpec.scala (Apache-2.0).
//! The restart limit of `OneForOneStrategy` without a window, with real actors (AC-SUP-006.1), ported from Pekko's specs after the
//! behaviour existed: parity evidence, not TDD tests. The specs' `ask` is replaced by `tell` plus a channel, and `Duration.Inf` is
//! the only window Rakka has (AC-SUP-006.2).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use jvm_view::Thrown;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::dispatch::Terminated;

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

fn quiet(receiver: &Receiver<String>) {
    let extra = receiver.recv_timeout(Duration::from_millis(300));
    assert!(extra.is_err(), "unexpected {extra:?}");
}

/// `PingPongActor` and the specs' employee: `die` throws, `ping` answers `pong`; `postRestart` and `postStop` report.
#[derive(Clone)]
struct Employee(Sender<String>);

impl Employee {
    fn report(&self, event: &str) {
        self.0.send(event.to_owned()).unwrap();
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
        self.report("postRestart");
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.report("postStop");
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"die") => {
                return Err(Thrown::new("java.lang.RuntimeException", Some("Die")).raised());
            }
            Some(&"ping") => self.report("pong"),
            _ => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

/// `Supervisor` of the specs: makes one child, hands out its reference, watches it and reports its `Terminated`.
struct Boss(SupervisorStrategy, Sender<String>, Sender<ActorRef>);

impl Actor for Boss {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.0.clone()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let employee = Employee(self.1.clone());
        let child = ctx.actor_of(Props::new(move || employee.clone())).unwrap();
        ctx.watch(&child)?;
        self.2.send(child).unwrap();
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let terminated = msg.is::<Terminated>();
        if !terminated {
            return Ok(Handled::No);
        }
        self.1.send("terminated".to_owned()).unwrap();
        Ok(Handled::Yes)
    }
}

/// The child of a supervisor that answers `Restart` up to `max` times, and what the child and the supervisor report.
fn employed(system: &RunningSystem, max: i32) -> (ActorRef, Receiver<String>) {
    let (events, seen) = channel();
    let (born, child) = channel();
    let strategy: SupervisorStrategy =
        OneForOneStrategy::new(max, |_: &Failure| Directive::Restart).into();
    let boss = Props::new(move || Boss(strategy.clone(), events.clone(), born.clone()));
    system.actor_of(boss).unwrap();
    (next(&child), seen)
}

/// `max` failures restart the child, which answers after each one; the next failure stops it.
fn stops_at_the_failure_after(max: i32, name: &str) {
    let system = RunningSystem::create(name);
    let (child, seen) = employed(&system, max);
    for _ in 0..max {
        child.tell("die", None);
        assert_eq!(next(&seen), "postRestart");
        child.tell("ping", None);
        assert_eq!(next(&seen), "pong");
    }
    child.tell("die", None);
    assert_eq!([next(&seen), next(&seen)], ["postStop", "terminated"]);
    quiet(&seen);
}

/// "not restart child more times than permitted" (`SupervisorSpec.scala:234-239`, `Master` at `:73-85`).
#[test]
fn not_restart_child_more_times_than_permitted() {
    stops_at_the_failure_after(0, "t-limit-zero");
}

/// "ensure that employee is not restarted after max retries" (`RestartStrategySpec.scala:172-220`).
#[test]
fn employee_is_not_restarted_after_max_retries() {
    stops_at_the_failure_after(2, "t-limit-two");
}

/// "treats withinTimeRange = Duration.Inf as a single infinite restart window" (`SupervisorSpec.scala:603-614`).
#[test]
fn an_infinite_window_still_respects_the_retries() {
    stops_at_the_failure_after(3, "t-limit-three");
}

fn survives_every_failure(failures: usize, name: &str) {
    let system = RunningSystem::create(name);
    let (child, seen) = employed(&system, -1);
    for _ in 0..failures {
        child.tell("die", None);
    }
    for _ in 0..failures {
        assert_eq!(next(&seen), "postRestart");
    }
    child.tell("ping", None);
    assert_eq!(next(&seen), "pong");
    assert!(!child.is_terminated());
}

/// "ensure that employee is immortal without max restarts and time range" (`RestartStrategySpec.scala:91-112`).
#[test]
fn employee_is_immortal_without_max_restarts() {
    survives_every_failure(100, "t-limit-immortal");
}

/// "restarts a child infinitely if maxNrOfRetries = -1 and withinTimeRange = Duration.Inf" (`SupervisorSpec.scala:574-587`).
#[test]
fn restarts_a_child_infinitely_with_minus_one() {
    survives_every_failure(7, "t-limit-seven");
}
