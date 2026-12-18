// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Mailbox.scala:354-368 (Apache-2.0).
//! `cleanUp`: what is still queued when a mailbox closes becomes dead letters with its sender, its recipient and its order.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::{RunningSystem, settle_for_absence, snapshot_of, wait_until};

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{Channel, DeadLetter};

const WAIT: Duration = Duration::from_secs(10);

/// Reports that its turn started and stays in it until released.
struct Held(Sender<()>, Arc<Mutex<Receiver<()>>>);

impl Actor for Held {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        self.0.send(()).unwrap();
        let released = self.1.lock().unwrap().recv_timeout(WAIT);
        released.expect("released by the test");
        Ok(Handled::Yes)
    }
}

/// Creates the held child, hands it to the test, and stops it on the first message, reporting once `stop` returned.
struct Parent {
    child: Props,
    created: Sender<ActorRef>,
    stop_queued: Sender<()>,
    running: Option<ActorRef>,
}

impl Actor for Parent {
    fn pre_start(&mut self, ctx: &mut ActorContext) -> Result<(), Failure> {
        let child = ctx.actor_of(self.child.clone()).unwrap();
        self.running = Some(child.clone());
        self.created.send(child).unwrap();
        Ok(())
    }

    fn receive(&mut self, ctx: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        ctx.stop(self.running.as_ref().expect("created in pre_start"));
        self.stop_queued.send(()).unwrap();
        Ok(Handled::Yes)
    }
}

type Log = Arc<Mutex<Vec<(String, ActorRef, ActorRef)>>>;

struct RecordsDeadLetters(Log);

impl Actor for RecordsDeadLetters {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(dead) = msg.downcast_ref::<DeadLetter>() else {
            return Ok(Handled::No);
        };
        let text = dead.message.downcast_ref::<&str>().unwrap().to_string();
        let entry = (text, dead.sender.clone(), dead.recipient.clone());
        self.0.lock().unwrap().push(entry);
        Ok(Handled::Yes)
    }
}

struct Idle;

impl Actor for Idle {
    fn receive(&mut self, _: &mut ActorContext, _: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

#[test]
fn messages_still_queued_when_the_mailbox_closes_keep_sender_recipient_and_order() {
    let system = RunningSystem::create("cleanup-sender");
    let sender = system.actor_of(Props::new(|| Idle)).unwrap();
    let dead = Log::default();
    let recorded = dead.clone();
    let listener = system
        .actor_of(Props::new(move || RecordsDeadLetters(recorded.clone())))
        .unwrap();
    system
        .event_stream()
        .subscribe(&listener, Channel::DeadLetter);
    let (started, turn_started) = channel();
    let (release, released) = channel();
    let released = Arc::new(Mutex::new(released));
    let (created, child) = channel();
    let (stop_queued, stopping) = channel();
    let held = Props::new(move || Held(started.clone(), released.clone()));
    let parent = system
        .actor_of(Props::new(move || Parent {
            child: held.clone(),
            created: created.clone(),
            stop_queued: stop_queued.clone(),
            running: None,
        }))
        .unwrap();
    let child = child.recv_timeout(WAIT).unwrap();

    child.tell("hold", None);
    turn_started.recv_timeout(WAIT).unwrap();
    child.tell("one", Some(&sender));
    child.tell("two", Some(&sender));
    parent.tell((), None);
    stopping.recv_timeout(WAIT).unwrap();
    release.send(()).unwrap();

    wait_until("two dead letters", || dead.lock().unwrap().len() >= 2);
    settle_for_absence();
    let expected = ["one", "two"].map(|text| (text.to_owned(), sender.clone(), child.clone()));
    assert!(snapshot_of(&dead) == expected);
}
