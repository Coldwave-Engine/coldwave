//! The memory a game's Fusion code runs in on a desktop or a phone, and what goes in and
//! out of it: safe code over the one call in `fusion_native.rs`.
//!
//! A Fusion module takes 32-bit addresses into one memory. In a browser that memory is
//! the player's own, so the world's columns are lent where they are. Here the memory of a
//! step is the world's one arena (`frost_core`'s `World::memory`,
//! docs/design/world-arena.md): every column of numbers of every part is in it already, so
//! a column the step takes is lent as its place in that buffer and nothing of it is
//! copied, in or out. Below the columns the arena has a head, which this file asks for and
//! lays out as the module's door expects (`fusion/emit/door.rs`); the compiled code is
//! handed that one buffer and nothing else. Every column of a part the step is lent is
//! taken for writing once the step has returned, as `Lent::fill` takes it for .NET, so
//! that the world's marks of what changed are the same under both hosts, and is held to
//! the rule below where the script may write it.
//!
//! The head is the step's and holds nothing from step to step. What a module keeps (its
//! static fields and its persistent heap, the statics area) is this file's, in a buffer of
//! its own with the same layout up to the kept numbers: the area is copied into the head
//! before a step and, when the step ended and changed it, back. The calls that are no
//! step (counting the scripts, beginning the classes, handing the static fields out and
//! putting them back) run in that buffer alone and never see a world.
//!
//! ```text
//! 0        the module's own 64 KiB (its kept struct while a step runs)
//! 65536    the step's arena, 8 MiB, for a module that takes from it (its description
//!          says `arena`); none for one that does not, and the loan is at 65536
//! then     the module's statics area, for a module with static fields (its description
//!          says `statics` and how many bytes it begins with): what they hold from step
//!          to step; made larger between steps as its persistent heap fills, in place
//! then     the area's room, twice the area: a collection's copies, and a run of the
//!          static fields handed out or put back (`fusion/emit/statics.rs`)
//! LOAN     the loan: eight 32-bit words (`fusion/door.c` says which), and for a module
//!          with an arena two more: where it starts (65536) and where it ends; word 10
//!          is where the ring is, while a step runs (0 otherwise); words 11 and 12 where
//!          the room starts and ends, which is the loan; thirteen words in all
//! then     the script's kept numbers, a `double` each
//! then     the ring the step writes its sets down in (`csharp/calls/pending.rs`)
//! then     two counts a part; an address a part; an address a column of each part
//! then     each part's three lists the step takes (its slots, its rows by slot, the uses
//!          of every slot), copied in: they are the world's index, and read only
//! HEAD     the head's end; from here the world's columns, each on a 16-byte boundary
//! ```
//!
//! After a step a not-a-number in a column the script may write is written as the one
//! quiet not-a-number ([`crate::lent::one_nan32`] says why), where the column holds one
//! that is not, and a true-or-false it may write is made 0 or 1.
//!
//! A module whose persistent heap a step may fill may stop and run again
//! (`fusion_again.rs`): the columns such a step may write are kept before it and put back
//! before it runs again.
//!
//! **What the game's code asks of the engine** while a step runs (`World.Find`,
//! `Sound.Play` and their kin: the module's import `engine.call`) comes back here through
//! the door ([`Room::step`]'s answerer), with the world: the call's numbers and texts are
//! read out of its memory, every address checked against its length, [`Calls::answer`]
//! answers as it answers a script .NET runs, and the numbers go back. Nothing of the world
//! is changed by a call (what it asks to change is done when the step returns,
//! `calls.rs`), so no column moves while the step's code runs over them, and the world
//! refuses to move one meanwhile (`World::hold_memory`). A call that reads the world's
//! columns finds the step's own writes there, as under .NET.
//!
//! `FROST_FUSION_TAPE=FILE` keeps what the door was handed: every call is appended to the
//! file as [`TAPED`] and where the loan's words are (four bytes each, least first), the
//! memory's size (eight bytes), the memory before the call and the memory after it. The
//! loan's place is the tape's own, since it moves as the statics area's room grows: a
//! replay reads it there and is never told it. `tests/fusion_oracle/replay.c` plays such a file through a library
//! and says whether it leaves the same bytes: how the same C built for another processor
//! is held to this one, and how a step that went wrong is looked at outside the player.
//! A tape does not keep what the engine answered: a step that asks the engine is replayed
//! with every call refused, so it is no proof of such a step.

