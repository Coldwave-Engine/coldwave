//! A cooked model (`frost_assets::Model`, VMSH 1) as the renderer draws it: every mesh of
//! the model and every primitive of each at its whole level, in parts, one a base colour
//! picture, each a list of corners and triangles. Each corner's colour is its `COLOR_0`
//! (white when it has none) times its material's base colour, in linear light, written as
//! sRGB bytes; a part's picture (inside the model, cooked; or beside it, by its path)
//! multiplies it. The material's normal, metal-roughness, occlusion and emissive pictures
//! and the further streams wait for the lit body. A program with the cook cooks the model;
//! a player reads the one `frost export` cooked for it, `NAME.vmsh`.

use std::path::Path;

use frost_assets::mesh::{flags, from_octahedral, Primitive, VERTEX};
use frost_assets::Model;
use frost_core::srgb_byte;
use frost_render::MeshData;

use crate::error::RemoteError;

/// The renderer's mesh for `model`, all of it in one: what has no pictures to tell apart.
/// glTF enums stay in the asset; the renderer receives backend-independent choices.
fn sampler([u, v, mag, min]: [u32; 4]) -> frost_gfx::Sampler {
    use frost_gfx::{
        Filter::{Linear, Nearest},
        Sampler, Wrap,
    };
    let wrap = |v| match v {
        33071 => Wrap::Clamp,
        33648 => Wrap::Mirror,
        _ => Wrap::Repeat,
    };
    Sampler {
        wrap: [wrap(u), wrap(v)],
        mag: if mag == 9728 { Nearest } else { Linear },
        min: if [9728, 9984, 9986].contains(&min) { Nearest } else { Linear },
        mip: match min {
            9728 | 9729 => None,
            9984 | 9985 => Some(Nearest),
            _ => Some(Linear),
        },
    }
}

#[cfg(test)]
pub(crate) fn mesh_data(model: &Model) -> MeshData {
    let mut data = MeshData::default();
    for (part, _, _) in parts(model) {
        let first = data.positions.len() as u32;
        data.indices.extend(part.indices.iter().map(|index| first + index));
        data.positions.extend(part.positions);
        data.normals.extend(part.normals);
        data.colors.extend(part.colors);
        data.uvs.extend(part.uvs);
        data.tangents.extend(part.tangents);
    }
    data
}

/// A run of a part's triangles: the first of its indices in the part, and the mesh of
/// the model and the primitive of that mesh they came from.
pub(crate) type Run = (u32, u32, u32);

/// What a part of a model is called in its file: its material, and where each run of
/// its triangles came from, by the mesh's name and the primitive's place in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Named {
    material: Option<String>,
    runs: Vec<(u32, String, u32)>,
}

impl Named {
    /// Its material's name, if it has one.
    #[cfg(feature = "protocol")]
    pub(crate) fn material(&self) -> Option<String> {
        self.material.clone()
    }
}

/// The part of a model a ray meets first.
#[cfg(feature = "protocol")]
pub(crate) struct Met<'a> {
    /// The part's place among the model's parts, as they are drawn.
    pub part: usize,
    /// The mesh the triangle met came from, and the primitive's place in it.
    pub mesh: &'a str,
    pub primitive: u32,
    /// Its material's name; None for a primitive with no material.
    pub material: Option<&'a str>,
    /// The triangle's place among its primitive's.
    pub triangle: u32,
    /// Its three corners in the part.
    pub corners: [u32; 3],
    /// How much of each corner the point met is: what the device mixes their normals and
    /// colours by there.
    pub weights: [f64; 3],
    /// Whether its material draws nothing under an alpha (glTF's mask), which the ray
    /// does not look at: the triangle may be cut out at the point.
    pub masked: bool,
    /// How far along the ray, as a multiple of its direction.
    pub along: f64,
}

/// Where a ray meets a triangle, as a multiple of its direction, whichever way the
/// triangle faces; None when it misses, runs along it, or meets it behind its start.
#[cfg(feature = "protocol")]
pub(crate) fn triangle(from: [f64; 3], along: [f64; 3], three: [[f64; 3]; 3]) -> Option<f64> {
    met_at(from, along, three).map(|(t, _)| t)
}

