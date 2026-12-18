// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/event/EventBusSpec.scala (Apache-2.0).
//! The shared suite of `EventBusSpec` (AC-EVT-001, spec lines 61-159) over `ScanningEventBusSpec` (AC-EVT-004, lines
//! 299-329), whose subscribers are procedures, and over the same classification with actors as subscribers.
//!
//! `testActor` is a channel: every subscriber pipes what it receives into it. The spec's tests share one bus and one
//! subscriber and run in order, so each port runs them in that order.

#[allow(dead_code)] // each test binary uses only some of the shared helpers
mod common;
use common::RunningSystem;

use std::cmp::Ordering;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::failure::Failure;
use rakka_actor::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use rakka_actor::event::{
    EventBus, LookupBus, LookupClassification, ScanningBus, ScanningClassification,
    compare_actor_subscribers,
};
use rakka_actor::util::helpers::compare_identity_hash;

/// The tests of `EventBusSpec`, for a bus whose event `n` is classified as `classifier_for(n)`. `drain` returns, sorted,
/// the events that reached the given subscribers since the last call, once nothing more is on its way.
fn event_bus_suite<B: EventBus<Event = i32>>(
    bus: &B,
    classifier_for: impl Fn(i32) -> B::Classifier,
    new_subscriber: impl Fn() -> B::Subscriber,
    drain: impl Fn(&[B::Subscriber]) -> Vec<i32>,
) where
    B::Subscriber: Clone,
{
    let (event, classifier) = (0, || classifier_for(0));
    let subscriber = new_subscriber();
    let add = |s: &B::Subscriber| bus.subscribe(s.clone(), classifier());
    let remove = |s: &B::Subscriber| bus.unsubscribe(s, &classifier());

    // allow subscribers; allow to unsubscribe already existing subscriber
    assert!(add(&subscriber));
    assert!(remove(&subscriber));
    // not allow to unsubscribe non-existing subscriber
    assert!(!remove(&new_subscriber()));
    // not allow for the same subscriber to subscribe to the same channel twice
    assert!(add(&subscriber));
    assert!(!add(&subscriber));
    assert!(remove(&subscriber));
    // not allow for the same subscriber to unsubscribe to the same channel twice
    assert!(add(&subscriber));
    assert!(remove(&subscriber));
    assert!(!remove(&subscriber));

    // allow to add multiple subscribers
    let many: Vec<B::Subscriber> = (0..10).map(|_| new_subscriber()).collect();
    for (n, s) in (0..).zip(&many) {
        assert!(bus.subscribe(s.clone(), classifier_for(n)));
    }
    for (n, s) in (0..).zip(&many) {
        assert!(bus.unsubscribe(s, &classifier_for(n)));
    }

    let one = std::slice::from_ref(&subscriber);
    // publishing events without any subscribers shouldn't be a problem
    bus.publish(&event);
    assert!(drain(one).is_empty());
    // publish the given event to the only subscriber
    add(&subscriber);
    bus.publish(&event);
    assert_eq!(drain(one), [event]);
    // publish to the only subscriber multiple times
    (0..3).for_each(|_| bus.publish(&event));
    assert_eq!(drain(one), [event; 3]);
    assert!(remove(&subscriber));

    // publish the given event to all intended subscribers
    assert!(many.iter().all(add));
    bus.publish(&event);
    assert_eq!(drain(&many), [event; 10]);
    assert!(many.iter().all(remove));

    // not publish the given event to any other subscribers than the intended ones
    let other = new_subscriber();
    add(&subscriber);
    bus.subscribe(other.clone(), classifier_for(1));
    bus.publish(&event);
    assert_eq!(drain(&[subscriber.clone(), other.clone()]), [event]);
    assert!(remove(&subscriber));
    assert!(bus.unsubscribe(&other, &classifier_for(1)));

    // not publish the given event to a former subscriber
    add(&subscriber);
    remove(&subscriber);
    bus.publish(&event);
    assert!(drain(one).is_empty());
}

type Procedure = Arc<dyn Fn(i32) + Send + Sync>;

/// `MyScanningEventBus`.
struct Procedures;

impl ScanningClassification for Procedures {
    type Event = i32;
    type Classifier = String;
    type Subscriber = Procedure;

    fn compare_classifiers(&self, a: &String, b: &String) -> Ordering {
        a.cmp(b)
    }

    fn compare_subscribers(&self, a: &Procedure, b: &Procedure) -> Ordering {
        compare_identity_hash(&**a, &**b)
    }

    fn matches(&self, classifier: &String, event: &i32) -> bool {
        event.to_string() == *classifier
    }

    fn publish_to(&self, event: &i32, subscriber: &Procedure) {
        subscriber(*event);
    }
}

#[test]
fn scanning_event_bus_with_procedures_passes_the_suite_of_event_bus_spec() {
    let (test_actor, received) = channel();
    event_bus_suite(
        &ScanningBus::new(Procedures),
        |n| n.to_string(),
        || -> Procedure {
            let pipe = test_actor.clone();
            Arc::new(move |n| pipe.send(n).unwrap())
        },
        // a publish runs the procedures before it returns
        |_| {
            let mut events: Vec<i32> = received.try_iter().collect();
            events.sort_unstable();
            events
        },
    );
}

