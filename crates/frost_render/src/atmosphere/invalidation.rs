//! The environment and live uniforms have different dependencies. A simulation tick
//! is not a reason to rebuild an atlas; captures additionally require exact lighting.
use super::{params::Params, tables};

#[derive(Debug)]
pub(super) struct Environment {
    pub p: Params,
    pub eye: [f32; 3],
    pub step: u32,
    pub exact: bool,
}

impl Environment {
    pub fn changed(&self, p: &Params) -> bool {
        let old = &self.p;
        // cos(0.3 degrees). Compare directions, so midnight and a full turn are seams,
        // not discontinuities. Keep exact authored values in the build, never round
        // the sun or the eye that a still capture integrates.
        let sun_moved = (old.time != p.time || old.turn != p.turn) && {
            let a = crate::sky::day(old.time, old.turn).towards;
            let b = crate::sky::day(p.time, p.turn).towards;
            tables::dot(a, b) < 0.999_986_292_247_426_7
        };
        sun_moved
            || (old.altitude / 20.0).floor() != (p.altitude / 20.0).floor()
            || old.turbidity != p.turbidity
            || old.albedo != p.albedo
            || old.tint != p.tint
            || old.seed != p.seed
            || old.phase != p.phase
            || old.night != p.night
            || old.picture != p.picture
            || old.distance != p.distance
            || old.haze_start != p.haze_start
            || old.air != p.air
            || old.under() != p.under()
            || (!p.picture.is_empty() && turn_distance(old.turn, p.turn) > 0.3)
    }

    pub fn matches_capture(&self, p: &Params, eye: [f32; 3], step: u32) -> bool {
        if !self.exact || self.p != *p {
            return false;
        }
        // The picture suppresses clouds and celestial bodies. Otherwise the derived
        // light includes cloud parallax/drift and, at night, stellar twinkle. Those
        // really change a capture: retain the history-free rebuild for them.
        if !p.picture.is_empty() {
            return true;
        }
        let clouds = (0..2).any(|i| p.coverage[i] > 0.0 && p.density[i] > 0.0);
        if clouds && self.eye != eye {
            return false;
        }
        self.step == step
            || (!(clouds && p.wind != [0.0; 2]) && crate::sky::day(p.time, p.turn).towards[1] >= -0.015)
    }
}

fn turn_distance(a: f32, b: f32) -> f32 {
    let distance = (a - b).rem_euclid(360.0);
    distance.min(360.0 - distance)
}

impl Params {
    /// What a closed sky's light is worked out from besides the open sky's: how far it is
    /// closed, how thick its clouds are and how high. None while it is open.
    fn under(&self) -> Option<[f64; 3]> {
        (self.deck() > 0.0).then(|| [self.deck(), self.density[0], self.height[0]])
    }
    /// All inputs to uniforms' optical integration; eye position and weather drift
    /// only change the cheap live values. Altitude here remains exact.
    pub fn same_light(&self, other: &Self) -> bool {
        self.time == other.time
            && self.turn == other.turn
            && self.altitude == other.altitude
            && self.turbidity == other.turbidity
            && self.albedo == other.albedo
            && self.tint == other.tint
            && self.height == other.height
            && self.phase == other.phase
            && self.night == other.night
            && self.picture == other.picture
            && self.seed == other.seed
            && self.soft == other.soft
            && self.land.is_some() == other.land.is_some()
            && self.closed() == other.closed()
            && self.under() == other.under()
    }
}
