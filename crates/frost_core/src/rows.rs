//! A column's rows as a system sees them: [`Rows`] to read and [`RowsMut`] to write.
//!
//! A system asks the world for a column and is handed one of these, never the storage
//! itself, so that where the world keeps a column is the world's to change
//! (docs/design/world-arena.md). A row is read and written by value: `at`, `set`,
//! `iter`. Row `i` of every column of one component is the same entity's.

/// A number a column holds: `f32`, `f64`, `i32`, `u32` or `bool`. A row of it is its
/// bytes, least first (a `bool` one byte, 0 or 1), wherever the world keeps them.
pub trait Row: Copy + sealed::Sealed {
    /// A row's bytes.
    #[doc(hidden)]
    type Bytes: Copy + std::fmt::Debug + 'static;
    #[doc(hidden)]
    fn read(bytes: Self::Bytes) -> Self;
    #[doc(hidden)]
    fn written(self) -> Self::Bytes;
    #[doc(hidden)]
    fn rows(bytes: &[u8]) -> &[Self::Bytes];
    #[doc(hidden)]
    fn rows_mut(bytes: &mut [u8]) -> &mut [Self::Bytes];
}

mod sealed {
    pub trait Sealed {}
}

macro_rules! row {
    ($number:ty, $bytes:expr, $read:expr, $written:expr) => {
        impl sealed::Sealed for $number {}
        impl Row for $number {
            type Bytes = [u8; $bytes];
            #[inline]
            fn read(bytes: Self::Bytes) -> Self {
                $read(bytes)
            }
            #[inline]
            fn written(self) -> Self::Bytes {
                $written(self)
            }
            #[inline]
            fn rows(bytes: &[u8]) -> &[Self::Bytes] {
                bytes.as_chunks().0
            }
            #[inline]
            fn rows_mut(bytes: &mut [u8]) -> &mut [Self::Bytes] {
                bytes.as_chunks_mut().0
            }
        }
    };
}

row!(f32, 4, f32::from_le_bytes, f32::to_le_bytes);
row!(f64, 8, f64::from_le_bytes, f64::to_le_bytes);
row!(i32, 4, i32::from_le_bytes, i32::to_le_bytes);
row!(u32, 4, u32::from_le_bytes, u32::to_le_bytes);
row!(bool, 1, |bytes: [u8; 1]| bytes[0] != 0, |truth: bool| [u8::from(truth)]);

/// The rows of one column, to read. A copy of it is another look at the same rows.
#[derive(Debug)]
pub struct Rows<'a, T: Row>(&'a [T::Bytes]);

impl<T: Row> Clone for Rows<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Row> Copy for Rows<'_, T> {}

/// No rows: what a system reads of a column the game has not.
impl<T: Row> Default for Rows<'_, T> {
    fn default() -> Self {
        Self(&[])
    }
}

/// What [`Rows::iter`] walks with: every value, in row order.
#[derive(Debug, Clone)]
pub struct RowsIter<'a, T: Row>(std::slice::Iter<'a, T::Bytes>);

impl<T: Row> Iterator for RowsIter<'_, T> {
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<T> {
        self.0.next().map(|bytes| T::read(*bytes))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<T> {
        self.0.nth(n).map(|bytes| T::read(*bytes))
    }

    #[inline]
    fn fold<B, F: FnMut(B, T) -> B>(self, init: B, mut f: F) -> B {
        self.0.fold(init, |folded, bytes| f(folded, T::read(*bytes)))
    }

    #[inline]
    fn any<F: FnMut(T) -> bool>(&mut self, mut f: F) -> bool {
        self.0.any(|bytes| f(T::read(*bytes)))
    }

    #[inline]
    fn all<F: FnMut(T) -> bool>(&mut self, mut f: F) -> bool {
        self.0.all(|bytes| f(T::read(*bytes)))
    }

    #[inline]
    fn position<F: FnMut(T) -> bool>(&mut self, mut f: F) -> Option<usize> {
        self.0.position(|bytes| f(T::read(*bytes)))
    }
}

