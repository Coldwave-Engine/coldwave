//! Spikes: frames much slower than the frames around them, caught as they end and kept
//! with what is needed to say why.
//!
//! Once a second (every [`EVERY`] frames) the medians of the last 600 frames are made again:
//! the frame's time, the graphics card's, and the counters of work. A frame is a spike
//! when it took longer than its budget and [`Rule::ratio`] times the median, when the
//! graphics card took longer than both for its work, or when the display skipped a
//! refresh for it. The budget is [`Rule::budget_ns`], or one and a half refreshes of the
//! display when that is none.
//!
//! A spike keeps the rows of the [`AROUND`] frames before and after it, the spans that
//! ran in it with each one's median over the kept frames (where in the tree, and where in
//! a script), and, once the graphics card's times arrive, each pass's with its median.
//! Spikes [`MERGE`] frames apart or closer are one spike, of the worst of them, unless more
//! work was counted in one and not in the other, up to
//! [`LONGEST`] frames long. The [`SPIKES`] most severe are kept, those with more work
//! counted before any other.
//!
//! What this costs: making the medians sorts five lists of at most 600 numbers once a
//! second; a frame that is no spike is compared with two numbers. Catching a spike
//! allocates (its rows and spans, a few kilobytes) and sorts the kept times of each span
//! that took a tenth of a millisecond or more in it: rare by its definition.

use crate::rows::FrameRow;
use crate::{Table, TABLE};

/// How many frames apart the medians are made again.
pub const EVERY: u64 = 60;
/// The medians are of the last this many frames however many are kept
/// (`crate::set_kept`): ten seconds at 60 frames a second, so making them costs the same.
const MEDIAN_OVER: usize = 600;
/// How many frames before and after a spike it keeps the rows of.
pub const AROUND: u64 = 30;
/// Spikes this many frames apart or closer are kept as one.
pub const MERGE: u64 = 5;
/// The most frames one spike spans, from its first to its last: a longer run of slow
/// frames is another spike.
pub const LONGEST: u64 = 300;
/// How many spikes are kept: the most severe.
pub const SPIKES: usize = 32;
/// A span shorter than this in a spike is not kept with it, unless it is among the
/// [`SPANS`] longest.
const SHORT_NS: u64 = 100_000;
/// How many spans a spike keeps at least, the longest, whatever their length.
const SPANS: usize = 32;

/// When a frame is a spike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    /// How many times the median a frame (or its graphics card's time) must take. 2 when
    /// nobody says another.
    pub ratio: f64,
    /// What a frame must take more than, in nanoseconds: none for one and a half
    /// refreshes of the display (25 ms at 60 Hz). 0 leaves the ratio alone to decide.
    pub budget_ns: Option<u64>,
}

impl Default for Rule {
    fn default() -> Self {
        Self { ratio: 2.0, budget_ns: None }
    }
}

/// Why a spike was slow, as far as the numbers tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The game did more: its scripts' work, its draw calls or its triangles grew.
    GameWork,
    /// The graphics card took longer, more than the processor did.
    Gpu,
    /// Something that does not run every frame took the time (a reload, a load).
    OneOff,
    /// The view ring took the time: a picture's levels decided, put on the device or
    /// swapped in (a span of its own, not a script's `stream.` call).
    Loading,
    /// A span took longer with no more work counted: the machine was slower at it.
    Cpu,
    /// Processor and graphics card were within budget, but the display skipped a refresh.
    Present,
    /// Nothing measured grew: another program, the system or a wait outside the spans.
    Outside,
}

impl Cause {
    /// Its name in the protocol.
    pub fn name(self) -> &'static str {
        match self {
            Self::GameWork => "game_work",
            Self::Gpu => "gpu",
            Self::OneOff => "one_off",
            Self::Loading => "loading",
            Self::Cpu => "cpu",
            Self::Present => "present",
            Self::Outside => "outside",
        }
    }
}

