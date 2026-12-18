// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:124-153 (Apache-2.0).
//! `faultSuspend` and `faultResume` send to the children. "p" processes them while its child "a" has terminated and is
//! still listed, so what is sent to "a" becomes a `DeadLetter`, and the user queue of a `DeadLetter` subscriber runs on the
//! thread of "p", in the middle of the sends. "top" supervises "g", which supervises "p": a failure of "g" suspends "p" and
//! the `Resume` that "top" decides resumes it.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{Gate, RunningSystem, settle_for_absence, snapshot_of, wait_until};
use jvm_view::Jvm;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::selection::ActorSelection;
use rakka_actor::actor::supervision::{
    AllForOneStrategy, Directive, OneForOneStrategy, SupervisorStrategy,
};
use rakka_actor::dispatch::message_queue::{Envelope, MailboxType, MessageQueue, UnboundedMailbox};
use rakka_actor::dispatch::{Failed, Terminated};
use rakka_actor::event::{Channel, DeadLetter, ErrorEvent};

/// What the actors and the test share.
#[derive(Default)]
struct World {
    log: Arc<Mutex<Vec<String>>>,
    /// "p", "a", "b" and "g", as each one starts
    refs: Mutex<Vec<ActorRef>>,
    /// holds "p" in its turn while its system messages pile up
    p_busy: Gate,
    a_gone: Gate,
    /// holds the decision of "top" about the failure of "g"
    top_deciding: Gate,
    /// how many `DeadLetter`s of messages to "a" the subscriber has seen
    dead_to_a: AtomicU32,
    /// the supervisors restart instead of resuming; "p" then keeps its children and waits in `preRestart`
    restarting: AtomicBool,
    /// "p" is all-for-one and restarts, holding its decision behind `top_deciding`
    p_restarts_all: AtomicBool,
}

impl World {
    fn note(&self, line: impl Into<String>) {
        self.log.lock().unwrap().push(line.into());
    }
    fn actor(&self, name: &str) -> ActorRef {
        let refs = self.refs.lock().unwrap();
        refs.iter()
            .find(|r| r.path().name() == name)
            .unwrap()
            .clone()
    }
    fn wait_for(&self, line: &str) {
        wait_until(line, || snapshot_of(&self.log).iter().any(|l| l == line));
    }
}

/// What the subscriber's queue does when it gets the `nth` `DeadLetter` of a message to "a".
struct OnDeadLetter {
    world: Arc<World>,
    nth: u32,
    run: Arc<dyn Fn() + Send + Sync>,
}

struct HookedQueue(Box<dyn MessageQueue>, Arc<OnDeadLetter>);
impl MessageQueue for HookedQueue {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        let to_a = envelope
            .message
            .downcast_ref::<DeadLetter>()
            .is_some_and(|dead| dead.recipient.path().name() == "a");
        if to_a && self.1.world.dead_to_a.fetch_add(1, Ordering::SeqCst) + 1 == self.1.nth {
            (self.1.run)();
        }
        self.0.enqueue(receiver, envelope)
    }
    fn dequeue(&self) -> Option<Envelope> {
        self.0.dequeue()
    }
    fn number_of_messages(&self) -> usize {
        self.0.number_of_messages()
    }
    fn has_messages(&self) -> bool {
        self.0.has_messages()
    }
    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue) {
        self.0.clean_up(owner, dead_letters);
    }
}

struct HookedMailbox(Arc<OnDeadLetter>);
impl MailboxType for HookedMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(HookedQueue(UnboundedMailbox.create(), self.0.clone()))
    }
}

/// An actor of the tree: it starts `children`, in order, and logs the messages it processes.
#[derive(Clone)]
struct Node {
    world: Arc<World>,
    children: Vec<&'static str>,
}

