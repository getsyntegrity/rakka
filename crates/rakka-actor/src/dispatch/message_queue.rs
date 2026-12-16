// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/dispatch/Mailbox.scala (Apache-2.0).
//! `MessageQueue` and the default `UnboundedMailbox` queue (`Mailbox.scala:376-410,677-696`).
//!
//! A `MessageQueue` holds the user messages of one mailbox: any number of producers, read by one turn of the actor at a time
//! (the unbounded default queue is also safe with several consumers, `MultipleConsumerSemantics`). The mailbox state
//! (`MailboxStatus`) and the system-message queue are separate pieces. Like Pekko's `enqueue(receiver, handle)` and
//! `cleanUp(owner, deadLetters)`, the operations that can refuse a message receive the actor, so a bounded queue can dead-letter an
//! overflow addressed to it without keeping a reference to its owner (PROP-7B-1, alternative A, approved by the Owner).
//! `MailboxType` is the factory of those queues; the `Mailboxes` registry and `requirements` are not defined yet (Q-MBX-2 is open).

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::actor::actor_ref::ActorRef;
use crate::actor::props::AnyMessage;
use crate::dispatch::deque_mailbox::DequeBasedMessageQueue;
use crate::dispatch::queue_semantics::{MessageQueueSemantics, ProducedQueue};

/// The next envelope identity, process-wide.
static NEXT_IDENTITY: AtomicU64 = AtomicU64::new(0);

/// `Envelope`: a user message and its sender. Pekko compares envelopes by reference (`currMsg eq theStash.last`,
/// `Stash.scala:177-188`); the private identity stands for that reference.
pub struct Envelope {
    pub message: AnyMessage,
    pub sender: Option<ActorRef>,
    identity: u64,
}

impl Envelope {
    /// A new envelope, distinct from every other one, also from one with the same message and sender.
    pub fn new(message: AnyMessage, sender: Option<ActorRef>) -> Envelope {
        let identity = NEXT_IDENTITY
            .try_update(Relaxed, Relaxed, |next| next.checked_add(1))
            .expect("envelope identities exhausted");
        Envelope {
            message,
            sender,
            identity,
        }
    }

    /// Stays the same while the envelope is moved, queued or shared.
    /// Not yet across the hand-over of a repointable reference, which still rebuilds the envelope (PR-02a P2b).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn identity(&self) -> u64 {
        self.identity
    }

    /// A second handle on this very envelope (Pekko's shared reference). To be read, not edited: other content is a new envelope.
    pub(crate) fn duplicate(&self) -> Envelope {
        Envelope {
            message: self.message.clone(),
            sender: self.sender.clone(),
            identity: self.identity,
        }
    }
}

/// `org.apache.pekko.dispatch.MessageQueue`.
pub trait MessageQueue: Send + Sync {
    /// Adds the envelope at the tail and answers whether it was stored. A queue that refuses (a full bounded one) has already
    /// sent the envelope to dead letters as addressed to `receiver`, the actor this queue belongs to (Pekko's `enqueue(receiver, handle)`).
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool;
    /// Removes the head, or `None` when empty.
    fn dequeue(&self) -> Option<Envelope>;
    /// The number of queued envelopes. It may be an estimate, and a queue that cannot count cheaply may answer 0
    /// (`Mailbox.scala:109-115,388-393`): never decide from it whether anything is queued, ask [`has_messages`](Self::has_messages).
    /// The queues of this crate answer exactly.
    fn number_of_messages(&self) -> usize;
    /// Whether anything is queued.
    fn has_messages(&self) -> bool;
    /// Moves every queued envelope, in dequeue order, to `dead_letters` as addressed to `owner` (Pekko's `cleanUp(owner, deadLetters)`).
    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue);

    /// `requirement.isInstance(queue)`: whether this very queue has the semantics `requirement`, when the queue knows its own. What a type
    /// promises ([`MailboxType::produced_queue`]) is checked again against this when the actor is created (`Dispatch.init`). `None`, the
    /// default, is a queue that does not declare its semantics: what its type promised stands, so a queue that only forgets to say it is
    /// not rejected. A queue that answers `Some` is held to its answer, which is how a type that promises what its queue lacks is found.
    fn satisfies(&self, requirement: MessageQueueSemantics) -> Option<bool> {
        let _ = requirement;
        None
    }

    /// The queue as a deque when it also takes envelopes at its head (`DequeBasedMessageQueueSemantics`); `None` otherwise.
    fn as_deque(&self) -> Option<&dyn DequeBasedMessageQueue> {
        None
    }

    /// `getClass.getName` of the queue, as `Dispatch.init` names what a type really created. A JVM class name has no Rust equivalent:
    /// the default is the type path of the implementor.
    fn class_name(&self) -> &'static str {
        std::any::type_name_of_val(self)
    }
}