use std::path::{Path, PathBuf};

use frost_core::{FieldType, World};

use crate::csharp::calls::Calls;
use crate::fusion_host::Since;
use crate::fusion_native::Door;
use crate::lent::{odd32, odd64, one_nan32, one_nan64, Lending, Written};

mod asked;

/// The module's own memory, below what the player lends it, when it has no arena.
const OWN: usize = crate::fusion::ARENA_BASE as usize;
/// What begins each call of a tape (`FROST_FUSION_TAPE`): "TAP2" read as a number, least
/// byte first, which a tape made before calls said where their loan was cannot begin with
/// (it began with a memory's size, a whole number of 64 KiB pages).
const TAPED: u32 = u32::from_le_bytes(*b"TAP2");
/// The door's ABI this player speaks (`FROST_FUSION_ABI` in `fusion/door.c`).
const ABI: i32 = 9;
/// The door's answer for an address outside the memory (`FROST_FUSION_OUT`).
pub(crate) const OUT: i32 = -0x7FFF_0002;

/// Where a game's Fusion code compiled for this machine is, from the game's folder:
/// `csharp/fusion.dylib` on macOS (`.so` on Linux), beside where a game's C# compiled by
/// .NET ahead of time goes.
pub fn fusion_native_name() -> String {
    format!("csharp/fusion.{}", std::env::consts::DLL_EXTENSION)
}

/// Where a phone's player finds the same library, by the names its system's loader takes:
/// a framework of the iOS app, and a library of the Android app beside the player.
pub const FUSION_PHONE: [&str; 2] =
    ["@executable_path/Frameworks/ColdwaveFusion.framework/ColdwaveFusion", "libvenfusion.so"];

/// The memory and the door.
#[derive(Default)]
pub(crate) struct Room {
    folder: Option<PathBuf>,
    door: Option<Door>,
    /// The module's own buffer: what the calls that are no step run in, and where the
    /// statics area is from step to step.
    memory: Vec<u8>,
    /// A step's table as it is laid out: the address of each column and list of each part.
    table: Vec<u32>,
    /// Where each part's three lists go in the head, for those the step takes.
    lists: Vec<[Option<usize>; 3]>,
    /// Whether the module takes from the step's arena, which is then below the loan.
    arena: bool,
    /// How many bytes the module's statics area is, after the arena and below the loan:
    /// what its static fields hold from step to step.
    statics: usize,
    /// How many bytes the area's room is, after it and below the loan.
    room: usize,
    /// Whether the area has a persistent heap, which a step may fill.
    heap: bool,
    /// The world's columns a stopped step may have written, kept to be put back before it
    /// runs again (`fusion_again.rs`); and what the stop asked the area to reach.
    columns: crate::fusion_again::Columns,
    asked: Option<u64>,
    /// Which bytes of the statics area the last step changed, when it ran to its end and
    /// changed few ([`Room::left`]); none for a step that stopped or changed many.
    changed: Option<Vec<usize>>,
    /// What of the statics area the last step that ended wrote over, until it is known that
    /// nothing the step asked for is refused ([`Room::undo`]).
    over: Over,
    /// What a world's head is marked with while its statics area is this room's own, byte
    /// for byte, as far as it is used: the step then copies nothing in. Another number
    /// whenever the room's own changes outside a step.
    mark: u64,
    /// What the stop that ended the last call says ([`Room::said`]).
    said: Option<String>,
    /// The file `FROST_FUSION_TAPE` names.
    tape: Option<PathBuf>,
}

/// How many changed bytes of the statics area a step is still quiet with: more than any
/// module's counters are.
const QUIET: usize = 256;

/// How much of the statics area is compared, and kept to be put back, in one piece.
const PAGE: usize = 4096;

/// Whether two pieces of one length are the same bytes. Every byte of a block is looked at,
/// with no way out in between, which the compiler makes wide instructions of: half as many
/// as the system's own compare.
fn same(one: &[u8], other: &[u8]) -> bool {
    one.chunks(512).zip(other.chunks(512)).all(|(one, other)| {
        one.iter().zip(other).fold(0, |differs, (one, other)| differs | (one ^ other)) == 0
    })
}

