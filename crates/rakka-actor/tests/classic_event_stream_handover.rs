// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala:174-187, event/EventStream.scala:51-54 and actor/RepointableActorRef.scala (Apache-2.0).
//! `actorOf` with a mailbox that publishes while the queued messages are handed to the new cell, and a second thread that
//! publishes to the same subscriber meanwhile. Both must end.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{Gate, RunningSystem, wait_until};

use std::collections::VecDeque;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::actor::system::ActorSystem;
use rakka_actor::config::Config;
use rakka_actor::dispatch::message_queue::{Envelope, MailboxType, MessageQueue};
use rakka_actor::event::{Channel, DeadLetter, Dropped};

/// Holds the creation of the queue until `created` is released, so the messages are queued on the unstarted reference, and
/// holds the hand-over of "m1" until `handed_over` is released. The hand-over of "m2" publishes a `Dropped`.
#[derive(Clone)]
struct GatedMailbox {
    system: ActorSystem,
    created: Arc<Gate>,
    handed_over: Arc<Gate>,
}

struct GatedQueue {
    mailbox: GatedMailbox,
    queued: Mutex<VecDeque<Envelope>>,
}

impl MailboxType for GatedMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        self.created.hold_until_released();
        Box::new(GatedQueue {
            mailbox: self.clone(),
            queued: Mutex::default(),
        })
    }
}

impl MessageQueue for GatedQueue {
    fn enqueue(&self, _receiver: &ActorRef, envelope: Envelope) -> bool {
        match envelope.message.downcast_ref::<&str>() {
            Some(&"m1") => self.mailbox.handed_over.hold_until_released(),
            Some(&"m2") => publish(&self.mailbox.system, "from the hand-over"),
            _ => {}
        }
        self.queued.lock().unwrap().push_back(envelope);
        true
    }
    fn dequeue(&self) -> Option<Envelope> {
        self.queued.lock().unwrap().pop_front()
    }
    fn number_of_messages(&self) -> usize {
        self.queued.lock().unwrap().len()
    }
    fn has_messages(&self) -> bool {
        !self.queued.lock().unwrap().is_empty()
    }
    fn clean_up(&self, _owner: &ActorRef, _dead_letters: &dyn MessageQueue) {}
}

fn publish(system: &ActorSystem, reason: &str) {
    system.event_stream().publish_dropped(Dropped {
        message: Arc::new(()),
        reason: reason.to_owned(),
        sender: None,
        recipient: None,
    });
}

/// Reports the text messages it receives, the reason of every `Dropped` and the text of every `DeadLetter`.
struct Reporter(Sender<String>);

impl Actor for Reporter {
    fn receive(&mut self, _ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if let Some(&text) = msg.downcast_ref::<&str>() {
            let _ = self.0.send(text.to_owned());
        } else if let Some(dropped) = msg.downcast_ref::<Dropped>() {
            let _ = self.0.send(dropped.reason.clone());
        } else if let Some(dead) = msg.downcast_ref::<DeadLetter>() {
            let text = dead.message.downcast_ref::<&str>().copied();
            let _ = self.0.send(format!("dead letter {}", text.unwrap_or("?")));
        }
        Ok(Handled::Yes)
    }
}

fn reporter(reports: Sender<String>) -> Props {
    Props::new(move || Reporter(reports.clone()))
}

