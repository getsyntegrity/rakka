// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serialization.scala and actor/src/main/scala/org/apache/pekko/serialization/NestedDeserialization.scala (Apache-2.0).
//! Messages to bytes and back: `serialize` and the `deserialize` family.

use std::any::Any;
use std::cell::Cell;
use std::sync::Arc;

use bytes::{Buf, Bytes};

use super::serializer::message_of;
use super::{ByteOrder, Serialization, SerializationError, Serializer};
use crate::actor::props::AnyMessage;

impl Serialization {
    /// The bytes of `message`, from the serializer of its class. An `AnyMessage`, as `deserialize` returns it, may be
    /// passed as `&read`: it is the message it holds. A `Serializer` called directly needs `read.as_ref()`.
    pub fn serialize(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
        let message = message_of(message);
        self.find_serializer_for(Some(message))?.to_binary(message)
    }

    /// The message in `bytes` from the serializer `serializer_id`. `manifest` is a string manifest, a declared class
    /// name for a serializer that includes manifests, or `""`.
    pub fn deserialize(
        &self,
        bytes: Bytes,
        serializer_id: i32,
        manifest: &str,
    ) -> Result<AnyMessage, SerializationError> {
        let serializer = self.known_serializer(serializer_id, manifest, "sync")?;
        self.deserialize_with(bytes, serializer.as_ref(), manifest)
    }

    /// The message in `bytes` from the serializer of the declared class `class`.
    pub fn deserialize_as(
        &self,
        bytes: Bytes,
        class: &str,
    ) -> Result<AnyMessage, SerializationError> {
        self.serializer_for(class)?.from_binary(bytes, Some(class))
    }

    /// [`Serialization::deserialize`] from a buffer, without a copy when the serializer reads buffers.
    pub fn deserialize_buffer(
        &self,
        buffer: &mut dyn Buf,
        order: ByteOrder,
        serializer_id: i32,
        manifest: &str,
    ) -> Result<AnyMessage, SerializationError> {
        // The two messages differ in one word ("synch"), copied from Pekko (Q-SER-1).
        let serializer = self.known_serializer(serializer_id, manifest, "synch")?;
        match serializer.as_byte_buffer() {
            Some(reader) => reader.from_buffer(buffer, order, manifest),
            None => {
                let bytes = buffer.copy_to_bytes(buffer.remaining());
                self.deserialize_with(bytes, serializer.as_ref(), manifest)
            }
        }
    }

    fn known_serializer(
        &self,
        serializer_id: i32,
        manifest: &str,
        sync_word: &str,
    ) -> Result<Arc<dyn Serializer>, SerializationError> {
        let found = self.serializer_by_identifier(serializer_id);
        found.cloned().ok_or_else(|| {
            SerializationError::not_serializable(format!(
                "Cannot find serializer with id [{serializer_id}] (manifest [{manifest}]). The most probable reason \
                 is that the configuration entry pekko.actor.serializers is not in {sync_word} between the two systems."
            ))
        })
    }

    fn deserialize_with(
        &self,
        bytes: Bytes,
        serializer: &dyn Serializer,
        manifest: &str,
    ) -> Result<AnyMessage, SerializationError> {
        let _level = NestingLevel::enter(self.max_nesting_depth)?;
        if let Some(string_manifest) = serializer.as_string_manifest() {
            return string_manifest.from_binary(bytes, manifest);
        }
        // A manifest the serializer does not use is not resolved.
        if manifest.is_empty() || !serializer.include_manifest() {
            return serializer.from_binary(bytes, None);
        }
        if !self.types().contains(manifest) {
            return Err(SerializationError::not_serializable(format!(
                "Cannot find manifest class [{manifest}] for serializer with id [{}].",
                serializer.identifier()
            )));
        }
        serializer.from_binary(bytes, Some(manifest))
    }
}

thread_local! {
    /// How many deserializations are running one inside another on this thread.
    static NESTING: Cell<i32> = const { Cell::new(0) };
}

/// One level of `NestedDeserialization.atNextLevel`, left when dropped.
struct NestingLevel;

impl NestingLevel {
    fn enter(max: i32) -> Result<Self, SerializationError> {
        NESTING.set(NESTING.get() + 1);
        let level = Self;
        if NESTING.get() > max {
            return Err(SerializationError::not_serializable(format!(
                "Message exceeds the maximum deserialization nesting depth of [{max}]. \
                 Configure with 'pekko.actor.serialization-max-nesting-depth'."
            )));
        }
        Ok(level)
    }
}

impl Drop for NestingLevel {
    fn drop(&mut self) {
        NESTING.set(NESTING.get() - 1);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{OnceLock, Weak};

    use super::*;
    use crate::config::ActorSystemSetup;
    use crate::serialization::registry::tests::load;
    use crate::serialization::{MessageTypes, SerializationSetup, SerializerDetails, manifest_for};

    /// A payload that encloses another one: `n` levels are left after the first byte `n`.
    #[derive(Default)]
    struct Envelope(Arc<OnceLock<Weak<Serialization>>>);

    impl Serializer for Envelope {
        fn identifier(&self) -> i32 {
            300
        }
        fn include_manifest(&self) -> bool {
            true
        }
        fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
            let levels = message.downcast_ref::<Levels>().unwrap();
            Ok(Bytes::copy_from_slice(&[levels.0]))
        }
        fn from_binary(
            &self,
            bytes: Bytes,
            manifest: Option<&str>,
        ) -> Result<AnyMessage, SerializationError> {
            let left = bytes[0];
            if left > 0 {
                let serialization = self.0.get().unwrap().upgrade().unwrap();
                serialization.deserialize(Bytes::copy_from_slice(&[left - 1]), 300, "")?;
            }
            Ok(Arc::new(manifest.map(str::to_owned)))
        }
    }