/// The pages of the statics area a step wrote over, as they were before it (one piece, the
/// whole area, for a step that took from the heap): where each is in the room's own buffer and
/// how much of it was used, and their bytes one after another, in buffers used again from step
/// to step.
#[derive(Default)]
struct Over {
    pages: Vec<(usize, usize)>,
    bytes: Vec<u8>,
}

/// A number no room has marked a head with before.
fn mark() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn word(memory: &mut [u8], at: usize, value: u32) {
    memory[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

impl Room {
    /// The module takes from the step's arena: what the player lends goes above it.
    pub(crate) fn arena(&mut self) {
        self.arena = true;
    }

    /// The module has static fields: its statics area of `bytes` (as the description says
    /// it begins) goes after the arena, and its room after it.
    pub(crate) fn statics(&mut self, bytes: usize) {
        let (bytes, heap) = crate::fusion_again::first_area(bytes);
        self.statics = self.statics.max(bytes.next_multiple_of(16));
        self.heap |= heap;
        self.room = self.room.max(2 * self.statics);
    }

    /// Makes the memory at least `size` bytes, zeros past what it held. A larger memory is
    /// taken zeroed from the system and what it held copied in, so that what is never
    /// written of it (most of a large area's room) is never touched; half as large again
    /// as asked, so that a memory that grows a little each step is taken anew seldom.
    fn reserve(&mut self, size: usize) {
        if size > self.memory.len() {
            let mut larger = vec![0; size.max(self.memory.len() + self.memory.len() / 2)];
            larger[..self.memory.len()].copy_from_slice(&self.memory);
            self.memory = larger;
        }
    }

    /// Whether the statics area has a persistent heap, which a step may fill.
    pub(crate) fn heap(&self) -> bool {
        self.heap
    }

    /// How many bytes the statics area is now.
    pub(crate) fn area(&self) -> usize {
        self.statics
    }

    /// Makes the statics area `bytes` large, in place: nothing in it moves, and the room
    /// and the loan go above it. Between steps only.
    pub(crate) fn grow(&mut self, bytes: usize) {
        self.statics = bytes;
        self.room = self.room.max(2 * bytes);
        self.mark = mark();
    }

    /// Whether the last collection left more than half of the heap in use (the area's
    /// word 12, `fusion/emit/statics.rs`), which it then forgets.
    pub(crate) fn wants_more(&mut self) -> bool {
        let at = self.kept() + 12;
        let wants = self.heap && self.memory.get(at..at + 4).is_some_and(|word| word != [0; 4]);
        if wants {
            self.mark = mark();
            word(&mut self.memory, at, 0);
        }
        wants
    }

    /// What the last step, stopped on a full heap, asked the area to reach: it runs again
    /// once the area is that large, with the world's columns it wrote put back first.
    pub(crate) fn asked(&mut self, world: &mut World, components: &[Lending]) -> Option<u64> {
        let asked = self.asked.take()?;
        self.columns.put_back(world, components);
        Some(asked)
    }

    /// Where the arena ends, which is where the statics area starts.
    fn kept(&self) -> usize {
        OWN + if self.arena { crate::fusion::ARENA_SIZE as usize } else { 0 }
    }

    /// Where the loan's eight words are: after the area's room, which ends there.
    fn loan(&self) -> usize {
        self.kept() + self.statics + self.room
    }

    /// Where a script's kept numbers are: after the loan's thirteen words, on eight bytes.
    fn numbers(&self) -> usize {
        self.loan() + 56
    }

    /// How much of the statics area in `memory` is used: the static fields, and the
    /// persistent heap up to its next free address (the area's second word, when it has a
    /// heap).
    fn used(&self, memory: &[u8]) -> usize {
        let start = self.kept();
        let next = memory
            .get(start + 4..start + 8)
            .map_or(0, |word| u32::from_le_bytes(word.try_into().expect("four bytes")) as usize);
        if next > start && next <= start + self.statics {
            next - start
        } else {
            self.statics.min(memory.len().saturating_sub(start))
        }
    }

    /// Begins the module's classes: a step of the script after the last (`count`), which
    /// gives every static field its first value and answers 1.
    pub(crate) fn begin(&mut self, count: usize) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers();
        self.reserve(size);
        self.call(door, [count as u32, 0, 0, size as u32, 0, 0, 2], size)
    }

    /// What the static fields of the script `entry` (of `count`) hold, as the numbers the
    /// module hands out (`fusion/kept.rs`), written over `into`: a step of the script
    /// `count + 1 + entry`, which leaves them in the step's arena and says where in the
    /// loan's words 1 and 2.
    pub(crate) fn save(&mut self, count: usize, entry: usize, into: &mut Vec<f64>) -> Result<(), String> {
        let door = self.door()?;
        // In the area's room: a larger room, while one is too small for the run.
        let answer = loop {
            let size = self.numbers();
            self.reserve(size);
            let words = [(count + 1 + entry) as u32, 0, 0, size as u32, 0, 0, 2];
            let answer = self.call(door, words, size)?;
            let full = answer < 0 && answer.unsigned_abs() & crate::fusion::ARENA_FULL != 0;
            let more = self.loan() + self.room <= u32::MAX as usize;
            if !full || !more || !crate::fusion_again::may_grow(self.room) {
                break answer;
            }
            self.room *= 2;
        };
        let loan = self.loan();
        let read = |at: usize| u32::from_le_bytes(self.memory[at..at + 4].try_into().expect("four bytes"));
        let (at, many) = (read(loan + 4) as usize, read(loan + 8) as usize);
        let held = self.memory.get(at..at + many * 8).filter(|_| answer == 0 && at >= OWN);
        let held = held.ok_or_else(|| crate::fusion_host::unwritten(answer))?;
        into.clear();
        into.extend(held.as_chunks::<8>().0.iter().map(|bytes| f64::from_le_bytes(*bytes)));
        Ok(())
    }

    /// The static fields as they are before the module's classes begin: nothing, so that
    /// [`Room::begin`] gives each its first value again.
    pub(crate) fn unbegun(&mut self) {
        let (start, end) = (self.kept(), self.loan().min(self.memory.len()));
        self.mark = mark();
        if start < end {
            self.memory[start..end].fill(0);
        }
    }

    /// Empties the static fields and the persistent heap for the fields to be put back:
    /// a step of the script `2 * count + 1`.
    pub(crate) fn emptied(&mut self, count: usize) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers();
        self.reserve(size);
        self.call(door, [(2 * count + 1) as u32, 0, 0, size as u32, 0, 0, 2], size)
    }

    /// Gives the static fields of the script `entry` what `numbers` say: a step of the
    /// script `2 * count + 2 + entry`, with the numbers at the top of the step's arena.
    pub(crate) fn put_back(&mut self, count: usize, entry: usize, numbers: &[f64]) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers();
        self.reserve(size);
        // At the room's top; the module makes a list of the objects below them.
        self.room = self.room.max(crate::fusion_again::room_for(numbers));
        let size = self.numbers();
        self.reserve(size);
        let at = (self.loan() - numbers.len() * 8) & !7;
        for (number, bytes) in numbers.iter().zip(self.memory[at..].as_chunks_mut::<8>().0) {
            *bytes = number.to_le_bytes();
        }
        let words = [(2 * count + 2 + entry) as u32, at as u32, numbers.len() as u32, size as u32, 0, 0, 2];
        self.call(door, words, size)
    }

    /// Says where the game's own files are: the library is looked for from there.
    pub(crate) fn at(&mut self, folder: &Path) {
        let here = || std::env::current_dir().ok();
        self.folder = if folder.as_os_str().is_empty() { here() } else { std::path::absolute(folder).ok() };
        self.tape = std::env::var_os("FROST_FUSION_TAPE").map(PathBuf::from);
    }

    /// The door, opened the first time it is asked for and held to this player's ABI.
    fn door(&mut self) -> Result<Door, String> {
        if let Some(door) = self.door {
            return Ok(door);
        }
        let name = fusion_native_name();
        let beside =
            self.folder.as_ref().map(|folder| folder.join(&name)).filter(|library| library.is_file());
        let door = match beside {
            Some(library) => Door::open(&library)?,
            // A phone's player: the library is where the system loads an app's own code from.
            None => FUSION_PHONE.iter().find_map(|library| Door::open(Path::new(library)).ok()).ok_or_else(
                || format!("the game has no `{name}`, its C# compiled by Fusion for this machine, which it is played with here: export it again with `frost export`"),
            )?,
        };
        let (loan, numbers) = (self.loan(), self.numbers());
        self.reserve(numbers);
        word(&mut self.memory, loan + 24, 3);
        let mut memory = std::mem::take(&mut self.memory);
        let answered = door.call(&mut &mut memory[..numbers], |memory| memory, loan as u32, &mut |_, _| -1);
        let answer = self.answered(answered, &memory[..numbers]);
        self.memory = memory;
        if answer != Ok(ABI) {
            return Err(format!(
                "`{name}` was compiled for another engine than this player: export the game again with `frost export`"
            ));
        }
        self.door = Some(door);
        Ok(door)
    }

    /// Writes the loan's words into `memory`, a buffer laid out as this room's.
    fn lend(&self, memory: &mut [u8], words: [u32; 7], ring: usize) {
        let loan = self.loan();
        for (at, value) in words.into_iter().enumerate() {
            word(memory, loan + at * 4, value);
        }
        if self.arena || self.statics > 0 {
            // Words 8 and 9: the arena, from the end of the module's own memory to where
            // the statics area starts (the loan, for a module with none); words 11 and 12,
            // where the area's room starts and ends, which is the loan; and the area's own
            // word of how many bytes it is.
            let kept = self.kept() as u32;
            word(memory, loan + 32, OWN as u32);
            word(memory, loan + 36, kept);
            word(memory, loan + 44, kept + self.statics as u32);
            word(memory, loan + 48, loan as u32);
            if self.statics > 0 {
                word(memory, self.kept() + 8, self.statics as u32);
            }
        }
        word(memory, loan + 40, ring as u32);
    }

    /// Appends a call to the tape, when one is kept: the memory before it and after it.
    fn taped(&self, before: Option<Vec<u8>>, after: &[u8]) {
        let (Some(tape), Some(before)) = (&self.tape, before) else { return };
        // A tape that cannot be written is a tape that is short: the game goes on.
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(tape) {
            use std::io::Write;
            let _ = file.write_all(&TAPED.to_le_bytes());
            let _ = file.write_all(&(self.loan() as u32).to_le_bytes());
            let _ = file.write_all(&(after.len() as u64).to_le_bytes());
            let _ = file.write_all(&before).and_then(|()| file.write_all(after));
        }
    }

    /// The door's answer in `memory` after a call it `answered`, and what a stop said.
    fn answered(&mut self, answered: bool, memory: &[u8]) -> Result<i32, String> {
        if !answered {
            return Err("Fusion's door refused the memory it was handed".to_owned());
        }
        let loan = self.loan();
        let answer = i32::from_le_bytes(memory[loan + 28..loan + 32].try_into().expect("four bytes"));
        self.said = if answer < 0 { said(memory) } else { None };
        Ok(answer)
    }

    /// One call that is no step, with the loan's words, over the first `size` bytes of the
    /// room's own buffer: such a call asks nothing of the engine.
    fn call(&mut self, door: Door, words: [u32; 7], size: usize) -> Result<i32, String> {
        let mut memory = std::mem::take(&mut self.memory);
        self.lend(&mut memory, words, 0);
        let before = self.tape.as_ref().map(|_| memory[..size].to_vec());
        let answered =
            door.call(&mut &mut memory[..size], |memory| memory, self.loan() as u32, &mut |_, _| -1);
        self.taped(before, &memory[..size]);
        let answer = self.answered(answered, &memory[..size]);
        self.memory = memory;
        (self.changed, self.mark) = (None, mark());
        answer
    }

    /// How many scripts the game's module holds.
    pub(crate) fn count(&mut self) -> Result<usize, String> {
        let door = self.door()?;
        let count = self.call(door, [0; 7], self.numbers())?;
        usize::try_from(count).map_err(|_| "the Fusion module could not be counted".to_owned())
    }

    /// A script's kept numbers as they are before any step. The door's answer: 0 for done.
    pub(crate) fn fresh(&mut self, entry: usize, numbers: &mut [f64]) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers() + numbers.len() * 8;
        self.reserve(size);
        let words = [entry as u32, 0, 0, self.numbers() as u32, 0, 0, 1];
        let answer = self.call(door, words, size)?;
        self.numbers_out(&self.memory, numbers);
        Ok(answer)
    }

    fn numbers_out(&self, memory: &[u8], numbers: &mut [f64]) {
        let at = self.numbers();
        for (number, bytes) in numbers.iter_mut().zip(memory[at..].as_chunks::<8>().0) {
            *number = f64::from_le_bytes(*bytes);
        }
    }

    /// One step of the script `entry` over `components` (with which of their columns it
    /// may write, and which it takes at all), with its kept `numbers`: the head is laid
    /// out below the world's columns, the compiled step runs over the world's memory, and
    /// the columns of the parts it was lent are taken as written. What it asks of the
    /// engine meanwhile, `calls` answers. The door's answer: 0 for done, below 0 for a stop
    /// (the columns are as far as the step got, as under .NET).
    pub(crate) fn step(
        &mut self,
        world: &mut World,
        entry: usize,
        (components, written, used): (&[Lending], &Written, &Written),
        (numbers, calls): (&mut [f64], &mut Calls),
        seconds: f32,
    ) -> Result<i32, String> {
        let door = self.door()?;
        let _span = frost_profile::span("fusion.copy");
        let lending = frost_profile::span("fusion.in");
        let takes = |at: usize, column: usize| {
            used.get(at).and_then(Option::as_ref).is_none_or(|used| used.get(column).is_none_or(|on| *on))
        };
        // Where everything goes in the head: a list the step does not take has no room.
        let kept = self.numbers();
        let ring = (kept + numbers.len() * 8).next_multiple_of(16);
        let counts = ring + calls.ring_bytes();
        let parts = counts + components.len() * 8;
        let tables = parts + components.len() * 4;
        let mut end = tables + components.iter().map(|(_, fields)| (fields.len() + 3) * 4).sum::<usize>();
        self.lists.clear();
        for (at, (component, fields)) in components.iter().enumerate() {
            let lists = [world.len(*component), world.rows_by_slot(*component).len(), world.uses().len()];
            let mut places = [None; 3];
            for (list, rows) in
                lists.into_iter().enumerate().filter(|(list, _)| takes(at, fields.len() + list))
            {
                end = end.next_multiple_of(16);
                places[list] = Some(end);
                end += rows * 4;
            }
            self.lists.push(places);
        }
        self.reserve(kept);
        world.head(end);
        if u32::try_from(world.memory().len()).is_err() {
            return Err("the world's columns are more than the 4 GiB a Fusion module addresses".to_owned());
        }
        // The address of each column the step takes, which is its place in the world's
        // memory, and of each list. One it is not lent, or does not take, has none, as a
        // null pointer elsewhere.
        self.table.clear();
        for (at, ((component, fields), lists)) in components.iter().zip(&self.lists).enumerate() {
            for column in 0..fields.len() {
                let placed = world.placed(*component, column).filter(|_| takes(at, column));
                self.table.push(placed.map_or(0, |placed| placed as u32));
            }
            self.table.extend(lists.iter().map(|list| list.map_or(0, |list| list as u32)));
        }
        // A step that stops and runs again finds the columns it may write as they were.
        let mut columns = std::mem::take(&mut self.columns);
        if self.heap {
            columns.keep(world, (components, written, used));
        }
        calls.steadied(world);
        let words = [
            entry as u32,
            parts as u32,
            counts as u32,
            kept as u32,
            seconds.to_bits(),
            world.uses().len() as u32,
            2,
        ];
        // The head's statics area is the room's own already when the last step left it there.
        let (start, area, marked) = (self.kept(), self.used(&self.memory), world.head_mark());
        world.mark_head(0);
        let rows: Vec<[u32; 2]> = components
            .iter()
            .map(|(component, _)| [world.len(*component) as u32, world.rows_by_slot(*component).len() as u32])
            .collect();
        {
            // The static fields as they are, the loan, the numbers, the ring, the counts
            // and the addresses.
            let own = marked == 0 || marked != self.mark;
            let memory = world.memory_mut();
            if own {
                memory[start..start + area].copy_from_slice(&self.memory[start..start + area]);
            }
            self.lend(memory, words, ring);
            for (number, bytes) in numbers.iter().zip(memory[kept..].as_chunks_mut::<8>().0) {
                *bytes = number.to_le_bytes();
            }
            calls.lend_ring(&mut memory[ring..counts]);
            let mut table = tables;
            for (at, ((_, fields), rows)) in components.iter().zip(&rows).enumerate() {
                word(memory, counts + at * 8, rows[0]);
                word(memory, counts + at * 8 + 4, rows[1]);
                word(memory, parts + at * 4, table as u32);
                table += (fields.len() + 3) * 4;
            }
            for (to, address) in memory[tables..].as_chunks_mut::<4>().0.iter_mut().zip(&self.table) {
                *to = address.to_le_bytes();
            }
        }
        for ((component, _), lists) in components.iter().zip(&self.lists) {
            world.lists_into_memory(*component, *lists);
        }
        drop(lending);
        let before = self.tape.as_ref().map(|_| world.memory().to_vec());
        let answered = {
            let _span = frost_profile::span("fusion.native");
            let mut answerer = |world: &mut World, asked: [i32; 8]| {
                // A read by a site's key: no call in the step's order, so nothing is taken
                // from the ring.
                if asked[0] & 0xFFFF == crate::fusion::ENGINE_READ as i32 {
                    return asked::read(world, calls, asked);
                }
                // What the step wrote down in its ring comes before the call.
                if let Err(message) = calls.crossing(&mut world.memory_mut()[ring..counts]) {
                    calls.failure = message;
                    return -1;
                }
                asked::answered(world, calls, asked)
            };
            // While the step's code runs over the world's memory, no column may move.
            world.hold_memory(true);
            let loan = self.loan() as u32;
            let called = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                door.call(world, World::memory_mut, loan, &mut answerer)
            }));
            world.hold_memory(false);
            called.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        };
        self.taped(before, world.memory());
        self.changed = None;
        let answer = self.answered(answered, world.memory());
        // A step that stopped on a full heap, which the area can be made large enough for:
        // what it asked for, and nothing it wrote down is handed over, for it runs again
        // (`fusion_again.rs`).
        let full = matches!(answer, Ok(at) if self.heap && at < 0 && at.unsigned_abs() & crate::fusion::LASTING_FULL != 0);
        if full {
            let next =
                world.memory()[start + 4..start + 8].try_into().map(u32::from_le_bytes).unwrap_or(0) as usize;
            let asked = if next > start + self.statics { (next - start) as u64 } else { u64::MAX };
            if crate::fusion_again::larger(self.statics, asked).is_ok() {
                self.asked = Some(asked);
            }
        }
        if self.asked.is_none() {
            columns.forget();
        }
        self.columns = columns;
        // A step that runs again gives nothing back: its columns are put back before it
        // does ([`Room::asked`]), and the static fields are this room's, as before it.
        if self.asked.is_some() {
            return answer;
        }
        // What it wrote down is handed over before the step is over (and is put away when
        // the door itself failed).
        let gathered = calls.gather(&mut world.memory_mut()[ring..counts]);
        let ended = calls.end_pending(world, *answer.as_ref().unwrap_or(&0), gathered);
        let answer = answer.map(|_| ended)?;
        // A step that ended keeps what it left in the statics area, until a change it asked
        // for is refused ([`Room::undo`]); one that stopped leaves the static fields as they were.
        if answer == 0 {
            let _span = frost_profile::span("fusion.statics");
            self.keep_area(world.memory(), area);
            world.mark_head(self.mark);
        }
        self.numbers_out(world.memory(), numbers);
        let _span = frost_profile::span("fusion.out");
        taken(world, (components, written), &takes);
        Ok(answer)
    }

    /// Takes the statics area a step that ended left in `memory`, of which `before` bytes
    /// were used before it, and keeps what it wrote over first. And writes down which bytes it
    /// changed when they are few.
    fn keep_area(&mut self, memory: &[u8], before: usize) {
        let (start, used) = (self.kept(), self.used(memory));
        self.over.pages.clear();
        self.over.bytes.clear();
        // A step that took from the heap is no quiet one. The area is kept and taken whole, for
        // two copies of a page cost less than looking for what differs in it.
        if used != before {
            self.over.pages.push((start, before));
            self.over.bytes.extend_from_slice(&self.memory[start..start + before]);
            self.memory[start..start + used].copy_from_slice(&memory[start..start + used]);
            self.changed = None;
            return;
        }
        let mut changed = Some(Vec::new());
        // Most of an area is as it was: whole pages are compared first, then, while the step
        // may be a quiet one, their words.
        for at in (start..start + used).step_by(PAGE) {
            let page = at..(at + PAGE).min(start + used);
            let (now, own) = (&memory[page.clone()], &mut self.memory[page]);
            if same(now, own) {
                continue;
            }
            self.over.pages.push((at, own.len()));
            self.over.bytes.extend_from_slice(own);
            if let Some(few) = &mut changed {
                let words = now.chunks(8).zip(own.chunks(8)).enumerate().filter(|(_, (now, own))| now != own);
                for (word, (now, own)) in words {
                    let differs = now.iter().zip(own).enumerate().filter(|(_, (now, own))| now != own);
                    few.extend(differs.map(|(byte, _)| at - start + word * 8 + byte));
                }
            }
            changed = changed.filter(|few: &Vec<usize>| few.len() <= QUIET);
            own.copy_from_slice(now);
        }
        self.changed = changed;
    }

    /// Puts the statics area back as it was before the step that just ended, a change of
    /// which was refused once it was over: the next step begins from there.
    pub(crate) fn undo(&mut self) {
        let mut bytes = self.over.bytes.as_slice();
        for (at, many) in self.over.pages.drain(..) {
            let (was, rest) = bytes.split_at(many);
            self.memory[at..at + many].copy_from_slice(was);
            bytes = rest;
        }
        (self.changed, self.mark) = (None, mark());
    }
}

