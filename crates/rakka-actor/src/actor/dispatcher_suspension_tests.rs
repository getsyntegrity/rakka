// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala and actor/src/test/scala/org/apache/pekko/actor/dispatch/ActorModelSpec.scala (Apache-2.0).
//! `MessageDispatcher.suspend/resume` (AC-DSP-023, `AbstractDispatcher.scala:316-332`) and the ActorModelSpec assertion A1 of AC-MBX-001
//! (`ActorModelSpec.scala:359-381`, "not process messages for a suspended actor"). Integration tests: a real `ActorSystem`, a real cell and its
//! mailbox. They live under `src/` because `Dispatcher` and `ActorCell` are `pub(crate)`. Substituted boundary: the executor, which only
//! records the turns that are submitted and runs them when the test says so (no sleeps, no threads).

use super::*;
use crate::actor::async_creation_tests::{Fixture, Idle, Log, RunsOnDemand, joined};
use crate::dispatch::mailbox_status::MailboxStatus;

/// Logs `r:<text>` for each `&str` it receives.
struct Recorder(Log);

impl Actor for Recorder {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> bool {
        let text = *msg.downcast_ref::<&str>().unwrap();
        self.0.lock().unwrap().push(format!("r:{text}"));
        true
    }
}

struct Started {
    fixture: Fixture,
    actor: ActorRef,
    cell: Arc<ActorCell>,
    log: Log,
}

/// An actor called `w`, started (its first turn has run), and its cell.
fn started(system_name: &str) -> Started {
    let fixture = Fixture::in_system(system_name);
    let log = Log::default();
    let born: Arc<Mutex<Option<Arc<ActorCell>>>> = Arc::default();
    let props = {
        let (log, born) = (log.clone(), born.clone());
        Props::new_with_context(move |ctx: &mut ActorContext| {
            *born.lock().unwrap() = Some(ctx.cell.clone());
            Recorder(log.clone())
        })
    };
    let actor = fixture.system.actor_of_named(props, "w").unwrap();
    let actor = fixture.started("w", actor);
    let cell = born.lock().unwrap().take().expect("created");
    Started {
        fixture,
        actor,
        cell,
        log,
    }
}

/// A dispatcher of its own, with the same turn policy and clock, whose executor records what is submitted to it.
fn another_dispatcher(cell: &ActorCell) -> (Arc<Dispatcher>, Arc<RunsOnDemand>) {
    let executor = Arc::new(RunsOnDemand::default());
    let own = cell.dispatcher();
    let dispatcher =
        Dispatcher::with_executor(executor.clone(), own.turn_policy(), own.shared_clock());
    (dispatcher, executor)
}

/// How many times `dispatcher` was asked to `call` (`suspend` or `resume`) the actor called `name`.
fn calls(dispatcher: &Dispatcher, call: &str, name: &str) -> usize {
    let wanted = format!("{call} {name}");
    let calls = dispatcher.calls.lock().unwrap();
    calls.iter().filter(|made| **made == wanted).count()
}

/// A1 through the actor (`ActorModelSpec.scala:360-381`): `a.suspend()` and `a.resume(null)` are the `Suspend` and `Resume` system
/// messages, which the cell turns into `suspendNonRecursive`/`resumeNonRecursive` on its dispatcher. `registers`/`unregisters`
/// (`MessageDispatcher.register/unregister`) are not ported: pending the Owner.
#[test]
fn a_suspend_and_a_resume_sent_to_the_actor_go_through_its_dispatcher() {
    let w = started("t-dsp-a1-ref");
    let dispatcher = w.cell.dispatcher();
    w.actor.send_system(SystemMessage::Suspend);
    w.actor.tell("m1", None);
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "", "received, not processed");
    assert_eq!(calls(&dispatcher, "suspend", "w"), 1, "suspensions");
    assert_eq!(calls(&dispatcher, "resume", "w"), 0, "resumes");
    w.actor.send_system(SystemMessage::Resume { cause: None });
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "r:m1");
    assert_eq!(calls(&dispatcher, "suspend", "w"), 1, "suspensions");
    assert_eq!(calls(&dispatcher, "resume", "w"), 1, "resumes");
}

/// `handleInvokeFailure` suspends the failed actor through its dispatcher (`FaultHandling.scala:218`).
#[test]
fn a_failing_actor_is_suspended_through_its_dispatcher() {
    let w = started("t-dsp-failure");
    w.actor.tell(1_u8, None); // not a `&str`: `Recorder` panics
    w.fixture.executor.run_next_of("w");
    assert_eq!(calls(&w.cell.dispatcher(), "suspend", "w"), 1);
}

