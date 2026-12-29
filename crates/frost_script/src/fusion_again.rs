//! A step of a Fusion module that stopped because its persistent heap was full runs again,
//! from where it began, once the player has made the heap large enough (`fusion_host.rs`,
//! `FusionHost::run`). .NET has no such limit and plays such a step whole, so the step the
//! game goes on from must be the step .NET plays: what the first, stopped attempt did must
//! be as if it never happened, and what the step does must happen once.
//!
//! What a step reaches outside the module, and how each is made as it was:
//!
//! - The static fields and the heap: the player's copy of the area before the step, as for
//!   any stop (`fusion_room.rs`, `fusion_host.rs`); coroutines, jobs and the scheduler's
//!   counters are static fields of the engine's library, and go back with them.
//! - The world's columns. A step writes them where they are, natively (the world's
//!   memory is the step's, `fusion_room.rs`) and in a page: the columns a step may write
//!   are kept as the world has them before each step ([`Columns`]), once an attempt, and
//!   only in a module with a heap.
//! - What the step asked to change (spawns, despawns, sets, events sent, tweens, a scene,
//!   nav asks, meshes) waits for the step's end, and is let go of ([`Calls`] as it began):
//!   a thing to come is numbered by how many the step made, so the step run again makes
//!   the same things with the same numbers.
//! - The random source is the world's copy, given back only when a step ends.
//! - Sounds and what is asked of the network wait for the host after the step: let go of.
//! - What a script prints is held until the step ends ([`Printing`]) and let go of here.
//! - A save is written into the place's store at once (`tables.rs`): each slot's earlier
//!   value is kept the first time an attempt writes it, and put back ([`Calls::saves_kept`]).
//! - The kept `[State]` numbers and lists are read from the world again, which keeps them
//!   only after a step that ended.
use frost_core::{FieldType, World};

use crate::csharp::calls::Calls;
use crate::lent::{Lending, Written};

/// The columns a step may write, as the world had them before the step wrote any: each
/// one's rows as bytes, least first, in one buffer that is used again from step to step.
#[derive(Default)]
pub(crate) struct Columns {
    bytes: Vec<u8>,
    /// Each column kept: its part's place among those lent, its field's, where its bytes start.
    kept: Vec<(usize, usize, usize)>,
    /// Whether this attempt has kept them.
    pub(crate) taken: bool,
}

/// Writes a column's numbers from `bytes`, its rows as the world's memory has them.
macro_rules! put {
    ($column:expr, $bytes:expr, $ty:ty) => {
        if let Some(mut column) = $column {
            let rows = $bytes.chunks_exact(size_of::<$ty>());
            column.copy_from(rows.map(|b| <$ty>::from_le_bytes(b.try_into().expect("a row"))));
        }
    };
}

impl Columns {
    /// Keeps the world's columns the step may write (`written`; every one where it does not
    /// say) of those it takes (`used`, likewise: one it does not take it has no address
    /// of), once an attempt.
    pub(crate) fn keep(
        &mut self,
        world: &World,
        (components, written, used): (&[Lending], &Written, &Written),
    ) {
        if std::mem::replace(&mut self.taken, true) {
            return;
        }
        self.bytes.clear();
        self.kept.clear();
        for (at, (component, fields)) in components.iter().enumerate() {
            let may = written.get(at).and_then(Option::as_ref);
            let takes = used.get(at).and_then(Option::as_ref);
            for (field, (_, kind)) in fields.iter().enumerate() {
                let left = |list: Option<&Vec<bool>>| list.is_some_and(|list| !list[field]);
                if left(may) || left(takes) || *kind == FieldType::Str {
                    continue;
                }
                // Its rows as the world's memory has them: least byte first, a truth 0 or 1.
                let width = match kind {
                    FieldType::F64 => 8,
                    FieldType::Bool => 1,
                    _ => 4,
                };
                if let Some(placed) = world.placed(*component, field) {
                    self.kept.push((at, field, self.bytes.len()));
                    let rows = world.len(*component) * width;
                    self.bytes.extend_from_slice(&world.memory()[placed..placed + rows]);
                }
            }
        }
    }