#[test]
fn a_hand_over_that_publishes_ends_while_another_thread_publishes_to_that_actor() {
    let system = RunningSystem::create("kcr");
    let mailbox = GatedMailbox {
        system: (*system).clone(),
        created: Arc::default(),
        handed_over: Arc::default(),
    };

    // subscribed first, so it shows that the publication of the second thread started delivering
    let (witness_tx, witness_seen) = channel();
    let witness = system.actor_of(reporter(witness_tx)).unwrap();
    witness.tell("started", None);
    witness_seen.recv_timeout(Duration::from_secs(5)).unwrap();
    system.event_stream().subscribe(&witness, Channel::Dropped);

    let (actor_tx, actor_seen) = channel();
    let actor = system
        .actor_of_named(reporter(actor_tx).with_mailbox(mailbox.clone()), "gated")
        .unwrap();
    wait_until("the queue to be asked for", || mailbox.created.entered());
    system.event_stream().subscribe(&actor, Channel::Dropped);
    actor.tell("m1", None);
    actor.tell("m2", None);
    mailbox.created.release();
    wait_until("the hand-over of m1", || mailbox.handed_over.entered());

    let publishing_system = (*system).clone();
    let publisher = std::thread::spawn(move || publish(&publishing_system, "from outside"));
    // nothing to await if the publication is stuck before it delivers to anyone: the hand-over goes on after this anyway
    let _ = witness_seen.recv_timeout(Duration::from_millis(500));
    mailbox.handed_over.release();

    for expected in ["m1", "m2", "from the hand-over", "from outside"] {
        assert_eq!(
            actor_seen.recv_timeout(Duration::from_secs(5)).as_deref(),
            Ok(expected),
            "the hand-over ends and the actor runs"
        );
    }
    wait_until("the publication to end", || publisher.is_finished());
}

/// Q-EVT-14 through the public API: the actor being handed over is subscribed to `DeadLetter`. One message sent to it is
/// reported once, and it still receives what was queued and what is sent afterwards.
fn assert_one_report_for_an_actor_in_hand_over(configured_timeout: &str) {
    let config = format!("pekko.actor.unstarted-push-timeout = {configured_timeout}");
    let system =
        ActorSystem::create_from_config("kcr", Config::parse_string(&config).unwrap()).unwrap();
    let mailbox = GatedMailbox {
        system: system.clone(),
        created: Arc::default(),
        handed_over: Arc::default(),
    };

    let (witness_tx, witness_seen) = channel();
    let witness = system.actor_of(reporter(witness_tx)).unwrap();
    let next = || witness_seen.recv_timeout(Duration::from_secs(5)).unwrap();
    witness.tell("started", None);
    assert_eq!(next(), "started");
    system
        .event_stream()
        .subscribe(&witness, Channel::DeadLetter);

    let (actor_tx, actor_seen) = channel();
    let actor = system
        .actor_of_named(reporter(actor_tx).with_mailbox(mailbox.clone()), "gated")
        .unwrap();
    wait_until("the queue to be asked for", || mailbox.created.entered());
    system.event_stream().subscribe(&actor, Channel::DeadLetter);
    actor.tell("m1", None);
    mailbox.created.release();
    wait_until("the hand-over of m1", || mailbox.handed_over.entered());

    let target = actor.clone();
    let sender = std::thread::spawn(move || target.tell("lost", None));
    wait_until("the send to return", || sender.is_finished());
    witness.tell("end", None); // behind every report, which was published before the send returned
    assert_eq!([next(), next()], ["dead letter lost", "end"]);

    mailbox.handed_over.release();
    assert_eq!(
        actor_seen.recv_timeout(Duration::from_secs(5)).as_deref(),
        Ok("m1")
    );
    // the hand-over may still be ending, and a send that finds it running is dropped at once: send until one arrives
    wait_until("a later message to arrive", || {
        actor.tell("later", None);
        actor_seen
            .recv_timeout(Duration::from_millis(10))
            .as_deref()
            == Ok("later")
    });
    system
        .terminate()
        .wait(Duration::from_secs(10))
        .expect("system terminated")
        .expect("terminated normally");
}

#[test]
fn a_dead_letter_subscriber_in_hand_over_is_reported_once_after_a_positive_timeout() {
    assert_one_report_for_an_actor_in_hand_over("50ms");
}

#[test]
fn a_dead_letter_subscriber_in_hand_over_is_reported_once_with_a_zero_timeout() {
    assert_one_report_for_an_actor_in_hand_over("0ms");
}

#[test]
fn a_dead_letter_subscriber_in_hand_over_is_reported_once_with_a_negative_timeout() {
    assert_one_report_for_an_actor_in_hand_over("-1ms");
}
