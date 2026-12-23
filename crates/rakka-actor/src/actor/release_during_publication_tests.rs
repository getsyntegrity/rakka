// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala:174-187 and event/EventStream.scala:51-54 (Apache-2.0).
//! The event stream may hold the last reference to a subscriber, so removing it can run the user's `Drop`. That `Drop` can use
//! the stream or panic, and in both cases the stream stays usable. Each operation runs on its own thread with a deadline: one
//! that deadlocks fails the test and leaves its thread behind.

use crate::actor::ActorPath;
use crate::actor::actor_ref::{ActorRef, InternalActorRef};
use crate::actor::cell::ActorCell;
use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::system::ActorSystem;
use crate::dispatch::message_queue::{Envelope, MailboxType, MessageQueue};
use crate::dispatch::sysmsg::SystemMessage;
use crate::event::{Channel, Dropped, EventStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DEADLINE: Duration = Duration::from_secs(5);

type OnDrop = Box<dyn FnOnce() + Send>;

/// A subscriber that runs `on_drop` when its last reference goes away.
struct Subscriber {
    path: ActorPath,
    terminated: bool,
    /// Where the reason of every `Dropped` delivered to it is reported.
    received: Option<Mutex<Sender<String>>>,
    on_drop: Mutex<Option<OnDrop>>,
    /// The cell whose last reference this subscriber is.
    _cell: Option<Arc<ActorCell>>,
}

impl InternalActorRef for Subscriber {
    fn path(&self) -> &ActorPath {
        &self.path
    }
    fn tell(&self, msg: AnyMessage, _sender: Option<ActorRef>) {
        if let (Some(received), Some(dropped)) = (&self.received, msg.downcast_ref::<Dropped>()) {
            let _ = received.lock().unwrap().send(dropped.reason.clone());
        }
    }
    fn send_system(&self, _msg: SystemMessage) {}
    fn stop(&self) {}
    fn is_terminated(&self) -> bool {
        self.terminated
    }
}

impl Drop for Subscriber {
    fn drop(&mut self) {
        if let Some(on_drop) = self.on_drop.get_mut().unwrap().take() {
            on_drop();
        }
    }
}

fn subscriber(name: &str, terminated: bool) -> Subscriber {
    Subscriber {
        path: ActorPath::from_string(&format!("pekko://kcr/user/{name}")).unwrap(),
        terminated,
        received: None,
        on_drop: Mutex::new(None),
        _cell: None,
    }
}

fn dropping(name: &str, terminated: bool, on_drop: impl FnOnce() + Send + 'static) -> ActorRef {
    let mut subscriber = subscriber(name, terminated);
    subscriber.on_drop = Mutex::new(Some(Box::new(on_drop)));
    ActorRef(Arc::new(subscriber))
}

/// Subscribes a live recorder to `Dropped` events.
fn record(events: &EventStream) -> Receiver<String> {
    let (tx, rx) = channel();
    let mut recorder = subscriber("recorder", false);
    recorder.received = Some(Mutex::new(tx));
    events.subscribe(&ActorRef(Arc::new(recorder)), Channel::Dropped);
    rx
}

/// A stream with its recorder. It is never destroyed: after a failure its subscribers could panic a second time.
fn stream() -> (Arc<EventStream>, Receiver<String>) {
    let events = EventStream::new();
    std::mem::forget(events.clone());
    let received = record(&events);
    (events, received)
}

fn publish(events: &EventStream, reason: &str) {
    events.publish_dropped(Dropped {
        message: Arc::new(()),
        reason: reason.to_owned(),
        sender: None,
        recipient: None,
    });
}

/// Runs `operation` on its own thread; fails if it panics or has not returned by the deadline.
fn returns(what: &str, operation: impl FnOnce() + Send + 'static) {
    let (done_tx, done) = channel();
    std::thread::spawn(move || {
        operation();
        let _ = done_tx.send(());
    });
    done.recv_timeout(DEADLINE).expect(what);
}

fn publication_returns(events: &Arc<EventStream>, reason: &'static str) {
    let events = events.clone();
    returns("the publication returns", move || publish(&events, reason));
}

fn next(received: &Receiver<String>) -> String {
    received
        .recv_timeout(DEADLINE)
        .expect("the event is delivered")
}

#[test]
fn a_terminated_subscriber_is_released_by_the_publication_that_finds_it() {
    let (events, received) = stream();
    let (released_tx, released) = channel();
    let doomed = dropping("doomed", true, move || released_tx.send(()).unwrap());
    events.subscribe(&doomed, Channel::Dropped);
    drop(doomed);

    publication_returns(&events, "first");

    assert!(released.try_recv().is_ok(), "released before it returned");
    assert_eq!(next(&received), "first");
}

#[test]
fn a_publication_releases_a_subscriber_that_publishes_with_the_stream_unlocked() {
    let (events, received) = stream();
    let from_drop = events.clone();
    let doomed = dropping("doomed", true, move || publish(&from_drop, "from the drop"));
    events.subscribe(&doomed, Channel::Dropped);
    drop(doomed);

    publication_returns(&events, "first");

    let mut reasons = [next(&received), next(&received)];
    reasons.sort();
    assert_eq!(reasons, ["first", "from the drop"]);
    publication_returns(&events, "second");
    assert_eq!(next(&received), "second");
}

#[test]
fn unsubscribe_releases_a_subscriber_that_publishes_with_the_stream_unlocked() {
    let (events, received) = stream();
    let from_drop = events.clone();
    let doomed = dropping("doomed", false, move || {
        publish(&from_drop, "from the drop")
    });
    events.subscribe(&doomed, Channel::Dropped);
    drop(doomed);
    // another reference equal to the one the stream holds
    let same_actor = ActorRef(Arc::new(subscriber("doomed", false)));

    let unsubscribing = events.clone();
    returns("unsubscribe returns", move || {
        unsubscribing.unsubscribe(&same_actor)
    });

    assert_eq!(next(&received), "from the drop");
}

#[test]
fn a_publication_releases_a_subscriber_whose_drop_panics_and_the_stream_stays_usable() {
    let (events, received) = stream();
    let doomed = dropping("doomed", true, || panic!("the drop of a subscriber"));
    events.subscribe(&doomed, Channel::Dropped);
    drop(doomed);

    publication_returns(&events, "first");

    assert_eq!(next(&received), "first");
    publication_returns(&events, "second");
    assert_eq!(next(&received), "second");
}

/// Two panics under one guard abort the process.
#[test]
fn a_publication_releases_two_subscribers_whose_drops_panic() {
    let (events, received) = stream();
    for name in ["doomed", "also-doomed"] {
        let doomed = dropping(name, true, || panic!("the drop of a subscriber"));
        events.subscribe(&doomed, Channel::Dropped);
    }

    publication_returns(&events, "first");

    assert_eq!(next(&received), "first");
    publication_returns(&events, "second");
    assert_eq!(next(&received), "second");
}

#[test]
fn unsubscribe_releases_a_subscriber_whose_drop_panics_and_the_stream_stays_usable() {
    let (events, received) = stream();
    let doomed = dropping("doomed", false, || panic!("the drop of a subscriber"));
    events.subscribe(&doomed, Channel::Dropped);
    drop(doomed);
    let same_actor = ActorRef(Arc::new(subscriber("doomed", false)));

    let unsubscribing = events.clone();
    returns("unsubscribe returns", move || {
        unsubscribing.unsubscribe(&same_actor)
    });

    publication_returns(&events, "after");
    assert_eq!(next(&received), "after");
}

/// A mailbox whose queue publishes when it is destroyed.
struct PublishingMailbox(Arc<EventStream>);

impl MailboxType for PublishingMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(PublishingQueue(self.0.clone()))
    }
}