impl Node {
    fn props(world: &Arc<World>, name: &str) -> Props {
        let children = match name {
            "top" => vec!["g"],
            "g" => vec!["p"],
            "p" => vec!["a", "b"],
            _ => vec![],
        };
        let node = Node {
            world: world.clone(),
            children,
        };
        Props::new(move || node.clone())
    }
}

impl Actor for Node {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.world.refs.lock().unwrap().push(ctx.self_ref());
        for name in &self.children {
            let props = Node::props(&self.world, name);
            ctx.actor_of_named(props, name).unwrap();
        }
        Ok(())
    }
    /// "top" holds its decision; both "top" and "g" log the failure and resume.
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (world, name) = (self.world.clone(), self.children.first().copied());
        if name == Some("a") && world.p_restarts_all.load(Ordering::SeqCst) {
            return AllForOneStrategy::new(-1, move |_: &Failure| {
                world.top_deciding.hold_until_released();
                Directive::Restart
            })
            .into();
        }
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            if name == Some("g") {
                world.top_deciding.hold_until_released();
            }
            world.note(format!(
                "decided {}: {}",
                name.unwrap(),
                Jvm::of(cause).class()
            ));
            if world.restarting.load(Ordering::SeqCst) {
                Directive::Restart
            } else {
                Directive::Resume
            }
        })
        .into()
    }
    /// Keeps the children, so that they survive the restart.
    fn pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        _: &Failure,
        _: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        if ctx.self_ref().path().name() == "p" {
            self.world.p_busy.hold_until_released();
        }
        Ok(())
    }
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        let name = ctx.self_ref().path().name().to_owned();
        self.world.note(format!("{name} restarted"));
        Ok(())
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(command) = msg.downcast_ref::<&str>() else {
            return Ok(Handled::No);
        };
        let name = ctx.self_ref().path().name().to_owned();
        match *command {
            "fail" => throw(Throwable::illegal_state("g")),
            "block" => self.world.p_busy.hold_until_released(),
            "stop a once released" => {
                self.world.p_busy.hold_until_released();
                ctx.stop(&self.world.actor("a"));
                self.world.a_gone.hold_until_released();
            }
            other => self.world.note(format!("{name} {other}")),
        }
        Ok(Handled::Yes)
    }
}

struct Watcher(Arc<World>);
impl Actor for Watcher {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(watched) = msg.downcast_ref::<ActorRef>() {
            ctx.watch(watched)?;
            self.0.note("watching");
        } else if msg.is::<Terminated>() {
            self.0.note("a terminated");
            self.0.a_gone.release();
        }
        Ok(Handled::Yes)
    }
}

/// Which system message sent to the dead "a" runs the hook.
#[derive(Clone, Copy, PartialEq)]
enum During {
    Suspend,
    Resume,
}

/// The tree, the subscriber that runs `hook` on the `nth` dead letter of "a", and the watcher of "a".
fn tree(
    system: &RunningSystem,
    world: &Arc<World>,
    nth: u32,
    hook: impl Fn() + Send + Sync + 'static,
) {
    let on_dead_letter = Arc::new(OnDeadLetter {
        world: world.clone(),
        nth,
        run: Arc::new(hook),
    });
    let props = Node::props(world, "subscriber").with_mailbox(HookedMailbox(on_dead_letter));
    let subscriber = system.actor_of(props).unwrap();
    system
        .event_stream()
        .subscribe(&subscriber, Channel::DeadLetter);
    let watching = world.clone();
    let watcher = system
        .actor_of(Props::new(move || Watcher(watching.clone())))
        .unwrap();
    system
        .actor_of_named(Node::props(world, "top"), "top")
        .unwrap();
    wait_until("the tree", || world.refs.lock().unwrap().len() == 6);
    watcher.tell(world.actor("a"), None);
    world.wait_for("watching");
}

