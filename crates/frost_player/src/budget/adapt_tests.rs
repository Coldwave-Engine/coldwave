//! The ladder with a game's tiers past the pixels (`[tiers] adapt`), as a pure function of
//! a series of frame times: each test hands the budget the moments frames were shown and
//! the processor's work in each, and reads the pixels and the tier it comes to.

use super::*;

/// A large desktop window (2560 by 1440: whole, 0.75 and 0.5 each way) and a phone's
/// (no budget), each with two tiers to step through: 2, then 1 (by name, "medium" then "low"
/// written best first as `adapt = ["medium", "low"]` of tiers `low` and `medium`).
const LARGE: u64 = 2560 * 1440;
const PHONE: u64 = 1170 * 2532;
const TIERS: [u8; 2] = [2, 1];

struct Run {
    budget: Budget,
    at: Instant,
    window: u64,
    moves: Vec<u8>,
}

impl Run {
    fn new(most: u64, window: u64) -> Self {
        let mut budget = Budget::new(most);
        budget.adapt(&TIERS);
        Self { budget, at: Instant::now(), window, moves: Vec::new() }
    }

    /// `count` frames `gap` ms apart, each `work` ms of the processor's, under a cap of `fps`.
    fn frames(&mut self, count: usize, gap: f32, work: f32, fps: u16) -> &mut Self {
        for _ in 0..count {
            self.at += Duration::from_secs_f32(gap / 1000.0);
            let work = Duration::from_secs_f32(work / 1000.0);
            self.budget.shown(self.at, work, self.window, fps, true);
            if self.budget.moved().is_some() {
                self.moves.push(self.budget.tier());
            }
        }
        self
    }

    fn scale(&self) -> f32 {
        frost_remote::scene_scale(self.window, self.budget.pixels())
    }
}

#[test]
fn late_frames_step_the_pixels_first_then_each_tier_in_order_and_no_further() {
    let mut run = Run::new(LARGE, LARGE);
    run.frames(31, 16.7, 2.0, 0);
    assert_eq!((run.scale(), run.budget.tier()), (1.0, 0), "on time: as the game asks");
    run.frames(400, 33.4, 2.0, 0);
    assert_eq!(run.scale(), 0.5, "the pixels' steps came first");
    assert_eq!(run.moves, [2, 1], "then medium, then low, one step a judgement");
    run.frames(1000, 50.0, 2.0, 0);
    assert_eq!((run.budget.tier(), run.moves.len()), (1, 2), "nothing past the last tier");
}

#[test]
fn a_phone_with_no_pixel_budget_steps_the_tiers_alone() {
    let mut run = Run::new(0, PHONE);
    run.frames(31, 16.7, 2.0, 0).frames(100, 33.4, 2.0, 0);
    assert_eq!((run.budget.pixels(), run.budget.tier()), (0, 1), "no pixel was ever counted");
    assert_eq!(run.moves, [2, 1]);
}

#[test]
fn recovering_frames_leave_the_tiers_before_any_pixel_comes_back_each_after_the_wait() {
    let mut run = Run::new(LARGE, LARGE);
    run.frames(31, 16.7, 2.0, 0).frames(400, 33.4, 2.0, 0);
    assert_eq!((run.scale(), run.budget.tier()), (0.5, 1));
    // On time again: a judgement of frames on time, four seconds since the last change
    // (long past here), steps up; each step after waits four seconds again.
    let up = |run: &mut Run, tier: u8| {
        let mut frames = 0;
        while run.budget.tier() != tier {
            run.frames(1, 16.7, 2.0, 0);
            frames += 1;
        }
        frames
    };
    assert!(up(&mut run, 2) >= 30, "a whole judgement of frames on time");
    assert_eq!(run.scale(), 0.5, "a tier first, the pixels as they were");
    assert!(up(&mut run, 0) >= 240, "the hold-off after a change");
    assert_eq!(run.scale(), 0.5, "every tier left before any pixel");
    run.frames(900, 16.7, 2.0, 0);
    assert_eq!(run.scale(), 1.0, "and then the pixels, on the same ladder");
    assert_eq!(run.moves, [2, 1, 2, 0]);
}

