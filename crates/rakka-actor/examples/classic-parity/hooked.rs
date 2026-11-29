// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/FaultHandling.scala:124-153 (Apache-2.0).
//! The oracle's `pilot.Hooked` mailbox: on the `nth` `DeadLetter` of a message sent to "a", on the thread that sends that
//! message, it sends through a selection to "b", a sibling of "a", or refuses it as `pilot.Refusing` does.

use std::sync::atomic::{AtomicU32, Ordering};

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::selection::ActorSelection;
use rakka_actor::dispatch::message_queue::{Envelope, MailboxType, MessageQueue, UnboundedMailbox};
use rakka_actor::event::DeadLetter;

struct Hooked {
    queue: Box<dyn MessageQueue>,
    seen: AtomicU32,
    hook: HookedMailbox,
}

impl MessageQueue for Hooked {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        let to_a = envelope
            .message
            .downcast_ref::<DeadLetter>()
            .is_some_and(|dead| dead.recipient.path().name() == "a");
        if to_a && self.seen.fetch_add(1, Ordering::SeqCst) + 1 == self.hook.nth {
            if self.hook.refuses {
                std::panic::resume_unwind(Box::new(crate::refusing::Unreportable(1)));
            }
            self.hook.to_b.tell("from-queue".to_owned(), None);
        }
        self.queue.enqueue(receiver, envelope)
    }
    fn dequeue(&self) -> Option<Envelope> {
        self.queue.dequeue()
    }
    fn number_of_messages(&self) -> usize {
        self.queue.number_of_messages()
    }
    fn has_messages(&self) -> bool {
        self.queue.has_messages()
    }
    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue) {
        self.queue.clean_up(owner, dead_letters);
    }
}

#[derive(Clone)]
pub struct HookedMailbox {
    pub nth: u32,
    pub refuses: bool,
    pub to_b: ActorSelection,
}

impl MailboxType for HookedMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(Hooked {
            queue: UnboundedMailbox.create(),
            seen: AtomicU32::new(0),
            hook: self.clone(),
        })
    }
}
