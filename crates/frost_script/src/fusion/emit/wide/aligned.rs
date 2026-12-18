//! The twin of a lookup whose rows are the loop's own moved on by one number, and the reads
//! and writes of another part's columns at the rows looked up (`looked.rs`).
//!
//! When the lookup is the engine's own `Row` of a `Slot` or of a `Thing` of the loop's part
//! (its trees are the generator's, [`SLOT`] and [`THING`]), the four-row loop first reads,
//! four rows at a time, whether every row it will do looks up row `i + c`, one `c` for all:
//! every slot inside the lists it is read from, the row it names `i + c` and inside every
//! column the loop reaches there, and for a thing the same count of uses in both parts'
//! lists (and `c` 0 where the part is the loop's own under another name). That is the
//! lookup's own arithmetic, exactly, so where it holds each row finds row `i + c` as the
//! one-row loop would and stops nowhere for it; the turns then read and write the other
//! part's columns four rows in a row, one load and one store, with no lookup and no test.
//! Where any row is not so, the loop is the lookup's, turn by turn. Nothing is asked of the
//! world's lists: they are read, and what they say decides.

use super::super::Writer;
use super::looked::shaped;
use super::shape::{Node, Step};
use crate::fusion::tree::{Expr, Scalar};
use crate::fusion::wasm::{EMPTY, I32, V128};

/// `q.Row(p.Slot(i))` as the generator writes it, folded: `p0` is the loop's part, `p1` the other.
const SLOT: &str = r##"Block([Let(0, "l1", Scalar(I32), Block([Let(0, "l0", Scalar(I32), Local("#lane"))], Some(At("p0", "SlotOfRow", Local("l0"))), Some(Scalar(I32))))], Some(If(Scalar(I32), Binary(Lt, U32, Conv(I32, U32, Local("l1")), Conv(I32, U32, Len("p1", "RowOfSlot"))), At("p1", "RowOfSlot", Local("l1")), Const(I32, 4294967295))), Some(Scalar(I32)))"##;
/// `q.Row(p.Thing(i))`.
const THING: &str = r##"Block([Let(0, "l2", Struct("Thing"), Block([Let(0, "l0", Scalar(I32), Local("#lane")), Let(0, "l1", Scalar(I32), At("p0", "SlotOfRow", Local("l0")))], Some(New("Thing", [("Place", Binary(Add, I32, Local("l1"), Const(I32, 1))), ("Uses", At("p0", "UsesOfSlot", Local("l1")))])), Some(Struct("Thing")))), Let(0, "l3", Scalar(I32), Binary(Sub, I32, Field(Local("l2"), "Place"), Const(I32, 1)))], Some(If(Scalar(I32), AndAlso(Binary(Lt, U32, Conv(I32, U32, Local("l3")), Conv(I32, U32, Len("p1", "RowOfSlot"))), Binary(Eq, I32, At("p1", "UsesOfSlot", Local("l3")), Field(Local("l2"), "Uses"))), At("p1", "RowOfSlot", Local("l3")), Const(I32, 4294967295))), Some(Scalar(I32)))"##;

/// The lists such a lookup reads, by the locals of their addresses and lengths: the loop's
/// part's slots, the other part's rows and its length, and for a thing each part's uses.
#[derive(Clone)]
pub(in crate::fusion::emit) struct Shape {
    slots: u32,
    rows: u32,
    length: u32,
    uses: Option<[u32; 4]>,
}

