//! The memory a game's Fusion code runs in on a desktop or a phone, and what goes in and
//! out of it: safe code over the one call in `fusion_native.rs`.
//!
//! A Fusion module takes 32-bit addresses into one memory. In a browser that memory is
//! the player's own, so the world's columns are lent where they are. A 64-bit player's
//! columns are anywhere, so here they are copied: before a step, the columns the step
//! takes (its description's `uses` line; every column of every part it is lent when an
//! older description does not say) go into one buffer this file owns, laid out as the
//! module's door expects (`fusion/emit/door.rs`); after it, those it may also write come
//! back. Every other column of the part is taken for writing all the same, as
//! `Lent::fill` takes it for .NET, so that the world's marks of what changed are the same
//! under both hosts, and is held to the rule below where the script may write it. The
//! compiled code is handed that buffer and nothing else.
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
//! then     the columns themselves, each on a 16-byte boundary
//! ```
//!
//! On the way back a not-a-number in a column the script may write is written as the one
//! quiet not-a-number ([`crate::lent::one_nan32`] says why), which costs nothing more
//! than the copy.
//!
//! **What the game's code asks of the engine** while a step runs (`World.Find`,
//! `Sound.Play` and their kin: the module's import `engine.call`) comes back here through
//! the door ([`Room::step`]'s answerer), with the memory: the call's numbers and texts are
//! read out of it, every address checked against its length, [`Calls::answer`] answers as
//! it answers a script .NET runs, and the numbers go back. Nothing of the world is
//! changed by a call (what it asks to change is done when the step returns, `calls.rs`),
//! but some calls read the world's columns, where under .NET the step's own writes already
//! are: before one of those ([`READS`]) the columns the step may write are copied back
//! (before a `World.Get`, those of the part it reads).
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

use crate::csharp::calls::{Answer, Calls, ROOM};
use crate::fusion_native::Door;
use crate::lent::{odd32, odd64, one_nan32, one_nan64, Lending, Written};

/// The module's own memory, below what the player lends it, when it has no arena.
const OWN: usize = crate::fusion::ARENA_BASE as usize;
/// What begins each call of a tape (`FROST_FUSION_TAPE`): "TAP2" read as a number, least
/// byte first, which a tape made before calls said where their loan was cannot begin with
/// (it began with a memory's size, a whole number of 64 KiB pages).
const TAPED: u32 = u32::from_le_bytes(*b"TAP2");
/// The door's ABI this player speaks (`FROST_FUSION_ABI` in `fusion/door.c`).
const ABI: i32 = 8;
/// The calls that read the world's columns, by their numbers in `calls.rs`: `World.Get`,
/// `Sound.Play` (where a thing it is played at is), `World.Placed`, `Ground.At`,
/// `World.Bone`, `Screen.Project` and `Screen.Ray`. Before one, what the step wrote of the
/// columns it was lent goes back into the world, where .NET's step wrote it in place.
const READS: [i32; 7] = [3, 13, 26, 51, 58, 59, 60];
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

/// One column's place in the memory: where it starts and how many bytes it is.
type Place = (usize, usize);

/// The memory and the door.
#[derive(Default)]
pub(crate) struct Room {
    folder: Option<PathBuf>,
    door: Option<Door>,
    memory: Vec<u8>,
    places: Vec<Place>,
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
    /// The statics area as it was before the step that is running, as far as it is used:
    /// a step that stops leaves the static fields as they were.
    before: Vec<u8>,
    /// The file `FROST_FUSION_TAPE` names.
    tape: Option<PathBuf>,
    /// Where the ring is while a step runs, for the loan's word 10; 0 otherwise.
    ring: usize,
    /// Whether the last step ran to its end: [`Room::quiet`] compares only such a step.
    ended: bool,
}

