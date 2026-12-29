//! Shadows from the point and spot lights besides the one spot with a map of its own:
//! which of the frame's lights get room in the shadow atlas, where, and what each mesh
//! is drawn into.
//!
//! The atlas is [`ATLAS_SIDE`] square on every device, in sixteen squares of 512 in four
//! blocks of four. A point light takes six squares (its six faces, +x, -x, +y, -y, +z, -z,
//! filled block by block from the first); a spot a whole block of 1024, from the last, as
//! sharp as the one spot's own map. Of the drawn lights that say `shadows = true`, the
//! highest ranked (as `lamps.rs` ranks them, the lower slot on a tie) take room first;
//! one that finds none is left out, and each one in is dimmed as its rank comes near the
//! best one left out, so a shadow fades in and out rather than pops. Nothing is kept from
//! one frame to the next.

use frost_core::{Mat4, Place};
#[cfg(test)]
use frost_gfx::MeshDraw;
use frost_gfx::{LightShadow, PointLight, Shadow, ShadowFace, View3, ATLAS_FACES, ATLAS_SIDE};

/// The side of a point light's face in the atlas.
const FACE: u32 = 512;

/// Half the angle a point light's face sees, in degrees: a little over 45, so that its
/// face holds two pixels more each way than its quarter of the world, which the four
/// looks round a point read without leaving it (tan = 1 + 4 / 512).
const FACE_OUTER: f32 = 45.22378;

/// A light of the frame that asks to cast shadows into the atlas.
pub(crate) struct Want {
    /// Its place among the view's lights.
    pub index: usize,
    /// Its slot, which breaks a tie of ranks.
    pub slot: u32,
    /// How much light it gives what the eye sees (`lamps.rs`).
    pub rank: f64,
    /// A point light (six faces) or a spot (one).
    pub point: bool,
    /// Where it is and how it is turned (a spot shines along its -z).
    pub place: Place,
    /// A spot's outer angle, in degrees.
    pub outer: f32,
    /// How far it reaches.
    pub range: f32,
}

/// A perspective shadow map of `side` pixels from `place`, seeing `outer` degrees each way
/// of its -z, out to `range`: what the one spot's map is (with its own side) and each
/// face of the atlas. None for an angle not between 0 and 90 or no range.
pub(crate) fn perspective(place: &Place, outer: f32, range: f32, side: u32) -> Option<Shadow> {
    if !outer.is_finite() || outer <= 0.0 || outer >= 90.0 || !range.is_finite() || range <= 0.0 {
        return None;
    }
    // WebGL2's clip depth runs -1 to 1, so a browser's map holds a depth to about 3e-8
    // whatever it is, and a reversed perspective map puts everything far within `near`
    // of 0: with a near plane of a centimetre that was a third of a millimetre 11 units
    // out, enough to turn a comparison where a wall meets a floor. At a hundredth of the
    // range it is 3e-6 of the range at the cone's end, and the bias is the same distance
    // it was (5e-5 of the square of how far the point is).
    let near = PointLight::shadow_from(range);
    let mut lens = Mat4::lens(60.0, 1.0, near, f64::from(range));
    // Camera lenses clamp their fov; a spot must enclose its actual cone, even at
    // fractions of a degree or just below a hemisphere. quat uses the shared libm.
    let [sine, _, _, cosine] = frost_core::quat::turn(0.0, f64::from(outer) * 2.0, 0.0);
    lens[0] = cosine / sine;
    lens[5] = lens[0];
    let place = Place { scale: [1.0; 3], ..*place };
    // A pixel of the map one unit along the cone, in world units: a point is lifted a
    // pixel and a half of where it is off its surface, as the sun's map lifts it. One
    // length for the whole cone left the far floor shadowing itself in bands.
    let pixel = 2.0 * sine / cosine / f64::from(side);
    Some(Shadow {
        clip: Mat4::seen(&place, lens).0,
        lift: (1.5 * pixel) as f32,
        bias: (0.00005 * near) as f32,
    })
}

/// The turn that has a light look along each of its faces' ways, in the atlas's order:
/// +x, -x, +y, -y, +z, -z.
pub(crate) fn face_turns() -> [[f64; 4]; 6] {
    // Yaw about y, then pitch about x, in degrees.
    [(-90.0, 0.0), (90.0, 0.0), (0.0, 90.0), (0.0, -90.0), (180.0, 0.0), (0.0, 0.0)]
        .map(|(yaw, pitch)| frost_core::quat::turn(yaw, pitch, 0.0))
}

