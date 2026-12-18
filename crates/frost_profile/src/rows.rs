//! What each finished frame was, apart from its spans: one fixed-size row per frame,
//! in the same ring as the frames' totals, so keeping it allocates nothing once the ring
//! has grown.
//!
//! A row says how long the frame lasted, how long the picture it showed stayed on screen
//! before the next one ([`presented`]), whether the display skipped a refresh for it, what
//! the graphics card took for the work the frame submitted ([`gpu`], which arrives a few
//! frames late and is filed under the frame that submitted it), which steps it ran and
//! which it drew, and the counters that say how much work there was: `script_work`,
//! `draw_calls` and `triangles`, the same on every machine for the same step.
//!
//! [`level`] keeps a number that is set rather than added up, such as the bytes the
//! graphics card holds: a frame shows the last value set.

use std::collections::VecDeque;
use std::time::Instant;

use crate::{Table, TABLE};

/// One finished frame, as the ring keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameRow {
    /// The frame's number, as [`crate::Frame::number`] counts.
    pub number: u64,
    /// From the end of the frame before to the end of this one, in nanoseconds.
    pub total_ns: u64,
    /// From the picture before reaching the screen to this one's ([`presented`]): 0 for a
    /// frame that presented none.
    pub present_ns: u64,
    /// How many refreshes of the display went by with no new picture before this one: 0
    /// when it was on time, or presented none.
    pub missed: u32,
    /// What the graphics card took for the work this frame submitted, from the beginning
    /// of its first timed pass to the end of its last, in nanoseconds: none when the
    /// device has no timestamps, the frame submitted nothing timed, or the times have not
    /// arrived yet.
    pub gpu_ns: Option<u64>,
    /// Whether a pass of the frame's began on the graphics card before the passes before
    /// it had ended, as Apple's tile GPUs do: each pass's time is then what it added after
    /// them, not its own beginning to end ([`gpu`]).
    pub gpu_overlapped: bool,
    /// The first and last step the frame began, none when it began none.
    pub steps: Option<(u64, u64)>,
    /// The step the frame drew a picture of, none when it drew none.
    pub drew: Option<u64>,
    /// The counters `script_work` and `csharp_work` in the frame, added: the scripts' work
    /// (Luau's loop turns and calls, C#'s engine calls and queued writes), the same on
    /// every machine.
    pub script_work: u64,
    /// The counter `draw_calls` in the frame.
    pub draw_calls: u64,
    /// The counter `triangles` in the frame.
    pub triangles: u64,
    /// What the frame spent in the spans that wait ([`crate::WAITS`]: for the display or
    /// the graphics card), in nanoseconds: `total_ns` less this is the processor's work.
    pub waited_ns: u64,
}

/// The display's refresh period when nobody says another: a sixtieth of a second.
pub const PERIOD_NS: u64 = 16_666_667;

/// What the frames keep besides their spans: rows, present times, GPU times and levels.
pub(crate) struct Rows {
    /// The kept frames' rows, oldest first: at most [`crate::kept`], ending at the last frame.
    pub(crate) rows: VecDeque<FrameRow>,
    /// The first and last step begun in the frame open now.
    pub(crate) steps: Option<(u64, u64)>,
    /// When the last picture was presented, and how long after the one before it.
    presented: Option<Instant>,
    pub(crate) present_ns: u64,
    /// The display's refresh period, in nanoseconds.
    pub(crate) period_ns: u64,
    /// The name of each GPU pass seen, by its number in `gpu_past`.
    pub(crate) passes: Vec<String>,
    /// What each pass took in each kept frame it ran in, as (frame, pass, nanoseconds),
    /// in the order they arrived.
    pub(crate) gpu_past: VecDeque<(u64, u16, u64)>,
    /// Numbers that are set, not added: each name's last value.
    pub(crate) levels: Vec<(&'static str, u64)>,
}

impl Default for Rows {
    fn default() -> Self {
        Self {
            rows: VecDeque::new(),
            steps: None,
            presented: None,
            present_ns: 0,
            period_ns: PERIOD_NS,
            passes: Vec::new(),
            gpu_past: VecDeque::new(),
            levels: Vec::new(),
        }
    }
}

impl Rows {
    /// The row of frame `number`, while it is kept.
    pub(crate) fn row(&self, number: u64) -> Option<&FrameRow> {
        let oldest = self.rows.front()?.number;
        self.rows.get(number.checked_sub(oldest)? as usize)
    }

    fn row_mut(&mut self, number: u64) -> Option<&mut FrameRow> {
        let oldest = self.rows.front()?.number;
        self.rows.get_mut(number.checked_sub(oldest)? as usize)
    }

