// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala and actor-tests/src/test/scala/org/apache/pekko/actor/dispatch/ActorModelSpec.scala (Apache-2.0).
//! `MessageDispatcher.suspend/resume` (AC-DSP-023, `AbstractDispatcher.scala:316-332`) and the ActorModelSpec assertion A1 of AC-MBX-001
//! (`ActorModelSpec.scala:359-381`, "not process messages for a suspended actor"). Integration tests: a real `ActorSystem`, a real cell and its
//! mailbox. They live under `src/` because `Dispatcher` and `ActorCell` are `pub(crate)`. Substituted boundary: the executor, which only
//! records the turns that are submitted and runs them when the test says so (no sleeps, no threads). Also `MessageDispatcher.register/
//! unregister` and the inhabitants count (AC-DSP-001, `AbstractDispatcher.scala:158-172,196-206,269-284`; `ActorModelSpec.scala:283-309,
//! 499-506`); the tests whose actor is stopped by a guardian wait for it, because the guardians run on the internal dispatcher's threads.

use super::*;
use crate::actor::async_creation_tests::{
    Fixture, Idle, Log, RunsOnDemand, collect_errors, joined, recorded, wait_until,
};
use crate::actor::failure::Failure;
use crate::actor::failure::RuntimeError;
use crate::actor::pekko_names_tests::class_of;
use crate::actor::props::Handled;
use crate::dispatch::dispatcher::Executor;
use crate::dispatch::mailbox_status::MailboxStatus;
use crate::dispatch::message_queue::MailboxType;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Logs `r:<text>` for each `&str` it receives.
struct Recorder(Log);

impl Actor for Recorder {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let text = *msg.downcast_ref::<&str>().unwrap();
        self.0.lock().unwrap().push(format!("r:{text}"));
        Ok(Handled::Yes)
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
    started_with(system_name, |props| props)
}

/// The same, with the props that `props_of` makes of the actor's.
fn started_with(system_name: &str, props_of: impl FnOnce(Props) -> Props) -> Started {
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
    let props = props_of(props);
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

/// A dispatcher of its own, with the same turn policy and clock, on an executor that runs nothing by itself.
fn another_dispatcher(cell: &ActorCell) -> Arc<Dispatcher> {
    let own = cell.dispatcher();
    let executor = Arc::new(RunsOnDemand::default());
    Dispatcher::with_executor(executor, own.turn_policy(), own.shared_clock())
}

/// How many times `dispatcher` was asked to `call` (`suspend` or `resume`) the actor called `name`.
fn calls(dispatcher: &Dispatcher, call: &str, name: &str) -> usize {
    let wanted = format!("{call} {name}");
    let calls = dispatcher.calls.lock().unwrap();
    calls.iter().filter(|made| **made == wanted).count()
}

/// A1 through the actor (`ActorModelSpec.scala:360-381`): `a.suspend()` and `a.resume(null)` are the `Suspend` and `Resume` system
/// messages, which the cell turns into `suspendNonRecursive`/`resumeNonRecursive` on its dispatcher. The actor is registered once by `attach`
/// and unregistered once by `detach` when it stops (`registers = 1`, `unregisters = 1`). Pekko stops it with `system.stop(a)`, which reaches
/// `a` as the same `Terminate` through the user guardian; `stop()` sends it directly, so the test does not wait for the guardian's threads.
#[test]
fn a_suspend_and_a_resume_sent_to_the_actor_go_through_its_dispatcher() {
    let w = started("t-dsp-a1-ref");
    let dispatcher = w.cell.dispatcher();
    w.actor.send_system(SystemMessage::Suspend);
    w.actor.tell("m1", None);
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "", "received, not processed");
    assert_eq!(calls(&dispatcher, "register", "w"), 1, "registers");
    assert_eq!(calls(&dispatcher, "suspend", "w"), 1, "suspensions");
    assert_eq!(calls(&dispatcher, "resume", "w"), 0, "resumes");
    w.actor.send_system(SystemMessage::Resume { cause: None });
    w.fixture.executor.run_until_idle();
    assert_eq!(joined(&w.log), "r:m1");
    assert_eq!(calls(&dispatcher, "suspend", "w"), 1, "suspensions");
    assert_eq!(calls(&dispatcher, "resume", "w"), 1, "resumes");
    assert_eq!(calls(&dispatcher, "unregister", "w"), 0, "unregisters");
    w.actor.stop();
    w.fixture.executor.run_until_idle();
    assert_eq!(calls(&dispatcher, "register", "w"), 1, "registers");
    assert_eq!(calls(&dispatcher, "unregister", "w"), 1, "unregisters");
}