#[test]
fn a_step_up_that_misses_is_taken_back_and_the_next_waits_twice_as_long() {
    let mut run = Run::new(0, PHONE);
    run.frames(31, 16.7, 2.0, 0).frames(30, 33.4, 2.0, 0);
    assert_eq!(run.budget.tier(), 2);
    while run.budget.tier() == 2 {
        run.frames(1, 16.7, 2.0, 0);
    }
    // The game's own picture is too much for the card: back within a dozen frames.
    run.frames(SETTLE + PROBE, 33.4, 2.0, 0);
    assert_eq!(run.budget.tier(), 2, "taken back");
    assert_eq!(run.budget.wait, Duration::from_secs(8), "no flipping back and forth");
    let mut frames = 0;
    while run.budget.tier() == 2 {
        run.frames(1, 16.7, 2.0, 0);
        frames += 1;
    }
    assert!(frames >= 480, "the second try waited eight seconds: {frames} frames");
}

#[test]
fn noisy_frames_around_their_due_and_a_few_long_ones_move_nothing() {
    let mut run = Run::new(0, PHONE);
    for _ in 0..60 {
        run.frames(7, 15.0, 3.0, 0).frames(7, 19.5, 3.0, 0).frames(1, 45.0, 3.0, 0);
    }
    assert!(run.moves.is_empty(), "the median of each judgement is on time: {:?}", run.moves);
}

#[test]
fn frames_capped_by_the_display_or_the_game_are_on_time_and_late_only_past_the_cap() {
    // A 60 Hz display's vsync: every frame 16.7 ms whatever the card has to spare.
    let mut run = Run::new(0, PHONE);
    run.frames(600, 16.7, 2.0, 0);
    assert!(run.moves.is_empty());
    // A game capped at 30: 33.4 ms is its pace, 50 is late.
    let mut capped = Run::new(0, PHONE);
    capped.frames(600, 33.4, 2.0, 30);
    assert!(capped.moves.is_empty(), "on time at its own cap");
    capped.frames(31, 50.0, 2.0, 30);
    assert_eq!(capped.moves, [2]);
}

#[test]
fn one_long_hitch_such_as_a_load_moves_nothing() {
    let mut run = Run::new(LARGE, LARGE);
    run.frames(31, 16.7, 2.0, 0).frames(1, 2000.0, 1.0, 0).frames(29, 16.7, 2.0, 0);
    run.frames(1, 400.0, 1.0, 0).frames(300, 16.7, 2.0, 0);
    assert_eq!((run.scale(), run.budget.tier()), (1.0, 0));
}

#[test]
fn late_frames_the_processor_holds_up_change_no_tier() {
    let mut run = Run::new(0, PHONE);
    run.frames(31, 16.7, 2.0, 0).frames(300, 33.4, 30.0, 0);
    assert!(run.moves.is_empty());
}

#[test]
fn frames_not_at_the_game_s_own_pace_draw_it_as_it_asks_and_a_stop_ends_the_tiers() {
    let mut run = Run::new(0, PHONE);
    run.frames(31, 16.7, 2.0, 0).frames(30, 33.4, 2.0, 0);
    assert_eq!(run.budget.tier(), 2);
    // A page that drives the clock (a test), or a held game.
    run.at += Duration::from_millis(17);
    run.budget.shown(run.at, Duration::from_millis(2), PHONE, 0, false);
    assert_eq!((run.budget.tier(), run.budget.moved().is_some()), (0, true));
    // The game chose a tier itself: nothing steps any more.
    run.budget.stop();
    run.frames(300, 50.0, 2.0, 0);
    assert_eq!(run.budget.tier(), 0);
}
