//! `try`: a stop that something catches. No exception machinery of WebAssembly's: under
//! wasm2c every `try_table` would be a `setjmp`. A stop is a flag and a branch.
//!
//! ```text
//! (try LINE NAME BODY...)       BODY; then NAME is 0, or the kind of the stop that ended it
//! (throw LINE KIND SAID)        a stop of this kind on this line, saying SAID (a `str`)
//! (rethrow LINE NAME)           what NAME's `try` caught, again: its line, kind and words
//! (leave LINE NAME)             out of NAME's BODY to what follows it, with nothing caught
//! ```
//!
//! - **Inside a `try`'s body** a stop does not trap: it leaves its line, its kind and what
//!   it says in three locals of the `try` and branches to the body's end. Every stop the
//!   emitter writes goes through [`Writer::stop`], so every one is caught: an index past
//!   the end, no object, a division by zero ([`CHECKED`]), a call the engine refused
//!   ([`REFUSED`]: the one stop after the call, `engine.rs`; a text of none handed to the
//!   engine is [`CHECKED`], as .NET's library throws its own for it) and what the script
//!   throws. The arena's and the persistent heap's full
//!   stops are their allocators' own and trap always: .NET has no such exception. So does
//!   the stop of a call's texts past their buffer (`engine.rs`), which .NET does not have.
//! - **A method a `try` calls** runs as its copy (`copies.rs`, named with `~caught`),
//!   in which a stop writes the three into the module's own memory at [`PENDING`] and
//!   returns nothing of note; whoever called a copy looks at [`PENDING`] after the call
//!   and, when it is set, takes it as its own stop: into its `try`'s locals, or back to
//!   its own caller. A method no `try` reaches has no copy and no check, and is byte for
//!   byte what it was.
//! - **What a stop says** crosses with no change to the door: a stop that says something
//!   leaves the address of its words (a `str` of the arena) in the module's memory at
//!   [`SAID`] and adds [`crate::fusion::SAID`] to its line; the player reads the words out
//!   of the memory it lent.
//!
//! - **A method that hands values back** (a `ref` or an `out`, a struct's method that
//!   changes the struct) and that a `try` reaches has a version of its own (`copies.rs`,
//!   `given`, named with `~given`): its body is in a `try`, and when that caught something
//!   it leaves the stop at [`PENDING`] (`Defer`) and returns what it had written, as it
//!   stood; its caller takes the stop up (`Take`), writes back what was handed back, and
//!   only then throws it again. So a `catch` or a `finally` sees what the method wrote
//!   before it threw, as under .NET, where a `ref` is the caller's own place.
//!
//! [`PENDING`] is nothing but while a copy returns to its caller: every way it is set is
//! followed by the caller's look, which clears it or hands it on, with no instruction
//! between that could trap.
use super::*;
use crate::fusion::tree::{Builtin, CHECKED, REFUSED};

/// Where a stop on its way back to a `try` is, in the module's own 64 KiB below the
/// engine's buffers (`engine.rs`, from 64): its line (none when 0), its kind.
const PENDING: i32 = 32;
const KIND: i32 = 36;
/// Where the address of what a stop says is: for a stop on its way, and for the player
/// once the step has stopped.
const SAID: i32 = crate::fusion::SAID_AT as i32;

/// A `try` being written: how deep its body's block is, and its three locals.
#[derive(Clone, Copy)]
pub(super) struct Try {
    out: u32,
    kind: u32,
    line: u32,
    said: u32,
}

/// A number of a stop: written in the code, or in a local.
#[derive(Clone, Copy)]
enum From {
    Is(i32),
    In(u32),
}

impl<'a> Writer<'a> {
    fn from(&mut self, from: From) {
        match from {
            From::Is(value) => self.whole(value),
            From::In(local) => self.get(local),
        }
    }

    fn word(&mut self, at: i32, value: impl FnOnce(&mut Self)) {
        self.whole(at);
        value(self);
        self.memory(false, Scalar::I32, 0);
    }

    /// A stop of Fusion's own checks on the line being written, or of the engine's when
    /// it is the engine refusing a call.
    pub(super) fn checked(&mut self) {
        let kind = if self.refusing { REFUSED } else { CHECKED };
        self.raise(From::Is(self.line as i32), From::Is(kind as i32), None);
    }

    /// A stop: to the `try` it is in, else back to the caller of a copy, else the trap.
    fn raise(&mut self, line: From, kind: From, said: Option<u32>) {
        if let Some(Try { out, kind: to, line: at, said: words }) = self.tries.last().copied() {
            self.from(line);
            self.set(at);
            self.from(kind);
            self.set(to);
            match said {
                Some(said) => self.get(said),
                None => self.whole(0),
            }
            self.set(words);
            self.jump(0x0C, out);
        } else if self.copy {
            self.word(PENDING, |w| w.from(line));
            self.word(KIND, |w| w.from(kind));
            self.word(SAID, |w| match said {
                Some(said) => w.get(said),
                None => w.whole(0),
            });
            self.back();
        } else {
            if let Some(said) = said {
                self.word(SAID, |w| w.get(said));
            }
            // The engine's refusal says so on its line, for the host to say its sentence.
            let refused = crate::fusion::ENGINE_REFUSED as i32;
            match (line, kind) {
                (From::Is(line), From::Is(kind)) if kind == REFUSED as i32 => self.whole(line | refused),
                (line, From::In(kind)) => {
                    self.from(line);
                    self.get(kind);
                    self.whole(REFUSED as i32);
                    self.op(0x46);
                    self.whole(refused.trailing_zeros() as i32);
                    self.op(0x74);
                    self.op(0x72);
                }
                (line, _) => self.from(line),
            }
            self.code.extend_from_slice(&[0x24, 0x00, 0x00]);
        }
    }

