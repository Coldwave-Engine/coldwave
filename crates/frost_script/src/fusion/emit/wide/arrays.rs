//! An array's or a list's elements as rows of a loop four rows at a time: `a[i]` read and
//! written at the loop's own counter, beside or in place of a part's columns.
//!
//! No promise is asked of whoever wrote the loop that two names are two memories, and
//! none is needed. What such a loop touches in memory is elements at the counter's index
//! and columns at the counter's row, so:
//!
//! - two names for one array are the same element of it in the same row, and one row's
//!   lanes never read what another row's wrote;
//! - two arrays are two allocations of the arena, which never overlap, and a list's
//!   elements are an array only the list holds;
//! - an element is never an array's or a list's own length, an object's field or a
//!   static field: the arena lays each out apart, so the bound the loop read once and
//!   the array a field named when the loop began are what they were at every row.
//!
//! A span is not taken: two spans may be one array a row apart, which is another row's
//! write in this row's lanes.
//!
//! The array is found once, before the loop, without stopping the step: where the scalar
//! loop would stop (no array, an index past its end) the four-row loop simply does not
//! go, since it runs up to the least of the loop's end and every array's length, and the
//! one-row loop after it stops on the same row and line as it always did.

use super::super::heap::ELEMENTS;
use super::super::{field, Writer};
use super::names::spelled;
use super::shape::Lane;
use crate::fusion::tree::{Expr, Scalar, Type};
use crate::fusion::wasm::{EMPTY, I32};
use crate::fusion::Why;

/// An array or a list a loop goes over: what names it, the locals that hold the address
/// of its first element and how many it has, and for a list the local of the list itself.
pub(in crate::fusion::emit) struct Rows {
    key: String,
    first: u32,
    pub(super) count: u32,
    list: Option<u32>,
    lane: Lane,
}

impl Writer<'_> {
    /// What names an array that is the same one at every row: a local the body does not
    /// write, a field of such a local's object, a static field. With it, the type.
    fn named_rows(&self, counter: &str, of: &Expr) -> Option<(String, Type)> {
        let plain = |name: &str| {
            name != counter
                && !self.wide.contains_key(name)
                && !self.assigned.contains_key(name)
                && !matches!(self.value(name), Ok((_, Type::Ref(_))))
        };
        let key = match of {
            Expr::Local(name) if plain(name) => name.clone(),
            Expr::Field(inner, name) => match &**inner {
                Expr::Local(object) if plain(object) => format!("{object}.{name}"),
                _ => return None,
            },
            Expr::Static(name) => format!("static {name}"),
            _ => return None,
        };
        let kind = self.kind_of(of).ok()??;
        Some((key, kind))
    }

    /// The rows `of[counter]` is one of: its lanes, the local of its first element's
    /// address and, for a list, the list's. None, with why, for what is not taken.
    pub(super) fn rows_at(
        &mut self,
        counter: &str,
        of: &Expr,
    ) -> Result<Option<(Lane, u32, Option<u32>)>, String> {
        let Some((key, kind)) = self.named_rows(counter, of) else {
            return Ok(self.no(|| Why::ArrayMoves.said(&[])));
        };
        if let Some(rows) = self.arrays.iter().find(|rows| rows.key == key) {
            return Ok(Some((rows.lane, rows.first, rows.list)));
        }
        let (listed, element) = match kind {
            Type::Array(element) => (false, *element),
            Type::List(element) => (true, *element),
            Type::Span(_) => {
                return Ok(self.no(|| Why::Spans.said(&[&key])));
            }
            _ => return Ok(self.no(|| Why::NoElements.said(&[&key]))),
        };
        let lane = match element {
            Type::Scalar(Scalar::F32) => Lane::F32,
            Type::Scalar(Scalar::I32 | Scalar::U32) => Lane::I32,
            Type::Scalar(other) => {
                return Ok(self.no(|| Why::HoldsNoLanes.said(&[&key, spelled(other)])));
            }
            _ => return Ok(self.no(|| Why::HoldsObjects.said(&[&key]))),
        };
        // Its address, or none, with no stop: an object that is none has no array.
        let base = self.fresh(I32);
        match of {
            // A field of an object, read through its address; a struct's is a local's.
            Expr::Field(inner, name) if matches!(self.kind_of(inner)?, Some(Type::Object(_))) => {
                let Expr::Local(object) = &**inner else { unreachable!("`named_rows` took it") };
                let (held, class) = match self.value(object)?.clone() {
                    (held, Type::Object(class)) => (held, class),
                    _ => return Ok(self.no(|| Why::NotField.said(&[&key]))),
                };
                let offset = field(self.module, &class, name)?.1;
                self.whole(0);
                self.set(base);
                self.get(held);
                self.open(0x04, EMPTY);
                self.get(held);
                self.memory(true, Scalar::I32, offset);
                self.set(base);
                self.close();
            }
            _ => {
                self.expr(of)?;
                self.set(base);
            }
        }
        // How many it has, and where the first is: nothing of an array that is none.
        let (count, first) = (self.fresh(I32), self.fresh(I32));
        self.whole(0);
        self.set(count);
        self.get(base);
        self.open(0x04, EMPTY);
        self.get(base);
        self.memory(true, Scalar::I32, 0);
        self.set(count);
        self.get(base);
        if listed {
            self.memory(true, Scalar::I32, 4);
        }
        self.whole(ELEMENTS as i32);
        self.op(0x6A);
        self.set(first);
        self.close();
        let list = listed.then_some(base);
        self.arrays.push(Rows { key, first, count, list, lane });
        Ok(Some((lane, first, list)))
    }
}
