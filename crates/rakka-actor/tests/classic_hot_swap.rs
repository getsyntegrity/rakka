// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/HotSwapSpec.scala, actor-tests/src/test/scala/org/apache/pekko/actor/ActorLifeCycleSpec.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! `context.become` / `context.unbecome`: Pekko's `HotSwapSpec`, the "behavior stack" spec of `ActorLifeCycleSpec` and the
//! edges of `ActorCell.scala:621-659`.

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
use rakka_actor::event::{Channel, ErrorEvent, UnhandledMessage};

/// An actor whose `receive` answers `receive:<message>`; what it is told (see `obey`) changes its behavior.
struct Hot(Sender<String>);

/// Answers `<tag>:<message>` and then obeys the message.
fn answer(
    actor: &mut Hot,
    ctx: &mut ActorContext,
    tag: &str,
    message: &str,
) -> Result<(), Failure> {
    actor.0.send(format!("{tag}:{message}")).unwrap();
    obey(ctx, message)
}

/// The behavior that answers as `tag`; it leaves `unknown` unhandled.
fn tagged(
    tag: &str,
) -> impl FnMut(&mut Hot, &mut ActorContext, &AnyMessage) -> Result<Handled, Failure> + Send + 'static
{
    let tag = tag.to_string();
    move |actor: &mut Hot, ctx: &mut ActorContext, msg: &AnyMessage| match msg
        .downcast_ref::<&str>()
    {
        Some(&"unknown") | None => Ok(Handled::No),
        Some(message) => {
            answer(actor, ctx, &tag, message)?;
            Ok(Handled::Yes)
        }
    }
}

/// `set <tag>` replaces the behavior, `push <tag>` stacks one, `unbecome` reverts, `fail` throws.
fn obey(ctx: &mut ActorContext, message: &str) -> Result<(), Failure> {
    match message.split_once(' ') {
        Some(("set", tag)) => ctx.become_behavior(tagged(tag)),
        Some(("push", tag)) => ctx.become_stacked(tagged(tag)),
        _ if message == "unbecome" => ctx.unbecome()?,
        _ if message == "fail" => {
            return Err(Thrown::new("java.lang.RuntimeException", Some("buh")).raised());
        }
        _ => {}
    }
    Ok(())
}

impl Actor for Hot {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(message) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No);
        };
        answer(self, ctx, "receive", message)?;
        Ok(Handled::Yes)
    }
}

/// A [`Hot`] whose constructor obeys `constructor` first.
fn hot(constructor: &'static [&'static str]) -> (Props, Receiver<String>) {
    let (out, seen) = channel();
    let props = Props::try_new(move |ctx| {
        constructor
            .iter()
            .try_for_each(|command| obey(ctx, command))?;
        Ok(Hot(out.clone()))
    });
    (props, seen)
}

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("answered")
}

/// The answers to `messages`, sent one after the other to `actor`.
fn told(actor: &ActorRef, seen: &Receiver<String>, messages: &[&'static str]) -> Vec<String> {
    messages.iter().for_each(|m| actor.tell(*m, None));
    messages.iter().map(|_| next(seen)).collect()
}

fn spawned(
    system: &RunningSystem,
    constructor: &'static [&'static str],
) -> (ActorRef, Receiver<String>) {
    let (props, seen) = hot(constructor);
    (system.actor_of(props).unwrap(), seen)
}

/// Passes every message it gets on to the test.
struct Probe(Sender<AnyMessage>);

impl Actor for Probe {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        self.0.send(msg.clone()).unwrap();
        Ok(Handled::Yes)
    }
}

fn probe(system: &RunningSystem, events: Channel) -> (ActorRef, Receiver<AnyMessage>) {
    let (out, seen) = channel();
    let actor = system
        .actor_of(Props::new(move || Probe(out.clone())))
        .unwrap();
    system.event_stream().subscribe(&actor, events);
    (actor, seen)
}

/// "be able to become in its constructor" and "... multiple times in its constructor": the last replacement stands.
#[test]
fn a_constructor_that_becomes_replaces_receive() {
    let system = RunningSystem::create("t-become-ctor");
    let (actor, seen) = spawned(&system, &["set a", "set b"]);
    assert_eq!(told(&actor, &seen, &["pigdog"]), ["b:pigdog"]);
}

