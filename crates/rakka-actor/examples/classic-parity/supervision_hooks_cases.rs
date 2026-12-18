// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/FaultHandling.scala (Apache-2.0).
//! The `hooks-*` scenarios of the `supervision` command: drives Rakka as `SupervisionHooksOracle.java` drives Pekko.

use crate::jvm_view::Jvm;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Kill, Props};
use rakka_actor::actor::supervision::{
    ChildRestartStats, Directive, OneForOneStrategy, SupervisedChildren, SupervisorHooks,
    SupervisorStrategy, default_handle_failure, restart_child, resume_child,
};
use rakka_actor::actor::system::ActorSystem;

use crate::supervision_hooks_children_cases as children;

const WAIT: Duration = Duration::from_secs(10);

/// One run of a scenario: the system, what happened and the children that were made.
pub struct Run<'a> {
    pub system: &'a ActorSystem,
    pub events_in: Sender<String>,
    events: Receiver<String>,
    born_in: Sender<ActorRef>,
    born: Receiver<ActorRef>,
}

impl Run<'_> {
    pub fn next(&self) -> Result<String, String> {
        self.events.recv_timeout(WAIT).map_err(|e| e.to_string())
    }

    pub fn take(&self, log: &mut Vec<String>, count: usize) -> Result<(), String> {
        for _ in 0..count {
            log.push(self.next()?);
        }
        Ok(())
    }

    pub fn born(&self) -> Result<ActorRef, String> {
        self.born.recv_timeout(WAIT).map_err(|e| e.to_string())
    }

    pub fn actor(&self, name: &str, props: Props) -> Result<ActorRef, String> {
        let made = self.system.actor_of_named(props, name);
        made.map_err(|e| e.to_string())
    }

    pub fn boss(&self, strategy: SupervisorStrategy, children: &[&'static str]) -> Props {
        let (events, born) = (self.events_in.clone(), self.born_in.clone());
        let children = children.to_vec();
        Props::new(move || Boss {
            strategy: strategy.clone(),
            children: children.clone(),
            events: events.clone(),
            born: born.clone(),
        })
    }
}

pub fn run(name: &str, system: &ActorSystem, log: &mut Vec<String>) -> Result<(), String> {
    let (events_in, events) = channel();
    let (born_in, born) = channel();
    let run = Run {
        system,
        events_in,
        events,
        born_in,
        born,
    };
    match name {
        "hooks-sender" => sender(&run, log),
        "hooks-order" => order(&run, log),
        "hooks-escalate-and-throw" => escalate_and_throw(&run, log),
        _ => children::run(name, &run, log),
    }
}

pub fn name_of(actor: &ActorRef) -> String {
    actor.path().name().to_owned()
}

#[derive(Clone)]
struct Worker(Sender<String>);

impl Worker {
    fn report(&self, ctx: &ActorContext, event: &str) {
        let me = ctx.self_ref();
        let _ = self.0.send(format!("{} {event}", name_of(&me)));
    }
}

impl Actor for Worker {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.report(ctx, "restarted");
        Ok(())
    }
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.report(ctx, "stopped");
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"ping") => self.report(ctx, "pong"),
            Some(text) => throw(Throwable::illegal_state(text)),
            None => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

pub fn worker(events: &Sender<String>) -> Props {
    let worker = Worker(events.clone());
    Props::new(move || worker.clone())
}

/// Asks a boss for one more child.
pub struct Spawn(pub Props, pub &'static str);

/// Asks a boss to stop a child.
pub struct Stop(pub ActorRef);

struct Boss {
    strategy: SupervisorStrategy,
    children: Vec<&'static str>,
    events: Sender<String>,
    born: Sender<ActorRef>,
}

impl Boss {
    fn make(&self, ctx: &mut ActorContext, props: Props, name: &str) {
        if let Ok(child) = ctx.actor_of_named(props, name) {
            let _ = self.born.send(child);
        }
    }
}

impl Actor for Boss {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.strategy.clone()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for name in self.children.clone() {
            self.make(ctx, worker(&self.events), name);
        }
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        let me = ctx.self_ref();
        let _ = self.events.send(format!("{} restarted", name_of(&me)));
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(Spawn(props, name)) = msg.downcast_ref::<Spawn>() {
            self.make(ctx, props.clone(), name);
        } else if let Some(Stop(child)) = msg.downcast_ref::<Stop>() {
            ctx.stop(child);
        } else if let Some(text) = msg.downcast_ref::<&str>() {
            throw(Throwable::illegal_state(text));
        }
        Ok(Handled::Yes)
    }
}

