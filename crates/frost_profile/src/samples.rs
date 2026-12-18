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

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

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

/// The samples kept.
#[derive(Default)]
pub(crate) struct Samples {
    /// Each frame seen, by its number.
    frames: Vec<SampleFrame>,
    frame_ids: HashMap<u64, u32, Fixed>,
    /// Each stack seen, outermost frame first, by its number.
    stacks: Vec<Box<[u32]>>,
    stack_ids: HashMap<u64, u32, Fixed>,
    /// The open step's samples, as (stack, how many).
    open: Vec<(u32, u32)>,
    /// Each record's place: its step and its samples.
    kept: Vec<(u64, Vec<(u32, u32)>)>,
    /// A frame's numbers as a sample is made, reused.
    scratch: Vec<u32>,
}

impl Samples {
    /// Keeps the open step's samples in the place `place` as step `step`'s, or lets them
    /// go when the step keeps no record.
    pub(crate) fn close(&mut self, step: u64, place: Option<usize>) {
        let Some(place) = place else {
            self.open.clear();
            return;
        };
        if self.kept.is_empty() {
            if self.open.is_empty() {
                return;
            }
            self.kept = (0..RECORDS).map(|_| (0, Vec::new())).collect();
        }
        let (kept_step, kept) = &mut self.kept[place];
        *kept_step = step;
        kept.clear();
        kept.append(&mut self.open);
    }

    fn of(&self, step: u64) -> &[(u32, u32)] {
        match self.kept.get((step % RECORDS as u64) as usize) {
            Some((kept, samples)) if *kept == step => samples,
            _ => &[],
        }
    }
}

/// Counts one sample of the scripts' stack, `frames` innermost first, as (file, line its
/// function begins on, line it is at), in the open step. Never panics: a sample that
/// cannot be counted (the profiler busy, the thread ending) is not.
pub fn sampled(frames: &[(&str, u32, u32)]) {
    let _ = TABLE.try_with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else { return };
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
        match samples.open.iter_mut().find(|(stack, _)| *stack == id) {
            Some((_, count)) => *count += 1,
            None => samples.open.push((id, 1)),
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
            for (stack, count) in samples.of(step) {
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
