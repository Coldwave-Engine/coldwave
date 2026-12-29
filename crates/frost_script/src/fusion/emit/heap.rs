//! The step's arena: objects, arrays, spans and lists, each made from it and checked on
//! every use where .NET checks it (none, an index outside, a list changed while it is
//! gone over). Nothing made here outlives the step: `fusion/escape.rs` holds that, and the
//! door starts each step with the arena empty.
//!
//! ```text
//! an array   its length, 4 bytes for alignment, then its elements (`ELEMENTS` on)
//! a list     its count, the address of its array, its version
//! an object  its fields, laid out as a struct of them is
//! a span     no memory of its own: the address of its first element and its length
//! ```
use super::places::Gone;
use super::stmt::{inside, rebinds};
use super::sure::{count, Check};
use super::*;
use crate::fusion::tree::Builtin;
use crate::fusion::{ARENA_BASE, ARENA_FULL, ARENA_SIZE};
use std::borrow::Cow;

/// Where an array's elements start after its length: room for any element's alignment.
pub(super) const ELEMENTS: u32 = 8;
/// How many code units a text written in the script has at the least to be copied from the
/// data segment: a shorter one is smaller written unit by unit.
pub(super) const COPIED: usize = 3;

/// The module's passive data segments: one for what no script owns (the engine's own
/// functions, and every function of a module of no scripts), then one for each script of a
/// game, in the game's order, whether or not it asks for any. Each run of bytes a
/// function asks for is in its owner's segment, once, by where it starts there: so what a
/// script's functions copy is where it was however another script's texts change, and
/// the C of a function names only its own script's segment and that segment's length
/// (wasm2c writes both into each copy; with one segment for all, one text changed in one
/// script moved the copies of every later script: 301 of 307 units of C compiled again).
/// A module that asks for none has no segment, and is as it was.
#[derive(Default)]
pub(super) struct Data {
    pub(super) segments: Vec<Vec<u8>>,
    at: HashMap<(usize, Vec<u8>), u32>,
    /// The segment of the function being written.
    owner: usize,
    /// Each call of the engine whose texts are all written in the code, by its number
    /// (`engine.rs`): kept with the segments, as they are carried from function to function.
    sites: HashMap<Vec<u8>, u32>,
    /// The numbers the module's `World.Set` and `World.Get` sites have: no two of them that
    /// say different things share one ([`Data::site`]).
    keyed: std::collections::HashSet<u32>,
}

/// How many numbers a call's site is made into, 1 to `SITES - 1`: what the host keeps
/// for a site and the field keys it lends each step are tables of that many at most
/// (`csharp/calls/sites.rs`, `pending.rs`), well within the 15 bits the call's first word
/// has for it (`ENGINE_SITE`).
pub(super) const SITES: u32 = 1 << 12;

impl Data {
    /// The same, for writing the function called `name`: its script's segment when it is
    /// one's (`sN.`, `fold::named`) in a game's module (one with a door), else the first.
    pub(super) fn owned(mut self, name: &str, options: &Options) -> Self {
        let scripts = options.door.as_ref().map_or(0, Vec::len);
        let script = name.strip_prefix('s').and_then(|rest| rest.split_once('.')?.0.parse::<usize>().ok());
        self.owner = script.filter(|at| *at < scripts).map_or(0, |at| at + 1);
        self.segments.resize(self.segments.len().max(scripts + 1), Vec::new());
        self
    }

    /// Where these bytes are in the owner's segment: put at its end the first time.
    fn place(&mut self, bytes: &[u8]) -> (usize, u32) {
        let owner = self.owner;
        let segment = &mut self.segments[owner];
        let at = *self.at.entry((owner, bytes.to_vec())).or_insert_with(|| {
            let at = segment.len() as u32;
            segment.extend_from_slice(bytes);
            at
        });
        (owner, at)
    }

