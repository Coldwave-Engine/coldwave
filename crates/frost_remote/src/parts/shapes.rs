//! The engine's own models: a `Mesh` whose `file` is `box`, `sphere`, `plane`, `capsule` or
//! `cylinder` draws that shape, made here as a cooked model (`frost_assets::Model`) with no
//! file, in every program alike (a player has no cook, and needs none for these). A bare
//! word with no `.glb` or `.gltf` ending was never a model the cook took, so no game that
//! loaded before means anything else by one.
//!
//! Each is one metre across about its middle, so a thing's scale sizes it as it sizes a
//! `Collider` of 1: a box 1 each way; a plane 1 by 1 lying flat, facing +y; a sphere and a
//! cylinder (upright) 1 across and 1 high; a capsule 1 across and 2 high, as a standing
//! `Collider = { shape = "capsule", w = 1, h = 2 }`. One white material (no metal, rough
//! 0.8), so `Mesh.tint` is its colour. Its circles are worked with `frost_core::quat`, whose
//! sines are `libm`'s: the same corners on every machine and in a browser.

use frost_assets::mesh::{
    flags, octahedral, AlphaMode, Level, Material, Mesh, Model, Primitive, NO_TRANSFORM, VERTEX,
};
use frost_core::quat;

/// The square a 3D game's specks are drawn as (`frost_core::specks`): one across about its
/// middle, facing +z, and unlit: drawn in its tint alone, the speck's colour.
pub(crate) const SPECK: &str = "speck";
/// The name of the material that is drawn unlit.
pub(crate) const UNLIT: &str = "unlit";

/// Puts the engine's own `speck` among the models a 3D game with specks or decals loads (one
/// that declares `Emitter` or `Decal`): it draws its specks and its decals as it, a square
/// that faces the camera, made and not read, so an emitter a script makes later draws too.
pub(crate) fn with_speck(world: &frost_core::World, names: &mut Vec<String>) {
    let three = world.component("Transform").is_some_and(|t| world.field(t, "qw").is_some());
    let speckled =
        [frost_core::EMITTER, frost_core::DECAL].iter().any(|part| world.component(part).is_some());
    if three && speckled && !names.iter().any(|known| known == SPECK) {
        names.push(SPECK.to_owned());
    }
}

impl super::Painter {
    /// The models the game loaded: the engine's own speck square, that square painted
    /// with a speck's picture (`frost_render`'s `specks.rs`) and a ribbon's mesh are no file
    /// of it, nor is a level of detail a model was cooked with (`levels.rs`) or the squares
    /// its far pictures are drawn on (`frost_render`'s `far.rs`).
    pub(crate) fn game_models(&self) -> Vec<String> {
        let mut names = self.renderer.model_names();
        let within = super::levels::WITHIN;
        names.retain(|name| {
            let made = ["speck ", "ribbon ", within].iter().any(|start| name.starts_with(start));
            name != SPECK && !made && !name.contains("#far")
        });
        names
    }
}

/// Sides round a circle, and rings from a pole to the equator.
const ROUND: u32 = 24;
const RINGS: u32 = 8;

/// The shape a `Mesh.file` names, or None for a file.
pub(crate) fn shape(name: &str) -> Option<Model> {
    let mut made = Made::default();
    match name {
        "box" => made.cube(),
        "plane" => made
            .quad([0.0, 1.0, 0.0], [[-0.5, 0.0, 0.5], [0.5, 0.0, 0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, -0.5]]),
        SPECK => made
            .quad([0.0, 0.0, 1.0], [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]]),
        "sphere" => made.round(0.0, 0.0),
        "cylinder" => made.drum(0.5),
        "capsule" => {
            made.round(0.5, -0.5);
            made.drum_side(0.5);
        }
        _ => return None,
    }
    Some(made.model(name))
}

/// Corners and triangles as they are made.
#[derive(Default)]
struct Made {
    corners: Vec<([f32; 3], [f32; 3], [f32; 2])>,
    indices: Vec<u32>,
}

