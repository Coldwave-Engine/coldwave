//! Where the scripts' work goes inside their functions: stacks sampled by count of work,
//! not by a clock, kept by step beside the step's record.
//!
//! The script host counts every loop turn and call a script makes (`script_work`), the
//! same on every machine and in a browser. Every [`EVERY`]th of them it hands this crate
//! the script's stack ([`sampled`]): each Luau frame's file, the line its function begins
//! on and the line it is at, innermost first. So the samples of a recorded run are the
//! same on every machine and every run, and two builds' samples differ only where the
//! work differs: a diff of them has no noise to see through.
//!
//! A frame and a stack are each interned once, by a 64-bit hash of what they are, so a
//! sample allocates nothing once its stack has been seen. A step's samples are kept in
//! the place its record is kept (`steps.rs`), the last [`crate::RECORDS`] step numbers.
//!
//! # A function's own time
//!
//! The host also says when the unit before a sampled one is counted ([`stretch`]). Luau
//! counts at every call, return and loop turn, so what lies between two units ran in one
//! function, the innermost of the sampled stack, and a caller's stretch never holds its
//! callee's time. Such a stretch less the spans that ended in it (engine calls, the
//! collector) and less the clock's own cost is one measure of that function; which
//! stretches are measured is by count, so it is the same in every run, and only their
//! lengths are the clock's. [`crate::step_totals`] shares the time a script's callback took
//! itself, which is measured whole, among its functions by them. Over one step they are
//! too few to tell; over a few hundred they are not.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::time::Instant;

use crate::{Table, RECORDS, TABLE};

/// How many units of the scripts' work go by between two samples.
pub const EVERY: u64 = 1_024;

thread_local! {
    /// The interval on this thread now: [`EVERY`], or 1 while every unit is attributed
    /// (`frost test` naming the line whose work changed).
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static NOW: std::cell::Cell<u64> = const { std::cell::Cell::new(EVERY) };
}

/// How many units of work go by between two samples on this thread now.
pub fn sample_every() -> u64 {
    NOW.get()
}

/// Sets how many units of work go by between two samples on this thread: 1 takes the
/// stack at every loop turn and call, which costs a stack walk each and says exactly where
/// all of a step's work went; 0 puts back [`EVERY`].
pub fn set_sample_every(every: u64) {
    NOW.set(if every == 0 { EVERY } else { every });
}

/// The most one stretch counts for, in nanoseconds: one the system took the processor away
/// in (milliseconds) would stand for a thousand that it did not.
const LONGEST_STRETCH: i64 = 50_000;
/// The most the clock's own cost counts for, in nanoseconds, for the same reason.
const LONGEST_CLOCK: i64 = 1_000;
/// How many stretches a callback's functions are told apart by, at least.
const FEWEST: u32 = 64;

/// The most frames of a stack a sample keeps, the innermost.
pub const DEPTH: usize = 24;

/// One frame of a sampled stack: the script's file, the line its function begins on and
/// the line it was at.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SampleFrame {
    /// The script's file, as its chunk is named.
    pub file: String,
    /// The line the function begins on: 0 for a file's own code.
    pub function: u32,
    /// The line it was at.
    pub line: u32,
}

/// A fixed hasher, so a frame and a stack hash the same in every run.
#[derive(Clone, Copy, Default)]
struct Fixed;

