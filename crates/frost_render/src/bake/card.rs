//! Live light on the card (`live.rs`, `frost_gfx`'s `relight.rs` and `relight.wgsl`): the
//! words the card traces from, made of the bake's own tree, light tree and grid, so the card
//! runs the processor's tracer ray for ray where the backend has compute.
//!
//! The scene's words are made once (its still meshes do not change), with each moving
//! thing's shape appended as a tree of its own, in its own space, the first time it is seen:
//! a moving thing is then its shape and its rows each frame, not its triangles. The frame's
//! words are its light, the rays (each with the sky's light along it, worked out here as the
//! processor does), the grids' heads and the moving things. A step's words are its probes.

use std::collections::HashMap;
use std::sync::Arc;

use frost_gfx::relight::{frame, scene, STEP_HEAD};
use frost_gfx::Baked;

use super::bvh::Bvh;
use super::glow::sequence;
use super::live::Lighting;
use super::round::{Mode, Step};
use super::stands::Outdoors;
use super::trace::{facing, probe_shift, stop, Built, Tracer};
use super::{short_of, Scene, Surface};

/// A moving thing as the card traces it: its shape (the mesh it is drawn with, whose
/// triangles in its own space make one tree, `Card::shape`), its place in the world as the
/// rows of its matrix, and its surface.
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    /// The mesh it is drawn with.
    pub mesh: u32,
    /// Its own space to the world: three rows of four.
    pub rows: [[f32; 4]; 3],
    /// What it gives back and gives of its own.
    pub surface: Surface,
}

/// The scene's words as the card holds them, and where each moving shape's tree is in them.
pub(super) struct Card {
    pub(super) scene: Arc<Vec<u32>>,
    shapes: HashMap<u32, (u32, u32)>,
}

impl Card {
    /// The words of `scene`'s still meshes (`built`, the bake's tree of them) and of the
    /// closed fill of `baked`'s grids.
    pub(super) fn new(scene: &Scene, built: &Built, baked: &Baked) -> Self {
        let mut out = vec![0u32; scene::HEAD];
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<u32>>();
        let leaves: Vec<u32> = match &built.glowing {
            Some(glowing) => {
                let (nodes, tris, leaf_of) = glowing.put(&mut out);
                out[scene::GLOWS] = glowing.len() as u32;
                out[scene::GLOW] = nodes;
                out[scene::GLOW_TRIS] = tris;
                leaf_of.to_vec()
            }
            None => vec![u32::MAX; scene.triangles.len()],
        };
        out[scene::INFO_AT] = out.len() as u32;
        for (t, corners) in scene.triangles.iter().enumerate() {
            out.extend(bits(&built.normals[t]));
            out.extend([scene.surface_of[t], leaves[t]]);
            out.extend(corners.iter().flat_map(|c| bits(c)));
        }
        out[scene::SURFACES] = out.len() as u32;
        for surface in &scene.surfaces {
            out.extend(bits(&surface.albedo));
            out.extend(bits(&surface.glow));
            out.push(u32::from(surface.double_sided));
        }
        // Grids round the eye find which of their probes are inside a wall as they go.
        let levels = if baked.eye.is_some() { Vec::new() } else { levels(baked) };
        out[scene::LEVELS] = out.len() as u32;
        out.extend(&levels);
        out[scene::CLOSED] = out.len() as u32;
        let mut at = 0;
        for level in 1..=4 {
            out[scene::LEVEL_AT + level - 1] = at;
            let these: Vec<u32> =
                (0..levels.len() as u32).filter(|&p| levels[p as usize] == level as u32).collect();
            at += these.len() as u32;
            out.extend(these);
        }
        out[scene::LEVEL_AT + 4] = at;
        if baked.seen() {
            out[scene::FACES] = out.len() as u32;
            let faces = baked.grids.iter().flat_map(|grid| grid.faces.iter()).flatten().flatten();
            out.extend(faces.map(|v| v.to_bits()));
        }
        let (nodes, tris) = built.tree.put(&mut out, &|t| t);
        out[scene::NODES] = nodes;
        out[scene::TRIS] = tris;
        if let Some(outdoors) = &scene.outdoors {
            let at = outdoors.put(&mut out);
            out[scene::OUTDOORS] = out.len() as u32;
            out.extend(at);
        }
        Self { scene: Arc::new(out), shapes: HashMap::new() }
    }

    /// Where the tree of `mesh`'s shape is in the scene's words: made of `triangles` (in its
    /// own space) and appended the first time it is asked for.
    pub(super) fn shape(&mut self, mesh: u32, triangles: impl FnOnce() -> Vec<[[f32; 3]; 3]>) -> (u32, u32) {
        if let Some(&kept) = self.shapes.get(&mesh) {
            return kept;
        }
        let tree = Bvh::new(triangles());
        let placed = tree.put(Arc::make_mut(&mut self.scene), &|t| t);
        self.shapes.insert(mesh, placed);
        placed
    }