    /// What each GPU pass took in frame `number`, by name, in the order they ran.
    pub(crate) fn passes_of(&self, number: u64) -> Vec<(String, u64)> {
        self.gpu_past
            .iter()
            .filter(|(frame, _, _)| *frame == number)
            .map(|(_, pass, ns)| (self.passes[*pass as usize].clone(), *ns))
            .collect()
    }
}

/// Says that a picture has just been presented: the frame open now shows it, and how
/// long the picture before it stayed on screen is this frame's `present_ns`.
pub fn presented() {
    let now = Instant::now();
    TABLE.with_borrow_mut(|table| {
        let rows = &mut table.rows;
        rows.present_ns = rows.presented.map_or(0, |then| (now - then).as_nanos() as u64);
        rows.presented = Some(now);
    });
}

/// Says how often the display shows a new picture, in nanoseconds: what a missed refresh
/// is measured against, and what a spike's default budget is made of. 0 puts back
/// [`PERIOD_NS`].
pub fn display_period(ns: u64) {
    TABLE.with_borrow_mut(|table| table.rows.period_ns = if ns == 0 { PERIOD_NS } else { ns });
}

/// The display's refresh period, as [`display_period`] last said.
pub fn period() -> u64 {
    TABLE.with_borrow(|table| table.rows.period_ns)
}

/// Sets a number that is not added up over a frame, such as the bytes the graphics card
/// holds: every frame from now on shows this value, until another is set.
pub fn level(name: &'static str, value: u64) {
    TABLE.with_borrow_mut(|table| match table.rows.levels.iter_mut().find(|(known, _)| *known == name) {
        Some(level) => level.1 = value,
        None => table.rows.levels.push((name, value)),
    });
}

/// The number the frame open now will have when it ends: what [`gpu`] is to be told for
/// the work submitted in it.
pub fn frame_number() -> u64 {
    TABLE.with_borrow(|table| table.frames + 1)
}

/// Files what the graphics card took for the work frame `frame` submitted: `total_ns`
/// from its first timed pass's beginning to its last's end, and each pass's time by name:
/// what it added to the frame, from its beginning or the end of the passes before it,
/// whichever is later, to its end, so that they add up to no more than the frame.
/// `overlapped` says a pass began before the passes before it ended. It may come a few
/// frames late; a frame no longer kept is not filed.
pub fn gpu(frame: u64, total_ns: u64, passes: &[(&str, u64)], overlapped: bool) {
    TABLE.with_borrow_mut(|table| {
        let Some(row) = table.rows.row_mut(frame) else {
            // Not ended yet (the frame open now, when a test files at once) or forgotten.
            if frame != table.frames + 1 {
                return;
            }
            table.pending_gpu = Some((frame, total_ns, overlapped));
            file_passes(table, frame, passes);
            return;
        };
        row.gpu_ns = Some(total_ns);
        row.gpu_overlapped = overlapped;
        file_passes(table, frame, passes);
        crate::spikes::gpu_arrived(table, frame);
    });
}

fn file_passes(table: &mut Table, frame: u64, passes: &[(&str, u64)]) {
    let rows = &mut table.rows;
    for (name, ns) in passes {
        let pass = match rows.passes.iter().position(|known| known == name) {
            Some(pass) => pass,
            None => {
                rows.passes.push((*name).to_owned());
                rows.passes.len() - 1
            }
        };
        rows.gpu_past.push_back((frame, pass.min(u16::MAX as usize) as u16, *ns));
    }
}

/// Ends the frame's row: called by `end_frame` once the frame's number and total are
/// known and its counters' `last` are set.
pub(crate) fn end_row(table: &mut Table, number: u64, total_ns: u64, drew: Option<u64>) {
    let counted =
        |name: &str| table.counters.iter().find(|counter| counter.name == name).map_or(0, |c| c.last);
    // C# work counts with Luau's, so a C# game's slow frame is told from a busy machine.
    let (script_work, draw_calls, triangles) =
        (counted("script_work") + counted("csharp_work"), counted("draw_calls"), counted("triangles"));
    let waited_ns = table
        .spans
        .iter()
        .filter(|row| row.detail.is_empty() && crate::WAITS.contains(&row.group))
        .map(|row| row.last.total_ns)
        .sum();
    let rows = &mut table.rows;
    let present_ns = std::mem::take(&mut rows.present_ns);
    let missed = match present_ns {
        0 => 0,
        // Half a period late is a refresh missed; each whole period more is another.
        ns => ((ns + rows.period_ns / 2) / rows.period_ns).saturating_sub(1) as u32,
    };
    let (gpu_ns, gpu_overlapped) = match table.pending_gpu.take() {
        Some((frame, ns, overlapped)) if frame == number => (Some(ns), overlapped),
        _ => (None, false),
    };
    let kept = table.kept;
    let rows = &mut table.rows;
    while rows.rows.len() >= kept {
        rows.rows.pop_front();
    }
    let oldest = number.saturating_sub(kept as u64 - 1);
    while rows.gpu_past.front().is_some_and(|(frame, _, _)| *frame < oldest) {
        rows.gpu_past.pop_front();
    }
    rows.rows.push_back(FrameRow {
        number,
        total_ns,
        present_ns,
        missed,
        gpu_ns,
        gpu_overlapped,
        steps: rows.steps.take(),
        drew,
        script_work,
        draw_calls,
        triangles,
        waited_ns,
    });
}

/// The rows of the kept frames numbered `from` to `to`, both included.
pub fn frame_rows(from: u64, to: u64) -> Vec<FrameRow> {
    TABLE.with_borrow(|table| {
        table.rows.rows.iter().filter(|row| (from..=to).contains(&row.number)).copied().collect()
    })
}

/// What each GPU pass took in frame `number`, by name, in the order they ran: empty when
/// none was timed or the frame is no longer kept.
pub fn gpu_passes(number: u64) -> Vec<(String, u64)> {
    TABLE.with_borrow(|table| table.rows.passes_of(number))
}

/// The levels set so far, each with its last value, in the order first set.
pub fn levels() -> Vec<(&'static str, u64)> {
    TABLE.with_borrow(|table| table.rows.levels.clone())
}
