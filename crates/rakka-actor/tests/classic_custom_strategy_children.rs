// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorMiscSpec.scala (Apache-2.0).
//! `SupervisorStrategy::Custom` and the children: `handleChildTerminated`, `restartChild`, `resumeChild`, escalation and
//! logging (AC-SUP-013, AC-SUP-020).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
mod custom_strategy;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::RunningSystem;
use custom_strategy::*;
use jvm_view::Jvm;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::Throwable;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{
    ChildRestartStats, Directive, OneForOneStrategy, SupervisedChildren, SupervisorHooks,
    SupervisorStrategy, restart_child, resume_child,
};
use rakka_actor::event::{Channel, ErrorEvent, WarningEvent};

/// Creates a child with the name of the one that terminated.
struct SimilarKid(Events);

impl SupervisorHooks for SimilarKid {
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        OneForOneStrategy::default_strategy().decide(context, cause)
    }
    fn handle_child_terminated(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        let left = children.refs().len();
        match context.actor_of_named(Props::new(|| Idle), &name(child)) {
            Ok(kid) => {
                let green = kid != *child && kid.path() == child.path();
                let event = format!("similar kid green={green} left={left}");
                self.0.send(event).unwrap();
            }
            Err(refused) => return Err(Throwable::illegal_state(refused.message()).into()),
        }
        Ok(())
    }
    fn process_failure(
        &self,
        _: &mut ActorContext,
        _: bool,
        _: &ActorRef,
        _: &Failure,
        _: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        Ok(())
    }
}

struct Idle;

impl Actor for Idle {}

/// Reports the `Error`s and `Warning`s of the actors under `/user/boss`.
struct LogProbe(Events);

impl Actor for LogProbe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let event = if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            let message = jvm_view::message(error).unwrap_or_else(|| "null".to_owned());
            Some(("error", &error.log_source, message))
        } else {
            msg.downcast_ref::<WarningEvent>().map(|warning| {
                let message =
                    jvm_view::warning_message(warning).unwrap_or_else(|| "null".to_owned());
                ("warning", &warning.log_source, message)
            })
        };
        if let Some((level, source, message)) = event
            && source.contains("/user/boss")
        {
            let _ = self.0.send(format!("{level} {message}"));
        }
        Ok(Handled::Yes)
    }
}

fn log_probe(system: &RunningSystem) -> Receiver<String> {
    let (lines_in, lines) = channel();
    let probe = system
        .actor_of_named(Props::new(move || LogProbe(lines_in.clone())), "log")
        .unwrap();
    system.event_stream().subscribe(&probe, Channel::Error);
    system.event_stream().subscribe(&probe, Channel::Warning);
    lines
}

/// SupervisorMiscSpec "be able to create a similar kid in the fault handling strategy".
#[test]
fn handle_child_terminated_can_create_a_child_and_what_it_throws_is_reported() {
    let (events_in, events) = channel();
    let hooks = SimilarKid(events_in.clone());
    let office = office("custom-kid", hooks, &["robert"], (events_in, events));
    let log = log_probe(&office.system);
    office
        .boss
        .tell(StopChild(office.children[0].clone()), None);
    assert_eq!(next(&office.events), "robert stopped");
    assert_eq!(next(&office.events), "similar kid green=true left=0");
    office.system.stop(&office.boss);
    assert_eq!(next(&log), "error handleChildTerminated failed");
}

/// Restarts every child itself and reports what it was given.
struct RestartsEveryone;

impl SupervisorHooks for RestartsEveryone {
    fn decide(&self, _: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        match Jvm::of(cause).message() {
            Some("resume") => Ok(Directive::Resume),
            Some("escalate") => Ok(Directive::Escalate),
            _ => Ok(Directive::Restart),
        }
    }
    fn process_failure(
        &self,
        _: &mut ActorContext,
        _: bool,
        child: &ActorRef,
        cause: &Failure,
        _: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        if Jvm::of(cause).message() == Some("hook") {
            return Err(Throwable::illegal_state("process_failure failed").into());
        }
        for stats in children.stats() {
            restart_child(stats.child(), cause, stats.child() != child);
        }
        Ok(())
    }
    fn handle_failure(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<bool, Failure> {
        if Jvm::of(cause).message() == Some("manual") {
            resume_child(child, cause);
            return Ok(true);
        }
        rakka_actor::actor::supervision::default_handle_failure(
            self, context, child, cause, stats, children,
        )
    }
}

/// Resumes its [`Boss`] and reports what that one failed with.
struct Grandparent(Events, Sender<ActorRef>, Events);

impl Actor for Grandparent {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let seen = self.0.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            let cause = Jvm::of(cause);
            let message = cause.message().unwrap_or("null");
            seen.send(format!("grandparent {message}")).unwrap();
            Directive::Resume
        })
        .into()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let (born, events) = (self.1.clone(), self.2.clone());
        let strategy = SupervisorStrategy::custom(RestartsEveryone);
        let props = Props::new(move || {
            Boss(
                strategy.clone(),
                vec!["a", "b"],
                events.clone(),
                born.clone(),
            )
        });
        ctx.actor_of_named(props, "boss").unwrap();
        Ok(())
    }
}

