//! Checks proved away (docs/fusion-native.md, "The optimiser"): what is known of a
//! method's locals at the place being written, so that an index its loop keeps inside the
//! array, the list or the span is not compared with the length again, and an address
//! already found not to be none is not compared with none again.
//!
//! Every fact is about locals alone, and a local changes in three ways only, all of them
//! in the trees: it is named (`let`, a loop's counter, a `foreach`'s element, a `try`'s
//! name), it is written (`set`), or the method ends. A `ref` is never to a local
//! (`escape.rs`), so nothing else writes one, whatever is called. So:
//!
//! - a fact is let go of ([`Sure::forget`]) where its local is named or written;
//! - a fact made before a loop is let go of as the loop is entered if anything in the
//!   loop names or writes its local ([`Writer::entering`]): the write comes later in the
//!   text and earlier in the next turn;
//! - a fact made where the code may not have run (an arm of an `if`, the right of `&&`,
//!   a loop's body, a `try`'s body, a folded method that may `return` early) is let go
//!   of where that ends ([`Sure::only`]): only what was known before it, and is still,
//!   is known after it.
//!
//! What is left is true whenever the place being written is reached, on every path: the
//! trees have no jump but out of a block (`break`, `continue`, `return`, a stop), and
//! none into one.
//!
//! The facts:
//!
//! - **not none**: the local was made by `new` here, or was compared with none here (and
//!   the step went on). Its value is the same address since.
//! - **as long as**: the local is an array made by `new T[n]` with `n` a local or a
//!   written number, and neither was named or written since. An array's length never
//!   changes, so only the locals can part.
//! - **reached**: a checked load or store of a thing's place (an object's field, an
//!   element of an array or a span, the state the script keeps, a static field) has
//!   ended this far from the address of the thing. The thing is known by the locals that
//!   find it (the object's, the array's and the index's), so a later access of it, through
//!   whichever local its address is in then, ends at or below that end and is covered: it
//!   is marked (`csharp/covered.rs`). An element reached so was found inside its array
//!   too, and the array not none: its index is not compared again either.
//! - **inside**: the local is the counter of the counted loop being written, which goes
//!   from a written number not below zero up to, and not reaching, a bound read once: the
//!   array's, the span's or the list's own length, or a local or a number an array is
//!   known to be as long as (or longer). The body does not write the counter (the walk
//!   says so and `rebinds` holds it again) nor the array's local. An array's and a span's
//!   length does not change. A list's count can: so for a list the body must have nothing
//!   that could make it shorter, which is `Clear`, `RemoveAt`, or any call of a method
//!   (it may reach the list by another name). `Add` only makes it longer, and the list's
//!   array is read again at every use.
//! - **a column's rows** (machine code alone, `stops.rs`'s `cover` and `cover_rows`): in
//!   the body of a counted loop (`for`), an element of a part's column at a row known
//!   inside the part's rows (the loop's counter, which `inside` keeps, or a row the step
//!   has compared with the rows just before the access and gone on) is marked covered, and
//!   before the loop, once `i < end` says it is entered, each such column of a part with
//!   rows has its last byte read, checked. What that rests on: a column's address and its
//!   part's row count are parameters of the function, which nothing in it writes (a call,
//!   one that crosses to the engine too, cannot change a parameter of its caller; the
//!   engine lends a step's columns once, before it, at addresses that are numbers in the
//!   memory, never moved); the memory is one stretch from address 0 that a call never makes
//!   shorter (it may grow); so a row below the count read before the loop ends at or before
//!   the byte read then, whatever the body did since. A loop not entered reads nothing. The
//!   read stops the step only where the column lies outside the memory, which is the host's
//!   error and never the game's, and it stops it as wasm2c's check of the access would
//!   have: the same out-of-memory stop. Not in a chunk's function (another function), not
//!   a column of one-byte elements (never marked), not a list's column with its own count.
//!
//! - **a part's rows at most** (`stops.rs`, `rows_over`): the local is not above the row
//!   count of a part: `int some = body.Rows < 20000 ? body.Rows : 20000`. A counted loop up
//!   to it is inside those rows.
//! - **below**: the local is a whole number below (as unsigned numbers) another local's
//!   value or a written number: an index the step compared with it and went on past, or a
//!   counted loop's counter from a written number not below zero up to it, the body
//!   writing neither. An index of an array known to be as long as a local (or a number) is
//!   compared with that local, not with the length read from memory, and is then inside
//!   every array known to be as long, not none: `xs[j]` then `ys[j]` compare once.
//! - **a remainder by the length**: `a[x % a.Length]` of unsigned numbers, where the index
//!   only reads and `a` is written the same both times, is inside `a`
//!   ([`Writer::remainder_of`]): a hash table's bucket. It is the one fact that is not
//!   about locals: it is read off the index itself, and holds for that access alone.
//! - **an array's whole** (machine code alone, `read_whole`): right after `a = new T[n]`,
//!   one checked read of the array's last byte (its elements' end, summed in 64 bits). An
//!   element of `a` at an index known **below** `n` (a local) or at a written number below
//!   it is then covered, while `a` and `n` are not named or written: the elements are
//!   inside the stretch that read reached, and the memory, one stretch from address 0 that
//!   a call never makes shorter, still has it. What rests on locals alone: the length read
//!   from memory is never trusted for it, as the read cannot stop a step the access would
//!   not (the array was made whole in the memory, by the arena or the persistent heap).
//!
//! - **sized** (`sized.rs`): an array's local that is none or as long as a local `n`
//!   wherever a statement begins, by every write of either in the whole method. For it
//!   "as long as `n`" and, in machine code's module, "an array's whole" are known from the
//!   method's start and never let go of: a loop that makes the table larger does not cost
//!   the loop its proofs. Whether it is none is asked as of any array.
//! - **another name**: a local named with another local's value is not none, as long and
//!   reached whole as the other is known to be: the same address.
//! - **a remainder by a length, kept**: a local named with `x % n` of unsigned numbers,
//!   `n` a local or the length of an array known as long as one, is below it (a remainder
//!   by zero stops the step).
//! - **a walk's own test**: in the body of `while ((uint)i < (uint)a.Length)` (or `< n`),
//!   `i` is below what it was compared with, until it is written: the test is the index's
//!   compare, made once.
//!
//! The idea of proving an index from the loop's own bounds, and a reference from an
//! earlier use, is NetWasm's (`Analysis/Arrays/ArrayBoundsCheckEliminationPlanner.cs`,
//! `Analysis/NullChecks/`; its Community License: nothing of it is copied). There it is a
//! proof over a graph of blocks; here the trees are still the C#'s own shape, so it is a
//! walk in the order the code is written.
use super::layout::size_align;
use super::stmt::{inside, rebinds};
use super::*;
use crate::fusion::tree::Builtin;

