//! A change of level is done in a short time, whatever the eye does meanwhile: what a thing shows
//! from one picture to the next, and how far the pictures have come.
//!
//! A thing is whole at one level. Once its size is past the band of a size (`[lods] band`) it goes
//! over to the next level in [`STEPS`] steps, the two through one screen door, and it does not go
//! back before its size is past the band's other side, so a size that wavers changes nothing. Its
//! far cut is a level more ([`GONE`]). A change nobody would see as one is made at once: of a
//! thing the last picture did not show or this one does not, or shows at quite another size (a cut
//! of the camera).
//!
//! A picture read back is a still and follows none (`Renderer::still`): each thing is whole at the
//! level its size alone asks for, and nothing is remembered of it, so it is the same whatever was
//! drawn before. So is what is worked out with no picture drawn (a pick, a matrix).

use std::collections::HashMap;

use frost_core::Entity;

use crate::visibility::{held, planes};

/// How many steps a change takes: one for each of the door's sixteen pixels, about a quarter of a
/// second. The first picture of it shows a sixteenth of the new level, and the sixteenth all of it.
pub(crate) const STEPS: f32 = 16.0;

/// The level of what is past its far cut: it is not drawn.
pub(crate) const GONE: usize = 4;

/// How much nearer than its far cut a thing comes before it is drawn again, as a part of it.
pub(crate) const NEARER: f32 = 0.02;

/// Steps a second.
const RATE: f32 = 60.0;

/// What a thing, or a place of a scatter, shows in the pictures that follow one another: a level, and
/// while it is not whole the one it comes from and how much of the change is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shown {
    level: u8,
    from: u8,
    done: f32,
}

impl Shown {
    /// Of what was in no picture yet.
    pub(crate) const NEW: Self = Self { level: u8::MAX, from: u8::MAX, done: 1.0 };

    /// Goes on by `ran` steps. `asked` are the finest level it may stay at, the one its size alone asks
    /// for and the coarsest it may stay at; `cuts` says whether a change of it now would not be seen
    /// as one, and is asked only while it changes. One change is done before the next begins.
    fn go(&mut self, ran: f32, [finest, own, coarsest]: [usize; 3], cuts: impl FnOnce() -> bool) {
        if self.done < 1.0 {
            self.done += ran / STEPS;
        }
        let level = usize::from(self.level);
        let wanted = if self.done < 1.0 { level } else { level.clamp(finest, coarsest) };
        if *self == Self::NEW || ((self.done < 1.0 || wanted != level) && cuts()) {
            *self = Self { level: own as u8, from: own as u8, done: 1.0 };
        } else if wanted != level {
            *self = Self { level: wanted as u8, from: self.level, done: ran / STEPS };
        }
    }

    /// The finer and the coarser of the levels it shows and the finer's share of its pixels: 1 when it
    /// is whole, and then the two are one.
    fn drawn(&self) -> (usize, usize, f32) {
        let (level, from) = (usize::from(self.level), usize::from(self.from));
        if self.done >= 1.0 {
            (level, level, 1.0)
        } else if level < from {
            (level, from, self.done.max(f32::MIN_POSITIVE))
        } else {
            (from, level, 1.0 - self.done)
        }
    }
}

/// `asked` of what is `away` from the eye, a part of its far cut (0: it has none): [`GONE`] past
/// it, and what is gone comes back a little nearer.
pub(crate) fn cut(asked: [usize; 3], away: f32) -> [usize; 3] {
    let past = |cut: f32, level: usize| if away >= cut { GONE } else { level };
    [past(1.0, asked[0]), past(1.0, asked[1]), past(1.0 - NEARER, asked[2])]
}

/// How far the pictures that follow one another have come, kept from each to the next.
#[derive(Debug, Default)]
pub(crate) struct Pace {
    /// What was said of the next picture: that it is a still, or the last one drawn again.
    still: bool,
    again: bool,
    /// Whether the next frame made is drawn: one made to ask something of it is no picture.
    drawn: bool,
    /// Whether the last picture was a still.
    stood: bool,
    /// The clock of the last picture that was none, and what it was seen through.
    clock: f32,
    clip: Option<[f32; 16]>,
    open: f32,
    /// What each place of each scatter shows, by the thing that has it.
    pub(crate) places: HashMap<Entity, Vec<Shown>>,
}

impl Pace {
    /// The next picture is a still.
    pub(crate) fn still(&mut self) {
        self.still = true;
    }

