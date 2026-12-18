// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala, actor-tests/src/test/scala/org/apache/pekko/actor/ActorRefSpec.scala and actor-tests/src/test/scala/org/apache/pekko/actor/SupervisorHierarchySpec.scala (Apache-2.0).
//! `ActorInitializationException.getActor`, subtypes included, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{RunningSystem, wait_until};
use jvm_view::Jvm;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::supervision::{Directive, OneForOneStrategy, SupervisorStrategy};
use rakka_actor::dispatch::message_queue::{MailboxType, MessageQueue, UnboundedMailbox};
use rakka_actor::dispatch::queue_semantics::MessageQueueSemantics;
use rakka_actor::event::{Channel, ErrorEvent};

fn next<T>(receiver: &Receiver<T>) -> T {
    receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("sent")
}

/// Passes on the cause of every published `Error`.
struct Causes(Sender<Jvm>);
impl Actor for Causes {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(error) = msg.downcast_ref::<ErrorEvent>() {
            self.0.send(jvm_view::cause(error)).unwrap();
        }
        Ok(Handled::Yes)
    }
}

fn published_causes(system: &RunningSystem) -> Receiver<Jvm> {
    let (causes, published) = channel();
    let listener = system
        .actor_of(Props::new(move || Causes(causes.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    published
}

/// The next published cause of `class` (the others are reports of the same failures).
fn next_of(published: &Receiver<Jvm>, class: &str) -> Jvm {
    loop {
        let cause = next(published);
        if cause.class() == class {
            return cause;
        }
    }
}

const INITIALIZATION: &str = "org.apache.pekko.actor.ActorInitializationException";

struct FailsToStart;
impl Actor for FailsToStart {
    fn pre_start(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        throw(Throwable::new("java.lang.IllegalStateException", None));
    }
}

struct NeedsABoundedQueue;
impl Actor for NeedsABoundedQueue {
    fn required_message_queue() -> Option<MessageQueueSemantics> {
        Some(MessageQueueSemantics::BOUNDED)
    }
}

struct NoMailbox;
impl MailboxType for NoMailbox {
    fn create(&self, _: &ActorRef) -> Box<dyn MessageQueue> {
        throw(Throwable::illegal_state("no mailbox"));
    }
}

struct Silent;
impl Actor for Silent {}

/// `ActorRefSpec` "insert its path in a ActorInitializationException" (`:277-286`), for the three ways a creation fails.
#[test]
fn a_creation_failure_names_the_actor_that_could_not_be_made() {
    let system = RunningSystem::create("t-payload-init");
    let published = published_causes(&system);
    let named = |props, name| system.actor_of_named(props, name).unwrap();
    let cases = [
        (Props::new(|| FailsToStart), "failingActor"),
        (
            Props::new(|| NeedsABoundedQueue).with_mailbox(UnboundedMailbox),
            "unmet",
        ),
        (Props::new(|| Silent).with_mailbox(NoMailbox), "noMailbox"),
    ];
    for (props, name) in cases {
        let actor = named(props, name);

        let failure = next_of(&published, INITIALIZATION);

        assert_eq!(failure.actor(), Some(&actor), "{name}");
        let path = format!("/user/{name}:");
        assert!(failure.message().unwrap().contains(&path), "{failure}");
        assert_eq!(failure.dead(), None, "{name}");
        // like the exception's own field, it is part of the value
        assert_ne!(
            failure,
            Jvm::from(&Throwable::new(INITIALIZATION, failure.message()))
        );
    }
}

/// A child whose restart fails where `hook` says: in `preRestart`, or in `postRestart`.
struct Fragile(&'static str);
impl Actor for Fragile {
    fn pre_restart(
        &mut self,
        _: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        if self.0 == "preRestart" {
            throw(Throwable::illegal_state("preRestart"));
        }
        Ok(())
    }
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        if self.0 == "postRestart" {
            throw(Throwable::illegal_state("postRestart"));
        }
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<&str>() {
            throw(Throwable::illegal_state("asked to fail"));
        }
        Ok(Handled::Yes)
    }
}

/// Says when it is dropped.
struct DropSignal(Sender<()>);
impl Drop for DropSignal {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

/// Its `postStop` waits for the gate.
struct Slow(Arc<Mutex<Receiver<()>>>);
impl Actor for Slow {
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        next(&self.0.lock().unwrap());
        Ok(())
    }
}

/// Says when it is stopped.
struct SaysItStopped(Sender<()>);
impl Actor for SaysItStopped {
    fn post_stop(&mut self, _: &mut ActorContext) -> Result<(), Failure> {
        self.0.send(()).unwrap();
        Ok(())
    }
}

/// Fails on a message; its `postRestart` fails the restart, leaving a child that is still stopping and one that only the
/// stop of this actor ends.
struct FailsRestartWithAChildStopping {
    gate: Arc<Mutex<Receiver<()>>>,
    stopped: Sender<()>,
    /// held by the props too, so it is dropped with the cell
    _released: Arc<DropSignal>,
}
impl Actor for FailsRestartWithAChildStopping {
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        let (gate, stopped) = (self.gate.clone(), self.stopped.clone());
        let slow = ctx
            .actor_of(Props::new(move || Slow(gate.clone())))
            .unwrap();
        ctx.stop(&slow);
        ctx.actor_of(Props::new(move || SaysItStopped(stopped.clone())))
            .unwrap();
        throw(Throwable::illegal_state("postRestart"));
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        throw(Throwable::illegal_state("asked to fail"));
    }
}

enum Order {
    Spawn(Props, Sender<ActorRef>),
    Stop(ActorRef),
}

/// Restarts whatever fails and says that it decided.
struct Restarting(Sender<String>);
impl Actor for Restarting {
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let decided = self.0.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            decided.send(Jvm::of(cause).class().to_owned()).unwrap();
            Directive::Restart
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        match msg.downcast_ref::<Order>() {
            Some(Order::Spawn(props, born)) => {
                born.send(ctx.actor_of(props.clone()).unwrap()).unwrap();
            }
            Some(Order::Stop(child)) => ctx.stop(child),
            None => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

/// A `Recreate` that waits for children keeps its cause, which names the actor itself: stopping the actor meanwhile lets
/// go of it, or the cell would keep itself alive.
#[test]
fn an_actor_stopped_while_its_restart_waits_for_children_is_released() {
    let system = RunningSystem::create("t-payload-release");
    let (decided, decisions) = channel();
    let supervisor = system
        .actor_of(Props::new(move || Restarting(decided.clone())))
        .unwrap();
    let (open, gate) = channel();
    let (released, dropped) = channel();
    let (stopped, others_stopped) = channel();
    let gate = Arc::new(Mutex::new(gate));
    let signal = Arc::new(DropSignal(released));
    let props = Props::new(move || FailsRestartWithAChildStopping {
        gate: gate.clone(),
        stopped: stopped.clone(),
        _released: signal.clone(),
    });
    let (born, child) = channel();
    supervisor.tell(Order::Spawn(props, born), None);
    let child = next(&child);

    child.tell("fail", None);
    assert_eq!(next(&decisions), "java.lang.IllegalStateException");
    assert_eq!(
        next(&decisions),
        "org.apache.pekko.actor.PostRestartException"
    );
    // queued behind that decision: the `Recreate` reaches the child before the stop does
    supervisor.tell(Order::Stop(child.clone()), None);
    // the child has begun to stop, so the `Recreate` before that found the gated child still there
    next(&others_stopped);
    open.send(()).unwrap();
    wait_until("the child to stop", || child.is_terminated());
    drop(child);

    next(&dropped);
}

/// `SupervisorHierarchySpec.scala:266` (`PostRestartException(\`self\`, ..)`), and the same fields of `PreRestartException`.
#[test]
fn the_exceptions_of_a_failed_restart_name_the_actor_that_restarted() {
    for (hook, class) in [
        ("preRestart", "org.apache.pekko.actor.PreRestartException"),
        ("postRestart", "org.apache.pekko.actor.PostRestartException"),
    ] {
        let system = RunningSystem::create("t-payload-restart");
        let published = published_causes(&system);
        let child = system.actor_of(Props::new(move || Fragile(hook))).unwrap();

        child.tell("fail", None);

        let failure = next_of(&published, class);

        assert_eq!(failure.actor(), Some(&child), "{hook}");
        let asked = Jvm::from(&Throwable::illegal_state("asked to fail"));
        assert_eq!(failure.original_cause(), Some(&asked), "{hook}");
    }
}
