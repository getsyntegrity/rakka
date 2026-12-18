// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:214-245 and actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-147,226-228 (Apache-2.0).
//! The emergency stop: the handling of a failure fails itself. "p" fails with a child "a" that has terminated and is still
//! listed, so the `Suspend` sent to it becomes a `DeadLetter`, and the user queue of a `DeadLetter` subscriber throws
//! something whose own disposal throws. Expected values: Pekko 2.0.0, `cases/scenario-emergency-stop.jsonl`, where the same
//! queue throws a `NoStackTrace` exception whose `getMessage` throws. The payload is pathological on purpose: it gets in
//! through the public `MessageQueue` SPI, and it works only because the cell does not guard the disposal of a payload that
//! a disposal raised.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
#[path = "../examples/classic-parity/jvm_view.rs"]
#[allow(dead_code)]
mod jvm_view;
use common::{Gate, RunningSystem, snapshot_of, wait_until};
use jvm_view::Jvm;

use std::sync::{Arc, Mutex, Weak};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, PoisonPill, Props};
use rakka_actor::actor::supervision::{
    Directive, OneForOneStrategy, SupervisorStrategy, default_decider,
};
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
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

/// Opens the gate when its count of children of "p" ("a", or "a" and "b") are gone, and logs the end of "p".
struct Watcher(Log, Arc<Gate>, usize);
impl Actor for Watcher {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(watched) = msg.downcast_ref::<ActorRef>() {
            ctx.watch(watched)?;
            note(&self.0, format!("watching {}", watched.path().name()));
        } else if let Some(t) = msg.downcast_ref::<Terminated>() {
            if t.actor.path().name() != "p" {
                self.2 -= 1;
                if self.2 == 0 {
                    self.1.release();
                }
            } else {
                note(&self.0, "p terminated");
            }
        }
        Ok(Handled::Yes)
    }
}

/// What the `Props` of the children of "p" capture: each is gone once the cell of its child has been freed.
type Captured = Arc<Mutex<Vec<Weak<()>>>>;

/// A value of the user captured by the `Props` of a child. Its `Drop` panics when armed.
struct Held {
    _alive: Arc<()>,
    panics: bool,
}
impl Drop for Held {
    fn drop(&mut self) {
        if self.panics {
            throw(Throwable::illegal_state("drop of the props of a"));
        }
    }
}

/// What happens besides the failure whose handling fails.
#[derive(Clone, Copy, Default)]
struct Variant {
    /// "b" fails and is restarted before "p" fails
    restart_b_first: bool,
    /// "p" fails by escalating the failure of "b" instead of by a failure of its own
    escalated: bool,
    /// the last reference to "a" takes a value of the user whose `Drop` panics
    drop_of_a_panics: bool,
    /// "b" too, and it has also terminated before "p" fails: both last references are among the children of "p"
    drops_of_a_and_b_panic: bool,
}

struct Child(Log);
impl Actor for Child {
    fn post_restart(&mut self, ctx: &mut ActorContext, _: &Failure) -> Result<(), Failure> {
        let name = ctx.self_ref().path().name().to_owned();
        note(&self.0, format!("restarted {name}"));
        Ok(())
    }
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let name = ctx.self_ref().path().name().to_owned();
        note(&self.0, format!("post-stop {name}"));
        Ok(())
    }
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.downcast_ref::<&str>() == Some(&"fail") {
            throw(Throwable::illegal_state("child"));
        }
        Ok(Handled::Yes)
    }
}

