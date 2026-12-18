//! How a player starts a game whose frame runs under a phone's notch and home bar before
//! the system has said where they are. Android tells a window what covers it only once the
//! window is laid out, a frame or more after the program starts; iOS knows at once. The
//! game's first step, and its first picture, wait for the insets a short while
//! ([`DEADLINE_MS`]), so a game that plays a sound or shows an intro at step 0 does it once,
//! with the insets it keeps. A system later than that has the game start without them, its
//! sound held, and when the insets come within [`SETTLE_MS`] the game starts again with
//! them, silently (a reload hushes what was playing); after that they are kept as they are.

/// How long a game's first step waits for a phone's insets, in milliseconds.
pub const DEADLINE_MS: u64 = 250;
/// How long after the program starts insets that come late still start the game again.
pub const SETTLE_MS: u64 = 1000;

/// What the player does this frame about the insets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle {
    /// Nothing yet: no step, no picture.
    Wait,
    /// Start the game: with the insets the window gives, when it gives any.
    Start,
    /// The insets came after the game started without them: load it again with them.
    Again,
    /// Play on.
    Play,
}

/// Where a game's start is in waiting for the insets ([`Settle`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settling {
    started: bool,
    settled: bool,
}

impl Settling {
    /// What to do `elapsed` milliseconds after the program started, `heard` saying
    /// whether the window has reported what covers it, and `differs` whether that is not
    /// what the game has now.
    pub fn now(&mut self, elapsed: u64, heard: bool, differs: bool) -> Settle {
        match (self.started, self.settled) {
            (_, true) => Settle::Play,
            (false, false) if heard => {
                (self.started, self.settled) = (true, true);
                Settle::Start
            }
            (false, false) if elapsed >= DEADLINE_MS => {
                self.started = true;
                Settle::Start
            }
            (false, false) => Settle::Wait,
            (true, false) if heard && differs => {
                self.settled = true;
                Settle::Again
            }
            (true, false) => {
                self.settled = elapsed >= SETTLE_MS || heard;
                Settle::Play
            }
        }
    }

    /// Whether the game's sound is held: it started without insets that may still come.
    pub fn sound_held(&self) -> bool {
        self.started && !self.settled
    }

    /// Whether nothing is left to wait for.
    pub fn settled(&self) -> bool {
        self.settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insets_that_come_before_the_deadline_start_the_game_once_with_them() {
        let mut settling = Settling::default();
        assert_eq!(settling.now(0, false, false), Settle::Wait, "no step, no picture, no sound");
        assert_eq!(settling.now(16, false, false), Settle::Wait);
        assert!(!settling.sound_held());
        assert_eq!(settling.now(33, true, true), Settle::Start);
        assert!(settling.settled() && !settling.sound_held());
        assert_eq!(settling.now(50, true, true), Settle::Play, "never again: kept as it started");
    }

    #[test]
    fn a_window_that_knows_at_once_starts_the_game_in_the_first_frame() {
        let mut settling = Settling::default();
        assert_eq!(settling.now(0, true, true), Settle::Start);
        assert!(settling.settled());
    }

    #[test]
    fn insets_after_the_deadline_start_it_again_silently_and_later_ones_are_kept() {
        let mut settling = Settling::default();
        assert_eq!(settling.now(100, false, false), Settle::Wait);
        assert_eq!(settling.now(DEADLINE_MS, false, false), Settle::Start, "without them");
        assert!(settling.sound_held(), "nothing is heard while they may still come");
        assert_eq!(settling.now(400, false, false), Settle::Play);
        assert_eq!(settling.now(500, true, true), Settle::Again);
        assert!(settling.settled() && !settling.sound_held());
        assert_eq!(settling.now(600, true, true), Settle::Play);
    }

    #[test]
    fn a_screen_with_nothing_over_it_plays_on_after_the_settling_time() {
        let mut settling = Settling::default();
        assert_eq!(settling.now(DEADLINE_MS, false, false), Settle::Start);
        assert_eq!(settling.now(SETTLE_MS - 1, false, false), Settle::Play);
        assert!(settling.sound_held());
        assert_eq!(settling.now(SETTLE_MS, false, false), Settle::Play);
        assert!(settling.settled() && !settling.sound_held(), "heard again from here");
        assert_eq!(settling.now(SETTLE_MS + 500, true, true), Settle::Play, "a turned phone's are not taken");
        // Insets that come late but are what the game has need no second start.
        let mut same = Settling::default();
        same.now(DEADLINE_MS, false, false);
        assert_eq!(same.now(400, true, false), Settle::Play);
        assert!(same.settled());
    }
}
