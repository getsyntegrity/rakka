// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serializer.scala (Apache-2.0).
//! Serialization (`org.apache.pekko.serialization`).
//!
//! JVM classes are replaced by logical class names with declared supertypes ([`MessageTypes`], Q-SER-1 (a)+(c));
//! a message is any [`std::any::Any`] value (Q-X-3 (A)) and a manifest is a logical class name.

mod boolean;
mod builtin;
mod error;
mod factories;
mod message_types;
mod primitive;
mod registry;
mod resolution;
mod serializer;
mod setup;
mod wire;

pub use boolean::BooleanSerializer;
pub use builtin::{ByteArraySerializer, NullSerializer};
pub use error::SerializationError;
pub use factories::{SerializerContext, SerializerFactory, serializer_factories};
pub use message_types::MessageTypes;
pub use primitive::{ByteStringSerializer, IntSerializer, LongSerializer, StringSerializer};
pub use registry::Serialization;
pub use serializer::{
    ByteBufferSerializer, ByteOrder, Serializer, SerializerWithStringManifest, StringManifest,
    identifier_from_config, manifest_for,
};
pub use setup::{SerializationSetup, SerializerDetails};
