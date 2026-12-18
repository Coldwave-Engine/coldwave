//! The limiter on the mixer's sum, for a game that asks for one (`[sound] limit`): many
//! sounds at once are turned down together for as long as they would pass the limit,
//! where a sum with none is cut off at full scale, which crackles.
//!
//! It looks ahead. The sum is heard five milliseconds late, and in that time the gain
//! comes down evenly to what the loudest moment on its way needs, so a peak is met by a
//! gain that is already there and nothing is cut. After it the gain comes back over a
//! tenth of a second, slowly enough that a low note is not bent by it. It is plain
//! arithmetic in `f32` with no table and no clock: the same samples on every machine.

/// How far ahead it looks, and so how late the sum is heard, in seconds.
const AHEAD: f32 = 0.005;
/// How much of the way back to 1 the gain comes with each moment, times the moments in a
/// second: most of the way in a tenth of a second.
const BACK: f32 = 12.5;

/// What holds a mixer's sum under a limit.
pub(super) struct Limiter {
    limit: f32,
    /// The moments on their way out, oldest at `at`: left, right, and the most gain that
    /// keeps the moment under the limit. Its room is made once.
    line: Vec<[f32; 3]>,
    at: usize,
    /// The least gain any moment in the line needs.
    least: f32,
    gain: f32,
    back: f32,
    /// How many moments in the line may still hold sound: 0 when it is all silence.
    sounding: usize,
}

impl Limiter {
    pub(super) fn new(limit: f32, rate: u32) -> Self {
        let ahead = ((AHEAD * rate as f32) as usize).max(1);
        Self {
            limit,
            line: vec![[0.0, 0.0, 1.0]; ahead],
            at: 0,
            least: 1.0,
            gain: 1.0,
            back: (BACK / rate as f32).min(1.0),
            sounding: 0,
        }
    }

    /// Whether a silent moment in would be a silent moment out and change nothing.
    pub(super) fn still(&self) -> bool {
        self.sounding == 0 && self.gain + (1.0 - self.gain) * self.back == self.gain
    }

    /// Takes a moment of the sum in and gives the moment from [`AHEAD`] before it out,
    /// under the limit.
    pub(super) fn pass(&mut self, left: f32, right: f32) -> (f32, f32) {
        let most = left.abs().max(right.abs());
        let needs = if most > self.limit { self.limit / most } else { 1.0 };
        let [out_left, out_right, out_needs] =
            std::mem::replace(&mut self.line[self.at], [left, right, needs]);
        self.at = (self.at + 1) % self.line.len();
        self.sounding = if most > 0.0 { self.line.len() } else { self.sounding.saturating_sub(1) };
        if needs <= self.least {
            self.least = needs;
        } else if out_needs == self.least && self.least < 1.0 {
            // The moment that needed the least has gone: the least of those left.
            self.least = self.line.iter().fold(1.0, |least, moment| least.min(moment[2]));
        }
        // Down evenly, by as much a moment as brings a gain of 1 to nothing while a
        // moment crosses the line, so the gain is there when the moment goes out; back
        // up a part of the way a moment.
        let wanted = self.least.min(out_needs);
        self.gain = if wanted < self.gain {
            wanted.max(self.gain - 1.0 / self.line.len() as f32)
        } else {
            self.gain + (wanted - self.gain) * self.back
        };
        // By arithmetic the gain is what this moment needs or under it already; a last
        // digit must not put it over, in the gain or in its product.
        self.gain = self.gain.min(out_needs);
        let held = |side: f32| (side * self.gain).clamp(-self.limit, self.limit);
        (held(out_left), held(out_right))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a limiter at 0.8 and 48,000 makes of these moments, both sides alike, with
    /// silence after them until all of them are out.
    fn limited(sum: &[f32]) -> Vec<f32> {
        let mut limiter = Limiter::new(0.8, 48_000);
        let silence = std::iter::repeat_n(0.0, 240);
        sum.iter().copied().chain(silence).map(|moment| limiter.pass(moment, -moment).0).collect()
    }

    #[test]
    fn a_sum_under_the_limit_is_heard_as_it_was_five_milliseconds_late() {
        let sum: Vec<f32> = (0..2000).map(|n| (n as f32 * 0.05).sin() * 0.79).collect();
        let heard = limited(&sum);
        assert_eq!(heard[..240], [0.0; 240]);
        assert_eq!(heard[240..], sum[..]);
    }

    #[test]
    fn a_sum_over_the_limit_is_turned_down_before_its_peak_and_never_cut() {
        // A low note that would be heard at 0.5, with a burst over it that sums to 1.3.
        let sum: Vec<f32> = (0..24_000)
            .map(|n| {
                let burst = if (6000..7200).contains(&n) { (n as f32 * 0.118).sin() * 0.8 } else { 0.0 };
                (n as f32 * 0.0144).sin() * 0.5 + burst
            })
            .collect();
        assert!(sum.iter().any(|moment| moment.abs() > 1.25));
        let heard = limited(&sum);
        let most = heard.iter().fold(0.0f32, |most, moment| most.max(moment.abs()));
        assert!(most <= 0.8, "{most}");
        assert!(most > 0.79, "and as loud as the limit lets it be: {most}");
        // Before the burst nothing is changed; the gain is on its way down before the
        // first moment over the limit goes out, and it moves evenly: no step in the sound.
        assert_eq!(heard[240..6000], sum[..5760]);
        let gain = |at: usize| heard[at + 240] / sum[at];
        let first = (0..24_000).find(|at| sum[*at].abs() > 0.8).unwrap();
        let before = (first - 150..first - 50).find(|at| sum[*at].abs() > 0.2).unwrap();
        assert!(gain(before) < 1.0 && gain(before) > gain(first), "{} {}", gain(before), gain(first));
        let steepest = (5800..7400)
            .filter(|at| sum[*at].abs() > 0.2 && sum[at + 1].abs() > 0.2)
            .map(|at| (gain(at + 1) - gain(at)).abs())
            .fold(0.0, f32::max);
        assert!(steepest < 0.0045, "{steepest}");
        // A tenth of a second after the burst most of the gain is back, and a third of a
        // second after it the note is as it was to half a hundredth.
        let after = (12_000..12_100).find(|at| sum[*at].abs() > 0.2).unwrap();
        assert!(gain(after) > 0.85, "{}", gain(after));
        assert!((heard[23_000 + 240] - sum[23_000]).abs() < 0.005);
    }

    #[test]
    fn it_comes_to_rest_once_what_it_held_is_out() {
        let mut limiter = Limiter::new(0.5, 48_000);
        assert!(limiter.still());
        limiter.pass(0.9, 0.0);
        assert!(!limiter.still());
        let mut moments = 0;
        while !limiter.still() {
            limiter.pass(0.0, 0.0);
            moments += 1;
        }
        assert!(moments > 240 && moments < 96_000, "{moments}");
        assert_eq!(limiter.pass(0.25, 0.25), (0.0, 0.0), "what it gives is from five milliseconds ago");
    }
}