struct PublishingQueue(Arc<EventStream>);

impl MessageQueue for PublishingQueue {
    fn enqueue(&self, _receiver: &ActorRef, _envelope: Envelope) -> bool {
        true
    }
    fn dequeue(&self) -> Option<Envelope> {
        None
    }
    fn number_of_messages(&self) -> usize {
        0
    }
    fn has_messages(&self) -> bool {
        false
    }
    fn clean_up(&self, _owner: &ActorRef, _dead_letters: &dyn MessageQueue) {}
}

impl Drop for PublishingQueue {
    fn drop(&mut self) {
        publish(&self.0, "from the queue");
    }
}

struct Idle;

impl Actor for Idle {
    fn receive(&mut self, _ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        Ok(Handled::Yes)
    }
}

/// The real chain of CR-14: the stream holds the last reference to a cell, and the cell holds the user's queue. The cell is
/// never started, so no other thread holds it.
#[test]
fn a_publication_releases_a_cell_whose_user_queue_publishes() {
    let system = ActorSystem::create("kcr").unwrap();
    let events = system.0.events.clone();
    let received = record(&events);
    let props = Props::new(|| Idle).with_mailbox(PublishingMailbox(events.clone()));
    let mut closed = subscriber("closed", true);
    let cell = ActorCell::new_local(
        &system.0,
        system.0.dispatcher.clone(),
        props,
        ActorRef(Arc::new(subscriber("parent", false))),
        closed.path.clone(),
    )
    .expect("the cell is made");
    assert_eq!(Arc::strong_count(&cell), 1);
    closed._cell = Some(cell);
    events.subscribe(&ActorRef(Arc::new(closed)), Channel::Dropped);

    publication_returns(&events, "first");

    let mut reasons = [next(&received), next(&received)];
    reasons.sort();
    assert_eq!(reasons, ["first", "from the queue"]);
}