/// Which check a count is of, for a test that measures (`tests/fusion_oracle/speed.rs`).
#[derive(Clone, Copy)]
pub(super) enum Check {
    /// An index compared with a length, and one that was proved and not compared.
    Index,
    IndexProved,
    /// An address compared with none, and one that was known and not compared.
    None,
    NoneProved,
    /// A divisor compared with zero.
    Division,
}

#[cfg(test)]
thread_local! {
    /// How many checks of each kind the modules made on this thread have: a test's.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    pub static CHECKS: std::cell::Cell<[u32; 5]> = const { std::cell::Cell::new([0; 5]) };
}

/// One more check of this kind was written, or proved: counted for a test, and nothing
/// in a build that is not one.
pub(super) fn count(_check: Check) {
    #[cfg(test)]
    CHECKS.with(|checks| {
        let mut all = checks.get();
        all[_check as usize] += 1;
        checks.set(all);
    });
}

/// The thing a place in memory is of, by the locals that find it: what a local's address
/// is of (an object, or what a `ref` stands for), an element of an array or a span by its
/// index, the state the script keeps, the static fields (whose address is the area's,
/// which no method changes).
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Of {
    At(String),
    Element(String, Long),
    State(String),
    Statics,
}

impl Of {
    pub(super) fn names(&self) -> impl Iterator<Item = &String> {
        let (thing, index) = match self {
            Of::At(name) | Of::State(name) => (Some(name), None),
            Of::Element(array, Long::Local(index)) => (Some(array), Some(index)),
            Of::Element(array, Long::Is(_)) => (Some(array), None),
            Of::Statics => (None, None),
        };
        thing.into_iter().chain(index)
    }
}

/// A place's thing, and where the thing ends, from the address the place is reached by.
#[derive(Clone)]
pub(super) struct Reach {
    pub(super) of: Of,
    pub(super) end: u32,
}

/// How far a thing has been reached, and the first accesses of it (by their number in
/// the method) a read of the thing's last byte would have reached it from.
#[derive(Clone)]
struct Reached {
    of: Of,
    end: u32,
    firsts: Vec<u32>,
}

/// A method's first accesses of a thing, numbered as they are written: which ones a later
/// access wanted to have reached the thing's end ([`Writer::reaching`]). A method in which
/// some did is written again, and each of those reads the thing's last byte first.
#[derive(Default)]
pub(super) struct Firsts {
    pub(super) seen: u32,
    pub(super) wanted: Vec<u32>,
    pub(super) reading: Vec<u32>,
    /// In a counted loop's body: each column read or written there at a row known inside
    /// its part, which the loop reads the last byte of before it is entered (`stops.rs`,
    /// `cover`): the column's address's local, its part's rows' local, its element's shift.
    pub(super) columned: Option<Vec<(u32, u32, u32)>>,
}

/// What an array is known to be as long as.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Long {
    Local(String),
    Is(u32),
}

#[derive(Clone, Default)]
pub(super) struct Sure {
    /// Locals holding an address that is not none.
    some: Vec<String>,
    /// An array's local and what it is as long as.
    long: Vec<(String, Long)>,
    /// A counter and the array, list or span it is inside.
    within: Vec<(String, String)>,
    /// Things and how far from their address a checked access has ended.
    reached: Vec<Reached>,
    /// Locals holding a whole number not below zero: named with a written one.
    least: Vec<String>,
    /// Arrays whose every element a checked read of their last byte reached (machine
    /// code's module alone), with what each is as long as then (`whole`, below).
    whole: Vec<(String, Long)>,
    /// A local holding a whole number below (compared as unsigned) a local's value or a
    /// written number: an index the step compared with it and went on, or the counter of
    /// a counted loop up to it.
    below: Vec<(String, Long)>,
    /// A local holding -1 or a whole number below a local's value: an element of an array
    /// whose every element is (`ranged.rs`).
    ranged: Vec<(String, String)>,
    /// A local holding a whole number not above a part's rows, and the part.
    pub(super) rowed: Vec<(String, String)>,
    /// The method's arrays that are none or as long as a local wherever a statement begins
    /// (`sized.rs`): what `long` and `whole` say of them is never let go of.
    sized: Vec<(String, String)>,
}