/// The decider reads `context.sender()`.
struct SenderSeen(Sender<String>);

impl SupervisorHooks for SenderSeen {
    fn decide(&self, context: &mut ActorContext, cause: &Failure) -> Result<Directive, Failure> {
        let sender = name_of(&context.sender());
        let _ = self
            .0
            .send(format!("decide {sender} {}", Jvm::of(cause).class()));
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

fn sender(run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    let strategy = SupervisorStrategy::custom(SenderSeen(run.events_in.clone()));
    run.actor("boss", run.boss(strategy, &["child"]))?;
    run.born()?.tell(Kill, None);
    run.take(log, 2)
}

/// A `OneForOneStrategy` with the hooks of one scenario put in front of it.
struct Scenario {
    inner: OneForOneStrategy,
    name: &'static str,
    events: Sender<String>,
}

impl Scenario {
    fn custom(run: &Run, name: &'static str, inner: OneForOneStrategy) -> SupervisorStrategy {
        SupervisorStrategy::custom(Scenario {
            inner,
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
        match (self.name, Jvm::of(cause).message()) {
            ("escalate", Some("resume")) => Ok(Directive::Resume),
            ("escalate", Some("escalate")) => Ok(Directive::Escalate),
            _ => self.inner.decide(context, cause),
        }
    }

    fn handle_failure(
        &self,
        context: &mut ActorContext,
        child: &ActorRef,
        cause: &Failure,
        stats: &ChildRestartStats,
        children: &SupervisedChildren,
    ) -> Result<bool, Failure> {
        match self.name {
            "order" => self.event(format!(
                "handle {} {}",
                name_of(child),
                Jvm::of(cause).class()
            )),
            "escalate" if Jvm::of(cause).message() == Some("manual") => {
                resume_child(child, cause);
                return Ok(true);
            }
            _ => {}
        }
        default_handle_failure(self, context, child, cause, stats, children)
    }

    fn log_failure(
        &self,
        _: &mut ActorContext,
        child: &ActorRef,
        _: &Failure,
        decision: Directive,
    ) -> Result<(), Failure> {
        if self.name == "order" {
            self.event(format!("log {} {decision:?}", name_of(child)));
        }
        Ok(())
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
        if self.name == "order" {
            let (child_name, all) = (name_of(child), children.stats().len());
            self.event(format!("process {child_name} restart={restart} of {all}"));
            self.inner
                .process_failure(context, restart, child, cause, stats, children)?;
            self.event(format!("counted {}", stats.max_nr_of_retries_count()));
            return Ok(());
        }
        if Jvm::of(cause).message() == Some("hook") {
            return Err(Throwable::illegal_state("process_failure failed").into());
        }
        for each in children.stats() {
            restart_child(each.child(), cause, each.child() != child);
        }
        Ok(())
    }
}

fn order(run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    let inner = OneForOneStrategy::new(1, |_| Directive::Restart);
    let strategy = Scenario::custom(run, "order", inner);
    run.actor("boss", run.boss(strategy, &["a", "b"]))?;
    let a = run.born()?;
    run.born()?;
    for _ in 0..2 {
        a.tell("boom", None);
        run.take(log, 5)?;
    }
    Ok(())
}

struct Grandparent {
    boss: Props,
    events: Sender<String>,
}

impl Actor for Grandparent {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let events = self.events.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            let cause = Jvm::of(cause);
            let message = cause.message().unwrap_or("null");
            let _ = events.send(format!("grandparent {message}"));
            Directive::Resume
        })
        .into()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let _ = ctx.actor_of_named(self.boss.clone(), "boss");
        Ok(())
    }
}

fn escalate_and_throw(run: &Run, log: &mut Vec<String>) -> Result<(), String> {
    let inner = OneForOneStrategy::new(-1, |_| Directive::Restart);
    let boss = run.boss(Scenario::custom(run, "escalate", inner), &["a", "b"]);
    let events = run.events_in.clone();
    let top = Props::new(move || Grandparent {
        boss: boss.clone(),
        events: events.clone(),
    });
    run.actor("top", top)?;
    let (a, b) = (run.born()?, run.born()?);
    a.tell("boom", None);
    let mut restarted = [run.next()?, run.next()?];
    restarted.sort();
    log.extend(restarted);
    for resumed in ["resume", "manual"] {
        a.tell(resumed, None);
        a.tell("ping", None);
        run.take(log, 1)?;
    }
    for told in ["escalate", "hook"] {
        b.tell(told, None);
        run.take(log, 1)?;
    }
    Ok(())
}
