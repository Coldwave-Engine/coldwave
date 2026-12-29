//! World-space bounds of the frame's draws, for the device to test each view against;
//! unknown or shader-displaced ones are always retained. And the same test here, for what need
//! not become draws at all: a scatter's cells, a thing whose level changes out of the picture.
use frost_gfx::{split, MeshDraw, View3};

/// Fewer draws than this a part are not worth a thread to bound.
const LEAST: usize = 16_384;

#[derive(Debug, Default)]
pub(crate) struct Bounds {
    /// Each draw's ball as the device tests it: negative radius for one always drawn.
    pub(crate) packed: Vec<[f32; 4]>,
    /// The same in doubles, infinite for one always drawn: what `mark` tests.
    #[cfg(test)]
    exact: Vec<[f64; 4]>,
}

impl Bounds {
    /// Keeps each of `draws`' balls: its mesh's (`ball`, by the mesh and whether it is
    /// posed) placed, grown by how far its material may move a point (`moves`, by the
    /// material's place: 0 for one with no `vertex`, infinite for one that does not say).
    pub(crate) fn keep(
        &mut self,
        draws: &[MeshDraw],
        ball: impl Fn(u32, bool) -> Option<[f32; 4]> + Sync,
        moves: &[f32],
    ) {
        let count = draws.len();
        self.packed.resize(count, [0.0, 0.0, 0.0, -1.0]);
        let size = split::size(count, split::parts(count, LEAST));
        split::each(draws.chunks(size).zip(self.packed.chunks_mut(size)), |(draws, packed)| {
            for (draw, packed) in draws.iter().zip(packed) {
                *packed = pack(bound(draw, &ball, moves));
            }
        });
        #[cfg(test)]
        {
            self.exact = draws.iter().map(|draw| bound(draw, &ball, moves)).collect();
        }
    }

    #[cfg(test)]
    pub(crate) fn mark(&self, clip: &[f32; 16], bit: u32, masks: &mut [u32]) {
        let row = |r: usize| std::array::from_fn::<_, 4, _>(|c| f64::from(clip[c * 4 + r]));
        let (x, y, z, w) = (row(0), row(1), row(2), row(3));
        let mut planes = [
            std::array::from_fn(|c| w[c] + x[c]),
            std::array::from_fn(|c| w[c] - x[c]),
            std::array::from_fn(|c| w[c] + y[c]),
            std::array::from_fn(|c| w[c] - y[c]),
            std::array::from_fn(|c| w[c] - z[c]),
            z,
        ];
        for plane in &mut planes {
            let length = plane[..3].iter().map(|x| x * x).sum::<f64>().sqrt();
            if length > 0.0 {
                for value in plane {
                    *value /= length;
                }
            }
        }
        for (i, mask) in masks.iter_mut().enumerate() {
            let [at_x, at_y, at_z, radius] = self.exact[i];
            let visible = !radius.is_finite()
                || planes.iter().all(|p| {
                    // Non-finite author data must fail open, never erase geometry.
                    let distance = p[0] * at_x + p[1] * at_y + p[2] * at_z + p[3];
                    !distance.is_finite() || distance >= -radius
                });
            if visible {
                *mask |= 1 << bit;
            }
        }
    }
}

/// The ball round `draw` in the world, its middle and radius: infinite when unknown.
fn bound(draw: &MeshDraw, ball: impl Fn(u32, bool) -> Option<[f32; 4]>, moves: &[f32]) -> [f64; 4] {
    // How far its material's `vertex` may move a point of it, in the world's units: nowhere
    // with no material or one that has no `vertex`, and no one knows how far for one that
    // does not say (`[render.materials] reach`).
    let moved = match draw.material.checked_sub(1) {
        Some(material) => moves.get(material as usize).copied().unwrap_or(f32::INFINITY),
        None => 0.0,
    };
    // An arbitrary skeleton may move any weighted corner beyond a fixed multiple of its
    // rest box. Until posed bounds are proven, fail open.
    let unbounded = draw.tile.is_some() || !moved.is_finite() || draw.skin != 0;
    let found = (!unbounded).then(|| ball(draw.mesh, draw.skin != 0)).flatten();
    let Some([x, y, z, radius]) = found else { return [0.0, 0.0, 0.0, f64::INFINITY] };
    let r = draw.rows.map(|row| row.map(f64::from));
    let centre = r.map(|row| row[0] * f64::from(x) + row[1] * f64::from(y) + row[2] * f64::from(z) + row[3]);
    // sqrt(||A||_1 * ||A||_infinity) bounds the largest singular value even when
    // nonuniformly scaled parents and rotations introduce shear.
    let one = (0..3).map(|c| (0..3).map(|r0| r[r0][c].abs()).sum::<f64>()).fold(0.0, f64::max);
    let infinity = r.iter().map(|row| row[..3].iter().map(|x| x.abs()).sum::<f64>()).fold(0.0, f64::max);
    let radius = f64::from(radius) * (one * infinity).sqrt() * 1.001 + 1e-4;
    [centre[0], centre[1], centre[2], radius + f64::from(moved)]
}