/// `org.apache.pekko.dispatch.MailboxType`: what `Props::with_mailbox` selects and the cell asks, once per actor, for the queue of its mailbox
/// (`Mailboxes.scala` `MailboxType.create`). A restart keeps the queue, so `create` is not called again.
///
/// Pekko passes `(owner, system)`; here the type receives the system's `deadLetters`, which is all a queue needs to dead-letter a refusal
/// without holding its owner (PROP-7B-1, alternative A). What the type promises about its queue is `produced_queue` (`ProducesMessageQueue`).
///
/// A panic while the type or its new queue is asked fails that actor's creation. With `panic = "abort"` nothing is caught (Q-X-5).
pub trait MailboxType: Send + Sync + 'static {
    /// A new, empty queue for one mailbox.
    fn create(&self, dead_letters: &ActorRef) -> Box<dyn MessageQueue>;

    /// `ProducesMessageQueue[T]`: the queue class this type promises and the semantics it satisfies. A type that makes no promise
    /// produces a plain `MessageQueue` (`Mailboxes.getProducedMessageQueueType`).
    fn produced_queue(&self) -> ProducedQueue {
        ProducedQueue::PLAIN
    }
}

/// FIFO queue without a bound (the `ConcurrentLinkedQueue` of `UnboundedMailbox`).
#[derive(Default)]
struct UnboundedMessageQueue {
    queue: Mutex<VecDeque<Envelope>>,
}

impl MessageQueue for UnboundedMessageQueue {
    fn satisfies(&self, requirement: MessageQueueSemantics) -> Option<bool> {
        Some(
            requirement == MessageQueueSemantics::MESSAGE_QUEUE
                || requirement == MessageQueueSemantics::UNBOUNDED
                || requirement == MessageQueueSemantics::MULTIPLE_CONSUMER,
        )
    }

    fn class_name(&self) -> &'static str {
        "org.apache.pekko.dispatch.UnboundedMailbox$MessageQueue"
    }

    fn enqueue(&self, _receiver: &ActorRef, envelope: Envelope) -> bool {
        self.queue.lock().unwrap().push_back(envelope);
        true
    }

    fn dequeue(&self) -> Option<Envelope> {
        self.queue.lock().unwrap().pop_front()
    }

    fn number_of_messages(&self) -> usize {
        self.queue.lock().unwrap().len()
    }

    fn has_messages(&self) -> bool {
        !self.queue.lock().unwrap().is_empty()
    }

    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue) {
        while let Some(envelope) = self.dequeue() {
            dead_letters.enqueue(owner, envelope);
        }
    }
}

/// `UnboundedMailbox`, the default mailbox: an unbounded FIFO.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnboundedMailbox;

impl MailboxType for UnboundedMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        UnboundedMailbox::create(self)
    }

    fn produced_queue(&self) -> ProducedQueue {
        ProducedQueue::new(
            "org.apache.pekko.dispatch.UnboundedMailbox$MessageQueue",
            &[
                MessageQueueSemantics::UNBOUNDED,
                MessageQueueSemantics::MULTIPLE_CONSUMER,
            ],
        )
    }
}

impl UnboundedMailbox {
    /// A new, empty queue for one mailbox; unlike `MailboxType::create` it needs no `deadLetters` (the cell uses it where it has none).
    /// On the concrete type this inherent method wins over `MailboxType::create`, which it backs.
    pub fn create(&self) -> Box<dyn MessageQueue> {
        Box::new(UnboundedMessageQueue::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::bounded_node_queue::NonBlockingBoundedMailbox;
    use crate::dispatch::deque_mailbox::UnboundedDequeBasedMailbox;
    use crate::dispatch::single_consumer_mailbox::SingleConsumerOnlyUnboundedMailbox;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Barrier};
    use std::thread;
    use std::time::{Duration, Instant};

    #[test]
    fn the_unbounded_mailbox_promises_an_unbounded_queue_and_a_type_without_promise_a_plain_one() {
        struct Silent;
        impl MailboxType for Silent {
            fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
                UnboundedMailbox.create()
            }
        }
        let unbounded = UnboundedMailbox.produced_queue();
        assert!(unbounded.satisfies(MessageQueueSemantics::UNBOUNDED));
        assert!(!unbounded.satisfies(MessageQueueSemantics::BOUNDED));
        assert_eq!(
            unbounded.to_string(),
            "class org.apache.pekko.dispatch.UnboundedMailbox$MessageQueue"
        );
        assert_eq!(Silent.produced_queue(), ProducedQueue::PLAIN);
        // the queue it really creates answers for itself (what `Dispatch.init` asks)
        let created = UnboundedMailbox.create();
        assert_eq!(
            created.satisfies(MessageQueueSemantics::UNBOUNDED),
            Some(true)
        );
        assert_eq!(
            created.satisfies(MessageQueueSemantics::MULTIPLE_CONSUMER),
            Some(true)
        );
        assert_eq!(
            created.satisfies(MessageQueueSemantics::BOUNDED),
            Some(false)
        );
    }