#[test]
fn restart_resume_escalate_and_a_hook_that_throws() {
    let system = RunningSystem::create("custom-everyone");
    let (events_in, events) = channel();
    let (born_in, born) = channel();
    let top = {
        let events = events_in.clone();
        Props::new(move || Grandparent(events.clone(), born_in.clone(), events.clone()))
    };
    system.actor_of_named(top, "top").unwrap();
    let (a, b) = (next(&born), next(&born));
    a.tell("boom", None);
    let mut restarted = [next(&events), next(&events)];
    restarted.sort();
    assert_eq!(restarted, ["a restarted", "b restarted"]);
    for resumed in ["resume", "manual"] {
        a.tell(resumed, None);
        a.tell("ping", None);
        assert_eq!(next(&events), "a pong");
    }
    // the very cause goes up, and so does what a hook throws; the grandparent resumes the whole subtree
    for (told, seen) in [
        ("escalate", "grandparent escalate"),
        ("hook", "grandparent process_failure failed"),
    ] {
        b.tell(told, None);
        assert_eq!(next(&events), seen);
    }
}

/// Only turns the logging off.
struct Quiet;

impl SupervisorHooks for Quiet {
    fn decide(&self, _: &mut ActorContext, _: &Failure) -> Result<Directive, Failure> {
        Ok(Directive::Resume)
    }
    fn process_failure(
        &self,
        _: &mut ActorContext,
        _: bool,
        _: &ActorRef,
        _: &Failure,
        _: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn logging_enabled(&self) -> bool {
        false
    }
}

/// Resumes, with the default logging and a class name of its own.
struct Named;

impl SupervisorHooks for Named {
    fn decide(&self, _: &mut ActorContext, _: &Failure) -> Result<Directive, Failure> {
        Ok(Directive::Resume)
    }
    fn process_failure(
        &self,
        _: &mut ActorContext,
        _: bool,
        _: &ActorRef,
        _: &Failure,
        _: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        Ok(())
    }
}

#[test]
fn logging_enabled_decides_whether_the_default_log_failure_publishes() {
    for (system_name, hooks, expected) in [
        (
            "custom-quiet",
            Arc::new(Quiet) as Arc<dyn SupervisorHooks>,
            None,
        ),
        ("custom-loud", Arc::new(Named), Some("warning boom")),
    ] {
        let system = RunningSystem::create(system_name);
        let log = log_probe(&system);
        let strategy = SupervisorStrategy::Custom(hooks);
        let (born_in, born) = channel();
        let (events_in, events) = channel();
        let props = Props::new(move || {
            Boss(
                strategy.clone(),
                vec!["a"],
                events_in.clone(),
                born_in.clone(),
            )
        });
        system.actor_of_named(props, "boss").unwrap();
        let child = next(&born);
        child.tell("boom", None);
        child.tell("ping", None);
        assert_eq!(next(&events), "a pong");
        let published = log.recv_timeout(Duration::from_millis(200)).ok();
        assert_eq!(published.as_deref(), expected, "{system_name}");
    }
}

/// Restarts the child it is not asked about without suspending it first, and stops what fails after that.
struct RestartsTheWrongChild(Events, Directive);

impl SupervisorHooks for RestartsTheWrongChild {
    fn decide(&self, _: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        if Jvm::of(cause).class() == "java.lang.IllegalStateException" {
            return Ok(Directive::Restart);
        }
        let seen = Jvm::of(cause);
        let message = seen.message().unwrap_or("null");
        let event = format!("decide {} {message}", Jvm::of(cause).class());
        self.0.send(event).unwrap();
        if Jvm::of(cause).class() == "java.lang.AssertionError" {
            Ok(self.1)
        } else {
            Ok(Directive::Stop)
        }
    }
    fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Failure,
        _: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        if restart {
            restart_child(&context.child("b").unwrap(), cause, false);
        } else {
            context.stop(child);
        }
        Ok(())
    }
}

/// `faultRecreate` asserts that the mailbox is suspended (`dungeon/FaultHandling.scala:120`): `suspend_first = false` for a
/// child that did not fail makes that child fail, it does not leave it receiving into nothing (`sup-hooks-restart-unsuspended`).
#[test]
fn restarting_a_child_that_was_not_suspended_fails_it() {
    let (events_in, events) = channel();
    let hooks = RestartsTheWrongChild(events_in.clone(), Directive::Stop);
    let office = office(
        "custom-unsuspended",
        hooks,
        &["a", "b"],
        (events_in, events),
    );
    office.children[0].tell("boom", None);
    assert_eq!(
        next(&office.events),
        "decide java.lang.AssertionError assertion failed: mailbox must be suspended during restart, status=2"
    );
    assert_eq!(next(&office.events), "b stopped");
}

/// The behavior stack stays cleared after that failure: resumed, the actor fails at its next message, where Pekko reads
/// `behaviorStack.head` (`ActorCell.scala:609,737-740`; `sup-hooks-restart-unsuspended-resume`).
#[test]
fn a_resume_after_that_failure_leaves_the_actor_without_a_behavior() {
    let (events_in, events) = channel();
    let hooks = RestartsTheWrongChild(events_in.clone(), Directive::Resume);
    let office = office(
        "custom-no-behavior",
        hooks,
        &["a", "b"],
        (events_in, events),
    );
    office.children[0].tell("boom", None);
    assert!(next(&office.events).starts_with("decide java.lang.AssertionError"));
    office.children[1].tell("ping", None);
    assert_eq!(
        next(&office.events),
        "decide java.util.NoSuchElementException head of empty list"
    );
    assert_eq!(next(&office.events), "b stopped");
}
