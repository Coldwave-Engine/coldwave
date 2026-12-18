//! A tag of an Aseprite file as a clip the engine plays: its frames laid out in the order
//! shown, each listed once per unit of time it lasts, at one rate.
//!
//! The engine shows a frame for whole steps of 1/60 s. Each frame's milliseconds become
//! steps by rounding with the error carried on (so a tag's whole length is kept to within
//! half a step and nothing drifts), a frame under one step is raised to one (and said),
//! and the clip's unit is the greatest common divisor of those steps: a frame of N units is
//! listed N times, at 60 / unit frames a second.

use super::read::{File, Tag};

/// Steps a second, the engine's fixed rate.
pub(crate) const STEPS: u32 = 60;
/// The most names one clip lists.
const NAMES_MOST: usize = 65_536;

/// A tag made into a clip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagClip {
    /// The tag's name.
    pub name: String,
    /// The frames it shows, by number, in the order shown, each once per unit.
    pub frames: Vec<u32>,
    /// Steps of 1/60 s a unit lasts: it plays at 60 / `unit` frames a second.
    pub unit: u32,
    /// Whether it starts again after its last frame; one that does not stays on it.
    pub looped: bool,
}

impl TagClip {
    /// Frames a second.
    pub fn fps(&self) -> f32 {
        STEPS as f32 / self.unit as f32
    }
}

