//! Twin of shaders/fog.wgsl; transmission is sampled from the CPU atlas.
use super::{dot, encoded, normalize, Terms, View3};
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

/// The pixel a point at `at` lit by `terms` is drawn as: the sum cut to 1, encoded as sRGB,
/// faded into the fog or sky horizon colour there ([`haze`]), a byte a channel.
pub fn hazed_pixel(view: &View3, terms: &Terms, at: [f32; 3]) -> [u8; 3] {
    covered_pixel(view, terms, at, 1.0)
}

/// The fragment's premultiplied sRGB contribution: haze first, then `cover`, then byte
/// rounding. The destination's colour times `1 - cover` is still needed for the pixel.
pub fn covered_pixel(view: &View3, terms: &Terms, at: [f32; 3], cover: f32) -> [u8; 3] {
    if let Some(data) = &view.atmosphere {
        let off = [0, 1, 2].map(|c| at[c] - view.eye[c]);
        let trans = data.transmission(off);
        let shade = if data.weather[0][3] > 0.5 { data.weather[4][3] } else { 1.0 };
        let sky = data.air(normalize(off)).map(|c| c * shade);
        let sum = terms.sum();
        return [0, 1, 2].map(|c| {
            (encoded((sum[c] * trans[c] + sky[c] * (1.0 - trans[c])).min(1.0)) * cover * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        });
    }
    let weight = haze(view, at);
    let horizon = match (view.sky, view.fog) {
        (None, Some([r, g, b, _])) => [r, g, b],
        _ => view.sky.unwrap_or_default().horizon,
    };
    let sum = terms.sum();
    [0, 1, 2].map(|c| {
        let lit = encoded(sum[c].min(1.0));
        let hazed = lit * (1.0 - weight) + horizon[c] * weight;
        (hazed * cover * 255.0).round().clamp(0.0, 255.0) as u8
    })
}