impl Sure {
    /// What is known as a method starts: its sized arrays (`sized.rs`), each as long as its
    /// local and, where `whole` (machine code's module), read to its last byte when made.
    pub(super) fn sized(family: Vec<(String, String)>, whole: bool) -> Sure {
        let long: Vec<_> = family.iter().map(|(array, n)| (array.clone(), Long::Local(n.clone()))).collect();
        Sure { whole: if whole { long.clone() } else { Vec::new() }, long, sized: family, ..Sure::default() }
    }

    fn is_sized(&self, array: &str, long: &Long) -> bool {
        matches!(long, Long::Local(n) if self.sized.iter().any(|(a, m)| a == array && m == n))
    }

    /// `name` holds -1 or a number below `n` (`ranged.rs`).
    pub(super) fn range(&mut self, name: &str, n: &str) {
        let fact = (name.to_owned(), n.to_owned());
        if name != n && !self.ranged.contains(&fact) {
            self.ranged.push(fact);
        }
    }

    /// What `name` is known to be -1 or below.
    pub(super) fn ranged_of(&self, name: &str) -> Vec<String> {
        self.ranged.iter().filter(|(j, _)| j == name).map(|(_, n)| n.clone()).collect()
    }

    /// Nothing is known of `name` any more: it is named or written here.
    pub(super) fn forget(&mut self, name: &str) {
        self.some.retain(|one| one != name);
        let sized = std::mem::take(&mut self.sized);
        let kept = |array: &String, long: &Long| matches!(long, Long::Local(n) if sized.iter().any(|(a, m)| a == array && m == n));
        self.long.retain(|(array, long)| {
            kept(array, long) || (array != name && *long != Long::Local(name.to_owned()))
        });
        self.within.retain(|(counter, array)| counter != name && array != name);
        self.reached.retain(|reached| reached.of.names().all(|one| one != name));
        self.least.retain(|one| one != name);
        self.whole.retain(|(array, long)| {
            kept(array, long) || (array != name && *long != Long::Local(name.to_owned()))
        });
        self.sized = sized;
        self.below.retain(|(index, long)| index != name && *long != Long::Local(name.to_owned()));
        self.ranged.retain(|(j, n)| j != name && n != name);
        self.rowed.retain(|(some, _)| some != name);
    }

    /// Only what `before` knew too is known: what was learnt since may not have run.
    pub(super) fn only(&mut self, before: &Sure) {
        self.some.retain(|one| before.some.contains(one));
        self.long.retain(|one| before.long.contains(one));
        self.within.retain(|one| before.within.contains(one));
        self.least.retain(|one| before.least.contains(one));
        self.whole.retain(|one| before.whole.contains(one));
        self.below.retain(|one| before.below.contains(one));
        self.ranged.retain(|one| before.ranged.contains(one));
        self.rowed.retain(|one| before.rowed.contains(one));
        // Reached on every path, as far as the lesser end; read from either first.
        self.reached.retain_mut(|reached| {
            let Some(known) = before.reached.iter().find(|known| known.of == reached.of) else {
                return false;
            };
            reached.end = reached.end.min(known.end);
            for first in &known.firsts {
                if !reached.firsts.contains(first) {
                    reached.firsts.push(*first);
                }
            }
            true
        });
    }

    fn names(&self) -> Vec<String> {
        let mut names = self.some.clone();
        for (array, long) in &self.long {
            names.push(array.clone());
            if let Long::Local(name) = long {
                names.push(name.clone());
            }
        }
        for (counter, array) in &self.within {
            names.extend([counter.clone(), array.clone()]);
        }
        names.extend(self.reached.iter().flat_map(|reached| reached.of.names().cloned()));
        names.extend(self.least.iter().cloned());
        for (array, long) in self.whole.iter().chain(&self.below) {
            names.push(array.clone());
            if let Long::Local(name) = long {
                names.push(name.clone());
            }
        }
        names.extend(self.ranged.iter().flat_map(|(j, n)| [j.clone(), n.clone()]));
        names.extend(self.rowed.iter().map(|(some, _)| some.clone()));
        names.sort();
        names.dedup();
        names
    }
}

/// The parts of a loop that run more than once: statements and expressions.
pub(super) struct Turns<'t> {
    pub(super) blocks: &'t [&'t [Stmt]],
    pub(super) exprs: &'t [&'t Expr],
}

impl Turns<'_> {
    fn rebinds(&self, name: &str) -> bool {
        self.blocks.iter().any(|block| block.iter().any(|stmt| rebinds(stmt, name)))
            || self.exprs.iter().any(|expr| inside(expr, name))
    }
}

