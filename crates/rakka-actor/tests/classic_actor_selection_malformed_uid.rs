// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSelection.scala and dungeon/Children.scala (Apache-2.0).
//! A `#uid` in a selection that is no `int` (Q-REF-8, AC-REF-011). Pekko throws a `NumberFormatException` from `tell`; here
//! `try_tell` returns the error and `tell` emits a `tracing` event. In both the message is not delivered and no dead letter
//! is published. Expected values were observed from Pekko 2.0.0 (recorded cases `sel-malformed-uid-*`).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, path_of, wait_until};

use std::fmt::Debug;
use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{Channel, DeadLetter};
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

type Log = Arc<Mutex<Vec<String>>>;

struct Run(Box<dyn Fn(&mut ActorContext) + Send + Sync>);

/// Runs the steps it is told, and records dead letters and the text messages it receives.
struct Node(Log);

impl Actor for Node {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let short = |actor: &ActorRef| path_of(actor).replace("pekko://sys", "");
        let line = if let Some(run) = msg.downcast_ref::<Run>() {
            (run.0)(ctx);
            return Ok(Handled::Yes);
        } else if let Some(dead) = msg.downcast_ref::<DeadLetter>() {
            format!(
                "dead {} from {} to {}",
                dead.message.downcast_ref::<&str>().unwrap(),
                short(&dead.sender),
                short(&dead.recipient)
            )
        } else {
            format!(
                "received {} from {}",
                msg.downcast_ref::<&str>().unwrap(),
                short(&ctx.sender())
            )
        };
        self.0.lock().unwrap().push(line);
        Ok(Handled::Yes)
    }
}

fn spawn(system: &RunningSystem, name: &str) -> (ActorRef, Log) {
    let log = Log::default();
    let recorded = log.clone();
    let props = Props::new(move || Node(recorded.clone()));
    (system.actor_of_named(props, name).unwrap(), log)
}

struct Fixture {
    system: RunningSystem,
    dead: Log,
    child: (ActorRef, Log),
    sibling: (ActorRef, Log),
}

/// System `sys` with `/user/c`, `/user/d` and `/user/dl`, which records the dead letters.
fn fixture() -> Fixture {
    let system = RunningSystem::create("sys");
    let (probe, dead) = spawn(&system, "dl");
    system.event_stream().subscribe(&probe, Channel::DeadLetter);
    let child = spawn(&system, "c");
    let sibling = spawn(&system, "d");
    Fixture {
        system,
        dead,
        child,
        sibling,
    }
}

fn lines(log: &Log, count: usize) -> Vec<String> {
    wait_until("recorded lines", || log.lock().unwrap().len() >= count);
    log.lock().unwrap().clone()
}

const SENTINEL: &str = "dead last from /deadLetters to /deadLetters";

impl Fixture {
    /// Bounds what was published before it: a dead letter sent afterwards, which is the last one the probe records.
    fn dead_letters_after_a_sentinel(&self) -> Vec<String> {
        let to_dead_letters = self.system.actor_selection("/deadLetters").unwrap();
        to_dead_letters.tell("last", None);
        wait_until("the sentinel", || {
            self.dead
                .lock()
                .unwrap()
                .last()
                .is_some_and(|line| line == SENTINEL)
        });
        self.dead.lock().unwrap().clone()
    }

    fn try_tell(&self, path: &str) -> Result<(), String> {
        let selection = self
            .system
            .actor_selection(path)
            .expect("a selection: the uid is read when sending");
        selection
            .try_tell("m", None)
            .map_err(|e| format!("{}: {}", e.java_class(), e.message()))
    }
}

fn malformed(digits: &str) -> Result<(), String> {
    Err(format!(
        "NumberFormatException: For input string: \"{digits}\""
    ))
}

#[test]
fn a_valid_uid_reaches_the_actor_with_that_uid() {
    let f = fixture();
    let uid = f.child.0.path().uid();
    assert_eq!(f.try_tell(&format!("/user/c#{uid}")), Ok(()));
    // an existing recipient without uid is unaffected
    assert_eq!(f.try_tell("/user/c"), Ok(()));
    assert_eq!(lines(&f.child.1, 2), ["received m from /deadLetters"; 2]);
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
}

#[test]
fn a_nonexistent_recipient_is_a_dead_letter_not_an_error() {
    let f = fixture();
    assert_eq!(f.try_tell("/user/nope"), Ok(()));
    assert_eq!(
        f.dead_letters_after_a_sentinel(),
        ["dead m from /deadLetters to /user/nope", SENTINEL]
    );
}

#[test]
fn a_non_numeric_uid_is_an_error_and_nothing_is_delivered_or_dead() {
    let f = fixture();
    // creating the selection does not fail: the uid is read when sending
    let selection = f.system.actor_selection("/user/c#abc").unwrap();
    assert_eq!(selection.path_string(), "/user/c#abc");
    assert_eq!(f.try_tell("/user/c#abc"), malformed("abc"));
    assert_eq!(f.try_tell("/user/c#abc/z"), malformed("abc/z"));
    assert_eq!(f.try_tell("/user/c#"), malformed(""));
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
    assert!(f.child.1.lock().unwrap().is_empty());
}

