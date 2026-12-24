//! A moment of a game as bytes: the writer, the reader, and [`Bytes`], the form a value
//! takes. Little-endian; a length is a `u64`; a float is its bits, so it comes back to
//! the bit. What is read may have come from another machine, so the reader trusts none
//! of it: every length is held against the bytes that are left before anything is made
//! of that size, nesting is bounded, and any input gives a value or a [`BytesError`],
//! never a panic.

use std::collections::BTreeMap;

use crate::{Data, DataKey, Entity, Event, EventId, Value};

/// How deep values may nest (a script's `state` of tables in tables): deeper is refused,
/// so no input can run the reader out of stack.
pub const MOST_DEPTH: u32 = 64;

/// Why bytes could not be read: what was being read and what was wrong, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BytesError(pub String);

impl std::fmt::Display for BytesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where bytes are written.
#[derive(Default)]
pub struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    /// An empty writer.
    pub fn new() -> Self {
        Self::default()
    }

    /// What was written.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// How many bytes were written.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Whether nothing was written.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Bytes as they are, with no length before them.
    pub fn raw(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// A count or a length.
    pub fn len_of(&mut self, n: usize) {
        self.raw(&(n as u64).to_le_bytes());
    }

    /// Any value with a byte form.
    pub fn put<T: Bytes>(&mut self, value: &T) {
        value.put(self);
    }
}

/// Bytes read from the front, every read checked against what is left.
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    depth: u32,
}

impl<'a> Reader<'a> {
    /// A reader of `bytes`, from their first.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0, depth: 0 }
    }

    /// How many bytes are left.
    pub fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    /// The next `n` bytes, as they are.
    pub fn raw(&mut self, n: usize) -> Result<&'a [u8], BytesError> {
        if n > self.left() {
            return Err(BytesError(format!("{n} bytes are wanted and {} are left", self.left())));
        }
        let taken = &self.bytes[self.at..self.at + n];
        self.at += n;
        Ok(taken)
    }

    /// A count of things each at least `least` bytes long, held to what is left: no
    /// count read can ask for more than the bytes there are.
    pub fn count(&mut self, least: usize) -> Result<usize, BytesError> {
        let n = u64::take(self)?;
        let most = self.left() / least.max(1);
        match usize::try_from(n) {
            Ok(n) if n <= most => Ok(n),
            _ => Err(BytesError(format!(
                "a count of {n} is more than the {} bytes left could hold",
                self.left()
            ))),
        }
    }

    /// Any value with a byte form.
    pub fn take<T: Bytes>(&mut self) -> Result<T, BytesError> {
        T::take(self)
    }

    /// Fails unless every byte was read.
    pub fn done(&self) -> Result<(), BytesError> {
        match self.left() {
            0 => Ok(()),
            n => Err(BytesError(format!("{n} bytes are left over"))),
        }
    }

    /// Reads a value one level deeper, refused past [`MOST_DEPTH`].
    pub fn deeper<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, BytesError>,
    ) -> Result<T, BytesError> {
        if self.depth >= MOST_DEPTH {
            return Err(BytesError(format!("values nest more than {MOST_DEPTH} deep")));
        }
        self.depth += 1;
        let read = read(self);
        self.depth -= 1;
        read
    }
}

/// A value's byte form: written by [`Bytes::put`], read back the same by [`Bytes::take`].
pub trait Bytes: Sized {
    /// Writes the value.
    fn put(&self, w: &mut Writer);
    /// Reads a value, or says why the bytes are not one.
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError>;
}

macro_rules! numbers {
    ($($t:ty),*) => {$(
        impl Bytes for $t {
            fn put(&self, w: &mut Writer) {
                w.raw(&self.to_le_bytes());
            }
            fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
                let bytes = r.raw(size_of::<$t>())?;
                Ok(<$t>::from_le_bytes(bytes.try_into().expect("as many bytes as asked")))
            }
        }
    )*};
}
numbers!(u8, u16, u32, u64, i32, i64);

impl Bytes for f32 {
    fn put(&self, w: &mut Writer) {
        self.to_bits().put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(f32::from_bits(u32::take(r)?))
    }
}

impl Bytes for f64 {
    fn put(&self, w: &mut Writer) {
        self.to_bits().put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(f64::from_bits(u64::take(r)?))
    }
}

impl Bytes for usize {
    fn put(&self, w: &mut Writer) {
        (*self as u64).put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        let n = u64::take(r)?;
        usize::try_from(n).map_err(|_| BytesError(format!("{n} is too large a number here")))
    }
}