/// "p": two children; on "boom" it stops "a", waits until it is gone (still listed: p is busy) and throws `thrown`.
struct Failing {
    thrown: Throwable,
    log: Log,
    a_gone: Arc<Gate>,
    watcher: ActorRef,
    captured: Captured,
    variant: Variant,
    a: Option<ActorRef>,
}
impl Actor for Failing {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        for name in ["a", "b"] {
            let log = self.log.clone();
            let alive = Arc::new(());
            self.captured.lock().unwrap().push(Arc::downgrade(&alive));
            let held = Held {
                _alive: alive,
                panics: self.variant.drops_of_a_and_b_panic
                    || name == "a" && self.variant.drop_of_a_panics,
            };
            let props = Props::new(move || {
                let _captured = &held;
                Child(log.clone())
            });
            let child = ctx.actor_of_named(props, name).unwrap();
            if name == "a" {
                self.a = Some(child.clone());
                self.watcher.tell(child, None);
            } else if self.variant.drops_of_a_and_b_panic {
                self.watcher.tell(child, None);
            }
        }
        self.watcher.tell(ctx.self_ref(), None);
        Ok(())
    }
    /// `post-stop-children` and `post-stop-spawn` of the recorded case.
    fn post_stop(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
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
        Ok(())
    }
    /// When "escalated", the decider stops "a", waits until it is gone and escalates the failure of "b".
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        if !self.variant.escalated {
            return SupervisorStrategy::default();
        }
        let (a, a_gone) = (self.a.clone().unwrap(), self.a_gone.clone());
        OneForOneStrategy::new(-1, move |_: &Failure| {
            a.tell(PoisonPill, None);
            a_gone.hold_until_released();
            Directive::Escalate
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let command = *msg.downcast_ref::<&str>().unwrap();
        if command == "fail b" {
            let b = ctx.children().into_iter().find(|c| c.path().name() == "b");
            b.unwrap().tell("fail", None);
            return Ok(Handled::Yes);
        }
        if command == "boom" {
            for child in ctx.children() {
                if child.path().name() == "a" || self.variant.drops_of_a_and_b_panic {
                    ctx.stop(&child);
                }
            }
            self.a_gone.hold_until_released();
            throw(self.thrown.clone());
        }
        note(&self.log, "received after the failure");
        Ok(Handled::Yes)
    }
}

/// The parent of "p": it logs every cause its decider is asked about.
struct Guardian(Props, Log);
impl Actor for Guardian {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        ctx.actor_of_named(self.0.clone(), "p").unwrap();
        Ok(())
    }
    fn supervisor_strategy(&self) -> SupervisorStrategy {
        let log = self.1.clone();
        OneForOneStrategy::new(-1, move |cause: &Failure| {
            note(&log, format!("decided {}", Jvm::of(cause).class()));
            default_decider(cause)
        })
        .into()
    }
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        for p in ctx.children() {
            p.tell_any(msg.clone(), None);
        }
        Ok(Handled::Yes)
    }
}

struct Errors(Log);
impl Actor for Errors {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let error = msg.downcast_ref::<ErrorEvent>().unwrap();
        let message = jvm_view::message(error);
        let message = message.as_deref().unwrap_or("null");
        let source = error.log_source.rsplit('/').next().unwrap();
        let source = source.split('#').next().unwrap();
        note(
            &self.0,
            format!("{source}|{}|{message}", jvm_view::cause(error)),
        );
        Ok(Handled::Yes)
    }
}

const REPORT: &str =
    "p|java.lang.IllegalStateException: unreportable|emergency stop: exception in failure handling";

/// What the actors did, sorted, and the errors, once the system has gone quiet; it is still running.
struct Outcome {
    seen: Vec<String>,
    errors: Log,
    captured: Captured,
    _system: RunningSystem,
}

impl Outcome {
    /// No reference cycle is left through "p": the cells of both children are freed, with what their `Props` captured.
    fn wait_until_children_are_freed(&self) {
        wait_until("the cells of the children to be freed", || {
            let captured = self.captured.lock().unwrap();
            captured.iter().all(|alive| alive.strong_count() == 0)
        });
    }
}

