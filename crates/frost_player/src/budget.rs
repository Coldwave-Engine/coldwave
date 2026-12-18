//! The pixels a window draws a 3D scene with: what a window of many pixels (a large screen
//! at two pixels a point is twelve million, maximised or full screen, or a browser's page)
//! costs the graphics card at the window's own size, kept within a sixtieth of a second.
//!
//! A window starts at [`MOST`]: one with more draws its scene smaller and brings it to the
//! window, as `[render] scale` does, with the interface and text over it at the window's
//! own pixels (`Session::set_scene_pixels`). While the frames come less often than 60 a
//! second (or the game's cap, when that is fewer) and the processor's own work is not what
//! holds them, it draws with fewer, a step at a time, down to [`LEAST`]; once they keep
//! that pace it tries a step more, and a step that missed waits longer each time before it
//! is tried again, so the picture does not swell and shrink. A step is from one of the
//! scales a scene is drawn at to the next (`frost_remote::SCENE_SCALES`: 1, 0.75 and 0.5
//! each way, even ratios of the window's pixels), so each step changes the picture and none
//! is below what the renderer draws. A window of [`LEAST`] or fewer pixels is always drawn
//! whole. Only the picture follows: the game reads the scale it asked, and no step of the
//! world changes. A phone, whose screen is within the most, has no budget.
//!
//! A game that names tiers to adapt through (`[tiers] adapt = ["medium", "low"]`, the
//! `adapt` feature) has the same ladder go on past its last step of pixels, on a phone and a
//! small window from its first: each tier in the order written is one more step down, taken
//! by the same reading of the frames, and on the way up the tiers are left before any pixel
//! comes back, with the same wait and the same probe. Only a live game's frames step it
//! (`Player::adapting`): never a recording, a held step, a page that drives the clock or a
//! picture taken. A tier the game asks for itself ends it (`Session::adapt_tiers`).

use std::time::{Duration, Instant};

use frost_remote::SCENE_SCALES;

/// A window's most pixels for a scene: 2560 by 1440. On a phone none.
pub(crate) const MOST: u64 = if frost_platform::PHONE { 0 } else { 2560 * 1440 };

/// The fewest it goes down to: 1280 by 720.
const LEAST: u64 = 1280 * 720;

/// How many shown frames each judgement reads; and right after a step up, so that one that
/// misses is taken back within a few frames.
const FRAMES: usize = 30;
const PROBE: usize = 8;

/// The pictures a second it keeps to, or the game's cap when that is fewer: a display's
/// refresh can be read from a page only from frames that keep up with it, and a guess from
/// the quick frame after a late one lowered the pixels of a game that kept 60.
const RATE: u16 = 60;

/// How many frames after a change are not read: those the card had before it, and the
/// one that makes the targets again.
const SETTLE: usize = 4;

/// The pixel budget and what it reads of the frames.
pub(crate) struct Budget {
    /// The most, [`MOST`]: 0 for no budget.
    most: u64,
    /// The pixels now: the most to [`LEAST`], or 0 with no budget.
    pixels: u64,
    /// When the last shown frame came.
    last: Option<Instant>,
    /// The milliseconds from one shown frame to the next, and each one's own work.
    gaps: Vec<(f32, f32)>,
    /// Frames still to pass unread after a change ([`SETTLE`]).
    settle: usize,
    /// When the pixels last changed, and whether up; and how long after a change a step
    /// up waits, longer each time one missed.
    hold: Option<Instant>,
    raised: bool,
    wait: Duration,
    /// The step up was just taken: the next judgement reads [`PROBE`] frames.
    probing: bool,
    /// The tiers past the pixels, best first (`[tiers] adapt`), as `Display::tier` counts
    /// them: empty when the game does not ask, or no longer.
    #[cfg(feature = "adapt")]
    tiers: Vec<u8>,
    /// How many of them are stepped down through: 0 for none (the game as it asks).
    #[cfg(feature = "adapt")]
    rung: usize,
    /// The tier moved in the last frame taken, and the judgement that moved it: the median
    /// gap between frames, the gap due and the median of the processor's own work, in ms.
    #[cfg(feature = "adapt")]
    moved: Option<Why>,
}

/// Why the tier moved: the median milliseconds between frames over the frames read, the
/// milliseconds due, and the median of the processor's own work in them.
#[cfg(feature = "adapt")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Why {
    pub(crate) gap: f32,
    pub(crate) due: f32,
    pub(crate) work: f32,
}

impl Budget {
    pub(crate) fn new(most: u64) -> Self {
        Self {
            most,
            pixels: most,
            last: None,
            gaps: Vec::new(),
            settle: 0,
            hold: None,
            raised: false,
            wait: Duration::from_secs(4),
            probing: false,
            #[cfg(feature = "adapt")]
            tiers: Vec::new(),
            #[cfg(feature = "adapt")]
            rung: 0,
            #[cfg(feature = "adapt")]
            moved: None,
        }
    }

