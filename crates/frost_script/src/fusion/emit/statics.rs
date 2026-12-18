//! The statics area: what a script's static fields hold, from one step to the next.
//!
//! A module with static fields is lent one area of memory that is its own for as long as
//! the game runs, right after the step's arena (the loan's word 9 says where the arena
//! ends and so where the area starts; a method a module gives out alone has it right
//! after its own arena). Unlike the arena it is never emptied.
//!
//! ```text
//! 0   whether the classes have begun: 0 before the module's beginning ran
//! 4   the persistent heap's next free address, when a static field holds an address; after
//!     a stop for a full heap, the address its last ask would have ended at
//! 8   how many bytes the area is: the player's to write before every call, and the
//!     module's end of the heap (a constant before 16 Dec 2026)
//! 12  1 when the last collection left more than half of the heap in use: the player then
//!     makes the area larger between steps, and writes 0
//! 16  the static fields, in the trees' order, each laid out as a struct's field is
//! then, when a static field holds an array, a list, an object or a string:
//!     where the heap is next collected, once its next free address is past it ([`collector`])
//!     the persistent heap, to the area's end ([`crate::fusion::LASTING_SIZE`] to begin
//!     with): what the static fields can reach
//! ```
//!
//! The loan's words 11 and 12 say where the area's room is, at least twice the area (right
//! after it on a desktop; a page takes it apart, `fusion_host.rs`): no step keeps anything
//! there. A collection makes its copies in it, and a step that hands the static fields out
//! or puts them back writes its run there, so that neither is bound by the step's arena.
//!
//! What a static field may come to hold is made in the persistent heap and never in the
//! step's arena (`fusion/lasting.rs` finds each such `new` before a module is made).
//! Nothing in it is let go of while a step runs; between steps what the static fields no
//! longer reach is ([`collector`], `fusion/collect.rs`). A step that asks for more than
//! is left stops on its line with the heap's own mark ([`crate::fusion::LASTING_FULL`]).
//!
//! Before the first step the module runs every class's beginning once, in the order the
//! trees give ([`starter`]): what each static field is given where it is declared and the
//! static constructors, as the .NET host runs every static constructor before the first
//! step. A player asks for that alone by a step of the script after the last (`door.rs`).
use super::layout::size_align;
use super::*;
use crate::fusion::{ARENA_BASE, ARENA_SIZE};

/// Whether the classes have begun.
const BEGUN: u32 = 0;
/// The persistent heap's next free address.
const NEXT: u8 = 4;
/// How many bytes the area is.
pub(super) const SIZE: u32 = 8;
/// Whether the area wants to be larger.
pub(super) const GROW: u32 = 12;
/// Where the first static field is.
const FIRST: u32 = 16;
/// The loan's words with where the area's room starts and where it ends.
const ROOM: u8 = 44;
const ROOM_END: u8 = 48;
/// The word after the fields of an area with a heap: the heap's next free address past
/// which it is collected before the next step. Eight bytes, so the heap stays aligned.
pub(super) const LIMIT_BYTES: u32 = 8;
/// The module's globals for the area: where it starts, and where it ends.
pub(super) const BASE: u32 = 3;
pub(super) const END: u32 = 4;
/// Where the area is for a method a module gives out alone: after its own arena.
pub(super) const ALONE: u32 = ARENA_BASE + ARENA_SIZE;

/// Where each static field is in the area, with its type, and how many bytes the area is.
/// Whether a static field holds an address, so that the area has a persistent heap after
/// the fields.
pub(super) type Laid = (HashMap<String, (u32, Type)>, u32, bool);
pub(super) fn layout(module: &Module) -> Result<Laid, String> {
    let mut places = HashMap::new();
    let mut at = FIRST;
    for (name, of) in &module.statics {
        let (size, align) = size_align(module, of)?;
        at = at.div_ceil(align) * align;
        if places.insert(name.clone(), (at, of.clone())).is_some() {
            return Err(format!("two static fields are called `{name}`"));
        }
        at = at.checked_add(size).filter(|end| *end <= 1 << 20).ok_or_else(|| {
            "the script's static fields take more than 1 MiB, the most a module's statics area has".to_owned()
        })?;
    }
    let fields =
        |name: &str| module.structs.iter().find(|one| one.name == name).map(|one| one.fields.as_slice());
    let heap = module.statics.iter().any(|(_, of)| of.arena(&fields).is_some());
    Ok((places, if module.statics.is_empty() { 0 } else { at.div_ceil(8) * 8 }, heap))
}

