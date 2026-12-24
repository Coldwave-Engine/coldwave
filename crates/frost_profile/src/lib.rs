//! `frost_profile` is layer 1 of Coldwave: timed spans and counters, added up per frame.
//!
//! Any crate can time a piece of work without being handed anything:
//!
//! ```
//! {
//!     let _span = frost_profile::span("render.build");
//!     // ... the work ...
//! } // the span ends here
//! frost_profile::count("quads", 12);
//! frost_profile::end_frame();
//!
//! let frame = frost_profile::last_frame();
//! assert_eq!(frame.spans[0].name, "render.build");
//! assert_eq!((frame.spans[0].count, frame.counters[0].value), (1, 12));
//! ```
//!
//! # How it works
//!
//! Each thread has its own table. A span reads the clock when it starts and when it is
//! dropped, and adds the time to its row: how many times it ran this frame, the total and
//! the longest run. [`end_frame`] closes the frame: the rows become the *last frame*, which
//! [`last_frame`] copies out, and counting starts again from zero.
//!
//! A span opened while another is open runs inside it, and a row is kept for each place in
//! that tree: `physics.ray` inside one script's `step()` is another row than inside
//! another's. A step's record keeps the tree (each span's parent), so a profiler can say
//! where the time of a stage went; a frame adds the rows of one name together. Spans open
//! when a step begins are no step's parents: each step's tree starts at its own top.
//! [`span_at`] opens a span that also says where in a script it is, as `FILE:LINE`; a
//! script host opens one for each engine call a script makes that may take time, and
//! [`keeping`] tells it whether anybody keeps them, so that a program that never reads
//! them does not look the line up.
//!
//! Whoever owns the loop decides what a frame is. `frost dev` ends one after each presented
//! picture; a server with no window ends one after each request. Whoever draws a picture
//! says so with [`drew`], and the last frame that drew one is kept apart, for
//! [`last_drawn_frame`]: a frame of a request that only read is no picture's.
//!
//! # Cost
//!
//! A span is two clock reads, a search of the rows inside the one open by name, and a push
//! on the list of open spans. A test in this crate measures it: about 70 ns in a release
//! build on an Apple M4 Max (62 ns before spans nested), 153 ns in a debug build. Nothing is allocated once a name has
//! been seen in its place; the first use adds its row. Nothing is formatted, sorted or
//! copied until [`last_frame`] is called, so the cost is the same whether or not anybody
//! reads the numbers. A span inside another is counted in both.
//!
//! The last [`KEPT`] frames (3,600, unless [`set_kept`] says another number) are kept for [`frames`], and only [`end_frame`] adds to them: 16 bytes
//! for each span that ran in a frame and 8 for the frame, so a game with twenty spans held
//! about 330 KiB once 600 frames had passed, and holds about 2 MiB at 3,600. Ending a frame with twenty spans takes about 0.1 microseconds in a release
//! build on an Apple M4 Max, too little to tell from the noise of the spans themselves. A
//! program that never calls [`end_frame`] keeps nothing and pays nothing for it: an
//! exported player is one, and a test holds it to that.
//!
//! The same spans and counters are also cut by step: [`begin_step`] says where a game's
//! step begins and how it is run, and each step is kept by its number (see `steps.rs`):
//! its record, every span and counter, for the last [`RECORDS`] step numbers (a minute),
//! and its row, its time and how it ran, for the last [`ROWS`] (an hour), for
//! [`step_times`], [`step_rows`] and [`slowest_steps`]. A test measures what that costs:
//! marking a step in which twenty spans and four counters were used takes about 0.3
//! microseconds in a release build on an Apple M4 Max, the same whatever is kept (285 ns,
//! the fastest of seven runs at a load of 17; 111 ns before spans nested), and a span
//! itself costs one addition more. A span or counter keeps [`SPAN_BYTES`] (57,600
//! bytes, 16 a step) once it has been used in a kept step; an hour of rows is
//! [`HOUR_BYTES`] (3,456,000 bytes, 16 a step), grown as the run grows; the places of the
//! records are 57,600 bytes more. A game with twenty spans and counters holds about 1.2
//! MiB in its first minute and 4.5 MiB once it has run an hour. A program that never
//! calls [`begin_step`] keeps none of it. The [`WORST`] slowest played steps of a run
//! also keep a copy of their record: a step that ends slower than the fastest of them is
//! copied out as it ends (its spans' names and numbers, a few hundred bytes), which every
//! step of a run's first sixteen and rarely one after does.
//!
//! What timing a script's engine calls costs, measured in release builds on an Apple M4
//! Max at a load of 16 to 20, each against the engine before it: one timed call (`find`)
//! costs about 55 ns more (a test of `frost_script`, `tests/timed.rs`, prints it; through
//! the Luau binding's own stack reading instead of one `lua_getinfo`, 80 ns), most of it
//! the two clock reads. The step of a stress game made to call `tween` 2,000 times a step
//! (`stress/scripted`) took 3 to 5 % longer (×1.029, ×1.049, ×1.052 over three runs);
//! Ballast, which calls a few dozen, 3 %; the other stress games no more than the noise
//! (0.4 % to 1.7 % at the median). A script's `step()` is one span more a step, which a
//! step with nothing in it (`stress/tilemap`) shows as 0.1 µs on 0.8. A program that keeps
//! no spans (an exported player) looks no line up and pays for none of it.
//!
//! Each finished frame also keeps a row (`rows.rs`, [`FrameRow`]): how long its picture
//! stayed on screen ([`presented`]) and the refreshes of the display it missed, what the
//! graphics card took for its work ([`gpu`], filed a few frames late by `frost_gfx`'s
//! timestamps under the frame that submitted it, with each pass's time), the steps it
//! ran and drew, and its `script_work`, `draw_calls` and `triangles`. [`level`] keeps a
//! number that is set, not added, such as the bytes the graphics card holds. And frames
//! much slower than the median are caught as spikes as they end (`spikes.rs`, [`spikes`]),
//! each kept with the frames around it and a [`Verdict`] of why it was slow. Ending a
//! frame costs a row more (no allocation once the ring has grown) and, once a second, the
//! medians made again; see `spikes.rs` for what catching a spike costs.
//!
//! Timings are wall-clock and differ from run to run. They never feed the simulation.

