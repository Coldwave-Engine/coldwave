//! A `World.Set` written down in the module itself, as .NET's library writes it down
//! (`dotnet/lib/FieldSite.cs`, `Writes.Set`), with no call of the engine: the write buffer
//! of `csharp/calls/pending.rs`, filled where the step runs.
//!
//! The host lends a ring with each step (`Calls::lend_ring`), its address in the loan's
//! word 10, which `frost_step` keeps in the module's own memory at [`RING_AT`] (0, for no
//! ring: a method given out alone, a host that lends none). Its head is four words: how
//! many records it holds, how many it can, how many keys its table has and where its
//! records begin; then the table, the field key of each site's `World.Set` that the host
//! has resolved (`u32::MAX` for none yet; a `World.Get`'s key too, `engine.rs`). A set of a
//! number, a truth or a text the step made from a site whose key is known, of a value that
//! fits the field as `FieldSite.Fits` says, into a ring with room (and, for a text, room in the
//! text area after its records), is a record there: the call, the kind, the key, the thing's place and uses, the
//! value and the line, where `queue.rs`'s `Record` has them. Any other is asked of the
//! engine as before, and the host, at that call, first takes what the ring holds, so the
//! step's changes are handed over in the order they were asked.
use super::*;
use crate::fusion::wasm::{sleb, uleb};

/// Where the ring's address is kept in the module's own memory while a step runs.
pub(super) const RING_AT: u32 = 44;
/// The loan's word with the ring's address.
const LOANED: u32 = 40;

/// What `frost_step` does first in a module that asks the engine: keeps the loan's ring.
pub(super) fn lent(code: &mut Vec<u8>) {
    code.extend_from_slice(&[0x41, 0x00, 0x20, 0x00, 0x28, 0x02]);
    uleb(code, u64::from(LOANED));
    code.extend_from_slice(&[0x36, 0x02]);
    uleb(code, u64::from(RING_AT));
}

impl Writer<'_> {
    /// The function that writes a set down: right after the module's own, in a module that
    /// asks the engine (its `base` counts the engine's two imports; `mod.rs` puts it there).
    pub(super) fn setter(&self) -> u32 {
        self.module.functions.len() as u32 + self.base
    }

    /// Where the arena's allocator is: after the module's own functions and that one.
    pub(super) fn allocator(&self) -> u32 {
        self.setter() + u32::from(self.base >= super::engine::IMPORTS)
    }
}

