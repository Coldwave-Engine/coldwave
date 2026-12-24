//! What each step of a game took: the same spans and counters, cut where a step begins
//! instead of where a frame ends, and kept by step number in two tiers.
//!
//! Whoever steps the game calls [`begin_step`] as a step starts, and says how the step
//! is run. Everything measured from there to the next call is that step's: its stages,
//! its scripts, and the picture drawn of it afterwards. A program that never calls it
//! keeps nothing.
//!
//! A step's *record*, every span and counter used in it, is kept in the place
//! `step % RECORDS`: the last [`RECORDS`] step numbers, a minute at sixty steps a second.
//! Its *row*, the time of its span `"step"` and how it was run, is kept in the place
//! `step % ROWS`: the last [`ROWS`], an hour. Each is written in the same time whatever
//! is kept, and what is in a place is told until something else is written there:
//!
//! - a step that is [`Run::Played`] writes both places, over whatever is there;
//! - one that is [`Run::Replayed`] writes its place unless the same step stands there as
//!   played: the engine playing a game again to reach a step never hides how it was
//!   played, and a step played more than a minute ago gets its record back from the
//!   replay, while its row keeps the time it was played;
//! - one that is [`Run::Aside`] writes nothing.
//!
//! Apart from both, the [`WORST`] slowest steps of the game's own run keep their record
//! as they were played for as long as the run goes on, for [`recorded_step`]: the steps
//! a person asks about are the slow ones, and by then most are older than a minute. A
//! step that is played again (the game went back and on) is kept as it was played last.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::{CounterStat, Node, Row, Table, KEEPING, SILENT, TABLE};

/// How many of the last step numbers keep their record, every span and counter used
/// in the step: a minute at sixty steps a second.
pub const RECORDS: usize = 3_600;
/// How many keep their row, what the step took and how it was run: an hour.
pub const ROWS: usize = 216_000;
/// What keeping one span or counter costs once it is used in a kept step, in bytes: a
/// place for each record.
pub const SPAN_BYTES: usize = RECORDS * std::mem::size_of::<Took>();
/// What an hour of rows holds, in bytes.
pub const HOUR_BYTES: usize = ROWS * std::mem::size_of::<Place>();
/// The span whose time is a step's own: its row's time.
pub const STEP_SPAN: &str = "step";
/// How many of the slowest steps of the run keep their record as they were played,
/// however long ago: see [`recorded_step`].
pub const WORST: usize = 16;

/// How a step is run, which says what is kept of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Run {
    /// The game's own run: kept, over whatever was in its places.
    #[default]
    Played,
    /// The engine playing the step again on the way to another (a seek): kept over
    /// anything but the same step as it was played.
    Replayed,
    /// A step of a future tried and left (a search from a kept moment): not kept.
    Aside,
}

/// One span's or counter's numbers in one step: the total (nanoseconds, or what was
/// counted) and how many times it ran.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Took {
    pub(crate) total: u64,
    pub(crate) count: u32,
}

/// What a place holds: the step (0 for none), and what it took with whether it was
/// replayed in the lowest bit.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    step: u64,
    taken: u64,
}

impl Place {
    fn new(step: u64, ns: u64, replayed: bool) -> Self {
        Self { step, taken: (ns.min(u64::MAX >> 1) << 1) | u64::from(replayed) }
    }

    fn replayed(self) -> bool {
        self.taken & 1 == 1
    }

    /// Whether the step `step` run as `run` may be written here.
    fn takes(self, step: u64, run: Run) -> bool {
        match run {
            Run::Played => true,
            // A replay hides no play of the same step; another step is older, and gives way.
            Run::Replayed => self.step != step || self.replayed(),
            Run::Aside => false,
        }
    }
}

/// What the profiler keeps of steps, besides each span's and counter's own records.
#[derive(Default)]
pub(crate) struct Steps {
    /// The step begun last, 0 before any, and whether its record and its row are written
    /// in their places when it ends.
    open: u64,
    record: bool,
    row: bool,
    /// What each place of a record holds: the step and whether it was replayed.
    records: Vec<Place>,
    /// Each place of a row, grown as the run grows, to [`ROWS`].
    rows: Vec<Place>,
    /// Which span is [`STEP_SPAN`], once it has run.
    timer: Option<usize>,
    /// Whether the open step is [`Run::Played`].
    played: bool,
    /// The [`WORST`] slowest played steps, each with what its span [`STEP_SPAN`] took and
    /// its record as it was played, in no set order.
    worst: Vec<(u64, StepTimes)>,
}

