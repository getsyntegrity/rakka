// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorRef.scala (Apache-2.0).
//! `Dropped` on the event stream, with a real subscriber.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{Channel, DeadLetter, Dropped};

struct Reports(&'static str, Sender<String>);
impl Actor for Reports {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let line = if let Some(d) = msg.downcast_ref::<Dropped>() {
            let text = d.message.downcast_ref::<&str>().expect("a text");
            let sender = d.sender.as_ref().map(|s| s.path().to_string());
            let recipient = d.recipient.as_ref().expect("a recipient").path();
            format!(
                "{} dropped {text} {} {sender:?} {recipient}",
                self.0, d.reason
            )
        } else if msg.is::<DeadLetter>() {
            format!("{} dead letter", self.0)
        } else {
            return Ok(Handled::No);
        };
        self.1.send(line).unwrap();
        Ok(Handled::Yes)
    }
}

/// `Dropped extends AllDeadLetters` and is no `DeadLetter`; without a sender it keeps none (`ActorRef.scala:594-603`).
#[test]
fn a_dropped_message_reaches_its_own_channel_and_all_dead_letters() {
    let system = RunningSystem::create("t-dropped");
    let (published, events) = channel();
    let subscribe = |name: &'static str, to: Channel| {
        let published = published.clone();
        let listener = system
            .actor_of(Props::new(move || Reports(name, published.clone())))
            .unwrap();
        system.event_stream().subscribe(&listener, to);
    };
    subscribe("own", Channel::Dropped);
    subscribe("all", Channel::AllDeadLetters);
    subscribe("letters", Channel::DeadLetter);

    system.event_stream().publish_dropped(Dropped {
        message: Arc::new("m"),
        reason: "full".to_owned(),
        sender: None,
        recipient: Some(system.guardian()),
    });
    let next = || {
        events
            .recv_timeout(Duration::from_secs(10))
            .expect("an event")
    };
    let mut told = [next(), next()];
    told.sort();
    // published after it: the `DeadLetter` subscriber gets this one and nothing before
    system.dead_letters().tell("last", None);
    let mut after = [next(), next()];
    after.sort();

    let dropped = "dropped m full None pekko://t-dropped/user";
    assert_eq!(told, [format!("all {dropped}"), format!("own {dropped}")]);
    assert_eq!(after, ["all dead letter", "letters dead letter"]);
}