/// Where a direction of `yaw` degrees about +y from +z and `pitch` degrees up points.
fn way(yaw: f64, pitch: f64) -> [f64; 3] {
    quat::rotate(quat::turn(yaw, -pitch, 0.0), [0.0, 0.0, 1.0])
}

fn f32s(v: [f64; 3]) -> [f32; 3] {
    v.map(|n| n as f32)
}

impl Made {
    fn corner(&mut self, at: [f64; 3], normal: [f64; 3], uv: [f64; 2]) -> u32 {
        self.corners.push((f32s(at), f32s(normal), [uv[0] as f32, uv[1] as f32]));
        self.corners.len() as u32 - 1
    }

    /// A triangle, turned so that it is anticlockwise seen from the side its corners'
    /// normals point to: what the renderer draws as its front.
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        let at = |k: u32| self.corners[k as usize].0.map(f64::from);
        let (pa, pb, pc) = (at(a), at(b), at(c));
        let (u, v) = ([0, 1, 2].map(|i| pb[i] - pa[i]), [0, 1, 2].map(|i| pc[i] - pa[i]));
        let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let normal = [0, 1, 2]
            .map(|i| [a, b, c].iter().map(|k| f64::from(self.corners[*k as usize].1[i])).sum::<f64>());
        let facing: f64 = (0..3).map(|i| cross[i] * normal[i]).sum();
        match facing < 0.0 {
            true => self.indices.extend([a, c, b]),
            false => self.indices.extend([a, b, c]),
        }
    }

    /// Four corners anticlockwise seen from the side `normal` points to.
    fn quad(&mut self, normal: [f64; 3], corners: [[f64; 3]; 4]) {
        let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        let at: Vec<u32> = (0..4).map(|k| self.corner(corners[k], normal, uv[k])).collect();
        self.tri(at[0], at[1], at[2]);
        self.tri(at[0], at[2], at[3]);
    }

    fn cube(&mut self) {
        let h = 0.5;
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut normal = [0.0; 3];
                normal[axis] = side;
                let point = |a: f64, b: f64| {
                    let mut p = [0.0; 3];
                    (p[axis], p[u], p[v]) = (side * h, a * h, b * h);
                    p
                };
                let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                self.quad(normal, square.map(|(a, b)| point(a, b)));
            }
        }
    }

    /// A ring of corners at height `y`, `radius` out, each with its own normal.
    fn ring(&mut self, y: f64, radius: f64, normal_pitch: f64, centre: f64, v: f64) -> Vec<u32> {
        (0..=ROUND)
            .map(|k| {
                let yaw = 360.0 * f64::from(k) / f64::from(ROUND);
                let normal = way(yaw, normal_pitch);
                let flat = way(yaw, 0.0);
                let at = [flat[0] * radius, y + centre, flat[2] * radius];
                self.corner(at, normal, [f64::from(k) / f64::from(ROUND), v])
            })
            .collect()
    }

    /// Joins two rings with quads facing out, the lower first.
    fn band(&mut self, lower: &[u32], upper: &[u32]) {
        for k in 0..ROUND as usize {
            let (a, b, c, d) = (lower[k], lower[k + 1], upper[k + 1], upper[k]);
            self.tri(a, b, c);
            self.tri(a, c, d);
        }
    }

    /// A sphere of radius 0.5: its lower half about `down` and its upper about `up` (both
    /// 0: a sphere; apart: a capsule's ends, which its side joins).
    fn round(&mut self, up: f64, down: f64) {
        let at = |this: &mut Self, ring: u32, centre: f64| {
            let pitch = -90.0 + 180.0 * f64::from(ring) / f64::from(2 * RINGS);
            let w = way(0.0, pitch);
            let v = 1.0 - f64::from(ring) / f64::from(2 * RINGS);
            this.ring(0.5 * w[1], 0.5 * (w[0] * w[0] + w[2] * w[2]).sqrt(), pitch, centre, v)
        };
        let lower: Vec<Vec<u32>> = (0..=RINGS).map(|ring| at(self, ring, down)).collect();
        let upper: Vec<Vec<u32>> = (RINGS..=2 * RINGS).map(|ring| at(self, ring, up)).collect();
        for half in [lower, upper] {
            for pair in half.windows(2) {
                self.band(&pair[0], &pair[1]);
            }
        }
    }

    /// An upright tube of radius 0.5 from -`half` to `half`.
    fn drum_side(&mut self, half: f64) {
        let lower = self.ring(-half, 0.5, 0.0, 0.0, 1.0);
        let upper = self.ring(half, 0.5, 0.0, 0.0, 0.0);
        self.band(&lower, &upper);
    }

    /// A cylinder: its side and two flat ends.
    fn drum(&mut self, half: f64) {
        self.drum_side(half);
        for (y, up) in [(half, 1.0), (-half, -1.0)] {
            let middle = self.corner([0.0, y, 0.0], [0.0, up, 0.0], [0.5, 0.5]);
            let rim: Vec<u32> = (0..=ROUND)
                .map(|k| {
                    let flat = way(360.0 * f64::from(k) / f64::from(ROUND), 0.0);
                    self.corner(
                        [flat[0] * 0.5, y, flat[2] * 0.5],
                        [0.0, up, 0.0],
                        [0.5 + flat[0] * 0.5, 0.5 + flat[2] * 0.5],
                    )
                })
                .collect();
            for k in 0..ROUND as usize {
                self.tri(middle, rim[k], rim[k + 1]);
            }
        }
    }

    fn model(self, name: &str) -> Model {
        let lit = if name == SPECK { UNLIT } else { "shape" };
        let mut vertices = Vec::with_capacity(self.corners.len() * VERTEX);
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (at, normal, uv) in &self.corners {
            for axis in 0..3 {
                min[axis] = min[axis].min(at[axis]);
                max[axis] = max[axis].max(at[axis]);
            }
            let mut bytes = [0u8; VERTEX];
            for (k, value) in at.iter().enumerate() {
                bytes[k * 4..k * 4 + 4].copy_from_slice(&value.to_le_bytes());
            }
            let [x, y] = octahedral(*normal);
            bytes[12..14].copy_from_slice(&x.to_le_bytes());
            bytes[14..16].copy_from_slice(&y.to_le_bytes());
            bytes[20..24].copy_from_slice(&uv[0].to_le_bytes());
            bytes[24..28].copy_from_slice(&uv[1].to_le_bytes());
            vertices.extend(bytes);
        }
        let middle = [0, 1, 2].map(|axis| (min[axis] + max[axis]) / 2.0);
        let radius = self
            .corners
            .iter()
            .map(|(at, ..)| (0..3).map(|axis| (at[axis] - middle[axis]).powi(2)).sum::<f32>().sqrt())
            .fold(0.0, f32::max);
        let count = self.indices.len() as u32;
        let primitive = Primitive {
            material: Some(0),
            flags: flags::NORMALS | flags::UVS,
            min,
            max,
            radius,
            vertices,
            indices: self.indices,
            levels: vec![Level { first: 0, count, error: 0.0 }],
            left_out: 0,
            extras: Vec::new(),
            seams: Vec::new(),
            shapes: Vec::new(),
        };
        // Its hard edges (a box's, a drum's rims) smoothed for an outline, as the cook does.
        let mut mesh = Mesh { name: name.to_owned(), primitives: vec![primitive] };
        frost_assets::hull::seams(&mut mesh);
        let material = Material {
            name: lit.to_owned(),
            base_colour: [1.0; 4],
            metallic: 0.0,
            roughness: 0.8,
            emissive: [0.0; 3],
            emissive_strength: 1.0,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            alpha_cutoff: 0.5,
            alpha_mode: AlphaMode::Opaque,
            double_sided: false,
            samplers: [[10497, 10497, 9729, 9987]; 5],
            pictures: [None; 5],
            uv: NO_TRANSFORM,
        };
        Model { meshes: vec![mesh], materials: vec![material], images: Vec::new(), rig: None }
    }
}
