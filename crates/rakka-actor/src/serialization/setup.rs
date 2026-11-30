// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/SerializationSetup.scala (Apache-2.0).
//! Programmatic serializers and bindings (`SerializationSetup`, `SerializerDetails`).

use std::sync::Arc;

use super::{MessageTypes, Serializer};
use crate::config::{Config, Setup};

/// One programmatic serializer: its alias, which configured bindings may name, and the classes it is bound to.
pub struct SerializerDetails {
    pub(super) alias: String,
    pub(super) serializer: Arc<dyn Serializer>,
    pub(super) use_for: Vec<String>,
}

impl SerializerDetails {
    /// `SerializerDetails(alias, serializer, useFor)`; `use_for` holds declared class names.
    pub fn new(alias: &str, serializer: Arc<dyn Serializer>, use_for: &[&str]) -> Self {
        Self {
            alias: alias.to_owned(),
            serializer,
            use_for: use_for.iter().map(|&class| class.to_owned()).collect(),
        }
    }
}

type CreateSerializers =
    dyn Fn(&Config, &Arc<MessageTypes>) -> Vec<SerializerDetails> + Send + Sync;

/// The [`Setup`] that adds serializers to those of the configuration; its serializers replace configured ones with
/// the same alias and its bindings those of the same class.
pub struct SerializationSetup {
    pub(super) create_serializers: Box<CreateSerializers>,
}

impl SerializationSetup {
    /// `SerializationSetup(createSerializers)`: called once, with the configuration and the declared classes.
    pub fn new(
        create_serializers: impl Fn(&Config, &Arc<MessageTypes>) -> Vec<SerializerDetails>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        Self {
            create_serializers: Box::new(create_serializers),
        }
    }
}

impl Setup for SerializationSetup {
    fn class_name() -> &'static str {
        "org.apache.pekko.serialization.SerializationSetup"
    }
}
