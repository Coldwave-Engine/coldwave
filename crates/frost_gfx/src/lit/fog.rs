//! Twin of shaders/fog.wgsl; transmission is sampled from the CPU atlas.
use super::{dot, encoded, linear, normalize, Terms, View3};
/// How far a point at `at` fades into fog or the sky's horizon, 0 to 1: `shaders/fog.wgsl`'s
/// `hazed`. Sky haze is smooth between its endpoints; independent fog is exponential
/// squared in distance from the eye. Zero with neither; a sky takes precedence.
pub fn haze(view: &View3, at: [f32; 3]) -> f32 {
    if let Some(fog) = view.fog.filter(|fog| view.sky.is_none() && fog[3].is_finite() && fog[3] > 0.0) {
        let off = [0, 1, 2].map(|k| at[k] - view.eye[k]);
        let distance = dot(off, off).sqrt() * fog[3];
        return 1.0 - (-distance * distance).exp();
    }
    let Some([start, end]) = view.haze else { return 0.0 };
    let off = [0, 1, 2].map(|k| at[k] - view.eye[k]);
    let far = dot(off, off).sqrt();
    let t = ((far - start) / (end - start).max(0.0001)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of the light from `off` away (from the eye) comes through the Sky's ground fog:
/// `shaders/fog.wgsl`'s `ground_fog`. Exactly 1 with none.
pub fn ground_fog(view: &View3, off: [f32; 3]) -> f32 {
    let Some([thick, height, start]) = view.ground_fog.filter(|_| view.sky.is_some()) else { return 1.0 };
    let far = dot(off, off).sqrt();
    if thick <= 0.0 || far <= start {
        return 1.0;
    }
    let height = height.max(0.01);
    let up = off[1] / far;
    let span = far - start;
    let k = up / height;
    let first = thick * (-(view.eye[1] + up * start) / height).min(80.0).exp();
    let last = thick * (-(view.eye[1] + up * far) / height).min(80.0).exp();
    let depth = if (k * span).abs() > 0.0001 { (first - last) / k } else { first * span };
    (-depth.min(80.0)).exp()
}

/// The pixel a point at `at` lit by `terms` is drawn as: the sum cut to 1, encoded as sRGB,
/// faded into the fog or sky horizon colour there ([`haze`]), with the light lamps give the
/// fog before it ([`super::fog_lights`]), a byte a channel.
pub fn hazed_pixel(view: &View3, terms: &Terms, at: [f32; 3]) -> [u8; 3] {
    covered_pixel(view, terms, at, 1.0)
}

/// The fragment's premultiplied sRGB contribution: haze first, then `cover`, then byte
/// rounding. The destination's colour times `1 - cover` is still needed for the pixel.
pub fn covered_pixel(view: &View3, terms: &Terms, at: [f32; 3], cover: f32) -> [u8; 3] {
    let lamps = super::fog_lights(view, at);
    let given = [0, 1, 2].map(|c| lamps.iter().map(|lit| lit.light[c]).sum::<f32>());
    let shown = if view.atmosphere.is_none() && given == [0.0; 3] {
        hazed(view, terms, at)
    } else {
        let light = fogged_light(view, terms, at);
        [0, 1, 2].map(|c| encoded((light[c] + given[c]).min(1.0)))
    };
    shown.map(|c| (c * cover * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// What the eye has of the light of a point at `at` lit by `terms`, linear, with the fog's, the
/// haze's or the air's own before it, and without what lamps give that fog.
pub fn fogged_light(view: &View3, terms: &Terms, at: [f32; 3]) -> [f32; 3] {
    let Some(data) = &view.atmosphere else { return hazed(view, terms, at).map(linear) };
    let off = [0, 1, 2].map(|c| at[c] - view.eye[c]);
    let fog = ground_fog(view, off);
    let trans = data.transmission(off).map(|t| t * fog);
    let shade = if data.weather[0][3] > 0.5 { data.weather[4][3] } else { 1.0 };
    let sky = data.air(normalize(off)).map(|c| c * shade);
    let sum = terms.sum();
    [0, 1, 2].map(|c| sum[c] * trans[c] + sky[c] * (1.0 - trans[c]))
}

/// The same with no physical sky, encoded, as the pass fades it.
fn hazed(view: &View3, terms: &Terms, at: [f32; 3]) -> [f32; 3] {
    let off = [0, 1, 2].map(|c| at[c] - view.eye[c]);
    let (weight, through) = (haze(view, at), ground_fog(view, off));
    let horizon = match (view.sky, view.fog) {
        (None, Some([r, g, b, _])) => [r, g, b],
        _ => view.sky.unwrap_or_default().horizon,
    };
    let sum = terms.sum();
    [0, 1, 2].map(|c| {
        let lit = encoded(sum[c].min(1.0));
        let mut hazed = lit * (1.0 - weight) + horizon[c] * weight;
        if through < 1.0 {
            hazed = horizon[c] * (1.0 - through) + hazed * through;
        }
        hazed
    })
}