/// The ball in floats, enclosing what the conversion rounds too.
fn pack([x, y, z, radius]: [f64; 4]) -> [f32; 4] {
    if !radius.is_finite() {
        return [0.0, 0.0, 0.0, -1.0];
    }
    let centre = [x as f32, y as f32, z as f32];
    let rounding = (x - f64::from(centre[0])).abs()
        + (y - f64::from(centre[1])).abs()
        + (z - f64::from(centre[2])).abs();
    let radius = ((radius + rounding) * 1.00001 + 1e-4) as f32;
    if radius.is_finite() && centre.iter().all(|v| v.is_finite()) {
        [centre[0], centre[1], centre[2], radius]
    } else {
        [0.0, 0.0, 0.0, -1.0]
    }
}

/// The six planes of what a matrix sees (depth reversed), each made one long: a ball is out
/// of it when its middle is farther than its reach behind any (`frost_gfx`'s culling's own
/// planes and test, here for what is drawn or not before its records are written).
pub(crate) fn planes(clip: &[f32; 16]) -> [[f32; 4]; 6] {
    let row = |r: usize| std::array::from_fn::<_, 4, _>(|c| f64::from(clip[c * 4 + r]));
    let (x, y, z, w) = (row(0), row(1), row(2), row(3));
    let planes: [[f64; 4]; 6] = [
        std::array::from_fn(|c| w[c] + x[c]),
        std::array::from_fn(|c| w[c] - x[c]),
        std::array::from_fn(|c| w[c] + y[c]),
        std::array::from_fn(|c| w[c] - y[c]),
        std::array::from_fn(|c| w[c] - z[c]),
        z,
    ];
    planes.map(|p| {
        let long = p[..3].iter().map(|x| x * x).sum::<f64>().sqrt();
        // A plane with no direction holds everything.
        if long > 0.0 && long.is_finite() {
            p.map(|v| (v / long) as f32)
        } else {
            [0.0; 4]
        }
    })
}

/// Whether the ball round `middle` may be in what `planes` hold: never false for one that is
/// (a little is given for rounding).
pub(crate) fn held(planes: &[[f32; 4]; 6], middle: [f32; 3], reach: f32) -> bool {
    let give = reach + 1e-4 * (middle[0].abs() + middle[1].abs() + middle[2].abs() + reach + 1.0);
    planes.iter().all(|p| p[0] * middle[0] + p[1] * middle[1] + p[2] * middle[2] + p[3] >= -give)
}

/// The bits of the sun's maps among a draw's passes ([`frost_gfx::Batch::visibility`]): its
/// one map or nearest cascade, then each cascade past it.
pub(crate) const SUN: [u32; frost_gfx::CASCADES] = [1 << 17, 1 << 19, 1 << 20, 1 << 21];

/// What a picture sees and what its shadows are cast from: the view's planes, each shadow
/// map's (the sun's or its cascades', the spot's), and whether lamps cast too (the atlas's
/// faces, which are not gone through: a kind that casts is then drawn wherever it is).
pub(crate) struct Sight {
    pub(crate) seen: [[f32; 4]; 6],
    pub(crate) cast: Vec<[[f32; 4]; 6]>,
    /// How many of `cast` are the sun's: the first ones.
    sun: usize,
    lamps: bool,
}

impl Sight {
    pub(crate) fn of(view: &View3) -> Self {
        let mut cast: Vec<_> = view.sun_maps().map(|shadow| planes(&shadow.clip)).collect();
        let sun = cast.len();
        cast.extend(view.spot_shadow.map(|spot| planes(&spot.shadow.clip)));
        Self { seen: planes(&view.clip), cast, sun, lamps: view.faces.iter().any(Option::is_some) }
    }

    /// Whether a ball is in one of the sun's maps' views.
    pub(crate) fn casts(&self, middle: [f32; 3], reach: f32) -> bool {
        self.cast[..self.sun].iter().any(|planes| held(planes, middle, reach))
    }