/// "be able to become with stacking in its constructor": the only stacked behavior reverts to `receive`.
#[test]
fn a_single_behavior_stacked_in_the_constructor_reverts_to_receive() {
    let system = RunningSystem::create("t-become-ctor-stacked");
    let (actor, seen) = spawned(&system, &["push a"]);
    assert_eq!(
        told(&actor, &seen, &["unbecome", "badass"]),
        ["a:unbecome", "receive:badass"]
    );
}

/// "be able to become, with stacking, multiple times in its constructor": each `unbecome` uncovers the one below.
#[test]
fn behaviors_stacked_in_the_constructor_are_popped_one_by_one() {
    let system = RunningSystem::create("t-become-ctor-pop");
    let (actor, seen) = spawned(&system, &["push 1", "push 2", "push 3", "push 4"]);
    let answers = told(&actor, &seen, &["unbecome"; 5]);
    let expected = ["4", "3", "2", "1", "receive"].map(|tag| format!("{tag}:unbecome"));
    assert_eq!(answers, expected);
}

/// "be able to hotswap its behavior with become(..)" and "... revert hotswap its behavior with unbecome".
#[test]
fn become_replaces_the_behavior_and_unbecome_reverts_it() {
    let system = RunningSystem::create("t-become-unbecome");
    let (actor, seen) = spawned(&system, &[]);
    let sent = ["init", "set a", "swapped", "unbecome", "init"];
    assert_eq!(
        told(&actor, &seen, &sent),
        [
            "receive:init",
            "receive:set a",
            "a:swapped",
            "a:unbecome",
            "receive:init"
        ]
    );
}

#[test]
fn a_stacked_behavior_keeps_the_one_below_and_a_replacement_does_not() {
    let system = RunningSystem::create("t-become-discard");
    let (actor, seen) = spawned(&system, &[]);
    let sent = [
        "push a", "push b", "set c", "unbecome", "unbecome", "unbecome", "x",
    ];
    assert_eq!(
        told(&actor, &seen, &sent),
        [
            "receive:push a",
            "a:push b",
            "b:set c",
            "c:unbecome",
            "a:unbecome",
            "receive:unbecome",
            "receive:x"
        ]
    );
}

#[test]
fn what_the_current_behavior_does_not_handle_is_unhandled_and_does_not_reach_receive() {
    let system = RunningSystem::create("t-become-unhandled");
    let (probe, dropped) = probe(&system, Channel::UnhandledMessage);
    let (actor, seen) = spawned(&system, &["set a"]);
    actor.tell("unknown", None);
    assert_eq!(told(&actor, &seen, &["next"]), ["a:next"]);
    let event = next(&dropped);
    let event = event.downcast_ref::<UnhandledMessage>().unwrap();
    assert_eq!(event.message.downcast_ref::<&str>(), Some(&"unknown"));
    system.event_stream().unsubscribe(&probe);
}

struct Supervisor(Directive, Props, Sender<ActorRef>);

impl Actor for Supervisor {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.2.send(ctx.actor_of(self.1.clone()).unwrap()).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let directive = self.0;
        OneForOneStrategy::new(3, move |_: &Failure| directive).into()
    }
}

fn supervised(system: &RunningSystem, directive: Directive) -> (ActorRef, Receiver<String>) {
    let (props, seen) = hot(&[]);
    let (born, child) = channel();
    let supervisor = Props::new(move || Supervisor(directive, props.clone(), born.clone()));
    system.actor_of(supervisor).unwrap();
    (next(&child), seen)
}

/// "revert to initial state on restart" and `ActorLifeCycleSpec` "clear the behavior stack upon restart".
#[test]
fn a_restart_returns_to_the_initial_behavior() {
    let system = RunningSystem::create("t-become-restart");
    let (actor, seen) = supervised(&system, Directive::Restart);
    let sent = ["hello", "push a", "hello", "fail", "hello", "unbecome"];
    assert_eq!(
        told(&actor, &seen, &sent),
        [
            "receive:hello",
            "receive:push a",
            "a:hello",
            "a:fail",
            "receive:hello",
            "receive:unbecome"
        ]
    );
}

