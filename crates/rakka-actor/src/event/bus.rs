// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/EventBus.scala (Apache-2.0).
//! `EventBus` (AC-EVT-001) and `ScanningClassification` (AC-EVT-004): the bus that scans every
//! (classifier, subscriber) pair for each event.
//!
//! Pekko mixes a classification into a bus; here the classification is a trait of a value that
//! [`ScanningBus`] owns.

use std::cmp::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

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

/// One element of the set.
struct Entry<K, S> {
    classifier: K,
    subscriber: S,
    /// Set when the subscription is removed: what followed it at that moment, which is where a publish
    /// that had already chosen it goes on.
    successor_at_removal: OnceLock<Option<Arc<Entry<K, S>>>>,
}

impl<K, S> Drop for Entry<K, S> {
    fn drop(&mut self) {
        // a loop over the successors only this one holds: dropping them in turn would recurse once
        // per subscription removed behind a publish
        let mut next = self.successor_at_removal.take().flatten();
        while let Some(mut only_held_here) = next.and_then(Arc::into_inner) {
            next = only_held_here.successor_at_removal.take().flatten();
        }
    }
}

type Subscription<C> = Arc<
    Entry<<C as ScanningClassification>::Classifier, <C as ScanningClassification>::Subscriber>,
>;

/// An [`EventBus`] with a [`ScanningClassification`].
///
/// `publish` visits the subscriptions in their order, one delivery for each that matches. As with the
/// weakly consistent iterator of Pekko's set, the subscription after the one being delivered is
/// already chosen while the delivery runs: removing it does not spare it, and one added before it is
/// not visited. After a chosen subscription that was removed, the publish goes on with what followed it
/// when it was removed, so one added behind it since is not visited either.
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
        let classification = &self.classification;
        classification
            .compare_classifiers(&subscription.classifier, classifier)
            .then_with(|| classification.compare_subscribers(&subscription.subscriber, subscriber))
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

    /// The subscription a publish visits after `current`.
    fn after(&self, current: &Subscription<C>) -> Option<Subscription<C>> {
        let subscriptions = self.lock();
        let Some(at_removal) = current.successor_at_removal.get() else {
            let held = self.position(&subscriptions, &current.classifier, &current.subscriber);
            let at = held.map_or_else(|gap| gap, |at| at + 1);
            return subscriptions.get(at).cloned();
        };
        // the successor may have been removed since, and so on
        let mut next = at_removal.clone();
        while let Some(further) = next.as_ref().and_then(|s| s.successor_at_removal.get()) {
            next = further.clone();
        }
        next
    }

    /// Takes the subscription at `at` out of the set.
    fn remove_at(subscriptions: &mut Vec<Subscription<C>>, at: usize) -> Subscription<C> {
        let removed = subscriptions.remove(at);
        let successor = subscriptions.get(at).cloned();
        // nothing else sets it, and a subscription leaves the set once
        let _ = removed.successor_at_removal.set(successor);
        removed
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
        let entry = Entry {
            classifier: to,
            subscriber,
            successor_at_removal: OnceLock::new(),
        };
        subscriptions.insert(at, Arc::new(entry));
        true
    }

    fn unsubscribe(&self, subscriber: &C::Subscriber, from: &C::Classifier) -> bool {
        let removed = {
            let mut subscriptions = self.lock();
            let found = self.position(&subscriptions, from, subscriber);
            found.ok().map(|at| Self::remove_at(&mut subscriptions, at))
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
                .compare_subscribers(subscriber, &subscription.subscriber);
            if order == Ordering::Equal {
                removed.push(Self::remove_at(&mut subscriptions, at));
            } else {
                at += 1;
            }
        }
    }

    fn publish(&self, event: &C::Event) {
        let mut next = self.lock().first().cloned();
        while let Some(current) = next {
            next = self.after(&current);
            if self.classification.matches(&current.classifier, event) {
                self.classification.publish_to(event, &current.subscriber);
            }
        }
    }
}

mod lookup;
pub use lookup::{LookupBus, LookupClassification};

#[cfg(test)]
mod tests;