/// `ActorEventBus` as a scanning bus: actors as subscribers, ordered as `compareTo` orders them.
struct Actors;

impl ScanningClassification for Actors {
    type Event = i32;
    type Classifier = String;
    type Subscriber = ActorRef;

    fn compare_classifiers(&self, a: &String, b: &String) -> Ordering {
        a.cmp(b)
    }

    fn compare_subscribers(&self, a: &ActorRef, b: &ActorRef) -> Ordering {
        compare_actor_subscribers(a, b)
    }

    fn matches(&self, classifier: &String, event: &i32) -> bool {
        event.to_string() == *classifier
    }

    fn publish_to(&self, event: &i32, subscriber: &ActorRef) {
        subscriber.tell(*event, None);
    }
}

/// Sent behind the events: what a forwarder has when this reaches it has been piped.
struct Marker;

/// `TestActorWrapperActor`: `None` on the channel stands for a marker.
struct Forwarder(Sender<Option<i32>>);

impl Actor for Forwarder {
    fn receive(&mut self, _: &mut ActorContext, message: &AnyMessage) -> Result<Handled, Failure> {
        let event = message.downcast_ref::<i32>().copied();
        if event.is_none() && message.downcast_ref::<Marker>().is_none() {
            return Ok(Handled::No);
        }
        self.0.send(event).unwrap();
        Ok(Handled::Yes)
    }
}

fn drain_actors(received: &Receiver<Option<i32>>, subscribers: &[ActorRef]) -> Vec<i32> {
    subscribers.iter().for_each(|s| s.tell(Marker, None));
    let (mut events, mut markers) = (Vec::new(), 0);
    while markers < subscribers.len() {
        match received.recv_timeout(Duration::from_secs(10)).unwrap() {
            Some(event) => events.push(event),
            None => markers += 1,
        }
    }
    events.sort_unstable();
    events
}

#[test]
fn scanning_event_bus_with_actors_passes_the_suite_of_event_bus_spec() {
    let system = RunningSystem::create("event-bus");
    let (test_actor, received) = channel();
    event_bus_suite(
        &ScanningBus::new(Actors),
        |n| n.to_string(),
        || {
            let pipe = test_actor.clone();
            let props = Props::new(move || Forwarder(pipe.clone()));
            system.actor_of(props).unwrap()
        },
        |subscribers| drain_actors(&received, subscribers),
    );
}

/// `MyLookupEventBus` (`LookupEventBusSpec`, AC-EVT-002, spec lines 331-360): an event is classified by its text. The
/// subscribers are procedures or actors, as in the scanning ports above.
struct LookupOfEvents<S> {
    compare: fn(&S, &S) -> Ordering,
    deliver: fn(&i32, &S),
}

impl<S> LookupClassification for LookupOfEvents<S> {
    type Event = i32;
    type Classifier = String;
    type Subscriber = S;

    fn map_size(&self) -> usize {
        32
    }

    fn compare_subscribers(&self, a: &S, b: &S) -> Ordering {
        (self.compare)(a, b)
    }

    fn classify(&self, event: &i32) -> String {
        event.to_string()
    }

    fn publish_to(&self, event: &i32, subscriber: &S) {
        (self.deliver)(event, subscriber);
    }
}

const LOOKUP_OF_PROCEDURES: LookupOfEvents<Procedure> = LookupOfEvents {
    compare: |a, b| compare_identity_hash(&**a, &**b),
    deliver: |event, procedure| procedure(*event),
};

const LOOKUP_OF_ACTORS: LookupOfEvents<ActorRef> = LookupOfEvents {
    compare: compare_actor_subscribers,
    deliver: |event, actor| actor.tell(*event, None),
};

#[test]
fn lookup_event_bus_with_procedures_passes_the_suite_of_event_bus_spec() {
    let (test_actor, received) = channel();
    event_bus_suite(
        &LookupBus::new(LOOKUP_OF_PROCEDURES),
        |n| n.to_string(),
        || -> Procedure {
            let pipe = test_actor.clone();
            Arc::new(move |n| pipe.send(n).unwrap())
        },
        |_| {
            let mut events: Vec<i32> = received.try_iter().collect();
            events.sort_unstable();
            events
        },
    );
}

#[test]
fn lookup_event_bus_with_actors_passes_the_suite_of_event_bus_spec() {
    let system = RunningSystem::create("lookup-event-bus");
    let (test_actor, received) = channel();
    event_bus_suite(
        &LookupBus::new(LOOKUP_OF_ACTORS),
        |n| n.to_string(),
        || {
            let pipe = test_actor.clone();
            let props = Props::new(move || Forwarder(pipe.clone()));
            system.actor_of(props).unwrap()
        },
        |subscribers| drain_actors(&received, subscribers),
    );
}
