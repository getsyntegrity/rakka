// Derived from Apache Pekko 2.0.0 actor/src/main/scala/org/apache/pekko/util/ByteString.scala (Apache-2.0).
//! `ByteStringBuilder` (AC-UTIL-006.3): a mutable, unsynchronised accumulator of bytes. Primitives are
//! written in the byte order asked for; `result()` copies what has been written so far and does not
//! invalidate the builder.
//!
//! Pekko's `putLongPart` with a negative `n` adds `n` to the builder's lengths. It takes back the bytes written one by one,
//! as primitives or with `put_bytes` since the last segment (`result`, `append` and `add_all` make one); beyond them the
//! builder is corrupted. Its failures are those of the JVM, thrown as a [`Throwable`] panic; some differ from Pekko's
//! (AC-UTIL-006.3 is `partial`).

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{ByteString, ByteStringError};
use crate::actor::fault::{Throwable, throw};
use crate::util::swar::ByteOrder;

/// What Pekko's builder has moved out of its temporary array: how many bytes, in how many segments. `result` moves them
/// there too, so they change behind a shared reference.
#[derive(Debug, Default)]
struct Segments {
    bytes: AtomicUsize,
    count: AtomicUsize,
}

impl Clone for Segments {
    fn clone(&self) -> Self {
        Segments {
            bytes: AtomicUsize::new(self.bytes.load(Ordering::Relaxed)),
            count: AtomicUsize::new(self.count.load(Ordering::Relaxed)),
        }
    }
}

impl Segments {
    fn add(&self, total: usize) {
        self.bytes.store(total, Ordering::Relaxed);
        self.count.fetch_add(1, Ordering::Relaxed);
    }
}

/// Builds a [`ByteString`] by appending bytes, primitives, arrays and other byte strings.
#[derive(Clone, Debug, Default)]
pub struct ByteStringBuilder {
    buffer: Vec<u8>,
    segments: Segments,
    /// How far a negative `put_long_part` took the temporary length below zero; 0 for a sound builder.
    below: usize,
}

macro_rules! put_primitives {
    ($($whole:ident, $range:ident, $put:ident, $ty:ty;)*) => {$(
        /// `put<Primitive>s(array, order)`.
        pub fn $whole(&mut self, values: &[$ty], order: ByteOrder) {
            for &value in values {
                self.$put(value, order);
            }
        }

        /// `put<Primitive>s(array, start, len, order)`: reading outside `values` fails like the JVM array access.
        pub fn $range(
            &mut self,
            values: &[$ty],
            start: i32,
            len: i32,
            order: ByteOrder,
        ) -> Result<(), ByteStringError> {
            for index in i64::from(start)..i64::from(start) + i64::from(len) {
                let value = usize::try_from(index)
                    .ok()
                    .and_then(|i| values.get(i).copied())
                    .ok_or_else(|| {
                        ByteStringError::ArrayIndexOutOfBounds(format!(
                            "Index {index} out of bounds for length {}",
                            values.len()
                        ))
                    })?;
                self.$put(value, order);
            }
            Ok(())
        }
    )*};
}

impl ByteStringBuilder {
    /// `new ByteStringBuilder`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `putByte(x)` / `+=` / `addOne`.
    pub fn put_byte(&mut self, value: u8) {
        self.temporary().push(value);
    }

    /// Where bytes are written. A corrupted builder writes before the start of Pekko's array.
    fn temporary(&mut self) -> &mut Vec<u8> {
        if self.below > 0 {
            let message = format!("Index -{} out of bounds", self.below);
            let class = "java.lang.ArrayIndexOutOfBoundsException";
            throw(Throwable::new(class, Some(&message)));
        }
        &mut self.buffer
    }

    /// `clearTemp`: what was written becomes a segment.
    fn hand_over(&self) {
        if self.buffer.len() > self.segments.bytes.load(Ordering::Relaxed) {
            self.segments.add(self.buffer.len());
        }
    }

    /// `_length`, negative or short of the bytes held in a corrupted builder.
    fn signed_length(&self) -> i64 {
        self.buffer.len() as i64 - self.below as i64
    }

    /// `addOne(elem)`.
    pub fn add_one(&mut self, value: u8) {
        self.put_byte(value);
    }

    fn put_ordered<const N: usize>(&mut self, big_endian: [u8; N], order: ByteOrder) {
        match order {
            ByteOrder::BigEndian => self.temporary().extend_from_slice(&big_endian),
            ByteOrder::LittleEndian => self.temporary().extend(big_endian.iter().rev()),
        }
    }

    /// `putShort(x, order)`: the low 16 bits of `value`.
    pub fn put_short(&mut self, value: i32, order: ByteOrder) {
        self.put_ordered((value as i16).to_be_bytes(), order);
    }

    /// `putInt(x, order)`.
    pub fn put_int(&mut self, value: i32, order: ByteOrder) {
        self.put_ordered(value.to_be_bytes(), order);
    }

    /// `putLong(x, order)`.
    pub fn put_long(&mut self, value: i64, order: ByteOrder) {
        self.put_ordered(value.to_be_bytes(), order);
    }