    /// The number of a call site that says `said` (its call and its texts): made from what
    /// it says alone (FNV-1a, into 1 to `SITES - 1`), so it is the same for every call that
    /// says the same wherever it is, and no script's numbers depend on another script's
    /// calls: the C of a script's functions, which carries them, is the same after an edit
    /// of another script (bigcs's units of C kept by content). Two sites that say different
    /// things may share a number: the host holds each call's bytes to those it kept for the
    /// number, so a shared one is slower, never answered wrongly. But a `World.Set`'s and a
    /// `World.Get`'s number is also where the module finds the field key it writes the set
    /// down with (`written.rs`) or reads the number by (`engine.rs`), which the module does
    /// not hold to the names, and so is a `World.Find`'s and an `Input.Get`'s or `Held`'s,
    /// where the module finds the answer the host lent (`engine.rs`, `steady_first`): such a
    /// call takes the next number no other of these calls of the module has (only then does
    /// its number depend on another call of the game, one in about `SITES / (such calls)`).
    pub(super) fn site(&mut self, said: Vec<u8>) -> u32 {
        /// `World.Find`, `World.Get`, `World.Set`, `Input.Get`, `Input.Held`.
        const KEYED: [u32; 5] = [1, 3, 4, 11, 12];
        if let Some(site) = self.sites.get(&said) {
            return *site;
        }
        let hash = said
            .iter()
            .fold(0x811c_9dc5u32, |hash, byte| (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193));
        let mut site = 1 + hash % (SITES - 1);
        if KEYED.iter().any(|op| said.get(..4) == Some(&op.to_le_bytes()[..])) {
            // With every number such a call's, the call has none: asked by its names.
            let free = (0..SITES)
                .map(|turn| 1 + (site - 1 + turn) % (SITES - 1))
                .find(|at| !self.keyed.contains(at));
            site = free.unwrap_or(0);
            self.keyed.insert(site);
        }
        self.sites.insert(said, site);
        site
    }
}
/// A list's three numbers: its count, its array, its version.
pub(super) const COUNT: u32 = 0;
pub(super) const ITEMS: u32 = 4;
pub(super) const VERSION: u32 = 8;

impl<'a> Writer<'a> {
    /// Stops the step if the number on the stack is not zero.
    pub(super) fn stop_if(&mut self) {
        self.open(0x04, EMPTY);
        self.stop();
        self.close();
    }

    pub(super) fn load32(&mut self, local: u32, offset: u32) {
        self.get(local);
        self.memory(true, Scalar::I32, offset);
    }

    pub(super) fn store32(&mut self, local: u32, offset: u32, value: impl FnOnce(&mut Self)) {
        self.get(local);
        value(self);
        self.memory(false, Scalar::I32, offset);
    }

    /// Adds `local` times `stride` to the address on the stack.
    fn scaled(&mut self, local: u32, stride: u32) {
        self.get(local);
        if stride > 1 {
            self.whole(stride as i32);
            self.op(0x6C);
        }
        self.op(0x6A);
    }

    /// The local a value is in: a local's own (not a `ref`'s), else a new one it is put in.
    pub(super) fn local_of(&mut self, of: &Expr) -> Result<u32, String> {
        if let Expr::Local(name) = of {
            let (first, kind) = self.value(name)?;
            if !matches!(kind, Type::Ref(_)) {
                return Ok(*first);
            }
        }
        let kind = self.kind_of(of)?.ok_or("this has no value")?;
        self.expr(of)?;
        self.park(&kind)
    }