    /// The pixels a scene may be drawn with now: 0 for all of them.
    pub(crate) fn pixels(&self) -> u64 {
        self.pixels
    }

    /// Takes a frame that was shown at `now`, whose own work took `work`, in a window of
    /// `window` pixels, under a cap of `fps` pictures a second (0: none). `steady` is false
    /// while the frames are not the game's own pace (held, driven by the page, away): then
    /// nothing is read. True when the pixels changed.
    pub(crate) fn shown(
        &mut self,
        now: Instant,
        work: Duration,
        window: u64,
        fps: u16,
        steady: bool,
    ) -> bool {
        let was = self.pixels;
        self.judge(now, work, window, fps, steady);
        self.pixels != was
    }

    fn judge(&mut self, now: Instant, work: Duration, window: u64, fps: u16, steady: bool) {
        let last = self.last.replace(now);
        let Some(gap) = last.map(|last| now.duration_since(last).as_secs_f32() * 1000.0) else { return };
        // A window hidden or a frame held up by a load says nothing of the card.
        #[cfg(not(feature = "adapt"))]
        if self.pixels == 0 || !steady || window <= LEAST || gap > 250.0 {
            self.gaps.clear();
            return;
        }
        // With tiers to step through, a window with no pixel steps still judges; frames
        // that are not the game's own pace are drawn as it asks.
        #[cfg(feature = "adapt")]
        {
            if !steady && self.rung != 0 {
                self.rung = 0;
                self.moved = Some(Why { gap, due: 0.0, work: 0.0 });
            }
            let idle = (self.pixels == 0 || window <= LEAST) && self.tiers.is_empty();
            if idle || !steady || gap > 250.0 {
                self.gaps.clear();
                return;
            }
        }
        if self.settle > 0 {
            self.settle -= 1;
            return;
        }
        self.gaps.push((gap, work.as_secs_f32() * 1000.0));
        let count = if self.probing { PROBE } else { FRAMES };
        if self.gaps.len() < count {
            return;
        }
        self.probing = false;
        let mut gaps: Vec<f32> = self.gaps.iter().map(|(gap, _)| *gap).collect();
        let mut works: Vec<f32> = self.gaps.iter().map(|(_, work)| *work).collect();
        self.gaps.clear();
        gaps.sort_by(f32::total_cmp);
        works.sort_by(f32::total_cmp);
        let (gap, work) = (gaps[count / 2], works[count / 2]);
        let due = 1000.0 / f32::from(if fps > 0 { fps.min(RATE) } else { RATE });
        let scale = frost_remote::scene_scale(window, self.pixels);
        let pixels = |scale: f32| (window as f64 * f64::from(scale).powi(2)).ceil() as u64;
        let fewer = SCENE_SCALES.iter().copied().find(|s| *s < scale).filter(|s| pixels(*s) >= LEAST);
        let more = SCENE_SCALES.iter().rev().copied().find(|s| *s > scale);
        let more =
            more.map(|s| pixels(s).min(self.most)).filter(|p| frost_remote::scene_scale(window, *p) > scale);
        // The tiers past the pixels: down once no fewer pixels are left, up before any more.
        #[cfg(feature = "adapt")]
        {
            let budgeted = self.pixels != 0 && window > LEAST;
            if self.tiered(now, Why { gap, due, work }, budgeted && fewer.is_some()) || !budgeted {
                return;
            }
        }
        if let (true, Some(fewer)) = (gap > due * 1.25 && work < gap * 0.5, fewer) {
            // Late, and not for the processor: the card has more than a frame's work.
            self.pixels = pixels(fewer);
            if self.raised && self.hold.is_some_and(|hold| now < hold + self.wait) {
                // A step up that missed: the next waits twice as long.
                self.wait = (self.wait * 2).min(Duration::from_secs(64));
            }
            (self.hold, self.raised, self.settle) = (Some(now), false, SETTLE);
        } else if let (true, Some(more)) =
            (gap <= due * 1.1 && self.hold.is_none_or(|hold| now >= hold + self.wait), more)
        {
            self.pixels = more;
            (self.hold, self.raised, self.probing, self.settle) = (Some(now), true, true, SETTLE);
        }
    }
}

#[cfg(feature = "adapt")]
impl Budget {
    /// Steps through `tiers` too, best first, past the pixels: the game asks with
    /// `[tiers] adapt` and plays live.
    pub(crate) fn adapt(&mut self, tiers: &[u8]) {
        self.tiers = tiers.to_vec();
    }

    /// The tier to draw in now: 0 for the game as it asks.
    pub(crate) fn tier(&self) -> u8 {
        self.rung.checked_sub(1).map_or(0, |at| self.tiers[at])
    }

    /// The game chose a tier itself: nothing adapts from now on.
    pub(crate) fn stop(&mut self) {
        (self.tiers, self.rung) = (Vec::new(), 0);
    }

    /// Whether the last frame taken moved the tier, and why.
    pub(crate) fn moved(&mut self) -> Option<Why> {
        self.moved.take()
    }

