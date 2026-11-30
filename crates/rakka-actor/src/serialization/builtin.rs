// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/Serializer.scala (Apache-2.0).
//! `NullSerializer` (identifier 0) and `ByteArraySerializer` (identifier 4, class `[B`).
//!
//! Rust has no `null`: `()` is the message `NullSerializer` gives back (Q-SER-7).

use std::any::Any;
use std::sync::Arc;

use bytes::{Buf, BufMut, Bytes};

use super::{
    ByteBufferSerializer, ByteOrder, MessageTypes, SerializationError, Serializer,
    identifier_from_config,
};
use crate::actor::props::AnyMessage;
use crate::config::Config;

/// The class name of `ByteArraySerializer`.
pub(super) const BYTE_ARRAY_SERIALIZER: &str = "org.apache.pekko.serialization.ByteArraySerializer";

/// `NullSerializer`: serializes `null` only.
pub struct NullSerializer;

impl Serializer for NullSerializer {
    fn identifier(&self) -> i32 {
        0
    }
    fn include_manifest(&self) -> bool {
        false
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
    fn class_name(&self) -> &str {
        "org.apache.pekko.serialization.NullSerializer$"
    }
}

/// `ByteArraySerializer`: the bytes of a [`Bytes`] message are the message itself, without a copy.
pub struct ByteArraySerializer {
    identifier: i32,
    types: Arc<MessageTypes>,
}

impl ByteArraySerializer {
    /// The identifier comes from `serialization-identifiers`; `types` names the classes it refuses.
    pub fn new(config: &Config, types: Arc<MessageTypes>) -> Result<Self, SerializationError> {
        let identifier = identifier_from_config(config, BYTE_ARRAY_SERIALIZER)?;
        Ok(Self { identifier, types })
    }

    fn bytes_of<'a>(&self, message: &'a dyn Any) -> Result<&'a Bytes, SerializationError> {
        message.downcast_ref::<Bytes>().ok_or_else(|| {
            let class = self.types.name_of(message).unwrap_or("an undeclared class");
            SerializationError::illegal_argument(format!(
                "{BYTE_ARRAY_SERIALIZER} only serializes byte arrays, not [{class}]"
            ))
        })
    }
}

impl Serializer for ByteArraySerializer {
    fn identifier(&self) -> i32 {
        self.identifier
    }
    fn include_manifest(&self) -> bool {
        false
    }
    fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
        self.bytes_of(message).cloned()
    }
    fn from_binary(
        &self,
        bytes: Bytes,
        _manifest: Option<&str>,
    ) -> Result<AnyMessage, SerializationError> {
        Ok(Arc::new(bytes))
    }
    fn class_name(&self) -> &str {
        BYTE_ARRAY_SERIALIZER
    }
    fn as_byte_buffer(&self) -> Option<&dyn ByteBufferSerializer> {
        Some(self)
    }
}

impl ByteBufferSerializer for ByteArraySerializer {
    fn to_buffer(
        &self,
        message: &dyn Any,
        buffer: &mut dyn BufMut,
        _order: ByteOrder,
    ) -> Result<(), SerializationError> {
        put_whole(buffer, self.bytes_of(message)?)
    }
    fn from_buffer(
        &self,
        buffer: &mut dyn Buf,
        _order: ByteOrder,
        _manifest: &str,
    ) -> Result<AnyMessage, SerializationError> {
        Ok(Arc::new(buffer.copy_to_bytes(buffer.remaining())))
    }
}

/// `ByteBuffer.put`: all of `bytes`, or `BufferOverflowException` and nothing.
pub(super) fn put_whole(buffer: &mut dyn BufMut, bytes: &[u8]) -> Result<(), SerializationError> {
    if buffer.remaining_mut() < bytes.len() {
        return Err(SerializationError::new(
            "java.nio.BufferOverflowException",
            "",
        ));
    }
    buffer.put_slice(bytes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn byte_array_serializer() -> ByteArraySerializer {
        let types = Arc::new(MessageTypes::new());
        ByteArraySerializer::new(&Config::default_reference(), types).unwrap()
    }

    fn bytes_of(message: &AnyMessage) -> &Bytes {
        message.downcast_ref::<Bytes>().unwrap()
    }

    // SerializeSpec.scala:245-250: the same array comes back.
    #[test]
    fn byte_arrays_pass_through_without_a_copy() {
        let serializer = byte_array_serializer();
        for message in [Bytes::from(b"foo".to_vec()), Bytes::new()] {
            let serialized = serializer.to_binary(&message).unwrap();
            assert_eq!(serialized.as_ptr(), message.as_ptr());
            let read = serializer.from_binary(serialized, None).unwrap();
            assert_eq!(bytes_of(&read).as_ptr(), message.as_ptr());
            assert_eq!(bytes_of(&read), &message);
        }
        assert_eq!(serializer.identifier(), 4);
        assert!(!serializer.include_manifest());
    }

    // SerializeSpec.scala:252-255
    #[test]
    fn anything_else_is_an_illegal_argument() {
        let expected = SerializationError::illegal_argument(
            "org.apache.pekko.serialization.ByteArraySerializer only serializes byte arrays, \
             not [java.lang.String]",
        );
        let serializer = byte_array_serializer();
        let text = String::from("pigdog");
        assert_eq!(serializer.to_binary(&text), Err(expected.clone()));
        let mut buffer = Vec::new();
        let written = serializer.to_buffer(&text, &mut buffer, ByteOrder::LittleEndian);
        assert_eq!(written, Err(expected));
    }

    // SerializeSpec.scala:258-275
    #[test]
    fn a_buffer_takes_the_bytes_and_gives_all_of_them_back() {
        let serializer = byte_array_serializer();
        let buffered = serializer.as_byte_buffer().unwrap();
        let message = Bytes::from_static(b"buffered");
        let mut room = [0_u8; 16];
        let mut writer = &mut room[..];
        buffered
            .to_buffer(&message, &mut writer, ByteOrder::LittleEndian)
            .unwrap();
        assert_eq!(writer.len(), 16 - message.len());
        let mut reader = &room[..message.len()];
        let read = buffered
            .from_buffer(&mut reader, ByteOrder::LittleEndian, "")
            .unwrap();
        assert_eq!(bytes_of(&read), &message);
        assert!(reader.is_empty());
        let mut small = [0_u8; 3];
        let overflow = buffered
            .to_buffer(&message, &mut &mut small[..], ByteOrder::BigEndian)
            .unwrap_err();
        assert_eq!(overflow.java_class(), "java.nio.BufferOverflowException");
        assert_eq!(small, [0; 3]);
    }

    // Serializer.scala:432-442
    #[test]
    fn null_serializes_to_no_bytes_with_identifier_zero() {
        assert_eq!(NullSerializer.identifier(), 0);
        assert!(!NullSerializer.include_manifest());
        assert_eq!(NullSerializer.to_binary(&()), Ok(Bytes::new()));
        let read = NullSerializer.from_binary(Bytes::from_static(b"x"), None);
        assert!(read.unwrap().downcast_ref::<()>().is_some());
    }
}
