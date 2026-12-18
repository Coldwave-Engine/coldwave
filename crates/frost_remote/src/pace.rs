//! A cap on presentation alone. Simulation and off-screen captures never ask this clock.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);

pub(crate) struct Pace {
    interval: Option<Duration>,
    /// When the next picture is due: the one before's own moment and the interval, so
    /// that a display a little early or late does not move the ones after.
    next: Option<Instant>,
    slow_until: Option<Instant>,
    /// The moments of the pictures shown in the last second, oldest first, and of the
    /// first shown since the window came: what [`Pace::measured`] counts.
    seen: (VecDeque<Instant>, Option<Instant>),
}

impl Pace {
    /// At most `fps` pictures a second; 0: every one the display asks for.
    pub(crate) fn new(fps: u16) -> Self {
        let mut pace = Self { interval: None, next: None, slow_until: None, seen: Default::default() };
        pace.cap(fps);
        pace
    }

    /// Changes the cap while the game runs: the next picture is due at once.
    pub(crate) fn cap(&mut self, fps: u16) {
        self.interval = (fps > 0).then(|| Duration::from_secs_f64(1.0 / f64::from(fps)));
        self.next = None;
    }

    /// How long from `now` the loop that presents should wait before its next turn, while
    /// a picture under the cap is not due yet: until it is, but a step's sixtieth of a
    /// second at most, so the steps and the input they read keep their own pace under a
    /// slower cap. None with no cap, before the first picture, and when a picture is due:
    /// the loop is then the platform's to pace, by the display or by its own fallback.
    pub(crate) fn wait(&self, now: Instant) -> Option<Duration> {
        let (interval, next) = (self.interval?, self.next?);
        let left = next.checked_duration_since(now + interval / 8).filter(|left| !left.is_zero())?;
        Some(left.min(Duration::from_secs_f64(1.0 / f64::from(crate::game::STEP_HZ))))
    }

    /// Keep a stall visible for a second, without making the message flash each frame.
    pub(crate) fn lagged(&mut self, now: Instant, limited: bool, playing: bool) {
        if !playing {
            self.slow_until = None;
        } else if limited {
            self.slow_until = Some(now + Duration::from_secs(1));
        }
    }

    #[cfg(any(feature = "render", test))]
    pub(crate) fn running_slow(&self, now: Instant) -> bool {
        self.slow_until.is_some_and(|until| now < until)
    }

    /// Whether a picture is due at `now`. A display's frames come a little early as
    /// often as late: one within an eighth of the interval of its moment is on time, so a
    /// cap of 30 on a 60 Hz display is every second frame, never every third.
    pub(crate) fn due(&self, now: Instant) -> bool {
        match (self.interval, self.next) {
            (Some(interval), Some(next)) => now + interval / 8 >= next,
            _ => true,
        }
    }

    /// A picture was shown at `now`. The next is due an interval after this one was due,
    /// or after now when this one came a whole interval late: late frames do not queue.
    pub(crate) fn shown(&mut self, now: Instant) {
        let (seen, first) = &mut self.seen;
        seen.push_back(now);
        while seen.front().is_some_and(|at| now.duration_since(*at) >= SECOND) {
            seen.pop_front();
        }
        first.get_or_insert(now);
        let Some(interval) = self.interval else { return };
        self.next = Some(match self.next {
            Some(due) if now < due + interval => due + interval,
            _ => now + interval,
        });
    }

    /// The pictures shown in the second before `now`: a measurement, for the view alone
    /// (a `Text` whose `source` is `"fps"`), never the game's. `None` until a second has
    /// passed since the first, and again for a second after the game comes back.
    #[cfg(any(feature = "render", test))]
    pub(crate) fn measured(&self, now: Instant) -> Option<u32> {
        let (seen, first) = &self.seen;
        let whole = first.is_some_and(|first| now.duration_since(first) >= SECOND);
        whole.then(|| seen.iter().filter(|at| now.duration_since(**at) < SECOND).count() as u32)
    }

