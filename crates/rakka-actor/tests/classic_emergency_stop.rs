// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:214-245 and actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-147,226-228 (Apache-2.0).
//! The emergency stop: the handling of a failure fails itself. "p" fails with a child "a" that has terminated and is still
//! listed, so the `Suspend` sent to it becomes a `DeadLetter`, and the user queue of a `DeadLetter` subscriber throws
//! something whose own disposal throws. Expected values: Pekko 2.0.0, `cases/scenario-emergency-stop.jsonl`, where the same
//! queue throws a `NoStackTrace` exception whose `getMessage` throws. The payload is pathological on purpose: it gets in
//! through the public `MessageQueue` SPI, and it works only because the cell does not guard the disposal of a payload that
//! a disposal raised.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{Gate, RunningSystem, snapshot_of, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Props};
use rakka_actor::actor::supervision::{OneForOneStrategy, SupervisorStrategy, default_decider};
use rakka_actor::dispatch::Terminated;
use rakka_actor::dispatch::message_queue::{Envelope, MailboxType, MessageQueue, UnboundedMailbox};
use rakka_actor::event::{Channel, DeadLetter, ErrorEvent};

type Log = Arc<Mutex<Vec<String>>>;

fn note(log: &Log, line: impl Into<String>) {
    log.lock().unwrap().push(line.into());
}

/// A panic payload whose disposal panics: with another payload like itself, then with the exception of the report.
struct Unreportable(u32);
impl Drop for Unreportable {
    fn drop(&mut self) {
        if self.0 > 0 {
            std::panic::resume_unwind(Box::new(Unreportable(self.0 - 1)));
        }
        throw(Throwable::illegal_state("unreportable"));
    }
}

/// Refuses the `DeadLetter` of a message sent to "a", with an [`Unreportable`].
struct Refusing(Box<dyn MessageQueue>);
impl MessageQueue for Refusing {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        let to_a = envelope
            .message
            .downcast_ref::<DeadLetter>()
            .is_some_and(|dead| dead.recipient.path().name() == "a");
        if to_a {
            std::panic::resume_unwind(Box::new(Unreportable(1)));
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

struct RefusingMailbox;
impl MailboxType for RefusingMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(Refusing(UnboundedMailbox.create()))
    }
}

struct Ignores;
impl Actor for Ignores {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> bool {
        true
    }
}

/// Opens the gate when "a" is gone, and logs the end of "p".
struct Watcher(Log, Arc<Gate>);
impl Actor for Watcher {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> bool {
        if let Some(watched) = msg.downcast_ref::<ActorRef>() {
            ctx.watch(watched);
            note(&self.0, format!("watching {}", watched.path().name()));
        } else if let Some(t) = msg.downcast_ref::<Terminated>() {
            if t.actor.path().name() == "a" {
                self.1.release();
            } else {
                note(&self.0, "p terminated");
            }
        }
        true
    }
}

struct Child(Log);
impl Actor for Child {
    fn post_stop(&mut self, ctx: &mut ActorContext) {
        let name = ctx.self_ref().path().name().to_owned();
        note(&self.0, format!("post-stop {name}"));
    }
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> bool {
        true
    }
}

