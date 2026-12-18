// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala and actor-tests/src/test/scala/org/apache/pekko/actor/DeadLetterSupressionSpec.scala (Apache-2.0).
//! A `DeadLetterSuppression` message that a selection cannot deliver (Q-REF-10), with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, PoisonPill, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::event::{Channel, DeadLetter, SuppressedDeadLetter};

type Told = (&'static str, ActorRef);

/// Reports the kind and the recipient of every dead letter it is told.
struct Reports(Sender<Told>);
impl Actor for Reports {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let told = if let Some(d) = msg.downcast_ref::<SuppressedDeadLetter>() {
            assert!(d.message.is::<PoisonPill>());
            ("suppressed", d.recipient.clone())
        } else if let Some(d) = msg.downcast_ref::<DeadLetter>() {
            ("dead letter", d.recipient.clone())
        } else {
            return Ok(Handled::No);
        };
        self.0.send(told).unwrap();
        Ok(Handled::Yes)
    }
}

fn all_dead_letters(system: &ActorSystem) -> Receiver<Told> {
    let (published, events) = channel();
    let listener = system
        .actor_of(Props::new(move || Reports(published.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::AllDeadLetters);
    events
}

fn next(events: &Receiver<Told>) -> Told {
    events
        .recv_timeout(Duration::from_secs(10))
        .expect("a dead letter")
}

/// `DeadLetterSupressionSpec` "unwrap for ActorSelection" (`:64-71`, `:99-105`): one event each, in the order sent.
#[test]
fn a_selection_that_finds_no_actor_publishes_the_suppressed_message_once() {
    let system = RunningSystem::create("t-selection-suppressed");
    let events = all_dead_letters(&system);

    for path in ["/user/missing", "/deadLetters/below"] {
        let selection = system.actor_selection(path).unwrap();
        selection.tell(PoisonPill, None);
        selection.tell("normal", None);
        let recipient = if path.starts_with("/deadLetters") {
            system.dead_letters().path().to_string()
        } else {
            format!("pekko://t-selection-suppressed{path}")
        };
        for kind in ["suppressed", "dead letter"] {
            let (told, to) = next(&events);
            assert_eq!((told, to.path().to_string()), (kind, recipient.clone()));
        }
    }
}

/// `EmptyLocalActorRef.!` of a `DeadLetter`: only what `specialHandle` takes of its message (`ActorRef.scala:686-687`).
#[test]
fn a_dead_letter_told_to_the_recipient_of_a_miss_publishes_only_a_suppressed_message() {
    let system = RunningSystem::create("t-wrapped-suppressed");
    let events = all_dead_letters(&system);
    system
        .actor_selection("/user/missing")
        .unwrap()
        .tell("x", None);
    let (_, missed) = next(&events);
    let wrapped = |message: AnyMessage| DeadLetter {
        message,
        sender: system.dead_letters(),
        recipient: missed.clone(),
    };

    missed.tell(wrapped(Arc::new("never again")), None);
    missed.tell(wrapped(Arc::new(PoisonPill)), None);
    missed.tell("after", None);

    assert_eq!(next(&events), ("suppressed", missed.clone()));
    assert_eq!(next(&events), ("dead letter", missed.clone()));
}
