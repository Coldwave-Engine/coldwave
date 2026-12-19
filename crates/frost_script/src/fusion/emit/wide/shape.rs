//! Four rows at a time. A counted loop over a part's rows is written this way when every
//! row's numbers depend on that row's alone: its body makes locals and writes
//! `part.Column[i]`, out of that part's columns at the same row, numbers that are the same
//! for every row, arithmetic, comparisons, conversions, picks, musl's sine and cosine
//! (`musl.rs`). No other call, no whole-number division, nothing that can stop. The
//! instructions used compute what the one-row instructions compute, to the bit, so each row
//! gets the bits it would have got; the rows a whole four does not cover go one at a time.
//!
//! An `if` is no branch here: both arms are worked out for all four rows, and what an arm
//! writes (a local, a column) is picked row by row by the truth of its condition, the
//! other rows keeping what they had. Nothing an arm may hold can stop or be seen from
//! outside its row, so working it out where the condition does not hold changes nothing.
//! A method folded into the loop that returns from several places is the same: each
//! `return` gives its value to the rows that reach it, which are then out of what follows.
//!
//! One thing may be kept between rows, a sum. Whole numbers added up (`n += ...`,
//! `n -= ...`) wrap, so their order does not matter: four sums side by side, added into
//! the local after the loop. Floats added up are added in the rows' order, one after the
//! other, as the one-row loop adds them, never side by side: only what is added is worked
//! out four at a time. A row an `if` leaves out adds the number that changes nothing: 0
//! of whole numbers, -0 of floats added (`x + -0` is `x` for every `x`, and `-0` for `-0`),
//! +0 of floats taken away.
//!
//! When a loop is not of this shape, [`Writer::widen`] leaves the first thing in its way
//! in `why`, in a game author's words: the export and `frost check` say it for each loop.
//!
//! A `float` or a whole number is four to a vector. A `double` is two to a vector, so
//! four of them are a pair of vectors (the low two rows, the high two). A truth is every
//! bit of its lane set or clear, in lanes as wide as what made it.

use super::super::{kind, Writer};
use super::codes::{binary_code, unary_code};
use super::names::{called, spelled};
use crate::fusion::tree::{vectors, Binary, Expr, Scalar, Type};
use crate::fusion::wasm::{I32, V128};
use crate::fusion::Why;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::fusion::emit) enum Lane {
    F32,
    I32,
    F64,
    /// A truth in four lanes.
    M32,
    /// A truth in two pairs of lanes.
    M64,
}

impl Lane {
    pub(super) fn pair(self) -> bool {
        matches!(self, Lane::F64 | Lane::M64)
    }
}

#[derive(Clone, Copy)]
pub(in crate::fusion::emit) enum Wider {
    /// `float` to `double`.
    Promote,
    /// `int` and `uint` to `double`.
    Signed,
    Unsigned,
    /// A truth to wider lanes.
    Truth,
}

/// How a value of four rows is worked out; for a pair, either half of it.
pub(in crate::fusion::emit) enum Node {
    Load(String),
    /// The four rows' own numbers: the counter, and the three after it.
    Counter,
    /// Four elements of an array or a list from the counter's on: the local that holds
    /// the address of its first element (`arrays.rs`).
    Element(u32),
    /// Locals that hold it: the low half and the high half (the same local for one vector).
    Get(u32, u32),
    One(u32, Box<Node>),
    Two(u32, Box<Node>, Box<Node>),
    /// A shift by a count that is the same for every row, held in a local.
    Shift(u32, Box<Node>, u32),
    /// The first where the truth holds, the second where it does not.
    Pick(Box<Node>, Box<Node>, Box<Node>),
    /// One vector, held in a local, to a pair.
    Wider(Wider, u32),
    /// A pair to one vector: each half through an instruction (or none), then the two
    /// put side by side, taking from each half its lanes of these bytes.
    Narrower(Option<u32>, Box<Node>, [u8; 16]),
    /// Four rows of a column at the rows the loop looked up (`looked.rs`): the local of
    /// the column's address, what a row of it is, the four rows' locals.
    Gather(u32, Scalar, [u32; 4]),
    /// A whole number divided by a number that is never 0 nor -1, lane by lane by the
    /// one-row instruction, which cannot stop for it: the instruction and the number.
    Each(u8, Box<Node>, i32),
}

