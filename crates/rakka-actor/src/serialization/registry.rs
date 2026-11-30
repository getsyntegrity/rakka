// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala (Apache-2.0).
//! `Serialization`: the serializers and bindings of a system, from the configuration and the setup.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use super::serializer::path_element;
use super::{
    MessageTypes, NullSerializer, SerializationError, SerializationSetup, Serializer,
    SerializerContext, SerializerFactory,
};
use crate::config::{ActorSystemSetup, Config, FactoryRegistry};
use crate::util::scala_hash_order::iteration_order;

/// A class name and the serializer bound to it.
pub(super) type Binding = (String, Arc<dyn Serializer>);

type WarningListener = dyn Fn(&str) + Send + Sync;

/// The serializers of a system and the classes they are bound to.
pub struct Serialization {
    types: Arc<MessageTypes>,
    /// Subclasses before their superclasses.
    pub(super) bindings: Vec<Binding>,
    by_identifier: BTreeMap<i32, Arc<dyn Serializer>>,
    pub(super) max_nesting_depth: i32,
    /// The serializer of each class asked for or bound.
    pub(super) by_class: Mutex<HashMap<String, Arc<dyn Serializer>>>,
    pub(super) warning_listener: Option<Box<WarningListener>>,
}

impl Serialization {
    /// Builds every serializer of `pekko.actor.serializers` and of the `SerializationSetup`, binds the classes of
    /// `pekko.actor.serialization-bindings` and indexes the serializers by identifier.
    pub fn new(
        config: &Config,
        setup: &ActorSystemSetup,
        types: MessageTypes,
        factories: &FactoryRegistry<SerializerFactory>,
    ) -> Result<Self, SerializationError> {
        let max_nesting_depth = config.get_int("pekko.actor.serialization-max-nesting-depth")?;
        let types = Arc::new(types);
        let details = match setup.get::<SerializationSetup>() {
            Some(setup) => (setup.create_serializers)(&SerializerContext {
                config,
                binding_name: "",
                types: &types,
            }),
            None => Vec::new(),
        };

        let configured = string_map(config, "pekko.actor.serializers")?;
        let mut serializers: Vec<(String, Arc<dyn Serializer>)> = Vec::new();
        for (alias, class) in &configured {
            if is_absent_java_serializer(class, factories) {
                continue;
            }
            let context = SerializerContext {
                config,
                binding_name: alias,
                types: &types,
            };
            let factory = factories
                .lookup(class)
                .map_err(|missing| SerializationError::class_not_found(missing.name()))?;
            serializers.push((alias.clone(), factory(&context)?));
        }
        for detail in &details {
            serializers.retain(|(alias, _)| *alias != detail.alias);
            serializers.push((detail.alias.clone(), detail.serializer.clone()));
        }
        let serializers = in_map_order(serializers);

        let mut bound: Vec<Binding> = Vec::new();
        for (class, alias) in string_map(config, "pekko.actor.serialization-bindings")? {
            // protobuf bindings are kept for projects that have those classes.
            let optional = class.starts_with("com.google.protobuf")
                || class.starts_with("scalapb.GeneratedMessage");
            if alias == "none" || (optional && !types.contains(&class)) {
                continue;
            }
            if !types.contains(&class) {
                return Err(SerializationError::class_not_found(class));
            }
            match serializers.iter().find(|(known, _)| *known == alias) {
                Some((_, serializer)) => bound.push((class, serializer.clone())),
                None if configured.iter().any(|(known, name)| {
                    *known == alias && is_absent_java_serializer(name, factories)
                }) => {}
                None => {
                    return Err(SerializationError::new(
                        "java.util.NoSuchElementException",
                        format!("key not found: {alias}"),
                    ));
                }
            }
        }
        for detail in &details {
            for class in &detail.use_for {
                if !types.contains(class) {
                    return Err(SerializationError::class_not_found(class.clone()));
                }
                bound.retain(|(configured, _)| configured != class);
                bound.push((class.clone(), detail.serializer.clone()));
            }
        }

        let by_identifier = index_by_identifier(&serializers)?;
        let bindings = subclasses_first(bound, &types);
        let by_class = bindings.iter().cloned().collect();
        Ok(Self {
            bindings,
            by_class: Mutex::new(by_class),
            warning_listener: None,
            by_identifier,
            max_nesting_depth,
            types,
        })
    }

    /// Where the warnings of this module go; they are dropped otherwise.
    pub fn with_warning_listener(
        mut self,
        listener: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        self.warning_listener = Some(Box::new(listener));
        self
    }