mod rows;
mod samples;
mod spikes;
mod steps;
pub use rows::{
    display_period, frame_number, frame_rows, gpu, gpu_passes, level, levels, period, presented, FrameRow,
    PERIOD_NS,
};
pub use samples::{
    sample_every, sampled, samples, set_sample_every, stretch, SampleFrame, DEPTH as SAMPLE_DEPTH,
    EVERY as SAMPLE_EVERY,
};
pub use spikes::{
    budget, rule, spike_again, spike_news, spike_rule, spikes, Cause, Rule, Spike, SpikeSpan, Verdict, Whose,
    AROUND, SPIKES, WAITS,
};
pub use steps::{
    begin_step, recorded_step, slowest_steps, step_buckets, step_range, step_rows, step_times, step_totals,
    steps_bytes, Bucket, Run, StepRow, StepSpan, StepTimes, Totals, FUNCTION, HOUR_BYTES, RECORDS, ROWS,
    SPAN_BYTES, STEP_SPAN, WORST,
};

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::Instant;

/// One span's numbers for one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpanStat {
    /// The span's name. A span opened with [`span_of`] is named `group detail`.
    pub name: String,
    /// How many times it ran in the frame.
    pub count: u32,
    /// The time of all its runs together, in nanoseconds.
    pub total_ns: u64,
    /// Its longest run, in nanoseconds.
    pub max_ns: u64,
}

/// One counter's total for one frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterStat {
    /// The counter's name.
    pub name: String,
    /// Everything added to it in the frame.
    pub value: u64,
}

/// A finished frame: every span and counter that was used in it, in the order each name
/// was first seen on this thread.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    /// How many frames have ended on this thread, this one included. 0 before the first.
    pub number: u64,
    /// From the end of the frame before to the end of this one, in nanoseconds. The first
    /// frame is measured from the first use of the profiler on this thread.
    pub total_ns: u64,
    /// The spans that ran.
    pub spans: Vec<SpanStat>,
    /// The counters that were added to.
    pub counters: Vec<CounterStat>,
}