    /// Puts what was kept back into the world (the parts lent as when it was kept), and is
    /// ready for the next attempt.
    pub(crate) fn put_back(&mut self, world: &mut World, components: &[Lending]) {
        if !std::mem::replace(&mut self.taken, false) {
            return;
        }
        for (k, &(at, field, start)) in self.kept.iter().enumerate() {
            let end = self.kept.get(k + 1).map_or(self.bytes.len(), |next| next.2);
            let bytes = &self.bytes[start..end];
            let (component, fields) = &components[at];
            let (name, kind) = (&fields[field].0, fields[field].1);
            match kind {
                FieldType::F32 => put!(world.column_f32_mut(*component, name), bytes, f32),
                FieldType::F64 => put!(world.column_f64_mut(*component, name), bytes, f64),
                FieldType::I32 => put!(world.column_i32_mut(*component, name), bytes, i32),
                FieldType::U32 => put!(world.column_u32_mut(*component, name), bytes, u32),
                FieldType::Bool => {
                    if let Some(mut column) = world.column_bool_mut(*component, name) {
                        column.copy_from(bytes.iter().map(|b| *b != 0));
                    }
                }
                FieldType::Str => {}
            }
        }
    }

    /// The step ended or stopped for good: nothing is to be put back.
    pub(crate) fn forget(&mut self) {
        self.taken = false;
    }
}

/// What the calls of a step have gathered when it begins: what a stopped attempt added
/// after it is let go of.
pub(crate) struct Began {
    changes: usize,
    coming: u32,
    order: u32,
    sounds: usize,
    sound_id: u64,
    haptics_off: bool,
    net: usize,
    renamed: usize,
    printed: Option<usize>,
    work: u64,
    display: frost_core::Display,
    scene: Option<(String, u32)>,
}

impl Began {
    pub(crate) fn of(calls: &mut Calls) -> Self {
        calls.saves_kept = Some(Vec::new());
        Self {
            changes: calls.changes.len(),
            coming: calls.coming,
            order: calls.order,
            sounds: calls.sounds.len(),
            sound_id: calls.sound_id,
            haptics_off: calls.haptics_off.get(),
            net: calls.net_asked.len(),
            renamed: calls.renamed.len(),
            printed: calls.printed.as_ref().map(Vec::len),
            work: calls.work,
            display: calls.display,
            scene: calls.scene.clone(),
        }
    }

    /// The calls as the step began: what the stopped attempt asked for is let go of, and
    /// each save it wrote holds what it held before.
    pub(crate) fn again(&self, calls: &mut Calls) {
        calls.changes.truncate(self.changes);
        (calls.coming, calls.order) = (self.coming, self.order);
        calls.sounds.truncate(self.sounds);
        calls.sound_id = self.sound_id;
        calls.haptics_off.set(self.haptics_off);
        calls.net_asked.truncate(self.net);
        calls.renamed.truncate(self.renamed);
        if let (Some(printed), Some(len)) = (&mut calls.printed, self.printed) {
            printed.truncate(len);
        }
        calls.work = self.work;
        calls.display = self.display;
        calls.scene = self.scene.clone();
        calls.failure.clear();
        let kept = calls.saves_kept.replace(Vec::new()).unwrap_or_default();
        if let Some(saves) = &calls.saves {
            // Latest first, so a slot written twice holds what it held before the first.
            for (slot, before) in kept.into_iter().rev() {
                let _ = match before {
                    Some(data) => saves.set(&slot, data),
                    None => saves.delete(&slot),
                };
            }
        }
    }

    /// The step is over, whatever it came to: saves are no longer kept.
    pub(crate) fn over(calls: &mut Calls) {
        calls.saves_kept = None;
    }
}

/// What scripts print while a step that may run again runs: held, and written out (in
/// order, where lines went before) when the step is over, or let go of when it runs again.
/// A step that ends any other way, a stop, a refusal or a panic, still writes what it
/// printed.
pub(crate) struct Printing {
    outer: Option<crate::prints::Lines>,
}

impl Printing {
    pub(crate) fn hold() -> Self {
        Self { outer: Some(crate::prints::hold_aside()) }
    }

    /// The stopped attempt's lines are let go of.
    pub(crate) fn again(&self) {
        crate::prints::drop_held();
    }
}

impl Drop for Printing {
    fn drop(&mut self) {
        if let Some(outer) = self.outer.take() {
            crate::prints::give_back(outer);
        }
    }
}

