//! Fixed-step time and seeded random: the two things a deterministic simulation needs.

/// Turns uneven frame times into a whole number of fixed simulation steps.
#[derive(Clone, Debug)]
pub struct FixedTime {
    step: f64,
    accumulator: f64,
    steps: u64,
    max_steps_per_frame: u32,
}

impl FixedTime {
    /// A clock that steps `hz` times a second. At most eight steps run per frame, so a
    /// long stall slows the game down instead of freezing it.
    pub fn new(hz: u32) -> Self {
        Self { step: 1.0 / f64::from(hz.max(1)), accumulator: 0.0, steps: 0, max_steps_per_frame: 8 }
    }

    /// Changes how many steps one frame may run.
    pub fn with_max_steps_per_frame(mut self, max: u32) -> Self {
        self.max_steps_per_frame = max.max(1);
        self
    }

    /// Adds real elapsed seconds and returns how many fixed steps to run now.
    pub fn advance(&mut self, real_seconds: f64) -> u32 {
        self.accumulator += real_seconds.max(0.0);
        let mut due = 0;
        while self.accumulator >= self.step && due < self.max_steps_per_frame {
            self.accumulator -= self.step;
            due += 1;
        }
        if due == self.max_steps_per_frame {
            self.accumulator = self.accumulator.min(self.step);
        }
        self.steps += u64::from(due);
        due
    }

    /// Seconds in one fixed step.
    pub fn step_seconds(&self) -> f32 {
        self.step as f32
    }

    /// How many fixed steps have run since the clock was made.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    /// How far the display is between the last step and the next, from 0 to 1.
    pub fn alpha(&self) -> f32 {
        (self.accumulator / self.step).clamp(0.0, 1.0) as f32
    }
}

/// What each draw adds to where a [`Rng`] stands.
const STEP: u64 = 0x9E37_79B9_7F4A_7C15;

/// A small seeded random source (SplitMix64). The same seed gives the same sequence on
/// every platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// A source that starts from `seed`.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Where the sequence stands. Two sources with the same number give the same numbers
    /// from here on.
    pub fn state(&self) -> u64 {
        self.state
    }

    /// How many draws of 64 bits take a source standing at `from` to `to` (negative: back),
    /// when they are at most 2^62 apart: each draw adds the same odd number, so the steps
    /// between are that difference times its inverse, modulo 2^64.
    pub fn apart(from: u64, to: u64) -> i64 {
        // The inverse of `STEP` modulo 2^64, by Newton's iteration: each doubles the bits right.
        let mut inverse = STEP;
        for _ in 0..5 {
            inverse = inverse.wrapping_mul(2u64.wrapping_sub(STEP.wrapping_mul(inverse)));
        }
        to.wrapping_sub(from).wrapping_mul(inverse) as i64
    }

    /// The next 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(STEP);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A float in `0.0..1.0`, built from the top 24 bits so every value is exact.
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u32 << 24) as f32
    }

    /// An integer in `0..bound`. Returns 0 when `bound` is 0.
    pub fn below(&mut self, bound: u32) -> u32 {
        if bound == 0 {
            return 0;
        }
        (((self.next_u64() >> 32) * u64::from(bound)) >> 32) as u32
    }
}

impl crate::bytes::Bytes for FixedTime {
    fn put(&self, w: &mut crate::bytes::Writer) {
        w.put(&self.step);
        w.put(&self.accumulator);
        w.put(&self.steps);
        w.put(&self.max_steps_per_frame);
    }
    fn take(r: &mut crate::bytes::Reader<'_>) -> Result<Self, crate::bytes::BytesError> {
        let time = FixedTime {
            step: r.take()?,
            accumulator: r.take()?,
            steps: r.take()?,
            max_steps_per_frame: r.take()?,
        };
        match time.step.is_finite() && time.step > 0.0 && time.accumulator.is_finite() {
            true => Ok(time),
            false => Err(crate::bytes::BytesError("a clock's step is not a time".to_owned())),
        }
    }
}

impl crate::bytes::Bytes for Rng {
    fn put(&self, w: &mut crate::bytes::Writer) {
        w.put(&self.state);
    }
    fn take(r: &mut crate::bytes::Reader<'_>) -> Result<Self, crate::bytes::BytesError> {
        Ok(Rng { state: r.take()? })
    }
}

/// A number from 0 up to but not 1 of a seed, what is counted (a speck, a step) and which of
/// its numbers it is, the same everywhere: chance that has nothing to keep, for what is only
/// shown and must leave the world's [`Rng`] to the rules.
pub(crate) fn hashed(seed: u64, n: u64, salt: u64) -> f64 {
    let mut z = seed ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}