    /// `of` as it is now, for as long as it is used: C# works out what an index, an `Add` or
    /// a `foreach` is of once, before what comes after it. Where that is a local which what
    /// comes after writes (`xs = other` in the loop over `xs`), a copy under a name of its
    /// own, which nothing writes, so that what is known of the one is never said of the other.
    pub(super) fn begun<'e>(
        &mut self,
        of: &'e Expr,
        written: impl Fn(&str) -> bool,
    ) -> Result<Cow<'e, Expr>, String> {
        let Expr::Local(name) = of else { return Ok(Cow::Borrowed(of)) };
        if !written(name) {
            return Ok(Cow::Borrowed(of));
        }
        let kind = self.kind_of(of)?.ok_or("this has no value")?;
        self.expr(of)?;
        let first = self.park(&kind)?;
        let copy = format!("{name}~{first}");
        self.values.insert(copy.clone(), (first, kind));
        Ok(Cow::Owned(Expr::Local(copy)))
    }

    /// [`Writer::begun`] for an array's or a list's address, past the operands after it. A
    /// span's own indexer and `Slice` are asked of the local itself, by reference: they see
    /// what an operand wrote into it, in C# too.
    pub(super) fn begun_past<'e>(&mut self, of: &'e Expr, after: &[Expr]) -> Result<Cow<'e, Expr>, String> {
        let span = self.element(of)?.0 == Gone::Span;
        self.begun(of, |name| !span && after.iter().any(|value| inside(value, name)))
    }

    /// Whether an address is never none: a class's own `this` (a call stops on none before
    /// it), and what was just made.
    pub(super) fn never_none(of: &Expr) -> bool {
        match of {
            Expr::Local(name) => name == "this" || name.starts_with("this~"),
            Expr::NotNull(_)
            | Expr::NewObject(_)
            | Expr::NewArray(..)
            | Expr::Filled(..)
            | Expr::NewList(..) => true,
            Expr::Lasting(made) => Self::never_none(made),
            _ => false,
        }
    }

    /// Stops the step if the address in `local` is none, as .NET throws.
    fn some(&mut self, local: u32, of: &Expr) {
        // Nor what was compared with none before, and is the same address since (`sure.rs`).
        if Self::never_none(of) {
            return;
        }
        if self.known_some(of) {
            return count(Check::NoneProved);
        }
        count(Check::None);
        self.get(local);
        self.op(0x45);
        self.stop_if();
        self.learn_some(of);
    }

    /// The local an object's, an array's or a list's address is in, having stopped the step
    /// if it is none.
    pub(super) fn pointer(&mut self, of: &Expr) -> Result<u32, String> {
        let local = self.local_of(of)?;
        self.some(local, of);
        Ok(local)
    }

    /// Where `of[at]` is: a local with an address and how far on from it, having stopped
    /// the step if there is no such element.
    pub(super) fn address_of(&mut self, of: &Expr, at: &Expr) -> Result<(u32, u32), String> {
        let (gone, element) = self.element(of)?;
        let stride = stride(self.module, &element)?;
        // An index its loop keeps inside is not compared with the length again, nor the
        // array with none (`sure.rs`).
        let of = &*self.begun_past(of, std::slice::from_ref(at))?;
        let sure = self.known_inside(of, at);
        count(if sure { Check::IndexProved } else { Check::Index });
        let base = self.local_of(of)?;
        let index = self.fresh(I32);
        self.expr(at)?;
        self.set(index);
        let address = self.fresh(I32);
        match gone {
            Gone::Span => {
                if !sure {
                    self.get(index);
                    self.get(base + 1);
                    self.op(0x4F);
                    self.stop_if();
                }
                self.get(base);
                self.scaled(index, stride);
                self.set(address);
                Ok((address, 0))
            }
            Gone::Array | Gone::List => {
                if !sure {
                    self.some(base, of);
                    self.get(index);
                    // An array made `new T[n]` is compared with `n` itself (`sure.rs`).
                    let length = self.known_length(of);
                    match &length {
                        Some(sure::Long::Local(count)) => self.get(self.value(count)?.0),
                        Some(sure::Long::Is(count)) => self.whole(*count as i32),
                        None => self.load32(base, COUNT),
                    }
                    self.op(0x4F);
                    self.stop_if();
                    if let Some(length) = length {
                        self.learn_below(at, &length);
                    }
                }
                if gone == Gone::List {
                    self.load32(base, ITEMS);
                } else {
                    self.get(base);
                }
                self.scaled(index, stride);
                self.set(address);
                Ok((address, ELEMENTS))
            }
        }
    }

    /// `list[at] = value`: the list, the index and the value worked out in that order, then
    /// checked and written, and one more change to the list, as .NET's indexer makes one.
    pub(super) fn set_listed(&mut self, of: &Expr, at: &Expr, value: &Expr) -> Result<(), String> {
        let element = self.element(of)?.1;
        let stride = stride(self.module, &element)?;
        let of = &*self.begun(of, |name| inside(at, name) || inside(value, name))?;
        let list = self.local_of(of)?;
        let index = self.fresh(I32);
        self.expr(at)?;
        self.set(index);
        self.expr(value)?;
        let first = self.park(&element)?;
        // After the value: what works it out may have made the list shorter.
        let sure = self.known_inside(of, at);
        count(if sure { Check::IndexProved } else { Check::Index });
        if !sure {
            self.some(list, of);
            self.get(index);
            self.load32(list, COUNT);
            self.op(0x4F);
            self.stop_if();
        }
        let address = self.whole_local(|w| {
            w.load32(list, ITEMS);
            w.scaled(index, stride);
        });
        self.put(address, ELEMENTS, &element, first)?;
        self.changed(list);
        Ok(())
    }

    /// An array's or a span's length, a list's count.
    pub(super) fn length(&mut self, of: &Expr) -> Result<(), String> {
        if self.element(of)?.0 == Gone::Span {
            let first = self.local_of(of)?;
            self.get(first + 1);
        } else {
            // Not none (the step stops here otherwise): then what it is known to be as long
            // as is its length, with nothing read (`sure.rs`).
            let base = self.pointer(of)?;
            match self.known_length(of) {
                Some(sure::Long::Local(count)) => self.get(self.value(&count)?.0),
                Some(sure::Long::Is(count)) => self.whole(count as i32),
                None => self.load32(base, COUNT),
            }
        }
        Ok(())
    }

    /// Takes as many bytes as the number on the stack from the arena, zeroed, and leaves
    /// their address; a step that asks for more than is left stops on its line.
    /// What the trees say lasts is taken from the persistent heap of the statics area
    /// instead (`statics.rs`), and so is what a list there grows into: a list grows where
    /// it is, which its own address says.
    fn allocate(&mut self) {
        let arena = self.allocator();
        self.allocates = true;
        if let Some(list) = self.beside.filter(|_| self.heap) {
            let bytes = self.fresh(I32);
            self.set(bytes);
            self.get(list);
            self.with(0x23, statics::BASE);
            self.op(0x4F);
            self.get(list);
            self.with(0x23, statics::END);
            self.op(0x49);
            self.op(0x71);
            self.open(0x04, I32);
            for function in [arena + 1, arena] {
                self.get(bytes);
                self.whole(self.line as i32);
                self.with(0x10, function);
                if function != arena {
                    self.op(0x05);
                }
            }
            self.close();
            return;
        }
        self.whole(self.line as i32);
        self.with(0x10, if self.lasting { arena + 1 } else { arena });
    }

    /// Stops the step if the count in `local` is below zero, as `new` and `stackalloc` throw.
    fn counted(&mut self, local: u32) {
        self.get(local);
        self.whole(0);
        self.op(0x48);
        self.stop_if();
    }

    /// The bytes for `count` of `element` and `more`: past what the persistent heap could
    /// grow to (more than the arena holds), a number nothing has, so that the asking stops.
    fn bytes(&mut self, count: u32, element: &Type, more: u32) -> Result<(), String> {
        let stride = stride(self.module, element)?;
        self.get(count);
        self.whole(stride as i32);
        self.op(0x6C);
        self.whole(more as i32);
        self.op(0x6A);
        self.whole(i32::MAX);
        self.get(count);
        self.whole((crate::fusion::LASTING_MOST / stride) as i32);
        self.op(0x4D);
        self.op(0x1B);
        Ok(())
    }

    /// Leaves the address of a new array of `count` (a local, not below zero) of `element`.
    fn array_of(&mut self, count: u32, element: &Type) -> Result<(), String> {
        self.bytes(count, element, ELEMENTS)?;
        self.allocate();
        let made = self.fresh(I32);
        self.set(made);
        self.store32(made, COUNT, |w| w.get(count));
        self.get(made);
        Ok(())
    }

    pub(super) fn new_array(&mut self, element: &Type, length: &Expr) -> Result<(), String> {
        let count = self.fresh(I32);
        self.expr(length)?;
        self.set(count);
        self.counted(count);
        self.array_of(count, element)
    }

    pub(super) fn stackalloc(&mut self, element: &Type, length: &Expr) -> Result<(), String> {
        let count = self.fresh(I32);
        self.expr(length)?;
        self.set(count);
        self.counted(count);
        self.bytes(count, element, 0)?;
        self.allocate();
        self.get(count);
        Ok(())
    }

    pub(super) fn new_list(&mut self, element: &Type, capacity: &Expr) -> Result<(), String> {
        let count = self.fresh(I32);
        self.expr(capacity)?;
        self.set(count);
        self.counted(count);
        self.array_of(count, element)?;
        let items = self.fresh(I32);
        self.set(items);
        self.whole(12);
        self.allocate();
        let list = self.fresh(I32);
        self.set(list);
        self.store32(list, ITEMS, |w| w.get(items));
        self.get(list);
        Ok(())
    }

    pub(super) fn new_object(&mut self, name: &str) -> Result<(), String> {
        let size = object_size(self.module, name)?;
        // An object of no fields takes eight bytes where it lasts, so that no two things
        // of the persistent heap have one address: what keeps the static fields by value
        // and what collects the heap know a thing met before by its address (`kept.rs`,
        // `collect.rs`). In the step's arena it takes none, as before.
        let size = if size == 0 && self.lasting { 8 } else { size };
        self.whole(size as i32);
        self.allocate();
        Ok(())
    }

    /// The list's array made again `longer` (a local) long, where the list is, with its first
    /// `count` elements copied over: `items` (a local) is left the new array.
    pub(super) fn regrow(
        &mut self,
        list: u32,
        items: u32,
        count: u32,
        longer: u32,
        element: &Type,
    ) -> Result<(), String> {
        let stride = stride(self.module, element)?;
        self.beside = Some(list);
        self.array_of(longer, element)?;
        self.beside = None;
        let made = self.fresh(I32);
        self.set(made);
        for local in [made, items] {
            self.get(local);
            self.whole(ELEMENTS as i32);
            self.op(0x6A);
        }
        self.get(count);
        self.whole(stride as i32);
        self.op(0x6C);
        self.code.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
        self.store32(list, ITEMS, |w| w.get(made));
        self.get(made);
        self.set(items);
        Ok(())
    }

    /// One more change to a list, which a `foreach` over it is stopped by.
    fn changed(&mut self, list: u32) {
        self.store32(list, VERSION, |w| {
            w.load32(list, VERSION);
            w.whole(1);
            w.op(0x6A);
        });
    }

    /// Stops the step unless `at` and `count` are inside the length in `length` (a local):
    /// worked out wide, so that no sum wraps.
    fn inside(&mut self, at: u32, count: u32, length: impl FnOnce(&mut Self)) {
        self.get(at);
        self.op(0xAD);
        self.get(count);
        self.op(0xAD);
        self.op(0x7C);
        length(self);
        self.op(0xAD);
        self.op(0x56);
        self.stop_if();
    }

    /// Stops the step if any of these locals is below zero.
    fn not_below_zero(&mut self, locals: &[u32]) {
        for (at, local) in locals.iter().enumerate() {
            self.get(*local);
            if at > 0 {
                self.op(0x72);
            }
        }
        self.whole(0);
        self.op(0x48);
        self.stop_if();
    }

    /// Puts the value of `element` held in locals from `first` at `address` and `offset`.
    fn put(&mut self, address: u32, offset: u32, element: &Type, first: u32) -> Result<(), String> {
        for (at, (further, scalar)) in leaves(self.module, element)?.into_iter().enumerate() {
            self.get(address);
            self.get(first + at as u32);
            self.memory(false, scalar, offset + further);
        }
        Ok(())
    }

    fn whole_local(&mut self, value: impl FnOnce(&mut Self)) -> u32 {
        let local = self.fresh(I32);
        value(self);
        self.set(local);
        local
    }

    pub(super) fn builtin(&mut self, what: Builtin, given: &[Expr]) -> Result<(), String> {
        match what {
            // A list's elements as a span, for the engine's own C# (`dotnet/lib/FusedList.cs`):
            // its array from the first element on, as long as the list's count. It is the
            // list's until the list grows into another array.
            Builtin::Span if self.element(&given[0])?.0 == Gone::List => {
                let list = self.pointer(&given[0])?;
                self.load32(list, ITEMS);
                self.whole(ELEMENTS as i32);
                self.op(0x6A);
                self.load32(list, COUNT);
            }
            Builtin::Try
            | Builtin::Throw
            | Builtin::Rethrow
            | Builtin::Leave
            | Builtin::Defer
            | Builtin::Take => self.caught(what, given)?,
            Builtin::Span => {
                let base = self.local_of(&given[0])?;
                // None is the empty span: no address and no length.
                for address in [true, false] {
                    self.get(base);
                    self.open(0x04, I32);
                    self.get(base);
                    if address {
                        self.whole(ELEMENTS as i32);
                        self.op(0x6A);
                    } else {
                        self.memory(true, Scalar::I32, COUNT);
                    }
                    self.op(0x05);
                    self.whole(0);
                    self.close();
                }
            }
            Builtin::Slice => {
                let stride = stride(self.module, &self.element(&given[0])?.1)?;
                let span = self.local_of(&given[0])?;
                let start = self.fresh(I32);
                self.expr(&given[1])?;
                self.set(start);
                let length = self.fresh(I32);
                if let Some(wanted) = given.get(2) {
                    self.expr(wanted)?;
                    self.set(length);
                    self.inside(start, length, |w| w.get(span + 1));
                } else {
                    self.get(start);
                    self.get(span + 1);
                    self.op(0x4B);
                    self.stop_if();
                    self.get(span + 1);
                    self.get(start);
                    self.op(0x6B);
                    self.set(length);
                }
                self.get(span);
                self.scaled(start, stride);
                self.get(length);
            }
            Builtin::ListAdd => {
                let element = self.element(&given[0])?.1;
                let stride = stride(self.module, &element)?;
                let of = &*self.begun_past(&given[0], &given[1..])?;
                let list = self.local_of(of)?;
                self.expr(&given[1])?;
                let value = self.park(&element)?;
                self.some(list, of);
                self.changed(list);
                let count = self.whole_local(|w| w.load32(list, COUNT));
                let items = self.whole_local(|w| w.load32(list, ITEMS));
                // Full: an array twice as long (four the first time), as .NET's list grows.
                self.get(count);
                self.load32(items, COUNT);
                self.op(0x4F);
                self.open(0x04, EMPTY);
                let longer = self.whole_local(|w| {
                    w.load32(items, COUNT);
                    w.whole(1);
                    w.op(0x74);
                    w.whole(4);
                    w.load32(items, COUNT);
                    w.op(0x1B);
                });
                self.regrow(list, items, count, longer, &element)?;
                self.close();
                let address = self.whole_local(|w| {
                    w.get(items);
                    w.scaled(count, stride);
                });
                self.put(address, ELEMENTS, &element, value)?;
                self.store32(list, COUNT, |w| {
                    w.get(count);
                    w.whole(1);
                    w.op(0x6A);
                });
            }
            Builtin::ListAddAll => self.add_all(given)?,
            Builtin::ListClear => {
                let list = self.pointer(&given[0])?;
                self.changed(list);
                self.store32(list, COUNT, |w| w.whole(0));
            }
            Builtin::ListRemoveAt => {
                let stride = stride(self.module, &self.element(&given[0])?.1)?;
                let of = &*self.begun_past(&given[0], &given[1..])?;
                let list = self.local_of(of)?;
                let index = self.fresh(I32);
                self.expr(&given[1])?;
                self.set(index);
                self.some(list, of);
                self.get(index);
                self.load32(list, COUNT);
                self.op(0x4F);
                self.stop_if();
                let count = self.whole_local(|w| {
                    w.load32(list, COUNT);
                    w.whole(1);
                    w.op(0x6B);
                });
                self.store32(list, COUNT, |w| w.get(count));
                self.get(index);
                self.get(count);
                self.op(0x48);
                self.open(0x04, EMPTY);
                let items = self.whole_local(|w| w.load32(list, ITEMS));
                self.get(items);
                self.scaled(index, stride);
                self.whole(ELEMENTS as i32);
                self.op(0x6A);
                self.get(items);
                self.scaled(index, stride);
                self.whole((ELEMENTS + stride) as i32);
                self.op(0x6A);
                self.get(count);
                self.get(index);
                self.op(0x6B);
                self.whole(stride as i32);
                self.op(0x6C);
                self.code.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
                self.close();
                self.changed(list);
            }
            Builtin::ArrayCopy => {
                let stride = stride(self.module, &self.element(&given[0])?.1)?;
                let source = &*self.begun_past(&given[0], &given[1..])?;
                let from = self.local_of(source)?;
                let at = self.fresh(I32);
                self.expr(&given[1])?;
                self.set(at);
                let target = &*self.begun_past(&given[2], &given[3..])?;
                let to = self.local_of(target)?;
                let into = self.fresh(I32);
                self.expr(&given[3])?;
                self.set(into);
                let count = self.fresh(I32);
                self.expr(&given[4])?;
                self.set(count);
                self.some(from, source);
                self.some(to, target);
                self.not_below_zero(&[at, into, count]);
                self.inside(at, count, |w| w.load32(from, COUNT));
                self.inside(into, count, |w| w.load32(to, COUNT));
                for (base, index) in [(to, into), (from, at)] {
                    self.get(base);
                    self.scaled(index, stride);
                    self.whole(ELEMENTS as i32);
                    self.op(0x6A);
                }
                self.get(count);
                self.whole(stride as i32);
                self.op(0x6C);
                self.code.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
            }
            Builtin::FromChars => {
                // Of a list of `char` too (a `StringBuilder`'s `ToString()`): its elements,
                // as many as it has, from its array.
                let listed = self.element(&given[0])?.0 == Gone::List;
                let of = &*self.begun_past(&given[0], &given[1..])?;
                let mut chars = self.local_of(of)?;
                let at = self.fresh(I32);
                self.expr(&given[1])?;
                self.set(at);
                let count = self.fresh(I32);
                self.expr(&given[2])?;
                self.set(count);
                self.some(chars, of);
                self.not_below_zero(&[at, count]);
                self.inside(at, count, |w| w.load32(chars, COUNT));
                if listed {
                    chars = self.whole_local(|w| w.load32(chars, ITEMS));
                }
                self.array_of(count, &Type::Scalar(Scalar::Char))?;
                let made = self.fresh(I32);
                self.set(made);
                self.get(made);
                self.whole(ELEMENTS as i32);
                self.op(0x6A);
                self.get(chars);
                self.scaled(at, 2);
                self.whole(ELEMENTS as i32);
                self.op(0x6A);
                self.get(count);
                self.whole(2);
                self.op(0x6C);
                self.code.extend_from_slice(&[0xFC, 0x0A, 0x00, 0x00]);
                self.get(made);
            }
            Builtin::ArrayClear => {
                let stride = stride(self.module, &self.element(&given[0])?.1)?;
                let of = &*self.begun_past(&given[0], &given[1..])?;
                let array = self.local_of(of)?;
                let at = self.fresh(I32);
                self.expr(&given[1])?;
                self.set(at);
                let count = self.fresh(I32);
                self.expr(&given[2])?;
                self.set(count);
                self.some(array, of);
                self.not_below_zero(&[at, count]);
                self.inside(at, count, |w| w.load32(array, COUNT));
                self.get(array);
                self.scaled(at, stride);
                self.whole(ELEMENTS as i32);
                self.op(0x6A);
                self.whole(0);
                self.get(count);
                self.whole(stride as i32);
                self.op(0x6C);
                self.code.extend_from_slice(&[0xFC, 0x0B, 0x00]);
            }
        }
        Ok(())
    }

    /// A string written in the script: an array of its code units ([`Writer::filled`]).
    pub(super) fn text(&mut self, units: &[u16]) -> Result<(), String> {
        let values: Vec<u64> = units.iter().map(|unit| u64::from(*unit)).collect();
        self.filled(Scalar::Char, &values)
    }

    /// An array of numbers written in the script (a string's code units among them), from
    /// the arena: one of [`COPIED`] elements or more is copied there from the module's data
    /// segment, each element's bytes as the array holds them; a shorter one is smaller
    /// written element by element.
    pub(super) fn filled(&mut self, of: Scalar, values: &[u64]) -> Result<(), String> {
        let element = Type::Scalar(of);
        let size = stride(self.module, &element)?;
        let count = self.whole_local(|w| w.whole(values.len() as i32));
        self.array_of(count, &element)?;
        let made = self.fresh(I32);
        self.set(made);
        if values.len() >= COPIED {
            self.get(made);
            self.whole(ELEMENTS as i32);
            self.op(0x6A);
            let bytes: Vec<u8> =
                values.iter().flat_map(|bits| bits.to_le_bytes().into_iter().take(size as usize)).collect();
            self.copy(&bytes);
        } else {
            for (at, bits) in values.iter().enumerate() {
                self.get(made);
                self.expr(&Expr::Const(of, *bits))?;
                self.memory(false, of, ELEMENTS + size * at as u32);
            }
        }
        self.get(made);
        Ok(())
    }

    /// Code units written in the script, copied from the module's data segment to the
    /// address on the stack ([`Writer::copy`]).
    pub(super) fn copied(&mut self, units: &[u16]) {
        let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
        self.copy(&bytes);
    }

    /// Bytes copied by `memory.init` from the function's data segment ([`Data`]) to the
    /// address on the stack. The copy is checked as every write is: one that would end
    /// beyond the memory stops the step and writes nothing.
    fn copy(&mut self, bytes: &[u8]) {
        let (segment, at) = self.data.place(bytes);
        self.whole(at as i32);
        self.whole(bytes.len() as i32);
        self.code.extend_from_slice(&[0xFC, 0x08]);
        uleb(&mut self.code, segment as u64);
        self.code.push(0x00);
    }

    /// `foreach`: an array's and a span's length is read once; a list's count is read at
    /// each turn, and a list changed since the loop began stops the step, as .NET's does.
    pub(super) fn each(
        &mut self,
        line: u32,
        name: &str,
        of: &Type,
        over: &Expr,
        body: &[Stmt],
    ) -> Result<(), String> {
        self.at(line);
        let (gone, element) = self.element(over)?;
        if element != *of {
            return Err(format!("a `foreach` of {of:?} over elements of {element:?}"));
        }
        let stride = stride(self.module, &element)?;
        // C#'s goes on over what it began with, whatever the body does to its name.
        let over = &*self.begun(over, |name| body.iter().any(|stmt| rebinds(stmt, name)))?;
        let base = self.local_of(over)?;
        let (first, length, version) = match gone {
            Gone::Span => (base, base + 1, 0),
            Gone::Array => {
                self.some(base, over);
                let first = self.whole_local(|w| {
                    w.get(base);
                    w.whole(ELEMENTS as i32);
                    w.op(0x6A);
                });
                (first, self.whole_local(|w| w.load32(base, COUNT)), 0)
            }
            Gone::List => {
                self.some(base, over);
                (0, 0, self.whole_local(|w| w.load32(base, VERSION)))
            }
        };
        let index = self.whole_local(|w| w.whole(0));
        // What the body names or writes is not known in it, nor what it learns after it.
        let known = self.entering(&super::sure::Turns { blocks: &[body], exprs: &[] });
        let out = self.open(0x02, EMPTY);
        let top = self.open(0x03, EMPTY);
        self.line = line;
        let address = self.fresh(I32);
        if gone == Gone::List {
            self.load32(base, VERSION);
            self.get(version);
            self.op(0x47);
            self.stop_if();
            self.get(index);
            self.load32(base, COUNT);
            self.op(0x4F);
            self.jump(0x0D, out);
            self.load32(base, ITEMS);
            self.whole(ELEMENTS as i32);
            self.op(0x6A);
        } else {
            self.get(index);
            self.get(length);
            self.op(0x4F);
            self.jump(0x0D, out);
            self.get(first);
        }
        self.scaled(index, stride);
        self.set(address);
        let value = self.take(name, &Place::Memory(address, 0, element.clone(), None))?;
        self.named(name, &element, None)?;
        self.values.insert(name.to_owned(), (value, element));
        self.get(index);
        self.whole(1);
        self.op(0x6A);
        self.set(index);
        let on = self.open(0x02, EMPTY);
        self.loops.push(Loop { out, on });
        self.block(body)?;
        self.loops.pop();
        self.close();
        self.jump(0x0C, top);
        self.close();
        self.close();
        self.sure.only(&known);
        Ok(())
    }
}

