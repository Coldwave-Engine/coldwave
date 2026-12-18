//! Who wrote what: for each field, the writes that made it the value it is.
//!
//! A world keeps this only while it is asked to ([`World::track`]), so a game that is
//! only played pays one test per write. It is no part of the simulation: the checksum
//! does not cover it and nothing a game runs can read it.

use std::collections::BTreeMap;

use crate::schema::Value;
use crate::world::{ComponentId, Entity};

/// What kind of thing wrote a field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum WriterKind {
    /// Nobody said: the engine itself, outside any of the kinds below.
    #[default]
    Engine,
    /// A scene file as it was loaded. `a` is the file and `b` the line.
    Scene,
    /// A script. `a` is the script and `b` the line.
    Script,
    /// A system of the engine's step. `a` is the system and `b` is the system's own.
    System,
    /// A client of the protocol. `a` is the trust it had and `b` the hand it said it is,
    /// 0 for none.
    Client,
}

/// Who wrote a field. What the two numbers mean is up to whoever sets them: this crate
/// keeps them and never reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Writer {
    /// What kind of thing it is.
    pub kind: WriterKind,
    /// The first number: a file, a script, a system.
    pub a: u32,
    /// The second number: a line.
    pub b: u32,
}

/// A run of writes to one field by one writer with no other writer between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Who wrote.
    pub writer: Writer,
    /// The step of the first write of the run.
    pub first: u32,
    /// The step of the last write of the run.
    pub last: u32,
    /// How many writes the run is.
    pub writes: u32,
    /// The value before the first write of the run.
    pub old: Value,
    /// The value after the last.
    pub new: Value,
}

/// The run of writes a field is in, as its latest write left it: what a write by the
/// same writer changes, kept apart from the run's [`Change`] so that such a write
/// touches these 32 bytes and nothing else.
#[derive(Clone, Copy, Debug, Default)]
struct Run {
    /// Who writes the run.
    writer: Writer,
    /// The place of the field's runs in [`Tracker::runs`] plus one; 0 for a field
    /// nobody wrote.
    place: u32,
    /// The step of the run's last write, and how many writes it is.
    last: u32,
    writes: u32,
    /// The value its last write left, as [`bits`] holds a number or a boolean; a text
    /// is kept in the run's [`Change`] itself.
    bits: u64,
}

impl Run {
    /// Makes the run's [`Change`] say what its writes since the first made of it.
    fn settle(&self, change: &mut Change) {
        (change.last, change.writes) = (self.last, self.writes);
        match &mut change.new {
            Value::F32(new) => *new = f32::from_bits(self.bits as u32),
            Value::I32(new) => *new = self.bits as u32 as i32,
            Value::F64(new) => *new = f64::from_bits(self.bits),
            Value::U32(new) => *new = self.bits as u32,
            Value::Bool(new) => *new = self.bits != 0,
            Value::Str(_) => {}
        }
    }
}

/// A number or a boolean as 64 bits, exactly; nothing for a text.
fn bits(value: &Value) -> Option<u64> {
    Some(match value {
        Value::F32(value) => u64::from(value.to_bits()),
        Value::I32(value) => u64::from(*value as u32),
        Value::F64(value) => value.to_bits(),
        Value::U32(value) => u64::from(*value),
        Value::Bool(value) => u64::from(*value),
        Value::Str(_) => return None,
    })
}

/// How many slots a page of a [`Column`] holds: 256 records of 32 bytes, 8 KiB.
const PAGE: usize = 256;

/// The [`Run`] of one field of every slot, in pages of [`PAGE`] slots made when a slot
/// in them is first written: a column that only some things are written in (a lamp's
/// light among a city's 87,000 things, made together) keeps the pages of those slots
/// and no others, and a write still finds its record by two indices.
#[derive(Clone, Debug, Default)]
struct Column {
    pages: Vec<Option<Box<[Run; PAGE]>>>,
}

impl Column {
    fn get(&self, slot: usize) -> Option<&Run> {
        self.pages.get(slot / PAGE)?.as_ref().map(|page| &page[slot % PAGE])
    }

    fn get_mut(&mut self, slot: usize) -> Option<&mut Run> {
        self.pages.get_mut(slot / PAGE)?.as_mut().map(|page| &mut page[slot % PAGE])
    }

    /// The slot's record, its page made when it has none.
    fn at(&mut self, slot: usize) -> &mut Run {
        if self.pages.len() <= slot / PAGE {
            self.pages.resize_with(slot / PAGE + 1, || None);
        }
        let page = self.pages[slot / PAGE].get_or_insert_with(|| Box::new([Run::default(); PAGE]));
        &mut page[slot % PAGE]
    }

