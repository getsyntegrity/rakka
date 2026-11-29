// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (Apache-2.0).
//! The hooks the cell calls (`aroundReceive`, `aroundPreStart`, `aroundPostStop`, `aroundPreRestart`, `aroundPostRestart`,
//! `Actor.scala:547-586`) and the overridable `unhandled` (`:652-664`). Expected orders are those of the recorded cases
//! `bh-*`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{
    Actor, ActorContext, AnyMessage, CurrentReceive, Props, default_around_receive,
    default_unhandled,
};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};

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
    fn pre_start(&mut self, _: &mut ActorContext) {
        self.log("pre-start");
    }
    fn post_stop(&mut self, _: &mut ActorContext) {
        self.log("post-stop");
    }
    fn pre_restart(&mut self, _: &mut ActorContext, _: &Throwable, _: Option<&AnyMessage>) {
        self.log("pre-restart");
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Throwable) {
        self.log("post-restart");
    }
    fn unhandled(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) {
        self.log(format!("unhandled:{}", text(msg)));
        default_unhandled(ctx, msg);
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> bool {
        let message = text(msg);
        match message {
            "unknown" => return false,
            "swap" => ctx.become_behavior(|actor: &mut Intercepted, ctx, msg| {
                actor.log(format!("swapped:{}", text(msg)));
                if text(msg) == "stop" {
                    let me = ctx.self_ref();
                    ctx.stop(&me);
                }
                text(msg) != "unknown"
            }),
            "fail" => throw(Throwable::illegal_state("buh")),
            _ => {}
        }
        self.log(format!("receive:{message}"));
        true
    }

    fn around_pre_start(&mut self, ctx: &mut ActorContext) {
        self.log("around-pre-start");
        self.pre_start(ctx);
    }
    fn around_post_stop(&mut self, ctx: &mut ActorContext) {
        self.log("around-post-stop");
        self.post_stop(ctx);
    }
    fn around_pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Throwable,
        message: Option<&AnyMessage>,
    ) {
        self.log("around-pre-restart");
        self.pre_restart(ctx, reason, message);
    }
    fn around_post_restart(&mut self, ctx: &mut ActorContext, reason: &Throwable) {
        self.log("around-post-restart");
        self.post_restart(ctx, reason);
    }
    fn around_receive(
        &mut self,
        ctx: &mut ActorContext,
        receive: &CurrentReceive,
        msg: &AnyMessage,
    ) {
        self.log(format!("before:{}", text(msg)));
        if text(msg) != "silent" {
            default_around_receive(self, ctx, receive, msg);
        }
        self.log(format!("after:{}", text(msg)));
    }
}

struct Restarting(Props, Sender<ActorRef>);

impl Actor for Restarting {
    fn pre_start(&mut self, ctx: &mut ActorContext) {
        self.1.send(ctx.actor_of(self.0.clone()).unwrap()).unwrap();
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        OneForOneStrategy::new(3, |_: &Throwable| Directive::Restart).into()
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