/// Gives the lights `wants` names room in the atlas of `view`, as the module says:
/// `view.light_shadows` and `view.faces`.
pub(crate) fn fill(wants: &mut [Want], view: &mut View3) {
    wants.sort_by(|a, b| b.rank.total_cmp(&a.rank).then(a.slot.cmp(&b.slot)));
    let mut free = [true; 16];
    // The squares of block `b` (2 by 2 of 512, blocks in reading order).
    let block = |b: usize| {
        let (bx, by) = (b % 2, b / 2);
        [0, 1, 2, 3].map(|k| (by * 2 + k / 2) * 4 + bx * 2 + k % 2)
    };
    let mut taken: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut left_out = None;
    for (at, want) in wants.iter().enumerate() {
        let room: Option<Vec<usize>> = if want.point {
            let squares: Vec<usize> = (0..4).flat_map(block).filter(|square| free[*square]).take(6).collect();
            (squares.len() == 6).then_some(squares)
        } else {
            (0..4)
                .rev()
                .map(block)
                .find(|squares| squares.iter().all(|square| free[*square]))
                .map(|s| s.to_vec())
        };
        match room {
            Some(squares) => {
                squares.iter().for_each(|square| free[*square] = false);
                taken.push((at, squares));
            }
            None => {
                left_out.get_or_insert(want.rank);
            }
        }
    }
    let mut face = 0;
    for (at, squares) in taken {
        let want = &wants[at];
        let strength = crate::lamps::whole(want.rank, left_out) as f32;
        let first = face;
        if want.point {
            for (turn, square) in face_turns().into_iter().zip(&squares) {
                let place = Place { turn, ..want.place };
                let Some(shadow) = perspective(&place, FACE_OUTER, want.range, FACE) else { continue };
                let at = [(*square as u32 % 4) * FACE, (*square as u32 / 4) * FACE];
                view.faces[face] = Some(ShadowFace { shadow, at, side: FACE });
                face += 1;
            }
        } else if let Some(shadow) = perspective(&want.place, want.outer, want.range, FACE * 2) {
            let corner = squares[0] as u32;
            let at = [(corner % 4) * FACE, (corner / 4) * FACE];
            view.faces[face] = Some(ShadowFace { shadow, at, side: FACE * 2 });
            face += 1;
        }
        if face > first {
            let faces = (face - first) as u32;
            view.light_shadows[want.index] = Some(LightShadow { first: first as u32, faces, strength });
        }
    }
    debug_assert!(face <= ATLAS_FACES && ATLAS_SIDE == FACE * 4);
}

/// For each of `draws`, the faces of `view`'s atlas it is drawn into, one bit a face:
/// those its ball (`ball`, by the mesh and whether it is posed: its middle and radius in
/// the mesh's own frame; a posed mesh's is the ball of its whole model's reach, as far as
/// a pose may bend it) meets once placed. A ground's tile and a mesh with no ball go into
/// every face. Empty when the view has no face.
#[cfg(test)]
pub(crate) fn casts(
    draws: &[MeshDraw],
    ball: &dyn Fn(u32, bool) -> Option<[f32; 4]>,
    view: &View3,
    out: &mut Vec<u16>,
) {
    out.clear();
    if view.faces.iter().all(Option::is_none) {
        return;
    }
    for draw in draws {
        let every = u16::MAX;
        let Some([x, y, z, r]) = ball(draw.mesh, draw.skin != 0).filter(|_| draw.tile.is_none()) else {
            out.push(every);
            continue;
        };
        let rows = draw.rows.map(|row| row.map(f64::from));
        let middle = [0, 1, 2].map(|k| {
            rows[k][0] * f64::from(x) + rows[k][1] * f64::from(y) + rows[k][2] * f64::from(z) + rows[k][3]
        });
        let stretch = (0..3)
            .map(|c| (rows[0][c] * rows[0][c] + rows[1][c] * rows[1][c] + rows[2][c] * rows[2][c]).sqrt())
            .fold(0.0, f64::max);
        let radius = f64::from(r) * stretch;
        let mut bits = 0u16;
        for (at, face) in view.faces.iter().enumerate() {
            if face.is_some_and(|face| crate::lamps::seen(middle, radius, &face.shadow.clip)) {
                bits |= 1 << at;
            }
        }
        out.push(bits);
    }
}

/// What the renderer keeps for the atlas: the faces each of the frame's meshes is drawn
/// into, and each mesh on the device's ball and its model's reach.
#[derive(Debug, Default)]
pub(crate) struct Casting {
    pub(crate) balls: Vec<Balls>,
    pub(crate) ids: Vec<(u32, u32)>,
    pub(crate) bounds: crate::visibility::Bounds,
    /// Each draw's passes ([`frost_gfx::Batch::visibility`]): every one, but the camera's
    /// alone for a part of a thing with `Mesh.cast = false`. Empty while every thing casts.
    pub(crate) visibility: Vec<u32>,
    /// By thing's slot, whether it casts no shadow: what `visibility` is made from.
    quiet: Vec<bool>,
}