thread_local! {
    /// The persistent heap's first size for the modules loaded on this thread, a test's
    /// ([`first_heap`]).
    static FIRST_HEAP: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// How large the room static fields are written down in may be made, a test's
    /// ([`most_room`]).
    static MOST_ROOM: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// Makes the room a script's static fields are written down in grow to `bytes` at most (none:
/// as far as memory goes) on this thread from now on: a test's, which sees what a game does
/// whose static fields hold more than there is memory for.
pub fn most_room(bytes: Option<usize>) {
    MOST_ROOM.set(bytes);
}

/// Whether a room of `bytes` may be made larger.
pub(crate) fn may_grow(bytes: usize) -> bool {
    MOST_ROOM.get().is_none_or(|most| bytes < most)
}

/// How large the room is made to put a run back: its numbers, what it makes of a string on the
/// way, where each object was made, and the objects still to be filled (four words each,
/// `fusion/kept/deep.rs`); the run's second number is how many objects there are.
pub(crate) fn room_for(run: &[f64]) -> usize {
    let objects = run.get(1).map_or(0, |objects| *objects as usize).min(run.len());
    (run.len() * 12 + objects * 16 + 4096).next_multiple_of(1 << 16)
}

/// Makes the persistent heap of every Fusion module loaded on this thread from now on begin
/// with `bytes` (none: as it does), in a build with its checks on: a test's, which holds a
/// game to the same world however large its heap began.
pub fn first_heap(bytes: Option<usize>) {
    FIRST_HEAP.set(bytes);
}

/// How many bytes a module's statics area begins with, from the `statics` its description
/// says (the fields, and the persistent heap of [`crate::fusion::LASTING_SIZE`] when it has
/// one), and whether it has a heap. A build with its checks on takes the heap's first size
/// from [`first_heap`] or `FROST_FUSION_HEAP` (bytes), a test's: what the game does must not
/// depend on it.
pub(crate) fn first_area(described: usize) -> (usize, bool) {
    let lasting = crate::fusion::LASTING_SIZE as usize;
    // The fields take 1 MiB at most (`emit/statics.rs`), so only an area with a heap is as large.
    if described < lasting {
        return (described, false);
    }
    let said = || std::env::var("FROST_FUSION_HEAP").ok().and_then(|bytes| bytes.parse::<usize>().ok());
    let heap =
        FIRST_HEAP.get().or_else(said).filter(|_| cfg!(debug_assertions)).unwrap_or(lasting).max(1 << 10);
    ((described - lasting + heap).next_multiple_of(16), true)
}

/// The most bytes the statics area grows to here: [`crate::fusion::LASTING_MOST`] on a desktop
/// or a phone; a quarter of that in a page, whose player has 2 GiB of memory at most (the
/// player's own, which Emscripten's allocator owns) and holds the area and its room twice
/// over while it makes them larger (`fusion_host/routes.rs`, `grow`).
fn most() -> u64 {
    let most = u64::from(crate::fusion::LASTING_MOST);
    if cfg!(feature = "fusion-native") {
        most
    } else {
        most / 4
    }
}

/// What a step that filled the persistent heap past the most it grows to stops with.
pub(crate) fn most_words() -> String {
    let page = if cfg!(feature = "fusion-native") {
        String::new()
    } else {
        format!(
            " (in a page; on a desktop or a phone it grows to {} MiB: a page has 2 GiB of memory at most, and holds the heap twice over while it makes it larger)",
            crate::fusion::LASTING_MOST >> 20
        )
    };
    format!(
        "Fusion stopped: what the script's static fields hold would take more than {} MiB, the most the persistent heap grows to{page} (it is made larger between steps as it fills, and a step that fills it runs again once it is): this line asked for more than that; keep less in static fields, or make less in one step of what they could come to hold",
        most() >> 20
    )
}

/// How large an area of `bytes` is made: twice as large, and twice what a step that stopped
/// asked it to reach (`asked`; `u64::MAX` for past 4 GiB), so that a list that doubles as
/// the step runs again finds room for its next array too; refused past the most it grows to
/// here (1 GiB natively, 256 MiB in a page).
pub(crate) fn larger(bytes: usize, asked: u64) -> Result<usize, String> {
    let most = most();
    if asked > most || bytes as u64 >= most {
        return Err(most_words());
    }
    Ok(((bytes as u64).max(asked) * 2).next_multiple_of(1 << 16).min(most) as usize)
}