impl BuildHasher for Fixed {
    type Hasher = Fnv;
    fn build_hasher(&self) -> Fnv {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

/// FNV-1a: small, and the same on every machine.
#[derive(Clone, Copy)]
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// The unit before a sampled one was counted, and what was open then.
struct Stretch {
    began: Instant,
    /// What the clock said of nothing at all just before, in nanoseconds: its own cost, which
    /// changes with the core and its speed.
    clock: i64,
    /// The span open, how many of its runs had ended, and the time of what ran inside it.
    row: usize,
    runs: u32,
    inside: u64,
}

/// What a frame's function took itself inside the callback whose span is `row`, over
/// `count` stretches.
#[derive(Clone, Copy)]
struct Own {
    row: u32,
    frame: u32,
    count: u32,
    ns: i64,
}

/// A step's samples: its stacks, as (stack, how many), and its functions' stretches.
#[derive(Default)]
struct Taken {
    stacks: Vec<(u32, u32)>,
    own: Vec<Own>,
}

/// The samples kept.
#[derive(Default)]
pub(crate) struct Samples {
    /// Each frame seen, by its number.
    frames: Vec<SampleFrame>,
    frame_ids: HashMap<u64, u32, Fixed>,
    /// Each stack seen, outermost frame first, by its number.
    stacks: Vec<Box<[u32]>>,
    stack_ids: HashMap<u64, u32, Fixed>,
    /// The open step's samples.
    open: Taken,
    /// Each record's place: its step and its samples.
    kept: Vec<(u64, Taken)>,
    /// The stretch being measured.
    stretch: Option<Stretch>,
    /// A frame's numbers as a sample is made, reused.
    scratch: Vec<u32>,
}

impl Samples {
    /// Keeps the open step's samples in the place `place` as step `step`'s, or lets them
    /// go when the step keeps no record.
    pub(crate) fn close(&mut self, step: u64, place: Option<usize>) {
        self.stretch = None;
        let Some(place) = place else {
            self.open.stacks.clear();
            self.open.own.clear();
            return;
        };
        if self.kept.is_empty() {
            if self.open.stacks.is_empty() {
                return;
            }
            self.kept = (0..RECORDS).map(|_| (0, Taken::default())).collect();
        }
        let (kept_step, kept) = &mut self.kept[place];
        *kept_step = step;
        kept.stacks.clear();
        kept.stacks.append(&mut self.open.stacks);
        kept.own.clear();
        kept.own.append(&mut self.open.own);
    }

    fn of(&self, step: u64) -> Option<&Taken> {
        self.kept.get((step % RECORDS as u64) as usize).filter(|(kept, _)| *kept == step).map(|(_, of)| of)
    }

    /// How the callback whose span is `row` shares its own time among its functions, over
    /// the records in `places` and, with `open`, the open step: each function's file, line
    /// and stretches, and its share of one. Empty when they are too few to tell.
    pub(crate) fn shares(&self, row: usize, places: &[usize], open: bool) -> Vec<(&str, u32, u32, f64)> {
        let mut functions: Vec<(&str, u32, u32, i64)> = Vec::new();
        let kept = places.iter().filter_map(|place| self.kept.get(*place)).map(|(_, taken)| taken);
        for own in kept.chain(open.then_some(&self.open)).flat_map(|taken| &taken.own) {
            if own.row as usize != row {
                continue;
            }
            let SampleFrame { file, function, .. } = &self.frames[own.frame as usize];
            match functions.iter_mut().find(|(of, line, ..)| of == file && line == function) {
                Some((.., count, ns)) => (*count, *ns) = (*count + own.count, *ns + own.ns),
                None => functions.push((file, *function, own.count, own.ns)),
            }
        }
        functions.retain(|(.., ns)| *ns > 0);
        let all: i64 = functions.iter().map(|(.., ns)| ns).sum();
        if functions.iter().map(|(_, _, count, _)| count).sum::<u32>() < FEWEST {
            return Vec::new();
        }
        let share = |(file, line, count, ns)| (file, line, count, ns as f64 / all as f64);
        functions.into_iter().map(share).collect()
    }
}

impl Table {
    /// The span open now when it is a script's callback (`step()`), with how many of its
    /// runs ended in this step and what ran inside it so far.
    fn callback(&self) -> Option<(usize, u32, u64)> {
        let row = *self.open.last().filter(|_| self.open.len() > self.floor)?;
        self.spans[row].group.ends_with("()").then(|| {
            let inside = self.tree[row].children.iter().map(|child| self.spans[*child].lap.total_ns);
            (row, self.spans[row].lap.count, inside.sum())
        })
    }
}

/// Says that the unit of work before a sampled one has just been counted: what a function
/// takes itself is measured from here to [`sampled`]. A page's clock is too coarse to
/// measure it by, so a page keeps none. Never panics, as [`sampled`].
pub fn stretch() {
    if cfg!(target_family = "wasm") {
        return;
    }
    let _ = TABLE.try_with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else { return };
        let callback = table.callback();
        let read = Instant::now();
        let began = Instant::now();
        let clock = ((began - read).as_nanos() as i64).min(LONGEST_CLOCK);
        table.samples.stretch =
            callback.map(|(row, runs, inside)| Stretch { began, clock, row, runs, inside });
    });
}