/// "p": two children; on "boom" it stops "a", waits until it is gone (still listed: p is busy) and throws `thrown`.
struct Failing {
    thrown: Throwable,
    log: Log,
    a_gone: Arc<Gate>,
    watcher: ActorRef,
}
impl Actor for Failing {
    fn pre_start(&mut self, ctx: &mut ActorContext) {
        for name in ["a", "b"] {
            let log = self.log.clone();
            let child = ctx
                .actor_of_named(Props::new(move || Child(log.clone())), name)
                .unwrap();
            if name == "a" {
                self.watcher.tell(child, None);
            }
        }
        self.watcher.tell(ctx.self_ref(), None);
    }
    /// `post-stop-children` and `post-stop-spawn` of the recorded case.
    fn post_stop(&mut self, ctx: &mut ActorContext) {
        note(&self.log, "post-stop p");
        let mut names: Vec<String> = ctx
            .children()
            .iter()
            .map(|child| child.path().name().to_owned())
            .collect();
        names.sort();
        note(&self.log, format!("post-stop p sees {names:?}"));
        let late = ctx.actor_of_named(Props::new(|| Ignores), "late");
        let outcome = late.map(|_| "created").map_err(|e| e.to_string());
        note(&self.log, format!("post-stop p spawns: {outcome:?}"));
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> bool {
        if *msg.downcast_ref::<&str>().unwrap() == "boom" {
            let a = ctx.children().into_iter().find(|c| c.path().name() == "a");
            ctx.stop(&a.unwrap());
            self.a_gone.hold_until_released();
            throw(self.thrown.clone());
        }
        note(&self.log, "received after the failure");
        true
    }
}

/// The parent of "p": it logs every cause its decider is asked about.
struct Guardian(Props, Log);
impl Actor for Guardian {
    fn pre_start(&mut self, ctx: &mut ActorContext) {
        ctx.actor_of_named(self.0.clone(), "p").unwrap();
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let log = self.1.clone();
        OneForOneStrategy::new(-1, move |cause: &Throwable| {
            note(&log, format!("decided {}", cause.class()));
            default_decider(cause)
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> bool {
        for p in ctx.children() {
            p.tell_any(msg.clone(), None);
        }
        true
    }
}

struct Errors(Log);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> bool {
        let error = msg.downcast_ref::<ErrorEvent>().unwrap();
        let message = error.message.as_deref().unwrap_or("null");
        let source = error.log_source.rsplit('/').next().unwrap();
        let source = source.split('#').next().unwrap();
        note(&self.0, format!("{source}|{}|{message}", error.cause));
        true
    }
}

const REPORT: &str =
    "p|java.lang.IllegalStateException: unreportable|emergency stop: exception in failure handling";

/// "p" fails with `thrown` and the report of the refused `Suspend` fails: what the actors did, sorted, and the errors.
fn fail_p_with(name: &str, thrown: Throwable) -> (Vec<String>, Vec<String>) {
    let system = RunningSystem::create(name);
    let (log, errors): (Log, Log) = Default::default();
    let a_gone = Arc::new(Gate::default());
    let sink = errors.clone();
    let listener = system
        .actor_of(Props::new(move || Errors(sink.clone())))
        .unwrap();
    system.event_stream().subscribe(&listener, Channel::Error);
    let refusing = system
        .actor_of(Props::new(|| Ignores).with_mailbox(RefusingMailbox))
        .unwrap();
    system
        .event_stream()
        .subscribe(&refusing, Channel::DeadLetter);
    let (seen, gate) = (log.clone(), a_gone.clone());
    let watcher = system
        .actor_of(Props::new(move || Watcher(seen.clone(), gate.clone())))
        .unwrap();
    let (seen, gate) = (log.clone(), a_gone.clone());
    let p = Props::new(move || Failing {
        thrown: thrown.clone(),
        log: seen.clone(),
        a_gone: gate.clone(),
        watcher: watcher.clone(),
    });
    let seen = log.clone();
    let g = system
        .actor_of(Props::new(move || Guardian(p.clone(), seen.clone())))
        .unwrap();
    wait_until("both watches", || snapshot_of(&log).len() == 2);
    log.lock().unwrap().clear();

    g.tell("boom", None);
    g.tell("ping", None);

    wait_until("p to be gone", || {
        let seen = snapshot_of(&log);
        ["p terminated", "post-stop p", "post-stop b"]
            .iter()
            .all(|line| seen.iter().any(|l| l == line))
    });
    wait_until("the report", || !snapshot_of(&errors).is_empty());
    common::settle_for_absence();
    let mut seen = snapshot_of(&log);
    seen.sort();
    (seen, snapshot_of(&errors))
}

/// No decision (the failure never reaches the parent), no further message, every child stopped and "p" terminated.
/// `postStop` of "p" still sees both children and can create one more.
const STOPPED: [&str; 6] = [
    "p terminated",
    "post-stop a",
    "post-stop b",
    "post-stop p",
    r#"post-stop p sees ["a", "b"]"#,
    r#"post-stop p spawns: Ok("created")"#,
];

#[test]
fn a_failure_whose_handling_fails_stops_the_actor_and_its_children() {
    let thrown = Throwable::new("test.Quiet", Some("boom"))
        .with_superclasses(["scala.util.control.NoStackTrace"]);
    let (seen, errors) = fail_p_with("emergency-stop", thrown);
    assert_eq!(seen, STOPPED);
    let expected = format!("{REPORT} for class test.Quiet (test.Quiet: boom)");
    assert_eq!(errors, [expected]);
}

#[test]
fn an_interrupted_receive_can_end_in_the_emergency_stop() {
    let thrown = Throwable::new("java.lang.InterruptedException", Some("boom"));
    let (seen, errors) = fail_p_with("emergency-interrupted", thrown);
    assert_eq!(seen, STOPPED);
    // Pekko goes on with a JVM stack trace, which has no counterpart (Q-SUP-14): only what comes before it is compared
    let expected = format!("{REPORT} for class java.lang.InterruptedException");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with(&expected), "{errors:?}");
}
