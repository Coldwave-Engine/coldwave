//! How many steps a machine can afford to play again. Far from its relay a player's session
//! plays ahead of what is certain, and nearly every frame an input comes that was guessed
//! wrong (a hand on a mouse never holds still), so all of those steps are played again. Where
//! that fills the frame, the session keeps some of its inputs given ahead instead (its `extra`
//! steps, `seat.rs`): its own player's keys are felt that much later, and each frame plays that
//! much less. A machine whose frames have room, or one near its relay, never does.
//!
//! What it goes by is measured: the time each owed step took to play, the steps played again
//! with it. Nothing here is the game's: which step an input is for is the machine's to say.

use std::time::{Duration, Instant};

use crate::net::rollback::Spent;

/// The most of a step's sixtieth of a second that playing may take, by the middle of it: the
/// picture has the rest, and the frames that play more than most.
const ROOM: Duration = Duration::from_micros(6_000);
/// The most steps kept given ahead for it: a tenth of a second.
const MOST: u64 = 6;
/// How soon after one step more the next, once its effect is measured; and how long there must
/// have been room for a step less, before all that there is room for go.
const SETTLED: Duration = Duration::from_millis(500);
const EASY: Duration = Duration::from_secs(1);

pub(super) struct Afford {
    /// The steps kept given ahead.
    pub(super) delay: u64,
    /// What playing takes of a step's time, lately.
    cost: Duration,
    changed: Instant,
    /// When there was last no room for a step less.
    tight: Instant,
}

impl Afford {
    pub(super) fn new(now: Instant) -> Self {
        Self { delay: 0, cost: Duration::ZERO, changed: now, tight: now }
    }

    /// `spent` is what playing came to for the last `owed` steps.
    pub(super) fn judge(&mut self, spent: &Spent, owed: u32, now: Instant) {
        // One slow step (a scene that loads) is no slow machine.
        self.cost = (self.cost * 2 + (spent.time / owed).min(ROOM * 2)) / 3;
        // With a step less given ahead, one more is played again wherever somebody did what
        // nobody guessed: where nobody moves, or nobody else is there, none.
        let again = spent.time / spent.plays.max(1) * spent.surprises.min(owed) / owed;
        if self.delay == 0 || !again.is_zero() && self.cost + again > ROOM * 4 / 5 {
            self.tight = now;
        }
        if self.cost > ROOM && !again.is_zero() && self.delay < MOST && now - self.changed >= SETTLED {
            (self.delay, self.changed) = (self.delay + 1, now);
        } else if now - self.tight >= EASY {
            (self.delay, self.changed) = (self.delay - 1, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A machine whose steps take `each`, 7 steps from its relay and back, for `seconds`, with
    /// others who move in `moving` of ten steps: the steps it gives ahead at the end, and how
    /// often that number moved.
    fn played(afford: &mut Afford, now: &mut Instant, each: u64, moving: u32, seconds: u64) -> (u64, u32) {
        let mut moved = 0;
        for _ in 0..seconds * 6 {
            let before = afford.delay;
            let plays = 10 + (7 - before as u32) * moving;
            let time = Duration::from_micros(each * 100) * plays;
            afford.judge(&Spent { time, plays, surprises: moving }, 10, *now);
            moved += u32::from(afford.delay != before);
            *now += Duration::from_millis(167);
        }
        (afford.delay, moved)
    }

    #[test]
    fn a_slow_machine_gives_further_ahead_and_comes_back_and_does_not_swing() {
        let mut now = Instant::now();
        let mut afford = Afford::new(now);
        let mut played = |each, moving, seconds| played(&mut afford, &mut now, each, moving, seconds);
        assert_eq!(played(7, 10, 60), (0, 0), "5.6 ms of 6: room");
        assert_eq!(played(9, 10, 3), (2, 2), "7.2 ms: two steps less");
        assert_eq!(played(9, 10, 60), (2, 0), "and there it stays");
        assert_eq!(played(60, 10, 60), (6, 4), "never more than six");
        assert_eq!(played(60, 0, 1), (5, 1), "a second in which nobody moves");
        assert_eq!(played(60, 0, 1), (0, 5), "and nothing would be played again");
        assert_eq!(played(100, 0, 60), (0, 0), "and a step dearer than all of it gains nothing");
        assert_eq!(played(3, 10, 3).0, 0);
        // One step that took a second.
        let hitch = Spent { time: Duration::from_secs(1), plays: 10, surprises: 10 };
        afford.judge(&hitch, 10, now);
        assert_eq!(afford.delay, 0);
    }
}