    /// The frame's words: `lighting` as `tracer` sees it along its rays, `glows` points a
    /// probe, `baked`'s grids, each with where the device keeps its first probe among its own
    /// (`wraps`; none: the first), and the moving `things`.
    pub(super) fn frame(
        &self,
        tracer: &Tracer<'_>,
        lighting: &Lighting,
        (baked, wraps): (&Baked, &[[u32; 3]]),
        things: &[(Instance, (u32, u32))],
    ) -> Vec<u32> {
        let mut out = vec![0u32; frame::START];
        let put = |out: &mut Vec<u32>, at: usize, v: &[f32]| {
            v.iter().enumerate().for_each(|(k, x)| out[at + k] = x.to_bits());
        };
        put(&mut out, frame::AMBIENT, &lighting.ambient);
        put(&mut out, frame::SUN, &lighting.sun.0);
        put(&mut out, frame::SUN_COLOR, &lighting.sun.1);
        out[frame::LIGHTS] = lighting.lights.len() as u32;
        out[frame::RAYS] = tracer.directions.len() as u32;
        out[frame::GLOWS] = tracer.glows;
        out[frame::GRIDS] = baked.grids.len() as u32;
        out[frame::INSTANCES] = things.len() as u32;
        out[frame::SLAB] = baked.grids.iter().map(|grid| grid.counts[1]).max().unwrap_or(1);
        if let Some(sky) = &lighting.sky {
            out[frame::SKY] = 1;
            for i in 0..9 {
                let blended: [f32; 3] = std::array::from_fn(|c| {
                    sky.previous_sh[i][c] * (1.0 - sky.blend) + sky.sh[i][c] * sky.blend
                });
                put(&mut out, frame::SH + 3 * i, &blended);
            }
        }
        let mut whole = [0.0f64; 6];
        let mut rays = Vec::with_capacity(tracer.directions.len() * 6);
        for d in &tracer.directions {
            let dir = d.map(|v| v as f32);
            let seen = tracer.sky_seen(dir);
            let bright = f64::from(0.2126 * seen[0] + 0.7152 * seen[1] + 0.0722 * seen[2]);
            whole.iter_mut().zip(facing(dir)).for_each(|(s, f)| *s += bright * f);
            rays.extend(dir.iter().chain(&seen).map(|v| v.to_bits()));
        }
        put(&mut out, frame::WHOLE, &whole.map(|v| v as f32));
        let mut first = 0u32;
        let mut deep = 0u32;
        for (g, grid) in baked.grids.iter().enumerate() {
            let h = frame::HEADS + frame::HEAD * g;
            put(&mut out, h, &grid.origin);
            put(&mut out, h + 3, &[grid.spacing]);
            out[h + 4..h + 7].copy_from_slice(&grid.counts);
            out[h + 7] = first;
            out[h + 8] = deep;
            out[h + 9..h + 12].copy_from_slice(wraps.get(g).unwrap_or(&[0; 3]));
            first += grid.probes.len() as u32;
            deep += grid.counts[2];
        }
        out[frame::LIGHTS_AT] = out.len() as u32;
        for light in &lighting.lights {
            out.extend(light.at.iter().chain([&light.range]).chain(&light.color).map(|v| v.to_bits()));
            let (aim, inner, outer) = light.cone.unwrap_or(([0.0; 3], 0.0, 0.0));
            out.push(u32::from(light.cone.is_some()));
            out.extend(aim.iter().chain([&inner, &outer, &short_of(light)]).map(|v| v.to_bits()));
        }
        out[frame::RAYS_AT] = out.len() as u32;
        out.extend(rays);
        out[frame::GLOWS_AT] = out.len() as u32;
        for i in 0..tracer.glows {
            out.extend(sequence(i).map(|v| (v as f32).to_bits()));
        }
        out[frame::INSTANCES_AT] = out.len() as u32;
        for (thing, (nodes, tris)) in things {
            out.extend(inverse(thing.rows).iter().flatten().map(|v| v.to_bits()));
            out.extend(thing.rows.iter().flatten().map(|v| v.to_bits()));
            out.extend([*nodes, *tris]);
            let s = thing.surface;
            out.extend(s.albedo.iter().chain(&s.glow).map(|v| v.to_bits()));
            out.push(u32::from(s.double_sided));
        }
        if tracer.scene.outdoors.is_some() {
            out[frame::STOPS_AT] = out.len() as u32;
            out.extend((0..tracer.directions.len()).map(|r| stop(r).to_bits()));
        }
        if let Some(eye) = baked.eye {
            out[frame::EYE_AT] = out.len() as u32;
            out.extend(eye.map(f32::to_bits));
        }
        out
    }
}

