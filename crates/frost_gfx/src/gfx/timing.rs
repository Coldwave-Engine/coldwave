//! What the graphics card takes for each pass: a timestamp at the beginning and at the
//! end of every pass recorded, read back a few frames later without ever waiting, and
//! handed to `frost_profile` under the frame that submitted the work.
//!
//! The device is asked for `TIMESTAMP_QUERY` only when the adapter offers it, and for
//! nothing more: timestamps at the boundaries of passes, which Apple's GPUs have (family 6
//! and later) and which the graph's unit, a pass, needs. With none (WebGL2, the iOS
//! simulator, a driver without them) there is no [`Timer`] and no frame has a GPU time:
//! nothing measured on the processor stands in for one.
//!
//! The timer is made the first time a pass is drawn while somebody keeps what the
//! profiler measures (`frost_profile::keeping`): an exported game, or a test that draws
//! and reads no profile, makes no query set. One query set holds every slot's (Metal has
//! few counter buffers to give a process: tests that each opened a device with a set a
//! slot ran out of them, and every buffer made after was invalid).
//!
//! Each of [`SLOTS`] slots holds two timestamps for up to [`PASSES`] passes in that set,
//! a buffer they are resolved into and one the processor maps to read them. A
//! frame records into a free slot. Its timestamps are resolved only once the device says
//! the frame's work is done, by commands in a later frame's submit: Metal does not order
//! a copy of its counters after the passes that write them, and a copy in the same
//! submit read the slot's values from its use before (measured on an Apple M4 Max: most
//! frames had one timestamp of the two stale). Then the copy is mapped, and when the
//! mapping is done (each submit polls, never waiting) the times are read and the slot is
//! free again. A frame that finds every slot busy is not timed: the profiler adds no
//! stall.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// How many frames may be timed and waiting to be read at once: one recording, the rest
/// between submit and read.
pub(crate) const SLOTS: usize = 6;
/// Room for all sixteen atlas faces, sun and spot, each with culling and arguments,
/// then the depth/colour/effect passes. Any after this fixed capacity are not timed.
pub(crate) const PASSES: usize = 128;

const WAITING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

#[derive(Debug)]
enum State {
    Free,
    Recording,
    /// Submitted; the flag is set when the device has done the frame's work.
    Submitted(Arc<AtomicU8>),
    /// Its copy is in the commands about to be submitted.
    Resolving,
    /// Its copy is being mapped; the flag says when it is.
    Mapping(Arc<AtomicU8>),
}

#[derive(Debug)]
struct Slot {
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    /// The frame whose work it timed, as `frost_profile` numbers frames.
    frame: u64,
    /// Each timed pass's name, as its place in [`Timer::names`].
    passes: Vec<u16>,
    state: State,
}

/// The device's timestamps, when it has them.
#[derive(Debug)]
pub(crate) struct Timer {
    /// Every slot's timestamps: slot `at`'s from `at * PASSES * 2`.
    set: wgpu::QuerySet,
    slots: Vec<Slot>,
    /// The slot the frame being recorded writes into.
    current: Option<usize>,
    /// Every pass name seen.
    names: Vec<String>,
    /// Nanoseconds a tick.
    period: f64,
}

