// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/DeadLetterSupressionSpec.scala (Apache-2.0).
//! `DeadLetterSupressionSpec.scala:74-106`: a user's message marked `DeadLetterSuppression` told to `deadLetters`.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, settle_for_absence, snapshot_of, wait_until};

use std::sync::{Arc, Mutex};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{Channel, DeadLetter, SuppressedDeadLetter};

struct NormalMsg;
/// `case object SuppressedMsg extends DeadLetterSuppression`: marked in each system that is told about it.
struct SuppressedMsg;

type Log = Arc<Mutex<Vec<String>>>;

/// The spec's probes: one line per event, with the message and the recipient; the sender must be the test actor.
struct Listener {
    test_actor: ActorRef,
    log: Log,
}

impl Actor for Listener {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let (kind, message, sender, recipient) = if let Some(d) = msg.downcast_ref::<DeadLetter>() {
            ("DeadLetter", &d.message, &d.sender, &d.recipient)
        } else if let Some(d) = msg.downcast_ref::<SuppressedDeadLetter>() {
            ("SuppressedDeadLetter", &d.message, &d.sender, &d.recipient)
        } else {
            return Ok(Handled::No);
        };
        let message = if message.is::<NormalMsg>() {
            "NormalMsg"
        } else if message.is::<SuppressedMsg>() {
            "SuppressedMsg"
        } else {
            "other"
        };
        assert!(*sender == self.test_actor);
        let line = format!("{kind} {message} {}", recipient.path());
        self.log.lock().unwrap().push(line);
        Ok(Handled::Yes)
    }
}

struct TestActor;

impl Actor for TestActor {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

fn expect(log: &Log, expected: &[&str]) {
    wait_until("the events", || log.lock().unwrap().len() >= expected.len());
    assert_eq!(snapshot_of(log), expected);
}

#[test]
fn must_suppress_message_from_default_dead_letters_logging_sent_to_dead_letters() {
    let system = RunningSystem::create("suppression-spec");
    system
        .event_stream()
        .suppress_dead_letters_of::<SuppressedMsg>();
    let test_actor = system.actor_of(Props::new(|| TestActor)).unwrap();
    let subscribed_to = |channel: Channel| {
        let log = Log::default();
        let (sender, recorded) = (test_actor.clone(), log.clone());
        let listener = system
            .actor_of(Props::new(move || Listener {
                test_actor: sender.clone(),
                log: recorded.clone(),
            }))
            .unwrap();
        system.event_stream().subscribe(&listener, channel);
        log
    };
    let dead = subscribed_to(Channel::DeadLetter);
    let suppressed = subscribed_to(Channel::SuppressedDeadLetter);
    let all = subscribed_to(Channel::AllDeadLetters);
    let normal = "DeadLetter NormalMsg pekko://suppression-spec/deadLetters";
    let hidden = "SuppressedDeadLetter SuppressedMsg pekko://suppression-spec/deadLetters";

    system.dead_letters().tell(SuppressedMsg, Some(&test_actor));
    system.dead_letters().tell(NormalMsg, Some(&test_actor));

    expect(&dead, &[normal]);
    expect(&suppressed, &[hidden]);
    expect(&all, &[hidden, normal]);
    settle_for_absence();
    expect(&dead, &[normal]);
    expect(&suppressed, &[hidden]);
    expect(&all, &[hidden, normal]);

    // unwrap for ActorSelection
    let selection = system
        .actor_selection(&system.dead_letters().path().to_string())
        .unwrap();
    selection.tell(SuppressedMsg, Some(&test_actor));
    selection.tell(NormalMsg, Some(&test_actor));

    expect(&dead, &[normal, normal]);
    expect(&suppressed, &[hidden, hidden]);
    settle_for_absence();
    expect(&dead, &[normal, normal]);
}