/// A span that is being timed. It ends when it is dropped.
#[must_use = "a span measures until it is dropped; bind it with `let _span = ...`"]
pub struct Span {
    row: usize,
    /// None on a thread that measures nothing ([`silence`]).
    started: Option<Instant>,
    /// How many spans were open when this one opened: where the list of open spans goes
    /// back to when it ends, even when a span is dropped before one opened after it.
    depth: usize,
}

impl Drop for Span {
    fn drop(&mut self) {
        if let Some(started) = self.started {
            self.finish(started.elapsed().as_nanos() as u64);
        }
    }
}

impl Span {
    fn finish(&self, nanos: u64) {
        TABLE.with_borrow_mut(|table| {
            table.open.truncate(self.depth);
            table.floor = table.floor.min(self.depth);
            table.spans[self.row].ran(nanos);
        });
    }
}

/// Starts timing a span with a fixed name, such as `"step"`.
pub fn span(name: &'static str) -> Span {
    span_of(name, "")
}

/// Starts timing a span named after something that is only known while running, such as
/// one script: `span_of("script", "demo.luau")` is the span `script demo.luau`. The two
/// parts are compared, not joined, so nothing is allocated after the first use.
pub fn span_of(group: &'static str, detail: &str) -> Span {
    open(group, detail, None)
}

/// Starts timing a span that is somewhere in a script: `span_at("physics.ray", "ball.luau",
/// 11)` is the span `physics.ray` at `ball.luau:11`. Each place is a row of its own, so
/// the calls from one line are added together and those from another are not.
pub fn span_at(group: &'static str, file: &str, line: u32) -> Span {
    open(group, "", Some((file, line)))
}

/// Makes this thread measure nothing from now on, or again: no span is timed, no counter
/// added to and no step kept, so a thread that steps many games at once (`frost sim`'s)
/// spends nothing on a profile no reader could make sense of. A thread measures unless
/// this says otherwise.
pub fn silence(silent: bool) {
    SILENT.set(silent);
}

/// Whether this thread keeps what spans measure for anybody: a step has begun or a frame
/// has ended on it. A program that does neither, such as an exported player, keeps
/// nothing, and need not look up what only a reader would want.
pub fn keeping() -> bool {
    KEEPING.get()
}

/// Opens a span.
fn open(group: &'static str, detail: &str, at: Option<(&str, u32)>) -> Span {
    if SILENT.get() {
        return Span { row: 0, started: None, depth: 0 };
    }
    let (row, depth) = TABLE.with_borrow_mut(|table| {
        let row = row_of(table, group, detail, at);
        table.open.push(row);
        (row, table.open.len() - 1)
    });
    Span { row, started: Some(Instant::now()), depth }
}

/// The span of the work a script's garbage collector does while the script runs, inside
/// whatever span is open when it does: its count is the collector's steps.
pub const COLLECT: &str = "collect";

/// Counts a step of a script's garbage collector that took `ns` nanoseconds as a run of
/// [`COLLECT`] inside the span open now: that one's own time is then without it. Never
/// panics, being called from inside the interpreter: what cannot be counted (the thread
/// ending) is not.
pub fn collected(ns: u64) {
    if SILENT.get() {
        return;
    }
    let _ = TABLE.try_with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else { return };
        let row = row_of(&mut table, COLLECT, "", None);
        table.spans[row].ran(ns);
    });
}