/// The frames a tag shows, in order, before it starts again (`looped`) or ends: forward,
/// reverse, there and back (each end once when it loops), or there and back from the
/// end; played `repeat` times when not for ever (a pass of a ping-pong counted as one).
fn laid_out(tag: &Tag) -> (Vec<u32>, bool) {
    let forward: Vec<u32> = (u32::from(tag.from)..=u32::from(tag.to)).collect();
    let backward: Vec<u32> = forward.iter().rev().copied().collect();
    let (first, second) = match tag.direction {
        1 => (&backward, &backward),
        2 => (&forward, &backward),
        3 => (&backward, &forward),
        _ => (&forward, &forward),
    };
    let pingpong = tag.direction >= 2;
    if tag.repeat == 0 {
        let mut out = first.clone();
        if pingpong && forward.len() > 1 {
            // There and back, the ends once: 0 1 2 1, and again.
            out.extend(&second[1..second.len() - 1]);
        }
        return (out, true);
    }
    let mut out = first.clone();
    for pass in 1..usize::from(tag.repeat) {
        let this = if pass % 2 == 1 { second } else { first };
        // A ping-pong's next pass starts on the frame the last one ended on.
        out.extend(&this[usize::from(pingpong && this.len() > 1)..]);
    }
    (out, false)
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// The clip of `tag`, and a sentence for each frame raised to one step.
pub(crate) fn clip(file: &File, tag: &Tag) -> Result<(TagClip, Vec<String>), String> {
    // Each frame shown is one name at least: refused before a long tag repeated many times
    // is laid out.
    let shown = (usize::from(tag.to - tag.from) + 1) * usize::from(tag.repeat.max(1));
    if shown > NAMES_MOST {
        return Err(format!(
            "its tag \"{}\" shows {shown} frames as a clip, and the cook makes {NAMES_MOST} at most: repeat it fewer times",
            tag.name
        ));
    }
    let (order, looped) = laid_out(tag);
    let mut notes = Vec::new();
    // Steps by rounding with the error carried on: each frame ends at the step nearest
    // where its milliseconds end.
    let (mut ms, mut ended) = (0u64, 0u64);
    let mut steps = Vec::with_capacity(order.len());
    for &frame in &order {
        let duration = file.frames[frame as usize].duration;
        ms += u64::from(duration);
        let end = (ms * u64::from(STEPS) + 500) / 1000;
        let mut these = end.saturating_sub(ended);
        if these == 0 {
            these = 1;
            let note = format!(
                "the tag \"{}\": frame {frame} lasts {duration} ms, under a step of 1/60 s, and shows for one",
                tag.name
            );
            if !notes.contains(&note) {
                notes.push(note);
            }
        }
        ended += these;
        steps.push(these.min(u64::from(u32::MAX)) as u32);
    }
    let unit = steps.iter().fold(0, |a, &b| gcd(a, b)).max(1);
    let total: u64 = steps.iter().map(|&s| u64::from(s / unit)).sum();
    if total as usize > NAMES_MOST {
        return Err(format!(
            "its tag \"{}\" would list {total} frames as a clip, and the cook makes {NAMES_MOST} at most: give its frames durations with a larger common part",
            tag.name
        ));
    }
    let mut frames = Vec::with_capacity(total as usize);
    for (&frame, &these) in order.iter().zip(&steps) {
        frames.extend(std::iter::repeat_n(frame, (these / unit) as usize));
    }
    Ok((TagClip { name: tag.name.clone(), frames, unit, looped }, notes))
}

#[cfg(test)]
mod tests {
    use super::super::read::{Depth, Frame};
    use super::*;

    fn file(durations: &[u16]) -> File {
        File {
            width: 1,
            height: 1,
            depth: Depth::Rgba,
            clear: 0,
            layers: Vec::new(),
            frames: durations.iter().map(|&duration| Frame { duration, cels: Vec::new() }).collect(),
            palette: Vec::new(),
            tags: Vec::new(),
            slices: Vec::new(),
        }
    }

    fn tag(from: u16, to: u16, direction: u8, repeat: u16) -> Tag {
        Tag { name: "t".to_owned(), from, to, direction, repeat }
    }

    #[test]
    fn each_direction_and_repeat_is_laid_out_as_shown() {
        assert_eq!(laid_out(&tag(0, 2, 0, 0)), (vec![0, 1, 2], true));
        assert_eq!(laid_out(&tag(0, 2, 1, 0)), (vec![2, 1, 0], true));
        assert_eq!(laid_out(&tag(0, 2, 2, 0)), (vec![0, 1, 2, 1], true), "there and back, ends once");
        assert_eq!(laid_out(&tag(0, 2, 3, 0)), (vec![2, 1, 0, 1], true));
        assert_eq!(laid_out(&tag(3, 3, 2, 0)), (vec![3], true), "one frame");
        assert_eq!(laid_out(&tag(0, 2, 0, 2)), (vec![0, 1, 2, 0, 1, 2], false));
        assert_eq!(laid_out(&tag(0, 2, 2, 3)), (vec![0, 1, 2, 1, 0, 1, 2], false), "three passes");
        assert_eq!(laid_out(&tag(0, 1, 1, 1)), (vec![1, 0], false));
    }

    #[test]
    fn durations_become_whole_steps_with_the_error_carried() {
        // 100 ms is 6 steps, 200 ms 12, 150 ms 9: a unit of 3 steps, 20 frames a second.
        let (made, notes) = clip(&file(&[100, 200, 150]), &tag(0, 2, 0, 0)).unwrap();
        assert_eq!((made.fps(), made.unit, made.frames), (20.0, 3, vec![0, 0, 1, 1, 1, 1, 2, 2, 2]));
        assert!(notes.is_empty());
        // 70 ms a frame is 4.2 steps: 4, 4, 5, 4, 4 (the error carried), in all 21 = 350 ms.
        let (made, _) = clip(&file(&[70; 5]), &tag(0, 4, 0, 0)).unwrap();
        assert_eq!(made.unit, 1);
        assert_eq!(made.frames.len(), 21, "the whole length kept to the step");
        let counts: Vec<usize> = (0..5).map(|f| made.frames.iter().filter(|&&x| x == f).count()).collect();
        assert_eq!(counts, [4, 4, 5, 4, 4]);
        // A frame under a step shows for one, and is said.
        let (made, notes) = clip(&file(&[5, 100]), &tag(0, 1, 0, 0)).unwrap();
        assert_eq!(made.frames.iter().filter(|&&f| f == 0).count(), 1);
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("frame 0 lasts 5 ms"), "{notes:?}");
    }
}
