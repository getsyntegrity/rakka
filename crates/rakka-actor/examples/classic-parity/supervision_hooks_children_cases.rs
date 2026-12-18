// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala (Apache-2.0).
//! The `hooks-*` scenarios about death pacts and `handleChildTerminated`.

use std::sync::mpsc::Sender;
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::Throwable;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::actor::supervision::{
    ChildRestartStats, Directive, OneForOneStrategy, SupervisedChildren, SupervisorHooks,
    SupervisorStrategy, default_handle_failure, restart_child,
};
use rakka_actor::dispatch::Terminated;
use rakka_actor::event::{Channel, ErrorEvent};

use crate::jvm_view::{self, Jvm};
use crate::supervision_hooks_cases::{Run, Spawn, Stop, name_of, worker};

pub fn run(name: &str, run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    match name {
        "hooks-death-pact" => death_pact(run, log),
        "hooks-similar-kid" => similar_kid(run, log),
        "hooks-kid-during-restart" => kid_during_restart(run, log),
        "hooks-restart-unsuspended" => restart_unsuspended(run, log, "restart-unsuspended"),
        "hooks-restart-unsuspended-resume" => restart_unsuspended(run, log, "restart-then-resume"),
        _ => Err(format!("unknown scenario {name}")),
    }
}

/// The default strategy with the hooks of one scenario put in front of it.
struct Scenario {
    inner: OneForOneStrategy,
    name: &'static str,
    events: Sender<String>,
}

impl Scenario {
    fn custom(run: &Run, name: &'static str) -> SupervisorStrategy {
        SupervisorStrategy::custom(Scenario {
            inner: OneForOneStrategy::default(),
            name,
            events: run.events_in.clone(),
        })
    }

    fn event(&self, event: String) {
        let _ = self.events.send(event);
    }
}

impl SupervisorHooks for Scenario {
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        if self.name.starts_with("restart-")
            && Jvm::of(cause).class() != "java.lang.IllegalStateException"
        {
            let cause = Jvm::of(cause);
            let message = cause.message().unwrap_or("null");
            self.event(format!("decide {} {message}", cause.class()));
            let resumed =
                self.name == "restart-then-resume" && cause.is_a("java.lang.AssertionError");
            return if resumed {
                Ok(Directive::Resume)
            } else {
                Ok(Directive::Stop)
            };
        }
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
        match context.child("b") {
            Some(sibling) if restart && self.name.starts_with("restart-") => {
                restart_child(&sibling, cause, false);
            }
            _ => self
                .inner
                .process_failure(context, restart, child, cause, stats, children)?,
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
        if self.name == "death-pact" {
            let dead = Jvm::of(cause).dead().map(name_of);
            let child = name_of(child);
            self.event(format!(
                "failed {child} {} {dead:?}",
                Jvm::of(cause).class()
            ));
        }
        default_handle_failure(self, context, child, cause, stats, children)
    }

    fn handle_child_terminated(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        children: &SupervisedChildren,
    ) -> Result<(), Failure> {
        let left = children.refs().len();
        match self.name {
            "similar-kid" => {
                let kid = context.actor_of_named(Props::new(|| Idle), &name_of(child));
                let kid = kid.map_err(|e| Throwable::illegal_state(e.message()))?;
                let green = kid != *child && kid.path() == child.path();
                self.event(format!("similar kid green={green} left={left}"));
            }
            "kid-during-restart"
                if name_of(child) == "a"
                    && context.actor_of_named(worker(&self.events), "late").is_ok() =>
            {
                self.event(format!("late created left={left}"));
            }
            _ => {}
        }
        Ok(())
    }
}

struct Idle;

impl Actor for Idle {}

struct EmptyWatcher(ActorRef);

impl Actor for EmptyWatcher {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.0)?;
        Ok(())
    }
}

struct Monitor(ActorRef, Sender<String>);

impl Actor for Monitor {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.watch(&self.0)?;
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(terminated) = msg.downcast_ref::<Terminated>() {
            let name = name_of(&terminated.actor);
            let _ = self.1.send(format!("terminated {name}"));
        }
        Ok(Handled::Yes)
    }
}

fn death_pact(run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    let strategy = Scenario::custom(run, "death-pact");
    let boss = run.actor("boss", run.boss(strategy, &["failed"]))?;
    let failed = run.born()?;
    let watched = failed.clone();
    let watcher = Props::new(move || EmptyWatcher(watched.clone()));
    boss.tell(Spawn(watcher, "brother"), None);
    let brother = run.born()?;
    let events = run.events_in.clone();
    let monitor = Props::new(move || Monitor(brother.clone(), events.clone()));
    run.actor("monitor", monitor)?;
    std::thread::sleep(Duration::from_millis(200)); // the watches are registered before the kill
    failed.tell(Kill, None);
    let seen = log.len();
    while log.len() < seen + 3 {
        let event = run.next()?;
        if !event.ends_with("stopped") {
            log.push(event);
        }
    }
    Ok(())
}

struct LogProbe(Sender<String>);

impl Actor for LogProbe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>()
            && error.log_source.contains("/user/boss")
        {
            let message = jvm_view::message(error);
            let message = message.as_deref().unwrap_or("null");
            let _ = self.0.send(format!("error {message}"));
        }
        Ok(Handled::Yes)
    }
}

fn similar_kid(run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    let strategy = Scenario::custom(run, "similar-kid");
    let boss = run.actor("boss", run.boss(strategy, &["robert"]))?;
    let robert = run.born()?;
    let events = run.events_in.clone();
    let probe = run.actor("log", Props::new(move || LogProbe(events.clone())))?;
    run.system.event_stream().subscribe(&probe, Channel::Error);
    boss.tell(Stop(robert), None);
    run.take(log, 2)?;
    run.system.stop(&boss);
    run.take(log, 1)
}

fn kid_during_restart(run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    let strategy = Scenario::custom(run, "kid-during-restart");
    let boss = run.actor("boss", run.boss(strategy, &["a"]))?;
    run.born()?;
    boss.tell("fail", None);
    run.take(log, 4)?;
    let late = run.system.actor_selection("/user/boss/late");
    late.map_err(|e| e.to_string())?.tell("ping", None);
    run.take(log, 1)
}

/// `restartChild(suspendFirst = false)` for a sibling that did not fail.
fn restart_unsuspended(run: &Run, log: &mut Vec<String>, name: &'static str) -> Result<(), String> {
    let strategy = Scenario::custom(run, name);
    run.actor("boss", run.boss(strategy, &["a", "b"]))?;
    let a = run.born()?;
    let b = run.born()?;
    a.tell("boom", None);
    if name == "restart-then-resume" {
        run.take(log, 1)?;
        b.tell("ping", None);
    }
    run.take(log, 2)
}
