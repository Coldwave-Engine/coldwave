//! `(list.addall LIST FROM)`: every element of an array or a list of `float`, `double`,
//! `int` or `uint` added to a list of `double`, in order, each as the number it is. It is
//! what hands a script's static arrays and lists out (`kept.rs`), where it was a `list.add`
//! an element: the list's capacity looked at each time, and its array grown by doubling,
//! every array of the way taken from the arena and the elements copied into each.
//!
//! It is those adds, made at once. The list grows to the capacity they would have grown it
//! to (twice as long, four the first time, until all fit), and only that last array is taken
//! from the arena: the adds took it too, after every one before it, so this asks the arena
//! for no more than they did at any point, and stops the step only where they would have.
//! Its version goes up by one an element and its count by all of them. The elements are
//! read four a turn and made `double` two at a time by one vector instruction each
//! (`f64x2.promote_low_f32x4`, `f64x2.convert_low_i32x4_s` and `_u`), which give each lane
//! the number the one-row conversion gives. The four-row loads and stores are inside what
//! one read of each stretch's last byte, before the loop, found inside the memory
//! (`wide/write.rs`'s `reach`), so they are marked covered (`csharp/covered.rs`); the rows
//! after the last four are done one at a time, each access checked.

use super::heap::{COUNT, ELEMENTS, ITEMS, VERSION};
use super::places::Gone;
use super::*;

/// The lanes of a vector's high half into its low half.
const HIGH: [u8; 16] = [8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7];