impl<T: Row> DoubleEndedIterator for RowsIter<'_, T> {
    #[inline]
    fn next_back(&mut self) -> Option<T> {
        self.0.next_back().map(|bytes| T::read(*bytes))
    }
}

impl<T: Row> ExactSizeIterator for RowsIter<'_, T> {}

impl<'a, T: Row> IntoIterator for Rows<'a, T> {
    type Item = T;
    type IntoIter = RowsIter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T: Row> Rows<'a, T> {
    /// The rows that `bytes` are, least byte first.
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self(T::rows(bytes))
    }

    /// How many rows the column has.
    #[inline]
    pub fn len(self) -> usize {
        self.0.len()
    }

    /// Whether the column has no rows.
    #[inline]
    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    /// The value at a row. Panics past the last row, as a slice does.
    #[inline]
    pub fn at(self, row: usize) -> T {
        T::read(self.0[row])
    }

    /// The value at a row, or `None` past the last.
    #[inline]
    pub fn get(self, row: usize) -> Option<T> {
        self.0.get(row).map(|bytes| T::read(*bytes))
    }

    /// Every value, in row order.
    #[inline]
    pub fn iter(self) -> RowsIter<'a, T> {
        RowsIter(self.0.iter())
    }

    /// So many rows from the row `from` on, as a view of their own: fewer where the
    /// column ends first.
    #[inline]
    pub fn part(self, from: usize, rows: usize) -> Rows<'a, T> {
        let from = from.min(self.0.len());
        Rows(&self.0[from..from + rows.min(self.0.len() - from)])
    }

    /// The values copied out, in row order.
    pub fn to_vec(self) -> Vec<T> {
        self.iter().collect()
    }

    /// Where the first row is, for a host that lends the column to other code. Making
    /// the address is safe; reading through it is the host's to answer for.
    pub fn as_ptr(self) -> *const u8 {
        self.0.as_ptr().cast()
    }
}

/// The rows of one column, to write.
#[derive(Debug)]
pub struct RowsMut<'a, T: Row>(&'a mut [T::Bytes]);

impl<'a, T: Row> RowsMut<'a, T> {
    /// The rows that `bytes` are, least byte first.
    pub(crate) fn new(bytes: &'a mut [u8]) -> Self {
        Self(T::rows_mut(bytes))
    }

    /// How many rows the column has.
    #[inline]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the column has no rows.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The value at a row. Panics past the last row, as a slice does.
    #[inline]
    pub fn at(&self, row: usize) -> T {
        T::read(self.0[row])
    }

    /// Writes a row. Panics past the last row, as a slice does.
    #[inline]
    pub fn set(&mut self, row: usize, value: T) {
        self.0[row] = value.written();
    }

    /// Writes every row with one value.
    pub fn fill(&mut self, value: T) {
        self.0.fill(value.written());
    }

    /// Writes every row with what `change` makes of it, in row order.
    #[inline]
    pub fn update(&mut self, mut change: impl FnMut(T) -> T) {
        for bytes in self.0.iter_mut() {
            *bytes = change(T::read(*bytes)).written();
        }
    }

    /// Writes the first rows from `values`, in row order: as many as both have.
    pub fn copy_from(&mut self, values: impl IntoIterator<Item = T>) {
        for (row, value) in self.0.iter_mut().zip(values) {
            *row = value.written();
        }
    }

    /// The same rows, to read.
    #[inline]
    pub fn rows(&self) -> Rows<'_, T> {
        Rows(self.0)
    }

    /// Every value, in row order.
    #[inline]
    pub fn iter(&self) -> RowsIter<'_, T> {
        self.rows().iter()
    }

    /// Where the first row is, for a host that lends the column to other code. Making
    /// the address is safe; writing through it is the host's to answer for.
    pub fn as_mut_ptr(&mut self) -> *mut u8 {
        self.0.as_mut_ptr().cast()
    }
}
