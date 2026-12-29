//! The wind: one way and speed over the world, its gusts rolling along it. One formula,
//! here and in `frost_gfx`'s `shaders/view.wgsl` (`wind_at`, held to these numbers by a
//! test in `frost_render`'s `sky.rs`), so what grass, leaves and specks show and what bones
//! or cloth may later swing by agree.
//! Drawing data: nothing here is the world's.

use crate::math::{cos, sin, sqrt};

/// How long one roll of gusts is along the wind, and a second roll's, across it too
/// (metres); and how much faster than the wind the second moves.
pub const GUST_LONG: f64 = 37.0;
/// The second roll's length.
pub const GUST_SHORT: f64 = 13.0;
/// The second roll's speed, times the wind's.
pub const GUST_FASTER: f64 = 1.3;

/// A wind: its mean velocity over x and z (metres a second) and how gusty it is (0 to 1:
/// at 1 it falls to nothing between gusts and blows twice its mean in one).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wind {
    /// Its mean velocity along x, metres a second.
    pub x: f32,
    /// Its mean velocity along z, metres a second.
    pub z: f32,
    /// How gusty it is, 0 to 1.
    pub gusts: f32,
}

impl Wind {
    /// The wind blowing `strength` metres a second the way a thing turned `turn` degrees
    /// about up faces (0: toward -z), `gusts` gusty.
    pub fn of(turn: f32, strength: f32, gusts: f32) -> Self {
        let angle = f64::from(turn).to_radians();
        let strength = f64::from(strength.max(0.0));
        let (x, z) = (-sin(angle) * strength, -cos(angle) * strength);
        Self { x: x as f32, z: z as f32, gusts: gusts.clamp(0.0, 1.0) }
    }

    /// How fast it blows on the whole, metres a second.
    pub fn strength(&self) -> f32 {
        let (x, z) = (f64::from(self.x), f64::from(self.z));
        sqrt(x * x + z * z) as f32
    }

    /// Its velocity over x and z at `at` (the world's x and z) at `t` seconds: its mean
    /// times one less its gustiness plus its gustiness times the gusts' roll there then,
    /// `1 + 0.6 sin(a1) + 0.4 sin(a2)`, which is 1 on the whole, 0 at its lowest and 2 at
    /// its highest.
    pub fn at(&self, at: [f32; 2], t: f32) -> [f32; 2] {
        let [(a1, _), (a2, _)] = self.waves(at, t);
        let roll = 1.0 + 0.6 * sin(a1) + 0.4 * sin(a2);
        let gusts = f64::from(self.gusts);
        self.scaled(1.0 - gusts + gusts * roll)
    }

    /// How far it carries what floats at `at` over the `age` seconds up to `t`: its
    /// velocity there summed over that time, in closed form (`at` is not followed).
    pub fn carried(&self, at: [f32; 2], t: f32, age: f32) -> [f32; 2] {
        let age = age.max(0.0);
        // A wave's sine summed over time is its cosine over how fast its angle turns.
        let summed = |t: f32| {
            let [(a1, r1), (a2, r2)] = self.waves(at, t);
            -0.6 * cos(a1) / r1 - 0.4 * cos(a2) / r2
        };
        let rolled = if self.strength() > 0.0 { summed(t) - summed(t - age) } else { 0.0 };
        let gusts = f64::from(self.gusts);
        self.scaled(f64::from(age) + gusts * rolled)
    }

    /// Its gusts' two waves at `at` and `t`: each one's angle and how fast it turns a second.
    /// The first rolls along the wind at the wind's speed (at least a metre a second), the
    /// second slant across it, faster.
    fn waves(&self, at: [f32; 2], t: f32) -> [(f64, f64); 2] {
        let strength = f64::from(self.strength());
        let (along, across) = if strength > 0.0 {
            (f64::from(self.x) / strength, f64::from(self.z) / strength)
        } else {
            (1.0, 0.0)
        };
        let (x, z, t) = (f64::from(at[0]), f64::from(at[1]), f64::from(t));
        let (u, v) = (x * along + z * across, z * along - x * across);
        let c = strength.max(1.0);
        let tau = std::f64::consts::TAU;
        let (k1, k2) = (tau / GUST_LONG, tau / GUST_SHORT);
        [(k1 * (u - c * t), -k1 * c), (k2 * (0.8 * u + 0.6 * v - GUST_FASTER * c * t), -k2 * GUST_FASTER * c)]
    }

    fn scaled(&self, by: f64) -> [f32; 2] {
        [(f64::from(self.x) * by) as f32, (f64::from(self.z) * by) as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_wind_carries_nothing_and_a_steady_one_its_velocity_times_the_time() {
        let still = Wind::default();
        assert_eq!(still.at([3.0, 4.0], 2.0), [0.0, 0.0]);
        assert_eq!(still.carried([3.0, 4.0], 2.0, 1.0), [0.0, 0.0]);
        let steady = Wind::of(90.0, 4.0, 0.0);
        let [x, z] = steady.at([10.0, -3.0], 7.0);
        assert!((x + 4.0).abs() < 1e-6 && z.abs() < 1e-6, "turned a quarter, it blows toward -x");
        let [x, _] = steady.carried([10.0, -3.0], 7.0, 2.5);
        assert!((x + 10.0).abs() < 1e-5);
    }

    #[test]
    fn a_gusty_wind_is_the_same_bits_on_every_machine() {
        let mut fold = 5381u32;
        for i in 0..4096u32 {
            let wind = Wind::of(i as f32 * 0.37, i as f32 * 0.013, 1.0);
            let blown = wind.at([i as f32 * 0.7, 3.0], i as f32 * 0.05);
            for part in [wind.strength(), blown[0], blown[1]] {
                fold = fold.wrapping_mul(33) ^ part.to_bits();
            }
        }
        assert_eq!(fold, 1_277_576_326);
    }

    #[test]
    fn gusts_roll_between_none_and_twice_and_what_they_carry_is_their_sum() {
        let wind = Wind::of(30.0, 5.0, 1.0);
        let (mut least, mut most) = (f32::MAX, 0.0f32);
        for i in 0..2000 {
            let speed = {
                let [x, z] = wind.at([i as f32 * 0.37, i as f32 * -0.11], i as f32 * 0.05);
                x.hypot(z)
            };
            (least, most) = (least.min(speed), most.max(speed));
        }
        assert!((-1e-4..1.0).contains(&least) && (8.0..=10.0 + 1e-4).contains(&most), "{least} {most}");
        // Summed in small steps, the same as the closed form.
        let (at, t, age) = ([4.0, 9.0], 12.0, 3.0);
        let steps = 30_000;
        let mut sum = [0.0f64; 2];
        for i in 0..steps {
            let s = t - age + age * (i as f32 + 0.5) / steps as f32;
            let [x, z] = wind.at(at, s);
            sum = [sum[0] + f64::from(x), sum[1] + f64::from(z)];
        }
        let sum = sum.map(|n| n * f64::from(age) / f64::from(steps));
        let [x, z] = wind.carried(at, t, age);
        assert!(
            (f64::from(x) - sum[0]).abs() < 1e-3 && (f64::from(z) - sum[1]).abs() < 1e-3,
            "{x} {z} {sum:?}"
        );
    }
}