/// One span's numbers in a step, or over a range of steps, in the tree of the spans
/// that ran there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepSpan {
    /// The span's name, as in a [`crate::SpanStat`].
    pub name: String,
    /// How many times it ran.
    pub count: u32,
    /// The time of all its runs together, in nanoseconds.
    pub total_ns: u64,
    /// The index, in the same list, of the span it ran inside: none at the top of the step.
    /// A parent comes before what runs inside it.
    pub parent: Option<usize>,
    /// Where in a script it is, as `FILE:LINE`, when it was opened with [`crate::span_at`].
    pub at: Option<String>,
}

/// What one step took.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepTimes {
    /// The step, as [`begin_step`] was told.
    pub step: u64,
    /// Whether this is of a [`Run::Replayed`] step: its row may still hold the time the
    /// step was played.
    pub replayed: bool,
    /// The spans that ran in it, each place in the tree once, a parent before what runs
    /// inside it.
    pub spans: Vec<StepSpan>,
    /// The counters that were added to.
    pub counters: Vec<CounterStat>,
}

impl StepTimes {
    /// What the span `name` took in the step, in nanoseconds, in all the places it ran: 0
    /// when it did not run.
    pub fn of(&self, name: &str) -> u64 {
        self.spans.iter().filter(|span| span.name == name).map(|span| span.total_ns).sum()
    }

    /// What was added to the counter `name` in the step: 0 when nothing was.
    pub fn counted(&self, name: &str) -> u64 {
        self.counters.iter().find(|counter| counter.name == name).map_or(0, |counter| counter.value)
    }
}

/// A step's row: what its span [`STEP_SPAN`] took, and how it was run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepRow {
    /// The step.
    pub step: u64,
    /// What it took, in nanoseconds.
    pub ns: u64,
    /// Whether it was [`Run::Replayed`].
    pub replayed: bool,
}

/// A stretch of steps and the slowest of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    /// The first step of the stretch.
    pub from: u64,
    /// The last.
    pub to: u64,
    /// The slowest row of the stretch (of two as slow, the earlier); none when no row
    /// is kept in it.
    pub worst: Option<StepRow>,
}

/// Says that the step numbered `step` begins, run as `run`: what is measured from now on
/// is its own, and the step before is finished and kept as it was run. The same number
/// may begin again (a game played again from its start).
pub fn begin_step(step: u64, run: Run) {
    if SILENT.get() {
        return;
    }
    KEEPING.set(true);
    TABLE.with_borrow_mut(|table| {
        close(table);
        table.steps.open(step, run);
        if run == Run::Played {
            let first = table.rows.steps.map_or(step, |(first, _)| first);
            table.rows.steps = Some((first, step));
        }
        // What is open now is the step before's: no span of this one runs inside it.
        table.floor = table.open.len();
    });
}

/// Writes what the open step measured in the places it was given, and starts every
/// span and counter from zero.
fn close(table: &mut Table) {
    let steps = &mut table.steps;
    let place = (steps.open % RECORDS as u64) as usize;
    if steps.timer.is_none() {
        let top = |(row, node): (&Row, &Node)| {
            row.group == STEP_SPAN && row.detail.is_empty() && node.parent.is_none()
        };
        steps.timer = table.spans.iter().zip(&table.tree).position(top);
    }
    if steps.played {
        let ns = steps.timer.map_or(0, |timer| table.spans[timer].lap.total_ns);
        keep_if_worst(table, ns);
    }
    let steps = &mut table.steps;
    if steps.row {
        let ns = steps.timer.map_or(0, |timer| table.spans[timer].lap.total_ns);
        let at = (steps.open % ROWS as u64) as usize;
        steps.rows[at] = Place::new(steps.open, ns, steps.rows[at].replayed());
    }
    let keep = |kept: &mut Option<Box<[Took]>>, took: Took| match kept {
        Some(kept) => kept[place] = took,
        None if took.count > 0 => {
            let mut fresh = vec![Took::default(); RECORDS].into_boxed_slice();
            fresh[place] = took;
            *kept = Some(fresh);
        }
        None => {}
    };
    for row in &mut table.spans {
        (row.mark, row.pictured) = Default::default();
        let lap = std::mem::take(&mut row.lap);
        if steps.record {
            keep(&mut row.kept, Took { total: lap.total_ns, count: lap.count });
        }
    }
    for counter in &mut table.counters {
        (counter.mark, counter.pictured) = (0, 0);
        let added = std::mem::take(&mut counter.lap);
        if steps.record {
            keep(&mut counter.kept, Took { total: added, count: u32::from(added > 0) });
        }
    }
    let (step, record) = (steps.open, steps.record);
    crate::samples::close(table, step, record.then_some(place));
}