/// The row of a span inside the span open now (since the step began), made the first time
/// it is used there.
fn row_of(table: &mut Table, group: &'static str, detail: &str, at: Option<(&str, u32)>) -> usize {
    let parent = (table.open.len() > table.floor).then(|| table.open[table.open.len() - 1]);
    let siblings = match parent {
        Some(parent) => &table.tree[parent].children,
        None => &table.roots,
    };
    let same = |row: usize| {
        let (numbers, node) = (&table.spans[row], &table.tree[row]);
        let place = node.at.as_ref().map(|(file, line)| (file.as_str(), *line));
        numbers.group == group && numbers.detail == detail && place == at
    };
    let found = siblings.iter().copied().find(|&row| same(row));
    found.unwrap_or_else(|| {
        let row = table.spans.len();
        table.spans.push(Row {
            group,
            detail: detail.to_owned(),
            now: Numbers::default(),
            last: Numbers::default(),
            drawn: Numbers::default(),
            past: VecDeque::new(),
            lap: Numbers::default(),
            mark: Numbers::default(),
            pictured: Numbers::default(),
            kept: None,
        });
        table.tree.push(Node {
            at: at.map(|(file, line)| (file.to_owned(), line)),
            parent,
            children: Vec::new(),
        });
        match parent {
            Some(parent) => table.tree[parent].children.push(row),
            None => table.roots.push(row),
        }
        row
    })
}

/// Whether the counts of work only the tools read are kept ([`work`]): the `work` feature,
/// which the tools' protocol turns on (`frost_remote`'s `protocol`) and a player has not.
pub const WORK: bool = cfg!(any(feature = "work", test));

/// Adds to a counter of work only the tools read (`frost bench --draw`): what [`count`]
/// does where [`WORK`], and nothing at all in a player, whose code has none of it. Work
/// done only to be counted goes in an `if frost_profile::WORK` of its own.
#[inline(always)]
pub fn work(name: &'static str, amount: u64) {
    if WORK {
        count(name, amount);
    }
}

/// Adds to a counter for this frame.
pub fn count(name: &'static str, amount: u64) {
    if SILENT.get() {
        return;
    }
    TABLE.with_borrow_mut(|table| match table.counters.iter_mut().find(|counter| counter.name == name) {
        Some(counter) => (counter.now, counter.lap) = (counter.now + amount, counter.lap + amount),
        None => table.counters.push(Counter {
            name,
            now: amount,
            last: 0,
            drawn: 0,
            lap: amount,
            mark: 0,
            pictured: 0,
            kept: None,
        }),
    });
}

/// Says that a picture begins to be drawn: what is timed and counted from here to [`drew`]
/// is that picture's. A step's record holds the spans and counters of one picture of it,
/// the last drawn, however many times it is drawn (a paused game is drawn again and again).
pub fn begin_picture() {
    TABLE.with_borrow_mut(|table| {
        table.picturing = true;
        for row in &mut table.spans {
            row.mark = row.lap;
        }
        for counter in &mut table.counters {
            counter.mark = counter.lap;
        }
    });
}

/// Says that the frame open now drew a picture of the step numbered `step`: when it ends
/// it is kept as the last frame that drew, until another that draws ends. What was timed
/// and counted since [`begin_picture`] takes the place, in the open step's record, of what
/// the picture drawn of it before took (a picture whose beginning was not said adds to
/// it).
pub fn drew(step: u64) {
    TABLE.with_borrow_mut(|table| {
        table.drawing = Some(step);
        if !std::mem::take(&mut table.picturing) {
            return;
        }
        for row in &mut table.spans {
            let this = Numbers {
                count: row.lap.count.saturating_sub(row.mark.count),
                total_ns: row.lap.total_ns.saturating_sub(row.mark.total_ns),
                max_ns: 0,
            };
            row.lap.count = row.lap.count.saturating_sub(row.pictured.count);
            row.lap.total_ns = row.lap.total_ns.saturating_sub(row.pictured.total_ns);
            (row.pictured, row.mark) = (this, row.lap);
        }
        for counter in &mut table.counters {
            let this = counter.lap.saturating_sub(counter.mark);
            counter.lap = counter.lap.saturating_sub(counter.pictured);
            (counter.pictured, counter.mark) = (this, counter.lap);
        }
    });
}