    /// The bindings, subclasses before their superclasses.
    pub fn bindings(&self) -> impl Iterator<Item = (&str, &Arc<dyn Serializer>)> {
        self.bindings
            .iter()
            .map(|(class, serializer)| (class.as_str(), serializer))
    }

    /// The serializer with `identifier`; 0 is the `NullSerializer`.
    pub fn serializer_by_identifier(&self, identifier: i32) -> Option<&Arc<dyn Serializer>> {
        self.by_identifier.get(&identifier)
    }

    /// The declared message classes.
    pub fn types(&self) -> &MessageTypes {
        &self.types
    }
}

/// `JavaSerializer` has no Rust counterpart (Q-SER-2): unless a factory is registered under its name, its alias and
/// the bindings to it are left out.
fn is_absent_java_serializer(class: &str, factories: &FactoryRegistry<SerializerFactory>) -> bool {
    class == "org.apache.pekko.serialization.JavaSerializer" && !factories.contains(class)
}

/// The entries of the object at `path` in the order of the Scala map Pekko builds from them.
fn string_map(config: &Config, path: &str) -> Result<Vec<(String, String)>, SerializationError> {
    let object = config.get_config(path)?;
    let mut entries = Vec::new();
    for key in object.root_keys() {
        let value = object.get_string(&path_element(&key))?;
        entries.push((key, value));
    }
    Ok(in_map_order(entries))
}

fn in_map_order<T>(entries: Vec<(String, T)>) -> Vec<(String, T)> {
    let keys: Vec<&str> = entries.iter().map(|(key, _)| key.as_str()).collect();
    let order = iteration_order(&keys);
    let mut entries: Vec<Option<(String, T)>> = entries.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|position| entries[position].take())
        .collect()
}

/// An insertion sort that puts every class before its supertypes and keeps no order between unrelated ones.
fn subclasses_first(bindings: Vec<Binding>, types: &MessageTypes) -> Vec<Binding> {
    let mut sorted: Vec<Binding> = Vec::with_capacity(bindings.len());
    for (class, serializer) in bindings {
        let position = sorted
            .iter()
            .position(|(earlier, _)| types.is_assignable(earlier, &class))
            .unwrap_or(sorted.len());
        sorted.insert(position, (class, serializer));
    }
    sorted
}

fn index_by_identifier(
    serializers: &[(String, Arc<dyn Serializer>)],
) -> Result<BTreeMap<i32, Arc<dyn Serializer>>, SerializationError> {
    let mut index: BTreeMap<i32, Arc<dyn Serializer>> = BTreeMap::new();
    index.insert(0, Arc::new(NullSerializer));
    for (_, serializer) in serializers {
        let identifier = serializer.identifier();
        if let Some(existing) = index.insert(identifier, serializer.clone())
            && !Arc::ptr_eq(&existing, serializer)
        {
            return Err(SerializationError::illegal_argument(format!(
                "Serializer identifier [{identifier}] of [{}] is not unique. It is also used by [{}].",
                serializer.class_name(),
                existing.class_name()
            )));
        }
    }
    Ok(index)
}

#[cfg(test)]
pub(super) mod tests {
    use std::any::Any;

    use bytes::Bytes;

    use super::*;
    use crate::actor::props::AnyMessage;
    use crate::serialization::{SerializationSetup, SerializerDetails, serializer_factories};