fn word(memory: &mut [u8], at: usize, value: u32) {
    memory[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

/// How many bytes a row of a field is in the module's memory: none for text, which a
/// step is not lent.
fn width(kind: FieldType) -> usize {
    match kind {
        FieldType::F32 | FieldType::I32 | FieldType::U32 => 4,
        FieldType::F64 => 8,
        FieldType::Bool => 1,
        FieldType::Str => 0,
    }
}

/// Copies a column of numbers into the memory, least byte first as WebAssembly reads them.
macro_rules! copy_in {
    ($to:expr, $from:expr, $bytes:expr) => {
        for (to, from) in $to.chunks_exact_mut($bytes).zip($from) {
            to.copy_from_slice(&from.to_le_bytes());
        }
    };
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
    }

    /// Whether the last collection left more than half of the heap in use (the area's
    /// word 12, `fusion/emit/statics.rs`), which it then forgets.
    pub(crate) fn wants_more(&mut self) -> bool {
        let at = self.kept() + 12;
        let wants = self.heap && self.memory.get(at..at + 4).is_some_and(|word| word != [0; 4]);
        if wants {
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

    /// How much of the statics area is used: the static fields, and the persistent heap up
    /// to its next free address (the area's second word, when it has a heap).
    fn used(&self) -> usize {
        let start = self.kept();
        let next = self
            .memory
            .get(start + 4..start + 8)
            .map_or(0, |word| u32::from_le_bytes(word.try_into().expect("four bytes")) as usize);
        if next > start && next <= start + self.statics {
            next - start
        } else {
            self.statics.min(self.memory.len().saturating_sub(start))
        }
    }

    /// Begins the module's classes: a step of the script after the last (`count`), which
    /// gives every static field its first value and answers 1.
    pub(crate) fn begin(&mut self, count: usize) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers();
        self.reserve(size);
        self.call(door, [count as u32, 0, 0, size as u32, 0, 0, 2], size, &mut |_, _| -1)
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
            let answer = self.call(door, words, size, &mut |_, _| -1)?;
            let full = answer < 0 && answer.unsigned_abs() & crate::fusion::ARENA_FULL != 0;
            if !full || self.loan() + self.room > u32::MAX as usize {
                break answer;
            }
            self.room *= 2;
        };
        let loan = self.loan();
        let read = |at: usize| u32::from_le_bytes(self.memory[at..at + 4].try_into().expect("four bytes"));
        let (at, many) = (read(loan + 4) as usize, read(loan + 8) as usize);
        let held = self.memory.get(at..at + many * 8).filter(|_| answer == 0 && at >= OWN);
        let held = held.ok_or_else(|| {
            format!("Fusion could not hand out what the script's static fields hold (the door answered {answer}): they hold more than the step's arena has room to write down")
        })?;
        into.clear();
        into.extend(held.as_chunks::<8>().0.iter().map(|bytes| f64::from_le_bytes(*bytes)));
        Ok(())
    }

    /// The static fields as they are before the module's classes begin: nothing, so that
    /// [`Room::begin`] gives each its first value again.
    pub(crate) fn unbegun(&mut self) {
        let (start, end) = (self.kept(), self.loan().min(self.memory.len()));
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
        self.call(door, [(2 * count + 1) as u32, 0, 0, size as u32, 0, 0, 2], size, &mut |_, _| -1)
    }

    /// Gives the static fields of the script `entry` what `numbers` say: a step of the
    /// script `2 * count + 2 + entry`, with the numbers at the top of the step's arena.
    pub(crate) fn put_back(&mut self, count: usize, entry: usize, numbers: &[f64]) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers();
        self.reserve(size);
        // At the room's top; the module makes a list of the objects below them.
        self.room = self.room.max((numbers.len() * 12 + 4096).next_multiple_of(1 << 16));
        let size = self.numbers();
        self.reserve(size);
        let at = (self.loan() - numbers.len() * 8) & !7;
        for (number, bytes) in numbers.iter().zip(self.memory[at..].as_chunks_mut::<8>().0) {
            *bytes = number.to_le_bytes();
        }
        let words = [(2 * count + 2 + entry) as u32, at as u32, numbers.len() as u32, size as u32, 0, 0, 2];
        self.call(door, words, size, &mut |_, _| -1)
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
        let answered = door.call(&mut self.memory[..numbers], loan as u32, &mut |_, _| -1);
        if !answered || self.answer() != ABI {
            return Err(format!(
                "`{name}` was compiled for another engine than this player: export the game again with `frost export`"
            ));
        }
        self.door = Some(door);
        Ok(door)
    }

    fn answer(&self) -> i32 {
        let loan = self.loan();
        i32::from_le_bytes(self.memory[loan + 28..loan + 32].try_into().expect("four bytes"))
    }

    /// One call with the loan's words, over the first `size` bytes of the memory;
    /// `answerer` answers what the game's code asks of the engine meanwhile.
    fn call(
        &mut self,
        door: Door,
        words: [u32; 7],
        size: usize,
        answerer: crate::fusion_native::Answerer,
    ) -> Result<i32, String> {
        let loan = self.loan();
        for (at, value) in words.into_iter().enumerate() {
            word(&mut self.memory, loan + at * 4, value);
        }
        if self.arena || self.statics > 0 {
            // Words 8 and 9: the arena, from the end of the module's own memory to where
            // the statics area starts (the loan, for a module with none); words 11 and 12,
            // where the area's room starts and ends, which is the loan; and the area's own
            // word of how many bytes it is.
            let kept = self.kept() as u32;
            word(&mut self.memory, loan + 32, OWN as u32);
            word(&mut self.memory, loan + 36, kept);
            word(&mut self.memory, loan + 44, kept + self.statics as u32);
            word(&mut self.memory, loan + 48, loan as u32);
            if self.statics > 0 {
                let (at, bytes) = (self.kept() + 8, self.statics as u32);
                word(&mut self.memory, at, bytes);
            }
        }
        word(&mut self.memory, loan + 40, self.ring as u32);
        let before = self.tape.as_ref().map(|_| self.memory[..size].to_vec());
        let answered = door.call(&mut self.memory[..size], loan as u32, answerer);
        if let (Some(tape), Some(before)) = (&self.tape, before) {
            // A tape that cannot be written is a tape that is short: the game goes on.
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(tape) {
                use std::io::Write;
                let _ = file.write_all(&TAPED.to_le_bytes());
                let _ = file.write_all(&(loan as u32).to_le_bytes());
                let _ = file.write_all(&(size as u64).to_le_bytes());
                let _ = file.write_all(&before).and_then(|()| file.write_all(&self.memory[..size]));
            }
        }
        match answered {
            true => Ok(self.answer()),
            false => Err("Fusion's door refused the memory it was handed".to_owned()),
        }
    }

    /// How many scripts the game's module holds.
    pub(crate) fn count(&mut self) -> Result<usize, String> {
        let door = self.door()?;
        let count = self.call(door, [0; 7], self.numbers(), &mut |_, _| -1)?;
        usize::try_from(count).map_err(|_| "the Fusion module could not be counted".to_owned())
    }

    /// A script's kept numbers as they are before any step. The door's answer: 0 for done.
    pub(crate) fn fresh(&mut self, entry: usize, numbers: &mut [f64]) -> Result<i32, String> {
        let door = self.door()?;
        let size = self.numbers() + numbers.len() * 8;
        self.reserve(size);
        let words = [entry as u32, 0, 0, self.numbers() as u32, 0, 0, 1];
        let answer = self.call(door, words, size, &mut |_, _| -1)?;
        self.numbers_out(numbers);
        Ok(answer)
    }

    fn numbers_out(&self, numbers: &mut [f64]) {
        let at = self.numbers();
        for (number, bytes) in numbers.iter_mut().zip(self.memory[at..].as_chunks::<8>().0) {
            *number = f64::from_le_bytes(*bytes);
        }
    }

    /// One step of the script `entry` over `components` (with which of their columns it
    /// may write, and which it takes at all), with its kept `numbers`: the columns it takes
    /// go in, the compiled step runs, those it may write come back. What it asks of the
    /// engine meanwhile, `calls` answers. The door's answer: 0 for done, below 0 for a stop
    /// (the columns come back as far as the step got, as they are where a step writes the
    /// world's own).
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
        let copying = frost_profile::span("fusion.in");
        let takes = |at: usize, column: usize| {
            used.get(at).and_then(Option::as_ref).is_none_or(|used| used.get(column).is_none_or(|on| *on))
        };
        // Where everything goes: a column the step does not take has no room.
        let kept = self.numbers();
        let ring = (kept + numbers.len() * 8).next_multiple_of(16);
        let counts = ring + calls.ring_bytes();
        let parts = counts + components.len() * 8;
        let mut end = parts + components.len() * 4;
        let tables = end;
        end += components.iter().map(|(_, fields)| (fields.len() + 3) * 4).sum::<usize>();
        self.places.clear();
        for (at, (component, fields)) in components.iter().enumerate() {
            let rows = world.len(*component);
            let lists = [rows, world.rows_by_slot(*component).len(), world.uses().len()];
            let columns = fields.iter().map(|(_, kind)| rows * width(*kind));
            for (column, bytes) in columns.chain(lists.map(|list| list * 4)).enumerate() {
                let bytes = if takes(at, column) { bytes } else { 0 };
                end = end.next_multiple_of(16);
                self.places.push((end, bytes));
                end += bytes;
            }
        }
        if u32::try_from(end).is_err() {
            return Err(
                "the parts this step is lent are more than the 4 GiB a Fusion module addresses".to_owned()
            );
        }
        self.reserve(end);
        // The numbers, the counts, the addresses, the columns.
        let memory = &mut self.memory[..end];
        calls.lend_ring(&mut memory[ring..counts]);
        for (number, bytes) in numbers.iter().zip(memory[kept..].as_chunks_mut::<8>().0) {
            *bytes = number.to_le_bytes();
        }
        let (mut table, mut place) = (tables, 0);
        for (at, (component, fields)) in components.iter().enumerate() {
            let (component, rows) = (*component, world.len(*component));
            word(memory, counts + at * 8, rows as u32);
            word(memory, counts + at * 8 + 4, world.rows_by_slot(component).len() as u32);
            word(memory, parts + at * 4, table as u32);
            for (column, (name, kind)) in fields.iter().enumerate() {
                let (start, bytes) = self.places[place];
                let to = &mut memory[start..start + bytes];
                let lent = match kind {
                    _ if !takes(at, column) => None,
                    FieldType::F32 => world.column_f32(component, name).map(|from| copy_in!(to, from, 4)),
                    FieldType::F64 => world.column_f64(component, name).map(|from| copy_in!(to, from, 8)),
                    FieldType::I32 => world.column_i32(component, name).map(|from| copy_in!(to, from, 4)),
                    FieldType::U32 => world.column_u32(component, name).map(|from| copy_in!(to, from, 4)),
                    FieldType::Bool => world.column_bool(component, name).map(|from| {
                        for (to, from) in to.iter_mut().zip(from) {
                            *to = u8::from(*from);
                        }
                    }),
                    FieldType::Str => None,
                };
                // A column the step is not lent, or does not take, has no address, as a null
                // pointer elsewhere.
                word(memory, table, if lent.is_some() { start as u32 } else { 0 });
                (table, place) = (table + 4, place + 1);
            }
            for (list, from) in
                [world.slots(component), world.rows_by_slot(component), world.uses()].into_iter().enumerate()
            {
                let (start, bytes) = self.places[place];
                let taken = takes(at, fields.len() + list);
                if taken {
                    copy_in!(memory[start..start + bytes], from, 4);
                }
                word(memory, table, if taken { start as u32 } else { 0 });
                (table, place) = (table + 4, place + 1);
            }
        }
        drop(copying);
        let words = [
            entry as u32,
            parts as u32,
            counts as u32,
            kept as u32,
            seconds.to_bits(),
            world.uses().len() as u32,
            2,
        ];
        let places = std::mem::take(&mut self.places);
        // The static fields as they are now: a step that stops leaves them so.
        let (start, used) = (self.kept(), self.used());
        {
            let _span = frost_profile::span("fusion.statics");
            self.before.clear();
            self.before.extend_from_slice(&self.memory[start..start + used]);
        }
        let mut columns = std::mem::take(&mut self.columns);
        let heap = self.heap;
        let answer = {
            let _span = frost_profile::span("fusion.native");
            let mut answerer = |memory: &mut [u8], asked: [i32; 8]| {
                // A read by a site's key: no call in the step's order, so nothing is taken from
                // the ring; a part the step is lent is asked by its names, which copy it back.
                if asked[0] & 0xFFFF == crate::fusion::ENGINE_READ as i32 {
                    let lent =
                        |part| components.iter().any(|(lent, _)| world.component_key(*lent) == Some(part));
                    return read(world, calls, memory, asked, lent);
                }
                // What the step wrote down in its ring comes before the call.
                if let Err(message) = calls.crossing(&mut memory[ring..counts]) {
                    calls.failure = message;
                    return -1;
                }
                // A call that reads the world's columns finds what the step wrote so far;
                // in a module whose heap a step may fill, the world's own are kept first.
                // A `World.Get` reads one part, named first: only that part's come back.
                let first = |world: &mut World, memory: &[u8], op: i32, only: Option<&str>| {
                    // One that reads a part the step is not lent finds the world as it is.
                    let lent =
                        |only: &str| components.iter().any(|(part, _)| world.schema(*part).name() == only);
                    if READS.contains(&op) && only.is_none_or(lent) {
                        if heap {
                            columns.keep(world, (components, written));
                        }
                        back(world, memory, &places, (components, written), &takes, (false, only));
                    }
                };
                answered(world, calls, memory, asked, first)
            };
            self.ring = ring;
            let answer = self.call(door, words, end, &mut answerer);
            self.ring = 0;
            // A step that stopped on a full heap, which the area can be made large enough
            // for: what it asked for, and nothing it wrote down is handed over, for it runs
            // again (`fusion_again.rs`).
            let full = matches!(answer, Ok(at) if heap && at < 0 && at.unsigned_abs() & crate::fusion::LASTING_FULL != 0);
            if full {
                let next = self.memory[start + 4..start + 8].try_into().map(u32::from_le_bytes).unwrap_or(0)
                    as usize;
                let asked = if next > start + self.statics { (next - start) as u64 } else { u64::MAX };
                if crate::fusion_again::larger(self.statics, asked).is_ok() {
                    self.asked = Some(asked);
                }
            }
            if self.asked.is_none() {
                columns.forget();
            }
            self.columns = columns;
            // What it wrote down is handed over before the step is over (and is put away
            // when the door itself failed).
            let ended = match self.asked {
                Some(_) => *answer.as_ref().unwrap_or(&0),
                None => {
                    calls.end_pending(world, *answer.as_ref().unwrap_or(&0), &mut self.memory[ring..counts])
                }
            };
            let answer = answer.map(|_| ended);
            self.ended = matches!(answer, Ok(0));
            if !self.ended {
                self.memory[start..start + used].copy_from_slice(&self.before);
            }
            answer
        };
        self.places = places;
        let answer = answer?;
        // A step that runs again gives nothing back: the world is as it was before it.
        if self.asked.is_some() {
            return Ok(answer);
        }
        // Back: the kept numbers and every column the step takes and may write. The three
        // lists are read only, and are not copied back.
        self.numbers_out(numbers);
        let _span = frost_profile::span("fusion.out");
        back(world, &self.memory[..end], &self.places, (components, written), &takes, (true, None));
        Ok(answer)
    }
}

