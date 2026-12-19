//! `--measure`: the player plays the project's recorded input in real time, as a person's
//! input would come, and says what its frames took, on the device it runs on. The same
//! numbers `frost bench --draw` gives on a desktop, from an iPhone, an Android phone, a
//! simulator or an exported desktop game, where no `frost` runs.
//!
//! Every 600 steps (ten seconds of the game) it prints a line for the frames since the last
//! one, and when the recording ends one for the whole of it, its work by stage (each span's
//! median, 99th percentile and worst: `  stage scripts 0.81 ms median, 1.20 p99, 3.02
//! worst`), the slowest frames with why they were slow (`frost_profile`'s spikes), the
//! world's checksum, and it ends:
//!
//! ```text
//! frost_player: measured steps 1 to 600: 601 frames, 598 pictures, 0 refreshes missed
//!   picture to picture 16.7 ms median, 17.1 p99, 33.4 worst
//!   work 3.1 ms median, 4.4 p99, 12.0 worst (the frame less its waits for the display and the graphics card)
//!   graphics card 0.9 ms median, 1.3 p99
//!   draw calls 41 median, 63 most; most work: render.frame 1.6 ms, step 1.2 ms, scripts 0.8 ms
//!   graphics memory: pictures 68.3 MB, buffers 1.2 MB, targets 9.6 MB
//! ```
//!
//! A frame is what the player's loop does between two ends of it: the steps due, the
//! picture, and the wait for the display (`gpu.acquire`, `gpu.present`) or the graphics
//! card (`gpu.wait`). *Work* is the frame less those waits: what the processor did for it,
//! which says how near the game is to missing a refresh when the display paces it. The
//! graphics card's own time is there only where the device has timestamps (not WebGL2, not
//! the iOS simulator).
//!
//! Measuring keeps `frost_profile`'s history, which an exported game otherwise never keeps:
//! the frames, and each step's spans, 57.6 KB for every span and every script line a step
//! times (`frost_profile::SPAN_BYTES`). A game's memory grows by that while measured, tens
//! of MB as its scripts reach new lines, and stops when they have all been reached (a 2D
//! game's floor: about 50 MB in its first minute in the iPhone simulator; the same minute
//! played by `frost run`, which keeps none, grows it by 5 MB). Read a game's own memory
//! without `--measure`. Nothing is kept or printed without it.

use frost_profile::{FrameRow, Spread};

/// Steps between two lines: ten seconds of the game.
pub(crate) const EVERY: u64 = 600;
/// The slowest frames said at the end.
const SPIKES: usize = 5;
/// The spans that wait rather than work, which a line leaves out of "most work".
const WAITS: [&str; 3] = frost_profile::WAITS;

/// What a measured run has said so far.
pub(crate) struct Measure {
    /// The step the next line is due at.
    due: u64,
    /// The first frame the next line covers.
    from: u64,
    /// The first frame of the run: the whole run's line covers it on.
    first: Option<u64>,
    /// The whole run has been said: a frame the loop runs before it ends says nothing more.
    said: bool,
    /// Its checksum has been said.
    ended: bool,
}

impl Measure {
    pub(crate) fn new() -> Self {
        // Frames kept: an hour at 60 a second is more than a recording a person plays.
        frost_profile::set_kept(frost_profile::KEPT_RANGE.1);
        Self { due: EVERY, from: 1, first: None, said: false, ended: false }
    }

    /// Ends a frame of the loop, at `step`, and returns the lines due: a line every
    /// [`EVERY`] steps, and the whole run's lines when `step` reaches `end`, after which
    /// `done` is true.
    pub(crate) fn frame(&mut self, step: u64, end: u64) -> (Vec<String>, bool) {
        if self.said {
            return (Vec::new(), true);
        }
        frost_profile::end_frame();
        let frame = frost_profile::frame_number() - 1;
        let first = *self.first.get_or_insert(frame);
        let mut lines = Vec::new();
        while step >= self.due && self.due <= end {
            lines.extend(report(
                &format!("steps {} to {}", self.due + 1 - EVERY, self.due),
                self.from,
                frame,
            ));
            self.from = frame + 1;
            self.due += EVERY;
        }
        if step < end {
            return (lines, false);
        }
        lines.extend(report(&format!("the whole recording, steps 1 to {step}"), first, frame));
        lines.extend(stages(first, frame));
        lines.extend(spikes());
        self.said = true;
        (lines, true)
    }
}

