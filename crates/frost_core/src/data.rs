//! Plain data: what a script keeps between steps, stored in the world so that a snapshot
//! holds it and the checksum covers it.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::sync::Arc;

use crate::column::fnv;

/// The bits the world reads a 64-bit number by: its own, except that every not-a-number
/// is one value, the quiet one with no sign and no payload. Machines disagree on which
/// not-a-number an operation makes (`0/0` is positive on Arm, negative on x86, either in
/// WebAssembly), and a save writes every one as `nan`; so the checksum, and every compare
/// of kept data, reads them alike. [`bits32`] is the same for a field's 32-bit numbers.
pub fn bits(value: f64) -> u64 {
    if value.is_nan() {
        f64::NAN.to_bits()
    } else {
        value.to_bits()
    }
}

/// [`bits`] for a 32-bit number: every not-a-number is `f32::NAN`.
pub fn bits32(value: f32) -> u32 {
    if value.is_nan() {
        f32::NAN.to_bits()
    } else {
        value.to_bits()
    }
}

/// A value made of nothing but data: true or false, a number, text, or a table of these.
/// It can be cloned, compared and hashed, which is all a snapshot needs of it.
#[derive(Clone)]
pub enum Data {
    /// True or false.
    Bool(bool),
    /// A number, as scripts have them: a 64-bit float.
    Number(f64),
    /// UTF-8 text.
    Text(String),
    /// Keys with their values, in key order: numbers first, smallest first, then text in
    /// byte order. The order is fixed so that equal tables are equal byte for byte.
    Table(Entries),
    /// Numbers kept by value, which are the text [`numbers_text`] writes of them wherever
    /// the world is read: hashed, compared, saved and handed out as that text, so that a
    /// world keeping them is, to the byte, the world keeping the text. A host that keeps a
    /// run of numbers every step (what a script's static fields hold) keeps them so, and
    /// the text is written only when something reads it.
    Numbers(Arc<[f64]>),
}

/// The entries of a [`Data::Table`], shared: a copy of the table is the same memory until
/// one of the two is written (`DerefMut` makes the writer's own). A step changes few of the
/// tables a script keeps, so the worlds kept of many steps hold the others once.
#[derive(Clone, Default)]
pub struct Entries(Arc<Vec<(DataKey, Data)>>);