/// A mesh's own ball and its model's reach, each its middle and radius in the mesh's frame.
pub(crate) type Balls = (Option<[f32; 4]>, Option<[f32; 4]>);

/// The balls of each part of a model.
pub(crate) fn balls_of(parts: &crate::Parts) -> impl Iterator<Item = Balls> + '_ {
    let reach = reach(parts);
    parts.iter().map(move |(data, _)| (ball(&data.positions), reach))
}

impl crate::Renderer {
    /// Keeps conservative world bounds. The graphics device
    /// tests each view on the GPU, or on the CPU where compute is unavailable.
    pub(crate) fn mesh_bounds(&mut self, count: usize) {
        let _span = frost_profile::span("render.bounds");
        let balls = &mut self.casting.balls;
        if balls.len() > count {
            balls.clear();
        }
        if balls.len() < count {
            // Those of the models that came since alone: a model comes after those there.
            let mut first = 0;
            for (_, parts) in &self.meshes {
                if first >= balls.len() {
                    balls.extend(balls_of(parts));
                }
                first += parts.len();
            }
        }
        let balls = &self.casting.balls;
        let ball = |mesh: u32, posed: bool| {
            balls.get(mesh as usize).and_then(|(own, reach)| if posed { *reach } else { *own })
        };
        self.casting.bounds.keep(&self.draws, ball, &self.moves);
        // What grows round the eye has a ball a patch (`scatter/grown.rs`).
        if let Some(growing) = self.solid.as_ref().map(|solid| solid.growing.borrow()) {
            for (draw, ball) in self.draws.iter().zip(&mut self.casting.bounds.packed) {
                if draw.skin >= frost_gfx::GROWN {
                    *ball = growing.ball(draw);
                }
            }
        }
        // Specks must stay in their authored order and are never frustum culled.
        let end = self.draws.len().saturating_sub(self.specks as usize);
        self.casting.bounds.packed[end..].fill([0.0, 0.0, 0.0, -1.0]);
    }

    /// Fills [`Casting::visibility`] from `Mesh.cast`, each frame, since a script may
    /// write it with nothing else changing. While every thing casts it stays empty, and
    /// the device takes every draw into every pass, as it did before the field.
    pub(crate) fn keep_casters(&mut self, world: &frost_core::World) {
        /// The bit of the camera's pass in [`frost_gfx::Batch::visibility`].
        const CAMERA: u32 = 1 << 16;
        let casting = &mut self.casting;
        casting.visibility.clear();
        let Some(solid) = &self.solid else { return };
        let casts = world.column_bool(solid.mesh, "cast").expect(crate::meshes::DECLARED);
        // A view model's things cast none either (`viewmodel.rs`).
        let held = &self.view_model;
        // A scatter's kind that casts none is told by its draws' numbers (`scatter.rs`).
        let strewn = casting.ids.iter().any(|(_, number)| !crate::scatter::casts(*number));
        // A scatter's draw may be in some of the sun's maps alone (`[lods] shadows`).
        let mapped = solid.mapped.borrow();
        if casts.iter().all(|cast| cast) && held.slots.is_empty() && !strewn && mapped.passes.is_empty() {
            return;
        }
        casting.quiet.clear();
        casting.quiet.extend_from_slice(&held.slots);
        for (entity, _) in world.entities(solid.mesh).zip(casts).filter(|(_, cast)| !*cast) {
            let slot = entity.index() as usize;
            if casting.quiet.len() <= slot {
                casting.quiet.resize(slot + 1, false);
            }
            casting.quiet[slot] = true;
        }
        let quiet = &casting.quiet;
        let passes = |&(slot, number): &(u32, u32)| {
            let quiet = quiet.get(slot as usize) == Some(&true) || !crate::scatter::casts(number);
            if quiet {
                CAMERA
            } else {
                mapped.of((slot, number))
            }
        };
        casting.visibility.extend(casting.ids.iter().map(passes));
    }

    /// Lets go of the meshes' balls when the models change.
    pub(crate) fn forget_balls(&mut self) {
        self.casting.balls.clear();
    }
}

/// The ball round a model's reach as a pose may bend it: its parts' corners' box, each way
/// half as long again about its middle, as the host poses by (`posing.rs`'s reach).
pub(crate) fn reach(parts: &crate::meshes::Parts) -> Option<[f32; 4]> {
    let corners: Vec<[f32; 3]> = parts.iter().flat_map(|(data, _)| data.positions.iter().copied()).collect();
    let [x, y, z, r] = ball(&corners)?;
    Some([x, y, z, r * 1.5])
}