/// Says that the picture just drawn (since [`begin_picture`], said done by [`drew`]) is drawn
/// again at once, to be read back: it is taken out of the open frame, so the frame counts
/// one picture, the one drawn again, as the step's record does.
pub fn drawing_again() {
    TABLE.with_borrow_mut(|table| {
        for row in &mut table.spans {
            row.now.count = row.now.count.saturating_sub(row.pictured.count);
            row.now.total_ns = row.now.total_ns.saturating_sub(row.pictured.total_ns);
        }
        for counter in &mut table.counters {
            counter.now = counter.now.saturating_sub(counter.pictured);
        }
    });
}

/// Ends the frame: what was measured since the last call becomes the last frame, and
/// measuring starts again from zero.
pub fn end_frame() {
    finish_frame(None);
}

/// Ends the frame as [`end_frame`] does, its length `total_ns` when given instead of the
/// clock's: for tests that need frames of a known length.
fn finish_frame(total_ns: Option<u64>) {
    KEEPING.set(true);
    TABLE.with_borrow_mut(|table| {
        let drawing = table.drawing.take();
        let (frame, oldest) = (table.frames + 1, (table.frames + 1).saturating_sub(table.kept as u64));
        for row in &mut table.spans {
            row.last = std::mem::take(&mut row.now);
            while row.past.front().is_some_and(|(number, _)| *number <= oldest) {
                row.past.pop_front();
            }
            if row.last.count > 0 {
                row.past.push_back((frame, row.last.total_ns));
            }
        }
        for counter in &mut table.counters {
            counter.last = std::mem::take(&mut counter.now);
        }
        let now = Instant::now();
        table.last_total_ns = total_ns.unwrap_or((now - table.frame_started).as_nanos() as u64);
        table.frame_started = now;
        table.frames += 1;
        let total = table.last_total_ns;
        rows::end_row(table, table.frames, total, drawing);
        spikes::frame_ended(table);
        if let Some(step) = drawing {
            for row in &mut table.spans {
                row.drawn = row.last;
            }
            for counter in &mut table.counters {
                counter.drawn = counter.last;
            }
            table.drawn = Some(Drawn { frame: table.frames, step, total_ns: total });
        }
    });
}

/// What was measured on this thread since the last call, or since the last frame ended,
/// and measuring starts again from zero: the spans and counters as [`last_frame`] gives
/// them, and the time since then as the total. No frame is counted and nothing is kept,
/// so a program that only takes holds no history: an exported player in a page takes
/// when the page asks for its timings (`frost.frames`), and never otherwise.
pub fn take() -> Frame {
    TABLE.with_borrow_mut(|table| {
        let now = Instant::now();
        let total_ns = (now - table.frame_started).as_nanos() as u64;
        table.frame_started = now;
        let taken = frame(table, 0, total_ns, |row| &row.now, |counter| counter.now);
        for row in &mut table.spans {
            row.now = Numbers::default();
        }
        for counter in &mut table.counters {
            counter.now = 0;
        }
        taken
    })
}

/// A copy of the last finished frame on this thread. Spans and counters that were not
/// used in that frame are left out, and the rows of one name, in the places it ran, are
/// added together. This is the only call that allocates.
pub fn last_frame() -> Frame {
    TABLE.with_borrow(|table| {
        frame(table, table.frames, table.last_total_ns, |row| &row.last, |counter| counter.last)
    })
}

/// The last frame that [`drew`] a picture, and the step it was of: what [`last_frame`]
/// gave as that frame ended, however many frames have ended since. `None` before one did.
pub fn last_drawn_frame() -> Option<(u64, Frame)> {
    TABLE.with_borrow(|table| {
        let drawn = table.drawn.as_ref()?;
        let frame = frame(table, drawn.frame, drawn.total_ns, |row| &row.drawn, |counter| counter.drawn);
        Some((drawn.step, frame))
    })
}

