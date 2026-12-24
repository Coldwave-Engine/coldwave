//! The decals of a 3D game (`frost_core::decal`), drawn with the specks, before them: a mark
//! on every surface inside its box. A decal is one square, the engine's speck square or that
//! square painted with its picture, turned to the eye and as large as covers the box from
//! there, drawn before anything the box can hold (as a lying speck's is, `facing.rs`), so
//! no surface in it hides a part of it. `speck_fragment`'s `decal` finds the
//! surface behind each of its pixels (the `distance` pass), where in the box that is, and
//! paints the mark there or nothing: on a slope, a step or a rock as on the level, with no
//! pass of its own and no picture more in the mesh pass.
//!
//! What the fragment needs rides in the draw, which has no room of its own for it: the
//! box's middle where a speck's core, shade and a mesh's screen door are; its turn and its
//! width (two numbers), one over its height, how far its picture is moved; and, in whole
//! fours added to the square's uv (which the fragment takes off again), the cell of its
//! picture's sheet, how many times the picture is laid along it, and its reach in
//! sixteenths of a unit.

use frost_core::{math, quat, Eyes, Place, DECAL};
use frost_gfx::{Color, MeshDraw};

use super::{face_shift, face_size, is_effects, text_at, Shown};

/// The most times a decal's picture is laid along it, and its reach in sixteenths: what
/// rides beside a cell (below 64) in the whole fours of a uv.
const MOST: f32 = 255.0;

/// How much larger than the box's ball the square is: from as near as twice the ball's
/// radius, where the ball is seen that much wider than its middle is.
const WIDER: f64 = 1.2;

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The rows that place the square for a box about `middle` whose ball is `radius` and
/// which reaches `reach` each way along its three ways (`ways`: its length, its width and
/// up, each half the box), seen from `seen` through a lens whose near plane is `near`
/// ahead; None for one wholly behind the eye. The square is as far ahead as the box's
/// nearest corner, so nothing in the box is before it, and never nearer than twice the near plane: the nearer it is drawn, the
/// more of a float's last bits the way from it to the surface costs. Far enough off, it is
/// at the ball's middle moved toward the eye and as large as covers the ball; with the eye
/// in or near the ball, it is straight ahead and covers all the eye sees.
pub(crate) fn square(
    middle: [f64; 3],
    (radius, ways): (f64, [[f64; 3]; 3]),
    seen: &Place,
    near: f64,
) -> Option<[[f32; 4]; 3]> {
    let [right, up, ahead] =
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]].map(|v| quat::rotate(seen.turn, v));
    let off = [0, 1, 2].map(|k| middle[k] - seen.at[k]);
    let depth = dot(off, ahead);
    if depth + radius < near {
        return None;
    }
    let reach: f64 = ways.iter().map(|way| dot(*way, ahead).abs()).sum();
    let before = (depth - reach).max(2.0 * near);
    let (at, size) = match depth >= 2.0 * radius {
        true => {
            let nearer = before / depth;
            ([0, 1, 2].map(|k| seen.at[k] + off[k] * nearer), 2.0 * radius * WIDER * nearer)
        }
        false => ([0, 1, 2].map(|k| seen.at[k] + ahead[k] * before), 16.0 * before),
    };
    Some([0, 1, 2].map(|r| [right[r] * size, up[r] * size, -ahead[r] * size, at[r]].map(|n| n as f32)))
}