/// The function every allocation calls, after the module's own: it takes the bytes wanted
/// and the line asking, gives their address (eight-aligned, zeroed), and stops the step on
/// that line, marked as the arena's, when there is not that much left before the arena's
/// end (global 2).
pub(super) fn allocator() -> wasm::Function {
    let mut code = Vec::new();
    let whole = |code: &mut Vec<u8>, value: i32| {
        code.push(0x41);
        sleb(code, i64::from(value));
    };
    // The next eight-aligned address.
    code.extend_from_slice(&[0x23, 0x01]);
    whole(&mut code, 7);
    code.push(0x6A);
    whole(&mut code, -8);
    code.extend_from_slice(&[0x71, 0x21, 0x02]);
    // Past the end, or more than is left: the line, marked, and a stop.
    code.extend_from_slice(&[0x20, 0x02, 0x23, 0x02, 0x4B]);
    code.extend_from_slice(&[0x20, 0x00, 0x23, 0x02, 0x20, 0x02, 0x6B, 0x4B, 0x72, 0x04, EMPTY, 0x20, 0x01]);
    whole(&mut code, ARENA_FULL as i32);
    code.extend_from_slice(&[0x72, 0x24, 0x00, 0x00, 0x0B]);
    // Zeroed, taken, given.
    code.extend_from_slice(&[0x20, 0x02]);
    whole(&mut code, 0);
    code.extend_from_slice(&[0x20, 0x00, 0xFC, 0x0B, 0x00]);
    code.extend_from_slice(&[0x20, 0x02, 0x20, 0x00, 0x6A, 0x24, 0x01, 0x20, 0x02]);
    wasm::Function { params: vec![I32, I32], results: vec![I32], locals: vec![I32], code, export: None }
}

/// The arena emptied, for a method a module gives out alone (a test's, a tool's): its own
/// 8 MiB after the module's own 64 KiB, which such a caller's memory must have.
pub(super) fn empty(code: &mut Vec<u8>) {
    for (value, global) in [(ARENA_BASE, 1u8), (ARENA_BASE + ARENA_SIZE, 2)] {
        code.push(0x41);
        sleb(code, i64::from(value as i32));
        code.extend_from_slice(&[0x24, global]);
    }
}

/// The arena emptied at the start of a step: where it is and where it ends are the loan's
/// words 8 and 9 (the player's to give: `fusion_room.rs`, `fusion_host.rs`).
pub(super) fn lent(code: &mut Vec<u8>) {
    for (offset, global) in [(32u8, 1u8), (36, 2)] {
        code.extend_from_slice(&[0x20, 0x00, 0x28, 0x02, offset, 0x24, global]);
    }
}