/// Keeps the step that ends, played and taking `ns`, among the [`WORST`] as it was
/// played, when it is one of them: the only time a step's record is copied out.
fn keep_if_worst(table: &mut Table, ns: u64) {
    let step = table.steps.open;
    let worst = &mut table.steps.worst;
    // Played again, the step is what it was this time.
    worst.retain(|(_, times)| times.step != step);
    let fastest = worst.iter().enumerate().min_by_key(|(_, (ns, _))| *ns).map(|(at, (ns, _))| (at, *ns));
    if let Some((at, fastest)) = fastest.filter(|_| worst.len() == WORST) {
        if ns <= fastest {
            return;
        }
        worst.swap_remove(at);
    }
    let lap = |took: Took| Some(took).filter(|took| took.count > 0);
    let (spans, _) =
        tree(&table.spans, &table.tree, |row| lap(Took { total: row.lap.total_ns, count: row.lap.count }));
    let counters = table.counters.iter().filter(|counter| counter.lap > 0);
    let counters = counters.map(|counter| CounterStat { name: counter.name.to_owned(), value: counter.lap });
    let times = StepTimes { step, replayed: false, spans, counters: counters.collect() };
    table.steps.worst.push((ns, times));
}

impl Steps {
    /// Begins `step`: gives it its places when it may have them.
    fn open(&mut self, step: u64, run: Run) {
        (self.open, self.record, self.row) = (step, false, false);
        self.played = run == Run::Played && step > 0;
        if run == Run::Aside || step == 0 {
            return;
        }
        if self.records.is_empty() {
            self.records = vec![Place::default(); RECORDS];
        }
        let replayed = run == Run::Replayed;
        let record = &mut self.records[(step % RECORDS as u64) as usize];
        self.record = record.takes(step, run);
        if self.record {
            *record = Place::new(step, 0, replayed);
        }
        let at = (step % ROWS as u64) as usize;
        if at >= self.rows.len() {
            // Grown by doubling, but never past an hour.
            if at >= self.rows.capacity() {
                let room = (self.rows.capacity() * 2).max(4_096).max(at + 1).min(ROWS);
                self.rows.reserve_exact(room - self.rows.len());
            }
            self.rows.resize(at + 1, Place::default());
        }
        self.row = self.rows[at].takes(step, run);
        if self.row {
            self.rows[at] = Place::new(step, 0, replayed);
        }
    }

    /// The row of a place, with the open step's time as measured so far.
    fn row(&self, place: Place, spans: &[crate::Row]) -> StepRow {
        let open = place.step == self.open && self.row;
        let ns = match (open, self.timer) {
            (true, Some(timer)) => spans[timer].lap.total_ns,
            (true, None) => 0,
            (false, _) => place.taken >> 1,
        };
        StepRow { step: place.step, ns, replayed: place.replayed() }
    }

    /// Every row kept for a step from `from` to `to`, in no set order.
    fn each(&self, spans: &[crate::Row], from: u64, to: u64, mut each: impl FnMut(StepRow)) {
        let from = from.max(1);
        if from > to || self.rows.is_empty() {
            return;
        }
        if to - from < self.rows.len() as u64 {
            // Each step of a range shorter than the places has a place of its own.
            for step in from..=to {
                let place = self.rows.get((step % ROWS as u64) as usize);
                if let Some(place) = place.filter(|place| place.step == step) {
                    each(self.row(*place, spans));
                }
            }
        } else {
            for place in self.rows.iter().filter(|place| (from..=to).contains(&place.step)) {
                each(self.row(*place, spans));
            }
        }
    }
}