/// `terminate` with children: the actor waits for them suspended, through its dispatcher (`FaultHandling.scala:203`).
#[test]
fn an_actor_stopped_with_a_child_waits_for_it_suspended_through_its_dispatcher() {
    let w = started("t-dsp-terminate");
    w.cell
        .attach_child(Props::new(|| Idle), Some("c"), true)
        .unwrap();
    w.fixture.executor.run_until_idle();
    w.actor.stop();
    w.fixture.executor.run_until_idle();
    assert!(w.cell.status.is_closed(), "the child stopped, and then `w`");
    assert_eq!(calls(&w.cell.dispatcher(), "suspend", "w"), 1);
}

/// A1: after `suspend` the message is received but not processed; after `resume` it is processed, and `resume` is what registers the
/// mailbox again (the mailbox was idle, so nothing else would run it).
#[test]
fn a_suspended_actor_processes_nothing_until_the_dispatcher_resumes_it() {
    let w = started("t-dsp-a1");
    let dispatcher = w.cell.dispatcher();
    dispatcher.suspend(&w.cell);
    w.actor.tell("m1", None);
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "", "suspended: received, not processed");
    assert_eq!(w.cell.status.suspend_count(), 1);
    let submitted = w.fixture.executor.submissions("w");
    dispatcher.resume(&w.cell);
    assert_eq!(
        w.fixture.executor.submissions("w"),
        submitted + 1,
        "resume registers the mailbox for execution"
    );
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "r:m1");
    assert_eq!(w.cell.status.suspend_count(), 0);
}

/// `resume` registers the mailbox only when `mbox.resume()` says the count reached zero.
#[test]
fn resume_registers_the_mailbox_only_when_the_last_suspension_is_lifted() {
    let w = started("t-dsp-nested");
    let dispatcher = w.cell.dispatcher();
    dispatcher.suspend(&w.cell);
    dispatcher.suspend(&w.cell);
    w.actor.tell("m1", None);
    let submitted = w.fixture.executor.submissions("w");
    dispatcher.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    assert_eq!(w.cell.status.suspend_count(), 1);
    assert_eq!(w.fixture.executor.submissions("w"), submitted);
    assert_eq!(joined(&w.log), "", "one suspension is left");
    dispatcher.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "r:m1");
}

/// `mbox.dispatcher eq this`: a dispatcher that is not the one the actor runs on neither suspends nor resumes it.
#[test]
fn a_dispatcher_does_not_suspend_or_resume_an_actor_that_runs_on_another() {
    let w = started("t-dsp-guard");
    let (foreign, foreign_executor) = another_dispatcher(&w.cell);
    foreign.suspend(&w.cell);
    assert_eq!(
        w.cell.status.current_status(),
        MailboxStatus::OPEN,
        "foreign suspend"
    );
    let own = w.cell.dispatcher();
    own.suspend(&w.cell);
    w.actor.tell("m1", None);
    foreign.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    assert_eq!(w.cell.status.suspend_count(), 1, "foreign resume");
    assert_eq!(joined(&w.log), "");
    assert_eq!(
        foreign_executor.submissions("w"),
        0,
        "nothing was registered"
    );
}

/// A closed mailbox is terminal: `suspend` leaves it closed (`Mailbox.scala:164-167`) and `resume` neither reopens nor registers it
/// (the cell of a stopped actor is the shared dead-letter mailbox in Pekko, which fails the identity guard, with the same result).
#[test]
fn a_stopped_actor_stays_closed_and_is_never_registered_again() {
    let w = started("t-dsp-closed");
    // `actor.stop()` (a `Terminate`), not `system.stop`: that goes through the guardian, whose own dispatcher runs on other threads, so
    // the `Terminate` would reach this executor at an unknown time (the guardian ends with the same `child.stop()`)
    w.actor.stop();
    w.fixture.executor.run_until_idle();
    assert!(w.cell.status.is_closed(), "terminated before the calls");
    let dispatcher = w.cell.dispatcher();
    let submitted = w.fixture.executor.submissions("w");
    dispatcher.suspend(&w.cell);
    dispatcher.resume(&w.cell);
    assert_eq!(w.cell.status.current_status(), MailboxStatus::CLOSED);
    assert_eq!(w.fixture.executor.submissions("w"), submitted);
}