/// "p" fails with `thrown` and the report of the refused `Suspend` fails.
fn fail_p_with(name: &str, thrown: Throwable, variant: Variant) -> Outcome {
    let system = RunningSystem::create(name);
    let (log, errors): (Log, Log) = Default::default();
    let a_gone = Arc::new(Gate::default());
    let captured = Captured::default();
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
    let awaited = if variant.drops_of_a_and_b_panic { 2 } else { 1 };
    let watcher = system
        .actor_of(Props::new(move || {
            Watcher(seen.clone(), gate.clone(), awaited)
        }))
        .unwrap();
    let (seen, gate, kept) = (log.clone(), a_gone.clone(), captured.clone());
    let p = Props::new(move || Failing {
        thrown: thrown.clone(),
        log: seen.clone(),
        a_gone: gate.clone(),
        watcher: watcher.clone(),
        captured: kept.clone(),
        variant,
        a: None,
    });
    let seen = log.clone();
    let g = system
        .actor_of(Props::new(move || Guardian(p.clone(), seen.clone())))
        .unwrap();
    wait_until("the watches", || snapshot_of(&log).len() == 1 + awaited);
    if variant.restart_b_first {
        g.tell("fail b", None);
        let restarted = || snapshot_of(&log).iter().any(|l| l == "restarted b");
        wait_until("b to be restarted", restarted);
        common::settle_for_absence();
        errors.lock().unwrap().clear();
    }
    log.lock().unwrap().clear();

    g.tell(if variant.escalated { "fail b" } else { "boom" }, None);
    if !variant.escalated {
        // when escalating, "p" is not failed yet at this point: it would handle it
        g.tell("ping", None);
    }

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
    Outcome {
        seen,
        errors,
        captured,
        _system: system,
    }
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

fn quiet_failure() -> Throwable {
    Throwable::new("test.Quiet", Some("boom"))
        .with_superclasses(["scala.util.control.NoStackTrace"])
}

#[test]
fn a_failure_whose_handling_fails_stops_the_actor_and_its_children() {
    let outcome = fail_p_with("emergency-stop", quiet_failure(), Variant::default());
    assert_eq!(outcome.seen, STOPPED);
    let expected = format!("{REPORT} for class test.Quiet (test.Quiet: boom)");
    assert_eq!(snapshot_of(&outcome.errors), [expected]);
    outcome.wait_until_children_are_freed();
}

/// The restart statistics of "p" name "b".
#[test]
fn the_emergency_stop_after_a_restart_of_a_child_leaves_no_reference_cycle() {
    let variant = Variant {
        restart_b_first: true,
        ..Variant::default()
    };
    let outcome = fail_p_with("emergency-after-restart", quiet_failure(), variant);
    assert_eq!(outcome.seen, STOPPED);
    outcome.wait_until_children_are_freed();
}

/// "p" remembers "b" as the perpetrator of its failure.
#[test]
fn the_emergency_stop_of_an_escalation_leaves_no_reference_cycle() {
    let variant = Variant {
        escalated: true,
        ..Variant::default()
    };
    let outcome = fail_p_with("emergency-escalated", quiet_failure(), variant);
    assert_eq!(outcome.seen, STOPPED);
    outcome.wait_until_children_are_freed();
}

/// A panic that escaped the emergency stop would be reported as an uncaught error.
#[test]
fn a_drop_of_the_user_that_panics_with_the_last_reference_to_a_child_stops_there() {
    let variant = Variant {
        drop_of_a_panics: true,
        ..Variant::default()
    };
    let outcome = fail_p_with("emergency-drop-panics", quiet_failure(), variant);
    assert_eq!(outcome.seen, STOPPED);
    outcome.wait_until_children_are_freed();
    common::settle_for_absence();
    let errors = snapshot_of(&outcome.errors);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with(REPORT), "{errors:?}");
}

/// Set in the child process that runs the scenario of the test below.
const IN_CHILD_PROCESS: &str = "RAKKA_TWO_PANICKING_DROPS";

/// Two values of the user that panic when dropped, among the children the emergency stop forgets. A second panic while the
/// first unwinds would abort the process, so the scenario runs in a process of its own.
#[test]
fn two_drops_of_the_user_that_panic_do_not_abort_the_process() {
    if std::env::var_os(IN_CHILD_PROCESS).is_some() {
        let variant = Variant {
            drops_of_a_and_b_panic: true,
            ..Variant::default()
        };
        let outcome = fail_p_with("emergency-two-drops", quiet_failure(), variant);
        outcome.wait_until_children_are_freed();
        common::settle_for_absence();
        assert_eq!(snapshot_of(&outcome.errors).len(), 1);
        return;
    }
    let name = "two_drops_of_the_user_that_panic_do_not_abort_the_process";
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env(IN_CHILD_PROCESS, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&child.stderr);
    assert!(child.status.success(), "{}: {said}", child.status);
    // a filter that matches no test succeeds too: the scenario must have run
    let ran = String::from_utf8_lossy(&child.stdout);
    assert!(ran.contains("running 1 test\n"), "{ran}");
}

#[test]
fn an_interrupted_receive_can_end_in_the_emergency_stop() {
    let thrown = Throwable::new("java.lang.InterruptedException", Some("boom"));
    let outcome = fail_p_with("emergency-interrupted", thrown, Variant::default());
    assert_eq!(outcome.seen, STOPPED);
    // Pekko goes on with a JVM stack trace, which has no counterpart (Q-SUP-14): only what comes before it is compared
    let expected = format!("{REPORT} for class java.lang.InterruptedException");
    let errors = snapshot_of(&outcome.errors);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with(&expected), "{errors:?}");
}