impl Bytes for bool {
    fn put(&self, w: &mut Writer) {
        u8::from(*self).put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        match u8::take(r)? {
            0 => Ok(false),
            1 => Ok(true),
            n => Err(BytesError(format!("{n} is not true or false"))),
        }
    }
}

impl Bytes for String {
    fn put(&self, w: &mut Writer) {
        w.len_of(self.len());
        w.raw(self.as_bytes());
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        let n = r.count(1)?;
        let bytes = r.raw(n)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| BytesError("a text is not UTF-8".to_owned()))
    }
}

impl<T: Bytes> Bytes for Vec<T> {
    fn put(&self, w: &mut Writer) {
        w.len_of(self.len());
        for one in self {
            one.put(w);
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        // Every value takes a byte or more, so the count is held to the bytes left.
        let n = r.count(1)?;
        let mut all = Vec::with_capacity(n);
        for _ in 0..n {
            all.push(T::take(r)?);
        }
        Ok(all)
    }
}

impl<T: Bytes> Bytes for Option<T> {
    fn put(&self, w: &mut Writer) {
        match self {
            None => 0_u8.put(w),
            Some(value) => {
                1_u8.put(w);
                value.put(w);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        match bool::take(r)? {
            false => Ok(None),
            true => Ok(Some(T::take(r)?)),
        }
    }
}

impl<T: Bytes> Bytes for Box<T> {
    fn put(&self, w: &mut Writer) {
        (**self).put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(Box::new(T::take(r)?))
    }
}

impl<T: Bytes> Bytes for std::sync::Arc<T> {
    fn put(&self, w: &mut Writer) {
        (**self).put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(std::sync::Arc::new(T::take(r)?))
    }
}

impl<A: Bytes, B: Bytes> Bytes for (A, B) {
    fn put(&self, w: &mut Writer) {
        self.0.put(w);
        self.1.put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok((A::take(r)?, B::take(r)?))
    }
}

impl<A: Bytes, B: Bytes, C: Bytes> Bytes for (A, B, C) {
    fn put(&self, w: &mut Writer) {
        self.0.put(w);
        self.1.put(w);
        self.2.put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok((A::take(r)?, B::take(r)?, C::take(r)?))
    }
}

impl<T: Bytes + Copy + Default, const N: usize> Bytes for [T; N] {
    fn put(&self, w: &mut Writer) {
        for one in self {
            one.put(w);
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        let mut all = [T::default(); N];
        for one in &mut all {
            *one = T::take(r)?;
        }
        Ok(all)
    }
}

impl<K: Bytes + Ord, V: Bytes> Bytes for BTreeMap<K, V> {
    fn put(&self, w: &mut Writer) {
        w.len_of(self.len());
        for (key, value) in self {
            key.put(w);
            value.put(w);
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        let n = r.count(2)?;
        let mut all = BTreeMap::new();
        for _ in 0..n {
            let key = K::take(r)?;
            let value = V::take(r)?;
            if all.insert(key, value).is_some() {
                return Err(BytesError("a key comes twice".to_owned()));
            }
        }
        Ok(all)
    }
}

impl Bytes for Entity {
    fn put(&self, w: &mut Writer) {
        self.index().put(w);
        self.generation().put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(Entity::of(u32::take(r)?, u32::take(r)?))
    }
}

impl Bytes for Value {
    fn put(&self, w: &mut Writer) {
        match self {
            Value::F32(x) => {
                0_u8.put(w);
                x.put(w);
            }
            Value::I32(x) => {
                1_u8.put(w);
                x.put(w);
            }
            Value::F64(x) => {
                4_u8.put(w);
                x.put(w);
            }
            Value::U32(x) => {
                5_u8.put(w);
                x.put(w);
            }
            Value::Bool(x) => {
                2_u8.put(w);
                x.put(w);
            }
            Value::Str(x) => {
                3_u8.put(w);
                x.put(w);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(match u8::take(r)? {
            0 => Value::F32(r.take()?),
            1 => Value::I32(r.take()?),
            2 => Value::Bool(r.take()?),
            3 => Value::Str(r.take()?),
            4 => Value::F64(r.take()?),
            5 => Value::U32(r.take()?),
            n => return Err(BytesError(format!("{n} is no kind of value"))),
        })
    }
}

impl Bytes for Event {
    fn put(&self, w: &mut Writer) {
        self.id.0.put(w);
        self.entity.put(w);
        self.value.put(w);
        self.other.put(w);
        self.page.put(w);
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(Event {
            id: EventId(r.take()?),
            entity: r.take()?,
            value: r.take()?,
            other: r.take()?,
            page: r.take()?,
        })
    }
}

impl Bytes for DataKey {
    fn put(&self, w: &mut Writer) {
        match self {
            DataKey::Number(x) => {
                0_u8.put(w);
                x.put(w);
            }
            DataKey::Text(x) => {
                1_u8.put(w);
                w.len_of(x.len());
                w.raw(x.as_bytes());
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(match u8::take(r)? {
            0 => match f64::take(r)? {
                x if x.is_nan() => return Err(BytesError("a key is not a number".to_owned())),
                x => DataKey::Number(x),
            },
            1 => DataKey::Text(r.take::<String>()?.into()),
            n => return Err(BytesError(format!("{n} is no kind of key"))),
        })
    }
}

impl Bytes for Data {
    fn put(&self, w: &mut Writer) {
        match self {
            Data::Bool(x) => {
                0_u8.put(w);
                x.put(w);
            }
            Data::Number(x) => {
                1_u8.put(w);
                x.put(w);
            }
            Data::Text(x) => {
                2_u8.put(w);
                x.put(w);
            }
            // The text written of them, to the byte: read back, it is that text.
            Data::Numbers(_) => {
                2_u8.put(w);
                self.text().unwrap_or_default().into_owned().put(w);
            }
            Data::Table(pairs) => {
                3_u8.put(w);
                pairs.put(w);
            }
        }
    }
    fn take(r: &mut Reader<'_>) -> Result<Self, BytesError> {
        Ok(match u8::take(r)? {
            0 => Data::Bool(r.take()?),
            1 => Data::Number(r.take()?),
            2 => Data::Text(r.take()?),
            3 => {
                let pairs: Vec<(DataKey, Data)> = r.deeper(Reader::take)?;
                // Kept in key order, each key once, as a table is.
                let ordered =
                    pairs.windows(2).all(|two| two[0].0.order(&two[1].0) == std::cmp::Ordering::Less);
                if !ordered {
                    return Err(BytesError("a table's keys are not each once, in order".to_owned()));
                }
                Data::Table(pairs.into())
            }
            n => return Err(BytesError(format!("{n} is no kind of value"))),
        })
    }
}

/// Writes and reads a struct field by field, in the order named:
/// `bytes_struct!(Pose { x, y, angle })`. Its fields must be visible where it is used.
#[macro_export]
macro_rules! bytes_struct {
    ($name:ident { $($field:ident),* $(,)? }) => {
        impl $crate::bytes::Bytes for $name {
            fn put(&self, w: &mut $crate::bytes::Writer) {
                $( $crate::bytes::Bytes::put(&self.$field, w); )*
            }
            fn take(r: &mut $crate::bytes::Reader<'_>) -> Result<Self, $crate::bytes::BytesError> {
                Ok($name { $( $field: $crate::bytes::Bytes::take(r)?, )* })
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_come_back_to_the_bit_and_no_bytes_make_a_panic_or_a_huge_allocation() {
        let state = Data::table(vec![
            (DataKey::Number(1.0), Data::Number(f64::from_bits(0x7ff8_0000_0000_0001))),
            (DataKey::Text("a".into()), Data::table(vec![(DataKey::Text("b".into()), Data::Bool(true))])),
        ]);
        let mut w = Writer::new();
        w.put(&state);
        w.put(&vec![Some(Entity::of(3, 9)), None]);
        let bytes = w.into_bytes();
        let mut r = Reader::new(&bytes);
        let back: Data = r.take().unwrap();
        assert_eq!(format!("{back:?}"), format!("{state:?}"));
        let entities: Vec<Option<Entity>> = r.take().unwrap();
        assert_eq!(entities, [Some(Entity::of(3, 9)), None]);
        r.done().unwrap();
        // A count of 2^60 asks for nothing: it is refused before anything is made.
        let huge = [u64::MAX.to_le_bytes(), 0_u64.to_le_bytes()].concat();
        assert!(Reader::new(&huge).take::<Vec<u64>>().is_err());
        // Every cut of the bytes is refused.
        for cut in 0..bytes.len() {
            let mut r = Reader::new(&bytes[..cut]);
            let read = r.take::<Data>().and_then(|_| r.take::<Vec<Option<Entity>>>()).and_then(|_| r.done());
            assert!(read.is_err(), "cut at {cut}");
        }
        // Tables nested past the bound are refused, not followed.
        let mut deep = Writer::new();
        for _ in 0..1000 {
            deep.put(&3_u8);
            deep.len_of(1);
            deep.put(&DataKey::Text("k".into()));
        }
        deep.put(&Data::Bool(true));
        assert!(Reader::new(&deep.into_bytes()).take::<Data>().is_err());
    }
}