    /// The next picture is the last one drawn again, as it was.
    pub(crate) fn again(&mut self) {
        self.again = true;
    }

    /// The next frame made is drawn.
    pub(crate) fn draws(&mut self) {
        self.drawn = true;
    }

    /// Goes on to the frame seen through `clip` at `clock` seconds: by the clock's steps, and by a step a
    /// picture while the clock stands, so a game that is held finishes what it began.
    pub(crate) fn turn(&mut self, clip: [f32; 16], clock: f32) -> Turn {
        let still = Turn { ran: None, open: 0.0, clips: [clip; 2] };
        if !std::mem::take(&mut self.drawn) {
            return still;
        }
        let again = std::mem::take(&mut self.again);
        if !again {
            self.stood = std::mem::take(&mut self.still);
        }
        if self.stood {
            return still;
        }
        let last = self.clip.replace(clip).unwrap_or(clip);
        let ran = match (again, clock - self.clock) {
            (true, _) => 0.0,
            (_, gone) if gone > 0.0 => (gone * RATE).min(STEPS),
            _ => 1.0,
        };
        self.clock = clock;
        self.open = (self.open + if last == clip { -ran } else { ran } / STEPS).clamp(0.0, 1.0);
        Turn { ran: Some(ran), open: self.open, clips: [clip, last] }
    }
}

/// One frame of them.
#[derive(Debug)]
pub(crate) struct Turn {
    /// The steps gone by since the picture before; None: it follows none.
    pub(crate) ran: Option<f32>,
    /// How much of the band a scatter's place and its far picture are both drawn in, chosen by its size
    /// alone on the device (`scatter/far.rs`): all of it (1) while the eye moves, none of it (0) in a
    /// still and once it has rested for [`STEPS`] steps.
    pub(crate) open: f32,
    /// What this picture and the one before are seen through.
    pub(crate) clips: [[f32; 16]; 2],
}

impl Turn {
    /// What a thing that showed `shown` in the picture before shows in this one, asked for `asked`
    /// ([`Shown::go`]): the finer and the coarser of its levels, and the finer's share of its pixels.
    pub(crate) fn shown(
        &self,
        shown: &mut Shown,
        asked: [usize; 3],
        cuts: impl FnOnce() -> bool,
    ) -> (usize, usize, f32) {
        let Some(ran) = self.ran else { return (asked[1], asked[1], 1.0) };
        shown.go(ran, asked, cuts);
        shown.drawn()
    }