    pub(crate) fn reset(&mut self) {
        self.next = None;
        self.slow_until = None;
        self.seen = Default::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_presented_frames_spend_the_interval_and_late_frames_do_not_queue() {
        let now = Instant::now();
        let mut pace = Pace::new(30);
        assert!(pace.due(now));
        assert!(pace.due(now), "a hidden surface did not show a frame");
        pace.shown(now);
        assert!(!pace.due(now + Duration::from_millis(17)));
        assert!(pace.due(now + Duration::from_millis(34)));
        let late = now + Duration::from_secs(2);
        assert!(pace.due(late));
        pace.shown(late);
        assert!(!pace.due(late), "no catch-up frames");
        pace.reset();
        assert!(pace.due(late), "returning from the background shows a frame at once");
    }

    #[test]
    fn no_cap_leaves_every_frame_to_the_display() {
        let now = Instant::now();
        let mut pace = Pace::new(0);
        pace.shown(now);
        assert!(pace.due(now));
        assert_eq!(pace.wait(now), None);
    }

    /// The pictures a display of `hz` shows in `frames` of its own, each `jitter` early or
    /// late in turn, under a cap.
    fn pictures(fps: u16, hz: f64, frames: u32, jitter: Duration) -> u32 {
        let start = Instant::now() + Duration::from_secs(1);
        let mut pace = Pace::new(fps);
        let mut shown = 0;
        for frame in 0..frames {
            let at = start + Duration::from_secs_f64(f64::from(frame) / hz);
            let at = if frame % 2 == 0 { at + jitter } else { at - jitter };
            if pace.due(at) {
                pace.shown(at);
                shown += 1;
            }
        }
        shown
    }

    #[test]
    fn the_rate_measured_is_the_pictures_shown_in_the_last_second() {
        let start = Instant::now();
        let mut pace = Pace::new(30);
        let mut at = start;
        for frame in 0..180u32 {
            at = start + Duration::from_secs_f64(f64::from(frame) / 60.0);
            if pace.due(at) {
                pace.shown(at);
            }
            if frame == 30 {
                assert_eq!(pace.measured(at), None, "not before a whole second");
            }
        }
        assert_eq!(pace.measured(at), Some(30), "a cap of 30 on a 60 Hz display");
        assert_eq!(pace.measured(at + Duration::from_millis(1500)), Some(0), "a window that shows none");
        pace.reset();
        assert_eq!(pace.measured(at), None, "a game come back measures again");
    }

    #[test]
    fn a_cap_is_a_share_of_the_display_s_frames_whatever_their_jitter() {
        let jitter = Duration::from_micros(900);
        assert_eq!(pictures(30, 60.0, 600, jitter), 300, "every second frame of 60 Hz");
        assert_eq!(pictures(30, 120.0, 1200, jitter), 300, "every fourth of 120 Hz");
        assert_eq!(pictures(60, 120.0, 1200, jitter), 600);
        assert_eq!(pictures(60, 60.0, 600, jitter), 600, "a cap at the display's rate drops none");
        assert_eq!(pictures(240, 60.0, 600, jitter), 600, "a cap above it neither");
        assert_eq!(pictures(0, 60.0, 600, jitter), 600);
        // A rate the cap does not divide: the cap on average, unevenly.
        let uneven = pictures(60, 144.0, 1440, Duration::ZERO);
        assert!((595..=605).contains(&uneven), "{uneven}");
        assert!((10..=11).contains(&pictures(1, 60.0, 600, jitter)), "one a second for ten seconds");
    }

    #[test]
    fn a_cap_changed_while_running_shows_the_next_picture_at_once_and_the_loop_waits_a_step_at_most() {
        let now = Instant::now();
        let step = Duration::from_secs_f64(1.0 / 60.0);
        let mut pace = Pace::new(30);
        assert_eq!(pace.wait(now), None, "before the first picture the platform paces the loop");
        pace.shown(now);
        assert_eq!(pace.wait(now), Some(step), "steps keep their sixtieth under a slower cap");
        // Half way, the rest of the interval less the eighth a display may be early by.
        let half = now + step;
        let left = pace.wait(half).unwrap();
        assert!(left > Duration::from_millis(12) && left < Duration::from_millis(13), "{left:?}");
        assert!(!pace.due(half + left - Duration::from_micros(50)) && pace.due(half + left));
        assert_eq!(pace.wait(half + left), None, "a picture that is due is not waited for");
        pace.cap(120);
        assert!(pace.due(now));
        pace.shown(now);
        let short = pace.wait(now).unwrap();
        assert!(short > Duration::from_millis(7) && short < Duration::from_millis(8), "{short:?}");
        pace.cap(0);
        assert!(pace.due(now) && pace.wait(now).is_none());
    }
}