    /// One judgement of the tiers: a step down when the frames are late for the card and
    /// no fewer pixels are left (`fewer` false), a step up when they are on time and the
    /// wait since the last change is over, as the pixels' own steps. True when it stepped.
    fn tiered(&mut self, now: Instant, why: Why, fewer: bool) -> bool {
        if self.tiers.is_empty() {
            return false;
        }
        let late = why.gap > why.due * 1.25 && why.work < why.gap * 0.5;
        if late && !fewer && self.rung < self.tiers.len() {
            if self.raised && self.hold.is_some_and(|hold| now < hold + self.wait) {
                self.wait = (self.wait * 2).min(Duration::from_secs(64));
            }
            self.rung += 1;
            (self.hold, self.raised, self.settle, self.moved) = (Some(now), false, SETTLE, Some(why));
            return true;
        }
        let waited = self.hold.is_none_or(|hold| now >= hold + self.wait);
        if why.gap <= why.due * 1.1 && waited && self.rung > 0 {
            self.rung -= 1;
            (self.hold, self.raised, self.probing, self.settle) = (Some(now), true, true, SETTLE);
            self.moved = Some(why);
            return true;
        }
        false
    }
}

#[cfg(test)]
#[cfg(feature = "adapt")]
mod adapt_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A window of 2560 by 1440 pixels: its scene drawn whole, at 0.75 or at 0.5 each way.
    const WINDOW: u64 = 2560 * 1440;

    /// `count` frames `gap` ms apart, each `work` ms of work, from `at`.
    fn frames(budget: &mut Budget, at: &mut Instant, count: usize, gap: f32, work: f32) {
        for _ in 0..count {
            *at += Duration::from_secs_f32(gap / 1000.0);
            budget.shown(*at, Duration::from_secs_f32(work / 1000.0), WINDOW, 0, true);
        }
    }

    fn page() -> Budget {
        Budget::new(2560 * 1440)
    }

    #[test]
    fn late_frames_the_card_holds_up_draw_fewer_pixels_down_to_the_least() {
        let (mut budget, mut at) = (page(), Instant::now());
        frames(&mut budget, &mut at, 31, 16.7, 2.0);
        assert_eq!(budget.pixels(), 2560 * 1440, "on time: as many as the most");
        frames(&mut budget, &mut at, 30, 33.4, 2.0);
        assert_eq!(frost_remote::scene_scale(WINDOW, budget.pixels()), 0.75, "a step is to the next scale");
        frames(&mut budget, &mut at, 300, 33.4, 2.0);
        assert_eq!((budget.pixels(), frost_remote::scene_scale(WINDOW, budget.pixels())), (LEAST, 0.5));
    }

    #[test]
    fn a_window_its_most_draws_at_the_least_scale_takes_no_step() {
        // 4800 by 2600 (a large screen at two pixels a point) within the most: 0.5 already.
        let (mut budget, mut at) = (page(), Instant::now());
        for _ in 0..300 {
            at += Duration::from_secs_f32(0.0334);
            budget.shown(at, Duration::from_millis(2), 4800 * 2600, 0, true);
        }
        assert_eq!(budget.pixels(), 2560 * 1440, "nothing fewer would change the picture");
        assert_eq!(frost_remote::scene_scale(4800 * 2600, budget.pixels()), 0.5);
    }

    #[test]
    fn late_frames_the_processor_holds_up_keep_the_pixels() {
        let (mut budget, mut at) = (page(), Instant::now());
        frames(&mut budget, &mut at, 31, 16.7, 2.0);
        frames(&mut budget, &mut at, 300, 33.4, 30.0);
        assert_eq!(budget.pixels(), 2560 * 1440);
    }

    #[test]
    fn a_step_up_that_misses_waits_longer_each_time() {
        let (mut budget, mut at) = (page(), Instant::now());
        frames(&mut budget, &mut at, 31, 16.7, 2.0);
        frames(&mut budget, &mut at, 30, 33.4, 2.0);
        let fewer = budget.pixels();
        // On time again: a step up after the wait, which misses, and is taken back within
        // a few frames.
        let mut waited = 0;
        while budget.pixels() == fewer {
            frames(&mut budget, &mut at, 1, 16.7, 2.0);
            waited += 1;
        }
        assert!(waited >= 240, "a step up waits four seconds");
        frames(&mut budget, &mut at, SETTLE + PROBE, 33.4, 2.0);
        assert_eq!(budget.pixels(), fewer);
        assert_eq!(budget.wait, Duration::from_secs(8));
    }

    #[test]
    fn a_small_window_or_no_budget_is_never_touched() {
        let mut budget = page();
        let mut at = Instant::now();
        for _ in 0..300 {
            at += Duration::from_millis(50);
            budget.shown(at, Duration::from_millis(1), 1100 * 700, 0, true);
        }
        assert_eq!(budget.pixels(), 2560 * 1440);
        let mut none = Budget::new(0);
        frames(&mut none, &mut at, 300, 50.0, 1.0);
        assert_eq!(none.pixels(), 0);
    }
}