/// The words of a step of light round the eye (`round.rs`): its mode, its grid and its probes,
/// eight words each: its number, the shift of its points on the glowing surfaces, where it
/// sees from and how deep in leaves its rays begin to meet them. The grid's picture is laid, and probes borrow, with no ray: no probe is traced.
pub(super) fn round_step(step: &Step, outdoors: &Outdoors) -> Vec<u32> {
    let mut out = vec![0u32; STEP_HEAD];
    let traces = matches!(step.mode, Mode::First | Mode::Again);
    out[0] = if traces { step.probes.len() as u32 } else { 0 };
    (out[1], out[2], out[3]) = (step.mode as u32, step.grid as u32, step.probes.len() as u32);
    for &(number, at) in &step.probes {
        out.push(number as u32);
        out.extend(probe_shift(number).map(|v| (v as f32).to_bits()));
        out.extend(at.map(f32::to_bits));
        out.push(outdoors.fringe(at).to_bits());
    }
    out
}

/// A step's words: its probes, each by its place in the list of every grid's probes, with
/// the shift of its points on the glowing surfaces.
pub(super) fn step(baked: &Baked, taken: &[(usize, usize)]) -> Vec<u32> {
    let first: Vec<usize> =
        baked.grids.iter().scan(0, |n, grid| Some(std::mem::replace(n, *n + grid.probes.len()))).collect();
    let mut out = vec![0u32; STEP_HEAD];
    out[0] = taken.len() as u32;
    for &(g, i) in taken {
        let p = first[g] + i;
        out.push(p as u32);
        out.extend(probe_shift(p).map(|v| (v as f32).to_bits()));
    }
    out
}

/// Each probe's round of the closed fill (`fill_closed`): 0 open, then the round it is
/// filled in, 5 for one no round reaches.
fn levels(baked: &Baked) -> Vec<u32> {
    let mut out = Vec::with_capacity(baked.probes());
    for grid in &baked.grids {
        let [cx, cy, cz] = grid.counts.map(|c| c as i64);
        let mut level: Vec<u32> = grid.probes.iter().map(|p| if p.open { 0 } else { 5 }).collect();
        for round in 1..=4u32 {
            let reached: Vec<usize> = (0..level.len())
                .filter(|&i| level[i] == 5)
                .filter(|&i| {
                    let (x, y, z) = (i as i64 % cx, i as i64 / cx % cy, i as i64 / (cx * cy));
                    (-1..=1).any(|dz| {
                        (-1..=1).any(|dy| {
                            (-1..=1).any(|dx| {
                                let (a, b, c) = (x + dx, y + dy, z + dz);
                                (0..cx).contains(&a)
                                    && (0..cy).contains(&b)
                                    && (0..cz).contains(&c)
                                    && level[(a + cx * (b + cy * c)) as usize] < round
                            })
                        })
                    })
                })
                .collect();
            reached.into_iter().for_each(|i| level[i] = round);
        }
        out.extend(level);
    }
    out
}

/// The rows of the world to a thing's own space, of `rows` its own space to the world.
pub(super) fn inverse(rows: [[f32; 4]; 3]) -> [[f32; 4]; 3] {
    let m = rows.map(|row| row.map(f64::from));
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-30 {
        return [[0.0; 4]; 3];
    }
    let c = |r: usize, k: usize| {
        let (r1, r2, k1, k2) = ((r + 1) % 3, (r + 2) % 3, (k + 1) % 3, (k + 2) % 3);
        m[r1][k1] * m[r2][k2] - m[r1][k2] * m[r2][k1]
    };
    // The inverse of the turn and scale is the adjugate over the determinant: its row k
    // column r is the cofactor of row r column k.
    std::array::from_fn(|k| {
        let t: f64 = (0..3).map(|r| c(r, k) / det * m[r][3]).sum();
        [(c(0, k) / det) as f32, (c(1, k) / det) as f32, (c(2, k) / det) as f32, -t as f32]
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn rows_and_their_inverse_put_a_point_back() {
        let rows = [[0.0, -2.0, 0.0, 1.0], [2.0, 0.0, 0.0, -3.0], [0.0, 0.0, 0.5, 4.0]];
        let back = super::inverse(rows);
        let apply = |m: [[f32; 4]; 3], p: [f32; 3]| m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]);
        let p = [0.3, -1.2, 2.5];
        let q = apply(back, apply(rows, p));
        assert!((0..3).all(|k| (q[k] - p[k]).abs() < 1e-5), "{q:?}");
    }
}
