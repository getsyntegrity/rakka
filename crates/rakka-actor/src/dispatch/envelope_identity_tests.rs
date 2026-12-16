// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/AbstractDispatcher.scala:35-56 and actor/Stash.scala:177-188,253-281 (Apache-2.0).
//! `Envelope` reference identity (`currMsg eq theStash.last`): one per constructed envelope, kept while the envelope is moved or shared.

use std::collections::HashSet;
use std::sync::{Arc, Barrier};
use std::thread;

use crate::actor::actor_ref::ActorRef;
use crate::actor::props::AnyMessage;
use crate::dispatch::bounded_node_queue::NonBlockingBoundedMailbox;
use crate::dispatch::deque_mailbox::UnboundedDequeBasedMailbox;
use crate::dispatch::message_queue::{Envelope, MailboxType, UnboundedMailbox};
use crate::dispatch::single_consumer_mailbox::SingleConsumerOnlyUnboundedMailbox;
use crate::dispatch::test_support::recorder;

fn actor(name: &str) -> ActorRef {
    recorder(&format!("pekko://sys/user/{name}")).1
}

#[test]
fn every_constructed_envelope_is_a_distinct_one_even_with_the_same_message_and_sender() {
    let (message, sender): (AnyMessage, _) = (Arc::new("same"), actor("sender"));
    let first = Envelope::new(message.clone(), Some(sender.clone()));
    let second = Envelope::new(message, Some(sender));
    assert_ne!(first.identity(), second.identity());
    // rebuilt from what a delivered one holds, which is `Envelope.copy`: a new instance
    let rebuilt = Envelope::new(first.message.clone(), first.sender.clone());
    assert_ne!(rebuilt.identity(), first.identity());
}

/// Pekko shares the reference (`currentMessage`, `theStash :+= currMsg`); Rust says so explicitly, and `Envelope` is not `Clone`.
#[test]
fn asking_again_moving_and_sharing_an_envelope_keep_its_identity() {
    let envelope = Envelope::new(Arc::new("m"), None);
    let identity = envelope.identity();
    assert_eq!(envelope.identity(), identity);
    let moved = Box::new(envelope);
    assert_eq!(moved.identity(), identity);
    assert_eq!(moved.duplicate().identity(), identity);
}

#[test]
fn every_built_in_queue_hands_back_the_envelope_it_was_given_also_after_clean_up() {
    let (owner, sender) = (actor("owner"), actor("sender"));
    let types: [Box<dyn MailboxType>; 4] = [
        Box::new(UnboundedMailbox),
        Box::new(SingleConsumerOnlyUnboundedMailbox),
        Box::new(UnboundedDequeBasedMailbox),
        Box::new(NonBlockingBoundedMailbox::new(8).unwrap()),
    ];
    for mailbox_type in types {
        let (queue, swept) = (mailbox_type.create(&owner), UnboundedMailbox.create());
        let message: AnyMessage = Arc::new("m");
        let envelope = Envelope::new(message.clone(), Some(sender.clone()));
        let identity = envelope.identity();
        queue.enqueue(&owner, envelope);
        let again = queue.dequeue().expect("queued");
        queue.enqueue(&owner, again);
        queue.clean_up(&owner, &*swept);
        let out = swept.dequeue().expect("swept");
        assert_eq!(out.identity(), identity, "{}", queue.class_name());
        assert!(Arc::ptr_eq(&out.message, &message));
        assert_eq!(out.sender.expect("a sender").path(), sender.path());
    }
}

/// `enqueueFirst` is how a stashed envelope comes back (`Stash.scala:271-281`).
#[test]
fn an_envelope_put_back_at_the_head_of_a_deque_is_still_the_same_one() {
    let owner = actor("owner");
    let queue = UnboundedDequeBasedMailbox.create(&owner);
    queue.enqueue(&owner, Envelope::new(Arc::new("a"), None));
    queue.enqueue(&owner, Envelope::new(Arc::new("b"), None));
    let head = queue.dequeue().expect("queued");
    let identity = head.identity();
    queue
        .as_deque()
        .expect("a deque")
        .enqueue_first(&owner, head);
    assert_eq!(queue.dequeue().expect("queued").identity(), identity);
}

#[test]
fn envelopes_built_on_many_threads_at_once_never_share_an_identity() {
    let start = Arc::new(Barrier::new(8));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let start = start.clone();
            thread::spawn(move || {
                start.wait();
                (0..500)
                    .map(|_| Envelope::new(Arc::new(()), None).identity())
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let identities: HashSet<_> = threads
        .into_iter()
        .flat_map(|t| t.join().expect("no panic"))
        .collect();
    assert_eq!(identities.len(), 4000);
}
