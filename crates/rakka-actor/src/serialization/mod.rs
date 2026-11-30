// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serializer.scala (Apache-2.0).
//! Serialization (`org.apache.pekko.serialization`).
//!
//! JVM classes are replaced by logical class names with declared supertypes ([`MessageTypes`], Q-SER-1 (a)+(c));
//! a message is any [`std::any::Any`] value (Q-X-3 (A)) and a manifest is a logical class name.

mod error;
mod message_types;

pub use error::SerializationError;
pub use message_types::MessageTypes;