fn loopless(body: &[Stmt]) -> bool {
    body.iter().all(|stmt| match stmt {
        Stmt::While(..) | Stmt::For(..) | Stmt::Loop(..) | Stmt::Each(..) => false,
        Stmt::If(_, _, yes, no) => loopless(yes) && loopless(no),
        _ => true,
    })
}

/// Whether a loop's body has no loop in it, in a method folded into it either, and no
/// `try`: what is known of the loop holds for all of it.
fn plain(body: &[Stmt]) -> bool {
    let mut plain = loopless(body);
    crate::fusion::fold::each(body, &mut |expr| match expr {
        Expr::Block(body, ..) | Expr::Body(body, _) => plain &= loopless(body),
        Expr::Builtin(Builtin::Try | Builtin::Rethrow | Builtin::Leave, _) => plain = false,
        _ => {}
    });
    plain
}

/// Whether an expression only reads: numbers, locals, fields and lengths, what is made of
/// them, and a folded method that names locals for such. It writes nothing and calls
/// nothing (it may stop the step), so a place read before it and again inside it is the
/// same place.
pub(super) fn still(expr: &Expr) -> bool {
    match expr {
        Expr::Const(..) | Expr::Local(_) | Expr::Rows(_) => true,
        Expr::Field(of, _)
        | Expr::Length(of)
        | Expr::NotNull(of)
        | Expr::Conv(_, _, of)
        | Expr::Unary(_, _, of) => still(of),
        Expr::Binary(_, _, left, right) => still(left) && still(right),
        Expr::Block(first, value, _) => {
            first
                .iter()
                .all(|stmt| matches!(stmt, Stmt::Let(_, _, _, value) | Stmt::Do(_, value) if still(value)))
                && value.as_ref().is_none_or(|value| still(value))
        }
        _ => false,
    }
}

/// Whether anything in these statements could make a list shorter: `Clear`, `RemoveAt`,
/// a call of a method, or what only the engine's own trees have and find a list by its
/// address.
fn shortens(body: &[Stmt]) -> bool {
    let mut found = false;
    crate::fusion::fold::each(body, &mut |expr| {
        found |= matches!(
            expr,
            Expr::Call(..)
                | Expr::Builtin(Builtin::ListClear | Builtin::ListRemoveAt, _)
                | Expr::Addr(_)
                | Expr::As(..)
                | Expr::Area(_)
        );
    });
    found
}

