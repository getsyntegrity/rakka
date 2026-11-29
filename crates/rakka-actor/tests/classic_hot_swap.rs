// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/HotSwapSpec.scala, actor-tests/src/test/scala/org/apache/pekko/actor/ActorLifeCycleSpec.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! `context.become` / `context.unbecome`: Pekko's `HotSwapSpec`, the "behavior stack" spec of `ActorLifeCycleSpec` and the
//! edges of `ActorCell.scala:621-659`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Props};

/// An actor whose `receive` answers `receive:<message>`; what it is told (see `obey`) changes its behavior.
struct Hot(Sender<String>);

/// Answers `<tag>:<message>` and then obeys the message.
fn answer(actor: &mut Hot, ctx: &mut ActorContext, tag: &str, message: &str) {
    actor.0.send(format!("{tag}:{message}")).unwrap();
    obey(ctx, message);
}

/// The behavior that answers as `tag`; it leaves `unknown` unhandled.
fn tagged(
    tag: &str,
) -> impl FnMut(&mut Hot, &mut ActorContext, &AnyMessage) -> bool + Send + 'static {
    let tag = tag.to_string();
    move |actor: &mut Hot, ctx: &mut ActorContext, msg: &AnyMessage| match msg
        .downcast_ref::<&str>()
    {
        Some(&"unknown") | None => false,
        Some(message) => {
            answer(actor, ctx, &tag, message);
            true
        }
    }
}

/// `set <tag>` replaces the behavior, `push <tag>` stacks one, `unbecome` reverts, `fail` throws.
fn obey(ctx: &mut ActorContext, message: &str) {
    match message.split_once(' ') {
        Some(("set", tag)) => ctx.become_behavior(tagged(tag)),
        Some(("push", tag)) => ctx.become_stacked(tagged(tag)),
        _ if message == "unbecome" => ctx.unbecome(),
        _ if message == "fail" => throw(Throwable::new("java.lang.RuntimeException", Some("buh"))),
        _ => {}
    }
}

impl Actor for Hot {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> bool {
        let Some(message) = msg.downcast_ref::<&str>() else {
            return false;
        };
        answer(self, ctx, "receive", message);
        true
    }
}

/// A [`Hot`] whose constructor obeys `constructor` first.
fn hot(constructor: &'static [&'static str]) -> (Props, Receiver<String>) {
    let (out, seen) = channel();
    let props = Props::new_with_context(move |ctx| {
        constructor.iter().for_each(|command| obey(ctx, command));
        Hot(out.clone())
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
