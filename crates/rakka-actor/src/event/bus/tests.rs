// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala (Apache-2.0).
//! `ScanningClassification` on its own: order of the pairs, removal and changes made by a delivery.

use std::sync::{Arc, Mutex, Weak};

use super::*;

type Reaction = Box<dyn Fn(&ScanningBus<Prefixes>) + Send>;

/// Events and classifiers are texts (a classifier matches the events it starts); a subscriber is
/// `name` or `name#tag`, and the tag does not take part in the order.
#[derive(Default)]
struct Prefixes {
    seen: Mutex<Vec<String>>,
    on_delivery: Mutex<Vec<(&'static str, Reaction)>>,
    bus: Mutex<Weak<ScanningBus<Prefixes>>>,
}

impl ScanningClassification for Prefixes {
    type Event = &'static str;
    type Classifier = &'static str;
    type Subscriber = &'static str;

    fn compare_classifiers(&self, a: &&'static str, b: &&'static str) -> Ordering {
        a.cmp(b)
    }

    fn compare_subscribers(&self, a: &&'static str, b: &&'static str) -> Ordering {
        a.split('#').next().cmp(&b.split('#').next())
    }

    fn matches(&self, classifier: &&'static str, event: &&'static str) -> bool {
        event.starts_with(classifier)
    }

    fn publish_to(&self, event: &&'static str, subscriber: &&'static str) {
        let delivery = format!("{subscriber}<-{event}");
        self.seen.lock().unwrap().push(delivery);
        let reaction = {
            let mut reactions = self.on_delivery.lock().unwrap();
            let found = reactions.iter().position(|(who, _)| who == subscriber);
            found.map(|at| reactions.remove(at).1)
        };
        if let Some(reaction) = reaction {
            let bus = self.bus.lock().unwrap().upgrade();
            reaction(&bus.expect("the bus is alive"));
        }
    }
}

fn bus(subscriptions: &[(&'static str, &'static str)]) -> Arc<ScanningBus<Prefixes>> {
    let bus = Arc::new(ScanningBus::new(Prefixes::default()));
    *bus.classification.bus.lock().unwrap() = Arc::downgrade(&bus);
    for (subscriber, classifier) in subscriptions {
        assert!(bus.subscribe(subscriber, classifier));
    }
    bus
}

fn delivered(bus: &ScanningBus<Prefixes>, event: &'static str) -> Vec<String> {
    bus.publish(&event);
    std::mem::take(&mut bus.classification.seen.lock().unwrap())
}

/// Runs `reaction` inside the next delivery to `who`.
fn when(
    bus: &ScanningBus<Prefixes>,
    who: &'static str,
    reaction: impl Fn(&ScanningBus<Prefixes>) + Send + 'static,
) {
    let mut reactions = bus.classification.on_delivery.lock().unwrap();
    reactions.push((who, Box::new(reaction)));
}

#[test]
fn deliveries_follow_the_order_of_classifier_then_subscriber() {
    let bus = bus(&[("t", "ab"), ("s", "ab"), ("t", "a"), ("u", "b")]);
    // the classifier "a" comes first, then "ab" with its subscribers by name
    assert_eq!(delivered(&bus, "abc"), ["t<-abc", "s<-abc", "t<-abc"]);
}

#[test]
fn a_subscriber_with_two_matching_classifiers_receives_twice() {
    let bus = bus(&[("s", "a"), ("s", "ab")]);
    assert_eq!(delivered(&bus, "abc"), ["s<-abc", "s<-abc"]);
}

#[test]
fn subscriptions_that_compare_equal_are_one_and_keep_the_first() {
    let bus = bus(&[("s#1", "a")]);
    assert!(!bus.subscribe("s#2", "a"));
    assert_eq!(delivered(&bus, "a"), ["s#1<-a"]);
    assert!(bus.unsubscribe(&"s#3", &"a"));
    assert!(delivered(&bus, "a").is_empty());
}

#[test]
fn unsubscribing_from_everything_removes_every_pair_that_compares_equal() {
    let bus = bus(&[("s", "a"), ("t", "a"), ("s", "ab"), ("s", "b")]);
    bus.unsubscribe_all(&"s#other");
    assert_eq!(delivered(&bus, "ab"), ["t<-ab"]);
    assert!(delivered(&bus, "b").is_empty());
    assert!(!bus.unsubscribe(&"s", &"a"));
    assert!(bus.subscribe("s", "a"));
}

#[test]
fn the_next_subscription_is_chosen_before_a_delivery_runs() {
    let removes_the_next = bus(&[("a", ""), ("b", ""), ("c", "")]);
    when(&removes_the_next, "a", |bus| {
        assert!(bus.unsubscribe(&"b", &""));
    });
    assert_eq!(delivered(&removes_the_next, "e"), ["a<-e", "b<-e", "c<-e"]);
    assert_eq!(delivered(&removes_the_next, "e"), ["a<-e", "c<-e"]);

    let removes_a_later_one = bus(&[("a", ""), ("b", ""), ("c", "")]);
    when(&removes_a_later_one, "a", |bus| {
        assert!(bus.unsubscribe(&"c", &""));
    });
    assert_eq!(delivered(&removes_a_later_one, "e"), ["a<-e", "b<-e"]);

    let adds_before_the_next = bus(&[("a", ""), ("c", "")]);
    when(&adds_before_the_next, "a", |bus| {
        assert!(bus.subscribe("b", ""));
    });
    assert_eq!(delivered(&adds_before_the_next, "e"), ["a<-e", "c<-e"]);

    let adds_after_the_next = bus(&[("a", ""), ("b", "")]);
    when(&adds_after_the_next, "a", |bus| {
        assert!(bus.subscribe("c", ""));
    });
    assert_eq!(
        delivered(&adds_after_the_next, "e"),
        ["a<-e", "b<-e", "c<-e"]
    );

    let adds_after_the_last = bus(&[("a", "")]);
    when(&adds_after_the_last, "a", |bus| {
        assert!(bus.subscribe("b", ""));
    });
    assert_eq!(delivered(&adds_after_the_last, "e"), ["a<-e"]);
}

/// A publish that holds a removed subscription keeps the chain of those removed after it: letting go of
/// it must not recurse once per link.
#[test]
fn a_long_chain_of_removed_subscriptions_is_dropped_without_recursion() {
    let names: Vec<&'static str> = (0..20_000)
        .map(|n| &*Box::leak(format!("{n:05}").into_boxed_str()))
        .collect();
    let subscriptions: Vec<_> = names.iter().map(|name| (*name, "")).collect();
    let bus = bus(&subscriptions);
    let all = names.clone();
    when(&bus, "00000", move |bus| {
        for name in &all {
            assert!(bus.unsubscribe(name, &""));
        }
    });
    let small_stack = std::thread::Builder::new().stack_size(128 * 1024);
    let publishing = small_stack.spawn(move || delivered(&bus, "e").len());
    // the first and the subscription already chosen after it
    assert_eq!(publishing.unwrap().join().unwrap(), 2);
}
