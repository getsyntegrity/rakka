// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/PrimitiveSerializers.scala (Apache-2.0).
//! `BooleanSerializer` (35).

use std::any::Any;
use std::sync::Arc;

use bytes::{Buf, BufMut, Bytes};

use super::builtin::put_whole;
use super::primitive::{out_of_bounds, require};
use super::{
    ByteBufferSerializer, ByteOrder, SerializationError, Serializer, identifier_from_config,
};
use crate::actor::props::AnyMessage;
use crate::config::Config;

/// `BooleanSerializer`: `bool` as one byte, `0` or `1`. A message that is not a `bool` is an illegal argument.
pub struct BooleanSerializer {
    identifier: i32,
}

impl BooleanSerializer {
    /// The identifier comes from `serialization-identifiers`.
    pub fn new(config: &Config) -> Result<Self, SerializationError> {
        let identifier = identifier_from_config(config, "primitive-boolean")?;
        Ok(Self { identifier })
    }

    fn flag(message: &dyn Any) -> Result<u8, SerializationError> {
        if let Some(&flag) = message.downcast_ref::<bool>() {
            return Ok(u8::from(flag));
        }
        // `s"... $b"` shows the object; of an arbitrary type only these can be shown.
        let shown = message
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| message.downcast_ref::<i32>().map(i32::to_string))
            .or_else(|| message.downcast_ref::<i64>().map(i64::to_string))
            .unwrap_or_else(|| "an undeclared object".to_owned());
        Err(SerializationError::illegal_argument(format!(
            "Non boolean flag: {shown}"
        )))
    }

    fn value(byte: u8) -> Result<AnyMessage, SerializationError> {
        match byte {
            0 => Ok(Arc::new(false)),
            1 => Ok(Arc::new(true)),
            other => Err(SerializationError::illegal_argument(format!(
                "Non boolean flag byte: {}",
                other.cast_signed()
            ))),
        }
    }
}

impl Serializer for BooleanSerializer {
    fn identifier(&self) -> i32 {
        self.identifier
    }
    fn include_manifest(&self) -> bool {
        false
    }
    fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
        Ok(Bytes::copy_from_slice(&[Self::flag(message)?]))
    }
    fn from_binary(
        &self,
        bytes: Bytes,
        _manifest: Option<&str>,
    ) -> Result<AnyMessage, SerializationError> {
        Self::value(*bytes.first().ok_or_else(|| out_of_bounds(0, 0))?)
    }
    fn class_name(&self) -> &str {
        "org.apache.pekko.serialization.BooleanSerializer"
    }
    fn as_byte_buffer(&self) -> Option<&dyn ByteBufferSerializer> {
        Some(self)
    }
}

impl ByteBufferSerializer for BooleanSerializer {
    fn to_buffer(
        &self,
        message: &dyn Any,
        buffer: &mut dyn BufMut,
        _order: ByteOrder,
    ) -> Result<(), SerializationError> {
        put_whole(buffer, &[Self::flag(message)?])
    }
    fn from_buffer(
        &self,
        buffer: &mut dyn Buf,
        _order: ByteOrder,
        _manifest: &str,
    ) -> Result<AnyMessage, SerializationError> {
        require(buffer, 1)?;
        Self::value(buffer.get_u8())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serialization::primitive::tests::{config, round_trip};

    // PrimitivesSerializationSpec.scala:110-124
    #[test]
    fn booleans_are_one_byte() {
        let serializer = BooleanSerializer::new(&config()).unwrap();
        assert_eq!(serializer.identifier(), 35);
        assert_eq!(round_trip(&serializer, false)[..], [0]);
        assert_eq!(round_trip(&serializer, true)[..], [1]);
    }

    // PrimitiveSerializers.scala:179-213
    #[test]
    fn nothing_else_is_accepted() {
        let serializer = BooleanSerializer::new(&config()).unwrap();
        let byte = serializer.from_binary(Bytes::from_static(&[0xff]), None);
        assert_eq!(
            byte.unwrap_err(),
            SerializationError::illegal_argument("Non boolean flag byte: -1")
        );
        let buffered = serializer.from_buffer(&mut &[2_u8][..], ByteOrder::BigEndian, "");
        assert_eq!(buffered.unwrap_err().message(), "Non boolean flag byte: 2");
        let empty = serializer.from_binary(Bytes::new(), None).unwrap_err();
        assert_eq!(empty.message(), "Index 0 out of bounds for length 0");
        let shown: [(&dyn Any, &str); 3] = [
            (&String::from("hello"), "hello"),
            (&7_i32, "7"),
            (&7_i64, "7"),
        ];
        for (message, text) in shown {
            let error = serializer.to_binary(message).unwrap_err();
            assert_eq!(error.message(), format!("Non boolean flag: {text}"));
        }
    }
}
