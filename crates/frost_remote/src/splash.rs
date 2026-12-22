//! When a player shows "Made with Coldwave", and for how long: the clock the player keeps
//! for the splash `frost_render` draws (`[window] splash`, on unless the project says
//! false). It is shown once, when the program starts, for [`SPLASH_SECONDS`] in all: its
//! parts come in, it holds, and it fades into the game's first frame, which is drawn under
//! it the whole time. A key, a click, a finger or a pad's button after [`SKIP_AFTER`] fades
//! it out at once.
//!
//! It keeps the game the same because it is no part of it. The game is loaded before it
//! shows and is not stepped while it shows: no input is read into it and its clock does
//! not run (the player starts the clock, `Play::start`, when the splash is gone), so its
//! step 0 is after the splash and the steps, checksums and recordings are those of a game
//! with none. What it draws is the player's picture, as the touch controls are: nothing of
//! the world is read or written. `frost run`, `frost test`, `frost dev` and the protocol
//! never show it, nor a player holding a recorded step (`--hold`), taking a picture
//! (`--picture-at`) or driven by its page; `frost run --splash SECONDS` draws it over a
//! picture to see it.

/// Seconds the splash holds before it fades by itself: its line opens, its ring is drawn,
/// its name comes in, and it is still a moment while a light rises behind the line
/// (`frost_render`'s `splash/horizon.rs`, which keeps the same two numbers).
pub const HOLD: f32 = 1.85;
/// Seconds it takes to fade into the game.
pub const FADE: f32 = 0.35;
/// Seconds before a press can skip it, so that a key still held from starting the game
/// does not.
pub const SKIP_AFTER: f32 = 0.30;
/// Seconds a skipped splash takes to fade.
pub const SKIP_FADE: f32 = 0.25;
/// The splash's whole length, from its first picture to the game's first step.
pub const SPLASH_SECONDS: f32 = HOLD + FADE;

/// Where a splash is: since when it fades, if it was skipped.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SplashClock {
    skipped: Option<f32>,
}

impl SplashClock {
    /// A splash that has just begun.
    pub fn new() -> Self {
        Self::default()
    }

    /// What to draw `seconds` after it began, `pressed` saying whether a key, a pointer's
    /// button, a finger or a pad's button is down: its seconds and how much of it covers
    /// the game (1 all, falling to 0 as it fades), or `None` once it is gone.
    pub fn now(&mut self, seconds: f32, pressed: bool) -> Option<(f32, f32)> {
        if pressed && self.skipped.is_none() && (SKIP_AFTER..HOLD).contains(&seconds) {
            self.skipped = Some(seconds);
        }
        let (from, fade) = self.skipped.map_or((HOLD, FADE), |at| (at, SKIP_FADE));
        let faded = ((seconds - from) / fade).clamp(0.0, 1.0);
        // Smooth at both ends.
        let shown = 1.0 - faded * faded * (3.0 - 2.0 * faded);
        (seconds < from + fade).then_some((seconds, shown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_holds_then_fades_into_the_game_and_is_gone_after_its_length() {
        let mut clock = SplashClock::new();
        assert_eq!(clock.now(0.0, false), Some((0.0, 1.0)));
        assert_eq!(clock.now(HOLD, false), Some((HOLD, 1.0)));
        let (_, half) = clock.now(HOLD + FADE / 2.0, false).unwrap();
        assert!((half - 0.5).abs() < 1e-4, "{half}");
        assert_eq!(clock.now(SPLASH_SECONDS, false), None);
        assert!((2.0..=2.4).contains(&SPLASH_SECONDS));
    }

    #[test]
    fn a_press_skips_it_only_after_the_first_moment() {
        let mut clock = SplashClock::new();
        assert_eq!(clock.now(0.1, true), Some((0.1, 1.0)), "too soon: a key held from the start");
        assert_eq!(clock.now(0.5, true), Some((0.5, 1.0)));
        assert!(clock.now(0.5 + SKIP_FADE / 2.0, false).unwrap().1 < 1.0, "fading");
        assert_eq!(clock.now(0.5 + SKIP_FADE, false), None, "gone");
        // A second press changes nothing.
        let mut clock = SplashClock::new();
        clock.now(0.4, true);
        let mut unpressed = clock;
        assert_eq!(clock.now(0.6, true), unpressed.now(0.6, false));
    }
}
