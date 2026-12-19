// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorSelection.scala, ActorRefProvider.scala and Address.scala (Apache-2.0).
//! `actorSelection` of a path whose IPv6 literal embeds an IPv4 octet that is no `int`: the `NumberFormatException`
//! reaches the caller and nothing else happens; other unusable URIs select under `deadLetters`. Expected values were
//! observed from Pekko 2.0.0 (recorded cases `sel-numeric-error`, `sel-numeric-context` and `sel-invalid-uri`).

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, path_of, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::NumberFormatError;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{Channel, DeadLetter};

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
            format!("received {}", msg.downcast_ref::<&str>().unwrap())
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

/// System `sys` (the name the paths carry) and `/user/dl`, subscribed to the dead letters.
fn system_with_dead_letter_probe() -> (RunningSystem, Log) {
    let system = RunningSystem::create("sys");
    let (probe, dead) = spawn(&system, "dl");
    system.event_stream().subscribe(&probe, Channel::DeadLetter);
    (system, dead)
}

fn lines(log: &Log, count: usize) -> Vec<String> {
    wait_until("recorded lines", || log.lock().unwrap().len() >= count);
    log.lock().unwrap().clone()
}

fn assert_number_format(error: Option<NumberFormatError>, digits: &str) {
    let error = error.expect("a NumberFormatException, not a selection");
    assert_eq!(error.java_class(), "NumberFormatException");
    assert_eq!(
        error.message(),
        format!("Error at index 9 in: \"{digits}\"")
    );
}

#[test]
fn system_actor_selection_returns_the_error_and_publishes_nothing() {
    let (system, dead) = system_with_dead_letter_probe();
    let (sender, _) = spawn(&system, "r");
    let (parent, received) = spawn(&system, "p");

    for path in [
        "//[::1.2.3.99999999999]/a",
        "pekko://sys@[::1.2.3.99999999999]:1/user/p",
    ] {
        assert_number_format(system.actor_selection(path).err(), "99999999999");
    }
    system
        .actor_selection("//[::1.2.3.256]/a")
        .unwrap()
        .tell("not-numeric", Some(&sender));
    // published after anything the calls above could have published, so it bounds what they did
    system
        .actor_selection("/deadLetters")
        .unwrap()
        .tell("last", Some(&sender));
    parent.tell("barrier", None);

    assert_eq!(lines(&received, 1), ["received barrier"]);
    assert_eq!(
        lines(&dead, 2),
        [
            "dead not-numeric from /user/r to /deadLetters",
            "dead last from /user/r to /deadLetters",
        ]
    );
}

/// Recorded case `sel-invalid-uri`: what is not a `NumberFormatException` is not returned. `ActorPathExtractor` gives no
/// address (invalid host, opaque URI without a raw path, syntax error) and the selection is under `deadLetters`.
#[test]
fn actor_selection_of_an_absolute_uri_without_an_address_selects_dead_letters() {
    let (system, dead) = system_with_dead_letter_probe();
    let (sender, _) = spawn(&system, "r");
    let (parent, received) = spawn(&system, "p");

    for (path, msg) in [
        ("pekko://sys@in_valid:1/user/p", "invalid-address"),
        ("pekko:sys", "opaque"),
        ("pekko://sys/user/p q", "syntax"),
    ] {
        system
            .actor_selection(path)
            .expect("a selection, not an error")
            .tell(msg, Some(&sender));
    }
    parent.tell("barrier", None);

    assert_eq!(lines(&received, 1), ["received barrier"]);
    assert_eq!(
        lines(&dead, 3),
        [
            "dead invalid-address from /user/r to /deadLetters",
            "dead opaque from /user/r to /deadLetters",
            "dead syntax from /user/r to /deadLetters",
        ]
    );
}

#[test]
fn context_actor_selection_returns_the_error_and_the_actor_keeps_receiving() {
    let (system, dead) = system_with_dead_letter_probe();
    let (actor, received) = spawn(&system, "p");
    let errors: Arc<Mutex<Vec<Option<NumberFormatError>>>> = Arc::default();

    let returned = errors.clone();
    let select = move |ctx: &mut ActorContext| {
        for path in [
            "//[::1.2.3.99999999999]/a",
            "pekko://sys@[1:2:3:4:5:6:1.2.3.2147483648]:1/user",
        ] {
            returned
                .lock()
                .unwrap()
                .push(ctx.actor_selection(path).err());
        }
        let me = ctx.self_ref();
        ctx.actor_selection("//[::1.2.3.256]/a")
            .unwrap()
            .tell("not-numeric", Some(&me));
    };
    actor.tell(Run(Box::new(select)), None);
    actor.tell("barrier", None);

    // the actor receives what was sent behind the failed selections
    assert_eq!(lines(&received, 1), ["received barrier"]);
    let errors = std::mem::take(&mut *errors.lock().unwrap());
    let [relative, absolute] = <[_; 2]>::try_from(errors).unwrap();
    assert_number_format(relative, "99999999999");
    assert_number_format(absolute, "2147483648");

    system
        .actor_selection("/deadLetters")
        .unwrap()
        .tell("last", None);
    assert_eq!(
        lines(&dead, 2),
        [
            "dead not-numeric from /user/p to /deadLetters",
            "dead last from /deadLetters to /deadLetters",
        ]
    );
}