/// [`triangle`], and how much of each corner the point met is.
#[cfg(feature = "protocol")]
pub(crate) fn met_at(from: [f64; 3], along: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> Option<(f64, [f64; 3])> {
    let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let cross = |p: [f64; 3], q: [f64; 3]| {
        [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]]
    };
    let (ab, ac) = (sub(b, a), sub(c, a));
    let p = cross(along, ac);
    let det = dot(ab, p);
    if det == 0.0 {
        return None;
    }
    let s = sub(from, a);
    let u = dot(s, p) / det;
    let q = cross(s, ab);
    let v = dot(along, q) / det;
    let t = dot(ac, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t >= 0.0).then_some((t, [1.0 - u - v, u, v]))
}

/// The renderer's parts for `model`: the primitives of one material together (its place
/// in the model's `materials`, or none), in the order they first come, each with the
/// runs of its triangles by the mesh and primitive they came from.
pub(crate) fn parts(model: &Model) -> Vec<(MeshData, Option<u32>, Vec<Run>)> {
    parts_with(model, &mut |_, _, _, _| {}, None)
}

/// How a picture of a model posed (`studio.rs`) moves the corners of one of its meshes
/// from where the cook placed them at rest: all by one matrix (a mesh its node moves), or
/// each by its joints (a skinned mesh: `undo` takes a corner back from where the cook
/// placed it, `Rig::placed`, and each joint's matrix takes it from there to the pose).
#[cfg(feature = "protocol")]
pub(crate) enum Moved {
    Rigid([f32; 16]),
    Skinned { undo: [f32; 16], joints: Vec<[f32; 16]> },
}

/// How each mesh of a model with `rig` is moved from `rest` (its nodes' places as the cook
/// placed it) to `posed` (theirs now): by its node, or a skinned one by its joints.
#[cfg(feature = "protocol")]
pub(crate) fn moves<'a>(
    rig: &'a frost_assets::rig::Rig,
    rest: &'a [[f32; 16]],
    posed: &'a [[f32; 16]],
) -> impl Fn(u32) -> Option<Moved> + 'a {
    use frost_assets::rig::{inverse, multiply};
    move |mesh| {
        let drawn = rig.drawn.get(mesh as usize)?;
        let node = drawn.node?;
        let undo = inverse(&rig.placed(mesh as usize, rest)?)?;
        match drawn.skin {
            Some(skin) => Some(Moved::Skinned { undo, joints: rig.joints(skin, posed) }),
            None => Some(Moved::Rigid(multiply(posed.get(node)?, &undo))),
        }
    }
}

/// [`parts`], each mesh of the model (by its place in it) moved as `moved` says: as the
/// cook placed it where it says None; its corners first moved by its shapes, each by its
/// weight of `weights`.
#[cfg(feature = "protocol")]
pub(crate) fn parts_moved(
    model: &Model,
    moved: &dyn Fn(u32) -> Option<Moved>,
    weights: &[f32],
) -> Vec<(MeshData, Option<u32>, Vec<Run>)> {
    let moves: Vec<Option<Moved>> = (0..model.meshes.len() as u32).map(moved).collect();
    // Those the device draws, so what a tool says stands is what is seen.
    let shown = frost_gfx::shapes_shown(weights);
    let mut moving = |mesh: u32, primitive: &Primitive, data: &mut MeshData, first: usize| {
        for moves in &primitive.shapes {
            let weight = shown.iter().find(|(shape, _)| *shape == moves.shape as usize);
            let Some((_, weight)) = weight.copied() else { continue };
            for (corner, place, normal) in moves.each() {
                let at = first + corner as usize;
                data.positions[at] = std::array::from_fn(|c| data.positions[at][c] + place[c] * weight);
                data.normals[at] = std::array::from_fn(|c| data.normals[at][c] + normal[c] * weight);
            }
        }
        if let Some(moved) = &moves[mesh as usize] {
            move_corners(primitive, moved, data, first);
        }
    };
    parts_with(model, &mut moving, None)
}

/// [`parts`], each corner with the joints and weights `plan` gives it (`skins.rs`): what
/// the device bends a posed thing's model by.
pub(crate) fn parts_skinned(
    model: &Model,
    plan: &super::skins::Plan,
) -> Vec<(MeshData, Option<u32>, Vec<Run>)> {
    parts_with(model, &mut |_, _, _, _| {}, Some(plan))
}