impl Measure {
    /// Ends a frame of `session`'s measured run and prints the lines due, and at the
    /// recording's end the world's checksum after them: true when the game is to end.
    pub(crate) fn said(&mut self, session: &frost_remote::Session) -> bool {
        let step = session.steps();
        let end = session.replay().map_or_else(|| session.recorded_steps(), |replay| replay.steps);
        let (lines, done) = self.frame(step, end.max(1));
        use std::io::Write as _;
        let (name, mut out) = (super::NAME, std::io::stdout());
        for line in lines {
            let _ = writeln!(out, "{name}: {line}");
        }
        if done && !self.ended {
            self.ended = true;
            let _ = writeln!(out, "{name}: measured to step {step} checksum {:016x}", session.checksum());
        }
        done
    }
}

/// The lines for frames `from` to `to`.
fn report(what: &str, from: u64, to: u64) -> Vec<String> {
    let rows = frost_profile::frame_rows(from, to);
    if rows.is_empty() {
        return vec![format!("measured {what}: no frame")];
    }
    let pictures: Vec<&FrameRow> = rows.iter().filter(|row| row.drew.is_some()).collect();
    let missed: u32 = rows.iter().map(|row| row.missed).sum();
    let mut lines = vec![format!(
        "measured {what}: {} frames, {} pictures, {missed} refreshes missed",
        rows.len(),
        pictures.len()
    )];
    let shown: Vec<u64> = rows.iter().map(|row| row.present_ns).filter(|&ns| ns > 0).collect();
    if let Some(line) = spread_line("picture to picture", shown) {
        lines.push(line);
    }
    let work: Vec<u64> = rows.iter().map(|row| row.total_ns.saturating_sub(row.waited_ns)).collect();
    if let Some(line) = spread_line("work", work) {
        lines.push(format!("{line} (the frame less its waits for the display and the graphics card)"));
    }
    let gpu: Vec<u64> = rows.iter().filter_map(|row| row.gpu_ns).collect();
    match spread_line("graphics card", gpu) {
        Some(line) => lines.push(line),
        None => lines.push("  graphics card: not timed on this device".to_owned()),
    }
    let mut draws: Vec<u64> = pictures.iter().map(|row| row.draw_calls).collect();
    draws.sort_unstable();
    let summed = frost_profile::frames(from, to);
    let spans = working(&summed, rows.len(), 2);
    let most =
        spans.iter().take(4).map(|span| format!("{} {}", span.name, ms(span.median_ns))).collect::<Vec<_>>();
    lines.push(format!(
        "  draw calls {} median, {} most; most work (medians): {}",
        nth(&draws, 50),
        draws.last().copied().unwrap_or(0),
        if most.is_empty() { "none timed".to_owned() } else { most.join(", ") }
    ));
    let levels = frost_profile::levels();
    let level = |name: &str| levels.iter().find(|(known, _)| *known == name).map(|(_, bytes)| *bytes);
    if let (Some(pictures), Some(buffers), Some(targets)) =
        (level("gpu.texture_bytes"), level("gpu.buffer_bytes"), level("gpu.target_bytes"))
    {
        lines.push(format!(
            "  graphics memory: pictures {}, buffers {}, targets {}",
            mb(pictures),
            mb(buffers),
            mb(targets)
        ));
    }
    lines
}

/// The spans of a frame's work over `frames` frames, the slowest at the median first: each
/// that ran in a `share`th of the frames or more (not a load's one-off, `library`), neither
/// a wait nor a script's line.
fn working(summed: &frost_profile::Frames, frames: usize, share: usize) -> Vec<&Spread> {
    let mut spans: Vec<&Spread> = summed
        .spans
        .iter()
        .filter(|span| !WAITS.contains(&span.name.as_str()) && !span.name.contains(' '))
        .filter(|span| span.frames as usize * share >= frames)
        .collect();
    spans.sort_by_key(|span| std::cmp::Reverse(span.median_ns));
    spans
}