/// Whose time a spike was, in a word: what to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The game's work: its scripts, what the engine did for it, its picture, its loads.
    Game,
    /// The scripts' garbage collector, for what they allocated.
    Collector,
    /// The machine's: another program or the system had the processor, the graphics card
    /// or the display.
    Machine,
}

impl Whose {
    /// Its name in the protocol.
    pub fn name(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Collector => "collector",
            Self::Machine => "machine",
        }
    }
}

/// One span as a spike keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpikeSpan {
    /// Its name, as in a [`crate::SpanStat`].
    pub name: String,
    /// Where in a script, as `FILE:LINE`, when it is there.
    pub at: Option<String>,
    /// How many spans it runs inside.
    pub depth: u32,
    /// What it took in the spike's frame.
    pub ns: u64,
    /// The median of what it took in the kept frames it ran in: 0 when the spike's frame
    /// is the only one.
    pub median_ns: u64,
    /// In how many of the kept frames it ran.
    pub frames: u32,
}

/// A spike, as it is kept.
#[derive(Clone, Debug, PartialEq)]
pub struct Spike {
    /// The worst frame of it.
    pub frame: u64,
    /// Its first slow frame.
    pub from: u64,
    /// Its last slow frame.
    pub until: u64,
    /// The worst frame's row.
    pub row: FrameRow,
    /// The median frame when it was caught.
    pub median_ns: u64,
    /// The graphics card's median then: none without timestamps.
    pub gpu_median_ns: Option<u64>,
    /// The medians of `script_work`, `draw_calls` and `triangles` then.
    pub work_medians: [u64; 3],
    /// The budget it was held to.
    pub budget_ns: u64,
    /// The ratio to the median it was held to.
    pub ratio: f64,
    /// The spans of the worst frame: those of a tenth of a millisecond or more, and at
    /// least the 32 longest; the longest first.
    pub spans: Vec<SpikeSpan>,
    /// The graphics card's passes in the worst frame, as (name, nanoseconds, median),
    /// once their times have arrived.
    pub passes: Vec<(String, u64, u64)>,
    /// The rows from [`AROUND`] frames before its first to as many after its last (the
    /// after part filled in as those frames end).
    pub around: Vec<FrameRow>,
    /// Its steps played again ([`spike_again`]): the least they took, and the least a frame
    /// next to them took beside them.
    pub again: Option<(u64, u64)>,
}

/// What a spike's numbers say: its cause, and what grew.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    /// Why it was slow.
    pub cause: Cause,
    /// The span that grew most, the deepest of those that grew nearly as much: where the
    /// time went.
    pub span: Option<SpikeSpan>,
    /// The pass that grew most, as (name, nanoseconds, median).
    pub pass: Option<(String, u64, u64)>,
    /// The counters of work that grew by half or more, as (name, value, median).
    pub grew: Vec<(&'static str, u64, u64)>,
    /// The wait that grew most (for the graphics card, or for the display), when one
    /// grew: a wait is no work of the processor's, so it is never `span`, and a frame
    /// whose time went waiting while the card's own time did not grow was held up outside
    /// the game (the card busy with another program's work, the system).
    pub waited: Option<SpikeSpan>,
}

/// The spans that wait rather than work: for the graphics card to finish, for the next
/// picture to draw into, for the picture to be shown.
pub const WAITS: [&str; 3] = ["gpu.wait", "gpu.acquire", "gpu.present"];

/// The view ring's spans, by name: a script's `stream.loaded` and `stream.hold` ask the grid
/// of cells and are the game's work.
const RING: [&str; 4] = ["stream.want", "stream.turn", "stream.upload", "stream.swap"];

/// What does not run every frame, by the start of its name.
const ONE_OFF: [&str; 6] = ["reload", "cook", "load", "stream", "pipeline", "scene"];

impl Spike {
    /// What the scripts' collector took in its frame, and what it takes in a median one.
    pub fn collected(&self) -> (u64, u64) {
        let collects = self.spans.iter().filter(|span| span.name == crate::COLLECT);
        collects.fold((0, 0), |(ns, median), span| (ns + span.ns, median + span.median_ns))
    }