/// Brings "p" to process `Suspend` (and `Resume`) with the dead "a" listed, running `hook` while it sends to "a"; then
/// "p" and "b" are told "ping".
fn suspend_and_resume_p(
    system: &RunningSystem,
    world: &Arc<World>,
    during: During,
    hook: impl Fn() + Send + Sync + 'static,
) {
    let nth = if during == During::Suspend { 1 } else { 2 };
    tree(system, world, nth, hook);
    world.actor("p").tell("stop a once released", None);
    wait_until("p to be busy", || world.p_busy.entered());
    world.actor("g").tell("fail", None);
    // "g" has sent `Suspend` to "p" by the time "top" decides about it
    wait_until("top to decide", || world.top_deciding.entered());
    if during == During::Resume {
        world.top_deciding.release();
        world.actor("g").tell("echo", None);
        world.wait_for("g echo"); // its `Resume` to "p" is queued
    }
    world.p_busy.release();
    wait_until("the hook", || {
        world.dead_to_a.load(Ordering::SeqCst) >= on_dead_letter_count(during)
    });
    world.top_deciding.release();
    world.actor("p").tell("ping", None);
    world.actor("b").tell("ping", None);
}

fn on_dead_letter_count(during: During) -> u32 {
    if during == During::Suspend { 1 } else { 2 }
}

/// The queue sends through a selection to "b", a child of "p": the lookup reads the children of "p" on the thread of "p".
/// Nothing here throws. In Pekko the children are an immutable value that anyone may read.
fn queue_reaches_a_child_of_p(name: &str, during: During) {
    let system = RunningSystem::create(name);
    let world = Arc::new(World::default());
    let selection: Arc<OnceLock<ActorSelection>> = Arc::default();
    let to_b = selection.clone();
    selection.get_or_init(|| system.actor_selection("/user/top/g/p/b").unwrap());
    suspend_and_resume_p(&system, &world, during, move || {
        to_b.get().unwrap().tell("from the queue", None);
    });
    for line in ["b from the queue", "p ping", "b ping"] {
        world.wait_for(line);
    }
}

#[test]
fn a_queue_may_reach_a_child_of_an_actor_that_is_suspending_its_children() {
    queue_reaches_a_child_of_p("reentrant-suspend", During::Suspend);
}

#[test]
fn a_queue_may_reach_a_child_of_an_actor_that_is_resuming_its_children() {
    queue_reaches_a_child_of_p("reentrant-resume", During::Resume);
}

/// A panic payload whose disposal panics: with another payload like itself, then with the exception of the report. As in
/// `classic_emergency_stop`, it is pathological on purpose: no ordinary failure of user code is known to escape a send, and
/// it escapes only because the cell does not guard the disposal of a payload that a disposal raised.
struct Unreportable(u32);
impl Drop for Unreportable {
    fn drop(&mut self) {
        if self.0 > 0 {
            std::panic::resume_unwind(Box::new(Unreportable(self.0 - 1)));
        }
        throw(Throwable::illegal_state("unreportable"));
    }
}

/// The send of "p" to "a" throws: "p" handles that as a failure of its own, and its supervisor decides about it
/// (`ActorCell.scala:542-544`). Expected values: `fp-suspend-send-fails` and `fp-resume-send-fails`.
fn a_send_of_p_fails(name: &str, during: During) -> (RunningSystem, Arc<World>) {
    let system = RunningSystem::create(name);
    let world = Arc::new(World::default());
    suspend_and_resume_p(&system, &world, during, || {
        std::panic::resume_unwind(Box::new(Unreportable(1)));
    });
    world.wait_for("decided p: java.lang.IllegalStateException");
    world.wait_for("p ping");
    settle_for_absence();
    (system, world)
}

#[test]
fn a_suspend_that_cannot_be_sent_fails_the_actor_and_leaves_nobody_suspended() {
    let (_system, world) = a_send_of_p_fails("failing-suspend", During::Suspend);
    world.wait_for("b ping");
}