/// The whole run's work by stage, frames `from` to `to`: each span of [`working`] with its
/// median, 99th percentile and most over the frames it ran in, the numbers `frost profile
/// summary` gives of a frame, one line a stage for a program on the computer to read back
/// from the phone's log (`scripts/phone-bench`).
fn stages(from: u64, to: u64) -> Vec<String> {
    let summed = frost_profile::frames(from, to);
    let frames = (summed.to + 1).saturating_sub(summed.from) as usize;
    // A tenth: a display faster than the game's steps (120 pictures a second, a simulator's
    // hundreds) runs `step` and its stages in fewer than half the frames.
    let spans = working(&summed, frames, 10);
    if spans.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["  by stage, over the frames each ran in:".to_owned()];
    lines.extend(
        spans
            .iter()
            .map(|span| said(&format!("stage {}", span.name), span.median_ns, span.p99_ns, span.max_ns)),
    );
    lines
}

/// The slowest frames of the run, with why, the most severe first.
fn spikes() -> Vec<String> {
    let mut spikes = frost_profile::spikes();
    spikes.sort_by(|a, b| b.severity().total_cmp(&a.severity()));
    if spikes.is_empty() {
        return vec!["  no frame took twice the median and more than one and a half refreshes".to_owned()];
    }
    let mut lines = vec![format!(
        "  the slowest frames ({} kept, the {} worst said):",
        spikes.len(),
        SPIKES.min(spikes.len())
    )];
    for spike in spikes.iter().take(SPIKES) {
        let verdict = spike.verdict();
        let step = spike.row.steps.map_or(String::new(), |(_, last)| format!(" at step {last}"));
        let mut line = format!(
            "  frame {}{step}: {}, {:.1} times the median {} ({})",
            spike.frame,
            ms(spike.row.total_ns),
            spike.severity(),
            ms(spike.median_ns),
            verdict.cause.name()
        );
        if let Some(span) = &verdict.span {
            let at = span.at.as_deref().map_or(String::new(), |at| format!(" at {at}"));
            line += &format!("; {} took {} (median {}){at}", span.name, ms(span.ns), ms(span.median_ns));
        }
        if let Some(waited) = &verdict.waited {
            line += &format!("; waited in {} {}", waited.name, ms(waited.ns));
        }
        for (name, now, median) in &verdict.grew {
            line += &format!("; {name} {now} (median {median})");
        }
        lines.push(line);
    }
    lines
}

/// `  NAME M ms median, P p99, W worst`, or none for no numbers.
fn spread_line(name: &str, mut taken: Vec<u64>) -> Option<String> {
    if taken.is_empty() {
        return None;
    }
    taken.sort_unstable();
    Some(said(name, nth(&taken, 50), nth(&taken, 99), *taken.last().expect("not empty")))
}

/// `  NAME M ms median, P p99, W worst`.
fn said(name: &str, median: u64, p99: u64, worst: u64) -> String {
    format!(
        "  {name} {} median, {} p99, {} worst",
        ms(median),
        ms(p99).trim_end_matches(" ms"),
        ms(worst).trim_end_matches(" ms")
    )
}

/// The `percent`th percentile of sorted numbers, as the nearest rank.
fn nth(sorted: &[u64], percent: usize) -> u64 {
    match sorted.len() {
        0 => 0,
        n => sorted[((n * percent).div_ceil(100)).clamp(1, n) - 1],
    }
}

fn ms(ns: u64) -> String {
    format!("{:.2} ms", ns as f64 / 1e6)
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_percentile_is_the_nearest_rank() {
        let numbers: Vec<u64> = (1..=200).collect();
        assert_eq!((nth(&numbers, 50), nth(&numbers, 99), nth(&numbers, 100)), (100, 198, 200));
        assert_eq!((nth(&[7], 50), nth(&[7], 99), nth(&[], 99)), (7, 7, 0));
    }

    #[test]
    fn a_measured_run_says_a_line_every_600_steps_and_the_whole_at_its_end() {
        let mut measure = Measure::new();
        let mut said = Vec::new();
        let mut step = 0;
        let done = loop {
            step += 7;
            let (lines, done) = measure.frame(step.min(1300), 1300);
            said.extend(lines.into_iter().filter(|line| line.starts_with("measured")));
            if done || step > 2000 {
                break done;
            }
        };
        assert!(done);
        // A frame the loop runs after the end says nothing more.
        assert_eq!(measure.frame(1300, 1300), (Vec::new(), true));
        let heads: Vec<&str> = said.iter().map(|line| line.split(':').next().unwrap()).collect();
        assert_eq!(
            heads,
            [
                "measured steps 1 to 600",
                "measured steps 601 to 1200",
                "measured the whole recording, steps 1 to 1300"
            ]
        );
    }
}