impl Room {
    /// Whether the step that just ended left the statics area and the persistent heap as
    /// they were before it, byte for byte, but for the words at `counters` (offsets in the
    /// area, rising): then what its static fields hold is as it was but for those, whose
    /// values it gives. None for a step that stopped, or that changed anything else.
    pub(crate) fn quiet(&self, counters: &[usize]) -> Option<Vec<i32>> {
        let (start, used) = (self.kept(), self.before.len());
        if !self.ended || self.used() != used {
            return None;
        }
        let now = &self.memory[start..start + used];
        let (mut from, mut values) = (0, Vec::with_capacity(counters.len()));
        for &at in counters {
            let word = now.get(at..at + 4).filter(|_| at >= from)?;
            if now[from..at] != self.before[from..at] {
                return None;
            }
            values.push(i32::from_le_bytes(word.try_into().expect("four bytes")));
            from = at + 4;
        }
        (now[from..] == self.before[from..]).then_some(values)
    }

    /// What the stop that ended the last call says, when it says something (a `throw` with
    /// a message): the words the module left in its own memory, as a `str` of the step's
    /// arena whose address is at [`crate::fusion::SAID_AT`] (`fusion/emit/caught.rs`).
    /// Read in safe code, each address held to the memory the module was lent.
    pub(crate) fn said(&self) -> Option<String> {
        let word = |at: usize| {
            let bytes = self.memory.get(at..at.checked_add(4)?)?;
            Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
        };
        let at = word(crate::fusion::SAID_AT as usize)?;
        let units = self.memory.get(at.checked_add(8)?..)?.get(..word(at)?.checked_mul(2)?)?;
        let units: Vec<u16> = units.as_chunks::<2>().0.iter().map(|two| u16::from_le_bytes(*two)).collect();
        Some(String::from_utf16_lossy(&units))
    }
}

