// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala and actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala (Apache-2.0).
//! `Props::new_with_context`: what an actor does with its context in its constructor (Q-CELL-8, AC-CELL-002.1), with real actors.
//! The behaviour asserted is the one of `ActorCell.create` and `FaultHandling.finishRecreate`, recorded from Pekko 2.0.0 in the
//! `cc-*` cases.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{RunningSystem, path_of};
use jvm_view::Thrown;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props, ReceiveTimeout};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// Records its hooks and messages under `label`; fails on "boom".
struct Recorder {
    label: &'static str,
    log: Sender<String>,
}

impl Recorder {
    fn props(label: &'static str, log: &Sender<String>) -> Props {
        let log = log.clone();
        Props::new(move || Recorder {
            label,
            log: log.clone(),
        })
    }
    fn record(&self, event: &str) {
        self.log.send(format!("{}:{event}", self.label)).unwrap();
    }
}

impl Actor for Recorder {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.record("pre-start");
        Ok(())
    }
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.record("post-stop");
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.record("post-restart");
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(text) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No);
        };
        self.record(text);
        if *text == "boom" {
            return Err(Thrown::illegal_state("boom").raised());
        }
        Ok(Handled::Yes)
    }
}

/// What the constructor of a [`Parent`] saw in its context.
struct Constructed {
    myself: ActorRef,
    sender: ActorRef,
    kid: ActorRef,
    looked_up: Option<ActorRef>,
    children: Vec<ActorRef>,
}

/// An actor that has the child its constructor made. Fails on "boom"; answers its children to "children".
struct Parent {
    kid: ActorRef,
    keeps_children: bool,
    decides: Directive,
    children: Sender<Vec<ActorRef>>,
}