/// Everything measured in the step numbered `step`, as its record holds it; for the
/// last step begun, what was measured so far. `None` when no record of it is kept.
pub fn step_times(step: u64) -> Option<StepTimes> {
    TABLE.with_borrow(|table| {
        let steps = &table.steps;
        let at = (step % RECORDS as u64) as usize;
        let place = steps.records.get(at).filter(|place| place.step == step && step > 0)?;
        let open = step == steps.open && steps.record;
        let took = |lap: Took, kept: &Option<Box<[Took]>>| match open {
            true => Some(lap).filter(|took| took.count > 0),
            false => kept.as_ref().map(|kept| kept[at]).filter(|took| took.count > 0),
        };
        let (spans, _) = tree(&table.spans, &table.tree, |row| {
            took(Took { total: row.lap.total_ns, count: row.lap.count }, &row.kept)
        });
        let counters = table.counters.iter().filter_map(|counter| {
            let took = took(Took { total: counter.lap, count: u32::from(counter.lap > 0) }, &counter.kept)?;
            Some(CounterStat { name: counter.name.to_owned(), value: took.total })
        });
        Some(StepTimes { step, replayed: place.replayed(), spans, counters: counters.collect() })
    })
}

/// Everything measured in the step numbered `step` as it was played: its record while it
/// is kept and not of a replay, or, once that is gone, as one of the [`WORST`] slowest
/// played steps. `None` when neither is kept.
pub fn recorded_step(step: u64) -> Option<StepTimes> {
    let kept = TABLE.with_borrow(|table| {
        let worst = table.steps.worst.iter().find(|(_, times)| times.step == step);
        worst.map(|(_, times)| times.clone())
    });
    kept.or_else(|| step_times(step).filter(|times| !times.replayed))
}

/// The rows that `took` gives numbers, as a list in which each one's parent is an index
/// of the list. Rows are made after the row they run inside, so the table's order puts a
/// parent first. A row whose parent took nothing (it ran across where a step begins) is
/// at the top. With it, each row's place in the list.
fn tree(
    rows: &[Row],
    nodes: &[Node],
    mut took: impl FnMut(&Row) -> Option<Took>,
) -> (Vec<StepSpan>, Vec<Option<usize>>) {
    let mut placed: Vec<Option<usize>> = vec![None; rows.len()];
    let mut spans = Vec::new();
    for (at, (row, node)) in rows.iter().zip(nodes).enumerate() {
        let Some(Took { total, count }) = took(row) else { continue };
        placed[at] = Some(spans.len());
        spans.push(StepSpan {
            name: row.name(),
            count,
            total_ns: total,
            parent: node.parent.and_then(|parent| placed[parent]),
            at: node.at(),
        });
    }
    (spans, placed)
}

/// Every span of the steps from `from` to `to` whose record is kept, added together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// The first step added; 0 when none is kept in the range.
    pub from: u64,
    /// The last step added; 0 when none is.
    pub to: u64,
    /// How many steps were added.
    pub steps: u64,
    /// Each place in the tree, with what it took over those steps, as a step's spans.
    /// Inside a script's callback (`step()`) also each function it called, directly or
    /// not, named [`FUNCTION`], `at` the line it begins on: `total_ns` is what the function
    /// took itself, without the functions and the engine calls it made, `count` the
    /// stretches of it that were measured (`samples.rs`). What is left of the callback is
    /// its own.
    pub spans: Vec<StepSpan>,
}

/// The name of a script's function among [`Totals::spans`].
pub const FUNCTION: &str = "function";

/// Adds up the records of the steps from `from` to `to` that are kept: what a profiler
/// shows of a stretch of the game, every span in the place it ran, and the scripts' functions
/// apart when the stretch is long enough to tell them. The open step counts with what it
/// measured so far.
pub fn step_totals(from: u64, to: u64) -> Totals {
    TABLE.with_borrow(|table| {
        let steps = &table.steps;
        let from = from.max(1);
        let mut kept: Vec<usize> = Vec::new();
        let mut open = false;
        let (mut first, mut last) = (0, 0);
        if from <= to && !steps.records.is_empty() {
            // Each place holds one step: those of the range that are kept.
            let mut each = |step: u64, place: usize| {
                if step == steps.open && steps.record {
                    open = true;
                } else {
                    kept.push(place);
                }
                first = if first == 0 { step } else { first.min(step) };
                last = last.max(step);
            };
            if to - from < RECORDS as u64 {
                for step in from..=to {
                    let place = (step % RECORDS as u64) as usize;
                    if steps.records[place].step == step {
                        each(step, place);
                    }
                }
            } else {
                for (place, held) in steps.records.iter().enumerate() {
                    if (from..=to).contains(&held.step) && held.step > 0 {
                        each(held.step, place);
                    }
                }
            }
        }
        let (mut spans, placed) = tree(&table.spans, &table.tree, |row| {
            let mut sum = match open {
                true => Took { total: row.lap.total_ns, count: row.lap.count },
                false => Took::default(),
            };
            if let Some(records) = &row.kept {
                for &place in &kept {
                    sum.total += records[place].total;
                    sum.count = sum.count.saturating_add(records[place].count);
                }
            }
            Some(sum).filter(|sum| sum.count > 0)
        });
        for (row, at) in placed.iter().enumerate() {
            let Some(at) = *at else { continue };
            let shares = table.samples.shares(row, &kept, open);
            let inside: u64 = spans.iter().filter(|span| span.parent == Some(at)).map(|s| s.total_ns).sum();
            let own = spans[at].total_ns.saturating_sub(inside);
            for (file, line, count, share) in shares {
                let place = format!("{file}:{line}");
                // The callback's own part is what is left of it.
                if spans[at].at.as_ref() == Some(&place) {
                    continue;
                }
                spans.push(StepSpan {
                    name: FUNCTION.to_owned(),
                    count,
                    total_ns: (own as f64 * share) as u64,
                    parent: Some(at),
                    at: Some(place),
                });
            }
        }
        let steps = kept.len() as u64 + u64::from(open);
        Totals { from: first, to: last, steps, spans }
    })
}