impl Entries {
    /// Whether the two are the same memory, and so equal.
    pub fn shared_with(&self, other: &Entries) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Entries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl std::ops::Deref for Entries {
    type Target = Vec<(DataKey, Data)>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Entries {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}

impl From<Vec<(DataKey, Data)>> for Entries {
    fn from(entries: Vec<(DataKey, Data)>) -> Self {
        Self(Arc::new(entries))
    }
}

impl FromIterator<(DataKey, Data)> for Entries {
    fn from_iter<I: IntoIterator<Item = (DataKey, Data)>>(entries: I) -> Self {
        entries.into_iter().collect::<Vec<_>>().into()
    }
}

impl PartialEq for Entries {
    fn eq(&self, other: &Self) -> bool {
        self.shared_with(other) || *self.0 == *other.0
    }
}

impl<'a> IntoIterator for &'a Entries {
    type Item = &'a (DataKey, Data);
    type IntoIter = std::slice::Iter<'a, (DataKey, Data)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// The one text a run of numbers is ([`Data::Numbers`]): each number as a whole number
/// written out when it is one, `nan` for a not-a-number, and else `x` and its sixteen
/// hexadecimal digits; a space between two.
pub fn numbers_text(numbers: &[f64]) -> String {
    let mut text = Vec::with_capacity(numbers.len() * 3);
    let mut room = [0; 20];
    for (at, number) in numbers.iter().enumerate() {
        if at > 0 {
            text.push(b' ');
        }
        text.extend_from_slice(word(*number, &mut room));
    }
    String::from_utf8(text).expect("digits, letters and spaces")
}

/// One number of [`numbers_text`], written into `room` by hand (`write!` takes several
/// times as long): its whole number, `nan`, or `x` and sixteen hexadecimal digits.
fn word(number: f64, room: &mut [u8; 20]) -> &[u8] {
    match form(number) {
        Form::Nan => b"nan",
        Form::Whole(whole) => {
            let mut left = whole.unsigned_abs();
            let mut at = room.len();
            loop {
                at -= 1;
                room[at] = b'0' + (left % 10) as u8;
                left /= 10;
                if left == 0 {
                    break;
                }
            }
            if whole < 0 {
                at -= 1;
                room[at] = b'-';
            }
            &room[at..]
        }
        Form::Bits(bits) => {
            room[0] = b'x';
            room[1..9].copy_from_slice(&hexadecimal((bits >> 32) as u32).to_be_bytes());
            room[9..17].copy_from_slice(&hexadecimal(bits as u32).to_be_bytes());
            &room[..17]
        }
    }
}

/// The eight lower-case hexadecimal digits of `value`, the first in the highest byte: each
/// nibble spread to a byte of its own, and the ten digits and six letters made at once.
fn hexadecimal(value: u32) -> u64 {
    let mut spread = u64::from(value);
    spread = (spread | spread << 16) & 0x0000_FFFF_0000_FFFF;
    spread = (spread | spread << 8) & 0x00FF_00FF_00FF_00FF;
    spread = (spread | spread << 4) & 0x0F0F_0F0F_0F0F_0F0F;
    // A nibble of 10 or more carries into the byte's fifth bit once 6 is added: a letter.
    let letters = (spread + 0x0606_0606_0606_0606) >> 4 & 0x0101_0101_0101_0101;
    spread + 0x3030_3030_3030_3030 + letters * (b'a' - b'0' - 10) as u64
}

/// How [`word`] writes a number.
enum Form {
    Nan,
    Whole(i64),
    Bits(u64),
}

fn form(number: f64) -> Form {
    let whole = number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0;
    if number.is_nan() {
        Form::Nan
    } else if whole && !(number == 0.0 && number.is_sign_negative()) {
        Form::Whole(number as i64)
    } else {
        Form::Bits(number.to_bits())
    }
}

/// How many bytes [`numbers_text`] writes of `numbers`, worked out without writing them.
fn numbers_length(numbers: &[f64]) -> usize {
    let words: usize = numbers
        .iter()
        .map(|number| match form(*number) {
            Form::Nan => 3,
            Form::Whole(whole) => {
                (whole.unsigned_abs().checked_ilog10().unwrap_or(0) + 1) as usize + usize::from(whole < 0)
            }
            Form::Bits(_) => 17,
        })
        .sum();
    words + numbers.len().saturating_sub(1)
}

/// [`text`] of [`numbers_text`]'s text, the same hash, fed a word at a time: no text is
/// made. A host keeps a script's static fields so every step, and a checksum reads them.
fn numbers_hashed(hash: &mut u64, numbers: &[f64]) {
    fnv(hash, &[3]);
    fnv(hash, &(numbers_length(numbers) as u64).to_le_bytes());
    let mut room = [0; 20];
    for (at, number) in numbers.iter().enumerate() {
        if at > 0 {
            fnv(hash, b" ");
        }
        fnv(hash, word(*number, &mut room));
    }
}

/// The numbers of such a text; none when it is not one.
pub fn text_numbers(text: &str) -> Option<Vec<f64>> {
    text.split(' ')
        .filter(|word| !word.is_empty())
        .map(|word| match word.strip_prefix('x') {
            Some(bits) => u64::from_str_radix(bits, 16).ok().map(f64::from_bits),
            None if word == "nan" => Some(f64::NAN),
            None => word.parse::<i64>().ok().map(|whole| whole as f64),
        })
        .collect()
}

/// The text of a [`DataKey`], shared by every copy of the key: tables are copied far more
/// often than their keys are named.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Word(Arc<str>);

impl Word {
    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::ops::Deref for Word {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::borrow::Borrow<str> for Word {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Word {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

impl std::fmt::Display for Word {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}

impl From<&str> for Word {
    fn from(text: &str) -> Self {
        Self(text.into())
    }
}

impl From<String> for Word {
    fn from(text: String) -> Self {
        Self(text.into())
    }
}

impl PartialEq<str> for Word {
    fn eq(&self, other: &str) -> bool {
        *self.0 == *other
    }
}

/// A key of a [`Data::Table`].
#[derive(Clone, Debug)]
pub enum DataKey {
    /// A number. Never NaN.
    Number(f64),
    /// UTF-8 text.
    Text(Word),
}

impl DataKey {
    /// The order keys are kept in.
    pub fn order(&self, other: &DataKey) -> Ordering {
        match (self, other) {
            (DataKey::Number(a), DataKey::Number(b)) => a.total_cmp(b),
            (DataKey::Number(_), DataKey::Text(_)) => Ordering::Less,
            (DataKey::Text(_), DataKey::Number(_)) => Ordering::Greater,
            (DataKey::Text(a), DataKey::Text(b)) => a.as_bytes().cmp(b.as_bytes()),
        }
    }
}

// Numbers are compared by the bits the world reads them by ([`bits`]), so every
// not-a-number equals every other, and a table that holds one equals its own copy.
impl PartialEq for DataKey {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (DataKey::Number(a), DataKey::Number(b)) => bits(*a) == bits(*b),
            (DataKey::Text(a), DataKey::Text(b)) => a == b,
            _ => false,
        }
    }
}

impl PartialEq for Data {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Data::Bool(a), Data::Bool(b)) => a == b,
            (Data::Number(a), Data::Number(b)) => bits(*a) == bits(*b),
            (Data::Text(a), Data::Text(b)) => a == b,
            (Data::Table(a), Data::Table(b)) => a == b,
            // Two runs are the same text when every number reads the same.
            (Data::Numbers(a), Data::Numbers(b)) => {
                Arc::ptr_eq(a, b)
                    || a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| bits(*a) == bits(*b))
            }
            (Data::Numbers(_), Data::Text(_)) | (Data::Text(_), Data::Numbers(_)) => {
                self.text() == other.text()
            }
            _ => false,
        }
    }
}

// A run of numbers shows as the text it is, as everywhere the world is read.
impl std::fmt::Debug for Data {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Data::Bool(value) => f.debug_tuple("Bool").field(value).finish(),
            Data::Number(value) => f.debug_tuple("Number").field(value).finish(),
            Data::Text(_) | Data::Numbers(_) => {
                f.debug_tuple("Text").field(&self.text().unwrap_or_default()).finish()
            }
            Data::Table(entries) => f.debug_tuple("Table").field(entries).finish(),
        }
    }
}

