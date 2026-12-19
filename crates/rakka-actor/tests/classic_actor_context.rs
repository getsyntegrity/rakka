// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala:386-418 and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala:57-249 (Apache-2.0).
//! `emptyBehavior`, `ignoringBehavior` and what `ActorContext` exposes. Expected values are those of the recorded cases
//! `sl-behaviors-*` and `sl-context-*`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, Handled, Identify, Props, empty_behavior, ignoring_behavior,
};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::event::{Channel, UnhandledMessage};

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// Switches to the behavior named by a message and reports what its own `receive` gets.
struct Switching(Sender<String>);

impl Actor for Switching {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match *msg.downcast_ref::<&str>().expect("a text") {
            "empty" => ctx.become_behavior(empty_behavior::<Switching>),
            "ignore" => ctx.become_behavior(ignoring_behavior::<Switching>),
            text => self.0.send(text.to_owned()).unwrap(),
        }
        Ok(Handled::Yes)
    }
}

struct Unhandled(Sender<String>);

impl Actor for Unhandled {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let event = msg.downcast_ref::<UnhandledMessage>().expect("subscribed");
        let text = event.message.downcast_ref::<&str>().expect("a text");
        self.0.send((*text).to_owned()).unwrap();
        Ok(Handled::Yes)
    }
}

fn with_unhandled_listener(name: &str) -> (RunningSystem, Receiver<String>) {
    let system = RunningSystem::create(name);
    let (heard, unhandled) = channel();
    let listener = system
        .actor_of(Props::new_with_context(move |_| Unhandled(heard.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::UnhandledMessage);
    (system, unhandled)
}

fn switching(system: &ActorSystem) -> (ActorRef, Receiver<String>) {
    let (received, got) = channel();
    let props = Props::new_with_context(move |_| Switching(received.clone()));
    (system.actor_of(props).unwrap(), got)
}

#[test]
fn the_empty_behavior_handles_nothing() {
    let (system, unhandled) = with_unhandled_listener("empty-behavior");
    let (actor, got) = switching(&system);
    for message in ["a", "empty", "b", "ignore"] {
        actor.tell(message, None);
    }
    assert_eq!(next(&got), "a");
    assert_eq!(next(&unhandled), "b");
    assert_eq!(next(&unhandled), "ignore");
}

/// Asks `target` to identify itself and reports the answer: what was sent to it before has then been processed.
struct Asks(ActorRef, Sender<()>);

impl Actor for Asks {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let message_id: AnyMessage = Arc::new(());
        self.0.tell(Identify { message_id }, Some(&ctx.self_ref()));
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.1.send(()).unwrap();
        Ok(Handled::Yes)
    }
}

fn processed(system: &ActorSystem, target: &ActorRef) {
    let (answered, done) = channel();
    let target = target.clone();
    let props = Props::new(move || Asks(target.clone(), answered.clone()));
    system.actor_of(props).unwrap();
    next(&done);
}

#[test]
fn the_ignoring_behavior_consumes_everything() {
    let (system, unhandled) = with_unhandled_listener("ignoring-behavior");
    let (actor, got) = switching(&system);
    for message in ["ignore", "b", "empty", "c"] {
        actor.tell(message, None);
    }
    processed(&system, &actor);
    let (sentinel, _) = switching(&system);
    sentinel.tell("empty", None);
    sentinel.tell("sentinel", None);
    // nothing was published before the sentinel, and `receive` got nothing
    assert_eq!(next(&unhandled), "sentinel");
    assert!(got.try_recv().is_err());
}

#[derive(Debug, Clone, PartialEq)]
struct Seen(String);

/// Reports what its context answers; a child it makes from its own props reports its parent.
struct Reports(Sender<Seen>);

impl Actor for Reports {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let line = format!(
            "{} parent={} system={}",
            ctx.self_ref().path(),
            ctx.parent().path(),
            ctx.system().name()
        );
        self.0.send(Seen(line)).unwrap();
        if ctx.self_ref().path().name() == "first" {
            let props = ctx.props();
            ctx.actor_of_named(props, "again").unwrap();
        }
        let (tell, name) = (self.0.clone(), ctx.self_ref().path().name().to_owned());
        ctx.dispatcher()
            .execute(move || {
                let thread = std::thread::current().name().unwrap_or("").to_owned();
                let default = thread.contains("-pekko.actor.default-dispatcher-");
                tell.send(Seen(format!("{name} task on default={default}")))
                    .unwrap();
            })
            .unwrap();
        Ok(())
    }
}

#[test]
fn the_context_exposes_self_parent_props_system_and_dispatcher() {
    let system = RunningSystem::create("context");
    let (seen, got) = channel();
    let props = Props::new_with_context(move |_| Reports(seen.clone()));
    system.actor_of_named(props, "first").unwrap();
    let mut lines: Vec<String> = (0..4).map(|_| next(&got).0).collect();
    lines.sort();
    assert_eq!(
        lines,
        [
            "again task on default=true",
            "first task on default=true",
            "pekko://context/user/first parent=pekko://context/user system=context",
            "pekko://context/user/first/again parent=pekko://context/user/first system=context",
        ]
    );
}

#[test]
fn a_task_of_a_dispatcher_that_fails_does_not_take_the_thread_with_it() {
    let system = RunningSystem::create("tasks");
    let (ran, done) = channel();
    let dispatcher = system.dispatcher();
    for _ in 0..32 {
        dispatcher.execute(|| panic!("task failed")).unwrap();
    }
    dispatcher.execute(move || ran.send(()).unwrap()).unwrap();
    next(&done);
}

#[test]
fn a_termination_callback_can_run_tasks_on_the_dispatcher() {
    let system = ActorSystem::create("callback-tasks").unwrap();
    let (tell, told) = channel();
    let inner = system.clone();
    system
        .register_on_termination(move || {
            let (ran, done) = channel();
            let accepted = inner.dispatcher().execute(move || ran.send(()).unwrap());
            let ran = done.recv_timeout(Duration::from_secs(5)).is_ok();
            tell.send((accepted.is_ok(), ran)).unwrap();
        })
        .unwrap();
    system.terminate();
    assert_eq!(next(&told), (true, true));
}
