// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/actor/ActorCell.scala (`invoke`) and actor/Stash.scala:177-188 (Apache-2.0).
//! `currentMessage` is the dequeued envelope itself, which is what a stash keeps. Integration: real actor, mailbox and dispatcher.

use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use crate::actor::actor_ref::ActorRef;
use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::system::ActorSystem;
use crate::dispatch::message_queue::{Envelope, MailboxType, MessageQueue, UnboundedMailbox};

/// A FIFO that reports the identity of each envelope it hands out.
struct Reporting(Box<dyn MessageQueue>, Sender<String>);

impl MessageQueue for Reporting {
    fn enqueue(&self, receiver: &ActorRef, envelope: Envelope) -> bool {
        self.0.enqueue(receiver, envelope)
    }
    fn dequeue(&self) -> Option<Envelope> {
        let envelope = self.0.dequeue()?;
        self.1.send(format!("{:?}", envelope.identity())).unwrap();
        Some(envelope)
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

struct ReportingMailbox(Sender<String>);

impl MailboxType for ReportingMailbox {
    fn create(&self, _dead_letters: &ActorRef) -> Box<dyn MessageQueue> {
        Box::new(Reporting(UnboundedMailbox.create(), self.0.clone()))
    }
}

/// Reports the identity of its current message.
struct ReportsCurrent(Sender<String>);

impl Actor for ReportsCurrent {
    fn receive(&mut self, ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        let state = ctx.cell.st.lock().unwrap();
        let current = state.current.as_ref().expect("a current message");
        self.0.send(format!("{:?}", current.identity())).unwrap();
        Ok(Handled::Yes)
    }
}

#[test]
fn the_current_message_is_the_envelope_that_was_dequeued() {
    let system = ActorSystem::create("envelope-identity").unwrap();
    let (dequeued, handed_out) = channel();
    let (current, seen) = channel();
    let props = Props::new(move || ReportsCurrent(current.clone()));
    let worker = system
        .actor_of_named(props.with_mailbox(ReportingMailbox(dequeued)), "worker")
        .unwrap();
    for message in ["first", "second"] {
        worker.tell(message, None);
        let delivered = handed_out.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(seen.recv_timeout(Duration::from_secs(5)), Ok(delivered));
    }
    system.terminate().wait(Duration::from_secs(5));
}

/// Sends itself one envelope through its local reference, as the hand-over does, and reports which it was.
struct SendsItself(Sender<String>);

impl Actor for SendsItself {
    fn receive(&mut self, ctx: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        if msg.is::<&str>() {
            let envelope = Envelope::new(Arc::new(1_u8), None);
            self.0.send(format!("{:?}", envelope.identity())).unwrap();
            ctx.cell.local_ref().0.send_message(envelope);
        }
        Ok(Handled::Yes)
    }
}

#[test]
fn a_local_reference_enqueues_the_envelope_it_is_given() {
    let system = ActorSystem::create("envelope-handover").unwrap();
    let (dequeued, handed_out) = channel();
    let (sent, built) = channel();
    let props = Props::new(move || SendsItself(sent.clone()));
    let worker = system
        .actor_of_named(props.with_mailbox(ReportingMailbox(dequeued)), "worker")
        .unwrap();
    worker.tell("go", None);
    let _go = handed_out.recv_timeout(Duration::from_secs(5)).unwrap();
    let identity = built.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(
        handed_out.recv_timeout(Duration::from_secs(5)),
        Ok(identity)
    );
    system.terminate().wait(Duration::from_secs(5));
}
