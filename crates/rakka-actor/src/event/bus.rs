// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala (Apache-2.0).
//! `EventBus` (AC-EVT-001) and `ScanningClassification` (AC-EVT-004): the bus that scans every
//! (classifier, subscriber) pair for each event.
//!
//! Pekko mixes a classification into a bus; here the classification is a trait of a value that
//! [`ScanningBus`] owns.

use std::cmp::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::actor::actor_ref::ActorRef;

/// `org.apache.pekko.event.EventBus`.
pub trait EventBus {
    /// What is published.
    type Event;
    /// What a subscriber asks for.
    type Classifier;
    /// Who receives.
    type Subscriber;

    /// Registers `subscriber` for `to`; `false` if it already was.
    fn subscribe(&self, subscriber: Self::Subscriber, to: Self::Classifier) -> bool;

    /// Removes `subscriber` from `from`; `false` if it was not subscribed to it.
    fn unsubscribe(&self, subscriber: &Self::Subscriber, from: &Self::Classifier) -> bool;

    /// Removes `subscriber` from every classifier.
    fn unsubscribe_all(&self, subscriber: &Self::Subscriber);

    /// Delivers `event` to the subscribers it is classified to.
    fn publish(&self, event: &Self::Event);
}

/// `ActorEventBus.compareSubscribers`, `a.compareTo(b)`: the order for a bus whose subscribers are
/// actors, by path and then by uid.
#[must_use]
pub fn compare_actor_subscribers(a: &ActorRef, b: &ActorRef) -> Ordering {
    let (a, b) = (a.path(), b.path());
    a.pekko_compare(b).then_with(|| a.uid().cmp(&b.uid()))
}

/// `org.apache.pekko.event.ScanningClassification`: what a [`ScanningBus`] is told by its user.
///
/// The two comparisons together order the (classifier, subscriber) pairs; pairs that compare equal
/// are the same subscription. They run while the bus is locked, so they must not call it.
pub trait ScanningClassification {
    /// What is published.
    type Event;
    /// What a subscriber asks for.
    type Classifier;
    /// Who receives.
    type Subscriber;

    /// A total order of classifiers.
    fn compare_classifiers(&self, a: &Self::Classifier, b: &Self::Classifier) -> Ordering;

    /// A total order of subscribers.
    fn compare_subscribers(&self, a: &Self::Subscriber, b: &Self::Subscriber) -> Ordering;

    /// Whether `event` is for those who subscribed to `classifier`.
    fn matches(&self, classifier: &Self::Classifier, event: &Self::Event) -> bool;

    /// Hands `event` to `subscriber`. The bus is not locked: it may subscribe or unsubscribe.
    fn publish_to(&self, event: &Self::Event, subscriber: &Self::Subscriber);
}

type Subscription<C> = Arc<(
    <C as ScanningClassification>::Classifier,
    <C as ScanningClassification>::Subscriber,
)>;

/// An [`EventBus`] with a [`ScanningClassification`].
///
/// `publish` visits the subscriptions in their order, one delivery for each that matches. As with the
/// weakly consistent iterator of Pekko's set, the subscription after the one being delivered is
/// already chosen while the delivery runs: removing it does not spare it, and one added before it is
/// not visited.
pub struct ScanningBus<C: ScanningClassification> {
    classification: C,
    /// Sorted by [`ScanningBus::order`], without two that compare equal.
    subscriptions: Mutex<Vec<Subscription<C>>>,
}

impl<C: ScanningClassification> ScanningBus<C> {
    /// A bus without subscribers.
    pub fn new(classification: C) -> Self {
        ScanningBus {
            classification,
            subscriptions: Mutex::new(Vec::new()),
        }
    }

    /// The classification this bus was made with.
    pub fn classification(&self) -> &C {
        &self.classification
    }

    /// A comparison of the classification that panicked leaves the list as it was.
    fn lock(&self) -> MutexGuard<'_, Vec<Subscription<C>>> {
        self.subscriptions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The order of the set: by classifier, then by subscriber.
    fn order(
        &self,
        subscription: &Subscription<C>,
        classifier: &C::Classifier,
        subscriber: &C::Subscriber,
    ) -> Ordering {
        let (classification, pair) = (&self.classification, &**subscription);
        classification
            .compare_classifiers(&pair.0, classifier)
            .then_with(|| classification.compare_subscribers(&pair.1, subscriber))
    }

    /// Where the pair is, or where it would go.
    fn position(
        &self,
        subscriptions: &[Subscription<C>],
        classifier: &C::Classifier,
        subscriber: &C::Subscriber,
    ) -> Result<usize, usize> {
        subscriptions.binary_search_by(|held| self.order(held, classifier, subscriber))
    }

    /// The first subscription that follows `current`, whether or not `current` is still held.
    fn after(&self, current: &Subscription<C>) -> Option<Subscription<C>> {
        let subscriptions = self.lock();
        let (classifier, subscriber) = &**current;
        let at = match self.position(&subscriptions, classifier, subscriber) {
            Ok(held) => held + 1,
            Err(gap) => gap,
        };
        subscriptions.get(at).cloned()
    }
}

impl<C: ScanningClassification> EventBus for ScanningBus<C> {
    type Event = C::Event;
    type Classifier = C::Classifier;
    type Subscriber = C::Subscriber;

    fn subscribe(&self, subscriber: C::Subscriber, to: C::Classifier) -> bool {
        // a rejected pair is dropped with the parameters, after the guard of the lock
        let mut subscriptions = self.lock();
        let Err(at) = self.position(&subscriptions, &to, &subscriber) else {
            return false;
        };
        subscriptions.insert(at, Arc::new((to, subscriber)));
        true
    }

    fn unsubscribe(&self, subscriber: &C::Subscriber, from: &C::Classifier) -> bool {
        let removed = {
            let mut subscriptions = self.lock();
            let found = self.position(&subscriptions, from, subscriber);
            found.ok().map(|at| subscriptions.remove(at))
        };
        // dropped here, unlocked: the drop of a subscriber may use the bus
        removed.is_some()
    }

    fn unsubscribe_all(&self, subscriber: &C::Subscriber) {
        // declared before the guard, so that what is removed is dropped after unlocking
        let mut removed = Vec::new();
        let mut subscriptions = self.lock();
        let mut at = 0;
        while let Some(subscription) = subscriptions.get(at) {
            let order = self
                .classification
                .compare_subscribers(subscriber, &subscription.1);
            if order == Ordering::Equal {
                removed.push(subscriptions.remove(at));
            } else {
                at += 1;
            }
        }
    }

    fn publish(&self, event: &C::Event) {
        let mut next = self.lock().first().cloned();
        while let Some(current) = next {
            next = self.after(&current);
            let (classifier, subscriber) = &*current;
            if self.classification.matches(classifier, event) {
                self.classification.publish_to(event, subscriber);
            }
        }
    }
}

#[cfg(test)]
mod tests;