    /// How many pages it has made.
    fn made(&self) -> usize {
        self.pages.iter().filter(|page| page.is_some()).count()
    }
}

/// How many runs of writes are kept for each field: the latest.
pub const HISTORY: usize = 8;

/// What a world keeps while it is tracking.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tracker {
    /// Who writes now, and in which step.
    pub(crate) writer: Writer,
    pub(crate) step: u32,
    /// Each living entity's fields that were written: by component, by field and by the
    /// entity's slot ([`Column`]), the run of writes it is in ([`Run`]). A write finds
    /// its run by indices and no search, and one more write by the same writer changes that
    /// one small record: a game that writes a hundred thousand fields a step pays a
    /// few nanoseconds for each. (A component's fields side by side for each slot was
    /// measured too, and was slower: a script writes one field of many things in turn.)
    fields: Vec<Vec<Column>>,
    /// The runs of writes of each field that has any, oldest first; empty at a place
    /// that is free. The newest is as its first write left it: what its later writes
    /// made of it is in the field's [`Run`], and put together when asked
    /// ([`Tracker::runs`]).
    runs: Vec<Vec<Change>>,
    /// The places of `runs` that are free.
    free: Vec<u32>,
    /// Whether each slot's entity has had a field written, and how many have.
    seen: (Vec<bool>, usize),
    /// Who made each living entity, and in which step.
    made: BTreeMap<Entity, (u32, Writer)>,
    /// The last entity of each name that was despawned, and who did it in which step:
    /// what a script that finds that name and gets nil was asking about. With it, the
    /// scene it left with and the one that took its place, when a scene change let it go.
    gone: BTreeMap<String, Gone>,
    /// The scene that is leaving and the one starting, while a scene change despawns.
    leaving: Option<(String, String)>,
    /// Who drew from the random source in the step `step` says, in the order they drew:
    /// the last step's alone, at most [`DRAWS`].
    draws: (u32, Vec<Writer>),
}

/// How many draws from the random source a step keeps the writers of.
pub const DRAWS: usize = 4096;

/// The last entity of a name that was despawned: [`crate::World::last_gone`].
#[derive(Clone, Debug, PartialEq)]
pub struct Gone {
    /// The entity, as it was.
    pub entity: Entity,
    /// The step it went in.
    pub step: u32,
    /// Who despawned it, or asked for the scene change it went with.
    pub writer: Writer,
    /// The scene it went with and the scene that started in its place, when it went
    /// because a scene changed.
    pub scenes: Option<(String, String)>,
}

impl Tracker {
    pub(crate) fn made(&mut self, entity: Entity) {
        self.made.insert(entity, (self.step, self.writer));
    }

    pub(crate) fn maker(&self, entity: Entity) -> Option<(u32, Writer)> {
        self.made.get(&entity).copied()
    }

    /// Forgets an entity that is gone, and keeps who let it go when it had a name.
    pub(crate) fn gone(&mut self, entity: Entity, name: Option<&str>) {
        let slot = entity.index() as usize;
        if self.seen.0.get(slot) == Some(&true) {
            (self.seen.0[slot], self.seen.1) = (false, self.seen.1 - 1);
            for component in 0..self.fields.len() {
                self.forget(slot, component);
            }
        }
        self.made.remove(&entity);
        if let Some(name) = name {
            let gone = Gone { entity, step: self.step, writer: self.writer, scenes: self.leaving.clone() };
            self.gone.insert(name.to_owned(), gone);
        }
    }

    /// The last entity named `name` that was despawned, the step and who did it.
    pub(crate) fn last_gone(&self, name: &str) -> Option<&Gone> {
        self.gone.get(name)
    }

    /// Says that what is despawned from now on leaves with scene `from` as `to` starts.
    pub(crate) fn leaving(&mut self, scenes: Option<(&str, &str)>) {
        self.leaving = scenes.map(|(from, to)| (from.to_owned(), to.to_owned()));
    }

    /// Forgets a component an entity no longer has.
    pub(crate) fn removed(&mut self, entity: Entity, component: ComponentId) {
        self.forget(entity.index() as usize, component.place());
    }

    /// Lets go of the runs of every field of a component in the entity of a slot.
    fn forget(&mut self, slot: usize, component: usize) {
        let Some(fields) = self.fields.get_mut(component) else { return };
        for runs in fields {
            let Some(run) = runs.get_mut(slot).filter(|run| run.place != 0) else { continue };
            self.runs[run.place as usize - 1].clear();
            self.free.push(run.place - 1);
            *run = Run::default();
        }
    }