pub(in crate::fusion::emit) enum Step {
    Hold(u32, Option<u32>, Node),
    Store(String, Node),
    /// Four elements written, of the array whose first element's address is in the local.
    Put(u32, Node),
    /// A list written to four times: its own count of changes goes on by four.
    Changed(u32),
    /// musl's sine and cosine of a pair (`musl.rs`): routine, locals given, sine's, cosine's.
    Turns(u32, (u32, u32), (u32, u32), (u32, u32)),
    /// Floats added up in the rows' order: the local they are added into, the one-row
    /// instruction that adds (or takes away) one, and what is added, held in these locals.
    Fold(u32, u8, Node, u32, Option<u32>),
    /// The rows looked up, first in a turn (`looked.rs`).
    Look(Box<super::looked::Look>),
    /// Four rows written to a column at the rows looked up, as [`Node::Gather`] reads them.
    Scatter(u32, Scalar, [u32; 4], Node),
    /// An `if`'s arm, done in a turn where its truth holds for any of the four rows: where
    /// it holds for none, every step of it leaves each row what it had (`body.rs`).
    When(Truth, Vec<Step>),
}

/// A truth held in locals: its lanes, the low half and the high half.
pub(in crate::fusion::emit) type Truth = (Lane, u32, u32);

/// A method folded into the loop, being read: the locals of what it returns, once a
/// `return` was read; the rows that have returned; whether every row has; and how many
/// `return`s were read.
#[derive(Default)]
pub(in crate::fusion::emit) struct Frame {
    pub(super) result: Option<Truth>,
    pub(super) done: Option<Truth>,
    pub(super) all: bool,
    pub(super) returns: usize,
}

const HALVES: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23];
const EVERY_OTHER: [u8; 16] = [0, 1, 2, 3, 8, 9, 10, 11, 16, 17, 18, 19, 24, 25, 26, 27];