/// Logs `submit <name>` among the calls of the actor's dispatcher when its turn is submitted, then leaves it to `RunsOnDemand`.
struct LogsSubmissions(Arc<RunsOnDemand>);
impl Executor for LogsSubmissions {
    fn execute(&self, cell: Arc<ActorCell>) -> Result<(), Rejected> {
        let submitted = format!("submit {}", cell.self_ref().path().name());
        cell.dispatcher().calls.lock().unwrap().push(submitted);
        self.0.execute(cell)
    }
    fn shutdown(&self) {}
}

fn logging_submissions(on_demand: Arc<RunsOnDemand>) -> Arc<dyn Executor> {
    Arc::new(LogsSubmissions(on_demand))
}

/// `attach` registers before `registerForExecution` (`AbstractDispatcher.scala:196-199`): otherwise the first turn could stop the actor and
/// unregister it before it was registered, a false corruption.
#[test]
fn an_actor_is_registered_before_its_first_turn_is_submitted() {
    let fixture = Fixture::with_executor("t-dsp-attach-order", logging_submissions);
    let props = Props::new(|| Idle);
    let actor = fixture.system.actor_of_named(props, "w").unwrap();
    fixture.started("w", actor);
    let calls = fixture.system.0.dispatcher.calls.lock().unwrap().clone();
    let position = |wanted: &str| calls.iter().position(|call| call == wanted);
    let registered = position("register w").expect("registered");
    let submitted = position("submit w").expect("the first turn was submitted");
    assert!(
        registered < submitted,
        "registered before submitted: {calls:?}"
    );
}

/// "not double-deregister" (`ActorModelSpec.scala:499-506`): an actor stopped twice is unregistered once; the second `Terminate` finds the
/// mailbox closed.
#[test]
fn an_actor_stopped_twice_is_unregistered_once() {
    let w = started("t-dsp-double-stop");
    let dispatcher = w.cell.dispatcher();
    w.actor.stop();
    w.actor.stop();
    w.fixture.executor.run_until_idle();
    assert!(w.cell.status.is_closed(), "stopped");
    assert_eq!(calls(&dispatcher, "register", "w"), 1, "registers");
    assert_eq!(calls(&dispatcher, "unregister", "w"), 1, "unregisters");
}

/// An actor whose creation fails is attached like any other (`Create` carries the failure) and detached when its supervisor, the user
/// guardian, stops it (`ActorInitializationException` → `Stop`).
#[test]
fn an_actor_whose_creation_fails_is_registered_and_unregistered_once() {
    let fixture = Fixture::in_system("t-dsp-failed-creation");
    let dispatcher = fixture.system.0.dispatcher.clone();
    let props = Props::new(|| -> Idle { panic!("creation") });
    let actor = fixture.system.actor_of_named(props, "w").unwrap();
    let actor = fixture.started("w", actor);
    wait_until("the user guardian to stop `w`", || {
        fixture.executor.run_until_idle();
        actor.is_terminated()
    });
    assert_eq!(calls(&dispatcher, "register", "w"), 1, "registers");
    assert_eq!(calls(&dispatcher, "unregister", "w"), 1, "unregisters");
}

/// System shutdown: the guardians, attached by the provider, are detached from the internal dispatcher when they stop.
#[test]
fn the_guardians_are_unregistered_once_when_the_system_terminates() {
    let fixture = Fixture::in_system("t-dsp-guardians");
    let guardian = fixture.system.0.guardian.get().expect("initialised");
    let internal = guardian.dispatcher();
    let terminated = fixture.system.terminate();
    let deadline = Instant::now() + Duration::from_secs(10);
    while terminated.wait(Duration::from_millis(2)).is_none() {
        assert!(Instant::now() < deadline, "the system did not terminate");
        fixture.executor.run_until_idle();
    }
    for name in ["user", "system"] {
        let registered = (
            calls(&internal, "register", name),
            calls(&internal, "unregister", name),
        );
        assert_eq!(registered, (1, 1), "registers and unregisters of `{name}`");
    }
}