impl<'a> Writer<'a> {
    /// Where a static field is in the area, and its type.
    pub(super) fn kept_static(&self, name: &str) -> Result<(u32, Type), String> {
        self.statics.get(name).cloned().ok_or_else(|| format!("no static field is called `{name}`"))
    }

    /// An expression's code (`expr.rs` writes it). Only what the trees say lasts is made
    /// in the persistent heap: what is worked out inside it, and after it, is the step's.
    pub(super) fn expr(&mut self, expr: &Expr) -> Result<(), String> {
        let lasting = std::mem::replace(&mut self.lasting, false);
        let done = self.written(expr);
        self.lasting = lasting;
        done
    }

    /// What the trees say lasts: made as ever, from the persistent heap (`heap.rs`'s
    /// `allocate` looks at `lasting`, which `expr` puts down again for what is inside).
    pub(super) fn lasts(&mut self, made: &Expr) -> Result<(), String> {
        self.lasting = true;
        match made {
            Expr::NewArray(of, length) => self.new_array(of, length),
            Expr::NewList(of, capacity) => self.new_list(of, capacity),
            Expr::NewObject(name) => self.new_object(name),
            Expr::Text(units) => self.text(units),
            Expr::Filled(of, values) => self.filled(*of, values),
            Expr::Builtin(what @ crate::fusion::tree::Builtin::FromChars, given) => {
                self.builtin(*what, given)
            }
            other => Err(format!("only what is made can last, and this is not: {other:?}")),
        }
    }

    /// The forms of the engine's own trees that keep the static fields (`fusion/kept.rs`):
    /// an address is a whole number already and a whole number an address; where the
    /// area starts, and the persistent heap's next free address.
    pub(super) fn whereabouts(&mut self, expr: &Expr) -> Result<(), String> {
        match expr {
            Expr::Area(next) => {
                self.with(0x23, BASE);
                if *next {
                    self.memory(true, Scalar::I32, u32::from(NEXT));
                }
                Ok(())
            }
            Expr::Addr(of) | Expr::As(_, of) => self.expr(of),
            other => Err(format!("this is no address: {other:?}")),
        }
    }

    /// A local with the address the statics area starts at.
    pub(super) fn statics_base(&mut self) -> u32 {
        let local = self.fresh(I32);
        self.with(0x23, BASE);
        self.set(local);
        local
    }
}

/// The module's beginning, to go after its own functions (and the allocator): it runs each
/// of `inits` once, in order, the first time it is called with the area as it was lent
/// (zeros), and nothing after.
pub(super) fn starter(inits: &[u32], heap: Option<u32>) -> wasm::Function {
    let mut code = vec![0x23, BASE as u8, 0x28, 0x02, BEGUN as u8, 0x04, EMPTY, 0x0F, 0x0B];
    if let Some(fields) = heap {
        // The persistent heap starts empty, right after the fields and its limit, which is
        // 0: the first step collects it, and sets the limit.
        code.extend_from_slice(&[0x23, BASE as u8, 0x23, BASE as u8, 0x41]);
        sleb(&mut code, i64::from((fields + LIMIT_BYTES) as i32));
        code.extend_from_slice(&[0x6A, 0x36, 0x02, NEXT]);
    }
    for init in inits {
        code.push(0x10);
        uleb(&mut code, u64::from(*init));
    }
    // Begun only once every class has: a beginning that stops leaves the classes not begun,
    // so the game does not go on with half of them (under .NET a class whose beginning
    // threw throws again whenever it is used).
    code.extend_from_slice(&[0x23, BASE as u8, 0x41, 0x01, 0x36, 0x02, BEGUN as u8]);
    wasm::Function { params: Vec::new(), results: Vec::new(), locals: Vec::new(), code, export: None }
}