impl Writer<'_> {
    pub(super) fn add_all(&mut self, given: &[Expr]) -> Result<(), String> {
        if self.element(&given[0])? == (Gone::List, Type::Scalar(Scalar::Char)) {
            return self.add_chars(given);
        }
        if self.element(&given[0])? != (Gone::List, Type::Scalar(Scalar::F64)) {
            return Err("`list.addall` adds to a list of `double`".to_owned());
        }
        let (gone, element) = self.element(&given[1])?;
        let Type::Scalar(of @ (Scalar::F32 | Scalar::F64 | Scalar::I32 | Scalar::U32)) = element else {
            return Err("`list.addall` adds the elements of `float`, `double`, `int` or `uint`".to_owned());
        };
        if gone == Gone::Span {
            return Err("`list.addall` adds an array's or a list's elements".to_owned());
        }
        let grown = &*self.begun_past(&given[0], &given[1..])?;
        let list = self.pointer(grown)?;
        let from = self.pointer(&given[1])?;
        // How many, and where the first is: an array's own, a list's in its array.
        let (n, first, count) = (self.fresh(I32), self.fresh(I32), self.fresh(I32));
        self.load32(from, COUNT);
        self.set(n);
        if gone == Gone::List {
            self.load32(from, ITEMS);
        } else {
            self.get(from);
        }
        self.whole(ELEMENTS as i32);
        self.op(0x6A);
        self.set(first);
        self.load32(list, COUNT);
        self.set(count);
        self.grow(list, count, n, Scalar::F64)?;
        self.added(list, count, n, first, of);
        Ok(())
    }

    /// The list's array as the adds of `n` more would leave it: when they do not fit, the
    /// capacity doubled (four from none) until they do, and one array of it made.
    fn grow(&mut self, list: u32, count: u32, n: u32, of: Scalar) -> Result<(), String> {
        let (items, need, capacity) = (self.fresh(I32), self.fresh(I32), self.fresh(I32));
        self.load32(list, ITEMS);
        self.set(items);
        self.get(count);
        self.get(n);
        self.op(0x6A);
        self.set(need);
        self.load32(items, COUNT);
        self.set(capacity);
        self.get(need);
        self.get(capacity);
        self.op(0x4B);
        self.open(0x04, EMPTY);
        let top = self.open(0x03, EMPTY);
        self.get(capacity);
        self.whole(1);
        self.op(0x74);
        self.whole(4);
        self.get(capacity);
        self.op(0x1B);
        self.set(capacity);
        // Again while below what is needed and above zero: doubled past 2^31 it is no
        // number an arena holds, which the array refuses as the adds' would have been.
        self.get(capacity);
        self.get(need);
        self.op(0x49);
        self.get(capacity);
        self.whole(0);
        self.op(0x4A);
        self.op(0x71);
        self.jump(0x0D, top);
        self.close();
        self.regrow(list, items, count, capacity, &Type::Scalar(of))?;
        self.close();
        Ok(())
    }

    /// The elements put `count` on in the list's array, and its count and version after.
    fn added(&mut self, list: u32, count: u32, n: u32, first: u32, of: Scalar) {
        let (to, i, fours, rows) = (self.fresh(I32), self.fresh(I32), self.fresh(I32), self.fresh(I32));
        self.load32(list, ITEMS);
        self.whole(ELEMENTS as i32);
        self.op(0x6A);
        self.get(count);
        self.whole(3);
        self.op(0x74);
        self.op(0x6A);
        self.set(to);
        self.get(n);
        self.whole(-4);
        self.op(0x71);
        self.set(fours);
        self.whole(0);
        self.set(i);
        // `reach` counts rows of four bytes: a `double` is two.
        let wide = of == Scalar::F64;
        self.get(fours);
        self.whole(1);
        self.op(0x74);
        self.set(rows);
        self.reach(i, rows, &[to]);
        self.reach(i, if wide { rows } else { fours }, &[first]);
        let out = self.open(0x02, EMPTY);
        let top = self.open(0x03, EMPTY);
        self.get(i);
        self.get(fours);
        self.op(0x4E);
        self.jump(0x0D, out);
        if wide {
            for half in 0..2u32 {
                self.at_row(to, i, 3);
                self.at_row(first, i, 3);
                self.covered(0x00, 16 * half);
                self.covered(0x0B, 16 * half);
            }
        } else {
            // Four read at once, then the low two and the high two made `double`.
            let four = self.fresh(V128);
            self.at_row(first, i, 2);
            self.covered(0x00, 0);
            self.set(four);
            for half in 0..2u32 {
                self.at_row(to, i, 3);
                self.get(four);
                if half == 1 {
                    self.get(four);
                    self.simd(0x0D);
                    self.code.extend_from_slice(&HIGH);
                }
                self.simd(match of {
                    Scalar::F32 => 0x5F,
                    Scalar::I32 => 0xFE,
                    _ => 0xFF,
                });
                self.covered(0x0B, 16 * half);
            }
        }
        self.get(i);
        self.whole(4);
        self.op(0x6A);
        self.set(i);
        self.jump(0x0C, top);
        self.close();
        self.close();
        let out = self.open(0x02, EMPTY);
        let top = self.open(0x03, EMPTY);
        self.get(i);
        self.get(n);
        self.op(0x4E);
        self.jump(0x0D, out);
        self.at_row(to, i, 3);
        self.at_row(first, i, if wide { 3 } else { 2 });
        self.memory(true, of, 0);
        match of {
            Scalar::F32 => self.op(0xBB),
            Scalar::I32 => self.op(0xB7),
            Scalar::U32 => self.op(0xB8),
            _ => {}
        }
        self.memory(false, Scalar::F64, 0);
        self.get(i);
        self.whole(1);
        self.op(0x6A);
        self.set(i);
        self.jump(0x0C, top);
        self.close();
        self.close();
        // A change to the list an element, as the adds counted them.
        self.store32(list, VERSION, |w| {
            w.load32(list, VERSION);
            w.get(n);
            w.op(0x6A);
        });
        self.store32(list, COUNT, |w| {
            w.get(count);
            w.get(n);
            w.op(0x6A);
        });
    }

    /// `(list.addall LIST TEXT)` of a list of `char` (a `StringBuilder`,
    /// `dotnet/Fusion.Builder.cs`) and a text or an array of `char`: the adds of each code
    /// unit at once, as above (the list grown as they would grow it, its version and count
    /// on by all of them), the units copied by one `memory.copy`, which is checked whole as
    /// every copy is. The text's address is taken before the list grows, so a list grown
    /// out of the arena copies from where the text is. A text written in the script is no
    /// text in the arena first: its units, as many as were written, are copied from the
    /// module's data segment (`memory.init`, checked whole too) to where they go.
    fn add_chars(&mut self, given: &[Expr]) -> Result<(), String> {
        let written = match &given[1] {
            Expr::Text(units) => Some(units),
            _ if self.kind_of(&given[1])? == Some(Type::Scalar(Scalar::U64)) => return self.add_whole(given),
            _ => None,
        };
        if written.is_none() && self.element(&given[1])? != (Gone::Array, Type::Scalar(Scalar::Char)) {
            return Err("`list.addall` adds to a list of `char` a text, an array of `char` or the digits of a `ulong`".to_owned());
        }
        let list = self.pointer(&given[0])?;
        let from = match written {
            Some(_) => None,
            None => Some(self.pointer(&given[1])?),
        };
        let (n, count) = (self.fresh(I32), self.fresh(I32));
        match (from, written) {
            (Some(from), _) => self.load32(from, COUNT),
            (None, units) => self.whole(units.map_or(0, |units| units.len()) as i32),
        }
        self.set(n);
        self.load32(list, COUNT);
        self.set(count);
        self.grow(list, count, n, Scalar::Char)?;
        self.load32(list, ITEMS);
        self.whole(ELEMENTS as i32);
        self.op(0x6A);
        self.get(count);
        self.whole(1);
        self.op(0x74);
        self.op(0x6A);
        match (from, written) {
            (Some(from), _) => {
                self.get(from);
                self.whole(ELEMENTS as i32);
                self.op(0x6A);
                self.get(n);
                self.whole(1);
                self.op(0x74);
                self.code.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
            }
            (None, units) => self.copied(units.map_or(&[][..], |units| units.as_slice())),
        }
        self.store32(list, VERSION, |w| {
            w.load32(list, VERSION);
            w.get(n);
            w.op(0x6A);
        });
        self.store32(list, COUNT, |w| {
            w.get(count);
            w.get(n);
            w.op(0x6A);
        });
        Ok(())
    }

    /// `(list.addall LIST NUMBER)` of a list of `char` (a `StringBuilder`) and a `u64`:
    /// the adds of its decimal digits, one at least, from the highest, at once. The digits
    /// are counted by dividing by ten, the list grown once as the adds would have grown it
    /// (`grow`), and each digit written where it goes from the lowest back, every store
    /// checked; the list's version and count go on by as many as there are, as the adds
    /// counted them.
    fn add_whole(&mut self, given: &[Expr]) -> Result<(), String> {
        let list = self.pointer(&given[0])?;
        let (number, rest) = (self.fresh(I64), self.fresh(I64));
        let (n, count, to) = (self.fresh(I32), self.fresh(I32), self.fresh(I32));
        self.expr(&given[1])?;
        self.set(number);
        // One digit, and one more for each time ten goes into what is left.
        self.get(number);
        self.set(rest);
        self.whole(1);
        self.set(n);
        let out = self.open(0x02, EMPTY);
        let top = self.open(0x03, EMPTY);
        self.get(rest);
        self.wide(10);
        self.op(0x54);
        self.jump(0x0D, out);
        self.get(rest);
        self.wide(10);
        self.op(0x80);
        self.set(rest);
        self.get(n);
        self.whole(1);
        self.op(0x6A);
        self.set(n);
        self.jump(0x0C, top);
        self.close();
        self.close();
        self.load32(list, COUNT);
        self.set(count);
        self.grow(list, count, n, Scalar::Char)?;
        // Where the last digit ends, and each digit before the one after it.
        self.load32(list, ITEMS);
        self.get(count);
        self.get(n);
        self.op(0x6A);
        self.whole(1);
        self.op(0x74);
        self.op(0x6A);
        self.set(to);
        let top = self.open(0x03, EMPTY);
        self.get(to);
        self.whole(2);
        self.op(0x6B);
        self.set(to);
        self.get(to);
        self.get(number);
        self.wide(10);
        self.op(0x82);
        self.op(0xA7);
        self.whole(i32::from(b'0'));
        self.op(0x6A);
        self.memory(false, Scalar::Char, ELEMENTS);
        self.get(number);
        self.wide(10);
        self.op(0x80);
        self.set(number);
        self.get(number);
        self.wide(0);
        self.op(0x52);
        self.jump(0x0D, top);
        self.close();
        self.store32(list, VERSION, |w| {
            w.load32(list, VERSION);
            w.get(n);
            w.op(0x6A);
        });
        self.store32(list, COUNT, |w| {
            w.get(count);
            w.get(n);
            w.op(0x6A);
        });
        Ok(())
    }

    /// A vector's load (`0x00`) or store (`0x0B`) at the address on the stack, marked covered.
    fn covered(&mut self, op: u32, offset: u32) {
        self.simd(op);
        self.code.push(0x00);
        uleb(&mut self.code, u64::from(offset));
    }

    /// The address of row `i` of the elements from `base`, each `1 << shift` bytes.
    fn at_row(&mut self, base: u32, i: u32, shift: i32) {
        self.get(base);
        self.get(i);
        self.whole(shift);
        self.op(0x74);
        self.op(0x6A);
    }
}