/// [`parts`], each primitive's corners (of the model's mesh, from the corner given) handed
/// to `moved` once they are added, and given the joints and weights `plan` says.
fn parts_with(
    model: &Model,
    moved: &mut dyn FnMut(u32, &Primitive, &mut MeshData, usize),
    plan: Option<&super::skins::Plan>,
) -> Vec<(MeshData, Option<u32>, Vec<Run>)> {
    let mut parts: Vec<(MeshData, Option<u32>, Vec<Run>)> = Vec::new();
    let primitives = model.meshes.iter().enumerate().flat_map(|(mesh, of)| {
        of.primitives.iter().enumerate().map(move |(at, primitive)| ((mesh as u32, at as u32), primitive))
    });
    for ((mesh, place), primitive) in primitives {
        let material = primitive.material.and_then(|at| model.materials.get(at as usize));
        let base = material.map_or([1.0; 4], |material| material.base_colour);
        let at = match parts.iter().position(|(_, known, _)| *known == primitive.material) {
            Some(at) => at,
            None => {
                parts.push((MeshData::default(), primitive.material, Vec::new()));
                parts.len() - 1
            }
        };
        let (data, _, runs) = &mut parts[at];
        runs.push((data.indices.len() as u32, mesh, place));
        let first = data.positions.len() as u32;
        add(primitive, base, data);
        // Its seams: the corners an outline pushes out along another normal than their own.
        data.seams.extend(primitive.seams.iter().map(|(at, normal)| (first + at, from_octahedral(*normal))));
        if let Some(plan) = plan {
            plan.corners(mesh, primitive, data);
            shapes(primitive, first, &mut data.shapes);
        }
        moved(mesh, primitive, data, first as usize);
        let whole = primitive.levels.first().map_or(0..primitive.indices.len(), |level| {
            level.first as usize..(level.first + level.count) as usize
        });
        data.indices.extend(primitive.indices[whole].iter().map(|index| first + index));
    }
    parts
}

/// Adds what the shapes of a model do to `primitive`'s corners, the first of them `first` of
/// its part's: each shape once a part, its corners in order as the primitives are.
fn shapes(primitive: &Primitive, first: u32, into: &mut Vec<frost_gfx::ShapeMoves>) {
    for moves in &primitive.shapes {
        let at = into.iter().position(|known| known.shape == moves.shape).unwrap_or_else(|| {
            into.push(frost_gfx::ShapeMoves { shape: moves.shape, corners: Vec::new() });
            into.len() - 1
        });
        into[at].corners.extend(moves.each().map(|(corner, place, normal)| (first + corner, place, normal)));
    }
}

/// A model's corners and its triangles, three corners each: what [`super::Painter::model_shape`]
/// gives the physics.
pub(crate) type Shape = (Vec<[f32; 3]>, Vec<[u32; 3]>);