    /// Keeps a write of `new` to a field by the writer of now; `old` says what the field
    /// held, and is asked only when the write begins a run.
    #[inline]
    pub(crate) fn wrote(
        &mut self,
        entity: Entity,
        component: ComponentId,
        field: usize,
        old: impl FnOnce() -> Value,
        new: &Value,
    ) {
        let (component, slot) = (component.place(), entity.index() as usize);
        // One more write of a run of numbers, which nearly every write is.
        let run = self.fields.get_mut(component).and_then(|fields| fields.get_mut(field));
        if let (Some(run), Some(bits)) = (run.and_then(|runs| runs.get_mut(slot)), bits(new)) {
            if run.place != 0 && run.writer == self.writer && run.writer.kind != WriterKind::Client {
                (run.last, run.writes, run.bits) = (self.step, run.writes + 1, bits);
                return;
            }
        }
        self.wrote_first(component, slot, field, old(), new);
    }

    /// A write that begins a run, or is of a text.
    #[cold]
    fn wrote_first(&mut self, component: usize, slot: usize, field: usize, old: Value, new: &Value) {
        if self.fields.len() <= component {
            self.fields.resize_with(component + 1, Vec::new);
        }
        let fields = &mut self.fields[component];
        if fields.len() <= field {
            fields.resize_with(field + 1, Column::default);
        }
        let run = fields[field].at(slot);
        // A client's write is an act of its own (a person's edit, an undo of it): it
        // starts a run however like the one before it is. Every other writer's writes
        // in a row are one run, a script's write each step among them.
        if run.place != 0 && run.writer == self.writer && run.writer.kind != WriterKind::Client {
            run.last = self.step;
            run.writes += 1;
            match bits(new) {
                Some(bits) => run.bits = bits,
                None => self.runs[run.place as usize - 1].last_mut().expect("a run").new.clone_from(new),
            }
            return;
        }
        if run.place == 0 {
            run.place = match self.free.pop() {
                Some(free) => free + 1,
                None => {
                    self.runs.push(Vec::new());
                    self.runs.len() as u32
                }
            };
            if self.seen.0.len() <= slot {
                self.seen.0.resize(slot + 1, false);
            }
            if !std::mem::replace(&mut self.seen.0[slot], true) {
                self.seen.1 += 1;
            }
        }
        let kept = &mut self.runs[run.place as usize - 1];
        if let Some(before) = kept.last_mut() {
            run.settle(before);
        }
        if kept.len() == HISTORY {
            kept.remove(0);
        }
        // Nearly every field has one run: room for one, not the four a first push makes
        // (a city's 900,000 written fields kept 250 MB of room for runs never made).
        if kept.is_empty() {
            kept.reserve_exact(1);
        }
        let (writer, step) = (self.writer, self.step);
        kept.push(Change { writer, first: step, last: step, writes: 1, old, new: new.clone() });
        *run = Run { writer, place: run.place, last: step, writes: 1, bits: bits(new).unwrap_or(0) };
    }

    /// Keeps that the writer of now drew from the random source.
    pub(crate) fn drew(&mut self) {
        if self.draws.0 != self.step {
            self.draws = (self.step, Vec::new());
        }
        if self.draws.1.len() < DRAWS {
            self.draws.1.push(self.writer);
        }
    }

    /// Who drew from the random source in the last step anyone drew, and that step.
    pub(crate) fn draws(&self) -> (u32, &[Writer]) {
        (self.draws.0, &self.draws.1)
    }

    /// The runs of writes of a field, oldest first.
    pub(crate) fn runs(&self, entity: Entity, component: ComponentId, field: usize) -> Vec<Change> {
        let runs = self.fields.get(component.place()).and_then(|fields| fields.get(field));
        let run = runs.and_then(|runs| runs.get(entity.index() as usize)).filter(|run| run.place != 0);
        let Some(run) = run else { return Vec::new() };
        let mut kept = self.runs[run.place as usize - 1].clone();
        if let Some(newest) = kept.last_mut() {
            run.settle(newest);
        }
        kept
    }

    /// About how many bytes it takes to keep: the runs, the pages of records, and a little
    /// for each field and entity that has any.
    pub(crate) fn bytes(&self) -> usize {
        let (fields, runs) = self.size();
        let pages: usize = self.fields.iter().flatten().map(Column::made).sum();
        runs * size_of::<Change>()
            + pages * PAGE * size_of::<Run>()
            + fields * (size_of::<(ComponentId, u32)>() + size_of::<Vec<Change>>())
            + (self.seen.1 + self.made.len()) * (size_of::<Entity>() + size_of::<(u32, Writer)>())
    }

    /// How many fields have a history, and how many runs they hold between them.
    pub(crate) fn size(&self) -> (usize, usize) {
        let runs = self.runs.iter().map(Vec::len).sum();
        (self.runs.len() - self.free.len(), runs)
    }
}
