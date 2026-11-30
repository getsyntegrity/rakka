// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serializer.scala (Apache-2.0).
//! The serializer SPI.

use std::any::Any;

use bytes::{Buf, BufMut, Bytes};

use super::{MessageTypes, SerializationError};
use crate::actor::props::AnyMessage;
use crate::config::Config;
/// The order of the multi-byte values in a buffer (`ByteBuffer.order`); a new `ByteBuffer` is big-endian.
pub use crate::util::swar::ByteOrder;

/// `Serializer`: a bimap between messages and bytes. Serializers are shared between threads.
#[allow(clippy::wrong_self_convention)] // `fromBinary` is the name of the SPI
pub trait Serializer: Send + Sync {
    /// Unique value of this implementation; 0 to 40 are reserved for Pekko.
    fn identifier(&self) -> i32;

    /// Whether `from_binary` needs the class name of the message.
    fn include_manifest(&self) -> bool;

    /// The bytes of `message`; they are immutable.
    fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError>;

    /// The message in `bytes`; `manifest` is the declared class name, when there is one.
    fn from_binary(
        &self,
        bytes: Bytes,
        manifest: Option<&str>,
    ) -> Result<AnyMessage, SerializationError>;

    /// `getClass.getName` of the serializer, as error messages show it.
    fn class_name(&self) -> &str {
        std::any::type_name::<Self>()
    }

    /// This serializer as a [`SerializerWithStringManifest`], when it is one.
    fn as_string_manifest(&self) -> Option<&dyn SerializerWithStringManifest> {
        None
    }

    /// This serializer as a [`ByteBufferSerializer`], when it is one.
    fn as_byte_buffer(&self) -> Option<&dyn ByteBufferSerializer> {
        None
    }
}

/// `SerializerWithStringManifest`: the type hint is a string the serializer chooses. Register it wrapped in
/// [`StringManifest`].
#[allow(clippy::wrong_self_convention)]
pub trait SerializerWithStringManifest: Send + Sync + 'static {
    /// See [`Serializer::identifier`].
    fn identifier(&self) -> i32;

    /// The type hint of `message`; `""` when none is needed.
    fn manifest(&self, message: &dyn Any) -> Result<String, SerializationError>;

    /// See [`Serializer::to_binary`].
    fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError>;

    /// The message in `bytes`; an unknown manifest should be a [`SerializationError::not_serializable`].
    fn from_binary(&self, bytes: Bytes, manifest: &str) -> Result<AnyMessage, SerializationError>;

    /// See [`Serializer::class_name`].
    fn class_name(&self) -> &str {
        std::any::type_name::<Self>()
    }

    /// See [`Serializer::as_byte_buffer`].
    fn as_byte_buffer(&self) -> Option<&dyn ByteBufferSerializer> {
        None
    }
}

/// The [`Serializer`] of a [`SerializerWithStringManifest`]: `includeManifest` is `true` and a class manifest is
/// passed as its name, `""` when there is none.
pub struct StringManifest<S>(pub S);

impl<S: SerializerWithStringManifest> Serializer for StringManifest<S> {
    fn identifier(&self) -> i32 {
        self.0.identifier()
    }
    fn include_manifest(&self) -> bool {
        true
    }
    fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
        self.0.to_binary(message)
    }
    fn from_binary(
        &self,
        bytes: Bytes,
        manifest: Option<&str>,
    ) -> Result<AnyMessage, SerializationError> {
        self.0.from_binary(bytes, manifest.unwrap_or(""))
    }
    fn class_name(&self) -> &str {
        self.0.class_name()
    }
    fn as_string_manifest(&self) -> Option<&dyn SerializerWithStringManifest> {
        Some(&self.0)
    }
    fn as_byte_buffer(&self) -> Option<&dyn ByteBufferSerializer> {
        self.0.as_byte_buffer()
    }
}

/// `ByteBufferSerializer`: serialization into and out of a caller's buffer.
#[allow(clippy::wrong_self_convention)]
pub trait ByteBufferSerializer: Send + Sync {
    /// Writes `message` into `buffer`; `java.nio.BufferOverflowException` when it does not fit.
    fn to_buffer(
        &self,
        message: &dyn Any,
        buffer: &mut dyn BufMut,
        order: ByteOrder,
    ) -> Result<(), SerializationError>;

    /// Reads the message from `buffer`.
    fn from_buffer(
        &self,
        buffer: &mut dyn Buf,
        order: ByteOrder,
        manifest: &str,
    ) -> Result<AnyMessage, SerializationError>;
}