/// What collects the persistent heap, to go after the module's beginning: called before a
/// step, when no method is running and the step's arena is empty. It does nothing while the
/// heap's next free address is not past the limit the area keeps after the fields (0 before
/// the first collection; `ahead` 0, a test's switch: before every step). Then `collect`,
/// the trees' own function (`fusion/collect.rs`), copies what the static fields reach into
/// the room past the area (its caller makes the room the arena for it: [`room`]), each
/// address in a copy the one it will have, and gives the static fields theirs; the copies
/// are put down at the heap's start, the heap's next free address is after them, the limit
/// is twice what they take and `ahead` more past the heap's start, half of the heap at
/// most, and the area's [`GROW`] word says whether they take more than half of it.
///
/// So whether a heap is collected is a number of the heap alone: at the same steps
/// however often a run is played. And a step begins with half of the heap free, or with
/// nothing in it but what the static fields hold: one that asks for more than is left
/// ([`allocator`]) either makes more than half a heap by itself or has no room for what
/// it makes beside what is held, collected or not. When a heap is collected is not seen
/// (`fusion/collect.rs` says why); how much of it a step finds used is what the player
/// copies before it, for a step that stops (`fusion_room.rs`): a game whose static fields
/// hold little, and make garbage of it each step, copies little.
pub(super) fn collector(fields: u32, collect: u32, ahead: u32) -> wasm::Function {
    let mut code = Vec::new();
    let limit = |code: &mut Vec<u8>, op: u8| {
        code.extend_from_slice(&[op, 0x02]);
        uleb(code, u64::from(fields));
    };
    if ahead > 0 {
        code.extend_from_slice(&[0x23, BASE as u8, 0x28, 0x02, NEXT, 0x23, BASE as u8]);
        limit(&mut code, 0x28);
        code.extend_from_slice(&[0x4D, 0x04, EMPTY, 0x0F, 0x0B]);
    }
    // Where the heap starts: the first eight-aligned address after the fields and the
    // limit (local 0); and half of the heap, to the area's end (local 3).
    code.extend_from_slice(&[0x23, BASE as u8, 0x41]);
    sleb(&mut code, i64::from((fields + LIMIT_BYTES) as i32 + 7));
    code.extend_from_slice(&[0x6A, 0x41]);
    sleb(&mut code, -8);
    code.extend_from_slice(&[0x71, 0x21, 0x00]);
    code.extend_from_slice(&[0x23, END as u8, 0x20, 0x00, 0x6B, 0x41, 0x01, 0x76, 0x21, 0x03, 0x20, 0x00]);
    // Where the copies start (local 1), and how many bytes they are: up to the arena's
    // next free address (local 2); the arena is the room past the area while it runs.
    code.push(0x10);
    uleb(&mut code, u64::from(collect));
    code.extend_from_slice(&[0x21, 0x01, 0x23, 0x01, 0x20, 0x01, 0x6B, 0x21, 0x02]);
    code.extend_from_slice(&[0x20, 0x00, 0x20, 0x01, 0x20, 0x02, 0xFC, 0x0A, 0x00, 0x00]);
    // The heap's next free address is after them.
    code.extend_from_slice(&[0x23, BASE as u8, 0x20, 0x00, 0x20, 0x02, 0x6A, 0x36, 0x02, NEXT]);
    // Whether they take more than half of the heap: the player makes it larger then.
    code.extend_from_slice(&[0x23, BASE as u8, 0x20, 0x02, 0x20, 0x03, 0x4B, 0x36, 0x02, GROW as u8]);
    // And the limit: the heap's start and the least of twice them and `ahead`, and half
    // of the heap (what they take is under 1 GiB and `ahead` at most 1 GiB, so twice it
    // and `ahead` is no overflow of an unsigned word).
    code.extend_from_slice(&[0x23, BASE as u8, 0x20, 0x02, 0x20, 0x02, 0x6A, 0x41]);
    sleb(&mut code, i64::from(ahead as i32));
    code.extend_from_slice(&[0x6A, 0x22, 0x01, 0x20, 0x03, 0x20, 0x01, 0x20, 0x03]);
    code.extend_from_slice(&[0x49, 0x1B, 0x20, 0x00, 0x6A]);
    limit(&mut code, 0x36);
    wasm::Function { params: Vec::new(), results: Vec::new(), locals: vec![I32; 4], code, export: None }
}

/// Says where the area is, and how large, and begins the classes, for a method a module
/// gives out alone: its room is twice the area, after it.
pub(super) fn alone(code: &mut Vec<u8>, bytes: u32, starter: u32) {
    for (value, global) in [(ALONE, BASE), (ALONE + bytes, END)] {
        code.push(0x41);
        sleb(code, i64::from(value as i32));
        code.extend_from_slice(&[0x24, global as u8]);
    }
    code.extend_from_slice(&[0x23, BASE as u8, 0x41]);
    sleb(code, i64::from(bytes as i32));
    code.extend_from_slice(&[0x36, 0x02, SIZE as u8]);
    code.push(0x10);
    uleb(code, u64::from(starter));
}