impl Writer<'_> {
    /// The shape of a lookup in a loop over `part`'s rows, if it is the engine's own.
    pub(super) fn shape(&self, part: &str, value: &Expr) -> Option<Shape> {
        let (said, parts) = shaped(value);
        let (p, q) = match &parts[..] {
            [p] => (p, p),
            [p, q] => (p, q),
            _ => return None,
        };
        let one =
            |shape: &str| if parts.len() == 1 { shape.replace("\"p1\"", "\"p0\"") } else { shape.to_owned() };
        let thing = match said {
            said if said == one(SLOT) => false,
            said if said == one(THING) => true,
            _ => return None,
        };
        let list = |of: &str, name: &str| -> Option<(u32, u32)> {
            let columns = self.part(of).ok()?;
            Some((columns.fields.get(name)?.0, *columns.lengths.get(name).unwrap_or(&columns.rows)))
        };
        let (slots, _) = list(p, "SlotOfRow").filter(|_| p == part)?;
        let (rows, length) = list(q, "RowOfSlot")?;
        let uses = match thing {
            true => {
                let ((from, of), (to, at)) = (list(p, "UsesOfSlot")?, list(q, "UsesOfSlot")?);
                Some([from, of, to, at])
            }
            false => None,
        };
        Some(Shape { slots, rows, length, uses })
    }

    /// The turns of a four-row loop from `i` to `last`: for a loop whose lookup has a known
    /// shape, the twin where every row was found to be its own moved on, else the lookup's.
    pub(in crate::fusion::emit) fn turned_looked(
        &mut self,
        i: u32,
        last: u32,
        part: &str,
        body: &[Step],
    ) -> Result<(), String> {
        let shaped = body.iter().find_map(|step| match step {
            Step::Look(look) => look.shape.clone().map(|shape| (shape, look.bounds.clone(), look.shared)),
            _ => None,
        });
        let Some((shape, bounds, shared)) = shaped else { return self.turned(i, last, part, body) };
        let (aligned, by) = self.aligned(i, last, &shape, &bounds, shared);
        self.get(aligned);
        self.open(0x04, EMPTY);
        self.looks.by = Some(by);
        let twin = self.turned(i, last, part, body);
        self.looks.by = None;
        twin?;
        self.op(0x05);
        self.turned(i, last, part, body)?;
        self.close();
        Ok(())
    }

    /// Whether every row from `i` up to `last` looks up row `i + c`: the local of the answer,
    /// and of `c`. Every read is inside its list, covered where the loop read its last byte.
    fn aligned(&mut self, i: u32, last: u32, shape: &Shape, bounds: &[u32], shared: u32) -> (u32, u32) {
        let (ok, by, k, slot) = (self.fresh(I32), self.fresh(I32), self.fresh(I32), self.fresh(I32));
        let (slots, rows) = (self.fresh(V128), self.fresh(V128));
        let covered = self.passes.covered;
        self.whole(0);
        self.set(ok);
        self.whole(0);
        self.set(by);
        self.get(i);
        self.get(last);
        self.op(0x48);
        self.open(0x04, EMPTY);
        // The first row's row, less the row: `c`.
        self.listed(shape.slots, i, covered);
        self.set(slot);
        self.get(slot);
        self.get(shape.length);
        self.op(0x49);
        self.open(0x04, EMPTY);
        self.listed(shape.rows, slot, covered);
        self.get(i);
        self.op(0x6B);
        self.set(by);
        self.whole(1);
        self.set(ok);
        self.close();
        self.get(i);
        self.set(k);
        let out = self.open(0x02, EMPTY);
        let top = self.open(0x03, EMPTY);
        self.get(k);
        self.get(last);
        self.op(0x4E);
        self.get(ok);
        self.op(0x45);
        self.op(0x72);
        self.jump(0x0D, out);
        // Four rows' slots, each inside every list it is read from.
        self.get(shape.slots);
        self.get(k);
        self.whole(2);
        self.op(0x74);
        self.op(0x6A);
        self.access(true, Scalar::I32x4, 0, covered);
        self.set(slots);
        let mut lengths = vec![shape.length];
        if let Some([_, of, _, at]) = shape.uses {
            lengths.extend([of, at]);
        }
        self.whole(-1);
        self.simd(0x11);
        for length in lengths {
            self.get(slots);
            self.get(length);
            self.simd(0x11);
            self.simd(0x3A);
            self.simd(0x4E);
        }
        self.simd(0xA3);
        self.set(ok);
        self.get(ok);
        self.open(0x04, EMPTY);
        // Each row's row is its own moved on by `c`, inside what the loop reaches there.
        self.lanes_at(shape.rows, slots, covered);
        self.set(rows);
        self.get(rows);
        self.get(k);
        self.get(by);
        self.op(0x6A);
        self.simd(0x11);
        self.simd(0x0C);
        for lane in 0..4u32 {
            self.code.extend_from_slice(&lane.to_le_bytes());
        }
        self.simd(0xAE);
        self.simd(0x37);
        for bound in bounds {
            self.get(rows);
            self.get(*bound);
            self.simd(0x11);
            self.simd(0x3A);
            self.simd(0x4E);
        }
        // A thing's: used as often by both parts' lists.
        if let Some([from, _, to, _]) = shape.uses {
            self.lanes_at(from, slots, covered);
            self.lanes_at(to, slots, covered);
            self.simd(0x37);
            self.simd(0x4E);
        }
        self.simd(0xA3);
        self.set(ok);
        self.close();
        self.get(k);
        self.whole(4);
        self.op(0x6A);
        self.set(k);
        self.jump(0x0C, top);
        self.close();
        self.close();
        // The loop's own part under another name: each row its own.
        self.get(ok);
        self.get(by);
        self.op(0x45);
        self.get(shared);
        self.op(0x45);
        self.op(0x72);
        self.op(0x71);
        self.set(ok);
        self.close();
        (ok, by)
    }

    /// The element of the list at `pointer` at the index in the local `at`.
    fn listed(&mut self, pointer: u32, at: u32, covered: bool) {
        self.get(pointer);
        self.get(at);
        self.whole(2);
        self.op(0x74);
        self.op(0x6A);
        self.access(true, Scalar::I32, 0, covered);
    }

    /// Four elements of the list at `pointer`, at the four indices of the vector in `at`.
    fn lanes_at(&mut self, pointer: u32, at: u32, covered: bool) {
        for lane in 0..4u8 {
            self.get(pointer);
            self.get(at);
            self.simd(0x1B);
            self.op(lane);
            self.whole(2);
            self.op(0x74);
            self.op(0x6A);
            self.access(true, Scalar::I32, 0, covered);
            match lane {
                0 => self.simd(0x11),
                _ => {
                    self.simd(0x1C);
                    self.op(lane);
                }
            }
        }
    }

    /// The address of the column at `pointer` at row `i + by`.
    fn moved_on(&mut self, i: u32, pointer: u32, by: u32) {
        self.get(pointer);
        self.get(i);
        self.whole((self.ahead) as i32);
        self.op(0x6A);
        self.get(by);
        self.op(0x6A);
        self.whole(2);
        self.op(0x74);
        self.op(0x6A);
    }

    /// Four rows of the column at `pointer`, at the rows looked up: four loads, three inserts.
    pub(super) fn gather(&mut self, i: u32, pointer: u32, element: Scalar, rows: [u32; 4]) {
        if let Some(by) = self.looks.by {
            self.moved_on(i, pointer, by);
            self.access(true, Scalar::F32x4, 0, self.passes.covered);
            return;
        }
        let (splat, replace) = if element == Scalar::F32 { (0x13, 0x20) } else { (0x11, 0x1C) };
        for (lane, row) in (0..).zip(rows) {
            self.row_address(pointer, row);
            self.access(true, element, 0, self.passes.covered);
            match lane {
                0 => self.simd(splat),
                _ => {
                    self.simd(replace);
                    self.op(lane);
                }
            }
        }
    }

    /// The four lanes of `node` written at the rows looked up, in the rows' order.
    pub(super) fn scatter(
        &mut self,
        i: u32,
        part: &str,
        (pointer, element, rows): (u32, Scalar, [u32; 4]),
        node: &Node,
    ) -> Result<(), String> {
        if let Some(by) = self.looks.by {
            self.moved_on(i, pointer, by);
            self.node(i, part, node, false)?;
            self.access(false, Scalar::F32x4, 0, self.passes.covered);
            return Ok(());
        }
        let held = self.fresh(V128);
        self.node(i, part, node, false)?;
        self.set(held);
        for (lane, row) in (0..).zip(rows) {
            self.row_address(pointer, row);
            self.get(held);
            self.simd(if element == Scalar::F32 { 0x1F } else { 0x1B });
            self.op(lane);
            self.access(false, element, 0, self.passes.covered);
        }
        Ok(())
    }

    /// A whole number divided lane by lane by the one-row instruction `op`, by `by`.
    pub(super) fn by_lane(
        &mut self,
        i: u32,
        part: &str,
        (op, of, by): (u8, &Node, i32),
        high: bool,
    ) -> Result<(), String> {
        let held = self.fresh(V128);
        self.node(i, part, of, high)?;
        self.set(held);
        for lane in 0..4u8 {
            self.get(held);
            self.simd(0x1B);
            self.op(lane);
            self.whole(by);
            self.op(op);
            match lane {
                0 => self.simd(0x11),
                _ => {
                    self.simd(0x1C);
                    self.op(lane);
                }
            }
        }
        Ok(())
    }
}