/// The decals of `world` as draws, each handed to `push` with its thing's slot, in the
/// order of the slots: seen from `seen`.
pub(crate) fn draws(
    eyes: &Eyes,
    shown: &Shown,
    mesh_of: &dyn Fn(&str) -> Option<(u32, u32)>,
    seen: &Place,
    mut push: impl FnMut(u32, MeshDraw),
) {
    let world = eyes.world();
    let Some(part) = world.component(DECAL).filter(|part| world.len(*part) > 0) else { return };
    let float = |field: &str| world.column_f32(part, field).unwrap_or_default();
    let [ws, hs, reaches, alphas, adds, glows, softs, us] =
        ["w", "h", "reach", "alpha", "add", "glow", "soft", "u"].map(float);
    let colors = world.column_i32(part, "color").unwrap_or_default();
    let repeats = world.column_i32(part, "repeat").unwrap_or_default();
    let words = |field: &str| world.column_str(part, field).unwrap_or(&[]);
    let (images, frames) = (words("image"), words("frame"));
    // The lens's near plane.
    let near = world
        .component("Camera")
        .zip(eyes.camera())
        .and_then(|(camera, eye)| world.column_f32(camera, "near")?.get(world.row(eye, camera)?));
    let near = f64::from(near.unwrap_or(0.1)).max(1e-3);
    let Some((plain, _)) = mesh_of("speck") else { return };
    let mut order: Vec<_> =
        world.entities(part).enumerate().map(|(row, thing)| (thing.index(), row, thing)).collect();
    order.retain(|(.., thing)| eyes.see(*thing));
    order.sort_unstable_by_key(|(slot, ..)| *slot);
    for (slot, row, thing) in order {
        let (w, h, alpha) = (ws.at(row), hs.at(row), alphas.at(row).clamp(0.0, 1.0));
        if !(w > 0.0 && h > 0.0 && alpha > 0.0) {
            continue;
        }
        let Some(place) = world.place(thing) else { continue };
        let reach = (reaches.at(row) * 16.0).round().clamp(1.0, MOST);
        let radius = f64::from(w * w / 4.0 + h * h / 4.0 + reach * reach / 256.0).sqrt();
        // Its u along the thing's own x as it lies on the level.
        let along = quat::rotate(place.turn, [1.0, 0.0, 0.0]);
        let level = math::sqrt(along[0] * along[0] + along[2] * along[2]);
        let (c, s) = if level > 1e-9 { (along[0] / level, -along[2] / level) } else { (1.0, 0.0) };
        let (half_w, half_h) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
        let ways = [
            [c * half_w, 0.0, -s * half_w],
            [s * half_h, 0.0, c * half_h],
            [0.0, f64::from(reach) / 16.0, 0.0],
        ];
        let Some(rows) = square(place.at, (radius, ways), seen, near) else { continue };
        let (image, frame) = (text_at(images, row), text_at(frames, row));
        let face = (!image.is_empty())
            .then(|| shown.known.face([image, frame, ""], 0.0, [0.0, 0.0, 1.0, 1.0]))
            .flatten();
        let painted = face.as_ref().and_then(|face| {
            let key = (face.at, face_size(face));
            let (.., name) = shown.painted.iter().find(|(at, size, _)| (*at, *size) == key)?;
            Some((mesh_of(name)?.0, face_shift(face)))
        });
        let (mesh, cell) = painted.unwrap_or((plain, [0.0; 2]));
        let repeat = (repeats.at(row) as f32).clamp(1.0, MOST);
        let hex = colors.at(row) as u32;
        let [r, g, b] = [16, 8, 0].map(|shift| (hex >> shift & 0xff) as u8);
        let at = place.at.map(|n| n as f32);
        let draw = MeshDraw {
            mesh,
            rows,
            color: Color { r, g, b, a: ((1.0 - adds.at(row).clamp(0.0, 1.0)) * 255.0).round() as u8 },
            material: 0,
            own: [
                softs.at(row).clamp(0.0, 1.0),
                if painted.is_none() { 1.0 } else { 0.0 },
                if is_effects(image) { 5.0 } else { 4.0 },
                us.at(row),
            ],
            look: [(c / f64::from(w)) as f32, (s / f64::from(w)) as f32, 1.0 / h, alpha],
            emission: [glows.at(row).max(0.0), at[0], at[1], 0.0],
            tile: None,
            skin: 0,
            dither: at[2],
            outline: MeshDraw::NO_OUTLINE,
            uv: [4.0 * (cell[0].round() + 64.0 * repeat), 4.0 * (cell[1].round() + 64.0 * reach)],
            solid: false,
            impostors: false,
        };
        push(slot, draw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EYE: Place = Place { at: [0.0, 0.0, 10.0], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };

    #[test]
    fn a_decal_s_square_is_before_its_box_and_covers_it_or_all_the_eye_sees() {
        // Ten ahead, half a unit toward the eye: nine and a half ahead, that much of the size
        // of its ball of one and a fifth more.
        let ball = (1.0, [[0.5, 0.0, 0.0], [0.0, 0.0, 0.5], [0.0, 0.5, 0.0]]);
        let [x, y, z] = square([0.0; 3], ball, &EYE, 0.1).unwrap();
        assert_eq!([x[3], y[3], z[3]], [0.0, 0.0, 0.5]);
        assert!((x[0] - 2.28).abs() < 1e-6 && (y[1] - 2.28).abs() < 1e-6, "{x:?} {y:?}");
        // Nearer than twice its radius, the eye outside it: straight ahead at its nearest
        // corner, wider than any lens.
        let [x, _, z] = square([1.0, 0.0, 8.5], ball, &EYE, 0.1).unwrap();
        assert!((z[3] - 9.0).abs() < 1e-6 && x[3] == 0.0 && (x[0] - 16.0).abs() < 1e-6, "{x:?} {z:?}");
        // The eye inside the box: twice the near plane ahead.
        let [x, _, z] = square([0.0, 0.0, 9.9], ball, &EYE, 0.1).unwrap();
        assert!((z[3] - 9.8).abs() < 1e-6 && (x[0] - 3.2).abs() < 1e-6, "{x:?} {z:?}");
        // Wholly behind the eye: not drawn.
        assert!(square([0.0, 0.0, 12.0], ball, &EYE, 0.1).is_none());
    }
}
