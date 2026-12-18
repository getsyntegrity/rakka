// Derived from Apache Pekko 2.0.0 actor-tests/src/test/scala/org/apache/pekko/actor/ActorMailboxSpec.scala (Apache-2.0).
//! The default mailbox inside a real system: which queue an actor without any selection gets.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled, Props};
use crate::actor::system::ActorSystem;

/// `QueueReportingActor`: answers any message with the class of its own mailbox's queue.
struct ReportsItsQueue(Sender<&'static str>);

impl Actor for ReportsItsQueue {
    fn receive(&mut self, ctx: &mut ActorContext, _msg: &AnyMessage) -> Result<Handled, Failure> {
        Ok(if self.0.send(ctx.cell.user_queue_class_name()).is_ok() {
            Handled::Yes
        } else {
            Handled::No
        })
    }
}

/// `ActorMailboxSpec.scala:255-257`: "get an unbounded message queue by default".
#[test]
fn an_actor_without_mailbox_selection_gets_the_unbounded_queue() {
    let system = ActorSystem::create("default-mailbox").expect("system");
    let (report, reported) = channel();
    let actor = system
        .actor_of_named(
            Props::new(move || ReportsItsQueue(report.clone())),
            "default-default",
        )
        .expect("actor");
    actor.tell("ping", None);
    let queue_class = reported.recv_timeout(Duration::from_secs(5));
    assert!(system.terminate().wait(Duration::from_secs(10)).is_some());
    assert_eq!(
        queue_class,
        Ok("org.apache.pekko.dispatch.UnboundedMailbox$MessageQueue")
    );
}
