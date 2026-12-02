// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala (Apache-2.0).
//! `LookupClassification` (AC-EVT-002) on its own: the subscribers of the classifier an event maps to.
//! A [`LookupBus`] keeps its subscriptions in an [`Index`] (AC-UTIL-007): a publish is one lookup, not a scan.

use std::cmp::Ordering;
use std::hash::Hash;
use std::sync::Arc;

use super::EventBus;
use crate::util::index::Index;

/// `org.apache.pekko.event.LookupClassification`: what a [`LookupBus`] is told by its user.
///
/// `compare_subscribers` runs while the bus is locked, so it must not call the bus.
pub trait LookupClassification {
    /// What is published.
    type Event;
    /// What a subscriber asks for, and what an event is mapped to.
    type Classifier;
    /// Who receives.
    type Subscriber;

    /// A size hint for the number of classifiers expected (`mapSize`).
    fn map_size(&self) -> usize;

    /// A total order of subscribers; subscribers that compare equal are the same subscriber.
    fn compare_subscribers(&self, a: &Self::Subscriber, b: &Self::Subscriber) -> Ordering;

    /// The classifier associated with `event`.
    fn classify(&self, event: &Self::Event) -> Self::Classifier;

    /// Hands `event` to `subscriber`. The bus is not locked: it may subscribe or unsubscribe.
    fn publish_to(&self, event: &Self::Event, subscriber: &Self::Subscriber);
}

/// An [`EventBus`] with a [`LookupClassification`].
///
/// `publish` delivers to the subscribers of the classifier of the event, in the order of `compare_subscribers`, as they
/// were when it looked them up: a delivery that unsubscribes a later one does not spare it (Pekko's iterator over the
/// skip list would, Q-UTIL-10 (a)).
pub struct LookupBus<C: LookupClassification> {
    classification: Arc<C>,
    subscriptions: Index<C::Classifier, C::Subscriber>,
}

impl<C> LookupBus<C>
where
    C: LookupClassification + Send + Sync + 'static,
    C::Classifier: Eq + Hash,
    C::Subscriber: 'static,
{
    /// A bus without subscribers.
    pub fn new(classification: C) -> Self {
        let classification = Arc::new(classification);
        let ordering = Arc::clone(&classification);
        let subscriptions = Index::new(classification.map_size(), move |a, b| {
            ordering.compare_subscribers(a, b)
        });
        LookupBus {
            classification,
            subscriptions,
        }
    }

    /// The classification this bus was made with.
    pub fn classification(&self) -> &C {
        &self.classification
    }
}

impl<C> EventBus for LookupBus<C>
where
    C: LookupClassification + Send + Sync + 'static,
    C::Classifier: Eq + Hash + Clone,
    C::Subscriber: Clone + 'static,
{
    type Event = C::Event;
    type Classifier = C::Classifier;
    type Subscriber = C::Subscriber;

    fn subscribe(&self, subscriber: C::Subscriber, to: C::Classifier) -> bool {
        self.subscriptions.put(to, subscriber)
    }

    fn unsubscribe(&self, subscriber: &C::Subscriber, from: &C::Classifier) -> bool {
        self.subscriptions.remove(from, subscriber)
    }

    fn unsubscribe_all(&self, subscriber: &C::Subscriber) {
        self.subscriptions.remove_value(subscriber);
    }

    fn publish(&self, event: &C::Event) {
        let classifier = self.classification.classify(event);
        for subscriber in self.subscriptions.value_iterator(&classifier) {
            self.classification.publish_to(event, &subscriber);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;
    use std::sync::Mutex;

    use super::super::EventBus;
    use super::*;

    /// Events are `classifier:payload`; a subscriber is `name` or `name#tag`, and the tag does not take part in the order.
    #[derive(Default)]
    struct Mailboxes {
        deliveries: Mutex<Vec<String>>,
    }

    impl LookupClassification for Mailboxes {
        type Event = &'static str;
        type Classifier = &'static str;
        type Subscriber = &'static str;

        fn map_size(&self) -> usize {
            32
        }

        fn compare_subscribers(&self, a: &&'static str, b: &&'static str) -> Ordering {
            a.split('#').next().cmp(&b.split('#').next())
        }

        fn classify(&self, event: &&'static str) -> &'static str {
            event.split(':').next().unwrap_or_default()
        }

        fn publish_to(&self, event: &&'static str, subscriber: &&'static str) {
            let delivery = format!("{subscriber}<-{event}");
            self.deliveries.lock().unwrap().push(delivery);
        }
    }

    fn delivered(bus: &LookupBus<Mailboxes>, event: &'static str) -> Vec<String> {
        bus.publish(&event);
        std::mem::take(&mut bus.classification().deliveries.lock().unwrap())
    }

    #[test]
    fn an_event_goes_to_the_subscribers_of_its_classifier_in_subscriber_order() {
        let bus = LookupBus::new(Mailboxes::default());
        for (subscriber, classifier) in [("c", "k"), ("a", "k"), ("b", "k"), ("z", "j")] {
            assert!(bus.subscribe(subscriber, classifier));
        }
        assert_eq!(delivered(&bus, "k:1"), ["a<-k:1", "b<-k:1", "c<-k:1"]);
        assert_eq!(delivered(&bus, "j"), ["z<-j"]);
    }

    #[test]
    fn subscribers_that_compare_equal_are_one_subscription_to_a_classifier() {
        let bus = LookupBus::new(Mailboxes::default());
        assert!(bus.subscribe("s#1", "k"));
        assert!(!bus.subscribe("s#2", "k"));
        assert!(bus.subscribe("s#2", "j"));
        assert_eq!(delivered(&bus, "k"), ["s#1<-k"]);
        assert!(bus.unsubscribe(&"s#3", &"k"));
        assert!(!bus.unsubscribe(&"s#3", &"k"));
        assert!(delivered(&bus, "k").is_empty());
    }

    #[test]
    fn unsubscribing_from_everything_leaves_the_subscriber_in_no_classifier() {
        let bus = LookupBus::new(Mailboxes::default());
        for (subscriber, classifier) in [("s", "k"), ("s", "j"), ("t", "k")] {
            assert!(bus.subscribe(subscriber, classifier));
        }
        bus.unsubscribe_all(&"s#other");
        assert_eq!(delivered(&bus, "k"), ["t<-k"]);
        assert!(delivered(&bus, "j").is_empty());
        assert!(!bus.unsubscribe(&"s", &"k"));
        assert!(bus.subscribe("s", "j"));
    }
}