impl Room {
    /// What the step that just ended changed of the statics area and the persistent heap,
    /// byte for byte: nothing, only the words at `counters` (offsets in the area, rising), or
    /// anything else, as a step that stopped is taken to have.
    pub(crate) fn left(&self, counters: &[usize]) -> Since {
        let counted = |byte: &usize| counters.iter().any(|at| (*at..*at + 4).contains(byte));
        match &self.changed {
            Some(changed) if changed.is_empty() => Since::Same,
            Some(changed) if changed.iter().all(counted) => Since::Counted,
            _ => Since::Changed,
        }
    }

    /// The number of the counter at `at` in the statics area.
    pub(crate) fn counter(&self, at: usize) -> Option<i32> {
        let bytes = self.memory.get(self.kept() + at..)?.first_chunk()?;
        (at + 4 <= self.used(&self.memory)).then(|| i32::from_le_bytes(*bytes))
    }

    /// What the stop that ended the last call says, when it says something (a `throw` with
    /// a message).
    pub(crate) fn said(&self) -> Option<String> {
        self.said.clone()
    }
}

/// What a stop left said in `memory`: the words the module left in its own memory, as a
/// `str` of the step's arena whose address is at [`crate::fusion::SAID_AT`]
/// (`fusion/emit/caught.rs`). Read in safe code, each address held to the memory the
/// module was lent.
fn said(memory: &[u8]) -> Option<String> {
    let word = |at: usize| {
        let bytes = memory.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    };
    let at = word(crate::fusion::SAID_AT as usize)?;
    let units = memory.get(at.checked_add(8)?..)?.get(..word(at)?.checked_mul(2)?)?;
    let units: Vec<u16> = units.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
    Some(String::from_utf16_lossy(&units))
}