    fn receiver() -> ActorRef {
        crate::dispatch::test_support::recorder("pekko://sys/user/receiver").1
    }

    fn envelope(text: &str) -> Envelope {
        Envelope::new(Arc::new(text.to_owned()), None)
    }

    fn text(envelope: &Envelope) -> &str {
        envelope
            .message
            .downcast_ref::<String>()
            .expect("test messages are strings")
    }

    fn drain(queue: &dyn MessageQueue) -> Vec<String> {
        std::iter::from_fn(|| queue.dequeue())
            .map(|e| text(&e).to_owned())
            .collect()
    }

    #[test]
    fn a_new_queue_is_empty() {
        let queue = UnboundedMailbox.create();
        assert!(queue.dequeue().is_none());
        assert_eq!(queue.number_of_messages(), 0);
        assert!(!queue.has_messages());
    }

    #[test]
    fn dequeue_returns_envelopes_in_enqueue_order_and_then_nothing() {
        let queue = UnboundedMailbox.create();
        for name in ["a", "b", "c"] {
            queue.enqueue(&receiver(), envelope(name));
        }
        assert_eq!(drain(&*queue), ["a", "b", "c"]);
        assert!(queue.dequeue().is_none());
    }

    #[test]
    fn the_counts_follow_enqueue_and_dequeue() {
        let queue = UnboundedMailbox.create();
        queue.enqueue(&receiver(), envelope("a"));
        queue.enqueue(&receiver(), envelope("b"));
        assert_eq!(
            (queue.number_of_messages(), queue.has_messages()),
            (2, true)
        );
        queue.dequeue();
        assert_eq!(
            (queue.number_of_messages(), queue.has_messages()),
            (1, true)
        );
        queue.dequeue();
        assert_eq!(
            (queue.number_of_messages(), queue.has_messages()),
            (0, false)
        );
    }

    #[test]
    fn interleaved_enqueue_and_dequeue_stay_first_in_first_out() {
        let queue = UnboundedMailbox.create();
        queue.enqueue(&receiver(), envelope("a"));
        queue.enqueue(&receiver(), envelope("b"));
        assert_eq!(text(&queue.dequeue().unwrap()), "a");
        queue.enqueue(&receiver(), envelope("c"));
        assert_eq!(drain(&*queue), ["b", "c"]);
    }

    #[test]
    fn an_envelope_keeps_its_message_and_sender() {
        let queue = UnboundedMailbox.create();
        let message: AnyMessage = Arc::new(7_u32);
        queue.enqueue(&receiver(), Envelope::new(Arc::clone(&message), None));
        let out = queue.dequeue().unwrap();
        assert!(Arc::ptr_eq(&out.message, &message));
        assert!(out.sender.is_none());
    }

    #[test]
    fn clean_up_moves_every_envelope_to_the_dead_letters_queue_in_order_and_empties_the_queue() {
        let (queue, dead_letters) = (UnboundedMailbox.create(), UnboundedMailbox.create());
        for name in ["a", "b", "c"] {
            queue.enqueue(&receiver(), envelope(name));
        }
        queue.clean_up(&receiver(), &*dead_letters);
        assert_eq!(
            (queue.number_of_messages(), queue.has_messages()),
            (0, false)
        );
        assert_eq!(drain(&*dead_letters), ["a", "b", "c"]);
    }

    #[test]
    fn clean_up_of_an_empty_queue_leaves_both_empty() {
        let (queue, dead_letters) = (UnboundedMailbox.create(), UnboundedMailbox.create());
        queue.clean_up(&receiver(), &*dead_letters);
        assert!(!queue.has_messages() && !dead_letters.has_messages());
    }

    /// `ensureMailboxSize` (`MailboxConfigSpec.scala:99-105`) with an exact count.
    fn ensure_size(queue: &dyn MessageQueue, expected: usize) {
        assert_eq!(queue.number_of_messages(), expected);
        assert_eq!(queue.has_messages(), expected != 0);
    }