    /// Whose time it was; none when its numbers cannot tell the game's from the machine's:
    /// a time that grew with no work counted, or far more than the work did. Then its steps
    /// are to be played again: work comes back, and the machine's doing does not.
    pub fn whose(&self) -> Option<Whose> {
        let (ns, median) = self.collected();
        let grown = self.row.total_ns.saturating_sub(self.median_ns);
        if ns > median && (ns - median) * 2 >= grown {
            return Some(Whose::Collector);
        }
        if let Some((again, beside)) = self.again {
            // Slow again, and by a tenth at least of what it was: a frame of a fraction of a
            // millisecond is twice its neighbours for nothing.
            let came_back = again.saturating_sub(beside) * 10 >= grown;
            let slow = again as f64 > self.ratio * beside as f64 && came_back;
            return Some(if slow { Whose::Game } else { Whose::Machine });
        }
        let verdict = self.verdict();
        match verdict.cause {
            Cause::Loading | Cause::OneOff => Some(Whose::Game),
            Cause::Present | Cause::Outside => Some(Whose::Machine),
            Cause::GameWork => {
                let times = |(_, now, median): &(_, u64, u64)| *now as f64 / (*median).max(1) as f64;
                let grew = verdict.grew.iter().map(times).fold(0.0, f64::max);
                (self.severity() <= 2.0 * grew).then_some(Whose::Game)
            }
            Cause::Gpu | Cause::Cpu => None,
        }
    }

    /// Whether more work was counted in it than in a median frame, by half or more.
    pub fn worked(&self) -> bool {
        !self.verdict().grew.is_empty()
    }

    /// Whether playing its steps again can say whose it was: not what the collector or a
    /// load took, which does not come back with the step.
    pub fn repeats(&self) -> bool {
        let verdict = self.verdict();
        let once = match verdict.cause {
            Cause::Loading => true,
            Cause::OneOff => verdict.span.is_none_or(|span| span.at.is_none()),
            _ => false,
        };
        self.row.steps.is_some() && !once && self.whose() != Some(Whose::Collector)
    }

    /// How many times its median the worst of its frame's time and its graphics card's was.
    pub fn severity(&self) -> f64 {
        let times = |ns: u64, median: u64| if median == 0 { 0.0 } else { ns as f64 / median as f64 };
        let gpu = match (self.row.gpu_ns, self.gpu_median_ns) {
            (Some(ns), Some(median)) => times(ns, median),
            _ => 0.0,
        };
        times(self.row.total_ns, self.median_ns).max(gpu)
    }