/// A frame as the table holds it in the numbers `numbers` and `value` pick.
fn frame(
    table: &Table,
    number: u64,
    total_ns: u64,
    numbers: impl Fn(&Row) -> &Numbers,
    value: impl Fn(&Counter) -> u64,
) -> Frame {
    Frame {
        number,
        total_ns,
        spans: table.spans.iter().filter(|row| numbers(row).count > 0).fold(Vec::new(), |mut spans, row| {
            let (name, took) = (row.name(), numbers(row));
            match spans.iter_mut().find(|span: &&mut SpanStat| span.name == name) {
                Some(span) => {
                    span.count += took.count;
                    span.total_ns += took.total_ns;
                    span.max_ns = span.max_ns.max(took.max_ns);
                }
                None => spans.push(SpanStat {
                    name,
                    count: took.count,
                    total_ns: took.total_ns,
                    max_ns: took.max_ns,
                }),
            }
            spans
        }),
        counters: table
            .counters
            .iter()
            .filter(|counter| value(counter) > 0)
            .map(|counter| CounterStat { name: counter.name.to_owned(), value: value(counter) })
            .chain(
                table
                    .rows
                    .levels
                    .iter()
                    .map(|(name, value)| CounterStat { name: (*name).to_owned(), value: *value }),
            )
            .collect(),
    }
}

/// How many finished frames are kept for [`frames`] unless [`set_kept`] says another
/// number (`frost` takes it from `FROST_PROFILE_FRAMES`): 3,600, half a minute at 120 frames a
/// second and a minute at 60. It was 600, five seconds on a 120 Hz screen: too few for a
/// p99 of a minute's run.
pub const KEPT: usize = 3_600;

/// The fewest and the most frames [`set_kept`] keeps: a second at 60, and half an hour
/// at 120 (about 70 MB for a game with twenty spans).
pub const KEPT_RANGE: (usize, usize) = (60, 216_000);

/// Keeps the last `frames` finished frames from now on, on this thread, within
/// [`KEPT_RANGE`]: each costs 16 bytes for each span that ran in it and a row of about
/// 90. Fewer than are kept now lets the oldest go as the next frames end. `frost`
/// started with `FROST_PROFILE_FRAMES=N` sets N on its first thread.
pub fn set_kept(frames: usize) {
    TABLE.with_borrow_mut(|table| table.kept = frames.clamp(KEPT_RANGE.0, KEPT_RANGE.1));
}

/// How many finished frames are kept ([`set_kept`]).
pub fn kept() -> usize {
    TABLE.with_borrow(|table| table.kept)
}

/// What one span, or the whole frame, took over a range of frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spread {
    /// The span's name, as in a [`SpanStat`]; `"frame"` for the whole frame.
    pub name: String,
    /// In how many frames of the range it ran.
    pub frames: u32,
    /// The median of what it took in a frame it ran in. Of an even number of frames, the
    /// higher of the middle two.
    pub median_ns: u64,
    /// The 99th percentile, by the nearest rank: of fewer than a hundred frames, the most.
    pub p99_ns: u64,
    /// The most it took in one frame.
    pub max_ns: u64,
}

/// A range of finished frames, summed up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frames {
    /// The first frame the numbers cover, counting from 1. 0 when they cover none.
    pub from: u64,
    /// The last frame they cover.
    pub to: u64,
    /// The whole frame.
    pub total: Spread,
    /// What the graphics card took for the frames' work, over the frames whose times
    /// arrived: none when no frame of the range has any.
    pub gpu: Option<Spread>,
    /// How long each picture stayed on screen, over the frames that presented one.
    pub present: Option<Spread>,
    /// How many refreshes of the display went by with no new picture.
    pub missed: u32,
    /// Every span that ran in the range, in the order first seen.
    pub spans: Vec<Spread>,
    /// Every pass of the graphics card timed in the range, in the order first seen.
    pub passes: Vec<Spread>,
}

fn spread(name: String, mut taken: Vec<u64>) -> Spread {
    taken.sort_unstable();
    let median_ns = taken.get(taken.len() / 2).copied().unwrap_or(0);
    let p99_ns = taken.get((taken.len() * 99).div_ceil(100).saturating_sub(1)).copied().unwrap_or(0);
    Spread { name, frames: taken.len() as u32, median_ns, p99_ns, max_ns: taken.last().copied().unwrap_or(0) }
}