impl Data {
    /// A table with nothing in it.
    pub fn empty() -> Self {
        Data::Table(Entries::default())
    }

    /// A table of `entries`, put in key order ([`DataKey::order`]). Every maker of a table
    /// comes here, so a program carries one sort of them.
    pub fn table(mut entries: Vec<(DataKey, Data)>) -> Self {
        entries.sort_by(|(a, _), (b, _)| a.order(b));
        Data::Table(entries.into())
    }

    /// The text this is, if it is text: a run of numbers is the text written of them.
    pub fn text(&self) -> Option<Cow<'_, str>> {
        match self {
            Data::Text(text) => Some(Cow::Borrowed(text)),
            Data::Numbers(numbers) => Some(Cow::Owned(numbers_text(numbers))),
            _ => None,
        }
    }

    /// Whether this is a table with nothing in it.
    pub fn is_empty(&self) -> bool {
        matches!(self, Data::Table(entries) if entries.is_empty())
    }

    /// About how many bytes the value takes to keep.
    pub fn bytes(&self) -> usize {
        size_of::<Data>()
            + match self {
                Data::Bool(_) | Data::Number(_) => 0,
                Data::Text(text) => text.len(),
                Data::Numbers(numbers) => numbers.len() * 8,
                Data::Table(entries) => entries
                    .iter()
                    .map(|(key, value)| {
                        let key = match key {
                            DataKey::Number(_) => 0,
                            DataKey::Text(text) => text.len(),
                        };
                        size_of::<DataKey>() + key + value.bytes()
                    })
                    .sum(),
            }
    }

    /// Feeds the value into a running FNV-1a hash. Every value starts with a byte for its
    /// kind and every text and table with its length, so no two values feed the same bytes.
    /// [`Data::hash_into`] with each text value that is one of `texts`' first read as its
    /// second.
    pub(crate) fn hash_swapped(&self, hash: &mut u64, texts: &[(&str, &str)]) {
        match self {
            Data::Numbers(numbers) if texts.is_empty() => numbers_hashed(hash, numbers),
            Data::Text(_) | Data::Numbers(_) => {
                let value = self.text().unwrap_or_default();
                let swapped = texts.iter().find(|(from, _)| *from == value).map(|(_, to)| *to);
                text(hash, swapped.unwrap_or(&value))
            }
            Data::Table(entries) => {
                fnv(hash, &[4]);
                fnv(hash, &(entries.len() as u64).to_le_bytes());
                for (key, value) in entries {
                    match key {
                        DataKey::Number(key) => number(hash, *key),
                        DataKey::Text(key) => text(hash, key),
                    }
                    value.hash_swapped(hash, texts);
                }
            }
            other => other.hash_into(hash),
        }
    }

    pub(crate) fn hash_into(&self, hash: &mut u64) {
        match self {
            Data::Bool(value) => fnv(hash, &[1, u8::from(*value)]),
            Data::Number(value) => number(hash, *value),
            Data::Text(value) => text(hash, value),
            Data::Numbers(numbers) => numbers_hashed(hash, numbers),
            Data::Table(entries) => {
                fnv(hash, &[4]);
                fnv(hash, &(entries.len() as u64).to_le_bytes());
                for (key, value) in entries {
                    match key {
                        DataKey::Number(key) => number(hash, *key),
                        DataKey::Text(key) => text(hash, key),
                    }
                    value.hash_into(hash);
                }
            }
        }
    }
}