    /// A serializer with a chosen identifier and name, standing for a user's.
    pub(in crate::serialization) struct Named(pub i32, pub &'static str);

    impl Serializer for Named {
        fn identifier(&self) -> i32 {
            self.0
        }
        fn include_manifest(&self) -> bool {
            false
        }
        fn to_binary(&self, _message: &dyn Any) -> Result<Bytes, SerializationError> {
            Ok(Bytes::from_static(self.1.as_bytes()))
        }
        fn from_binary(
            &self,
            _bytes: Bytes,
            _manifest: Option<&str>,
        ) -> Result<AnyMessage, SerializationError> {
            Ok(Arc::new(self.1))
        }
        fn class_name(&self) -> &str {
            self.1
        }
    }

    /// `reference.conf` under `overrides`, with `types` and a user serializer class per `(name, identifier)`.
    pub(in crate::serialization) fn load(
        overrides: &str,
        setup: &ActorSystemSetup,
        types: MessageTypes,
        classes: &[(&'static str, i32)],
    ) -> Result<Serialization, SerializationError> {
        let config = Config::parse_string(overrides)
            .unwrap()
            .with_fallback(&Config::default_reference());
        let mut factories = serializer_factories();
        for &(name, identifier) in classes {
            factories.register(
                name,
                Box::new(move |_| Ok(Arc::new(Named(identifier, name)) as Arc<dyn Serializer>)),
            );
        }
        Serialization::new(&config, setup, types, &factories)
    }

    fn defaults(overrides: &str) -> Result<Serialization, SerializationError> {
        let classes = [("A", 100), ("B", 100)];
        load(
            overrides,
            &ActorSystemSetup::empty(),
            MessageTypes::new(),
            &classes,
        )
    }

    fn bound_to<'a>(serialization: &'a Serialization, class: &str) -> Option<&'a str> {
        let found = serialization.bindings().find(|(bound, _)| *bound == class);
        found.map(|(_, serializer)| serializer.class_name())
    }

    // reference.conf:846-896; "java" and its binding are left out (Q-SER-2).
    #[test]
    fn the_defaults_bind_the_primitive_serializers() {
        let serialization = defaults("").unwrap();
        for identifier in [0, 4, 18, 19, 20, 21, 35] {
            let serializer = serialization.serializer_by_identifier(identifier);
            assert_eq!(serializer.unwrap().identifier(), identifier);
        }
        assert!(serialization.serializer_by_identifier(1).is_none());
        assert_eq!(
            bound_to(&serialization, "[B"),
            Some("org.apache.pekko.serialization.ByteArraySerializer")
        );
        assert_eq!(bound_to(&serialization, "java.io.Serializable"), None);
        assert_eq!(serialization.bindings().count(), 12);
    }

    // SerializationSetupSpec.scala:123-135; Serialization.scala:451-476
    #[test]
    fn unknown_names_fail_the_construction() {
        let cases = [
            (
                "pekko.actor.serializers.doe = \"john.is.not.here\"",
                SerializationError::class_not_found("john.is.not.here"),
            ),
            (
                "pekko.actor.serialization-bindings { \"com.acme.Nope\" = bytes }",
                SerializationError::class_not_found("com.acme.Nope"),
            ),
            (
                "pekko.actor.serialization-bindings { \"java.lang.String\" = nope }",
                SerializationError::new("java.util.NoSuchElementException", "key not found: nope"),
            ),
        ];
        for (overrides, expected) in cases {
            assert_eq!(defaults(overrides).err(), Some(expected), "{overrides}");
        }
    }

    // Serialization.scala:462-474: "none" and the protobuf classes that are absent are skipped.
    #[test]
    fn none_and_absent_protobuf_classes_are_not_bound() {
        let serialization = defaults(
            "pekko.actor.serialization-bindings {
               \"java.lang.String\" = none
               \"com.google.protobuf.GeneratedMessage\" = proto
               \"scalapb.GeneratedMessage\" = proto
             }",
        )
        .unwrap();
        assert_eq!(bound_to(&serialization, "java.lang.String"), None);
        assert_eq!(serialization.bindings().count(), 11);
    }

    // SerializeSpec.scala:283-304; Serialization.scala:534-545
    #[test]
    fn two_serializers_with_one_identifier_fail_the_construction() {
        let error = defaults("pekko.actor.serializers { one = A, two = B }").err();
        let error = error.unwrap();
        assert_eq!(error.java_class(), "java.lang.IllegalArgumentException");
        let message = error.message();
        assert!(
            message.starts_with("Serializer identifier [100] of ["),
            "{message}"
        );
        assert!(message.contains("] is not unique. It is also used by ["));
    }

    // SerializationSetupSpec.scala:101-122; Serialization.scala:434-476
    #[test]
    fn a_setup_adds_serializers_that_the_configuration_may_name() {
        let mut types = MessageTypes::new();
        types.declare("Programmatic", &[]).unwrap();
        types.declare("Configured", &[]).unwrap();
        let setup = ActorSystemSetup::empty().with_setup(SerializationSetup::new(|context| {
            assert_eq!(context.binding_name, "");
            let serializer: Arc<dyn Serializer> = Arc::new(Named(200, "Code"));
            vec![SerializerDetails::new(
                "test",
                serializer,
                &["Programmatic", "java.lang.String"],
            )]
        }));
        let overrides = "pekko.actor.serialization-bindings { Configured = test }";
        let serialization = load(overrides, &setup, types, &[]).unwrap();
        for class in ["Programmatic", "Configured", "java.lang.String"] {
            assert_eq!(bound_to(&serialization, class), Some("Code"), "{class}");
        }
        assert!(serialization.serializer_by_identifier(200).is_some());
    }
}