/// The ball round each part's corners: their middle (halfway between the least and most
/// of each axis) and the furthest corner from it.
pub(crate) fn ball(positions: &[[f32; 3]]) -> Option<[f32; 4]> {
    let first = positions.first()?;
    let (mut low, mut high) = (*first, *first);
    for p in positions {
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    let middle = [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0);
    let far = positions
        .iter()
        .map(|p| (0..3).map(|k| (p[k] - middle[k]).powi(2)).sum::<f32>())
        .fold(0.0, f32::max)
        .sqrt();
    Some([middle[0], middle[1], middle[2], far * 1.001])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(index: usize, slot: u32, rank: f64, point: bool) -> Want {
        Want { index, slot, rank, point, place: Place::ORIGIN, outer: 30.0, range: 8.0 }
    }

    #[test]
    fn each_face_looks_its_way() {
        let ways = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        for (turn, way) in face_turns().into_iter().zip(ways) {
            let looks = frost_core::quat::rotate(turn, [0.0, 0.0, -1.0]);
            assert!((0..3).all(|k| (looks[k] - way[k]).abs() < 1e-9), "{looks:?} {way:?}");
        }
    }

    #[test]
    fn two_points_and_a_spot_fill_the_atlas_and_the_rest_are_left_out_and_fade_them() {
        let mut view = View3::default();
        let mut wants =
            vec![want(0, 5, 4.0, true), want(1, 6, 3.0, true), want(2, 7, 2.0, false), want(3, 8, 1.0, true)];
        fill(&mut wants, &mut view);
        let shadows: Vec<_> = view.light_shadows[..4].to_vec();
        assert_eq!(shadows[0].map(|s| (s.first, s.faces)), Some((0, 6)));
        assert_eq!(shadows[1].map(|s| (s.first, s.faces)), Some((6, 6)));
        assert_eq!(shadows[2].map(|s| (s.first, s.faces)), Some((12, 1)));
        assert_eq!(shadows[3], None, "no room for a third point");
        // The spot has the last block whole; the points the first three, never one square twice.
        assert_eq!(view.faces[12].map(|f| (f.at, f.side)), Some(([1024, 1024], 1024)));
        let mut squares: Vec<[u32; 2]> = view.faces[..12].iter().map(|f| f.unwrap().at).collect();
        squares.sort_unstable();
        squares.dedup();
        assert_eq!(squares.len(), 12);
        assert!(squares.iter().all(|at| at[0] < 1024 || at[1] < 1024));
        // Measured against the third point (rank 1): the spot at 2 is whole, all are.
        assert!(shadows[..3].iter().all(|s| s.unwrap().strength == 1.0));
        // A third point that nears the second fades the second's shadow toward nothing.
        let mut view = View3::default();
        let mut wants = vec![want(0, 5, 4.0, true), want(1, 6, 3.0, true), want(3, 8, 2.9, true)];
        fill(&mut wants, &mut view);
        let second = view.light_shadows[1].unwrap().strength;
        assert!(second < 0.2, "{second}");
    }

    #[test]
    fn a_ball_holds_every_corner_and_a_mesh_casts_only_into_faces_that_see_it() {
        let corners = [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [0.0, 1.0, 3.0]];
        let [x, y, z, r] = ball(&corners).unwrap();
        assert!(corners
            .iter()
            .all(|p| ((p[0] - x).powi(2) + (p[1] - y).powi(2) + (p[2] - z).powi(2)).sqrt() <= r));
        let mut view = View3::default();
        fill(&mut [want(0, 1, 1.0, true)], &mut view);
        let mut draw = MeshDraw {
            mesh: 0,
            rows: [[0.25, 0.0, 0.0, 3.0], [0.0, 0.25, 0.0, 0.0], [0.0, 0.0, 0.25, 0.0]],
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
        };
        // A posed one by its model's reach, 2.5 m round 3 m out: every face but -x.
        let unit = |_, posed: bool| Some([0.0, 0.0, 0.0, if posed { 10.0 } else { 1.0 }]);
        let mut bits = Vec::new();
        casts(&[draw], &unit, &view, &mut bits);
        assert_eq!(bits, [0b1], "a small thing 3 m along +x is in the +x face alone");
        draw.skin = 1;
        casts(&[draw], &unit, &view, &mut bits);
        assert!(bits[0] == 0b111101, "a posed one where its reach is: {:b}", bits[0]);
        casts(&[draw], &|_, _| None, &view, &mut bits);
        assert_eq!(bits, [u16::MAX], "one with no ball in every face");
    }
}