impl super::Painter {
    /// Keeps `model` as the one `Mesh` parts call `name` (read from `file`), each part
    /// painted as its material says, with its pictures: one inside the model as it was
    /// cooked, one beside it by its path, each checked now by its header (`head` reads the
    /// first bytes of one beside it) and read whole when something is first drawn.
    pub(crate) fn keep_model(
        &mut self,
        name: &str,
        file: &Path,
        model: &Model,
        head: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<(), RemoteError> {
        let bad = |reason: String| RemoteError::Model { path: file.to_owned(), reason };
        let mut named: Vec<Option<Option<String>>> = vec![None; model.images.len()];
        let mut kept = Vec::new();
        let mut called = Vec::new();
        let mut fit = true;
        let plan = model.rig.as_ref().map(|rig| super::skins::Plan::of(rig, &rig.pose(None, 0.0)));
        let parts = match &plan {
            Some(plan) => parts_skinned(model, plan),
            None => parts(model),
        };
        for (data, material, runs) in parts {
            let material_at = material.filter(|at| (*at as usize) < model.materials.len());
            let material = material.and_then(|at| model.materials.get(at as usize));
            let from = |(first, mesh, place): Run| (first, model.meshes[mesh as usize].name.clone(), place);
            called.push(Named {
                material: material.map(|material| material.name.clone()),
                runs: runs.into_iter().map(from).collect(),
            });
            let mut picture = |slot: usize| -> Result<Option<String>, RemoteError> {
                let Some(at) = material.and_then(|material| material.pictures[slot]) else { return Ok(None) };
                let Some(image) = model.images.get(at as usize) else { return Ok(None) };
                if let Some(known) = &named[at as usize] {
                    return Ok(known.clone());
                }
                // A masked material that asks for it has its colour's levels keep its coverage.
                let kept = material.filter(|material| {
                    slot == 0 && material.alpha_mode == frost_assets::mesh::AlphaMode::Coverage
                });
                let kept = kept
                    .map_or(0, |material| (material.alpha_cutoff * 255.0).round().clamp(1.0, 255.0) as u8);
                let got = self.model_picture(name, file, (at, slot, kept), image, head).map_err(bad)?;
                named[at as usize] = Some(got.clone());
                Ok(got)
            };
            fit &= frost_gfx::shapes_fit(data.positions.len(), &data.shapes);
            let base = picture(0)?;
            let surface = picture(1)?;
            let normal = picture(2)?;
            let glow = picture(4)?;
            // The occlusion picture: the metal-roughness one again when the model packs them
            // (ORM), else its own.
            let occlusion = picture(3)?;
            let look = match material {
                None => frost_render::Look::default(),
                Some(material) => {
                    let glow_colour = material.emissive.map(|c| c * material.emissive_strength);
                    let cutoff = match material.alpha_mode {
                        // glTF draws whole what is at its cutoff or above: one of 0 cuts nothing.
                        frost_assets::mesh::AlphaMode::Mask | frost_assets::mesh::AlphaMode::Coverage => {
                            material.alpha_cutoff.max(0.0)
                        }
                        _ => 0.0,
                    };
                    frost_render::Look {
                        base,
                        normal,
                        surface,
                        occlusion: occlusion.clone(),
                        glow,
                        factors: [
                            material.metallic,
                            material.roughness,
                            material.normal_scale,
                            if occlusion.is_some() { material.occlusion_strength } else { 0.0 },
                        ],
                        // A cutoff below 0 is the engine's own unlit material: a speck.
                        glow_factor: [
                            glow_colour[0],
                            glow_colour[1],
                            glow_colour[2],
                            if name == super::shapes::SPECK && material.name == super::shapes::UNLIT {
                                -1.0
                            } else {
                                cutoff
                            },
                        ],
                        uv: material.uv,
                        double_sided: material.double_sided,
                        samplers: [0, 2, 1, 4, 3].map(|at| sampler(material.samplers[at])),
                        blend: material.alpha_mode == frost_assets::mesh::AlphaMode::Blend,
                        material: material_at.map(|at| (at, material.name.clone())),
                    }
                }
            };
            kept.push((data, look));
        }
        self.renderer.set_model(name, kept);
        // A model with a rig is kept whole beside, with its rest, for a `Pose` to move.
        self.keep_rig(name, model, plan);
        if !fit {
            let why = "its shapes (morph targets) move more corners than the device has room for, so none is drawn: export only those the game shows, or a mesh of fewer triangles";
            self.leave_shapes(name, why.to_owned());
        }
        self.named.retain(|(known, _)| known != name);
        self.named.push((name.to_owned(), called));
        // A model cooked with its coarser levels in it (a shape) is kept once more for each,
        // and drawn by them as a model with level files beside it is (`levels.rs`).
        let mut levels = [None, None];
        for level in [1, 2] {
            if let Some(coarser) = model.level(level) {
                let called = super::levels::level_name(name, level);
                self.keep_model(&called, file, &coarser, head)?;
                levels[level - 1] = Some(called);
            }
        }
        // A shape's are all here, so one saved again with none has none; a glTF file's are
        // files of their own, which this knows nothing of.
        if levels.iter().any(Option::is_some) || frost_assets::is_shape(name) {
            self.renderer.set_levels(name, levels);
        }
        Ok(())
    }

    /// Moves the model kept as `name` (from `model`) as `moved` says of each of its meshes,
    /// painted as it was: a picture of it posed (`studio.rs`). False for a model not kept.
    #[cfg(feature = "protocol")]
    pub(crate) fn pose_model(
        &mut self,
        name: &str,
        model: &Model,
        moved: &dyn Fn(u32) -> Option<Moved>,
        weights: &[f32],
    ) -> bool {
        let Some(kept) = self.renderer.model(name) else { return false };
        let looks: Vec<frost_render::Look> = kept.iter().map(|(_, look)| look.clone()).collect();
        let parts: frost_render::Parts =
            parts_moved(model, moved, weights).into_iter().map(|(data, _, _)| data).zip(looks).collect();
        self.renderer.set_model(name, parts);
        true
    }

    /// The corners of the model kept as `name`, as it stands, and its triangles, three
    /// corners each: what a 3D `Collider` of shape "mesh" or "hull" is made from. None for
    /// a model not kept.
    pub(crate) fn model_shape(&self, name: &str) -> Option<Shape> {
        let parts = self.renderer.model(name)?;
        let (mut points, mut triangles) = (Vec::new(), Vec::new());
        for (data, _) in parts {
            let first = points.len() as u32;
            points.extend_from_slice(&data.positions);
            triangles.extend(data.indices.as_chunks::<3>().0.iter().map(|three| three.map(|at| first + at)));
        }
        Some((points, triangles))
    }

    /// Every triangle of the model kept as `name`, as it is now, corner by corner.
    #[cfg(feature = "protocol")]
    pub(crate) fn model_triangles(&self, name: &str) -> Vec<[[f64; 3]; 3]> {
        let mut out = Vec::new();
        for (data, _) in self.renderer.model(name).into_iter().flatten() {
            let corner = |index: u32| data.positions.get(index as usize).map(|at| at.map(f64::from));
            for three in data.indices.as_chunks::<3>().0 {
                if let [Some(a), Some(b), Some(c)] = three.map(corner) {
                    out.push([a, b, c]);
                }
            }
        }
        out
    }

    /// The corners of the model kept as `name`, as it is now: a picture's bounds.
    #[cfg(feature = "protocol")]
    pub(crate) fn model_corners(&self, name: &str) -> impl Iterator<Item = [f32; 3]> + '_ {
        self.renderer.model(name).into_iter().flatten().flat_map(|(data, _)| data.positions.iter().copied())
    }