    /// `MailboxConfigSpec.scala:48-50,107-125`: "UnboundedMailbox.numberOfMessages should be consistent with queue size".
    #[test]
    fn the_unbounded_count_is_consistent_with_the_queue_size_over_a_hundred_messages() {
        let queue = UnboundedMailbox.create();
        ensure_size(&*queue, 0);
        assert!(queue.dequeue().is_none());
        for count in 1..=100 {
            assert!(queue.enqueue(&receiver(), envelope(&count.to_string())));
            ensure_size(&*queue, count);
        }
        for left in (0..100).rev() {
            let head = queue.dequeue().expect("a message");
            assert_eq!(text(&head), (100 - left).to_string());
            ensure_size(&*queue, left);
        }
        assert!(queue.dequeue().is_none());
        ensure_size(&*queue, 0);
    }

    /// `MailboxConfigSpec.scala:77-79,142-192`: 10000 messages, a producer for every 500 of them and `maxConsumers` = 4 consumers.
    #[test]
    fn several_consumers_take_every_message_of_several_producers_exactly_once() {
        let queue: Arc<dyn MessageQueue> = Arc::from(UnboundedMailbox.create());
        let finished = Arc::new(AtomicUsize::new(0));
        let producers: Vec<_> = (0..20)
            .map(|producer| {
                let (queue, finished) = (Arc::clone(&queue), Arc::clone(&finished));
                thread::spawn(move || {
                    for n in 0..500 {
                        queue.enqueue(&receiver(), envelope(&(producer * 500 + n).to_string()));
                    }
                    finished.fetch_add(1, Ordering::SeqCst);
                })
            })
            .collect();
        let deadline = Instant::now() + Duration::from_secs(10);
        let consumers: Vec<_> = (0..4)
            .map(|_| {
                let (queue, finished) = (Arc::clone(&queue), Arc::clone(&finished));
                thread::spawn(move || {
                    let mut got: Vec<u32> = Vec::new();
                    while finished.load(Ordering::SeqCst) < 20 || queue.has_messages() {
                        assert!(Instant::now() < deadline, "the consumers did not finish");
                        if let Some(envelope) = queue.dequeue() {
                            got.push(text(&envelope).parse().unwrap());
                        }
                    }
                    got
                })
            })
            .collect();
        producers.into_iter().for_each(|h| h.join().unwrap());
        let mut consumed: Vec<u32> = consumers
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect();
        consumed.sort_unstable();
        assert_eq!(consumed, (0..10_000).collect::<Vec<_>>());
        ensure_size(&*queue, 0);
    }

    /// `MailboxConfigSpec.scala:99-105` (`ensureMailboxSize`) for every queue of the crate: each counts exactly.
    #[test]
    fn every_built_in_queue_counts_what_it_holds_and_says_whether_it_has_messages() {
        let types: [Box<dyn MailboxType>; 4] = [
            Box::new(UnboundedMailbox),
            Box::new(SingleConsumerOnlyUnboundedMailbox),
            Box::new(UnboundedDequeBasedMailbox),
            Box::new(NonBlockingBoundedMailbox::new(8).unwrap()),
        ];
        for mailbox_type in types {
            let queue = mailbox_type.create(&receiver());
            ensure_size(&*queue, 0);
            for count in 1..=3 {
                queue.enqueue(&receiver(), envelope("m"));
                ensure_size(&*queue, count);
            }
            for left in (0..3).rev() {
                assert!(queue.dequeue().is_some(), "{}", queue.class_name());
                ensure_size(&*queue, left);
            }
        }
    }

    #[test]
    fn concurrent_producers_lose_nothing_and_keep_each_producers_order() {
        let queue: Arc<dyn MessageQueue> = Arc::from(UnboundedMailbox.create());
        let start = Arc::new(Barrier::new(4));
        let handles: Vec<_> = (0..4)
            .map(|producer| {
                let (queue, start) = (Arc::clone(&queue), Arc::clone(&start));
                thread::spawn(move || {
                    start.wait();
                    for n in 0..500 {
                        queue.enqueue(&receiver(), envelope(&format!("{producer}:{n}")));
                    }
                })
            })
            .collect();
        handles.into_iter().for_each(|h| h.join().unwrap());
        assert_eq!(queue.number_of_messages(), 2000);
        let mut next = [0_usize; 4];
        for item in drain(&*queue) {
            let (producer, n) = item.split_once(':').unwrap();
            let producer: usize = producer.parse().unwrap();
            assert_eq!(
                n.parse::<usize>().unwrap(),
                next[producer],
                "producer {producer} out of order"
            );
            next[producer] += 1;
        }
        assert_eq!(next, [500; 4]);
    }
}
