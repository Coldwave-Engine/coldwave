//! What a 3D world is seen with in place of its camera's lens: an explicit eye, and the
//! orthographic lens the editor and a flat eye use; and what the `Camera`'s lens has in focus.

use frost_core::Place;

/// A place a 3D game is looked at from in place of its `Camera`: what an editor that
/// looks around a game draws and picks through ([`crate::Renderer::look_from`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// Where it is, in the world.
    pub at: [f64; 3],
    /// How it is turned, a quaternion one long: it looks along its own -z, its up its +y.
    pub turn: [f64; 4],
    /// Degrees from the bottom of the picture to its top; None: the game camera's.
    pub fov: Option<f32>,
    /// The near plane's distance; None: the game camera's.
    pub near: Option<f32>,
    /// The far plane's, 0 for none; None: the game camera's.
    pub far: Option<f32>,
    /// With no perspective: how much of the world the picture shows from its bottom to
    /// its top, in world units, in place of `fov`. With no far plane it sees
    /// 10,000 units past its near one.
    pub ortho: Option<f32>,
    /// How far the picture is moved aside, in clip space across and up: a part of a pixel,
    /// as `frost_gfx::steady::jitter` places it, for a film's moments (`frost film`). Every
    /// point lands that far aside, near or far. `[0.0, 0.0]`: not moved.
    pub shift: [f32; 2],
}

/// The widest `Camera.blur` drawn: twice as far as a disc's radius goes (`focused.rs` in the
/// graphics crate).
const WIDEST: f32 = 0.06;

/// The lens of a camera at `eye` with these `blur` and `focus`, or in focus where the thing it
/// follows is (`on`): how far ahead that is, along the way the camera looks, and the blur. None
/// when all is sharp: no blur, no focus, or it is not ahead of the camera.
pub(super) fn in_focus(blur: f32, focus: f32, on: Option<[f64; 3]>, eye: &Place) -> Option<[f32; 2]> {
    let way = frost_core::quat::rotate(eye.turn, [0.0, 0.0, -1.0]);
    let ahead = |at: [f64; 3]| (0..3).map(|k| (at[k] - eye.at[k]) * way[k]).sum::<f64>() as f32;
    let focus = on.map_or(focus, ahead);
    (blur > 0.0 && focus > 0.0 && focus.is_finite()).then_some([focus, blur.min(WIDEST)])
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lens_is_in_focus_as_far_ahead_as_the_thing_it_follows_and_none_where_nothing_is() {
        // Turned a quarter to the left it looks along -x.
        let eye =
            Place { at: [1.0, 2.0, 3.0], turn: frost_core::quat::turn(90.0, 0.0, 0.0), ..Place::ORIGIN };
        let on = in_focus(0.01, 0.0, Some([-4.0, 0.0, 9.0]), &eye).unwrap();
        assert!((on[0] - 5.0).abs() < 1e-5 && on[1] == 0.01, "ahead, not away: {on:?}");
        assert_eq!(in_focus(0.5, 3.0, None, &eye), Some([3.0, WIDEST]));
        for (blur, focus, on) in [
            (0.0, 3.0, None),
            (0.01, 0.0, None),
            (0.01, 3.0, Some([4.0, 0.0, 3.0])),
            (f32::NAN, 3.0, None),
            (0.01, f32::NAN, None),
            (0.01, f32::INFINITY, None),
        ] {
            assert_eq!(in_focus(blur, focus, on, &eye), None, "{blur} {focus} {on:?}");
        }
    }
}