    /// The part of the model `Mesh` parts call `name` that a ray in the model's own frame
    /// meets first, from `from` along `along`: the nearest of its triangles, whichever
    /// way it faces, as the model stands with nothing moving its corners. None when the
    /// ray meets none of them, or for a model not kept.
    /// The view block the frame's meshes are lit with now: see [`frost_render::Renderer::frame_view`].
    #[cfg(feature = "protocol")]
    pub(crate) fn frame_view(&mut self, world: &frost_core::World) -> Option<frost_gfx::View3> {
        self.renderer.frame_view(world, self.camera)
    }

    /// The instance inputs just built by `frame_view`, including inherited material inputs.
    #[cfg(feature = "protocol")]
    pub(crate) fn drawn_instance(
        &self,
        entity: frost_core::Entity,
        part: usize,
    ) -> Option<frost_gfx::MeshDraw> {
        self.renderer.mesh_instance(entity, part)
    }

    /// One part of the model `drawn` as the renderer draws it: its corners and its look.
    #[cfg(feature = "protocol")]
    pub(crate) fn drawn_part(
        &self,
        drawn: &str,
        part: usize,
    ) -> Option<&(frost_render::MeshData, frost_render::Look)> {
        self.renderer.model(drawn)?.get(part)
    }

    /// The name of the model at `place` among the renderer's: see [`frost_render::Solid`].
    #[cfg(feature = "protocol")]
    pub(crate) fn renderer_model_called(&self, place: usize) -> Option<&str> {
        self.renderer.model_called(place)
    }

