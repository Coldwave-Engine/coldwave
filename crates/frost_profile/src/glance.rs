//! What the last finished frames took, at a glance: the few numbers a game's timings
//! show over a shipped game (`[window] timings`), read from the same rows and spans
//! [`crate::frames`] sums up, with nothing allocated, so a player can ask every frame.

use crate::{STEP_SPAN, TABLE};

/// The most frames a glance looks at: four seconds at 60 frames a second.
pub const GLANCE_MOST: usize = 240;

/// One number over the frames a glance looked at: the latest, the median and the most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// The latest frame's, in nanoseconds.
    pub last: u64,
    /// The median, the higher of the middle two of an even number.
    pub median: u64,
    /// The most.
    pub most: u64,
}

/// The last finished frames, as [`glance`] sees them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Glance {
    /// How many frames it looked at: as many as were asked for and are kept.
    pub frames: u32,
    /// From one picture reaching the screen to the next, over the frames that presented
    /// one ([`crate::FrameRow::present_ns`]); none when none did.
    pub present: Option<Spot>,
    /// What a frame's steps took (the span [`STEP_SPAN`], its runs in a frame added), over
    /// the frames that ran one; none when none did.
    pub step: Option<Spot>,
    /// How many steps the latest frame ran.
    pub steps: u32,
    /// The latest frame's draw calls ([`crate::FrameRow::draw_calls`]).
    pub draw_calls: u64,
}

/// Ends the frame as [`crate::end_frame`] does, keeping its row and its spans' totals, but
/// without making this thread one that keeps what spans measure ([`crate::keeping`]): no
/// script's engine call is timed by its line and the graphics card's timestamps are not
/// begun for it, so what a frame costs is what it cost before. What a player that shows
/// its timings calls after each picture.
pub fn end_frame_unkept() {
    let keeping = crate::KEEPING.get();
    crate::end_frame();
    crate::KEEPING.set(keeping);
}

/// The last `frames` finished frames, at most [`GLANCE_MOST`] and those kept
/// ([`crate::set_kept`]), at a glance. Nothing is allocated.
pub fn glance(frames: usize) -> Glance {
    TABLE.with_borrow(|table| {
        let rows = &table.rows.rows;
        let looked = frames.min(GLANCE_MOST).min(rows.len());
        let Some(latest) = rows.back() else { return Glance::default() };
        let first = latest.number + 1 - looked as u64;
        let recent = rows.iter().skip(rows.len() - looked);
        let mut taken = [0u64; GLANCE_MOST];
        let present = spot(&mut taken, recent.map(|row| row.present_ns).filter(|ns| *ns > 0));
        // The step's own row: the span opened at the top, inside no other.
        let step = table.spans.iter().zip(&table.tree).find(|(row, node)| {
            row.group == STEP_SPAN && row.detail.is_empty() && node.parent.is_none() && node.at.is_none()
        });
        let (step, steps) = match step {
            Some((row, _)) => (
                spot(&mut taken, row.past.iter().filter(|(number, _)| *number >= first).map(|(_, ns)| *ns)),
                row.last.count,
            ),
            None => (None, 0),
        };
        Glance { frames: looked as u32, present, step, steps, draw_calls: latest.draw_calls }
    })
}

/// The latest, the median and the most of `numbers`, oldest first, kept in `taken`.
fn spot(taken: &mut [u64; GLANCE_MOST], numbers: impl Iterator<Item = u64>) -> Option<Spot> {
    let mut count = 0;
    for ns in numbers.take(GLANCE_MOST) {
        taken[count] = ns;
        count += 1;
    }
    let taken = &mut taken[..count];
    let last = *taken.last()?;
    taken.sort_unstable();
    Some(Spot { last, median: taken[count / 2], most: taken[count - 1] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glance_is_the_rows_and_the_step_span_of_the_frames_it_looks_at() {
        assert_eq!(glance(60), Glance::default(), "no frame yet");
        crate::set_kept(120);
        for frame in 1..=10u64 {
            for _ in 0..(frame % 3) {
                let _step = crate::span(STEP_SPAN);
                std::thread::sleep(std::time::Duration::from_micros(50));
            }
            crate::count("draw_calls", frame);
            crate::end_frame_unkept();
        }
        assert!(!crate::keeping(), "a frame ended so keeps no script's lines");
        let seen = glance(4);
        assert_eq!((seen.frames, seen.steps, seen.draw_calls), (4, 1, 10));
        // Frames 7 to 10 stepped 1, 2, 0 and 1 times: the step's times of those that did.
        let step = seen.step.expect("stepped");
        assert!(step.most >= 100_000 && step.median <= step.most && step.last >= 50_000, "{step:?}");
        assert_eq!(seen.present, None, "nothing was presented");
        assert_eq!(glance(1000).frames, 10, "no more than are kept");
    }

    #[test]
    fn a_glance_says_what_the_profilers_own_sums_say_of_the_same_frames() {
        crate::set_kept(120);
        for frame in 1..=40u64 {
            {
                let _step = crate::span(STEP_SPAN);
                std::thread::sleep(std::time::Duration::from_micros(20 + frame % 7 * 30));
            }
            crate::presented();
            crate::count("draw_calls", 3 + frame % 4);
            crate::end_frame_unkept();
        }
        let seen = glance(30);
        let last = crate::frame_number() - 1;
        let summed = crate::frames(last - 29, last);
        let step = summed.spans.iter().find(|span| span.name == STEP_SPAN).unwrap();
        let (glanced, present) = (seen.step.unwrap(), summed.present.unwrap());
        assert_eq!((glanced.median, glanced.most), (step.median_ns, step.max_ns));
        assert_eq!(
            (seen.present.unwrap().median, seen.present.unwrap().most),
            (present.median_ns, present.max_ns)
        );
        let row = crate::frame_rows(last, last)[0];
        assert_eq!((seen.present.unwrap().last, seen.draw_calls), (row.present_ns, row.draw_calls));
        assert!(!crate::keeping(), "ending frames so keeps no script's lines and begins no timestamps");
    }
}