#[test]
fn a_resume_keeps_the_behavior_that_failed() {
    let system = RunningSystem::create("t-become-resume");
    let (actor, seen) = supervised(&system, Directive::Resume);
    let answers = told(&actor, &seen, &["set a", "fail", "hello"]);
    assert_eq!(answers, ["receive:set a", "a:fail", "a:hello"]);
}

#[test]
fn a_behavior_keeps_the_state_it_captured_and_reaches_the_actor() {
    struct Counter(Sender<String>, u32);
    impl Actor for Counter {
        fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
            self.1 = 10;
            let mut calls = 0;
            ctx.become_behavior(move |actor: &mut Counter, _, _| {
                calls += 1;
                actor.1 += 1;
                actor.0.send(format!("{calls}:{}", actor.1)).unwrap();
                Ok(Handled::Yes)
            });
            Ok(Handled::Yes)
        }
    }
    let system = RunningSystem::create("t-become-state");
    let (out, seen) = channel();
    let props = Props::new(move || Counter(out.clone(), 0));
    let actor = system.actor_of(props).unwrap();
    actor.tell("start", None);
    assert_eq!(told(&actor, &seen, &["one", "two"]), ["1:11", "2:12"]);
}

/// A behavior written for another actor type cannot run on this one: the actor fails, as with a JVM `ClassCastException`.
#[test]
fn a_behavior_of_another_actor_type_fails_the_actor() {
    struct Other(Sender<String>);
    impl Actor for Other {
        fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
            ctx.become_behavior(|_: &mut Hot, _, _| Ok(Handled::Yes));
            self.0.send("became".into()).unwrap();
            Ok(Handled::Yes)
        }
    }
    let system = RunningSystem::create("t-become-wrong-type");
    let (_probe, failures) = probe(&system, Channel::Error);
    let (out, seen) = channel();
    let actor = system
        .actor_of(Props::new(move || Other(out.clone())))
        .unwrap();
    assert_eq!(told(&actor, &seen, &["swap"]), ["became"]);
    actor.tell("use", None);
    let failure = next(&failures);
    let failure = failure
        .downcast_ref::<ErrorEvent>()
        .unwrap()
        .message
        .clone()
        .unwrap();
    assert!(failure.contains("classic_hot_swap::Hot"), "{failure}");
}

/// `unbecome` in a first constructor reads `actor.receive` with no actor yet (`ActorCell.scala:628-634`): the creation fails
/// with the message of the JVM's `NullPointerException`, as Pekko 2.0.0 publishes it on JDK 17.
#[test]
fn a_first_constructor_that_unbecomes_fails_the_creation() {
    let system = RunningSystem::create("t-unbecome-ctor");
    let (_probe, errors) = probe(&system, Channel::Error);
    let (_actor, _seen) = spawned(&system, &["unbecome"]);
    let error = next(&errors);
    let message = jvm_view::message(error.downcast_ref::<ErrorEvent>().unwrap());
    let message = message.unwrap();
    let npe = "Cannot invoke \"org.apache.pekko.actor.Actor.receive()\" because the return value of \
               \"org.apache.pekko.actor.ActorCell.actor()\" is null";
    assert!(message.contains(npe), "{message}");
}

/// The same in a constructor that runs for a restart reads the `receive` of the instance being replaced.
#[test]
fn a_restarting_constructor_that_unbecomes_leaves_the_replaced_instances_receive() {
    let system = RunningSystem::create("t-unbecome-restart");
    // the first instance answers on `seen`, the second one, which unbecomes, on `by_the_new_instance`
    let (first, seen) = channel();
    let (second, by_the_new_instance) = channel();
    let outs = std::sync::Mutex::new(vec![second, first]);
    let props = Props::try_new(move |ctx| {
        let mut outs = outs.lock().unwrap();
        let out = outs.pop().expect("two instances");
        if outs.is_empty() {
            ctx.unbecome()?;
        }
        Ok(Hot(out))
    });
    let (born, child) = channel();
    let supervisor =
        Props::new(move || Supervisor(Directive::Restart, props.clone(), born.clone()));
    system.actor_of(supervisor).unwrap();
    let answers = told(&next(&child), &seen, &["fail", "ping"]);
    assert_eq!(answers, ["receive:fail", "receive:ping"]);
    assert!(by_the_new_instance.try_recv().is_err());
}