/// Answers one call of the engine the game's code made: `asked` is the eight words of the
/// module's `engine.call`, every address an offset into `memory`. Below 0 when it is
/// refused (the step then stops on the line that asked, and `calls.failure` says why): by
/// the engine, or because an address is outside the memory, which the game's own code
/// never gives.
///
/// `first` is done once the call's texts are read and before it is answered: the call, and
/// the name of the one part it reads, for a `World.Get`.
fn answered(
    world: &mut World,
    calls: &mut Calls,
    memory: &mut [u8],
    asked: [i32; 8],
    first: impl FnOnce(&mut World, &[u8], i32, Option<&str>),
) -> i32 {
    let [word, numbers, texts, lengths, many, back, room, line] = asked;
    let op = calls.sited(word);
    let within = |at: i32, bytes: usize| {
        let at = usize::try_from(at).ok()?;
        memory.get(at..at.checked_add(bytes)?).map(|_| at)
    };
    let many = usize::try_from(many).unwrap_or(usize::MAX);
    let read = (|| {
        let numbers = within(numbers, ROOM * 8)?;
        let lengths = within(lengths, many.checked_mul(4)?)?;
        let units = memory.get(usize::try_from(texts).ok()?..)?;
        let given = calls.texts(&memory[lengths..lengths + many * 4], units)?;
        // Where the text of an answer goes, for a call that asks for it: so many units.
        let room = usize::try_from(room).unwrap_or(0);
        Some((numbers, within(back, room.checked_mul(2)?)?, room, given))
    })();
    let Some((at, back, room, given)) = read else {
        calls.failure = "Fusion's compiled step handed the engine a call from outside the memory it was lent, which the game's own code cannot do; export the game again".to_owned();
        return -1;
    };
    // A `World.Get` reads the part named first.
    let only = given.first().map(String::as_str).filter(|_| op == 3);
    first(world, memory, op, only);
    let mut buffer = [0.0; ROOM];
    for (number, bytes) in buffer.iter_mut().zip(memory[at..at + ROOM * 8].as_chunks::<8>().0) {
        *number = f64::from_le_bytes(*bytes);
    }
    let answer = calls.answer(world, None, op, &mut buffer, &given, line.max(0) as u32);
    for (number, bytes) in buffer.iter().zip(memory[at..at + ROOM * 8].as_chunks_mut::<8>().0) {
        *bytes = number.to_le_bytes();
    }
    match answer {
        Ok(Answer::Numbers) => 0,
        // As much of the text as the call has room for (none, for a call that asks for no
        // text), and how long all of it is: what the engine's function for C# answers.
        Ok(Answer::Text(text)) => {
            let units: Vec<u16> = text.encode_utf16().collect();
            for (unit, bytes) in units.iter().take(room).zip(memory[back..].as_chunks_mut::<2>().0) {
                *bytes = unit.to_le_bytes();
            }
            units.len() as i32
        }
        Err(message) => {
            calls.failure = message;
            -1
        }
    }
}