    /// Returns from a copy with a stop on its way: what it gives is never read.
    fn back(&mut self) {
        for kind in self.results.clone() {
            match kind {
                I32 => self.whole(0),
                I64 => self.wide(0),
                F32 => {
                    self.op(0x43);
                    self.code.extend_from_slice(&[0; 4]);
                }
                _ => {
                    self.op(0x44);
                    self.code.extend_from_slice(&[0; 8]);
                }
            }
        }
        self.shallower();
        self.op(0x0F);
    }

    /// After a call of a copy: a stop on its way is this method's own now.
    pub(super) fn called(&mut self, name: &str) -> Result<(), String> {
        // A method that gives back what it had written leaves its stop for `Take`.
        if !name.ends_with(crate::fusion::copies::CAUGHT) || name.contains(crate::fusion::copies::GIVEN) {
            return Ok(());
        }
        self.whole(PENDING);
        self.memory(true, Scalar::I32, 0);
        self.open(0x04, EMPTY);
        if let Some(Try { out, kind, line, said }) = self.tries.last().copied() {
            for (from, to) in [(PENDING, line), (KIND, kind), (SAID, said)] {
                self.whole(from);
                self.memory(true, Scalar::I32, 0);
                self.set(to);
            }
            self.word(PENDING, |w| w.whole(0));
            self.jump(0x0C, out);
        } else if self.copy {
            self.back();
        } else {
            return Err(
                "a copy that gives its stop back is called outside a `try`; this is a fault of the engine's"
                    .to_owned(),
            );
        }
        self.close();
        Ok(())
    }

    pub(super) fn caught(&mut self, what: Builtin, given: &[Expr]) -> Result<(), String> {
        match (what, given) {
            (Builtin::Try, [Expr::Local(name), Expr::Block(body, None, None)]) => {
                let (kind, line, said) = (self.fresh(I32), self.fresh(I32), self.fresh(I32));
                self.values.insert(name.clone(), (kind, Type::Scalar(Scalar::I32)));
                self.named(name, &Type::Scalar(Scalar::I32), None)?;
                // What the body learns it may not have got to (`sure.rs`).
                let known = self.sure.clone();
                let out = self.depth + 1;
                self.caught.insert(name.clone(), (line, said, out));
                // In a loop it runs again: nothing is caught until something is.
                self.whole(0);
                self.set(kind);
                self.open(0x02, EMPTY);
                self.tries.push(Try { out, kind, line, said });
                let outer = self.line;
                let written = self.block(body);
                self.tries.pop();
                written?;
                self.sure.only(&known);
                self.close();
                self.line = outer;
            }
            (Builtin::Throw, [Expr::Const(Scalar::I32, kind), said @ ..]) => {
                let kind = From::Is(*kind as u32 as i32);
                match said {
                    [] => self.raise(From::Is(self.line as i32), kind, None),
                    [said] => {
                        if self.kind_of(said)? != Some(Type::Str) {
                            return Err("what a `throw` says is a `str`".to_owned());
                        }
                        self.expr(said)?;
                        let words = self.fresh(I32);
                        self.set(words);
                        self.raise(From::Is((self.line | crate::fusion::SAID) as i32), kind, Some(words));
                    }
                    _ => return Err("a `throw` says one thing or nothing".to_owned()),
                }
            }
            (Builtin::Rethrow, [Expr::Local(name)]) => {
                let kind = self.value(name)?.0;
                let (line, said, _) =
                    *self.caught.get(name).ok_or_else(|| format!("`{name}` is not what a `try` caught"))?;
                self.raise(From::In(line), From::In(kind), Some(said));
            }
            // What the `try` caught, on its way to the caller: nothing when it caught nothing.
            (Builtin::Defer, [Expr::Local(name)]) => {
                let kind = self.value(name)?.0;
                let (line, said, _) =
                    *self.caught.get(name).ok_or_else(|| format!("`{name}` is not what a `try` caught"))?;
                self.word(PENDING, |w| {
                    w.get(line);
                    w.whole(0);
                    w.get(kind);
                    w.op(0x1B);
                });
                self.word(KIND, |w| w.get(kind));
                self.word(SAID, |w| w.get(said));
            }
            // The stop a method called left on its way, as a `try`'s: its kind in `name`
            // (0 for none), its line and its words where `rethrow` finds them.
            (Builtin::Take, [Expr::Local(name)]) => {
                let (kind, line, said) = (self.fresh(I32), self.fresh(I32), self.fresh(I32));
                self.values.insert(name.clone(), (kind, Type::Scalar(Scalar::I32)));
                self.caught.insert(name.clone(), (line, said, u32::MAX));
                for (from, to) in [(PENDING, line), (SAID, said)] {
                    self.whole(from);
                    self.memory(true, Scalar::I32, 0);
                    self.set(to);
                }
                self.whole(KIND);
                self.memory(true, Scalar::I32, 0);
                self.whole(0);
                self.get(line);
                self.op(0x1B);
                self.set(kind);
                self.word(PENDING, |w| w.whole(0));
            }
            (Builtin::Leave, [Expr::Local(name)]) => {
                let inside =
                    self.caught.get(name).filter(|(_, _, out)| self.tries.iter().any(|one| one.out == *out));
                let out = inside.ok_or_else(|| format!("a `leave` outside the `try` it names, `{name}`"))?.2;
                self.jump(0x0C, out);
            }
            _ => {
                return Err(
                    "this `try`, `throw`, `rethrow` or `leave` is not as the reader makes one".to_owned()
                )
            }
        }
        Ok(())
    }
}