    #[cfg(feature = "protocol")]
    pub(crate) fn part_met(&self, name: &str, from: [f64; 3], along: [f64; 3]) -> Option<Met<'_>> {
        self.met_drawn(name, name, from, along)
    }

    /// Every model loaded, by the name the game calls it.
    #[cfg(feature = "protocol")]
    pub(crate) fn model_names(&self) -> impl Iterator<Item = &str> {
        self.named.iter().map(|(name, _)| name.as_str())
    }

    /// [`Self::part_met`] of the model `drawn`, the renderer's shapes a thing is drawn with
    /// (its `Mesh`'s model `file`, or a pose of it: the same parts, its corners moved).
    #[cfg(feature = "protocol")]
    pub(crate) fn met_drawn(
        &self,
        drawn: &str,
        file: &str,
        from: [f64; 3],
        along: [f64; 3],
    ) -> Option<Met<'_>> {
        let along_ray = along;
        let parts = self.renderer.model(drawn)?;
        let (_, called) = self.named.iter().find(|(known, _)| known == file)?;
        let mut nearest: Option<(f64, usize, usize)> = None;
        for (part, (data, _)) in parts.iter().enumerate() {
            let corner = |index: u32| data.positions.get(index as usize).map(|at| at.map(f64::from));
            for (at, three) in data.indices.as_chunks::<3>().0.iter().enumerate() {
                let [Some(a), Some(b), Some(c)] = three.map(corner) else { continue };
                let met = triangle(from, along, [a, b, c]);
                if let Some(met) = met.filter(|met| nearest.is_none_or(|(known, _, _)| *met < known)) {
                    nearest = Some((met, part, at * 3));
                }
            }
        }
        let (along, part, index) = nearest?;
        let data = &parts[part].0;
        let corners = [0, 1, 2].map(|k| data.indices[index + k]);
        let three = corners.map(|corner| data.positions[corner as usize].map(f64::from));
        let weights = met_at(from, along_ray, three).map_or([1.0, 0.0, 0.0], |(_, weights)| weights);
        let named = called.get(part)?;
        let (first, mesh, primitive) =
            named.runs.iter().rev().find(|(first, _, _)| *first as usize <= index)?;
        let triangle = (index as u32 - first) / 3;
        let masked = parts[part].1.glow_factor[3] > 0.0;
        Some(Met {
            part,
            mesh,
            primitive: *primitive,
            material: named.material.as_deref(),
            triangle,
            corners,
            weights,
            masked,
            along,
        })
    }

    /// Names the two far pictures `made` of `model`, read like a model's own when something
    /// is first drawn.
    pub(super) fn far_pictures(&mut self, model: &str, made: &frost_assets::far::Impostor) {
        for (bytes, normal) in [(&made.colour, false), (&made.normal, true)] {
            let named = frost_render::far_picture(model, normal);
            let due = Due::Inside(bytes.clone().into());
            #[cfg(feature = "protocol")]
            {
                self.pictures.retain(|(known, _)| *known != named);
                self.pictures.push((named.clone(), due.clone()));
            }
            self.name_picture((&named, named.clone()), due, !normal, None);
        }
    }

    /// Says the name the renderer will know the model's picture `at` by, and leaves the
    /// picture itself to be read when something is first drawn ([`Self::pictures_turn`]):
    /// a run that draws nothing reads and decodes none. Inside the model and cooked, by
    /// the model's name and its place, its header checked; beside it, by its path, its first
    /// bytes read through `beside` and checked as a PNG header (in a tool a JPEG's too, for
    /// which `beside` gives the whole file). None for one named and not cooked (a kind the
    /// cook does not read yet).
    fn model_picture(
        &mut self,
        name: &str,
        file: &Path,
        (at, slot, kept): (u32, usize, u8),
        image: &frost_assets::mesh::Image,
        beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Option<String>, String> {
        // A base colour and a glow are colours; a surface, a normal and an occlusion are data.
        let colour = matches!(slot, 0 | 4);
        let by = format!("{name}#{at}");
        let (named, due, ktx2) = if !image.cooked.is_empty() {
            let Some(head) = frost_assets::Texture::head(&image.cooked) else {
                return Err(format!("its picture {at} inside it is not a cooked texture"));
            };
            // A small level of one whose file comes later: what is known of that one now.
            if !image.file.is_empty() {
                let whole = beside(&image.file)
                    .map(|bytes| frost_assets::Texture::head(&bytes))?
                    .ok_or_else(|| format!("its picture {} is not a cooked texture", image.file))?;
                let level =
                    (whole.width.max(whole.height) / head.width.max(head.height)).max(1).ilog2() as u8;
                let file = file.parent().unwrap_or(Path::new("")).join(&image.file);
                let size = (whole.width, whole.height);
                let due = Due::Small { cooked: image.cooked.clone(), level, file, size };
                self.name_picture((&by, by.clone()), due, colour, None);
                return Ok(Some(by));
            }
            #[cfg(feature = "basis")]
            self.kinds.inside(&by, &image.cooked);
            let ktx2 = (head.format == 3).then_some(head.levels);
            (by.clone(), Due::Inside(image.cooked.clone()), ktx2)
        } else if !image.file.is_empty() {
            // Its header now: a missing file, another format or impossible sizes are errors
            // at load, as before; only a body that fails to decode waits for the first draw.
            let bytes =
                beside(&image.file).map_err(|reason| format!("its picture {}: {reason}", image.file))?;
            let size = super::atlases::size(&bytes)
                .map_err(|reason| format!("its picture {}: {reason}", image.file))?;
            let path = Path::new(name).parent().unwrap_or(Path::new("")).join(&image.file);
            let named = path.to_string_lossy().replace('\\', "/");
            #[cfg(feature = "basis")]
            self.kinds.beside((name, &image.file, &named), &bytes, size)?;
            let near = file.parent().unwrap_or(Path::new(""));
            #[cfg(feature = "basis")]
            let ktx2 = frost_assets::ktx2::levels_said(&bytes);
            #[cfg(not(feature = "basis"))]
            let ktx2 = None;
            (named, Due::Beside(near.join(&image.file), size, kept), ktx2)
        } else {
            return Err(format!("its picture {at} has no decoded pixels; convert it to PNG in the source model and cook the model again"));
        };
        // The bake's record, by name: a model read again keeps its picture's newest bytes.
        #[cfg(feature = "protocol")]
        {
            self.pictures.retain(|(known, _)| *known != named);
            self.pictures.push((named.clone(), due.clone()));
        }
        // A picture two models name is named once, by the first of them, and one read again
        // (its model's file changed, the device is new) anew.
        if !self.arriving.names(&named, &by) {
            self.name_picture((&named, by), due, colour, ktx2);
        }
        Ok(Some(named))
    }
}