/// `(site, kind, place, uses, value, line, text) -> 1` when the set is written down, 0 when
/// it is to be asked of the engine. A text's set (kind 2) gives the string the step made as
/// `text` (0 for one not to write down), whose units go into the text area after the ring's
/// records, `TEXT_HEAD`: how many units it holds, how many it can, then the units, each
/// text as `queue.rs` reads one (a count of one, the length, the units), the record's text
/// where it begins.
pub(super) fn function() -> wasm::Function {
    const SITE: u8 = 0;
    const KIND: u8 = 1;
    const VALUE: u8 = 4;
    const LINE: u8 = 5;
    const TEXT: u8 = 6;
    const RING: u8 = 7;
    const TYPE: u8 = 8;
    const KEY: u8 = 9;
    const AT: u8 = 10;
    const AREA: u8 = 11;
    const LEN: u8 = 12;
    const USED: u8 = 13;
    const UNITS: u8 = 14;
    let mut c = Vec::new();
    let no = |c: &mut Vec<u8>| c.extend_from_slice(&[0x04, wasm::EMPTY, 0x41, 0x00, 0x0F, 0x0B]);
    let double = |c: &mut Vec<u8>, value: f64| {
        c.push(0x44);
        c.extend_from_slice(&value.to_le_bytes());
    };
    let is = |c: &mut Vec<u8>, kind: u8| c.extend_from_slice(&[0x20, TYPE, 0x41, kind, 0x46]);
    // No ring, or no key for the site yet.
    c.extend_from_slice(&[0x41, 0x00, 0x28, 0x02]);
    uleb(&mut c, u64::from(RING_AT));
    c.extend_from_slice(&[0x22, RING, 0x45]);
    no(&mut c);
    c.extend_from_slice(&[0x20, SITE, 0x20, RING, 0x28, 0x02, 0x08, 0x4F]);
    no(&mut c);
    c.extend_from_slice(&[0x20, RING, 0x20, SITE, 0x41, 0x02, 0x74, 0x6A, 0x28, 0x02, 0x10, 0x22, KEY]);
    c.extend_from_slice(&[0x41, 29, 0x76, 0x21, TYPE]);
    // A text's set with no text to write down.
    c.extend_from_slice(&[0x20, KIND, 0x41, 0x02, 0x46, 0x20, TEXT, 0x45, 0x71]);
    no(&mut c);
    // Fits, as `FieldSite.Fits`: a text a text field; a truth a bool field; a number a float
    // or a double field, or a whole one in an int's or a uint's range (a key of none fits
    // nothing).
    c.extend_from_slice(&[0x20, KIND, 0x41, 0x02, 0x46, 0x04, wasm::I32]);
    is(&mut c, 5);
    c.push(0x05);
    c.extend_from_slice(&[0x20, KIND, 0x04, wasm::I32]);
    is(&mut c, 4);
    c.push(0x05);
    is(&mut c, 0);
    is(&mut c, 2);
    c.push(0x72);
    c.extend_from_slice(&[0x20, VALUE, 0x20, VALUE, 0x9D, 0x61]);
    is(&mut c, 1);
    c.extend_from_slice(&[0x20, VALUE]);
    double(&mut c, f64::from(i32::MIN));
    c.extend_from_slice(&[0x66, 0x71, 0x20, VALUE]);
    double(&mut c, f64::from(i32::MAX));
    c.extend_from_slice(&[0x65, 0x71]);
    is(&mut c, 3);
    c.extend_from_slice(&[0x20, VALUE]);
    double(&mut c, 0.0);
    c.extend_from_slice(&[0x66, 0x71, 0x20, VALUE]);
    double(&mut c, f64::from(u32::MAX));
    c.extend_from_slice(&[0x65, 0x71, 0x72, 0x71, 0x72, 0x0B, 0x0B, 0x45]);
    no(&mut c);
    // Room in the ring.
    c.extend_from_slice(&[0x20, RING, 0x28, 0x02, 0x00, 0x22, TYPE, 0x20, RING, 0x28, 0x02, 0x04, 0x4F]);
    no(&mut c);
    c.extend_from_slice(&[0x20, RING, 0x20, RING, 0x28, 0x02, 0x0C, 0x6A, 0x20, TYPE, 0x41]);
    sleb(&mut c, 96);
    c.extend_from_slice(&[0x6C, 0x6A, 0x21, AT]);
    // A text: its units into the text area, when they fit; the record says where they begin.
    c.extend_from_slice(&[0x20, KIND, 0x41, 0x02, 0x46, 0x04, wasm::EMPTY]);
    c.extend_from_slice(&[
        0x20, RING, 0x20, RING, 0x28, 0x02, 0x0C, 0x6A, 0x20, RING, 0x28, 0x02, 0x04, 0x41,
    ]);
    sleb(&mut c, 96);
    c.extend_from_slice(&[0x6C, 0x6A, 0x21, AREA]);
    c.extend_from_slice(&[0x20, TEXT, 0x28, 0x02, 0x00, 0x21, LEN, 0x20, AREA, 0x28, 0x02, 0x00, 0x21, USED]);
    c.extend_from_slice(&[0x20, USED, 0x41, 0x04, 0x6A, 0x20, LEN, 0x6A, 0x20, AREA, 0x28, 0x02, 0x04, 0x4B]);
    no(&mut c);
    c.extend_from_slice(&[0x20, AREA, 0x20, USED, 0x41, 0x01, 0x74, 0x6A, 0x22, UNITS]);
    c.extend_from_slice(&[0x41, 0x01, 0x36, 0x02, 0x08, 0x20, UNITS, 0x20, LEN, 0x36, 0x02, 0x0C]);
    c.extend_from_slice(&[0x20, UNITS, 0x41, 0x10, 0x6A, 0x20, TEXT, 0x41]);
    sleb(&mut c, i64::from(super::heap::ELEMENTS));
    c.extend_from_slice(&[0x6A, 0x20, LEN, 0x41, 0x01, 0x74, 0xFC, 0x0A, 0x00, 0x00]);
    c.extend_from_slice(&[0x20, AT, 0x20, USED, 0x36, 0x02, 48]);
    c.extend_from_slice(&[0x20, AREA, 0x20, USED, 0x41, 0x04, 0x6A, 0x20, LEN, 0x6A, 0x36, 0x02, 0x00, 0x0B]);
    // The record: the call (4) and the kind; the key; the place, the uses, the value; the line.
    c.extend_from_slice(&[0x20, AT, 0x20, KIND, 0x41, 16, 0x74, 0x41, 4, 0x72, 0x36, 0x02, 0x00]);
    c.extend_from_slice(&[0x20, AT, 0x20, KEY, 0x36, 0x02, 0x04]);
    for (param, offset) in [(2u8, 8u8), (3, 16), (VALUE, 24)] {
        c.extend_from_slice(&[0x20, AT, 0x20, param, 0x39, 0x03, offset]);
    }
    c.extend_from_slice(&[0x20, AT, 0x20, LINE, 0x36, 0x02, 52]);
    c.extend_from_slice(&[0x20, RING, 0x20, TYPE, 0x41, 0x01, 0x6A, 0x36, 0x02, 0x00, 0x41, 0x01]);
    wasm::Function {
        params: vec![I32, I32, F64, F64, F64, I32, I32],
        results: vec![I32],
        locals: vec![I32, I32, I32, I32, I32, I32, I32, I32],
        code: c,
        export: None,
    }
}
