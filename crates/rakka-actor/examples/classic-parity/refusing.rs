// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/dungeon/Dispatch.scala:136-147,226-228 (Apache-2.0).
//! The oracle's `pilot.Refusing` mailbox: it refuses the `DeadLetter` of a message sent to "a" with something that cannot be
//! reported either. In Pekko the `getMessage` of the exception throws; here the disposal of the panic payload does.

use rakka_actor::actor::ActorRef;
use rakka_actor::actor::fault::{Throwable, throw};
use rakka_actor::dispatch::message_queue::{Envelope, MailboxType, MessageQueue, UnboundedMailbox};
use rakka_actor::event::DeadLetter;

/// A panic payload whose disposal panics: with another payload like itself, then with the exception of the report.
pub struct Unreportable(pub u32);

impl Drop for Unreportable {
    fn drop(&mut self) {
        if self.0 > 0 {
            std::panic::resume_unwind(Box::new(Unreportable(self.0 - 1)));
        }
        throw(Throwable::illegal_state("unreportable"));
    }
}

struct Refusing(Box<dyn MessageQueue>);

impl MessageQueue for Refusing {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        let to_a = envelope
            .message
            .downcast_ref::<DeadLetter>()
            .is_some_and(|dead| dead.recipient.path().name() == "a");
        if to_a {
            std::panic::resume_unwind(Box::new(Unreportable(1)));
        }
        self.0.enqueue(receiver, envelope)
    }
    fn dequeue(&self) -> Option<Envelope> {
        self.0.dequeue()
    }
    fn number_of_messages(&self) -> usize {
        self.0.number_of_messages()
    }
    fn has_messages(&self) -> bool {
        self.0.has_messages()
    }
    fn clean_up(&self, owner: &ActorRef, dead_letters: &dyn MessageQueue) {
        self.0.clean_up(owner, dead_letters);
    }
}

pub struct RefusingMailbox;

impl MailboxType for RefusingMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(Refusing(UnboundedMailbox.create()))
    }
}
