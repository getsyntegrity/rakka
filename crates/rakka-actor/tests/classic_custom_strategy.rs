// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorMiscSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/DeathWatchSpec.scala (Apache-2.0).
//! `SupervisorStrategy::Custom` when a child fails: `decider`, `handleFailure`, `processFailure`, `logFailure` (AC-SUP-013).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
mod custom_strategy;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use custom_strategy::*;
use jvm_view::Jvm;

use std::sync::mpsc::channel;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::actor::supervision::{
    ChildRestartStats, Directive, OneForOneStrategy, SupervisedChildren, SupervisorHooks,
};
use rakka_actor::dispatch::Terminated;

/// `decider` only: everything else is the default of a strategy, and the failed child is restarted.
struct SenderSeen(Events);

impl SupervisorHooks for SenderSeen {
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        let seen = format!(
            "decide {} {}",
            name(&context.sender()),
            Jvm::of(cause).class()
        );
        self.0.send(seen).unwrap();
        Ok(Directive::Stop)
    }
    fn process_failure(
        &self,
        context: &mut ActorContext,
        _: bool,
        child: &ActorRef,
        _: &Failure,
        _: &ChildRestartStats,
        _: &SupervisedChildren,
    ) -> Result<(), Failure> {
        context.stop(child);
        Ok(())
    }
}

/// SupervisorMiscSpec "have access to the failing child's reference in supervisorStrategy".
#[test]
fn the_decider_sees_the_failed_child_as_sender() {
    let (events_in, events) = channel();
    let hooks = SenderSeen(events_in.clone());
    let office = office("custom-sender", hooks, &["child"], (events_in, events));
    office.children[0].tell(Kill, None);
    assert_eq!(
        next(&office.events),
        "decide child org.apache.pekko.actor.ActorKilledException"
    );
    assert_eq!(next(&office.events), "child stopped");
}

/// A `OneForOneStrategy` that reports each call and delegates it: Scala's `super`.
struct Observed {
    inner: OneForOneStrategy,
    events: Events,
}

impl SupervisorHooks for Observed {
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        self.inner.decide(context, cause)
    }
    fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        let all = children.stats().len();
        let call = format!("process {} restart={restart} of {all}", name(child));
        self.events.send(call).unwrap();
        self.inner
            .process_failure(context, restart, child, cause, stats, children)?;
        let counted = stats.max_nr_of_retries_count();
        self.events.send(format!("counted {counted}")).unwrap();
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
        let call = format!("handle {} {}", name(child), Jvm::of(cause).class());
        self.events.send(call).unwrap();
        rakka_actor::actor::supervision::default_handle_failure(
            self, context, child, cause, stats, children,
        )
    }
    fn log_failure(
        &self,
        _: &mut ActorContext,
        child: &ActorRef,
        _: &Failure,
        decision: Directive,
    ) -> Result<(), Failure> {
        let call = format!("log {} {decision:?}", name(child));
        self.events.send(call).unwrap();
        Ok(())
    }
}

#[test]
fn every_failure_goes_through_handle_log_and_process_with_the_childs_statistics() {
    let (events_in, events) = channel();
    let hooks = Observed {
        inner: OneForOneStrategy::default().with_max_nr_of_retries(1),
        events: events_in.clone(),
    };
    let office = office("custom-observed", hooks, &["a", "b"], (events_in, events));
    office.children[0].tell("boom", None);
    for expected in [
        "handle a java.lang.IllegalStateException",
        "log a Restart",
        "process a restart=true of 2",
        "counted 1",
        "a restarted",
    ] {
        assert_eq!(next(&office.events), expected);
    }
    office.children[0].tell("boom", None);
    for expected in [
        "handle a java.lang.IllegalStateException",
        "log a Restart",
        "process a restart=true of 2",
        "counted 2",
        "a stopped",
    ] {
        assert_eq!(next(&office.events), expected);
    }
}

/// Watches what it is given and does not handle `Terminated`.
struct EmptyWatcher(ActorRef);

impl Actor for EmptyWatcher {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.0)?;
        Ok(())
    }
}

/// Reports the `Terminated` of the actor it is given to watch.
struct Monitor(ActorRef, Events);

impl Actor for Monitor {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.0)?;
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(terminated) = msg.downcast_ref::<Terminated>() {
            let event = format!("terminated {}", name(&terminated.actor));
            self.1.send(event).unwrap();
        }
        Ok(Handled::Yes)
    }
}

/// `handleFailure` overridden as DeathWatchSpec does: it tells the failure on and calls `super`.
struct TellsFailures(Events);

impl SupervisorHooks for TellsFailures {
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        OneForOneStrategy::default_strategy().decide(context, cause)
    }
    fn process_failure(
        &self,
        context: &mut ActorContext,
        restart: bool,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        OneForOneStrategy::default_strategy()
            .process_failure(context, restart, child, cause, stats, children)?;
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
        let dead = Jvm::of(cause).dead().map(name);
        let event = format!("failed {} {} {dead:?}", name(child), Jvm::of(cause).class());
        self.0.send(event).unwrap();
        rakka_actor::actor::supervision::default_handle_failure(
            self, context, child, cause, stats, children,
        )
    }
}

/// DeathWatchSpec "fail a monitor which does not handle Terminated()".
#[test]
fn a_death_pact_reaches_an_overridden_handle_failure_before_the_watchers_terminated() {
    let (events_in, events) = channel();
    let hooks = TellsFailures(events_in.clone());
    let office = office(
        "custom-pact",
        hooks,
        &["failed"],
        (events_in.clone(), events),
    );
    let failed = office.children[0].clone();
    // the brother is a second child of the same supervisor
    let (born_in, born) = channel();
    let watched = failed.clone();
    office.boss.tell(
        Spawn(
            Props::new(move || EmptyWatcher(watched.clone())),
            "brother",
            born_in,
        ),
        None,
    );
    let brother = next(&born);
    let monitor = events_in.clone();
    let seen = brother.clone();
    office
        .system
        .actor_of_named(
            Props::new(move || Monitor(seen.clone(), monitor.clone())),
            "monitor",
        )
        .unwrap();
    failed.tell(Kill, None);
    let mut got = Vec::new();
    while got.len() < 3 {
        let event = next(&office.events);
        if !event.ends_with("stopped") {
            got.push(event);
        }
    }
    assert_eq!(
        got,
        [
            "failed failed org.apache.pekko.actor.ActorKilledException None",
            "failed brother org.apache.pekko.actor.DeathPactException Some(\"failed\")",
            "terminated brother",
        ]
    );
}