/// A due picture's bytes, read: in place inside a model, or a file beside one.
pub(super) enum Bytes<'a> {
    Inside(&'a frost_assets::Shared),
    Beside(&'a Path, Result<std::borrow::Cow<'a, [u8]>, String>),
}

/// One picture as RGBA levels.
pub(super) fn texture(read: &Bytes<'_>) -> Result<frost_assets::Texture, String> {
    match read {
        Bytes::Inside(cooked) => frost_assets::Texture::from_bytes(cooked),
        Bytes::Beside(file, bytes) => {
            let bytes = bytes.as_ref().map_err(Clone::clone)?;
            #[cfg(feature = "protocol")]
            let cooked = crate::cooking::picture_pixels(file, bytes);
            #[cfg(not(feature = "protocol"))]
            let cooked: Option<Result<frost_assets::Texture, String>> = {
                let _ = file;
                None
            };
            match cooked {
                Some(texture) => texture,
                None => super::atlases::decoded(bytes).map(|(width, height, rgba)| frost_assets::Texture {
                    width,
                    height,
                    rgba,
                    colour: true,
                    mips: Vec::new(),
                }),
            }
        }
    }
}

/// How many model pictures this process has read and decoded to draw: none in a run
/// that draws nothing.
pub(super) static DECODED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many model pictures this process has decoded to draw them.
pub fn model_pictures_decoded() -> usize {
    DECODED.load(std::sync::atomic::Ordering::Relaxed)
}

/// A model's picture waiting to be read when something is first drawn.
#[derive(Clone, Debug)]
pub(crate) enum Due {
    /// Inside the model, cooked: its bytes, in place in the model's blob.
    Inside(frost_assets::Shared),
    /// Beside the model: its file, its width and height from its header, and the alpha (a
    /// byte) whose coverage its levels keep (0: it has level 0 alone).
    Beside(std::path::PathBuf, (u32, u32), u8),
    /// A picture a page fetches while the game plays (`later.rs`): the small level of it
    /// inside the model, cooked, which of its levels that is, and the file and the size of
    /// the whole one.
    Small { cooked: frost_assets::Shared, level: u8, file: std::path::PathBuf, size: (u32, u32) },
}

/// Moves the corners of `primitive` that `data` holds from `first` on as `moved` says:
/// places, normals and tangents (the normals and tangents by the matrix's turn, made one
/// long again).
#[cfg(feature = "protocol")]
fn move_corners(primitive: &Primitive, moved: &Moved, data: &mut MeshData, first: usize) {
    use frost_assets::rig::multiply;
    let joined: Vec<[f32; 16]> = match moved {
        Moved::Skinned { undo, joints } => joints.iter().map(|joint| multiply(joint, undo)).collect(),
        Moved::Rigid(_) => Vec::new(),
    };
    let fours = super::skins::fours(primitive);
    for at in 0..data.positions.len() - first {
        let m = match (moved, fours[0]) {
            (Moved::Rigid(m), _) => *m,
            (Moved::Skinned { .. }, Some(_)) => {
                let mut sum = [0.0f32; 16];
                for (joints, weights) in fours.into_iter().flatten() {
                    for (joint, weight) in joints[at * 4..at * 4 + 4].iter().zip(&weights[at * 4..]) {
                        if let Some(matrix) = joined.get(*joint as usize).filter(|_| *weight != 0.0) {
                            sum.iter_mut().zip(matrix).for_each(|(sum, m)| *sum += weight * m);
                        }
                    }
                }
                sum
            }
            // A skinned mesh's corner the file gives no joints: where the cook put it.
            (Moved::Skinned { .. }, None) => continue,
        };
        let place = |p: [f32; 3], w: f32| -> [f32; 3] {
            std::array::from_fn(|row| m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row] * w)
        };
        let unit = |v: [f32; 3]| {
            let long = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if long > 0.0 {
                v.map(|c| c / long)
            } else {
                v
            }
        };
        let corner = first + at;
        data.positions[corner] = place(data.positions[corner], 1.0);
        data.normals[corner] = unit(place(data.normals[corner], 0.0));
        let [x, y, z, sign] = data.tangents[corner];
        if sign != 0.0 {
            let [x, y, z] = unit(place([x, y, z], 0.0));
            data.tangents[corner] = [x, y, z, sign];
        }
    }
}