/// Sums up the finished frames numbered `from` to `to`, both included, counting from 1:
/// for the whole frame and for each span, in how many frames it ran, the median and the
/// most. Only the last [`KEPT`] frames are there; the result says which it covers.
pub fn frames(from: u64, to: u64) -> Frames {
    TABLE.with_borrow(|table| {
        let oldest = table.frames - table.rows.rows.len() as u64 + 1;
        let (from, to) = (from.max(oldest), to.min(table.frames));
        if from > to {
            return Frames {
                from: 0,
                to: 0,
                total: spread("frame".to_owned(), Vec::new()),
                gpu: None,
                present: None,
                missed: 0,
                spans: Vec::new(),
                passes: Vec::new(),
            };
        }
        let within = |number: u64| (from..=to).contains(&number);
        let rows: Vec<&FrameRow> =
            table.rows.rows.iter().skip((from - oldest) as usize).take((to - from + 1) as usize).collect();
        // What each name took in each frame, its rows added together, in first-seen order.
        let mut named: Vec<(String, std::collections::BTreeMap<u64, u64>)> = Vec::new();
        for row in &table.spans {
            let mut taken = row.past.iter().filter(|(number, _)| within(*number)).peekable();
            if taken.peek().is_none() {
                continue;
            }
            let name = row.name();
            let at = match named.iter().position(|(known, _)| *known == name) {
                Some(at) => at,
                None => {
                    named.push((name, std::collections::BTreeMap::new()));
                    named.len() - 1
                }
            };
            for (number, ns) in taken {
                *named[at].1.entry(*number).or_default() += ns;
            }
        }
        let spans = named.into_iter().map(|(name, taken)| spread(name, taken.into_values().collect()));
        let gpu: Vec<u64> = rows.iter().filter_map(|row| row.gpu_ns).collect();
        let present: Vec<u64> = rows.iter().map(|row| row.present_ns).filter(|ns| *ns > 0).collect();
        let mut passes: Vec<(String, Vec<u64>)> = Vec::new();
        for (frame, pass, ns) in &table.rows.gpu_past {
            if !within(*frame) {
                continue;
            }
            let name = &table.rows.passes[*pass as usize];
            match passes.iter_mut().find(|(known, _)| known == name) {
                Some((_, taken)) => taken.push(*ns),
                None => passes.push((name.clone(), vec![*ns])),
            }
        }
        Frames {
            from,
            to,
            total: spread("frame".to_owned(), rows.iter().map(|row| row.total_ns).collect()),
            gpu: (!gpu.is_empty()).then(|| spread("gpu".to_owned(), gpu)),
            present: (!present.is_empty()).then(|| spread("present".to_owned(), present)),
            missed: rows.iter().map(|row| row.missed).sum(),
            spans: spans.collect(),
            passes: passes.into_iter().map(|(name, taken)| spread(name, taken)).collect(),
        }
    })
}

impl Row {
    /// Adds a run of `nanos`.
    fn ran(&mut self, nanos: u64) {
        self.now.count += 1;
        self.now.total_ns += nanos;
        self.now.max_ns = self.now.max_ns.max(nanos);
        // A program that begins no step adds here for as long as it runs.
        self.lap.count = self.lap.count.saturating_add(1);
        self.lap.total_ns += nanos;
    }

    fn name(&self) -> String {
        match self.detail.is_empty() {
            true => self.group.to_owned(),
            false => format!("{} {}", self.group, self.detail),
        }
    }
}

impl Node {
    /// Where in a script it is, as `FILE:LINE`.
    fn at(&self) -> Option<String> {
        self.at.as_ref().map(|(file, line)| format!("{file}:{line}"))
    }
}

#[derive(Clone, Copy, Default)]
struct Numbers {
    count: u32,
    total_ns: u64,
    max_ns: u64,
}

struct Row {
    group: &'static str,
    detail: String,
    now: Numbers,
    last: Numbers,
    /// Its `last` as the last frame that drew a picture ended.
    drawn: Numbers,
    /// What the span took in each kept frame it ran in, as (frame, nanoseconds), oldest
    /// first: at most `KEPT` of them.
    past: VecDeque<(u64, u64)>,
    /// What it took since the last step began, and in each step whose record is kept,
    /// once it has run in one: a place for each record.
    lap: Numbers,
    /// Its `lap` as the picture being drawn began ([`begin_picture`]).
    mark: Numbers,
    /// What the last picture drawn since the step began added to `lap`: taken off again
    /// when another picture of the step is drawn.
    pictured: Numbers,
    kept: Option<Box<[steps::Took]>>,
}