/// The `Resume` never reached "b", the failure handling suspended it once more and the one later `Resume` takes off only
/// one of the two: as in Pekko, "b" stays suspended (`fp-resume-send-fails`). Q-SUP-15 (accepted with changes) keeps
/// parity for now: a permanent suspension is a risk, not a desired behaviour nor a general exclusion.
#[test]
fn a_resume_that_cannot_be_sent_fails_the_actor_and_leaves_the_unreached_child_suspended() {
    let (_system, world) = a_send_of_p_fails("failing-resume", During::Resume);
    assert!(!snapshot_of(&world.log).iter().any(|line| line == "b ping"));
}

/// "b" fails and "a" terminates while "p" decides, all-for-one, to restart: the `Suspend` it sends to "a" first throws. The
/// `Failed` of "b" is still the current message of "p", so "b" is the perpetrator: it is not suspended again and the `Resume`
/// that "g" decides reaches it (`FaultHandling.scala:220-224,306`). Expected values:
/// `fp-system-message-failure-keeps-the-perpetrator`.
#[test]
fn a_system_message_that_throws_after_a_failed_child_does_not_suspend_that_child_again() {
    let system = RunningSystem::create("failing-restart-decision");
    let world = Arc::new(World::default());
    world.p_restarts_all.store(true, Ordering::SeqCst);
    tree(&system, &world, 1, || {
        std::panic::resume_unwind(Box::new(Unreportable(1)));
    });
    world.actor("b").tell("fail", None);
    wait_until("p to decide", || world.top_deciding.entered());
    system.stop(&world.actor("a")); // "a" is gone while "p" cannot hear of it
    world.a_gone.hold_until_released();
    world.top_deciding.release();
    world.wait_for("decided p: java.lang.IllegalStateException");
    world.actor("b").tell("ping", None);
    world.actor("p").tell("ping", None);
    world.wait_for("p ping");
    world.wait_for("b ping");
}

/// "top" > "g" > "p" > "c". "p" escalates the failure of "c"; "g" restarts "p" which, in `preRestart`, keeps "c" and sends
/// the escalated `Failed` to itself. The new instance throws on that message, "g" escalates it and "top" holds its decision.
#[derive(Clone)]
struct Forwarding {
    world: Arc<World>,
    name: &'static str,
}

impl Forwarding {
    fn props(world: &Arc<World>, name: &'static str) -> Props {
        let actor = Forwarding {
            world: world.clone(),
            name,
        };
        Props::new(move || actor.clone())
    }
}

impl Actor for Forwarding {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        self.world.refs.lock().unwrap().push(ctx.self_ref());
        let child = match self.name {
            "top" => "g",
            "g" => "p",
            "p" => "c",
            _ => return Ok(()),
        };
        let props = Forwarding::props(&self.world, child);
        ctx.actor_of_named(props, child).unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let (world, name) = (self.world.clone(), self.name);
        OneForOneStrategy::new(-1, move |cause: &Failure| match name {
            "top" => {
                world.top_deciding.hold_until_released();
                Directive::Resume
            }
            "g" if Jvm::of(cause).message() == Some("boom") => Directive::Restart,
            _ => Directive::Escalate,
        })
        .into()
    }
    fn pre_restart(
        &mut self,
        ctx: &mut ActorContext,
        _: &Failure,
        message: Option<&AnyMessage>,
    ) -> Result<(), Failure> {
        if let Some(failed) = message.filter(|message| message.is::<Failed>()) {
            let me = ctx.self_ref();
            me.tell_any(failed.clone(), Some(me.clone()));
        }
        Ok(())
    }
    /// Not the default: "p" kept "c".
    fn post_restart(&mut self, _: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        self.world.note(format!("{} restarted", self.name));
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<Failed>() {
            throw(Throwable::illegal_state("failed"));
        }
        match msg.downcast_ref::<&str>() {
            Some(&"boom") => throw(Throwable::illegal_state("boom")),
            Some(other) => self.world.note(format!("{} {other}", self.name)),
            None => return Ok(Handled::No),
        }
        Ok(Handled::Yes)
    }
}

