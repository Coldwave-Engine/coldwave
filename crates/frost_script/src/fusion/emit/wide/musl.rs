//! musl's sine and cosine of a `double` four rows at a time: each pair of rows through the
//! routine of two lanes the module is given for it (`src/fusion/lanes.ir`), which gives each
//! row the bits the one-row routines give it, and gives the sine and the cosine together.
use super::super::Writer;
use super::names::called;
use super::shape::{Lane, Node, Step, Truth};
use crate::fusion::tree::{Arg, Expr};
use crate::fusion::wasm::V128;
use std::collections::HashMap;

/// A sine and cosine worked out: of what, under which rows, and the locals of each.
type Known = (Expr, Option<Truth>, (u32, u32), (u32, u32));

/// The sines and cosines a loop four rows at a time has worked out, until a statement
/// writes something (`body.rs`).
#[derive(Default)]
pub(in crate::fusion::emit) struct Turns {
    known: Vec<Known>,
    /// Locals a `let` made a copy of another, as a method folded in names what it is given.
    copies: HashMap<String, Expr>,
}

impl Turns {
    pub(super) fn clear(&mut self) {
        self.known.clear();
        self.copies.clear();
    }

    /// A `let` of the loop's: a copy of another local is the same number until a write.
    pub(super) fn named(&mut self, name: &str, value: &Expr) {
        if let Expr::Local(_) = value {
            self.copies.insert(name.to_owned(), value.clone());
        }
    }

    /// What a number is a copy of, however many copies on.
    fn source<'e>(&'e self, of: &'e Expr) -> &'e Expr {
        match of {
            Expr::Local(name) => self.copies.get(name).map_or(of, |copied| self.source(copied)),
            _ => of,
        }
    }
}

impl Writer<'_> {
    /// A call of musl's sine or cosine (`crate::fusion::lanes_of`), as four rows. The sine
    /// and the cosine of one number under the same rows are worked out once. A row an `if` leaves out asks of 0, so a lane
    /// the routine hands to the one-row `RemPio2` (which may take from the step's arena) is
    /// only ever a row's that the one-row loop asks it of too.
    pub(super) fn musl_call(
        &mut self,
        counter: &str,
        part: &str,
        call: &Expr,
    ) -> Result<Option<(Lane, Node)>, String> {
        let Expr::Call(name, given) = call else { return Ok(self.no(|| called(call))) };
        let (Some((routine, cosine)), [Arg::Value(of)]) = (crate::fusion::lanes_of(name), &given[..]) else {
            return Ok(self.no(|| called(call)));
        };
        let source = self.turns.source(of).clone();
        let known =
            self.turns.known.iter().find(|(asked, under, ..)| *asked == source && *under == self.under);
        let (sine, cosines) = match known {
            Some(&(_, _, sine, cosines)) => (sine, cosines),
            None => {
                let Some((Lane::F64, node)) = self.lanes(counter, part, of)? else {
                    return Ok(self.no(|| called(call)));
                };
                let node = match self.under {
                    Some((rows, lo, hi)) => match self.truth((rows, Node::Get(lo, hi)), Lane::M64) {
                        Some(truth) => Node::Two(0x4E, Box::new(node), Box::new(truth)),
                        None => return Ok(self.no(|| called(call))),
                    },
                    None => node,
                };
                // A routine the module has not yet is asked for, and the module written again
                // with it (`emit/again.rs`): until then the call is of nothing.
                let at = match self.index.get(&routine) {
                    Some(&at) => at as u32 + self.base,
                    None => {
                        self.routines.push(routine);
                        u32::MAX
                    }
                };
                let [x, xx, s, ss, c, cc] = [(); 6].map(|()| self.fresh(V128));
                self.steps.push(Step::Hold(x, Some(xx), node));
                self.steps.push(Step::Turns(at, (x, xx), (s, ss), (c, cc)));
                self.turns.known.push((source, self.under, (s, ss), (c, cc)));
                ((s, ss), (c, cc))
            }
        };
        let (lo, hi) = if cosine { cosines } else { sine };
        Ok(Some((Lane::F64, Node::Get(lo, hi))))
    }
}
