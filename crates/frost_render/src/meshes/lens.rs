//! The orthographic lens used by the editor and an explicit flat eye.

/// How far past its near plane an eye with no perspective and no far plane sees: depth
/// needs an end to be measured against.
const FLAT_FAR: f64 = 10_000.0;

/// A lens with no perspective that shows `tall` units of the world from the bottom of
/// the picture to its top, at `aspect`, from `near` to `far`, with depth reversed as
/// [`frost_core::Mat4::lens`] has it: 1 at `near`, 0 at `far`.
pub(super) fn flat_lens(tall: f64, aspect: f64, near: f64, far: f64) -> [f64; 16] {
    let far = if far > near { far } else { near + FLAT_FAR };
    let half = tall.max(1e-6) / 2.0;
    let mut out = [0.0; 16];
    out[0] = 1.0 / (half * aspect.max(1e-6));
    out[5] = 1.0 / half;
    out[10] = 1.0 / (far - near);
    out[14] = far / (far - near);
    out[15] = 1.0;
    out
}