impl Writer<'_> {
    /// Whether a number is the same for every row of the loop and costs nothing to work
    /// out early: no column, no counter, nothing the loop's body changes, no call,
    /// nothing that can stop.
    pub(super) fn same(&self, counter: &str, expr: &Expr) -> bool {
        match expr {
            // A static field's number too: a body of this shape writes none, and reading one
            // never stops.
            Expr::Const(..) | Expr::Kept(..) | Expr::Static(_) => true,
            // What a `ref` points at may be a row the loop writes: read anew for every row.
            Expr::Local(name) => {
                name != counter
                    && !self.wide.contains_key(name)
                    && !self.assigned.contains_key(name)
                    && !matches!(self.value(name), Ok((_, Type::Ref(_))))
            }
            // An object's field is read through its address, which stops the step for none:
            // not worked out early, where a loop of no rows would never have read it.
            Expr::Field(of, _) => {
                self.same(counter, of)
                    && (Self::never_none(of)
                        || self.known_some(of)
                        || !matches!(self.kind_of(of), Ok(Some(Type::Object(_)))))
            }
            Expr::Conv(_, _, of) | Expr::Bits(_, _, of) => self.same(counter, of),
            Expr::Unary(_, _, of) => self.same(counter, of),
            Expr::Binary(op, of, left, right) => {
                !(matches!(op, Binary::Div | Binary::Rem) && kind(*of) == I32)
                    && self.same(counter, left)
                    && self.same(counter, right)
            }
            _ => false,
        }
    }

    /// Nothing, and why: the first thing in a loop's way is what its author is told.
    pub(super) fn no<T>(&mut self, why: impl FnOnce() -> crate::fusion::Said) -> Option<T> {
        if self.why.is_none() {
            self.why = Some(why().into());
        }
        None
    }

    /// False, and why.
    pub(super) fn not(&mut self, why: impl FnOnce() -> crate::fusion::Said) -> bool {
        self.no::<()>(why);
        false
    }

    /// A truth held in locals of its own.
    pub(super) fn kept_truth(&mut self, (lane, node): (Lane, Node)) -> Truth {
        // Always locals of its own: what it was read from may be written before it is used.
        let lo = self.fresh(V128);
        let hi = if lane.pair() { self.fresh(V128) } else { lo };
        self.steps.push(Step::Hold(lo, lane.pair().then_some(hi), node));
        (lane, lo, hi)
    }

    /// The rows two truths both hold for, the second as it is or turned round.
    pub(super) fn both(&mut self, rows: Option<Truth>, (lane, lo, hi): Truth, turned: bool) -> Option<Truth> {
        let mut second = Node::Get(lo, hi);
        if turned {
            second = Node::One(0x4D, Box::new(second));
        }
        let Some((first, a, b)) = rows else { return Some(self.kept_truth((lane, second))) };
        let (lane, left, right) = self.truths((first, Node::Get(a, b)), (lane, second))?;
        Some(self.kept_truth((lane, Node::Two(0x4E, Box::new(left), Box::new(right)))))
    }

    /// What a place holds after it is written under the rows being read: the new value
    /// where they hold, what it held where they do not.
    pub(super) fn masked(&mut self, lane: Lane, new: Node, old: Node) -> Option<Node> {
        let Some((rows, lo, hi)) = self.under else { return Some(new) };
        let truth = self.truth((rows, Node::Get(lo, hi)), if lane.pair() { Lane::M64 } else { Lane::M32 })?;
        Some(Node::Pick(Box::new(new), Box::new(old), Box::new(truth)))
    }

    /// A value held in one local, for what reads it twice.
    fn held(&mut self, lane: Lane, node: Node) -> u32 {
        debug_assert!(!lane.pair());
        if let Node::Get(lo, _) = node {
            return lo;
        }
        let held = self.fresh(V128);
        self.steps.push(Step::Hold(held, None, node));
        held
    }

    /// A truth in lanes of the width asked for.
    pub(super) fn truth(&mut self, (lane, node): (Lane, Node), want: Lane) -> Option<Node> {
        match (lane, want) {
            (Lane::M32, Lane::M32) | (Lane::M64, Lane::M64) => Some(node),
            (Lane::M32, Lane::M64) => {
                let held = self.held(lane, node);
                Some(Node::Wider(Wider::Truth, held))
            }
            (Lane::M64, Lane::M32) => Some(Node::Narrower(None, Box::new(node), EVERY_OTHER)),
            _ => None,
        }
    }

    /// Two truths in lanes of one width: the wider of the two.
    pub(super) fn truths(&mut self, left: (Lane, Node), right: (Lane, Node)) -> Option<(Lane, Node, Node)> {
        let want = if left.0 == Lane::M64 || right.0 == Lane::M64 { Lane::M64 } else { Lane::M32 };
        let left = self.truth(left, want)?;
        let right = self.truth(right, want)?;
        Some((want, left, right))
    }

    /// In machine code's module, a float written in the code that every lane is added to,
    /// taken from, multiplied by or compared with (`holdable`: not 0, nor one `fmov` writes
    /// from its immediate) is spread over the lanes before the loop from its bits as whole
    /// numbers (`i64.const`, `i64x2.splat`: the same bits in every lane, a float's twice in
    /// each 64), which the C stage then holds in a vector register for the loop
    /// (`csharp/constants.rs`). A C compiler otherwise makes it again in the loop at each use,
    /// from a whole-number register (arm64's `dup`). None for any other operand.
    fn held_lanes(&mut self, op: Binary, of: Scalar, operand: &Expr) -> Option<(Lane, Node)> {
        let bits = self.holdable(op, of, operand)?;
        let (lane, spread) = match of {
            Scalar::F64 => (Lane::F64, bits),
            Scalar::F32 => (Lane::F32, (bits & 0xFFFF_FFFF) << 32 | (bits & 0xFFFF_FFFF)),
            _ => return None,
        };
        let (held, start) = (self.fresh(V128), self.code.len());
        self.wide(spread as i64);
        self.simd(0x12);
        self.cut.made.insert(held, self.code[start..].to_vec());
        self.set(held);
        Some((lane, Node::Get(held, held)))
    }

    /// A number the same for every row, spread over the lanes: `expr` worked out, or the
    /// code `written` that makes it. None for a type with no lanes here (a `long`: the
    /// loop goes a row at a time).
    fn spread(&mut self, of: Scalar, expr: &Expr, written: &Option<Vec<u8>>) -> Result<Option<Lane>, String> {
        let (splat, lane) = match of {
            Scalar::I64 | Scalar::U64 | Scalar::Char | vectors!() => return Ok(None),
            Scalar::Bool => (0x11, Lane::M32),
            Scalar::I32 | Scalar::U32 => (0x11, Lane::I32),
            Scalar::F32 => (0x13, Lane::F32),
            Scalar::F64 => (0x14, Lane::F64),
        };
        if of == Scalar::Bool {
            self.whole(0);
        }
        self.number(expr, written)?;
        if of == Scalar::Bool {
            self.op(0x6B);
        }
        self.simd(splat);
        Ok(Some(lane))
    }

    pub(super) fn lanes(
        &mut self,
        counter: &str,
        part: &str,
        expr: &Expr,
    ) -> Result<Option<(Lane, Node)>, String> {
        if self.same(counter, expr) {
            let Some(Type::Scalar(of)) = self.kind_of(expr)? else {
                return Ok(self.no(|| Why::Struct.said(&[])));
            };
            // Worked out once and spread over the rows, before the loop; a number written
            // in the code is one a chunk makes again (`chunks.rs`).
            let held = self.fresh(V128);
            let Some(lane) = self.spread(of, expr, &None)? else {
                return Ok(self.no(|| Why::TypeNoLanes.said(&[spelled(of)])));
            };
            self.set(held);
            if let written @ Some(_) = self.again(expr)? {
                let outer = std::mem::take(&mut self.code);
                self.spread(of, expr, &written)?;
                let made = std::mem::replace(&mut self.code, outer);
                self.cut.made.insert(held, made);
            }
            return Ok(Some((lane, Node::Get(held, held))));
        }
        macro_rules! inner {
            ($e:expr) => {
                match self.lanes(counter, part, $e)? {
                    Some(found) => found,
                    None => return Ok(None),
                }
            };
        }
        macro_rules! inner_of {
            ($e:expr) => {
                match $e {
                    Some(found) => found,
                    None => return Ok(None),
                }
            };
        }
        macro_rules! some {
            ($e:expr) => {
                match $e {
                    Some(found) => found,
                    None => return Ok(self.no(|| called(expr))),
                }
            };
        }
        let one = |op: u32, node: Node| Node::One(op, Box::new(node));
        let two = |op: u32, left: Node, right: Node| Node::Two(op, Box::new(left), Box::new(right));
        Ok(Some(match expr {
            Expr::Local(name) if self.wide.contains_key(name) => {
                let (lane, lo, hi) = self.wide[name];
                (lane, Node::Get(lo, hi))
            }
            Expr::Block(first, Some(value), _) => {
                if !self.wide_block(counter, part, first)? {
                    return Ok(None);
                }
                inner!(value)
            }
            Expr::At(of, name, index) if self.looks.row(index) => inner_of!(self.gathered(of, name)?),
            Expr::At(of, name, index) if of == part && matches!(&**index, Expr::Local(i) if i == counter) => {
                // A list with a length of its own is not a row long: its index is checked.
                if self.part(part)?.lengths.contains_key(name) {
                    return Ok(self.no(|| Why::NotRowLong.said(&[&format!("{part}.{name}")])));
                }
                match self.column(part, name)?.1 {
                    Scalar::F32 => (Lane::F32, Node::Load(name.clone())),
                    Scalar::I32 | Scalar::U32 => (Lane::I32, Node::Load(name.clone())),
                    of => {
                        return Ok(
                            self.no(|| Why::ColumnNoLanes.said(&[&format!("{part}.{name}"), spelled(of)]))
                        );
                    }
                }
            }
            Expr::Local(name) if name == counter => (Lane::I32, Node::Counter),
            Expr::Index(of, at) if matches!(&**at, Expr::Local(i) if i == counter) => {
                let (lane, first, _) = inner_of!(self.rows_at(counter, of)?);
                (lane, Node::Element(first))
            }
            Expr::Body(body, Some(Type::Scalar(_))) => {
                let (rows, frames) = (self.under, self.frames.len());
                self.frames.push(Frame::default());
                let fits = self.wide_block(counter, part, body)?;
                let frame = self.frames.pop().expect("the frame pushed above");
                debug_assert_eq!(self.frames.len(), frames);
                self.under = rows;
                match (fits, frame.result) {
                    (true, Some((lane, lo, hi))) => (lane, Node::Get(lo, hi)),
                    (true, None) => return Ok(self.no(|| Why::FoldedNothing.said(&[]))),
                    _ => return Ok(None),
                }
            }
            Expr::Conv(from, to, of) => {
                let (lane, node) = inner!(of);
                use Scalar::{F32 as S, F64 as D, I32 as I, U32 as U};
                match (from, to) {
                    (I, U) | (U, I) => (lane, node),
                    (S, D) => (Lane::F64, Node::Wider(Wider::Promote, self.held(lane, node))),
                    (I, D) => (Lane::F64, Node::Wider(Wider::Signed, self.held(lane, node))),
                    (U, D) => (Lane::F64, Node::Wider(Wider::Unsigned, self.held(lane, node))),
                    (D, S) => (Lane::F32, Node::Narrower(Some(0x5E), Box::new(node), HALVES)),
                    (D, I) => (Lane::I32, Node::Narrower(Some(0xFC), Box::new(node), HALVES)),
                    (D, U) => (Lane::I32, Node::Narrower(Some(0xFD), Box::new(node), HALVES)),
                    (S, I) => (Lane::I32, one(0xF8, node)),
                    (S, U) => (Lane::I32, one(0xF9, node)),
                    (I, S) => (Lane::F32, one(0xFA, node)),
                    (U, S) => (Lane::F32, one(0xFB, node)),
                    _ => return Ok(self.no(|| called(expr))),
                }
            }
            Expr::Bits(from, to, of) => {
                let (_, node) = inner!(of);
                match (kind(*from), kind(*to)) {
                    (crate::fusion::wasm::F32, I32) => (Lane::I32, node),
                    (I32, crate::fusion::wasm::F32) => (Lane::F32, node),
                    _ => return Ok(self.no(|| called(expr))),
                }
            }
            Expr::Unary(op, _, of) => {
                let (lane, node) = inner!(of);
                let Some(code) = unary_code(*op, lane) else { return Ok(self.no(|| called(expr))) };
                (lane, one(code, node))
            }
            Expr::AndAlso(left, right) | Expr::OrElse(left, right) => {
                // Both sides are worked out for every row: neither can stop or change anything.
                let (left, right) = (inner!(left), inner!(right));
                let (lane, left, right) = some!(self.truths(left, right));
                (lane, two(if matches!(expr, Expr::AndAlso(..)) { 0x4E } else { 0x50 }, left, right))
            }
            Expr::Binary(op @ (Binary::Shl | Binary::Shr | Binary::ShrU), of, left, count)
                if kind(*of) == I32 && self.same(counter, count) =>
            {
                let (_, left) = inner!(left);
                let held = self.fresh(I32);
                self.expr(count)?;
                self.set(held);
                let code = match (op, of) {
                    (Binary::Shl, _) => 0xAB,
                    (Binary::Shr, Scalar::I32) => 0xAC,
                    _ => 0xAD,
                };
                (Lane::I32, Node::Shift(code, Box::new(left), held))
            }
            // Divided by a number written that is not 0 nor -1: no lane can stop.
            Expr::Binary(op @ (Binary::Div | Binary::Rem), of @ (Scalar::I32 | Scalar::U32), left, right)
                if matches!(**right, Expr::Const(_, by) if by as u32 as i32 != 0 && (by as u32 as i32 != -1 || *of == Scalar::U32)) =>
            {
                let Expr::Const(_, by) = **right else { unreachable!() };
                let (_, left) = inner!(left);
                let code = match (op, of) {
                    (Binary::Div, Scalar::I32) => 0x6D,
                    (Binary::Div, _) => 0x6E,
                    (_, Scalar::I32) => 0x6F,
                    _ => 0x70,
                };
                (Lane::I32, Node::Each(code, Box::new(left), by as u32 as i32))
            }
            Expr::Binary(op, of, left, right) => {
                let left = match self.held_lanes(*op, *of, left) {
                    Some(held) => held,
                    None => inner!(left),
                };
                let right = match self.held_lanes(*op, *of, right) {
                    Some(held) => held,
                    None => inner!(right),
                };
                use Binary::{And, Eq, Ne, Or, Xor};
                if *of == Scalar::Bool {
                    let (lane, left, right) = some!(self.truths(left, right));
                    let node = match op {
                        And => two(0x4E, left, right),
                        Or => two(0x50, left, right),
                        Xor | Ne => two(0x51, left, right),
                        Eq => one(0x4D, two(0x51, left, right)),
                        _ => return Ok(self.no(|| called(expr))),
                    };
                    return Ok(Some((lane, node)));
                }
                let Some((lane, code)) = binary_code(*of, *op) else { return Ok(self.no(|| called(expr))) };
                (lane, two(code, left.1, right.1))
            }
            // musl's sine or cosine of a `double`, two rows at a time; no other call.
            Expr::Call(..) => return self.musl_call(counter, part, expr),
            Expr::If(Type::Scalar(of), condition, yes, no) => {
                let (condition, yes, no) = (inner!(condition), inner!(yes), inner!(no));
                let (lane, yes, no) =
                    if *of == Scalar::Bool { some!(self.truths(yes, no)) } else { (yes.0, yes.1, no.1) };
                let condition = some!(self.truth(condition, if lane.pair() { Lane::M64 } else { Lane::M32 }));
                (lane, Node::Pick(Box::new(yes), Box::new(no), Box::new(condition)))
            }
            _ => return Ok(self.no_lanes(expr)),
        }))
    }
}