/// The same at the start of a step: the area starts where the loan's word 9 says the arena
/// ends (`fusion_room.rs`, `fusion_host.rs`), and is as many bytes as its own word says.
pub(super) fn lent(code: &mut Vec<u8>, starter: u32) {
    code.extend_from_slice(&[0x20, 0x00, 0x28, 0x02, 36, 0x24, BASE as u8]);
    code.extend_from_slice(&[0x23, BASE as u8, 0x23, BASE as u8, 0x28, 0x02, SIZE as u8]);
    code.extend_from_slice(&[0x6A, 0x24, END as u8]);
    code.push(0x10);
    uleb(code, u64::from(starter));
}

/// The step's arena made the area's room as the loan's words 11 and 12 say it (local 0 is
/// the loan), to `end` when it is said (an address on the stack's top when this is
/// written): what a collection copies through, and what a hand-out or a put back writes
/// its run in. The arena's own is lent again after it (`heap::lent`).
pub(super) fn room(code: &mut Vec<u8>, end: Option<u32>) {
    code.extend_from_slice(&[0x20, 0x00, 0x28, 0x02, ROOM, 0x24, 0x01]);
    match end {
        Some(local) => {
            code.push(0x20);
            uleb(code, u64::from(local));
        }
        None => code.extend_from_slice(&[0x20, 0x00, 0x28, 0x02, ROOM_END]),
    }
    code.extend_from_slice(&[0x24, 0x02]);
}

/// The room of a method given out alone, twice its area right after it, made the arena for
/// its collector: what that copied through it is the heap's after it, and the arena is
/// emptied again.
pub(super) fn alone_room(code: &mut Vec<u8>, bytes: u32) {
    for (value, global) in [(ALONE + bytes, 1u8), (ALONE + 3 * bytes, 2)] {
        code.push(0x41);
        sleb(code, i64::from(value as i32));
        code.extend_from_slice(&[0x24, global]);
    }
}

/// The function everything that lasts is made by, after the arena's own allocator: it
/// takes the bytes wanted and the line asking, gives their address in the persistent heap
/// (eight-aligned, zeroed), and stops the step on that line, marked as the heap's, when
/// there is not that much left before the area's end.
pub(super) fn allocator() -> wasm::Function {
    let mut code = Vec::new();
    let whole = |code: &mut Vec<u8>, value: i32| {
        code.push(0x41);
        sleb(code, i64::from(value));
    };
    // The next eight-aligned address.
    code.extend_from_slice(&[0x23, BASE as u8, 0x28, 0x02, NEXT]);
    whole(&mut code, 7);
    code.push(0x6A);
    whole(&mut code, -8);
    code.extend_from_slice(&[0x71, 0x21, 0x02]);
    // Past the end, or more than is left: where the ask would have ended, for the player
    // to make the area that large (a sum past 4 GiB wraps below the area's end, which the
    // player reads as more than it can give), the line, marked, and a stop.
    code.extend_from_slice(&[0x20, 0x02, 0x23, END as u8, 0x4B]);
    code.extend_from_slice(&[0x20, 0x00, 0x23, END as u8, 0x20, 0x02, 0x6B, 0x4B, 0x72, 0x04, EMPTY]);
    code.extend_from_slice(&[0x23, BASE as u8, 0x20, 0x02, 0x20, 0x00, 0x6A, 0x36, 0x02, NEXT, 0x20, 0x01]);
    whole(&mut code, crate::fusion::LASTING_FULL as i32);
    code.extend_from_slice(&[0x72, 0x24, 0x00, 0x00, 0x0B]);
    // Zeroed, taken, given.
    code.extend_from_slice(&[0x20, 0x02]);
    whole(&mut code, 0);
    code.extend_from_slice(&[0x20, 0x00, 0xFC, 0x0B, 0x00]);
    code.extend_from_slice(&[0x23, BASE as u8, 0x20, 0x02, 0x20, 0x00, 0x6A, 0x36, 0x02, NEXT, 0x20, 0x02]);
    wasm::Function { params: vec![I32, I32], results: vec![I32], locals: vec![I32], code, export: None }
}