/// A stopped actor leaves its own dispatcher with one inhabitant less; on a dispatcher of its own, `register` adds one inhabitant and
/// `unregister` takes it back (`AbstractDispatcher.scala:269-284`).
#[test]
fn each_registered_actor_is_an_inhabitant_until_it_is_unregistered() {
    let w = started("t-dsp-inhabitants");
    let own = w.cell.dispatcher();
    let before_stop = own.inhabitants();
    assert!(before_stop >= 1, "`w` is an inhabitant of its dispatcher");
    w.actor.stop();
    w.fixture.executor.run_until_idle();
    assert_eq!(own.inhabitants(), before_stop - 1);
    let another = another_dispatcher(&w.cell);
    assert_eq!(another.inhabitants(), 0);
    another.register(&w.cell);
    assert_eq!(another.inhabitants(), 1);
    another.unregister(&w.cell);
    assert_eq!(another.inhabitants(), 0);
}

/// `addInhabitants` below zero (`AbstractDispatcher.scala:158-169`): the decrement is applied, the corruption is reported through
/// `reportFailure` and thrown, and `unregister` stops before it swaps the mailbox.
#[test]
fn unregistering_an_actor_that_was_never_registered_reports_the_corruption_and_throws() {
    let w = started("t-dsp-corrupted");
    let errors = collect_errors(&w.fixture);
    let dispatcher = another_dispatcher(&w.cell);
    let thrown = catch_unwind(AssertUnwindSafe(|| dispatcher.unregister(&w.cell)))
        .expect_err("an imbalance throws");
    let corrupted = RuntimeError::DispatcherCorrupted.to_string();
    assert_eq!(thrown.downcast_ref::<String>(), Some(&corrupted));
    assert_eq!(dispatcher.inhabitants(), -1, "the decrement was applied");
    assert!(!w.cell.status.is_closed(), "the mailbox was not swapped");
    wait_until("the corruption to be published", || {
        w.fixture.executor.run_until_idle();
        !errors.lock().unwrap().is_empty()
    });
    let published = errors.lock().unwrap()[0].clone();
    let cause = published.cause.as_ref().expect("a cause");
    assert!(matches!(
        cause.downcast_ref(),
        Some(RuntimeError::DispatcherCorrupted)
    ));
    assert_eq!(class_of(Some(cause)), "java.lang.IllegalStateException");
    assert_eq!(published.log_source, DISPATCHER_CLASS);
    assert_eq!(published.log_class, DISPATCHER_CLASS);
    assert_eq!(published.message.as_deref(), Some(corrupted.as_str()));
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
    // `w` finishes terminating in `handleChildTerminated`, after the child has detached
    assert_eq!(calls(&w.cell.dispatcher(), "unregister", "c"), 1);
    assert_eq!(calls(&w.cell.dispatcher(), "unregister", "w"), 1);
}

/// An unbounded queue whose `has_messages`, the user's code that `registerForExecution` asks, panics while the flag is set.
struct PanicsWhenAsked(Box<dyn MessageQueue>, Arc<AtomicBool>);

impl MessageQueue for PanicsWhenAsked {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        self.0.enqueue(receiver, envelope)
    }
    fn dequeue(&self) -> Option<Envelope> {
        self.0.dequeue()
    }
    fn number_of_messages(&self) -> usize {
        self.0.number_of_messages()
    }
    fn has_messages(&self) -> bool {
        if self.1.load(Ordering::SeqCst) {
            panic!("the user's has_messages");
        }
        self.0.has_messages()
    }
    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue) {
        self.0.clean_up(owner, dead_letters)
    }
}

/// Makes a [`PanicsWhenAsked`] queue that panics while the flag is set.
struct PanicsWhenAskedType(Arc<AtomicBool>);

impl MailboxType for PanicsWhenAskedType {
    fn create(&self, _: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(PanicsWhenAsked(UnboundedMailbox.create(), self.0.clone()))
    }
}