impl<'a> Writer<'a> {
    /// The name of a local that holds its value itself: not a `ref`, which stands for a
    /// place that anything may write.
    pub(super) fn own<'e>(&self, of: &'e Expr) -> Option<&'e str> {
        match of {
            Expr::Local(name) => match self.values.get(name) {
                Some((_, Type::Ref(_))) | None => None,
                Some(_) => Some(name),
            },
            _ => None,
        }
    }

    /// Whether the address `of` is known not to be none here.
    pub(super) fn known_some(&self, of: &Expr) -> bool {
        self.own(of).is_some_and(|name| self.sure.some.iter().any(|one| one == name))
    }

    /// `of` was just compared with none, or made: from here on it is known not to be.
    pub(super) fn learn_some(&mut self, of: &Expr) {
        if !self.passes.checks {
            return;
        }
        if let Some(name) = self.own(of).map(str::to_owned) {
            if !self.sure.some.contains(&name) {
                self.sure.some.push(name);
            }
        }
    }

    /// Whether `of[at]` is known to be there: `at` a counter inside `of`, a written
    /// number below what `of` is as long as, or an element already reached. Then `of` is
    /// not none either.
    pub(super) fn known_inside(&self, of: &Expr, at: &Expr) -> bool {
        if self.remainder_of(of, at) {
            return true;
        }
        let Some(array) = self.own(of) else { return false };
        if let Some(element) = self.element_of(of, at) {
            if self.sure.reached.iter().any(|reached| reached.of == element) {
                return true;
            }
        }
        match at {
            Expr::Local(counter) => {
                self.own(at).is_some() && self.sure.within.iter().any(|(c, a)| c == counter && a == array)
            }
            Expr::Const(Scalar::I32, bits) => self.sure.long.iter().any(|(a, long)| {
                a == array
                    && matches!(long, Long::Is(length) if (*bits as u32) < *length)
                    && self.sure.some.iter().any(|one| one == array)
            }),
            _ => false,
        }
    }

    /// Whether `at` is an unsigned remainder by the length of the array `of` itself:
    /// `a[(uint)x % (uint)a.Length]`, through the casts between `int` and `uint` (the same
    /// bits) and as what a folded method gives (`Bucket(hash)`), where `a` is a local or a
    /// field found from one, written the same both times, and the index only reads
    /// ([`still`]) and names no local `a` is found from. The array's address is taken
    /// before the index is worked out, and nothing is written until the length is read:
    /// the length is of that array, and reading it stops the step if the array is none.
    /// The remainder stops the step for a length of zero, and what it leaves is below
    /// what it divided by, as unsigned numbers, which is how an index is compared. An
    /// array's length never changes: the compare that would follow cannot stop the step.
    fn remainder_of(&self, of: &Expr, at: &Expr) -> bool {
        use Scalar::{I32, U32};
        let Some(found) = super::stmt::root(of).filter(|_| self.passes.checks) else { return false };
        if !matches!(self.kind_of(of), Ok(Some(Type::Array(_)))) || !still(at) || inside(at, found) {
            return false;
        }
        let mut value = at;
        while let Expr::Conv(I32 | U32, I32 | U32, inner) | Expr::Block(_, Some(inner), _) = value {
            value = inner;
        }
        let Expr::Binary(Binary::Rem, U32, _, by) = value else { return false };
        let mut by = &**by;
        while let Expr::Conv(I32 | U32, I32 | U32, inner) = by {
            by = inner;
        }
        matches!(by, Expr::Length(long) if **long == *of)
    }

    /// What the array `of` is known to be as long as, where `of` is an array's own local
    /// known not to be none and made `new T[n]` with that local or number, neither named
    /// or written since: an index is compared with that ([`Writer::learn_below`]), not
    /// with the length read from memory.
    pub(super) fn known_length(&self, of: &Expr) -> Option<Long> {
        let array = self.own(of).filter(|_| self.passes.checks)?;
        if !matches!(self.kind_of(of), Ok(Some(Type::Array(_))))
            || !self.sure.some.iter().any(|one| one == array)
        {
            return None;
        }
        self.sure.long.iter().find(|(a, _)| a == array).map(|(_, long)| long.clone())
    }

    /// The index `at` was just compared with `length` as unsigned numbers, and the step
    /// went on: it is below it, so inside every array known to be that long and not none,
    /// until the index, the length's local or the array is named or written.
    pub(super) fn learn_below(&mut self, at: &Expr, length: &Long) {
        let Some(index) = self.own(at).map(str::to_owned) else { return };
        let fact = (index.clone(), length.clone());
        if !self.sure.below.contains(&fact) {
            self.sure.below.push(fact);
        }
        for (array, long) in &self.sure.long {
            let fact = (index.clone(), array.clone());
            if long == length
                && *array != index
                && self.sure.some.contains(array)
                && !self.sure.within.contains(&fact)
            {
                self.sure.within.push(fact);
            }
        }
    }

    /// What is known where `condition` was false: what is known now, and for `a != b` of
    /// two whole numbers in locals of their own, then equal, what is known of either being
    /// below a length or inside an array is known of the other. So after
    /// `if (j != i) { ..xs[j].. }` with no `else`, `j` is below `n` on both paths when `i` is.
    pub(super) fn untaken(&self, condition: &Expr) -> Sure {
        let mut known = self.sure.clone();
        let Expr::Binary(Binary::Ne, Scalar::I32, a, b) = condition else { return known };
        let (Some(a), Some(b), true) = (self.own(a), self.own(b), self.passes.checks) else { return known };
        for (to, from) in [(a, b), (b, a)] {
            let below: Vec<_> = known
                .below
                .iter()
                .filter(|(i, _)| i == from)
                .map(|(_, l)| (to.to_owned(), l.clone()))
                .collect();
            for fact in below {
                if !known.below.contains(&fact) {
                    known.below.push(fact);
                }
            }
            let within: Vec<_> = known
                .within
                .iter()
                .filter(|(c, x)| c == from && x != to)
                .map(|(_, x)| (to.to_owned(), x.clone()))
                .collect();
            for fact in within {
                if !known.within.contains(&fact) {
                    known.within.push(fact);
                }
            }
        }
        known
    }

    /// Whether the element `of` lies inside an array whose last byte a checked read
    /// reached ([`Writer::read_whole`]): the array's local and what it is as long as are
    /// as they were then, and the index is a local below that, or a written number below
    /// it. Known of locals alone: nothing read from memory (a length) is trusted.
    fn whole_reached(&self, of: &Of) -> bool {
        let Of::Element(array, index) = of else { return false };
        let Some((_, long)) = self.sure.whole.iter().find(|(a, _)| a == array) else { return false };
        if !self.sure.long.iter().any(|(a, l)| a == array && l == long) {
            return false;
        }
        match index {
            Long::Local(index) => self.sure.below.iter().any(|(i, l)| i == index && l == long),
            Long::Is(at) => matches!(long, Long::Is(length) if at < length),
        }
    }

    /// After `name = new T[length]` in machine code's module: one checked read of the
    /// array's last byte (its elements' end, worked out in 64 bits as `cover_rows` does),
    /// after which an element at an index known below `length` is covered.
    fn read_whole(&mut self, name: &str, length: &Long) -> Result<(), String> {
        let Some((Type::Array(element), first)) = self.values.get(name).map(|(at, of)| (of.clone(), *at))
        else {
            return Ok(());
        };
        let stride = stride(self.module, &element)?;
        let last = self.fresh(I64);
        self.get(first);
        self.op(0xAD);
        match length {
            Long::Local(count) => {
                self.get(self.value(count)?.0);
                self.op(0xAD);
            }
            Long::Is(count) => self.wide(i64::from(*count)),
        }
        self.wide(i64::from(stride));
        self.op(0x7E);
        self.op(0x7C);
        self.wide(i64::from(super::heap::ELEMENTS));
        self.op(0x7C);
        self.set(last);
        self.last_byte(last);
        self.sure.whole.push((name.to_owned(), length.clone()));
        Ok(())
    }

    /// A loop written by hand `k` rows a turn (`Vector128`), before it is entered: the
    /// counter, the part, `k` and `s`, where its condition is `i + k <= rows`, its only
    /// statement after a turn `i += s`, nothing in its body (which has no loop) writes the
    /// counter, and the counter starts at a written number from 0 to 2^30. Every turn then
    /// has rows `i` to `i + k - 1` of the part, which are not compared with the rows again.
    ///
    /// Nothing wraps: `k` and `s` are at most 64, and a turn that reads a row covered has
    /// had the loop's read before it (`reach`) find four bytes for each of `rows` rows from
    /// a column's address inside a memory shorter than 4 GiB, so `rows` is under 2^30. The
    /// first test is then of numbers under 2^30 + 64, and each later one of an `i` at most
    /// `s` past one that passed: `i + k <= rows` is true only where it is true of the whole
    /// numbers, and then `i` is zero or more and its `k` rows are rows. (Before 21 Dec 2026
    /// `s` was any number and the start any not below zero: `i += 2147483647` made the sum
    /// wrap below zero, the test pass, and a covered read reach outside the memory.)
    pub(super) fn strided(
        &self,
        condition: Option<&Expr>,
        after: &[Stmt],
        body: &[Stmt],
    ) -> Option<(String, String, u32, u32)> {
        let Some(Expr::Binary(Binary::Le, Scalar::I32, sum, bound)) = condition else { return None };
        let (Expr::Binary(Binary::Add, Scalar::I32, counter, k), Expr::Rows(part)) = (&**sum, &**bound)
        else {
            return None;
        };
        let (Expr::Local(i), Expr::Const(Scalar::I32, k)) = (&**counter, &**k) else { return None };
        let k = *k as u32;
        let [Stmt::Set(_, Expr::Local(set), Expr::Binary(Binary::Add, Scalar::I32, again, step))] = after
        else {
            return None;
        };
        let Expr::Const(Scalar::I32, s) = &**step else { return None };
        let s = *s as u32;
        let stepped = matches!(&**again, Expr::Local(again) if again == i) && (1..=64).contains(&s);
        let sound = self.passes.checks
            && self.reaches()
            && (1..=64).contains(&k)
            && set == i
            && stepped
            && self.own(counter).is_some()
            && self.sure.least.contains(i)
            && !body.iter().any(|stmt| rebinds(stmt, i))
            && plain(body);
        sound.then(|| (i.clone(), part.clone(), k, s))
    }

    /// The element `of[at]` as a thing, if the locals that find it say which: an array's or
    /// a span's own local (a list's array is found again at every use, and may be another)
    /// and an index that is a local's own or a written number.
    pub(super) fn element_of(&self, of: &Expr, at: &Expr) -> Option<Of> {
        if matches!(self.element(of), Ok((places::Gone::List, _)) | Err(_)) {
            return None;
        }
        let array = self.own(of)?.to_owned();
        let index = match at {
            Expr::Const(Scalar::I32, bits) => Long::Is(*bits as u32),
            at => Long::Local(self.own(at)?.to_owned()),
        };
        Some(Of::Element(array, index))
    }

    /// An object's fields as a thing, if its address is a local's own.
    pub(super) fn object_of(&self, of: &Expr, class: &str) -> Result<Option<Reach>, String> {
        let Some(name) = self.own(of) else { return Ok(None) };
        Ok(Some(Reach { of: Of::At(name.to_owned()), end: object_size(self.module, class)? }))
    }

    /// Whether accesses are marked covered, and things' ends read: in machine code's module
    /// alone (`passes::Passes::machine`), since a page's engine checks every access
    /// whatever the module says.
    pub(super) fn reaches(&self) -> bool {
        self.passes.covered && self.passes.machine
    }

    /// An access of `bytes` at `offset` from `local` is about to be written, of a place of
    /// `reach`'s thing: whether it is covered, a checked access of the thing having
    /// already ended at or beyond where it ends. If the thing has not been reached yet,
    /// this is a first access: its number, for [`Writer::reached`]. A first access that a
    /// later one wanted ([`Firsts`]) reads the thing's last byte first, a checked read,
    /// and is then covered itself.
    pub(super) fn reaching(
        &mut self,
        local: u32,
        reach: Option<&Reach>,
        offset: u32,
        bytes: u32,
    ) -> (bool, Option<u32>) {
        let Some(reach) = reach.filter(|_| self.reaches()) else { return (false, None) };
        if self.whole_reached(&reach.of) {
            return (true, None);
        }
        let end = offset + bytes;
        if let Some(known) = self.sure.reached.iter().find(|known| known.of == reach.of) {
            if end <= known.end {
                return (true, None);
            }
            if end <= reach.end {
                self.firsts.wanted.extend(&known.firsts);
            }
            return (false, None);
        }
        let first = self.firsts.seen;
        self.firsts.seen += 1;
        if end < reach.end && self.firsts.reading.contains(&first) {
            self.get(local);
            self.op(0x2D);
            uleb(&mut self.code, 0);
            uleb(&mut self.code, u64::from(reach.end - 1));
            self.op(0x1A);
            self.sure.reached.push(Reached { of: reach.of.clone(), end: reach.end, firsts: vec![first] });
            return (true, None);
        }
        (false, Some(first))
    }

    /// A checked access of `reach`'s thing ended at `end` from its address: so far it is
    /// reached. `first` is the access's number if it was the thing's first.
    pub(super) fn reached(&mut self, reach: Option<&Reach>, end: u32, first: Option<u32>) {
        let Some(reach) = reach.filter(|_| self.reaches()) else { return };
        match self.sure.reached.iter_mut().find(|known| known.of == reach.of) {
            Some(known) => known.end = known.end.max(end),
            None => self.sure.reached.push(Reached {
                of: reach.of.clone(),
                end,
                firsts: first.into_iter().collect(),
            }),
        }
    }

    /// A local was named `name` and given `value`: what was known of the name is not,
    /// and what the value says of it is.
    pub(super) fn named(&mut self, name: &str, of: &Type, value: Option<&Expr>) -> Result<(), String> {
        self.sure.forget(name);
        let (true, Some(value)) = (self.passes.checks, value) else { return Ok(()) };
        if let Type::Ref(to) = of {
            // A reference to an element inside an array read to its last byte: all of what
            // it refers to is covered, while it is that reference (its address is taken as
            // it is named, so what the array or the index become after does not matter).
            if let Expr::Ref(place) | Expr::Addr(place) = value {
                if let Expr::Index(array, at) = &**place {
                    if self.element_of(array, at).is_some_and(|element| self.whole_reached(&element)) {
                        let end = size_align(self.module, to)?.0;
                        self.sure.reached.push(Reached {
                            of: Of::At(name.to_owned()),
                            end,
                            firsts: Vec::new(),
                        });
                    }
                }
            }
            return Ok(());
        }
        let made = match value {
            Expr::Lasting(made) => made,
            made => made,
        };
        if matches!((of, made), (Type::Scalar(Scalar::I32), Expr::Const(Scalar::I32, bits)) if (*bits as u32) <= 1 << 30)
        {
            self.sure.least.push(name.to_owned());
        }
        if Self::never_none(value) && name != "this" {
            self.sure.some.push(name.to_owned());
        }
        if let (Type::Array(_), Expr::Filled(_, values)) = (of, made) {
            self.sure.long.push((name.to_owned(), Long::Is(values.len() as u32)));
        }
        self.given(name, of, made)?;
        self.learn_ranged(name, made);
        Ok(())
    }

    /// The local `name` was just named with `value`, or written with it (what was known of
    /// it already let go of): what the value says of it that is not about its being named.
    pub(super) fn given(&mut self, name: &str, of: &Type, made: &Expr) -> Result<(), String> {
        if !self.passes.checks {
            return Ok(());
        }
        if let (Type::Array(_), Expr::NewArray(_, length)) = (of, made) {
            self.made_long(name, length)?;
        }
        // Another name for what a local holds: known as that local is.
        let array = matches!(of, Type::Array(_));
        if let Some(other) = self.own(made).filter(|other| array && *other != name).map(str::to_owned) {
            if self.sure.some.contains(&other) {
                self.sure.some.push(name.to_owned());
            }
            for known in [&mut self.sure.long, &mut self.sure.whole] {
                if let Some((_, long)) = known.iter().find(|(array, _)| *array == other).cloned() {
                    if long != Long::Local(name.to_owned()) {
                        known.push((name.to_owned(), long));
                    }
                }
            }
        }
        if let (Type::Scalar(Scalar::I32), Some(part)) = (of, self.rows_over(made)) {
            self.sure.rowed.push((name.to_owned(), part));
        }
        if matches!(of, Type::Scalar(Scalar::I32 | Scalar::U32)) {
            if let Some(long) = self.remainder_by(made) {
                self.learn_below(&Expr::Local(name.to_owned()), &long);
            }
        }
        Ok(())
    }

    /// The array's local `name` was just given `new T[length]`: it is as long as `length`,
    /// a local or a written number, until either is named or written, and in machine
    /// code's module its last byte is read ([`Writer::read_whole`]).
    fn made_long(&mut self, name: &str, length: &Expr) -> Result<(), String> {
        let long = match length {
            Expr::Const(Scalar::I32, bits) if (*bits as u32 as i32) >= 0 => Long::Is(*bits as u32),
            Expr::Local(count) if count != name && self.own(length).is_some() => Long::Local(count.clone()),
            _ => return Ok(()),
        };
        if !self.sure.is_sized(name, &long) {
            self.sure.long.push((name.to_owned(), long.clone()));
        }
        if self.reaches() {
            self.read_whole(name, &long)?;
        }
        Ok(())
    }

    /// What a value just worked out is below, where it is an unsigned remainder by a
    /// local of its own, or by the length of an array known to be as long as a local or a
    /// number (through the casts between `int` and `uint`, and as what a folded method
    /// gives). The remainder is the last thing worked out, so what it divided by is as it
    /// is now; by zero it stops the step.
    fn remainder_by(&self, value: &Expr) -> Option<Long> {
        use Scalar::{I32, U32};
        let mut value = value;
        while let Expr::Conv(I32 | U32, I32 | U32, inner) | Expr::Block(_, Some(inner), _) = value {
            value = inner;
        }
        let Expr::Binary(Binary::Rem, U32, _, by) = value else { return None };
        let mut by = &**by;
        while let Expr::Conv(I32 | U32, I32 | U32, inner) = by {
            by = inner;
        }
        match by {
            Expr::Length(of) => self.known_length(of),
            Expr::Local(n) if self.passes.checks && self.own(by).is_some() => Some(Long::Local(n.clone())),
            _ => None,
        }
    }

    /// In the body of `while (i < n)` of unsigned numbers, after its test: the counter `i`
    /// (a local of its own) is below what it was compared with. That is a local of its
    /// own, or an array's length: then what the array is known to be as long as, or, of an
    /// array's own local with nothing known, the array itself (`i` is inside it, and it is
    /// not none: reading its length stopped the step otherwise; an array's length never
    /// changes). The body's first write of `i` lets go of it.
    pub(super) fn learn_walk(&mut self, condition: &Expr) {
        use Scalar::{I32, U32};
        let Expr::Binary(Binary::Lt, U32, at, to) = condition else { return };
        let peel = |mut of: &'_ Expr| {
            while let Expr::Conv(I32 | U32, I32 | U32, inner) = of {
                of = inner;
            }
            of.clone()
        };
        let (at, to) = (peel(at), peel(to));
        let (Some(index), true) = (self.own(&at).map(str::to_owned), self.passes.checks) else { return };
        match &to {
            Expr::Local(n) if self.own(&to).is_some() && *n != index => {
                self.learn_below(&at, &Long::Local(n.clone()));
            }
            Expr::Length(of) if matches!(self.element(of), Ok((places::Gone::Array, _))) => {
                if let Some(long) = self.known_length(of) {
                    self.learn_below(&at, &long);
                } else if let Some(array) = self.own(of).filter(|array| *array != index).map(str::to_owned) {
                    self.learn_some(of);
                    self.sure.within.push((index, array));
                }
            }
            _ => {}
        }
    }

    /// A loop is entered: what it names or writes anywhere is not known inside it, since
    /// a later turn comes after the write. Gives what is known then, for [`Sure::only`]
    /// when the loop is left.
    pub(super) fn entering(&mut self, turns: &Turns) -> Sure {
        for name in self.sure.names() {
            if turns.rebinds(&name) {
                self.sure.forget(&name);
            }
        }
        self.sure.clone()
    }

    /// The counted loop `for counter = from; counter < to` is about to have its body
    /// written, `to` having been read once: which arrays, lists and spans the counter is
    /// inside for all of the body. What it adds is let go of with everything the body
    /// learnt, by [`Sure::only`] after the body.
    pub(super) fn counting(&mut self, counter: &str, from: &Expr, to: &Expr, body: &[Stmt]) {
        let sound = self.passes.checks
            && matches!(from, Expr::Const(Scalar::I32, bits) if (*bits as u32 as i32) >= 0)
            && !body.iter().any(|stmt| rebinds(stmt, counter));
        if !sound {
            return;
        }
        let kept = |array: &str| array != counter && !body.iter().any(|stmt| rebinds(stmt, array));
        // Below a local's value or a number: from zero or more by one, up to and not
        // reaching what was read once, which the body does not write.
        let below = match to {
            Expr::Local(bound) if self.own(to).is_some() && kept(bound) => Some(Long::Local(bound.clone())),
            Expr::Const(Scalar::I32, bits) if (*bits as u32 as i32) >= 0 => Some(Long::Is(*bits as u32)),
            _ => None,
        };
        if let Some(below) = below {
            self.sure.below.push((counter.to_owned(), below));
        }
        let mut inside: Vec<String> = Vec::new();
        match to {
            // Up to its own length.
            Expr::Length(of) => {
                if let Some(array) = self.own(of).filter(|array| kept(array)) {
                    let list = matches!(self.element(of), Ok((places::Gone::List, _)));
                    if !(list && shortens(body)) {
                        inside.push(array.to_owned());
                        // And every array known to be as long as this one: both were
                        // made with one local, or one number, not written since.
                        let long =
                            |array: &str| self.sure.long.iter().find(|(a, _)| a == array).map(|(_, l)| l);
                        if let Some(length) = long(array) {
                            for (other, theirs) in &self.sure.long {
                                if other != array
                                    && theirs == length
                                    && kept(other)
                                    && self.sure.some.contains(other)
                                {
                                    inside.push(other.clone());
                                }
                            }
                        }
                    }
                }
            }
            // Up to a local, or a number, an array is as long as, or longer.
            Expr::Local(_) | Expr::Const(Scalar::I32, _) => {
                for (array, long) in &self.sure.long {
                    let reaches = match (long, to) {
                        (Long::Local(count), Expr::Local(bound)) => count == bound && self.own(to).is_some(),
                        (Long::Is(length), Expr::Const(_, bits)) => {
                            (*bits as u32 as i32) >= 0 && (*bits as u32) <= *length
                        }
                        _ => false,
                    };
                    if reaches && kept(array) && self.sure.some.contains(array) {
                        inside.push(array.clone());
                    }
                }
            }
            _ => {}
        }
        self.sure.within.extend(inside.into_iter().map(|array| (counter.to_owned(), array)));
    }
}

#[cfg(test)]
#[path = "sure_tests.rs"]
mod tests;