/// A primitive's corners.
fn add(primitive: &Primitive, base: [f32; 4], data: &mut MeshData) {
    let colours = primitive.extras.iter().find(|extra| extra.name == "COLOR_0" && extra.width == 4);
    // A material's `uv2`: the model's second uvs, else its first.
    let second = primitive.extras.iter().find(|extra| extra.name == "TEXCOORD_1" && extra.width == 2);
    let mut colour = ([f32::NAN; 4], [0; 4]);
    for (at, vertex) in primitive.vertices.as_chunks::<VERTEX>().0.iter().enumerate() {
        let float = |from: usize| {
            f32::from_le_bytes([vertex[from], vertex[from + 1], vertex[from + 2], vertex[from + 3]])
        };
        let short = |from: usize| i16::from_le_bytes([vertex[from], vertex[from + 1]]);
        data.positions.push([float(0), float(4), float(8)]);
        data.normals.push(if primitive.flags & flags::NORMALS != 0 {
            from_octahedral([short(12), short(14)])
        } else {
            [0.0, 0.0, 1.0]
        });
        let own = colours.map_or([1.0; 4], |colours| {
            let values = &colours.values[at * 4..at * 4 + 4];
            [values[0], values[1], values[2], values[3]]
        });
        // Most corners have the colour of the one before, and a power takes long to work out.
        if colour.0 != own {
            let rgb = |c: usize| srgb_byte(own[c] * base[c]);
            let alpha = ((own[3] * base[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
            colour = (own, [rgb(0), rgb(1), rgb(2), alpha]);
        }
        data.colors.push(colour.1);
        let uv = if primitive.flags & flags::UVS != 0 { [float(20), float(24)] } else { [0.0; 2] };
        data.uvs.push(uv);
        data.uv2s.push(second.map_or(uv, |second| [second.values[at * 2], second.values[at * 2 + 1]]));
        data.tangents.push(if primitive.flags & flags::TANGENTS != 0 {
            let [x, y, z] = from_octahedral([short(16), short(18)]);
            [x, y, z, f32::from(short(28)).signum()]
        } else {
            [0.0; 4]
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_cooked_model_is_drawn_with_the_corners_normals_and_colours_its_file_gave() {
        // One triangle facing +z, red in linear light by its material, a little darker at
        // one corner by COLOR_0, its buffer beside the file.
        let numbers: Vec<f32> =
            [[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]]
                .concat();
        let colours = [0.5f32, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0];
        let mut bin: Vec<u8> = numbers.iter().flat_map(|x| x.to_le_bytes()).collect();
        bin.extend(colours.iter().flat_map(|x| x.to_le_bytes()));
        let gltf = format!(
            r#"{{"asset": {{"version": "2.0"}}, "scene": 0, "scenes": [{{"nodes": [0]}}],
            "nodes": [{{"mesh": 0, "translation": [0, 0, 2]}}],
            "buffers": [{{"byteLength": {}, "uri": "tri.bin"}}],
            "bufferViews": [{{"buffer": 0, "byteLength": 36}}, {{"buffer": 0, "byteOffset": 36, "byteLength": 36}},
                {{"buffer": 0, "byteOffset": 72, "byteLength": 48}}],
            "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0,0,0], "max": [1,1,0]}},
                {{"bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3"}},
                {{"bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4"}}],
            "materials": [{{"pbrMetallicRoughness": {{"baseColorFactor": [1, 0, 0, 1]}}}}],
            "meshes": [{{"primitives": [{{"attributes": {{"POSITION": 0, "NORMAL": 1, "COLOR_0": 2}}, "material": 0}}]}}]}}"#,
            bin.len()
        );
        let beside = |name: &str| if name == "tri.bin" { Ok(bin.clone()) } else { Err(format!("no {name}")) };
        let model =
            crate::cooking::cooked_model(Path::new("art/tri.gltf"), gltf.as_bytes(), &beside).unwrap();
        let data = mesh_data(&model);
        assert_eq!(data.positions, [[0.0, 0.0, 2.0], [1.0, 0.0, 2.0], [0.0, 1.0, 2.0]], "placed by its node");
        for normal in &data.normals {
            assert!((normal[2] - 1.0).abs() < 1e-4 && normal[0].abs() < 1e-4, "{normal:?}");
        }
        assert_eq!(data.colors, [[188, 0, 0, 255], [255, 0, 0, 255], [255, 0, 0, 255]]);
        assert_eq!(data.indices, [0, 1, 2]);
    }
}