    struct Levels(u8);

    fn system(overrides: &str) -> Arc<Serialization> {
        let mut types = MessageTypes::new();
        types.register::<Levels>("Levels", &[]).unwrap();
        let handle = Arc::new(OnceLock::new());
        let enclosed = handle.clone();
        let setup = ActorSystemSetup::empty().with_setup(SerializationSetup::new(move |_| {
            let serializer: Arc<dyn Serializer> = Arc::new(Envelope(enclosed.clone()));
            vec![SerializerDetails::new("envelope", serializer, &["Levels"])]
        }));
        let serialization = Arc::new(load(overrides, &setup, types, &[]).unwrap());
        handle.set(Arc::downgrade(&serialization)).unwrap();
        serialization
    }

    /// The class manifest the envelope serializer was given.
    fn manifest_seen(read: Result<AnyMessage, SerializationError>) -> Option<String> {
        read.unwrap()
            .downcast_ref::<Option<String>>()
            .unwrap()
            .clone()
    }

    fn levels(count: u8) -> Bytes {
        Bytes::copy_from_slice(&[count])
    }

    // SerializationSetupSpec.scala:103-109; Serialization.scala:180-185, :281-285
    #[test]
    fn a_message_comes_back_by_identifier_and_manifest_or_by_class() {
        let serialization = system("");
        assert_eq!(serialization.serialize(&Levels(3)).unwrap(), levels(3));
        let by_manifest = serialization.deserialize(levels(0), 300, "Levels");
        assert_eq!(manifest_seen(by_manifest), Some("Levels".to_owned()));
        let by_class = serialization.deserialize_as(levels(0), "Levels");
        assert_eq!(manifest_seen(by_class), Some("Levels".to_owned()));
        let without = serialization.deserialize(levels(0), 300, "");
        assert_eq!(manifest_seen(without), None);
        let text = serialization.serialize(&String::from("é")).unwrap();
        let read = serialization
            .deserialize(text, 20, "ignored.Class")
            .unwrap();
        assert_eq!(read.downcast_ref::<String>().unwrap(), "é");
    }

    // What `deserialize` returns is an `AnyMessage`: borrowed as it is, it still stands for the message inside.
    #[test]
    fn a_deserialized_message_can_be_serialized_again() {
        let serialization = system("");
        let bytes = Bytes::from_static(b"again");
        let read = serialization.deserialize(bytes.clone(), 20, "").unwrap();
        for message in [&read as &dyn Any, read.as_ref()] {
            assert_eq!(serialization.serialize(message).unwrap(), bytes);
            let serializer = serialization.find_serializer_for(Some(message)).unwrap();
            assert_eq!(serializer.identifier(), 20);
            let manifest = manifest_for(&Envelope::default(), message, serialization.types());
            assert_eq!(manifest.unwrap(), "java.lang.String");
        }
    }

    // Serialization.scala:191-263
    #[test]
    fn unknown_identifiers_and_manifests_are_not_serializable() {
        let serialization = system("");
        let cases = [
            (
                serialization.deserialize(levels(0), 999, "m"),
                "Cannot find serializer with id [999] (manifest [m]). The most probable reason is that the \
                 configuration entry pekko.actor.serializers is not in sync between the two systems.",
            ),
            (
                serialization.deserialize_buffer(&mut &[0_u8][..], ByteOrder::BigEndian, -1, ""),
                "Cannot find serializer with id [-1] (manifest []). The most probable reason is that the \
                 configuration entry pekko.actor.serializers is not in synch between the two systems.",
            ),
            (
                serialization.deserialize(levels(0), 300, "no.such.Class"),
                "Cannot find manifest class [no.such.Class] for serializer with id [300].",
            ),
        ];
        for (read, message) in cases {
            assert_eq!(
                read.err(),
                Some(SerializationError::not_serializable(message))
            );
        }
    }

    // Serialization.scala:268-300
    #[test]
    fn a_buffer_is_read_by_the_serializer_or_copied_for_it() {
        let serialization = system("");
        let mut little_endian = &[5_u8, 0, 0, 0, 0, 0, 0, 0][..];
        let long =
            serialization.deserialize_buffer(&mut little_endian, ByteOrder::LittleEndian, 18, "");
        assert_eq!(long.unwrap().downcast_ref(), Some(&5_i64));
        let mut copied = &[0_u8][..];
        let read =
            serialization.deserialize_buffer(&mut copied, ByteOrder::BigEndian, 300, "Levels");
        assert_eq!(manifest_seen(read), Some("Levels".to_owned()));
        assert!(copied.is_empty());
    }

    // NestedDeserialization.scala:38-65; reference.conf:780-785
    #[test]
    fn nesting_beyond_the_configured_depth_is_not_serializable() {
        for (overrides, depth) in [
            ("", 32),
            ("pekko.actor.serialization-max-nesting-depth = 2", 2),
        ] {
            let serialization = system(overrides);
            // `levels(n)` is n + 1 nested payloads.
            assert!(
                serialization
                    .deserialize(levels(depth - 1), 300, "")
                    .is_ok()
            );
            let error = serialization.deserialize(levels(depth), 300, "").err();
            assert_eq!(
                error,
                Some(SerializationError::not_serializable(format!(
                    "Message exceeds the maximum deserialization nesting depth of [{depth}]. \
                     Configure with 'pekko.actor.serialization-max-nesting-depth'."
                )))
            );
            // The failure leaves the depth of the thread where it was.
            assert!(
                serialization
                    .deserialize(levels(depth - 1), 300, "")
                    .is_ok()
            );
        }
    }
}