/// `Serializers.manifestFor`: the manifest to send along with the bytes of `message`.
pub fn manifest_for(
    serializer: &dyn Serializer,
    message: &dyn Any,
    types: &MessageTypes,
) -> Result<String, SerializationError> {
    let message = message_of(message);
    match serializer.as_string_manifest() {
        Some(string_manifest) => string_manifest.manifest(message),
        None if serializer.include_manifest() => {
            types.name_of(message).map(str::to_owned).ok_or_else(|| {
                SerializationError::not_serializable("the class of the message is not declared")
            })
        }
        None => Ok(String::new()),
    }
}

/// `BaseSerializer.identifierFromConfig`: `pekko.actor.serialization-identifiers."<name>"`.
pub fn identifier_from_config(config: &Config, name: &str) -> Result<i32, SerializationError> {
    let path = format!(
        "pekko.actor.serialization-identifiers.{}",
        path_element(name)
    );
    Ok(config.get_int(&path)?)
}

/// The value `message` stands for. An [`AnyMessage`] borrowed as `&dyn Any` is the `Arc` itself, whose type is no
/// message class, so it is replaced by what it holds.
pub(super) fn message_of(mut message: &dyn Any) -> &dyn Any {
    while let Some(shared) = message.downcast_ref::<AnyMessage>() {
        message = shared.as_ref();
    }
    message
}

/// `name` as one quoted element of a config path: class names have dots and `$`.
pub(super) fn path_element(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    struct Versioned;

    impl SerializerWithStringManifest for Versioned {
        fn identifier(&self) -> i32 {
            77
        }
        fn manifest(&self, _message: &dyn Any) -> Result<String, SerializationError> {
            Ok("order-v2".to_owned())
        }
        fn to_binary(&self, _message: &dyn Any) -> Result<Bytes, SerializationError> {
            Ok(Bytes::from_static(b"x"))
        }
        fn from_binary(
            &self,
            _bytes: Bytes,
            manifest: &str,
        ) -> Result<AnyMessage, SerializationError> {
            Ok(Arc::new(manifest.to_owned()))
        }
    }

    struct Plain(bool);

    impl Serializer for Plain {
        fn identifier(&self) -> i32 {
            78
        }
        fn include_manifest(&self) -> bool {
            self.0
        }
        fn to_binary(&self, _message: &dyn Any) -> Result<Bytes, SerializationError> {
            Ok(Bytes::new())
        }
        fn from_binary(
            &self,
            _bytes: Bytes,
            _manifest: Option<&str>,
        ) -> Result<AnyMessage, SerializationError> {
            Ok(Arc::new(()))
        }
    }

    fn manifest_seen(serializer: &dyn Serializer, manifest: Option<&str>) -> String {
        let message = serializer.from_binary(Bytes::new(), manifest).unwrap();
        message.downcast_ref::<String>().unwrap().clone()
    }

    // Serializer.scala:140-186
    #[test]
    fn a_string_manifest_serializer_includes_a_manifest_and_receives_class_names_as_text() {
        let serializer = StringManifest(Versioned);
        assert_eq!(serializer.identifier(), 77);
        assert!(serializer.include_manifest());
        assert_eq!(serializer.to_binary(&1_i32).unwrap(), "x");
        assert_eq!(
            manifest_seen(&serializer, Some("java.lang.String")),
            "java.lang.String"
        );
        assert_eq!(manifest_seen(&serializer, None), "");
        assert!(serializer.as_string_manifest().is_some());
        assert!(serializer.as_byte_buffer().is_none());
        assert!(serializer.class_name().ends_with("Versioned"));
    }

    // Serializer.scala:95-103
    #[test]
    fn manifest_for_is_the_serializers_manifest_the_class_name_or_nothing() {
        let types = MessageTypes::new();
        let message = String::from("m");
        let manifest = |serializer: &dyn Serializer| manifest_for(serializer, &message, &types);
        assert_eq!(manifest(&StringManifest(Versioned)).unwrap(), "order-v2");
        assert_eq!(manifest(&Plain(true)).unwrap(), "java.lang.String");
        assert_eq!(manifest(&Plain(false)).unwrap(), "");
        let undeclared = manifest_for(&Plain(true), &Versioned, &types).unwrap_err();
        assert_eq!(undeclared.java_class(), "java.io.NotSerializableException");
        assert!(Plain(false).as_string_manifest().is_none());
    }

    // Serializer.scala:244-296 and reference.conf:881-896
    #[test]
    fn an_identifier_is_read_from_the_serialization_identifiers() {
        let config = Config::default_reference();
        let bytes = "org.apache.pekko.serialization.ByteArraySerializer";
        assert_eq!(identifier_from_config(&config, bytes), Ok(4));
        assert_eq!(identifier_from_config(&config, "primitive-long"), Ok(18));
        let missing = identifier_from_config(&config, "com.acme.Nope").unwrap_err();
        assert_eq!(
            missing.java_class(),
            "com.typesafe.config.ConfigException$Missing"
        );
        assert!(missing.message().contains("com.acme.Nope"), "{missing}");
    }
}
