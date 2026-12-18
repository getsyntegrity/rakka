// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorMiscSpec.scala (Apache-2.0).
//! The supervisor and children shared by the `classic_custom_strategy*` tests.

#![allow(dead_code)] // each test binary uses only some of them

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{SupervisorHooks, SupervisorStrategy};

use crate::common::RunningSystem;

pub type Events = Sender<String>;

pub fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

pub fn name(actor: &ActorRef) -> String {
    actor.path().name().to_owned()
}

/// Fails with the text it is told, `Kill` aside, and reports its life cycle.
pub struct Worker(Events);

impl Worker {
    fn report(&self, ctx: &ActorContext, event: &str) {
        let _ = self.0.send(format!("{} {event}", name(&ctx.self_ref())));
    }
}

impl Actor for Worker {
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.report(ctx, "restarted");
        Ok(())
    }
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.report(ctx, "stopped");
        Ok(())
    }
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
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

pub fn worker(events: &Events) -> Props {
    let events = events.clone();
    Props::new(move || Worker(events.clone()))
}

/// A supervisor with the strategy and the children it is given, which hands their references out.
pub struct Boss(
    pub SupervisorStrategy,
    pub Vec<&'static str>,
    pub Events,
    pub Sender<ActorRef>,
);

impl Actor for Boss {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        self.0.clone()
    }
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for child in &self.1 {
            let made = ctx.actor_of_named(worker(&self.2), child).unwrap();
            self.3.send(made).unwrap();
        }
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(Spawn(props, child, born)) = msg.downcast_ref::<Spawn>() {
            born.send(ctx.actor_of_named(props.clone(), child).unwrap())
                .unwrap();
        } else if let Some(StopChild(child)) = msg.downcast_ref::<StopChild>() {
            ctx.stop(child);
        }
        Ok(Handled::Yes)
    }
}

pub struct Office {
    pub system: RunningSystem,
    pub boss: ActorRef,
    pub children: Vec<ActorRef>,
    pub events: Receiver<String>,
}

pub fn office(
    system_name: &str,
    hooks: impl SupervisorHooks,
    children: &[&'static str],
    events: (Events, Receiver<String>),
) -> Office {
    let system = RunningSystem::create(system_name);
    let strategy = SupervisorStrategy::custom(hooks);
    let (born_in, born) = channel();
    let (events_in, events) = events;
    let names = children.to_vec();
    let props = Props::new(move || {
        Boss(
            strategy.clone(),
            names.clone(),
            events_in.clone(),
            born_in.clone(),
        )
    });
    let boss = system.actor_of_named(props, "boss").unwrap();
    let children = children.iter().map(|_| next(&born)).collect();
    Office {
        system,
        boss,
        children,
        events,
    }
}

/// Asks a [`Boss`] for one more child.
pub struct Spawn(pub Props, pub &'static str, pub Sender<ActorRef>);

pub struct StopChild(pub ActorRef);