/// Where a row is in the tree of spans, at the same index as the row: apart from its
/// numbers, which the end of every step walks.
struct Node {
    /// Where in a script it is: a file and a line.
    at: Option<(String, u32)>,
    /// The row of the span it runs inside, none at the top of a step.
    parent: Option<usize>,
    /// The rows that run inside it.
    children: Vec<usize>,
}

struct Counter {
    name: &'static str,
    now: u64,
    last: u64,
    /// Its `last` as the last frame that drew a picture ended.
    drawn: u64,
    /// What was added since the last step began, and in each step whose record is kept.
    lap: u64,
    /// Its `lap` as the picture being drawn began ([`begin_picture`]).
    mark: u64,
    /// What the last picture drawn since the step began added to `lap`: taken off again
    /// when another picture of the step is drawn.
    pictured: u64,
    kept: Option<Box<[steps::Took]>>,
}

struct Table {
    spans: Vec<Row>,
    /// Where each row is in the tree, at its index.
    tree: Vec<Node>,
    /// The rows at the top: those that run inside no span.
    roots: Vec<usize>,
    /// The rows of the spans open now, the innermost last, and how many of them were open
    /// when the step began: those are no parents.
    open: Vec<usize>,
    floor: usize,
    counters: Vec<Counter>,
    frames: u64,
    frame_started: Instant,
    last_total_ns: u64,
    /// How many finished frames are kept ([`set_kept`]).
    kept: usize,
    /// Each kept frame's row, oldest first: at most `kept`, ending at `frames`; with the
    /// present times, GPU times and levels (see `rows.rs`).
    rows: rows::Rows,
    /// The GPU time of the frame open now, when it was filed before the frame ended.
    pending_gpu: Option<(u64, u64, bool)>,
    /// The spikes caught (see `spikes.rs`).
    spikes: spikes::Spikes,
    /// The scripts' stacks sampled by count of work, by step (see `samples.rs`).
    samples: samples::Samples,
    /// The steps kept: see `steps.rs`.
    steps: steps::Steps,
    /// The step the frame open now drew a picture of, once it has.
    drawing: Option<u64>,
    /// Whether a picture began ([`begin_picture`]) and has not been drawn yet.
    picturing: bool,
    /// The last frame that drew one, its numbers in each row's and counter's `drawn`.
    drawn: Option<Drawn>,
}

/// Which frame was the last to draw a picture, of which step, and how long it lasted.
struct Drawn {
    frame: u64,
    step: u64,
    total_ns: u64,
}

thread_local! {
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static KEEPING: Cell<bool> = const { Cell::new(false) };
    /// Whether this thread measures nothing: see [`silence`].
    #[allow(clippy::missing_const_for_thread_local)]
    static SILENT: Cell<bool> = const { Cell::new(false) };
    static TABLE: RefCell<Table> = RefCell::new(Table {
        spans: Vec::new(),
        tree: Vec::new(),
        roots: Vec::new(),
        open: Vec::new(),
        floor: 0,
        counters: Vec::new(),
        frames: 0,
        frame_started: Instant::now(),
        last_total_ns: 0,
        kept: KEPT,
        rows: rows::Rows::default(),
        pending_gpu: None,
        spikes: spikes::Spikes::default(),
        samples: samples::Samples::default(),
        steps: steps::Steps::default(),
        drawing: None,
        picturing: false,
        drawn: None,
    });
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod spike_tests;

// Last, so a player without the timings keeps every line above where it was; and a feature
// of its own, so it is compiled only into a program that shows them.
#[cfg(any(feature = "glance", test))]
mod glance;
#[cfg(any(feature = "glance", test))]
pub use glance::{end_frame_unkept, glance, Glance, Spot, GLANCE_MOST};
