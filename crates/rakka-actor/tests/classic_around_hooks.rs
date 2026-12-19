// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! The hooks the cell calls (`aroundReceive`, `aroundPreStart`, `aroundPostStop`, `aroundPreRestart`, `aroundPostRestart`,
//! `Actor.scala:547-586`) and the overridable `unhandled` (`:652-664`). Expected orders are those of the recorded cases
//! `bh-*`.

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
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, CurrentReceive, Handled, Props, default_around_receive,
    default_unhandled,
};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::event::{Channel, UnhandledMessage};

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

fn text(msg: &AnyMessage) -> &'static str {
    msg.downcast_ref::<&str>().copied().unwrap_or("?")
}

/// Overrides every hook and wraps each in a line; `silent` messages never reach the behavior.
struct Intercepted(Sender<String>);

impl Intercepted {
    fn log(&self, line: impl Into<String>) {
        self.0.send(line.into()).unwrap();
    }
}

impl Actor for Intercepted {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.log("pre-start");
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.log("post-stop");
        Ok(())
    }
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.log("pre-restart");
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.log("post-restart");
        Ok(())
    }
    fn unhandled(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<(), Failure> {
        self.log(format!("unhandled:{}", text(msg)));
        default_unhandled(ctx, msg)
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let message = text(msg);
        match message {
            "unknown" => return Ok(Handled::No),
            "swap" => ctx.become_behavior(|actor: &mut Intercepted, ctx, msg| {
                actor.log(format!("swapped:{}", text(msg)));
                if text(msg) == "stop" {
                    let me = ctx.self_ref();
                    ctx.stop(&me);
                }
                Ok(if text(msg) != "unknown" {
                    Handled::Yes
                } else {
                    Handled::No
                })
            }),
            "fail" => return Err(Thrown::illegal_state("buh").raised()),
            _ => {}
        }
        self.log(format!("receive:{message}"));
        Ok(Handled::Yes)
    }

    fn around_pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.log("around-pre-start");
        self.pre_start(ctx)
    }
    fn around_post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.log("around-post-stop");
        self.post_stop(ctx)
    }
    fn around_pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
        message: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        self.log("around-pre-restart");
        self.pre_restart(ctx, reason, message)
    }
    fn around_post_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
    ) -> Result<(), Failure> {
        self.log("around-post-restart");
        self.post_restart(ctx, reason)
    }
    fn around_receive(
        &mut self,
        ctx: &mut ActorContext,
        receive: &CurrentReceive,
        msg: &AnyMessage,
    ) -> Result<(), Failure> {
        self.log(format!("before:{}", text(msg)));
        if text(msg) != "silent" {
            default_around_receive(self, ctx, receive, msg)?;
        }
        self.log(format!("after:{}", text(msg)));
        Ok(())
    }
}

struct Restarting(Props, Sender<ActorRef>);

impl Actor for Restarting {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.1.send(ctx.actor_of(self.0.clone()).unwrap()).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        OneForOneStrategy::new(3, |_: &Failure| Directive::Restart).into()
    }
}

fn intercepted(system: &RunningSystem) -> (ActorRef, Receiver<String>) {
    let (out, seen) = channel();
    let props = Props::new(move || Intercepted(out.clone()));
    let (born, child) = channel();
    system
        .actor_of(Props::new(move || Restarting(props.clone(), born.clone())))
        .unwrap();
    (next(&child), seen)
}

fn lines(seen: &Receiver<String>, count: usize) -> Vec<String> {
    (0..count).map(|_| next(seen)).collect()
}

#[test]
fn the_cell_calls_each_hook_through_its_around_method() {
    let system = RunningSystem::create("t-around");
    let (actor, seen) = intercepted(&system);
    assert_eq!(lines(&seen, 2), ["around-pre-start", "pre-start"]);

    actor.tell("ping", None);
    assert_eq!(
        lines(&seen, 3),
        ["before:ping", "receive:ping", "after:ping"]
    );

    actor.tell("fail", None);
    assert_eq!(
        lines(&seen, 5),
        [
            "before:fail",
            "around-pre-restart",
            "pre-restart",
            "around-post-restart",
            "post-restart"
        ]
    );

    actor.tell("swap", None);
    actor.tell("stop", None);
    assert_eq!(
        lines(&seen, 8),
        [
            "before:swap",
            "receive:swap",
            "after:swap",
            "before:stop",
            "swapped:stop",
            "after:stop",
            "around-post-stop",
            "post-stop"
        ]
    );
}

#[test]
fn around_receive_gets_the_current_behavior_and_decides_whether_it_runs() {
    let system = RunningSystem::create("t-around-receive");
    let (actor, seen) = intercepted(&system);
    lines(&seen, 2);
    for message in ["silent", "swap", "silent", "x"] {
        actor.tell(message, None);
    }
    assert_eq!(
        lines(&seen, 10),
        [
            "before:silent",
            "after:silent",
            "before:swap",
            "receive:swap",
            "after:swap",
            "before:silent",
            "after:silent",
            "before:x",
            "swapped:x",
            "after:x"
        ]
    );
}

struct Listener(Sender<AnyMessage>);

impl Actor for Listener {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        self.0.send(msg.clone()).unwrap();
        Ok(Handled::Yes)
    }
}

fn unhandled_events(system: &RunningSystem) -> Receiver<AnyMessage> {
    let (out, seen) = channel();
    let listener = system
        .actor_of(Props::new(move || Listener(out.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::UnhandledMessage);
    seen
}

/// `around_receive` calls `unhandled` when the behavior does not handle the message; the default publishes it.
#[test]
fn what_a_behavior_does_not_handle_goes_to_the_overridable_unhandled() {
    let system = RunningSystem::create("t-unhandled-hook");
    let events = unhandled_events(&system);
    let (actor, seen) = intercepted(&system);
    lines(&seen, 2);
    actor.tell("unknown", None);
    assert_eq!(
        lines(&seen, 3),
        ["before:unknown", "unhandled:unknown", "after:unknown"]
    );
    let event = next(&events);
    let event = event.downcast_ref::<UnhandledMessage>().unwrap();
    assert_eq!(text(&event.message), "unknown");
    assert_eq!(event.recipient, actor);
}

#[test]
fn an_unhandled_override_that_does_nothing_publishes_nothing() {
    struct Swallows(Sender<String>);
    impl Actor for Swallows {
        fn unhandled(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<(), Failure> {
            self.0.send(format!("swallowed:{}", text(msg))).unwrap();
            Ok(())
        }
    }
    struct Drops;
    impl Actor for Drops {}
    let system = RunningSystem::create("t-unhandled-swallowed");
    let events = unhandled_events(&system);
    let (out, seen) = channel();
    let swallows = system
        .actor_of(Props::new(move || Swallows(out.clone())))
        .unwrap();
    swallows.tell("quiet", None);
    assert_eq!(next(&seen), "swallowed:quiet");
    system
        .actor_of(Props::new(|| Drops))
        .unwrap()
        .tell("loud", None);
    let event = next(&events);
    let event = event.downcast_ref::<UnhandledMessage>().unwrap();
    assert_eq!(text(&event.message), "loud");
}