impl Timer {
    /// Makes the timer of `device` the first time it is wanted: when the device has
    /// timestamps and somebody keeps what the profiler measures.
    pub(crate) fn wanted(timer: &mut Option<Self>, device: &wgpu::Device, queue: &wgpu::Queue) {
        if timer.is_none() && has_timestamps(device) && frost_profile::keeping() {
            *timer = Some(Self::new(device, queue));
        }
    }

    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let bytes = (PASSES * 2 * 8) as u64;
        let set = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("frost pass times"),
            ty: wgpu::QueryType::Timestamp,
            count: (SLOTS * PASSES * 2) as u32,
        });
        let slots = (0..SLOTS)
            .map(|_| Slot {
                resolve: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frost pass times"),
                    size: bytes,
                    usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                    mapped_at_creation: false,
                }),
                read: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("frost pass times read"),
                    size: bytes,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                frame: 0,
                passes: Vec::with_capacity(PASSES),
                state: State::Free,
            })
            .collect();
        Self { set, slots, current: None, names: Vec::new(), period: f64::from(queue.get_timestamp_period()) }
    }

    /// Where the pass `name` about to be recorded writes its two timestamps: its query set
    /// and the first of its two places. None when the frame cannot be timed (every slot
    /// waiting to be read) or has timed [`PASSES`] passes already.
    pub(crate) fn begin(&mut self, name: &str) -> Option<(usize, u32)> {
        let at = match self.current {
            Some(at) => at,
            None => {
                let at = self.slots.iter().position(|slot| matches!(slot.state, State::Free))?;
                let slot = &mut self.slots[at];
                slot.state = State::Recording;
                slot.passes.clear();
                self.current = Some(at);
                at
            }
        };
        let id = match self.names.iter().position(|known| known == name) {
            Some(id) => id,
            None => {
                self.names.push(name.to_owned());
                self.names.len() - 1
            }
        };
        let slot = &mut self.slots[at];
        if slot.passes.len() == PASSES {
            return None;
        }
        slot.passes.push(id.min(u16::MAX as usize) as u16);
        Some((at, (at * PASSES * 2) as u32 + (slot.passes.len() as u32 - 1) * 2))
    }

    /// The query set every slot writes into.
    pub(crate) fn set(&self) -> &wgpu::QuerySet {
        &self.set
    }

    /// Records, at the end of the commands about to be submitted, the copy of the
    /// timestamps of every earlier frame whose work the device has done.
    pub(crate) fn resolve(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if let Some(at) = self.current {
            self.slots[at].frame = frost_profile::frame_number();
        }
        for (at, slot) in self.slots.iter_mut().enumerate() {
            let State::Submitted(done) = &slot.state else { continue };
            if done.load(Ordering::Acquire) == WAITING {
                continue;
            }
            let (first, count) = ((at * PASSES * 2) as u32, (slot.passes.len() * 2) as u32);
            encoder.resolve_query_set(&self.set, first..first + count, &slot.resolve, 0);
            encoder.copy_buffer_to_buffer(&slot.resolve, 0, &slot.read, 0, u64::from(count) * 8);
            slot.state = State::Resolving;
        }
    }

    /// After the commands are submitted: the frame's slot waits for its work to be done,
    /// and each copy just made is mapped, to be read when it is.
    pub(crate) fn submitted(&mut self, queue: &wgpu::Queue) {
        if let Some(at) = self.current.take() {
            let done = Arc::new(AtomicU8::new(WAITING));
            let told = Arc::clone(&done);
            queue.on_submitted_work_done(move || told.store(MAPPED, Ordering::Release));
            self.slots[at].state = State::Submitted(done);
        }
        for slot in &mut self.slots {
            if !matches!(slot.state, State::Resolving) {
                continue;
            }
            let flag = Arc::new(AtomicU8::new(WAITING));
            let told = Arc::clone(&flag);
            let bytes = (slot.passes.len() * 2 * 8) as u64;
            slot.read.map_async(wgpu::MapMode::Read, ..bytes, move |result| {
                told.store(if result.is_ok() { MAPPED } else { FAILED }, Ordering::Release);
            });
            slot.state = State::Mapping(flag);
        }
    }

    /// Reads every slot whose mapping is done and hands its times to `frost_profile`.
    /// Polls the device first, without waiting.
    pub(crate) fn collect(&mut self, device: &wgpu::Device) {
        if !self.slots.iter().any(|slot| matches!(slot.state, State::Mapping(_) | State::Submitted(_))) {
            return;
        }
        let _ = device.poll(wgpu::PollType::Poll);
        for slot in &mut self.slots {
            let State::Mapping(flag) = &slot.state else { continue };
            match flag.load(Ordering::Acquire) {
                WAITING => continue,
                MAPPED => {
                    let bytes = (slot.passes.len() * 2 * 8) as u64;
                    if let Ok(view) = slot.read.get_mapped_range(..bytes) {
                        hand_over(&view, slot, &self.names, self.period);
                    }
                    slot.read.unmap();
                }
                _ => {}
            }
            slot.state = State::Free;
        }
    }
}