/// The first and the last step from `from` to `to` that have a row: `None` when none has.
pub fn step_range(from: u64, to: u64) -> Option<(u64, u64)> {
    let mut range: Option<(u64, u64)> = None;
    TABLE.with_borrow(|table| {
        table.steps.each(&table.spans, from, to, |row| {
            let (first, last) = range.unwrap_or((row.step, row.step));
            range = Some((first.min(row.step), last.max(row.step)));
        });
    });
    range
}

/// The rows of the steps from `from` to `to`, in step order. The open step's time is
/// what was measured in it so far.
pub fn step_rows(from: u64, to: u64) -> Vec<StepRow> {
    let mut rows = Vec::new();
    TABLE.with_borrow(|table| table.steps.each(&table.spans, from, to, |row| rows.push(row)));
    rows.sort_unstable_by_key(|row| row.step);
    rows
}

/// The `most` slowest rows from `from` to `to`, the slowest first; of two as slow, the
/// earlier first.
pub fn slowest_steps(from: u64, to: u64, most: usize) -> Vec<StepRow> {
    // The slowest so far, the least slow of them on top to be put out.
    let mut slowest: BinaryHeap<Reverse<(u64, Reverse<u64>, bool)>> = BinaryHeap::with_capacity(most + 1);
    TABLE.with_borrow(|table| {
        table.steps.each(&table.spans, from, to, |row| {
            slowest.push(Reverse((row.ns, Reverse(row.step), row.replayed)));
            if slowest.len() > most {
                slowest.pop();
            }
        });
    });
    // Sorted from the least slow up, which is the slowest first once unwrapped.
    let sorted = slowest.into_sorted_vec();
    sorted.into_iter().map(|Reverse((ns, Reverse(step), replayed))| StepRow { step, ns, replayed }).collect()
}

/// The steps from `from` to `to` cut into `count` stretches as equal as whole steps
/// allow, each with its slowest row: fewer when the range has fewer steps.
pub fn step_buckets(from: u64, to: u64, count: usize) -> Vec<Bucket> {
    if from > to || count == 0 {
        return Vec::new();
    }
    let span = u128::from(to - from) + 1;
    let count = (count as u128).min(span);
    // The first step of stretch `at`: where `(step - from) * count / span` reaches it.
    let first = |at: u128| from + ((at * span).div_ceil(count)) as u64;
    let mut buckets: Vec<Bucket> =
        (0..count).map(|at| Bucket { from: first(at), to: first(at + 1) - 1, worst: None }).collect();
    TABLE.with_borrow(|table| {
        table.steps.each(&table.spans, from, to, |row| {
            let at = (u128::from(row.step - from) * count / span) as usize;
            let worst = &mut buckets[at].worst;
            if worst.is_none_or(|worst| (row.ns, Reverse(row.step)) > (worst.ns, Reverse(worst.step))) {
                *worst = Some(row);
            }
        });
    });
    buckets
}

/// What the kept steps hold now, in bytes: the places of records and rows, and each
/// span's and counter's records.
pub fn steps_bytes() -> usize {
    TABLE.with_borrow(|table| {
        let steps = &table.steps;
        let records = table.spans.iter().filter(|row| row.kept.is_some()).count()
            + table.counters.iter().filter(|counter| counter.kept.is_some()).count();
        (steps.records.capacity() + steps.rows.capacity()) * std::mem::size_of::<Place>()
            + records * SPAN_BYTES
    })
}