    /// Whether a ball is in the picture, or, casting, in a shadow's view.
    pub(crate) fn holds(&self, middle: [f32; 3], reach: f32, casts: bool) -> bool {
        held(&self.seen, middle, reach)
            || (casts && (self.lamps || self.cast.iter().any(|planes| held(planes, middle, reach))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn draw(x: f32, z: f32) -> MeshDraw {
        MeshDraw {
            mesh: 0,
            rows: [[1.0, 0.0, 0.0, x], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, z]],
            color: frost_gfx::Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: frost_gfx::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        }
    }
    #[test]
    fn camera_and_shadow_views_keep_their_own_instances_and_unknown_bounds() {
        let mut bounds = Bounds::default();
        let mut draws = [draw(0.0, -5.0), draw(50.0, -5.0), draw(0.0, 5.0), draw(50.0, -5.0)];
        draws[3].material = 1; // A shader may move it into view.
        bounds.keep(&draws, |_, _| Some([0.0, 0.0, 0.0, 0.5]), &[f32::INFINITY]);
        let camera =
            frost_core::Mat4::seen(&frost_core::Place::ORIGIN, frost_core::Mat4::lens(90.0, 1.0, 0.1, 10.0))
                .0;
        let mut masks = [0; 4];
        bounds.mark(&camera, 16, &mut masks);
        assert_eq!(masks, [1 << 16, 0, 0, 1 << 16]);
        let light = frost_core::Place { at: [50.0, 0.0, 0.0], ..frost_core::Place::ORIGIN };
        bounds.mark(
            &frost_core::Mat4::seen(&light, frost_core::Mat4::lens(90.0, 1.0, 0.1, 10.0)).0,
            0,
            &mut masks,
        );
        assert_eq!(masks, [1 << 16, 1, 0, (1 << 16) | 1]);
        draws[1].rows[0][3] = 0.0;
        bounds.keep(&draws, |_, _| Some([0.0, 0.0, 0.0, 0.5]), &[f32::INFINITY]);
        masks.fill(0);
        bounds.mark(&camera, 16, &mut masks);
        assert_ne!(masks[1], 0, "a moved bound is refreshed");
    }
    /// A material with no `vertex` moves nothing, so its mesh is bounded as any other; one
    /// whose `vertex` says how far it reaches is bounded that much wider; one that does not
    /// say is in every view.
    #[test]
    fn a_material_s_mesh_is_bounded_by_how_far_its_vertex_may_move_it() {
        let mut bounds = Bounds::default();
        let mut draws = [draw(50.0, -5.0), draw(50.0, -5.0), draw(50.0, -5.0), draw(2.0, -1.0)];
        for (at, draw) in draws.iter_mut().enumerate() {
            draw.material = at as u32 + 1;
        }
        // Painted alone, moved up to two metres, moved no one knows how far, and moved up
        // to two metres beside the picture's edge.
        bounds.keep(&draws, |_, _| Some([0.0, 0.0, 0.0, 0.5]), &[0.0, 2.0, f32::INFINITY, 2.0]);
        let radius = |at: usize| bounds.packed[at][3];
        assert!((0.5..0.51).contains(&radius(0)) && (2.5..2.51).contains(&radius(1)), "{:?}", bounds.packed);
        assert_eq!(bounds.packed[2], [0.0, 0.0, 0.0, -1.0]);
        let camera =
            frost_core::Mat4::seen(&frost_core::Place::ORIGIN, frost_core::Mat4::lens(90.0, 1.0, 0.1, 10.0))
                .0;
        let mut masks = [0; 4];
        bounds.mark(&camera, 16, &mut masks);
        assert_eq!(masks, [0, 0, 1 << 16, 1 << 16], "far out; far out; anywhere; within its reach");
    }

    #[test]
    fn a_skin_has_no_proven_rest_bound_and_stays_in_camera_and_shadow_views() {
        let mut bounds = Bounds::default();
        let mut skin = draw(1000.0, -5.0);
        skin.skin = 1;
        bounds.keep(&[skin], |_, _| Some([0.0, 0.0, 0.0, 0.5]), &[]);
        assert_eq!(bounds.packed, [[0.0, 0.0, 0.0, -1.0]]);
        let camera =
            frost_core::Mat4::seen(&frost_core::Place::ORIGIN, frost_core::Mat4::lens(60.0, 1.0, 0.1, 100.0))
                .0;
        let mut masks = [0];
        bounds.mark(&camera, 16, &mut masks);
        bounds.mark(&camera, 17, &mut masks);
        assert_eq!(masks, [(1 << 16) | (1 << 17)]);
        skin.skin = 0;
        bounds.keep(&[skin], |_, _| Some([0.0, 0.0, 0.0, 0.5]), &[]);
        masks.fill(0);
        bounds.mark(&camera, 16, &mut masks);
        assert_eq!(masks, [0], "a newly rigid part may use its proven bound again");
    }

    #[test]
    fn shear_and_mirror_enclose_transformed_corners_and_near_plane_intersections() {
        let mut bounds = Bounds::default();
        let mut draw = draw(0.0, -0.1);
        draw.rows = [[-2.0, 3.0, 0.0, 0.0], [0.0, 0.5, 0.0, 0.0], [0.0, 0.0, 1.0, -0.1]];
        bounds.keep(&[draw], |_, _| Some([0.0, 0.0, 0.0, 1.0]), &[]);
        for p in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.6, 0.8, 0.0]] {
            let point = draw.rows.map(|r| (r[0] * p[0] + r[1] * p[1] + r[2] * p[2]) as f64);
            assert!(point.iter().map(|x| x * x).sum::<f64>().sqrt() <= bounds.exact[0][3]);
        }
        let mut masks = [0];
        bounds.mark(
            &frost_core::Mat4::seen(&frost_core::Place::ORIGIN, frost_core::Mat4::lens(60.0, 1.0, 0.1, 0.0))
                .0,
            16,
            &mut masks,
        );
        assert_ne!(masks[0], 0);
    }
}