/// The sender of a `Failed` that is the current message is the perpetrator, not the child it names
/// (`FaultHandling.scala:221`): "p" sent this one itself, so "c" is suspended with it. Expected values:
/// `fp-forwarded-failed-has-no-perpetrator`.
#[test]
fn a_failed_that_an_actor_sent_to_itself_does_not_spare_the_child_it_names() {
    let system = RunningSystem::create("forwarded-failed");
    let world = Arc::new(World::default());
    system
        .actor_of_named(Forwarding::props(&world, "top"), "top")
        .unwrap();
    wait_until("the tree", || world.refs.lock().unwrap().len() == 4);
    let c = world.actor("c");
    c.tell("boom", None);
    wait_until("top to decide", || world.top_deciding.entered());
    world.wait_for("c restarted");
    c.tell("ping", None);
    settle_for_absence();
    assert!(!snapshot_of(&world.log).iter().any(|line| line == "c ping"));
    world.top_deciding.release();
    world.wait_for("c ping");
}

struct Errors(Arc<World>);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let error = msg.downcast_ref::<ErrorEvent>().unwrap();
        let message = jvm_view::message(error).unwrap_or_else(|| "null".to_owned());
        let message = message.split('#').next().unwrap();
        self.0
            .note(format!("error: {message}: {}", jvm_view::cause(error)));
        Ok(Handled::Yes)
    }
}

/// `finishRecreate` restarts each survivor on its own: one that cannot be told is reported and the others are restarted
/// (`FaultHandling.scala:292-297`). Expected values: `fp-restart-survivor-send-fails`.
#[test]
fn a_survivor_that_cannot_be_told_to_restart_does_not_leave_the_others_suspended() {
    let system = RunningSystem::create("failing-recreate");
    let world = Arc::new(World::default());
    world.restarting.store(true, Ordering::SeqCst);
    let errors = world.clone();
    let listener = system
        .actor_of(Props::new(move || Errors(errors.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    tree(&system, &world, 1, || {
        std::panic::resume_unwind(Box::new(Unreportable(1)));
    });
    world.actor("p").tell("fail", None);
    wait_until("preRestart of p", || world.p_busy.entered());
    system.stop(&world.actor("a")); // "a" is gone while "p" cannot hear of it
    world.a_gone.hold_until_released();
    world.p_busy.release();
    world.wait_for("b restarted");
    world.actor("p").tell("ping", None);
    world.actor("b").tell("ping", None);
    world.wait_for("p ping");
    world.wait_for("b ping");
    world.wait_for(
        "error: restarting Actor[pekko://failing-recreate/user/top/g/p/a: \
         java.lang.IllegalStateException: unreportable",
    );
}

/// `finishTerminate` is a chain of `finally` (`FaultHandling.scala:254-275`): handing a message left in the mailbox of "a" to
/// dead letters throws, and "p" is still told that "a" died. Otherwise "p" would wait for it for good, suspended, once it
/// stops. Expected values: `fp-dead-letter-fails-while-terminating`.
#[test]
fn a_dead_letter_that_cannot_be_published_while_terminating_does_not_leave_the_parent_waiting() {
    let system = RunningSystem::create("failing-terminate");
    let world = Arc::new(World::default());
    tree(&system, &world, 1, || {
        std::panic::resume_unwind(Box::new(Unreportable(1)));
    });
    let (a, p) = (world.actor("a"), world.actor("p"));
    a.tell("block", None);
    wait_until("a to be busy", || world.p_busy.entered());
    a.tell("left in the mailbox", None);
    system.stop(&a);
    world.p_busy.release();
    wait_until("the dead letter", || {
        world.dead_to_a.load(Ordering::SeqCst) >= 1
    });
    system.stop(&p);
    world.wait_for("a terminated"); // the watcher of "a" is told too
    wait_until("p to terminate", || p.is_terminated());
}
