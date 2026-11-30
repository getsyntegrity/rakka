// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala (Apache-2.0).
//! Serializers by class name: Pekko creates them by reflection from `pekko.actor.serializers`, Rust looks the name
//! up in a [`FactoryRegistry`] (Q-X-2).

use std::sync::Arc;

use super::{
    BooleanSerializer, ByteArraySerializer, ByteStringSerializer, IntSerializer, LongSerializer,
    MessageTypes, SerializationError, Serializer, StringSerializer,
};
use crate::config::{Config, FactoryRegistry};

/// What a serializer may be built from: the arguments of Pekko's constructors. Only this crate builds it, so that
/// the actor system can be added later.
#[non_exhaustive]
pub struct SerializerContext<'a> {
    /// The configuration of the system.
    pub config: &'a Config,
    /// The alias under which `pekko.actor.serializers` names the serializer; empty for a `SerializationSetup`.
    pub binding_name: &'a str,
    /// The declared message classes.
    pub types: &'a Arc<MessageTypes>,
}

/// Builds one serializer instance.
pub type SerializerFactory = Box<
    dyn Fn(&SerializerContext<'_>) -> Result<Arc<dyn Serializer>, SerializationError> + Send + Sync,
>;

/// The serializers of `reference.conf` under their class names; register user serializers into it. `JavaSerializer`
/// is not among them: there is no Java serialization (Q-SER-2).
pub fn serializer_factories() -> FactoryRegistry<SerializerFactory> {
    let mut factories: FactoryRegistry<SerializerFactory> = FactoryRegistry::new();
    factories.register(
        "org.apache.pekko.serialization.ByteArraySerializer",
        Box::new(|context| {
            let serializer = ByteArraySerializer::new(context.config, context.types.clone())?;
            Ok(Arc::new(serializer) as Arc<dyn Serializer>)
        }),
    );
    macro_rules! configured {
        ($($serializer:ident),*) => {$(
            factories.register(
                concat!("org.apache.pekko.serialization.", stringify!($serializer)),
                Box::new(|context| {
                    Ok(Arc::new($serializer::new(context.config)?) as Arc<dyn Serializer>)
                }),
            );
        )*};
    }
    configured!(
        LongSerializer,
        IntSerializer,
        StringSerializer,
        ByteStringSerializer,
        BooleanSerializer
    );
    factories
}

#[cfg(test)]
mod tests {
    use super::*;

    // reference.conf:846-896
    #[test]
    fn every_serializer_of_reference_conf_but_java_is_registered_with_its_identifier() {
        let config = Config::default_reference();
        let types = Arc::new(MessageTypes::new());
        let factories = serializer_factories();
        let configured = config.get_config("pekko.actor.serializers").unwrap();
        let mut identifiers = Vec::new();
        for alias in configured.root_keys() {
            let class = configured.get_string(&alias).unwrap();
            let context = SerializerContext {
                config: &config,
                binding_name: &alias,
                types: &types,
            };
            match factories.lookup(&class) {
                Ok(factory) => {
                    let serializer = factory(&context).unwrap();
                    assert_eq!(serializer.class_name(), class);
                    identifiers.push(serializer.identifier());
                }
                Err(missing) => {
                    assert_eq!(
                        missing.name(),
                        "org.apache.pekko.serialization.JavaSerializer"
                    );
                }
            }
        }
        identifiers.sort_unstable();
        assert_eq!(identifiers, [4, 18, 19, 20, 21, 35]);
    }
}