fn number(hash: &mut u64, value: f64) {
    fnv(hash, &[2]);
    fnv(hash, &bits(value).to_le_bytes());
}

pub(crate) fn text(hash: &mut u64, value: &str) {
    fnv(hash, &[3]);
    fnv(hash, &(value.len() as u64).to_le_bytes());
    fnv(hash, value.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hashed(data: &Data) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325;
        data.hash_into(&mut hash);
        hash
    }

    /// A run of numbers is the text written of it wherever it is read: hashed, compared,
    /// swapped and read back alike, every not-a-number as one, -0 apart from 0.
    #[test]
    fn numbers_hash_and_compare_as_the_text_written_of_them() {
        let all = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            0.5,
            f64::NAN,
            -f64::NAN,
            f64::from_bits(0x7ff8_0000_dead_beef),
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MAX,
            f64::MIN,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
            9_007_199_254_740_991.0,
            9_007_199_254_740_992.0,
            -9_007_199_254_740_992.0,
        ];
        let written = numbers_text(&all);
        assert_eq!(
            written,
            "0 x8000000000000000 1 -1 x3fe0000000000000 nan nan nan x7ff0000000000000 \
             xfff0000000000000 x7fefffffffffffff xffefffffffffffff x0010000000000000 \
             x0000000000000001 9007199254740991 x4340000000000000 xc340000000000000"
        );
        let (numbers, text) = (Data::Numbers(Arc::from(&all[..])), Data::Text(written.clone()));
        assert_eq!(hashed(&numbers), hashed(&text));
        assert!(numbers == text && text == numbers && numbers == numbers.clone());
        assert_eq!(format!("{numbers:?}"), format!("{text:?}"));
        let table = |value: Data| Data::table(vec![(DataKey::Text("static fields".into()), value)]);
        assert_eq!(hashed(&table(numbers.clone())), hashed(&table(text.clone())));
        let (mut a, mut b) = (0, 0);
        numbers.hash_swapped(&mut a, &[(written.as_str(), "other")]);
        Data::Text("other".into()).hash_into(&mut b);
        assert_eq!(a, b);
        // Written as a snapshot's or a save's bytes, the text's bytes; read back, the text.
        let bytes = |data: &Data| {
            let mut writer = crate::bytes::Writer::new();
            writer.put(data);
            writer.into_bytes()
        };
        assert_eq!(bytes(&numbers), bytes(&text));
        let back: Data = crate::bytes::Reader::new(&bytes(&numbers)).take().unwrap();
        assert!(matches!(&back, Data::Text(read) if *read == written));
        // Read back from the text, the same numbers.
        assert_eq!(Data::Numbers(Arc::from(text_numbers(&written).unwrap())), numbers);
        // One number apart: neither equal nor hashed alike, -0 and 0 among them.
        let mut other = all;
        other[1] = 0.0;
        let apart = Data::Numbers(Arc::from(&other[..]));
        assert!(apart != numbers && apart != text && hashed(&apart) != hashed(&numbers));
        assert_eq!(Data::Numbers(Arc::from(&[][..])), Data::Text(String::new()));
        assert_eq!((text_numbers("12 what"), text_numbers("")), (None, Some(Vec::new())));
    }

    #[test]
    fn a_number_s_bits_are_written_as_formatting_writes_them() {
        let numbers: Vec<f64> = (0..20_000u64)
            .map(|at| f64::from_bits(at.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
            .chain([f64::MIN_POSITIVE, 5e-324, -0.5, f64::NEG_INFINITY, 0.1])
            .filter(|number| !number.is_nan() && number.fract() != 0.0 || number.is_infinite())
            .collect();
        let formatted: Vec<String> =
            numbers.iter().map(|number| format!("x{:016x}", number.to_bits())).collect();
        assert_eq!(numbers_text(&numbers), formatted.join(" "));
    }

    /// Whole numbers are written as formatting writes them, and a run of numbers is hashed
    /// as its text is, with no text made: every length of a whole number, either sign.
    #[test]
    fn whole_numbers_are_written_and_hashed_as_their_text() {
        let mut numbers = vec![0.0, -0.0, f64::NAN, 0.25];
        let mut ten: i64 = 1;
        while ten < 9_007_199_254_740_992 {
            for whole in [ten - 1, ten, ten + 1, 2 * ten, 9 * ten] {
                numbers.extend([whole as f64, -(whole as f64)]);
            }
            ten *= 10;
        }
        numbers.extend([9_007_199_254_740_991.0, -9_007_199_254_740_991.0, 9_007_199_254_740_992.0]);
        let formatted: Vec<String> = numbers
            .iter()
            .map(|number| match number {
                n if n.is_nan() => "nan".to_owned(),
                n if n.fract() == 0.0
                    && n.abs() < 9_007_199_254_740_992.0
                    && !(*n == 0.0 && n.is_sign_negative()) =>
                {
                    format!("{}", *n as i64)
                }
                n => format!("x{:016x}", n.to_bits()),
            })
            .collect();
        let text = formatted.join(" ");
        assert_eq!(numbers_text(&numbers), text);
        for end in 0..numbers.len() {
            let (run, written) = (&numbers[..end], numbers_text(&numbers[..end]));
            assert_eq!(numbers_length(run), written.len());
            assert_eq!(
                hashed(&Data::Numbers(Arc::from(run))),
                hashed(&Data::Text(written)),
                "the first {end} numbers"
            );
        }
    }
}