/// Hands the times of one slot to `frost_profile`: each pass's, and the frame's from its
/// first pass's beginning to its last pass's end. A pair a backend left at zero, or that
/// runs backwards, is no time.
///
/// A pass's time is what it added to the frame: from its beginning, or the end of the
/// passes before it if they ended later, to its end. A pass's own two timestamps are
/// not its time on a GPU that overlaps passes. Metal times a render pass from the start
/// of its vertex stage to the end of its fragment stage, and Apple's tile GPUs run a
/// pass's vertex stage while the pass before it is still shading: measured on an Apple
/// M4 Max, a 32 by 32 effect after a 17 ms pass began 0.8 ms into it and ended 33 µs
/// after it, so by its own timestamps it took 16.2 ms, and so did every pass after it
/// (the test `passes_after_a_heavy_one_read_their_own_time_not_the_heavy_one_s`). Taken
/// in the order they were recorded, the passes' times add up to no more than the frame's.
/// Whether any pass overlapped the ones before it is told too (`frost_profile::gpu`).
fn hand_over(bytes: &[u8], slot: &Slot, names: &[String], period: f64) {
    let tick = |at: usize| u64::from_le_bytes(bytes[at * 8..at * 8 + 8].try_into().unwrap_or([0; 8]));
    let ns = |ticks: u64| (ticks as f64 * period) as u64;
    let pairs = slot.passes.iter().enumerate().map(|(at, id)| (*id, tick(at * 2), tick(at * 2 + 1)));
    let mut times = [(0, 0); PASSES];
    let (timed, first, last, overlapped) = added(pairs, &mut times);
    let mut passes: [(&str, u64); PASSES] = [("", 0); PASSES];
    for (pass, (id, ticks)) in passes.iter_mut().zip(&times[..timed]) {
        *pass = (&names[*id as usize], ns(*ticks));
    }
    if timed > 0 {
        frost_profile::gpu(slot.frame, ns(last - first), &passes[..timed], overlapped);
    }
}

/// From each pass's name and two timestamps, in the order recorded: what each pass added
/// (see [`hand_over`]) into `times`, how many were timed, the first beginning and the last
/// end, and whether any pass began before the passes before it had ended.
fn added(pairs: impl Iterator<Item = (u16, u64, u64)>, times: &mut [(u16, u64)]) -> (usize, u64, u64, bool) {
    let (mut timed, mut first, mut last, mut overlapped) = (0, u64::MAX, 0, false);
    for (id, begin, end) in pairs {
        if begin == 0 || end < begin || timed == times.len() {
            continue;
        }
        overlapped |= begin < last;
        times[timed] = (id, end.saturating_sub(begin.max(last)));
        timed += 1;
        (first, last) = (first.min(begin), last.max(end));
    }
    (timed, first, last, overlapped)
}

/// Whether `device` was opened with timestamps at the edges of passes.
pub(crate) fn has_timestamps(device: &wgpu::Device) -> bool {
    device.features().contains(wgpu::Features::TIMESTAMP_QUERY)
}

#[cfg(test)]
mod tests {
    use super::added;

    /// The numbers measured on an Apple M4 Max: a light pass, a 17 ms one, then two that
    /// began during it.
    #[test]
    fn a_pass_begun_during_the_one_before_adds_only_what_runs_after_it() {
        let pairs = [(0, 1_000, 1_008), (1, 1_050, 17_700), (2, 1_860, 17_734), (3, 1_864, 17_739)];
        let mut times = [(0, 0); 8];
        let (timed, first, last, overlapped) = added(pairs.into_iter(), &mut times);
        let passes = &times[..timed];
        assert_eq!(passes, [(0, 8), (1, 16_650), (2, 34), (3, 5)]);
        assert_eq!((first, last, overlapped), (1_000, 17_739, true));
        let sum: u64 = passes.iter().map(|(_, ticks)| ticks).sum();
        assert!(sum <= last - first);
    }

    /// Passes one after another keep their own times; a pair left at zero or running
    /// backwards (a stale end) is no time and moves nothing.
    #[test]
    fn passes_in_turn_keep_their_own_times_and_a_broken_pair_is_none() {
        let pairs = [(0, 100, 200), (1, 0, 250), (2, 210, 260), (3, 300, 120), (4, 270, 400)];
        let mut times = [(0, 0); 8];
        let (timed, first, last, overlapped) = added(pairs.into_iter(), &mut times);
        assert_eq!(&times[..timed], [(0, 100), (2, 50), (4, 130)]);
        assert_eq!((first, last, overlapped), (100, 400, false));
    }
}