/// Takes for writing every column of the parts a step was lent, once it has returned, as
/// .NET's host takes them, and holds those the script may write to what the world keeps:
/// one not-a-number, and a true-or-false of 0 or 1 where the step takes it. The columns of
/// a part are taken together, so that its rows are marked once and not once a column
/// (`World::take_columns`).
fn taken(
    world: &mut World,
    (components, written): (&[Lending], &Written),
    takes: &dyn Fn(usize, usize) -> bool,
) {
    for (at, (component, fields)) in components.iter().enumerate() {
        let may = written.get(at).and_then(Option::as_ref);
        let mut columns = {
            let _span = frost_profile::span("fusion.marks");
            let numbers = fields.iter().filter(|(_, kind)| *kind != FieldType::Str);
            world.take_columns(*component, numbers.map(|(name, _)| name.as_str()))
        };
        for (field, (name, kind)) in fields.iter().enumerate() {
            // A column it only reads is as it was, to the bit.
            if may.is_some_and(|may| !may[field]) {
                continue;
            }
            match kind {
                FieldType::F32 => columns.f32(name).filter(|column| odd32(column.rows())).map(one_nan32),
                FieldType::F64 => columns.f64(name).filter(|column| odd64(column.rows())).map(one_nan64),
                FieldType::Bool if takes(at, field) => {
                    columns.bool(name).map(|mut column| column.update(|on| on))
                }
                _ => None,
            };
        }
    }
}
