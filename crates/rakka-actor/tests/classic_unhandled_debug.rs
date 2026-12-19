// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala and actor-tests/src/test/scala/org/apache/pekko/event/EventStreamSpec.scala (Apache-2.0).
//! `pekko.actor.debug.unhandled`: the `Debug` the system publishes for every `UnhandledMessage`, with real actors.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::{ActorSystem, Settings};
use rakka_actor::config::Config;
use rakka_actor::event::{Channel, DebugEvent, UnhandledMessage};

struct Reports(Sender<String>);
impl Actor for Reports {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let line = if let Some(d) = msg.downcast_ref::<DebugEvent>() {
            format!("debug {} {} {}", d.log_source, d.log_class, d.message)
        } else if let Some(u) = msg.downcast_ref::<UnhandledMessage>() {
            format!("unhandled {}", u.recipient.path())
        } else {
            return Ok(Handled::No);
        };
        self.0.send(line).unwrap();
        Ok(Handled::Yes)
    }
}

struct Silent;
impl Actor for Silent {}

fn next(events: &Receiver<String>) -> String {
    events
        .recv_timeout(Duration::from_secs(10))
        .expect("an event")
}

fn listen(system: &ActorSystem, channels: &[Channel]) -> (ActorRef, Receiver<String>) {
    let (published, events) = channel();
    let listener = system
        .actor_of(Props::new(move || Reports(published.clone())))
        .unwrap();
    for to in channels {
        system.event_stream().subscribe(&listener, *to);
    }
    (listener, events)
}

fn debugging(name: &str) -> RunningSystem {
    let settings = Settings {
        debug_unhandled: true,
        ..Settings::default()
    };
    RunningSystem::create_with_settings(name, settings)
}

/// `EventStreamSpec` "manage sub-channels" of the unhandled messages (`:137-153`).
#[test]
fn a_published_unhandled_message_is_also_a_debug_of_its_recipient() {
    let system = debugging("t-unhandled-debug");
    let (_, events) = listen(&system, &[Channel::UnhandledMessage, Channel::Debug]);
    let dead_letters = system.dead_letters();

    system.event_stream().publish_unhandled(UnhandledMessage {
        message: Arc::new(42_i32),
        sender: dead_letters.clone(),
        recipient: dead_letters,
    });

    let mut told = [next(&events), next(&events)];
    told.sort();
    assert_eq!(
        told,
        [
            "debug pekko://t-unhandled-debug/deadLetters org.apache.pekko.actor.DeadLetterActorRef \
             unhandled message from Actor[pekko://t-unhandled-debug/deadLetters]: 42",
            "unhandled pekko://t-unhandled-debug/deadLetters",
        ]
    );
}

/// The message of a type the runtime cannot turn into text is not shown (Q-EVT-10).
#[test]
fn the_debug_of_a_message_without_text_does_not_show_it() {
    struct Opaque;
    let system = debugging("t-unhandled-opaque");
    let (_, events) = listen(&system, &[Channel::Debug]);
    let silent = system
        .actor_of_named(Props::new(|| Silent), "silent")
        .unwrap();

    silent.tell(Opaque, Some(&silent));

    assert_eq!(
        next(&events),
        format!(
            "debug pekko://t-unhandled-opaque/user/silent org.apache.pekko.actor.RepointableActorRef \
             unhandled message from {silent}: <message without text>"
        )
    );
}

#[test]
fn without_the_flag_there_is_no_forwarder_and_no_debug() {
    let system = RunningSystem::create("t-unhandled-quiet");
    let (listener, events) = listen(&system, &[Channel::UnhandledMessage, Channel::Debug]);

    system.guardian().tell("ignored", None);
    system.guardian().tell("again", None);

    // a `Debug` of the first would come before the second `UnhandledMessage`
    assert_eq!(next(&events), "unhandled pekko://t-unhandled-quiet/user");
    assert_eq!(next(&events), "unhandled pekko://t-unhandled-quiet/user");
    system.stop(&listener);
}

/// The configuration key starts the forwarder; a message sent without a sender comes from `deadLetters`.
#[test]
fn the_configuration_key_turns_the_debug_on() {
    let config = Config::parse_string("pekko.actor.debug.unhandled = on").expect("HOCON");
    let system = ActorSystem::create_from_config("t-unhandled-config", config).unwrap();
    let (_, events) = listen(&system, &[Channel::Debug]);

    system.guardian().tell("ignored", None);

    assert_eq!(
        next(&events),
        "debug pekko://t-unhandled-config/user org.apache.pekko.actor.LocalActorRef \
         unhandled message from Actor[pekko://t-unhandled-config/deadLetters]: ignored"
    );
    system.terminate().wait(Duration::from_secs(10));
}

/// The root guardian's reference is an anonymous subclass of `LocalActorRef` (`ActorRefProvider.scala:546-559`).
#[test]
fn the_debug_of_the_root_guardian_names_the_class_of_its_own_reference() {
    let system = debugging("t-unhandled-root");
    let (_, events) = listen(&system, &[Channel::Debug]);

    system.actor_selection("/").unwrap().tell("ignored", None);

    assert_eq!(
        next(&events),
        "debug pekko://t-unhandled-root/ org.apache.pekko.actor.LocalActorRefProvider$$anon$2 \
         unhandled message from Actor[pekko://t-unhandled-root/deadLetters]: ignored"
    );
}
