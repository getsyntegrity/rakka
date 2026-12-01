// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/serialization/PrimitiveSerializers.scala (Apache-2.0).
//! `LongSerializer` (18), `IntSerializer` (19), `StringSerializer` (20) and `ByteStringSerializer` (21).

use std::any::Any;
use std::sync::Arc;

use bytes::{Buf, BufMut, Bytes};

use super::builtin::put_whole;
use super::{
    ByteBufferSerializer, ByteOrder, SerializationError, Serializer, identifier_from_config,
};
use crate::actor::props::AnyMessage;
use crate::config::Config;
use crate::util::byte_string::{ByteString, Charset};

/// The five serializers differ in their class, their value and their codec.
macro_rules! primitive_serializer {
    ($(#[$doc:meta])* $name:ident, $alias:literal, $value:ty, $class:literal) => {
        $(#[$doc])*
        pub struct $name {
            identifier: i32,
        }

        impl $name {
            /// The identifier comes from `serialization-identifiers`.
            pub fn new(config: &Config) -> Result<Self, SerializationError> {
                let identifier = identifier_from_config(config, $alias)?;
                Ok(Self { identifier })
            }
        }

        impl Serializer for $name {
            fn identifier(&self) -> i32 {
                self.identifier
            }
            fn include_manifest(&self) -> bool {
                false
            }
            fn to_binary(&self, message: &dyn Any) -> Result<Bytes, SerializationError> {
                Codec::encode(cast::<$value>(message)?)
            }
            fn from_binary(
                &self,
                bytes: Bytes,
                _manifest: Option<&str>,
            ) -> Result<AnyMessage, SerializationError> {
                Ok(Arc::new(<$value as Codec>::decode(bytes)?))
            }
            fn class_name(&self) -> &str {
                $class
            }
            fn as_byte_buffer(&self) -> Option<&dyn ByteBufferSerializer> {
                Some(self)
            }
        }

        impl ByteBufferSerializer for $name {
            fn to_buffer(
                &self,
                message: &dyn Any,
                buffer: &mut dyn BufMut,
                order: ByteOrder,
            ) -> Result<(), SerializationError> {
                cast::<$value>(message)?.put(buffer, order)
            }
            fn from_buffer(
                &self,
                buffer: &mut dyn Buf,
                order: ByteOrder,
                _manifest: &str,
            ) -> Result<AnyMessage, SerializationError> {
                Ok(Arc::new(<$value as Codec>::take(buffer, order)?))
            }
        }
    };
}

primitive_serializer!(
    /// `LongSerializer`: `i64` as eight bytes.
    LongSerializer,
    "primitive-long",
    i64,
    "org.apache.pekko.serialization.LongSerializer"
);
primitive_serializer!(
    /// `IntSerializer`: `i32` as four bytes.
    IntSerializer,
    "primitive-int",
    i32,
    "org.apache.pekko.serialization.IntSerializer"
);
primitive_serializer!(
    /// `StringSerializer`: `String` as UTF-8.
    StringSerializer,
    "primitive-string",
    String,
    "org.apache.pekko.serialization.StringSerializer"
);
primitive_serializer!(
    /// `ByteStringSerializer`: [`ByteString`] as its bytes.
    ByteStringSerializer,
    "primitive-bytestring",
    ByteString,
    "org.apache.pekko.serialization.ByteStringSerializer"
);

/// `Long.unbox` and friends: the message as `T`.
fn cast<T: Any>(message: &dyn Any) -> Result<&T, SerializationError> {
    message.downcast_ref::<T>().ok_or_else(|| {
        SerializationError::new(
            "java.lang.ClassCastException",
            format!("the message is not a {}", std::any::type_name::<T>()),
        )
    })
}

pub(super) fn out_of_bounds(index: usize, length: usize) -> SerializationError {
    SerializationError::new(
        "java.lang.ArrayIndexOutOfBoundsException",
        format!("Index {index} out of bounds for length {length}"),
    )
}

pub(super) fn require(buffer: &dyn Buf, length: usize) -> Result<(), SerializationError> {
    if buffer.remaining() < length {
        return Err(SerializationError::new(
            "java.nio.BufferUnderflowException",
            "",
        ));
    }
    Ok(())
}

/// The array and the buffer form of a primitive value.
trait Codec: Sized {
    fn encode(&self) -> Result<Bytes, SerializationError>;
    fn decode(bytes: Bytes) -> Result<Self, SerializationError>;
    fn put(&self, buffer: &mut dyn BufMut, order: ByteOrder) -> Result<(), SerializationError>;
    fn take(buffer: &mut dyn Buf, order: ByteOrder) -> Result<Self, SerializationError>;
}

/// The integers: little-endian in an array, the buffer's order in a buffer.
macro_rules! integer_codec {
    ($value:ty) => {
        impl Codec for $value {
            fn encode(&self) -> Result<Bytes, SerializationError> {
                Ok(Bytes::copy_from_slice(&self.to_le_bytes()))
            }
            fn decode(bytes: Bytes) -> Result<Self, SerializationError> {
                // The highest index is read first, so it is the one reported; extra bytes are ignored.
                let array = bytes
                    .first_chunk()
                    .ok_or_else(|| out_of_bounds(size_of::<$value>() - 1, bytes.len()))?;
                Ok(<$value>::from_le_bytes(*array))
            }
            fn put(
                &self,
                buffer: &mut dyn BufMut,
                order: ByteOrder,
            ) -> Result<(), SerializationError> {
                match order {
                    ByteOrder::BigEndian => put_whole(buffer, &self.to_be_bytes()),
                    ByteOrder::LittleEndian => put_whole(buffer, &self.to_le_bytes()),
                }
            }
            fn take(buffer: &mut dyn Buf, order: ByteOrder) -> Result<Self, SerializationError> {
                require(buffer, size_of::<$value>())?;
                let mut array = [0; size_of::<$value>()];
                buffer.copy_to_slice(&mut array);
                Ok(match order {
                    ByteOrder::BigEndian => <$value>::from_be_bytes(array),
                    ByteOrder::LittleEndian => <$value>::from_le_bytes(array),
                })
            }
        }
    };
}

integer_codec!(i64);
integer_codec!(i32);

impl Codec for String {
    fn encode(&self) -> Result<Bytes, SerializationError> {
        Ok(Bytes::copy_from_slice(self.as_bytes()))
    }
    fn decode(bytes: Bytes) -> Result<Self, SerializationError> {
        // `new String(bytes, UTF_8)`: an encoded surrogate is one U+FFFD.
        Ok(Charset::Utf8.decode(&bytes))
    }
    fn put(&self, buffer: &mut dyn BufMut, _order: ByteOrder) -> Result<(), SerializationError> {
        put_whole(buffer, self.as_bytes())
    }
    fn take(buffer: &mut dyn Buf, _order: ByteOrder) -> Result<Self, SerializationError> {
        Self::decode(buffer.copy_to_bytes(buffer.remaining()))
    }
}

impl Codec for ByteString {
    fn encode(&self) -> Result<Bytes, SerializationError> {
        Ok(self.to_bytes())
    }
    fn decode(bytes: Bytes) -> Result<Self, SerializationError> {
        Ok(ByteString::from_bytes(bytes))
    }
    fn put(&self, buffer: &mut dyn BufMut, _order: ByteOrder) -> Result<(), SerializationError> {
        // `copyToBuffer` writes what fits before the overflow is reported.
        let fitting = self.as_slice().len().min(buffer.remaining_mut());
        buffer.put_slice(&self.as_slice()[..fitting]);
        put_whole(buffer, &self.as_slice()[fitting..])
    }
    fn take(buffer: &mut dyn Buf, _order: ByteOrder) -> Result<Self, SerializationError> {
        Ok(ByteString::from_buf(
            &mut buffer.copy_to_bytes(buffer.remaining()),
        ))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::serialization) fn config() -> Config {
        Config::default_reference()
    }

    pub(in crate::serialization) fn round_trip<T: Any + Clone + PartialEq + std::fmt::Debug>(
        serializer: &dyn Serializer,
        value: T,
    ) -> Bytes {
        assert!(!serializer.include_manifest());
        let bytes = serializer.to_binary(&value).unwrap();
        let read = serializer.from_binary(bytes.clone(), None).unwrap();
        assert_eq!(read.downcast_ref::<T>(), Some(&value));
        let buffered = serializer.as_byte_buffer().unwrap();
        let mut written = Vec::new();
        buffered
            .to_buffer(&value, &mut written, ByteOrder::LittleEndian)
            .unwrap();
        assert_eq!(written, bytes);
        let mut reader = &written[..];
        let read = buffered
            .from_buffer(&mut reader, ByteOrder::LittleEndian, "")
            .unwrap();
        assert_eq!(read.downcast_ref::<T>(), Some(&value));
        assert!(reader.is_empty());
        bytes
    }

    // PrimitivesSerializationSpec.scala:64-79
    #[test]
    fn longs_are_eight_little_endian_bytes() {
        let serializer = LongSerializer::new(&config()).unwrap();
        assert_eq!(serializer.identifier(), 18);
        for value in [0, 1, -1, i64::MIN, i64::MIN + 1, i64::MAX, i64::MAX - 1] {
            round_trip(&serializer, value);
        }
        assert_eq!(
            round_trip(&serializer, 258_i64)[..],
            [2, 1, 0, 0, 0, 0, 0, 0]
        );
        let mut big_endian = Vec::new();
        serializer
            .to_buffer(&258_i64, &mut big_endian, ByteOrder::BigEndian)
            .unwrap();
        assert_eq!(big_endian, [0, 0, 0, 0, 0, 0, 1, 2]);
        let read = serializer
            .from_buffer(&mut &big_endian[..], ByteOrder::BigEndian, "")
            .unwrap();
        assert_eq!(read.downcast_ref(), Some(&258_i64));
    }

    // PrimitivesSerializationSpec.scala:88-102
    #[test]
    fn ints_are_four_little_endian_bytes() {
        let serializer = IntSerializer::new(&config()).unwrap();
        assert_eq!(serializer.identifier(), 19);
        for value in [0, 1, -1, i32::MIN, i32::MIN + 1, i32::MAX, i32::MAX - 1] {
            round_trip(&serializer, value);
        }
        assert_eq!(round_trip(&serializer, 258_i32)[..], [2, 1, 0, 0]);
        let mut big_endian = Vec::new();
        serializer
            .to_buffer(&258_i32, &mut big_endian, ByteOrder::BigEndian)
            .unwrap();
        assert_eq!(big_endian, [0, 0, 1, 2]);
        let read = serializer
            .from_buffer(&mut &big_endian[..], ByteOrder::BigEndian, "")
            .unwrap();
        assert_eq!(read.downcast_ref(), Some(&258_i32));
    }

    // PrimitiveSerializers.scala:54-63: the highest index is read first.
    #[test]
    fn short_input_fails_like_the_array_and_the_buffer() {
        let long = LongSerializer::new(&config()).unwrap();
        let error = long.from_binary(Bytes::from_static(&[1, 2, 3]), None);
        let error = error.unwrap_err();
        assert_eq!(
            error.java_class(),
            "java.lang.ArrayIndexOutOfBoundsException"
        );
        assert_eq!(error.message(), "Index 7 out of bounds for length 3");
        let longer = long.from_binary(Bytes::from_static(&[1, 0, 0, 0, 0, 0, 0, 0, 9]), None);
        assert_eq!(longer.unwrap().downcast_ref(), Some(&1_i64));
        let underflow = long.from_buffer(&mut &[1_u8][..], ByteOrder::BigEndian, "");
        assert_eq!(
            underflow.unwrap_err().java_class(),
            "java.nio.BufferUnderflowException"
        );
        let overflow = long.to_buffer(&1_i64, &mut &mut [0_u8; 4][..], ByteOrder::BigEndian);
        assert_eq!(
            overflow.unwrap_err().java_class(),
            "java.nio.BufferOverflowException"
        );
        let wrong = long.to_binary(&String::new()).unwrap_err();
        assert_eq!(wrong.java_class(), "java.lang.ClassCastException");
    }

    // PrimitivesSerializationSpec.scala:132-148
    #[test]
    fn strings_are_utf_8_and_malformed_input_is_replaced() {
        let serializer = StringSerializer::new(&config()).unwrap();
        assert_eq!(serializer.identifier(), 20);
        for text in ["", "hello", "árvíztűrőütvefúrógép"] {
            assert_eq!(round_trip(&serializer, text.to_owned()), text.as_bytes());
        }
        let read = serializer.from_binary(Bytes::from_static(&[b'a', 0xff]), None);
        let read = read.unwrap();
        assert_eq!(read.downcast_ref::<String>().unwrap(), "a\u{fffd}");
        // Oracle case UTF8-eda080: an encoded surrogate is one replacement character.
        let surrogate = serializer.from_binary(Bytes::from_static(&[0xed, 0xa0, 0x80]), None);
        assert_eq!(
            surrogate.unwrap().downcast_ref(),
            Some(&"\u{fffd}".to_owned())
        );
        assert!(serializer.to_binary(&1_i32).is_err());
    }

    // PrimitivesSerializationSpec.scala:157-178; PrimitiveSerializers.scala:141-145
    #[test]
    fn byte_strings_are_their_bytes_and_overflow_after_a_partial_copy() {
        let serializer = ByteStringSerializer::new(&config()).unwrap();
        assert_eq!(serializer.identifier(), 21);
        let long = ByteString::from_array(&[7; 2000]);
        let joined = ByteString::from_string("hello ").concat(&ByteString::from_string("world"));
        for value in [ByteString::empty(), joined, long] {
            assert_eq!(round_trip(&serializer, value.clone()), value.as_slice());
        }
        let mut room = [0_u8; 2];
        let message = ByteString::from_string("abc");
        let overflow = serializer.to_buffer(&message, &mut &mut room[..], ByteOrder::BigEndian);
        assert_eq!(
            overflow.unwrap_err().java_class(),
            "java.nio.BufferOverflowException"
        );
        assert_eq!(&room, b"ab");
        assert!(serializer.to_binary(&1_i32).is_err());
    }
}
