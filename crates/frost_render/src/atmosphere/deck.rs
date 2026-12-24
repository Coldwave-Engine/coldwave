//! A closed sky: what `Sky.cloud_coverage` over 1 makes of the day.
//!
//! From 1 to 2 the low clouds close into one deck over the whole sky, and at 2 it is the
//! only light there is: what falls on it from above comes through weakened, from every way
//! up alike. That light is worked out here once and stands where the clear sky's own does,
//! in the texels the horizon, the haze, the fog and the light on things are all read from,
//! so land fades into the sky with no seam. Every number goes from the open sky's to the
//! closed one's by [`Params::closed`], and no shader has a word of it. A pictured sky stays as
//! it is painted, and what is over its clouds goes the same way: the sun, the moon, the shadows.
use super::{
    lighting, night,
    params::Params,
    tables::{Tables, R},
};
use frost_core::math::sqrt;
use frost_gfx::SkyData;

/// How much brighter a closed deck's own light is written than the light under it: the
/// slab's shading of its bodies, and the soft form's, take about as much away again, and
/// what they do not take is what there is to see of the clouds.
const BODY: [f32; 2] = [1.4, 2.0];

/// The light a high sun and its clear sky give a level place, as bright as it is.
const NOON: f64 = 0.7;

impl Params {
    /// How far the clouds have closed over the sun and the moon: 0 up to a coverage of 1, 1 at
    /// 2. Clouds of no density close nothing.
    pub fn closed(&self) -> f64 {
        if self.density[0] > 0.0 {
            (self.coverage[0] - 1.0).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
    /// How far the sky itself is that closed deck, which is what is seen and what lights things.
    /// A pictured sky is its picture however closed it is: its clouds are painted, and so is
    /// their light.
    pub fn deck(&self) -> f64 {
        if self.picture.is_empty() {
            self.closed()
        } else {
            0.0
        }
    }
    /// The low sheet's coverage as it is drawn. A closed deck is drawn as broken cloud
    /// before the grey it has made of the sky, which gives it a body to look at.
    pub fn cover(&self) -> f64 {
        self.coverage[0].min(1.0) - 0.4 * self.deck()
    }
    /// The low sheet's density as it is drawn. The slab before a closed deck is drawn thin:
    /// its edges are sharp, and thick bodies would stand on the grey like cut paper.
    pub fn thickness(&self) -> f64 {
        let thin = if self.soft { 0.0 } else { (self.density[0] - 0.25).max(0.0) };
        self.density[0] - thin * self.deck()
    }
    /// The high sheet's coverage and density as they are drawn: thinner as the deck under it
    /// closes, and not worked out at all once it has.
    pub fn above(&self) -> [f64; 2] {
        let open = 1.0 - self.deck();
        [if open > 0.0 { self.coverage[1] } else { 0.0 }, self.density[1] * open]
    }
}

/// The light under a closed deck, on a level place. All that falls on a level
/// place over the clouds is in it: the sun's, the moon's, the whole clear sky's and what
/// glows at dusk and by night. It comes through as the sun does through a cloud's shadow
/// (`SkyData::cloud_shadow`), and most of the way to grey, for a cloud scatters every colour alike.
pub(super) fn light(p: &Params, t: &Tables) -> [f64; 3] {
    let (sun, moon) = (crate::sky::day(p.time, p.turn).towards, night::moon(p));
    let at = [0.0, R + p.height[0] / 1000.0, 0.0];
    let (beam, zenith) = (t.sun(at, sun), t.radiance(at, [0.0, 1.0, 0.0], sun));
    let dark = night::dark(sun);
    let moonlight = night::light(p, t.sun(at, moon), (night::phase(moon, sun), dark), [1.0; 3]);
    // A closed dusk is as much darker than a clear one as a closed noon is than a clear one:
    // the clear one is lit by the eye's own response to twilight (`lighting::diffuse`).
    let glow = dark * p.night + 4.5 * f64::from(lighting::dusk(sun[1] as f32));
    let falls = [0, 1, 2].map(|c| {
        beam[c] * sun[1].max(0.0)
            + moonlight[c] * moon[1].max(0.0)
            // The whole of a clear sky lights a level place so many times as its zenith.
            + zenith[c] * [2.2, 1.9, 1.6][c]
            // The night sky's own colour at its zenith (`SkyData::night_sky`).
            + [0.0132, 0.0231, 0.0429][c] * glow
    });
    let grey = falls[0] * 0.2126 + falls[1] * 0.7152 + falls[2] * 0.0722;
    // The eye opens as the day goes, by half of what the light has fallen from a high sun's, and
    // the night is as it is drawn: a closed evening is dim, and there is still a street to see.
    let eye = sqrt(NOON / grey.max(1e-6)).max(1.0) * (1.0 - dark) + dark;
    let through = eye / (1.0 + 1.6 * p.density[0]);
    [0, 1, 2].map(|c| through * p.tint[c] * (falls[c] * 0.3 + grey * 0.7))
}

/// What a closed deck's horizon is of the light under it.
pub(super) const EDGE: f64 = 0.6;

/// How bright a closed deck is `up` that far (the height of a way one long), as a share of the
/// light under it: brightest overhead, where the way through it is shortest, and half as bright
/// at the horizon, whose grey the haze and the fog have. Over a level place it is that light in
/// all: the sum of `EDGE * (1 + up)`, each way counted by its height, is one.
pub(super) fn shade(up: f64) -> f64 {
    EDGE * (1.0 + up.max(0.0))
}

/// Closes the numbers a frame's lights and clouds are worked out from: none of the sun's or
/// the moon's own light is left, on things, on the clouds or in the sky, and no star; the
/// clouds are lit by what is under them alone.
pub(super) fn close(data: &mut SkyData, p: &Params, t: &Tables) {
    let closed = data.closed;
    if closed <= 0.0 {
        return;
    }
    let open = 1.0 - closed;
    let under = light(p, t).map(|v| v as f32 * BODY[usize::from(p.soft)]);
    for (c, under) in under.into_iter().enumerate() {
        data.moon_color[c] *= open;
        data.weather[5][c] *= open;
        data.weather[6][c] = data.weather[6][c] * open + under * closed;
    }
    data.weather[7] = data.weather[7].map(|v| v * open);
    // The moon's disc is drawn in a quarter of its light and three more by how dark it is:
    // this leaves `open` of both.
    data.weather[0][0] = data.weather[0][0] * open - closed / 3.0;
}

#[cfg(test)]
#[path = "deck_tests.rs"]
mod tests;