/// Counts one sample of the scripts' stack, `frames` innermost first, as (file, line its
/// function begins on, line it is at), in the open step, and the stretch that ended at `now` as
/// the innermost's. Never panics: a sample that cannot be counted (the profiler busy, the
/// thread ending) is not.
pub fn sampled(frames: &[(&str, u32, u32)], now: Instant) {
    let _ = TABLE.try_with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else { return };
        let callback = table.callback();
        let samples = &mut table.samples;
        samples.scratch.clear();
        let mut stack = Fixed.build_hasher();
        // Outermost first: the root of the tree a flame graph draws.
        for &(file, function, line) in frames.iter().take(DEPTH).rev() {
            let mut hash = Fixed.build_hasher();
            hash.write(file.as_bytes());
            hash.write(&function.to_le_bytes());
            hash.write(&line.to_le_bytes());
            let key = hash.finish();
            let next = samples.frames.len() as u32;
            let id = *samples.frame_ids.entry(key).or_insert(next);
            if id == next {
                samples.frames.push(SampleFrame { file: file.to_owned(), function, line });
            }
            samples.scratch.push(id);
            stack.write(&id.to_le_bytes());
        }
        let key = stack.finish();
        let next = samples.stacks.len() as u32;
        let id = *samples.stack_ids.entry(key).or_insert(next);
        if id == next {
            samples.stacks.push(samples.scratch.clone().into_boxed_slice());
        }
        match samples.open.stacks.iter_mut().find(|(stack, _)| *stack == id) {
            Some((_, count)) => *count += 1,
            None => samples.open.stacks.push((id, 1)),
        }
        let (Some(stretch), Some((row, runs, inside))) = (samples.stretch.take(), callback) else { return };
        let Some(&frame) = samples.scratch.last() else { return };
        // The same run of the same callback: the stretch lies inside it.
        if (row, runs) != (stretch.row, stretch.runs) || inside < stretch.inside {
            return;
        }
        let took = (now - stretch.began).as_nanos() as i64 - (inside - stretch.inside) as i64;
        // Below nothing it stays: the clock's steps even out only if none is cut off.
        let ns = (took - stretch.clock).min(LONGEST_STRETCH);
        let row = row as u32;
        match samples.open.own.iter_mut().find(|own| (own.row, own.frame) == (row, frame)) {
            Some(own) => (own.count, own.ns) = (own.count + 1, own.ns + ns),
            None => samples.open.own.push(Own { row, frame, count: 1, ns }),
        }
    });
}

/// The samples of the steps from `from` to `to` that are kept, added together: each
/// stack, outermost frame first, with how many samples it had. The stacks in the order
/// first seen.
pub fn samples(from: u64, to: u64) -> Vec<(Vec<SampleFrame>, u64)> {
    TABLE.with_borrow(|table| {
        let samples = &table.samples;
        let mut counted: Vec<u64> = vec![0; samples.stacks.len()];
        for step in from.max(1)..=to.min(from.max(1) + RECORDS as u64 - 1) {
            for (stack, count) in samples.of(step).map_or(&[][..], |taken| &taken.stacks) {
                counted[*stack as usize] += u64::from(*count);
            }
        }
        counted
            .into_iter()
            .enumerate()
            .filter(|(_, count)| *count > 0)
            .map(|(stack, count)| {
                let frames =
                    samples.stacks[stack].iter().map(|id| samples.frames[*id as usize].clone()).collect();
                (frames, count)
            })
            .collect()
    })
}

/// Called as a step closes, with where its record goes when it keeps one.
pub(crate) fn close(table: &mut Table, step: u64, place: Option<usize>) {
    table.samples.close(step, place);
}