/// Answers a read by a site's key ([`Calls::read`]): the call's first three numbers are the
/// thing's place and uses and the key; the number goes back as the first, and whether it was
/// read as the second (0: the module asks by the names). Below 0 for numbers outside the memory.
fn read(
    world: &World,
    calls: &mut Calls,
    memory: &mut [u8],
    asked: [i32; 8],
    lent: impl Fn(u32) -> bool,
) -> i32 {
    calls.sited(asked[0]);
    let Some(numbers) = usize::try_from(asked[1]).ok().and_then(|at| memory.get_mut(at..at.checked_add(24)?))
    else {
        calls.failure = "Fusion's compiled step handed the engine a call from outside the memory it was lent, which the game's own code cannot do; export the game again".to_owned();
        return -1;
    };
    let given = |at: usize| f64::from_le_bytes(numbers[at..at + 8].try_into().expect("a number"));
    let read = calls.read(world, [given(0), given(8), given(16)], lent);
    numbers[..8].copy_from_slice(&read.unwrap_or(0.0).to_le_bytes());
    numbers[8..16].copy_from_slice(&f64::from(u8::from(read.is_some())).to_le_bytes());
    0
}

/// Copies back into the world every column the step takes and may write, from where it is
/// in `memory`. At the step's `end` the columns not copied back are taken for writing all
/// the same, as .NET's host takes them, and held to the rule of one not-a-number where the
/// script may write them. The columns of a part are taken together, so that its rows are
/// marked once and not once a column (`World::take_columns`). Before a call that reads
/// `only` one part (a `World.Get`), only that part's: what the world holds is seen by calls
/// that read it alone, each of which copies back what it reads, and the step's end copies
/// back every column, so the world after the step is the same.
fn back(
    world: &mut World,
    memory: &[u8],
    places: &[Place],
    (components, written): (&[Lending], &Written),
    takes: &dyn Fn(usize, usize) -> bool,
    (end, only): (bool, Option<&str>),
) {
    let mut place = 0;
    for (at, (component, fields)) in components.iter().enumerate() {
        let may = written.get(at).and_then(Option::as_ref);
        // One not-a-number in what the script may write; a column it only reads
        // comes back as it went, to the bit.
        let one = |field: usize| may.is_none_or(|may| may[field]);
        let copied = |field: usize| one(field) && takes(at, field);
        // Before a call, a part none of whose columns comes back is not taken at all (a
        // take of no column changes nothing), nor one the call does not read.
        let other = only.is_some_and(|only| world.schema(*component).name() != only);
        if !end && (other || !(0..fields.len()).any(copied)) {
            place += fields.len() + 3;
            continue;
        }
        let mut columns = {
            let _span = frost_profile::span("fusion.marks");
            let taken = fields
                .iter()
                .enumerate()
                .filter(|(field, (_, kind))| *kind != FieldType::Str && (end || copied(*field)));
            world.take_columns(*component, taken.map(|(_, (name, _))| name.as_str()))
        };
        for (field, (name, kind)) in fields.iter().enumerate() {
            let (start, bytes) = places[place];
            let from = &memory[start..start + bytes];
            place += 1;
            if !copied(field) {
                if end && one(field) {
                    match kind {
                        FieldType::F32 => columns.f32(name).filter(|column| odd32(column)).map(one_nan32),
                        FieldType::F64 => columns.f64(name).filter(|column| odd64(column)).map(one_nan64),
                        _ => None,
                    };
                }
                continue;
            }
            macro_rules! copy_out {
                ($column:ident, $number:ty, $bytes:expr, $kept:expr) => {
                    if let Some(column) = columns.$column(name) {
                        for (to, from) in column.iter_mut().zip(from.chunks_exact($bytes)) {
                            let number = <$number>::from_le_bytes(from.try_into().expect("a row"));
                            *to = $kept(number);
                        }
                    }
                };
            }
            match kind {
                FieldType::F32 => copy_out!(f32, f32, 4, |x: f32| if x.is_nan() { f32::NAN } else { x }),
                FieldType::F64 => copy_out!(f64, f64, 8, |x: f64| if x.is_nan() { f64::NAN } else { x }),
                FieldType::I32 => copy_out!(i32, i32, 4, |x| x),
                FieldType::U32 => copy_out!(u32, u32, 4, |x| x),
                FieldType::Bool => {
                    if let Some(column) = columns.bool(name) {
                        for (to, from) in column.iter_mut().zip(from) {
                            *to = *from != 0;
                        }
                    }
                }
                FieldType::Str => {}
            }
        }
        place += 3;
    }
}
