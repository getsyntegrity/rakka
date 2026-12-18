// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/event/Logging.scala (Apache-2.0).
//! `/system/UnhandledMessageForwarder`: what `pekko.actor.debug.unhandled` starts.

use std::sync::Arc;

use super::{DebugEvent, EventStream, UnhandledMessage};
use crate::actor::failure::Failure;
use crate::actor::props::{Actor, ActorContext, AnyMessage, Handled};

/// The name Pekko gives it under `/system`.
pub(crate) const UNHANDLED_FORWARDER_NAME: &str = "UnhandledMessageForwarder";

/// Publishes each `UnhandledMessage` it is told as a `Debug` of the actor that left it unhandled.
pub(crate) struct UnhandledForwarder(pub(crate) Arc<EventStream>);

impl Actor for UnhandledForwarder {
    fn receive(&mut self, _: &mut ActorContext, msg: &AnyMessage) -> Result<Handled, Failure> {
        let Some(unhandled) = msg.downcast_ref::<UnhandledMessage>() else {
            return Ok(Handled::No);
        };
        let (sender, recipient) = (&unhandled.sender, &unhandled.recipient);
        let text = message_text(&unhandled.message);
        self.0.publish_debug(DebugEvent {
            log_source: recipient.path().to_string(),
            // `rcp.getClass`: the class of the reference, not of the actor
            log_class: recipient.0.java_class().to_owned(),
            message: format!("unhandled message from {sender}: {text}"),
        });
        Ok(Handled::Yes)
    }
}

/// The `toString` of a message, for the types whose text the JVM and Rust write alike. A type-erased message of any other
/// type has no text to show (Q-EVT-10).
fn message_text(message: &AnyMessage) -> String {
    macro_rules! shown_as {
        ($($shown:ty),*) => {
            $(if let Some(value) = message.downcast_ref::<$shown>() {
                return value.to_string();
            })*
        };
    }
    shown_as!(
        &str, String, char, bool, i8, i16, i32, i64, isize, u8, u16, u32, u64, usize
    );
    "<message without text>".to_owned()
}