impl Actor for Parent {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let decides = self.decides;
        OneForOneStrategy::new(-1, move |_: &Failure| decides).into()
    }
    fn pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        reason: &Failure,
        m: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        if !self.keeps_children {
            rakka_actor::actor::props::default_pre_restart(self, ctx, reason, m)?;
        }
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<&str>() {
            Some(&"boom") => return Err(Thrown::illegal_state("boom").raised()),
            Some(&"children") => self.children.send(ctx.children()).unwrap(),
            Some(&"kid") => self.children.send(vec![self.kid.clone()]).unwrap(),
            _ => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

#[derive(Clone, Copy)]
struct Shape {
    child_name: Option<&'static str>,
    keeps_children: bool,
    decides: Directive,
}

const NAMED_CHILD: Shape = Shape {
    child_name: Some("kid"),
    keeps_children: false,
    decides: Directive::Restart,
};

struct Observed {
    log: Receiver<String>,
    constructed: Receiver<Constructed>,
    children: Receiver<Vec<ActorRef>>,
}

/// Props of a [`Parent`] whose constructor makes a [`Recorder`] and tells it "early".
fn parent(shape: Shape) -> (Props, Observed) {
    let (log, logged) = channel();
    let (constructed, constructions) = channel();
    let (children, answered) = channel();
    let instances = AtomicUsize::new(0);
    let props = Props::new_with_context(move |ctx| {
        let label = ["first", "second"][instances.fetch_add(1, Ordering::SeqCst).min(1)];
        let child = Recorder::props(label, &log);
        let kid = match shape.child_name {
            Some(name) => ctx.actor_of_named(child, name),
            None => ctx.actor_of(child),
        }
        .unwrap();
        kid.tell("early", None);
        let seen = Constructed {
            myself: ctx.self_ref(),
            sender: ctx.sender(),
            kid: kid.clone(),
            looked_up: ctx.child(kid.path().name()),
            children: ctx.children(),
        };
        constructed.send(seen).unwrap();
        Parent {
            kid,
            keeps_children: shape.keeps_children,
            decides: shape.decides,
            children: children.clone(),
        }
    });
    let observed = Observed {
        log: logged,
        constructed: constructions,
        children: answered,
    };
    (props, observed)
}

/// The next `count` entries of the log.
fn entries(log: &Receiver<String>, count: usize) -> Vec<String> {
    (0..count).map(|_| next(log)).collect()
}

/// The context is the one of the actor being created, and the child is registered under it before the constructor returns. The
/// child gets `Create` before what the constructor told it.
#[test]
fn a_constructor_sees_its_own_actor_and_registers_the_child_it_makes() {
    let system = RunningSystem::create("t-ctor-registers");
    let (props, observed) = parent(NAMED_CHILD);

    let actor = system.actor_of_named(props, "p").unwrap();
    let seen = next(&observed.constructed);

    assert_eq!(seen.myself, actor);
    assert_eq!(seen.sender, system.dead_letters());
    assert_eq!(path_of(&seen.kid), "pekko://t-ctor-registers/user/p/kid");
    assert_eq!(seen.kid.path().parent(), *actor.path());
    assert_eq!(seen.looked_up.as_ref(), Some(&seen.kid));
    assert_eq!(seen.children, std::slice::from_ref(&seen.kid));
    assert_eq!(
        entries(&observed.log, 2),
        ["first:pre-start", "first:early"]
    );
    actor.tell("children", None);
    assert_eq!(next(&observed.children), [seen.kid]);
}

/// The failure of a child made by the constructor is decided by that actor's strategy.
#[test]
fn a_child_made_by_the_constructor_is_supervised_by_that_actor() {
    let system = RunningSystem::create("t-ctor-supervises");
    let shape = Shape {
        decides: Directive::Resume,
        ..NAMED_CHILD
    };
    let (props, observed) = parent(shape);
    let _actor = system.actor_of(props).unwrap();
    let kid = next(&observed.constructed).kid;

    kid.tell("boom", None);
    kid.tell("after", None);

    // `Resume`: the same instance carries on, so neither `post-stop` nor `post-restart`
    let expected = [
        "first:pre-start",
        "first:early",
        "first:boom",
        "first:after",
    ];
    assert_eq!(entries(&observed.log, 4), expected);
}

/// The child is stopped by the restart and, once it is gone, the new constructor takes its name again.
#[test]
fn a_restart_stops_the_child_and_the_new_constructor_takes_its_name_again() {
    let system = RunningSystem::create("t-ctor-restart");
    let (props, observed) = parent(NAMED_CHILD);
    let actor = system.actor_of(props).unwrap();
    let first = next(&observed.constructed);
    assert_eq!(
        entries(&observed.log, 2),
        ["first:pre-start", "first:early"]
    );

    actor.tell("boom", None);
    let second = next(&observed.constructed);

    // the old child is gone before the new one exists
    let expected = ["first:post-stop", "second:pre-start", "second:early"];
    assert_eq!(entries(&observed.log, 3), expected);
    assert_eq!(second.myself, actor);
    assert_eq!(second.kid.path(), first.kid.path());
    assert_ne!(second.kid, first.kid, "a new incarnation");
    assert_eq!(second.children, std::slice::from_ref(&second.kid));
}

/// Only the children that were there before the new constructor ran are restarted.
#[test]
fn a_restart_does_not_restart_the_child_the_new_constructor_makes() {
    let system = RunningSystem::create("t-ctor-keeps");
    let shape = Shape {
        child_name: None,
        keeps_children: true,
        ..NAMED_CHILD
    };
    let (props, observed) = parent(shape);
    let actor = system.actor_of(props).unwrap();
    let first = next(&observed.constructed);
    assert_eq!(
        entries(&observed.log, 2),
        ["first:pre-start", "first:early"]
    );

    actor.tell("boom", None);
    let second = next(&observed.constructed);
    assert_eq!(second.children, [first.kid.clone(), second.kid.clone()]);

    // two actors, so their lines are not ordered against each other
    let mut after = entries(&observed.log, 4);
    after.sort();
    // the survivor runs the default `pre_restart` (`post-stop`) and its `post_restart`; the new child only starts
    let expected = [
        "first:post-restart",
        "first:post-stop",
        "second:early",
        "second:pre-start",
    ];
    assert_eq!(after, expected);
}

/// What the oracle cannot say: a Rust panic that carries no `Thrown` (Q-X-5, Q-CELL-9) cleans up like a thrown one (cc-fail-stops).
#[test]
fn a_panic_in_the_factory_after_it_made_a_child_stops_the_child_with_the_actor() {
    let system = RunningSystem::create("t-ctor-panics");
    let (log, logged) = channel();

    let actor = system
        .actor_of(Props::new_with_context(move |ctx| -> Recorder {
            ctx.actor_of(Recorder::props("kid", &log)).unwrap();
            panic!("a factory that cannot finish")
        }))
        .unwrap();

    assert_eq!(entries(&logged, 2), ["kid:pre-start", "kid:post-stop"]);
    common::wait_until("the actor to terminate", || actor.is_terminated());
}

/// `setReceiveTimeout` in the constructor starts to count once the actor has been created.
#[test]
fn a_receive_timeout_set_in_the_constructor_arrives() {
    struct Idle(Sender<Duration>);
    impl Actor for Idle {
        fn receive(
            &mut self,
            ctx: &mut ActorContext,
            msg: &AnyMessage,
        ) -> Result<Handled, Failure> {
            let Some(idle) = msg.downcast_ref::<ReceiveTimeout>() else {
                return Ok(Handled::No);
            };
            ctx.set_receive_timeout(None);
            self.0.send(idle.timeout).unwrap();
            Ok(Handled::Yes)
        }
    }
    let system = RunningSystem::create("t-ctor-receive-timeout");
    let (timed_out, received) = channel();

    let _actor = system
        .actor_of(Props::new_with_context(move |ctx| {
            ctx.set_receive_timeout(Some(Duration::from_millis(20)));
            Idle(timed_out.clone())
        }))
        .unwrap();

    assert_eq!(next(&received), Duration::from_millis(20));
}
