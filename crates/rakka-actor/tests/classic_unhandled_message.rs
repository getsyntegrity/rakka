// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/Actor.scala and actor-tests/src/test/scala/org/apache/pekko/actor/LocalActorRefProviderSpec.scala (Apache-2.0).
//! Where an `UnhandledMessage` goes on the event stream, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{Channel, DeadLetter, UnhandledMessage};

fn next(events: &Receiver<String>) -> String {
    events
        .recv_timeout(Duration::from_secs(10))
        .expect("an event")
}

/// Reports every dead letter and unhandled message it is told, and the texts sent to it to close a sequence.
struct Reports(Sender<String>);
impl Actor for Reports {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let line = if let Some(u) = msg.downcast_ref::<UnhandledMessage>() {
            let text = u.message.downcast_ref::<&str>().expect("a text");
            format!("unhandled {text} {}", u.recipient.path())
        } else if let Some(d) = msg.downcast_ref::<DeadLetter>() {
            let text = d.message.downcast_ref::<&str>().expect("a text");
            format!("dead letter {text}")
        } else {
            let text = msg.downcast_ref::<&str>().expect("a text");
            (*text).to_owned()
        };
        self.0.send(line).unwrap();
        Ok(Handled::Yes)
    }
}

/// `UnhandledMessage extends AllDeadLetters` (`Actor.scala:297-302`).
#[test]
fn a_subscriber_of_all_dead_letters_is_told_the_unhandled_messages() {
    let system = RunningSystem::create("t-unhandled-all");
    let (published, events) = channel();
    let listener = system
        .actor_of(Props::new(move || Reports(published.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::AllDeadLetters);

    system.guardian().tell("nobody handles this", None);

    assert_eq!(
        next(&events),
        "unhandled nobody handles this pekko://t-unhandled-all/user"
    );
}

/// `LocalActorRefProviderSpec` (`:68-106`): a message to a guardian is an `UnhandledMessage`, not a dead letter.
#[test]
fn a_message_no_guardian_acts_upon_is_no_dead_letter() {
    let system = RunningSystem::create("t-guardians-no-dl");
    let (published, events) = channel();
    let listener = system
        .actor_of(Props::new(move || Reports(published.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::DeadLetter);
    system
        .event_stream()
        .subscribe(&listener, Channel::UnhandledMessage);

    for path in ["/", "/user", "/system"] {
        system.actor_selection(path).unwrap().tell("ignored", None);
        let line = next(&events);
        assert!(line.starts_with("unhandled ignored "), "{path}: {line}");
    }
    // published after the three: a dead letter of one of them would come before it
    system.dead_letters().tell("last", None);
    assert_eq!(next(&events), "dead letter last");
}