    /// `putLongPart(x, n, order)`: the `n` low bytes of `value`, most significant first for big endian.
    /// Pekko does not validate `n`: shifts wrap modulo 64 like the JVM's, and a negative `n` takes `-n` bytes back (see
    /// the module documentation).
    pub fn put_long_part(&mut self, value: i64, n: i32, order: ByteOrder) {
        if n < 0 {
            return self.take_back(n.unsigned_abs() as usize);
        }
        let bits = value as u64;
        for i in 0..n {
            let shift = match order {
                ByteOrder::BigEndian => n.wrapping_sub(1).wrapping_sub(i).wrapping_mul(8),
                ByteOrder::LittleEndian => i.wrapping_mul(8),
            };
            self.temporary().push(bits.wrapping_shr(shift as u32) as u8);
        }
    }

    fn take_back(&mut self, count: usize) {
        let held = self.buffer.len() - self.segments.bytes.load(Ordering::Relaxed);
        let removed = count.min(held);
        self.buffer.truncate(self.buffer.len() - removed);
        self.below += count - removed;
    }

    /// `putFloat(x, order)`: the raw bits.
    pub fn put_float(&mut self, value: f32, order: ByteOrder) {
        self.put_int(value.to_bits() as i32, order);
    }

    /// `putDouble(x, order)`: the raw bits.
    pub fn put_double(&mut self, value: f64, order: ByteOrder) {
        self.put_long(value.to_bits() as i64, order);
    }

    /// `putBytes(array)`.
    pub fn put_bytes(&mut self, bytes: &[u8]) {
        self.temporary().extend_from_slice(bytes);
    }

    /// `putBytes(array, start, len)`: a range outside `bytes` fails (and writes nothing).
    pub fn put_bytes_range(
        &mut self,
        bytes: &[u8],
        start: i32,
        len: i32,
    ) -> Result<(), ByteStringError> {
        let range = usize::try_from(start).ok().and_then(|from| {
            let count = usize::try_from(len).ok()?;
            bytes.get(from..from.checked_add(count)?)
        });
        let slice = range.ok_or_else(|| {
            ByteStringError::ArrayIndexOutOfBounds(format!(
                "arraycopy: range [{start}, {start} + {len}) out of bounds for byte[{}]",
                bytes.len()
            ))
        })?;
        self.temporary().extend_from_slice(slice);
        Ok(())
    }

    put_primitives! {
        put_shorts, put_shorts_range, put_short_value, i16;
        put_ints, put_ints_range, put_int, i32;
        put_longs, put_longs_range, put_long, i64;
        put_floats, put_floats_range, put_float, f32;
        put_doubles, put_doubles_range, put_double, f64;
    }

    fn put_short_value(&mut self, value: i16, order: ByteOrder) {
        self.put_short(i32::from(value), order);
    }

    /// `append(bs)` / `++=` of a byte string.
    pub fn append(&mut self, bytes: &ByteString) {
        self.add_segment(bytes.as_slice());
    }

    /// Bytes that Pekko keeps as a segment of their own, apart from its temporary array.
    fn add_segment(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        self.hand_over();
        self.buffer.extend_from_slice(bytes);
        self.segments.add(self.buffer.len());
    }

    /// `++=` / `addAll` of any bytes, as Pekko adds an array-backed sequence: they make a segment.
    pub fn add_all(&mut self, bytes: impl IntoIterator<Item = u8>) {
        let bytes: Vec<u8> = bytes.into_iter().collect();
        self.add_segment(&bytes);
    }

    /// `length`. Pekko answers a negative number for some corrupted builders; this answers 0 for them.
    #[must_use]
    pub fn len(&self) -> usize {
        usize::try_from(self.signed_length()).unwrap_or(0)
    }

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.signed_length() == 0
    }

    /// `nonEmpty`: a corrupted builder of negative length is neither empty nor non-empty.
    #[must_use]
    pub fn non_empty(&self) -> bool {
        self.signed_length() > 0
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// `sizeHint(len)`: reserves room; a size that is not positive is ignored.
    pub fn size_hint(&mut self, len: i32) {
        self.buffer
            .reserve(usize::try_from(len).unwrap_or_default());
    }

    /// `result()`: what has been written so far. The builder stays usable.
    ///
    /// # Panics
    ///
    /// With the `AssertionError` Pekko throws, as a [`Throwable`], for a builder corrupted by a negative
    /// `put_long_part` that holds no segment or two.
    #[must_use]
    pub fn result(&self) -> ByteString {
        let length = self.signed_length();
        if length == 0 {
            return ByteString::empty();
        }
        self.hand_over();
        if self.below == 0 {
            return ByteString::from_array(&self.buffer);
        }
        let mismatch = match self.segments.count.load(Ordering::Relaxed) {
            0 => format!("empty ByteStrings length must be 0, was {length}"),
            1 => return ByteString::from_array(&self.buffer),
            2 => format!(
                "ByteString2 length {} did not match {length}",
                self.buffer.len()
            ),
            _ => return ByteString::from_array(&self.buffer[..self.len()]),
        };
        let message = format!("assertion failed: {mismatch}");
        throw(Throwable::new("java.lang.AssertionError", Some(&message)))
    }

    /// `asOutputStream.write(b)`: appends the low eight bits of `value`.
    pub fn write_int(&mut self, value: i32) {
        self.put_byte(value as u8);
    }
}

impl io::Write for ByteStringBuilder {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.put_bytes(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