    /// Why it was slow, as far as its numbers tell.
    pub fn verdict(&self) -> Verdict {
        let names = ["script_work", "draw_calls", "triangles"];
        let now = [self.row.script_work, self.row.draw_calls, self.row.triangles];
        let grew: Vec<(&'static str, u64, u64)> = (0..3)
            .filter(|&at| now[at] * 2 > self.work_medians[at] * 3 && now[at] > 0)
            .map(|at| (names[at], now[at], self.work_medians[at]))
            .collect();
        let excess = |ns: u64, median: u64| ns.saturating_sub(median);
        let waits = |span: &&SpikeSpan| WAITS.contains(&span.name.as_str());
        let waited = self.spans.iter().filter(waits).max_by_key(|span| excess(span.ns, span.median_ns));
        let waited = waited.filter(|span| span.ns > span.median_ns).cloned();
        let working = || self.spans.iter().filter(|span| !waits(span));
        let most = working().map(|span| excess(span.ns, span.median_ns)).max().unwrap_or(0);
        // The deepest of the spans that grew at least half as much as the one that grew
        // most: a stage grows with what grew inside it, and the inside names the cause.
        let span = working()
            .filter(|span| most > 0 && excess(span.ns, span.median_ns) * 2 >= most)
            .max_by_key(|span| (span.depth, excess(span.ns, span.median_ns)))
            .cloned();
        let pass = self.passes.iter().max_by_key(|(_, ns, median)| excess(*ns, *median)).cloned();
        let cpu_excess = excess(self.row.total_ns, self.median_ns);
        let gpu_excess = match (self.row.gpu_ns, self.gpu_median_ns) {
            (Some(ns), Some(median)) if ns as f64 > self.ratio * median as f64 => excess(ns, median),
            _ => 0,
        };
        let one_off = span
            .as_ref()
            .is_some_and(|span| span.frames <= 1 || ONE_OFF.iter().any(|start| span.name.starts_with(start)));
        // A span is the cause only of what it took: at least half of what the frame grew.
        let took_it =
            span.as_ref().is_some_and(|span| excess(span.ns, span.median_ns) * 2 >= cpu_excess.max(1));
        // A frame that kept to its budget, its card's work too, and still missed a
        // refresh was held up after it was done: whatever else grew did not cost the
        // refresh.
        let in_budget =
            self.row.total_ns <= self.budget_ns && self.row.gpu_ns.is_none_or(|ns| ns <= self.budget_ns);
        // The card is the cause when its own time grew by at least half of what the frame
        // grew: a frame that waits for the card (off-screen, or the window's next picture)
        // grows with it.
        let cause = if gpu_excess > 0 && gpu_excess * 2 >= cpu_excess {
            Cause::Gpu
        } else if self.row.missed > 0 && in_budget {
            Cause::Present
        } else if took_it && span.as_ref().is_some_and(|span| RING.contains(&span.name.as_str())) {
            Cause::Loading
        } else if !grew.is_empty() {
            Cause::GameWork
        } else if took_it && one_off {
            Cause::OneOff
        } else if took_it {
            Cause::Cpu
        } else {
            Cause::Outside
        };
        Verdict { cause, span, pass, grew, waited }
    }
}

/// The medians the rule compares with, made again every [`EVERY`] frames.
#[derive(Clone, Copy, Debug, Default)]
struct Medians {
    total: u64,
    gpu: Option<u64>,
    work: [u64; 3],
}

/// What is kept of spikes.
#[derive(Default)]
pub(crate) struct Spikes {
    rule: Rule,
    medians: Option<Medians>,
    list: Vec<Spike>,
    /// How many times a spike was caught, grown or given its graphics card's times: what
    /// a reader waiting for news compares.
    news: u64,
}

fn median(mut numbers: Vec<u64>) -> Option<u64> {
    numbers.sort_unstable();
    numbers.get(numbers.len() / 2).copied()
}

impl Spikes {
    fn budget(&self, period_ns: u64) -> u64 {
        self.rule.budget_ns.unwrap_or(period_ns * 3 / 2)
    }
}

/// Called as each frame ends, its row in place.
pub(crate) fn frame_ended(table: &mut Table) {
    let Some(row) = table.rows.rows.back().copied() else { return };
    if row.number.is_multiple_of(EVERY) && table.rows.rows.len() as u64 >= EVERY {
        let all = &table.rows.rows;
        let rows = all.range(all.len().saturating_sub(MEDIAN_OVER)..);
        let gpu: Vec<u64> = rows.clone().filter_map(|row| row.gpu_ns).collect();
        table.spikes.medians = Some(Medians {
            total: median(rows.clone().map(|row| row.total_ns).collect()).unwrap_or(0),
            gpu: if gpu.len() as u64 >= EVERY / 2 { median(gpu) } else { None },
            work: [
                median(rows.clone().map(|row| row.script_work).collect()).unwrap_or(0),
                median(rows.clone().map(|row| row.draw_calls).collect()).unwrap_or(0),
                median(rows.map(|row| row.triangles).collect()).unwrap_or(0),
            ],
        });
    }
    for spike in &mut table.spikes.list {
        if spike.until + AROUND >= row.number
            && spike.around.last().is_some_and(|last| last.number < row.number)
        {
            spike.around.push(row);
        }
    }
    let Some(medians) = table.spikes.medians else { return };
    let budget = table.spikes.budget(table.rows.period_ns);
    let slow = row.total_ns > budget && row.total_ns as f64 > table.spikes.rule.ratio * medians.total as f64;
    if slow || row.missed > 0 {
        catch(table, row.number, medians);
    }
}

/// Called when the graphics card's times for frame `frame` have been filed in its row.
pub(crate) fn gpu_arrived(table: &mut Table, frame: u64) {
    let Some(row) = table.rows.row(frame).copied() else { return };
    let caught = table.spikes.list.iter().any(|spike| spike.frame == frame);
    if let (Some(medians), Some(gpu), false) = (table.spikes.medians, row.gpu_ns, caught) {
        let budget = table.spikes.budget(table.rows.period_ns);
        if let Some(gpu_median) = medians.gpu {
            if gpu > budget && gpu as f64 > table.spikes.rule.ratio * gpu_median as f64 {
                catch(table, frame, medians);
            }
        }
    }
    // Sorting every pass's kept times is for a spike alone, not for every frame.
    let spiked = table.spikes.list.iter().any(|spike| spike.frame == frame);
    let passes = if spiked { pass_medians(table, frame) } else { Vec::new() };
    let mut news = false;
    for spike in &mut table.spikes.list {
        if let Some(kept) = spike.around.iter_mut().find(|kept| kept.number == frame) {
            kept.gpu_ns = row.gpu_ns;
        }
        if spike.frame == frame {
            spike.row.gpu_ns = row.gpu_ns;
            spike.passes = passes.clone();
            news = true;
        }
    }
    table.spikes.news += u64::from(news);
}

/// Each GPU pass of frame `frame`, with the median of what it took in the kept frames.
fn pass_medians(table: &Table, frame: u64) -> Vec<(String, u64, u64)> {
    let rows = &table.rows;
    rows.passes_of(frame)
        .into_iter()
        .map(|(name, ns)| {
            let pass = rows.passes.iter().position(|known| *known == name);
            let all =
                rows.gpu_past.iter().filter(|(_, at, _)| Some(*at as usize) == pass).map(|(_, _, ns)| *ns);
            let median = median(all.collect()).unwrap_or(0);
            (name, ns, median)
        })
        .collect()
}

/// Keeps frame `frame` as a spike, or as the worst of the spike just before it.
fn catch(table: &mut Table, frame: u64, medians: Medians) {
    let Some(row) = table.rows.row(frame).copied() else { return };
    let budget = table.spikes.budget(table.rows.period_ns);
    let spike = Spike {
        frame,
        from: frame,
        until: frame,
        row,
        median_ns: medians.total,
        gpu_median_ns: medians.gpu,
        work_medians: medians.work,
        budget_ns: budget,
        ratio: table.spikes.rule.ratio,
        spans: spans_of(table, frame),
        passes: if row.gpu_ns.is_some() { pass_medians(table, frame) } else { Vec::new() },
        around: table
            .rows
            .rows
            .iter()
            .filter(|kept| kept.number + AROUND >= frame && kept.number <= frame + AROUND)
            .copied()
            .collect(),
        again: None,
    };
    table.spikes.news += 1;
    let list = &mut table.spikes.list;
    let near = list
        .iter_mut()
        .filter(|kept| frame <= kept.until + MERGE && frame >= kept.from && frame - kept.from < LONGEST)
        // The machine's stall beside a frame that did more is not that frame's spike.
        .filter(|kept| kept.worked() == spike.worked())
        .max_by_key(|kept| kept.until);
    if let Some(kept) = near {
        kept.until = kept.until.max(frame);
        if spike.severity() > kept.severity() {
            let (from, until, around) = (kept.from, kept.until, std::mem::take(&mut kept.around));
            *kept = Spike { from, until, around, ..spike };
        }
        return;
    }
    if list.len() == SPIKES {
        // A busy machine makes any frame slow, and no frame's work grow: one whose did stays.
        let less = |a: &Spike, b: &Spike| {
            a.worked().cmp(&b.worked()).then_with(|| a.severity().total_cmp(&b.severity()))
        };
        match (0..list.len()).min_by(|&a, &b| less(&list[a], &list[b])) {
            Some(least) if less(&list[least], &spike).is_lt() => {
                list.remove(least);
            }
            _ => return,
        }
    }
    list.push(spike);
}

/// The spans of frame `frame`, with their medians, the longest first.
fn spans_of(table: &Table, frame: u64) -> Vec<SpikeSpan> {
    let mut spans: Vec<SpikeSpan> = Vec::new();
    for (at, row) in table.spans.iter().enumerate() {
        let Some(&(_, ns)) = row.past.iter().find(|(number, _)| *number == frame) else { continue };
        let mut depth = 0;
        let mut parent = table.tree[at].parent;
        while let Some(up) = parent {
            depth += 1;
            parent = table.tree[up].parent;
        }
        spans.push(SpikeSpan {
            name: row.name(),
            at: table.tree[at].at(),
            depth,
            ns,
            median_ns: 0,
            frames: row.past.len() as u32,
        });
    }
    spans.sort_by_key(|span| std::cmp::Reverse(span.ns));
    let keep = spans.iter().take_while(|span| span.ns >= SHORT_NS).count().max(SPANS.min(spans.len()));
    spans.truncate(keep);
    // The medians, only of the spans kept: the costly part of catching a spike.
    for span in &mut spans {
        let row = table.spans.iter().zip(&table.tree).find(|(row, node)| {
            row.name() == span.name && node.at() == span.at && row.past.iter().any(|(n, _)| *n == frame)
        });
        // One that ran in this frame alone has no ordinary time: all of it is growth.
        if let Some((row, _)) = row.filter(|_| span.frames > 1) {
            span.median_ns = median(row.past.iter().map(|(_, ns)| *ns).collect()).unwrap_or(0);
        }
    }
    spans
}

/// Says when a frame is a spike from now on. Spikes kept already stay as they are.
pub fn spike_rule(rule: Rule) {
    TABLE.with_borrow_mut(|table| table.spikes.rule = rule);
}

/// When a frame is a spike, as [`spike_rule`] last said.
pub fn rule() -> Rule {
    TABLE.with_borrow(|table| table.spikes.rule)
}

/// The spikes kept, the most severe first. Once any was played again ([`spike_again`]) those
/// that were not slow then, the machine's, come after the game's, and after them those
/// whose it is not known.
pub fn spikes() -> Vec<Spike> {
    TABLE.with_borrow(|table| {
        let mut list = table.spikes.list.clone();
        let played = list.iter().any(|spike| spike.again.is_some());
        let after = |spike: &Spike| match spike.whose() {
            _ if !played => 0,
            Some(Whose::Machine) => 1,
            None => 2,
            _ => 0,
        };
        list.sort_by(|a, b| after(a).cmp(&after(b)).then_with(|| b.severity().total_cmp(&a.severity())));
        list
    })
}

/// Says what the steps of the spike at `frame` took played again, `least_ns`, and the frames
/// next to them, `beside_ns`: what [`Spike::whose`] then goes by.
pub fn spike_again(frame: u64, least_ns: u64, beside_ns: u64) {
    TABLE.with_borrow_mut(|table| {
        if let Some(spike) = table.spikes.list.iter_mut().find(|spike| spike.frame == frame) {
            spike.again = Some((least_ns, beside_ns));
        }
    });
}

/// A number that grows each time a spike is caught, grows or gets its graphics card's
/// times: a reader who saw one number and sees another knows there is news.
pub fn spike_news() -> u64 {
    TABLE.with_borrow(|table| table.spikes.news)
}

/// The budget a frame is held to now, in nanoseconds: the rule's, or one and a half
/// refreshes of the display.
pub fn budget() -> u64 {
    TABLE.with_borrow(|table| table.spikes.budget(table.rows.period_ns))
}