/// `try resumeNonRecursive() finally clearFailed()` (`FaultHandling.scala:150,173`): registering the resumed mailbox asks the queue's
/// `has_messages`. What it throws reaches the caller unchanged, and the failure is cleared anyway.
#[test]
fn a_panic_while_resuming_reaches_the_caller_and_the_failure_is_cleared_anyway() {
    let armed = Arc::new(AtomicBool::new(false));
    let w = started_with("t-dsp-clear-failed", |props| {
        props.with_mailbox(PanicsWhenAskedType(armed.clone()))
    });
    w.cell.st.lock().unwrap().failed.set_failed(None);
    w.cell.dispatcher().suspend(&w.cell);
    armed.store(true, Ordering::SeqCst);
    let resumed = catch_unwind(AssertUnwindSafe(|| w.cell.resume_after_failure(true)));
    armed.store(false, Ordering::SeqCst);
    let thrown = resumed.expect_err("the panic of has_messages reaches the caller");
    assert_eq!(
        thrown.downcast_ref::<&str>(),
        Some(&"the user's has_messages"),
        "the original panic, not another one"
    );
    assert!(
        !w.cell.st.lock().unwrap().failed.is_failed(),
        "clearFailed ran"
    );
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
    let foreign = another_dispatcher(&w.cell);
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
}

/// A closed mailbox is terminal: `suspend` leaves it closed (`Mailbox.scala:164-167`) and `resume` neither reopens nor registers it
/// (the cell of a stopped actor is the shared dead-letter mailbox in Pekko, which fails the identity guard, with the same result). A
/// regression test: Rakka has no actor-identity guard to mutate; `Closed` ignores `suspend` and `resume`, the same outcome.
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

// The MBX-DS scripts of `MailboxOracle.java`, each compared with the line of `cases/oracle-only/mailbox.golden` that the Pekko 2.0.0 JVM
// printed (Owner decision D3): the oracle's awaits are `run_until_idle` here, the rest is the same sequence of calls.

/// The mailbox as the oracle prints it, followed by what the actor processed.
fn seen(w: &Started) -> String {
    format!("{} log=[{}]", w.cell.mailbox_view(), joined(&w.log))
}

/// MBX-DS-01: `mbox.dispatcher eq this` (`AbstractDispatcher.scala:316-332`), with Pekko's printout.
#[test]
fn a_foreign_dispatcher_neither_suspends_nor_resumes_the_actor_as_pekko_prints() {
    let w = started("t-dsp-ds01");
    let (own, foreign) = (w.cell.dispatcher(), another_dispatcher(&w.cell));
    foreign.suspend(&w.cell);
    let foreign_suspend = w.cell.mailbox_view();
    w.actor.tell("u1", None);
    w.fixture.executor.run_until_idle();
    let processed = seen(&w);
    own.suspend(&w.cell);
    w.actor.tell("u2", None);
    foreign.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    let foreign_resume = seen(&w);
    own.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    let observed = format!(
        "foreignSuspend: {foreign_suspend} | processed: {processed} | foreignResume: {foreign_resume} | ownResume: {}",
        seen(&w)
    );
    assert_eq!(observed, recorded("MBX-DS-01"));
}

/// MBX-DS-02: `resume` registers only when `mbox.resume()` reaches zero, and never takes the count below zero.
#[test]
fn nested_suspensions_through_the_dispatcher_as_pekko_prints() {
    let w = started("t-dsp-ds02");
    let own = w.cell.dispatcher();
    own.suspend(&w.cell);
    own.suspend(&w.cell);
    w.actor.tell("u1", None);
    w.fixture.executor.run_until_idle();
    let twice = seen(&w);
    own.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    let once = seen(&w);
    own.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    let none = seen(&w);
    own.resume(&w.cell);
    w.fixture.executor.run_until_idle();
    let observed = format!(
        "twice: {twice} | once: {once} | none: {none} | extraResume: {}",
        seen(&w)
    );
    assert_eq!(observed, recorded("MBX-DS-02"));
}

/// MBX-DS-03: a stopped actor stays closed (Pekko: the dead-letter mailbox fails `mbox.actor eq actor`; Rakka: the cell's own `Closed`).
#[test]
fn a_stopped_actor_stays_closed_through_its_dispatcher_as_pekko_prints() {
    let w = started("t-dsp-ds03");
    let own = w.cell.dispatcher();
    w.actor.stop();
    w.fixture.executor.run_until_idle();
    let stopped = w.cell.mailbox_view();
    own.suspend(&w.cell);
    own.resume(&w.cell);
    let observed = format!(
        "stopped: {stopped} | afterSuspendAndResume: {}",
        w.cell.mailbox_view()
    );
    assert_eq!(observed, recorded("MBX-DS-03"));
}