    /// Whether a change of what is in the ball `round` would not be seen as one: this picture or the
    /// one before does not show it, or shows it at a size the width of the band away (`sizes`, this
    /// picture's and the one before's).
    pub(crate) fn cuts(&self, round: ([f32; 3], f32), [size, was]: [f32; 2], band: f32) -> bool {
        let wide = (1.0 + band) / (1.0 - band);
        let shows = |clip| held(&planes(clip), round.0, round.1);
        size > was * wide || size * wide < was || !self.clips.iter().all(shows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `shown` shows in each of `pictures`, a step apart, whose sizes ask for `asked`.
    fn over(shown: &mut Shown, asked: [usize; 3], pictures: usize) -> Vec<(usize, usize, f32)> {
        let step = || {
            shown.go(1.0, asked, || false);
            shown.drawn()
        };
        std::iter::repeat_with(step).take(pictures).collect()
    }

    /// A change takes sixteen steps, a sixteenth of the pixels more in each, and is then done: a size
    /// that stays, or wavers inside the band, begins none, and one that turns back is waited for.
    #[test]
    fn a_change_is_done_in_sixteen_steps_and_a_size_that_wavers_begins_none() {
        let mut shown = Shown::NEW;
        assert_eq!(over(&mut shown, [0, 1, 1], 2), [(1, 1, 1.0); 2], "new: whole at its size's own");
        assert_eq!(over(&mut shown, [0, 0, 1], 2), [(1, 1, 1.0); 2], "in the band, on its other side");
        for (at, drawn) in over(&mut shown, [0, 0, 0], 20).into_iter().enumerate() {
            let share = (at + 1) as f32 / STEPS;
            assert_eq!(drawn, if share < 1.0 { (0, 1, share) } else { (0, 0, 1.0) }, "picture {at}");
        }
        // Coarser, and back at once: the one is done first, then the other, and then nothing.
        assert_eq!(over(&mut shown, [2, 2, 2], 2), [(0, 2, 15.0 / 16.0), (0, 2, 14.0 / 16.0)]);
        let back = over(&mut shown, [0, 0, 0], 32);
        assert_eq!((back[0], back[12]), ((0, 2, 13.0 / 16.0), (0, 2, 1.0 / 16.0)));
        assert_eq!((back[13], back[28], back[29]), ((0, 2, 1.0 / 16.0), (0, 0, 1.0), (0, 0, 1.0)));
    }

    /// A cut makes a change at once, one under way too, at the level the size alone asks for; what
    /// changes nothing is not even asked whether it cuts.
    #[test]
    fn a_cut_makes_a_change_at_once() {
        let mut shown = Shown { level: 2, from: 2, done: 1.0 };
        shown.go(1.0, [0, 1, 2], || panic!("nothing changes"));
        shown.go(1.0, [0, 0, 1], || true);
        assert_eq!(shown.drawn(), (0, 0, 1.0));
        shown.go(1.0, [1, 1, 1], || false);
        assert_eq!(shown.drawn(), (0, 1, 15.0 / 16.0));
        shown.go(1.0, [0, 1, 1], || true);
        assert_eq!(shown.drawn(), (1, 1, 1.0));
    }

    /// Past its far cut a thing is gone, and it comes back only a little nearer.
    #[test]
    fn what_is_past_its_far_cut_comes_back_a_little_nearer() {
        assert_eq!(cut([0, 1, 2], 0.9), [0, 1, 2]);
        assert_eq!(cut([0, 1, 2], 0.99), [0, 1, GONE], "drawn or gone, it stays so");
        assert_eq!(cut([0, 1, 2], 1.0), [GONE; 3]);
    }

    /// What the eye at `z` sees, looking along -z.
    fn seen(z: f64) -> [f32; 16] {
        let eye = frost_core::Place { at: [0.0, 0.0, z], ..frost_core::Place::ORIGIN };
        frost_core::Mat4::seen(&eye, frost_core::Mat4::lens(90.0, 1.0, 0.1, 0.0)).0
    }

    /// Time goes on by the clock, by a step a picture while it stands, and not at all in a still, in a
    /// picture drawn again or in a frame that is none; a still is not remembered.
    #[test]
    fn time_goes_on_in_the_pictures_that_follow_one_another_alone() {
        let mut pace = Pace::default();
        let mut picture = |clock: f32, z: f64, say: fn(&mut Pace)| {
            say(&mut pace);
            // A question asked between the two takes nothing of what was said.
            assert_eq!(pace.turn(seen(7.0), 11.0).ran, None);
            pace.draws();
            let turn = pace.turn(seen(z), clock);
            (turn.ran.map(f32::round), (turn.open * STEPS).round())
        };
        let follows = |_: &mut Pace| {};
        assert_eq!(picture(0.0, 0.0, follows), (Some(1.0), 0.0));
        assert_eq!(picture(2.0 / 60.0, 1.0, follows), (Some(2.0), 2.0), "two steps, and the eye moved");
        assert_eq!(picture(2.0 / 60.0, 1.0, Pace::again), (Some(0.0), 2.0), "the same picture");
        assert_eq!(picture(9.0, 5.0, Pace::still), (None, 0.0));
        assert_eq!(picture(9.0, 5.0, Pace::again), (None, 0.0), "a still again");
        assert_eq!(picture(2.0 / 60.0, 1.0, follows), (Some(1.0), 1.0), "the clock stands, the eye rests");
        assert_eq!(picture(9.0, 2.0, follows), (Some(16.0), 16.0), "at most a change");
        assert_eq!(picture(1.0, 2.0, follows), (Some(1.0), 15.0), "put back to an earlier step");
    }

    /// What a picture does not show, or shows at quite another size than the last, is cut.
    #[test]
    fn what_was_not_seen_or_was_another_size_is_cut() {
        let turn = |clips: [f64; 2]| Turn { ran: Some(1.0), open: 0.0, clips: clips.map(seen) };
        let ball = ([0.0, 0.0, -10.0], 1.0);
        assert!(!turn([0.0, 0.1]).cuts(ball, [0.31, 0.30], 0.1));
        assert!(turn([0.0, 0.1]).cuts(ball, [0.31, 0.20], 0.1), "another size");
        assert!(turn([0.0, 0.1]).cuts(ball, [0.301, 0.30], 0.0), "with no band, any other");
        assert!(turn([0.0, -20.0]).cuts(ball, [0.31, 0.30], 0.1), "behind the last picture's eye");
        assert!(turn([-20.0, 0.0]).cuts(ball, [0.31, 0.30], 0.1), "behind this one's");
    }
}