#[test]
fn a_uid_out_of_range_is_an_error() {
    let f = fixture();
    assert_eq!(f.try_tell("/user/c#99999999999"), malformed("99999999999"));
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
    assert!(f.child.1.lock().unwrap().is_empty());
}

#[test]
fn a_malformed_uid_is_an_error_even_when_the_recipient_does_not_exist() {
    let f = fixture();
    // the child is not there (`getSingleChild` reads the uid first) and the parent is not there (the missed reference is
    // built with the path of every remaining element)
    assert_eq!(f.try_tell("/user/nope#abc"), malformed("abc"));
    assert_eq!(f.try_tell("/user/nope/c#abc"), malformed("abc"));
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
}

#[test]
fn after_a_wildcard_fan_out_only_the_elements_that_are_walked_are_read() {
    let f = fixture();
    // each of `c`, `d` and `dl` is asked for `x#abc`
    assert_eq!(f.try_tell("/user/*/x#abc"), malformed("abc"));
    // a miss after a fan-out is silent and does not build the missed reference, so the uid after it is never read
    assert_eq!(f.try_tell("/user/*/zzz/c#abc"), Ok(()));
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
}

#[test]
fn try_forward_returns_the_error_and_forwards_a_valid_selection_with_the_sender() {
    let f = fixture();
    let results: Arc<Mutex<Vec<Result<(), String>>>> = Arc::default();
    let sink = results.clone();
    let forward = move |ctx: &mut ActorContext| {
        for path in ["/user/c#abc", "/user/d"] {
            let selection = ctx.actor_selection(path).unwrap();
            let outcome = selection.try_forward(Arc::new("m"), ctx);
            sink.lock()
                .unwrap()
                .push(outcome.map_err(|e| e.message().to_owned()));
        }
    };
    let (runner, _) = spawn(&f.system, "s");
    let (origin, _) = spawn(&f.system, "o");
    runner.tell(Run(Box::new(forward)), Some(&origin));
    assert_eq!(lines(&f.sibling.1, 1), ["received m from /user/o"]);
    let results = results.lock().unwrap().clone();
    assert_eq!(
        results,
        [Err("For input string: \"abc\"".to_owned()), Ok(())]
    );
    assert!(f.child.1.lock().unwrap().is_empty());
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
}

#[test]
fn forward_reports_the_malformed_uid_like_tell_and_delivers_nothing() {
    let f = fixture();
    let events = Events::default();
    let seen = events.clone();
    let forward = move |ctx: &mut ActorContext| {
        let _guard = tracing::subscriber::set_default(seen.clone());
        let selection = ctx.actor_selection("/user/c#abc").unwrap();
        selection.forward(Arc::new("m"), ctx);
    };
    let (actor, _) = spawn(&f.system, "s");
    actor.tell(Run(Box::new(forward)), None);
    wait_until("the event", || !events.0.lock().unwrap().is_empty());
    assert_eq!(events.0.lock().unwrap().len(), 1);
    assert!(f.child.1.lock().unwrap().is_empty());
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
}

/// What `tracing` reports, one line per event: `LEVEL target field=value ...`.
#[derive(Clone, Default)]
struct Events(Arc<Mutex<Vec<String>>>);

struct Fields(String);

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}

impl Subscriber for Events {
    fn enabled(&self, _: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, event: &Event<'_>) {
        let metadata = event.metadata();
        let mut fields = Fields(format!("{} {}", metadata.level(), metadata.target()));
        event.record(&mut fields);
        self.0.lock().unwrap().push(fields.0);
    }
    fn enter(&self, _: &Id) {}
    fn exit(&self, _: &Id) {}
}

#[test]
fn tell_reports_the_malformed_uid_as_one_tracing_event_and_delivers_nothing() {
    let f = fixture();
    let events = Events::default();
    tracing::subscriber::with_default(events.clone(), || {
        let bad = f.system.actor_selection("/user/c#abc").unwrap();
        bad.tell("m", None);
        // nothing is reported for a selection that can be sent
        let good = f.system.actor_selection("/user/d").unwrap();
        good.tell("m", None);
    });
    assert_eq!(
        *events.0.lock().unwrap(),
        ["WARN rakka_actor::actor::selection \
             message=actor selection with a malformed uid: the message is not delivered \
             selection=pekko://sys/user/c#abc error=For input string: \"abc\""]
    );
    assert_eq!(lines(&f.sibling.1, 1), ["received m from /deadLetters"]);
    assert!(f.child.1.lock().unwrap().is_empty());
    assert_eq!(f.dead_letters_after_a_sentinel(), [SENTINEL]);
}
