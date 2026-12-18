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
/// cook placed it where it says None.
#[cfg(feature = "protocol")]
pub(crate) fn parts_moved(
    model: &Model,
    moved: &dyn Fn(u32) -> Option<Moved>,
) -> Vec<(MeshData, Option<u32>, Vec<Run>)> {
    let moves: Vec<Option<Moved>> = (0..model.meshes.len() as u32).map(moved).collect();
    let mut moving = |mesh: u32, primitive: &Primitive, data: &mut MeshData, first: usize| {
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
            plan.corners(mesh, primitive, &mut data.joints, &mut data.weights);
        }
        moved(mesh, primitive, data, first as usize);
        let whole = primitive.levels.first().map_or(0..primitive.indices.len(), |level| {
            level.first as usize..(level.first + level.count) as usize
        });
        data.indices.extend(primitive.indices[whole].iter().map(|index| first + index));
    }
    parts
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
                let got = self.model_picture(name, file, at, image, head).map_err(bad)?;
                named[at as usize] = Some(got.clone());
                Ok(got)
            };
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
                        frost_assets::mesh::AlphaMode::Mask => material.alpha_cutoff.max(0.0),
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
        self.named.retain(|(known, _)| known != name);
        self.named.push((name.to_owned(), called));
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
    ) -> bool {
        let Some(kept) = self.renderer.model(name) else { return false };
        let looks: Vec<frost_render::Look> = kept.iter().map(|(_, look)| look.clone()).collect();
        let parts: frost_render::Parts =
            parts_moved(model, moved).into_iter().map(|(data, _, _)| data).zip(looks).collect();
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

    /// Says the name the renderer will know the model's picture `at` by, and leaves the
    /// picture itself to be read when something is first drawn ([`Self::pictures_due`]):
    /// a run that draws nothing reads and decodes none. Inside the model and cooked, by
    /// the model's name and its place, its header checked; beside it, by its path, its first
    /// bytes read through `head` and checked as a PNG header (in a tool a JPEG's too, for
    /// which `head` gives the whole file). None for one named and not cooked (a kind the
    /// cook does not read yet).
    fn model_picture(
        &mut self,
        name: &str,
        file: &Path,
        at: u32,
        image: &frost_assets::mesh::Image,
        head: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Option<String>, String> {
        let (named, due) = if !image.cooked.is_empty() {
            if frost_assets::Texture::size_of(&image.cooked).is_none() {
                return Err(format!("its picture {at} inside it is not a cooked texture"));
            }
            #[cfg(feature = "basis")]
            self.kinds.inside(&format!("{name}#{at}"), &image.cooked);
            (format!("{name}#{at}"), Due::Inside(image.cooked.clone()))
        } else if !image.file.is_empty() {
            // Its header now: a missing file, another format or impossible sizes are errors
            // at load, as before; only a body that fails to decode waits for the first draw.
            let bytes =
                head(&image.file).map_err(|reason| format!("its picture {}: {reason}", image.file))?;
            let size = super::atlases::size(&bytes)
                .map_err(|reason| format!("its picture {}: {reason}", image.file))?;
            let path = Path::new(name).parent().unwrap_or(Path::new("")).join(&image.file);
            let named = path.to_string_lossy().replace('\\', "/");
            #[cfg(feature = "basis")]
            self.kinds.beside((name, &image.file, &named), &bytes, size)?;
            let near = file.parent().unwrap_or(Path::new(""));
            (named, Due::Beside(near.join(&image.file), size))
        } else {
            return Err(format!("its picture {at} has no decoded pixels; convert it to PNG in the source model and cook the model again"));
        };
        // The bake's record, by name: a model read again keeps its picture's newest bytes.
        #[cfg(feature = "protocol")]
        {
            self.pictures.retain(|(known, _)| *known != named);
            self.pictures.push((named.clone(), due.clone()));
        }
        if !self.due.iter().any(|(known, _)| *known == named) {
            self.due.push((named.clone(), due));
        }
        Ok(Some(named))
    }

    /// Reads and decodes every model picture not yet handed to the renderer, and hands it
    /// over: called before anything is drawn, so a run that draws nothing reads none. A
    /// picture beside a model is read through `source`, as the model was. They are decoded
    /// a batch at a time, as many together as fit in [`BATCH_BYTES`] decoded (natively one
    /// thread each, every thread joined before any is handed over), and handed over one at
    /// a time in the order they were named. One that fails is an error naming it, and it
    /// and those after it stay due, so a later draw (after the file is mended) tries them
    /// again rather than drawing their parts white.
    pub(crate) fn pictures_due(
        &mut self,
        source: &crate::source::Source,
        gfx: &frost_gfx::Gfx,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "basis")]
        self.blocks_due(gfx)?;
        // A model's pictures are a 3D game's ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return Ok(());
        }
        let mut due = std::mem::take(&mut self.due);
        while !due.is_empty() {
            let batch = batch_len(&due, BATCH_BYTES);
            // Read one after another (the source notes what it read), decoded together.
            let read: Vec<Bytes<'_>> = due[..batch]
                .iter()
                .map(|(_, waiting)| match waiting {
                    Due::Inside(cooked) => Bytes::Inside(cooked),
                    Due::Beside(file, _) => {
                        Bytes::Beside(file, source.read_bytes(file).map_err(|error| error.to_string()))
                    }
                })
                .collect();
            // A KTX2 picture is made into the device's best blocks, unless its pixels are read.
            #[cfg(feature = "basis")]
            let decoded = {
                let best = gfx.blocks().next().unwrap_or(frost_gfx::Texels::Rgba8);
                let wanted: Vec<_> = due[..batch]
                    .iter()
                    .map(|(named, _)| match self.renderer.reads_pixels(named) {
                        true => frost_gfx::Texels::Rgba8,
                        false => best,
                    })
                    .collect();
                decode_all(&read, &|at, bytes| match super::basis::packed(bytes, wanted[at]) {
                    Some(packed) => packed.map(Decoded::Packed),
                    None => texture(bytes).map(Decoded::Texture),
                })
            };
            #[cfg(not(feature = "basis"))]
            let decoded = decode_all(&read, &|_, bytes| texture(bytes));
            drop(read);
            for (at, picture) in decoded.into_iter().enumerate() {
                if let Err(error) = self.hand_over(&due[at].0, &due[at].1, picture) {
                    self.due = due.split_off(at);
                    return Err(error);
                }
            }
            // Upload this batch before decoding the next: the renderer releases each
            // model picture's RGBA and mipmaps as soon as the device owns it.
            if let Err(error) = self.renderer.upload(gfx) {
                self.due = due;
                return Err(RemoteError::Gfx(error));
            }
            due.drain(..batch);
        }
        Ok(())
    }

    /// Hands one decoded picture to the renderer with every level.
    fn hand_over(
        &mut self,
        named: &str,
        due: &Due,
        picture: Result<Decoded, String>,
    ) -> Result<(), RemoteError> {
        DECODED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = match due {
            Due::Inside(_) => Path::new(named.split('#').next().unwrap_or(named)).to_owned(),
            Due::Beside(file, _) => file.clone(),
        };
        let bad = |reason: String| RemoteError::Model {
            path: path.clone(),
            reason: format!("its picture {named}: {reason}"),
        };
        #[cfg(feature = "basis")]
        let texture = match picture.map_err(bad)? {
            Decoded::Texture(texture) => texture,
            Decoded::Packed(packed) => {
                return self
                    .renderer
                    .set_packed_model_picture(named, packed.size, packed.levels, packed.texels)
                    .map_err(|error| bad(error.to_string()));
            }
        };
        #[cfg(not(feature = "basis"))]
        let texture = picture.map_err(bad)?;
        // Every level it has, so a big picture drawn small does not shimmer.
        let levels = std::iter::once(texture.rgba).chain(texture.mips).collect();
        self.renderer
            .set_model_picture(named, texture.width, texture.height, levels)
            .map_err(|error| bad(error.to_string()))
    }
}

/// How many bytes of decoded pictures, with their levels, a batch of [`Painter::pictures_due`]
/// holds at most: one picture over it goes alone. The Spin Top hull's 4096 pictures (about
/// 85 MB each) go one at a time under it; Particle Rush's 2048 ones (about 21 MB) six at a time.
///
///
/// In a browser there is one thread, so a batch decodes no sooner than its pictures one
/// after another would and only holds them all at once: there each picture goes alone, and
/// the heap, which a browser never takes back, grows by one picture and not by 128 MB.
///
/// [`Painter::pictures_due`]: super::Painter::pictures_due
const BATCH_BYTES: u64 = if cfg!(target_arch = "wasm32") { 0 } else { 128 << 20 };

/// How many of the first of `due` are decoded together: as many as fit in `most` bytes
/// decoded, and at least one.
fn batch_len(due: &[(String, Due)], most: u64) -> usize {
    let mut bytes = 0;
    let fits = due.iter().take_while(|(_, waiting)| {
        bytes += waiting.bytes();
        bytes <= most
    });
    fits.count().max(1).min(due.len())
}

/// A due picture's bytes, read: in place inside a model, or a file beside one.
pub(super) enum Bytes<'a> {
    Inside(&'a frost_assets::Shared),
    Beside(&'a Path, Result<std::borrow::Cow<'a, [u8]>, String>),
}

/// A picture decoded: RGBA levels, or a KTX2 file's in the device's blocks.
#[cfg(feature = "basis")]
enum Decoded {
    Texture(frost_assets::Texture),
    Packed(super::basis::Packed),
}
#[cfg(not(feature = "basis"))]
type Decoded = frost_assets::Texture;

/// One picture as RGBA levels.
fn texture(read: &Bytes<'_>) -> Result<frost_assets::Texture, String> {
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

/// The pictures `read`, each decoded by `one` (told its place among them), in that order.
/// Natively each is decoded on a thread of its own, all at once, and every thread is joined
/// before this returns; on the web (one thread) one after another. Either way each is the
/// same: a picture's bytes do not depend on which is done first.
fn decode_all<T: Send>(
    read: &[Bytes<'_>],
    one: &(dyn Fn(usize, &Bytes<'_>) -> Result<T, String> + Sync),
) -> Vec<Result<T, String>> {
    let one = |at: usize| {
        #[cfg(test)]
        let _running = tests::Running::now();
        one(at, &read[at])
    };
    if cfg!(target_arch = "wasm32") || read.len() < 2 {
        return (0..read.len()).map(one).collect();
    }
    std::thread::scope(|scope| {
        let tasks: Vec<_> = (0..read.len()).map(|at| scope.spawn(move || one(at))).collect();
        tasks
            .into_iter()
            .map(|task| task.join().unwrap_or_else(|_| Err("it could not be decoded".to_owned())))
            .collect()
    })
}

/// How many model pictures this process has read and decoded to draw: none in a run
/// that draws nothing.
static DECODED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many model pictures this process has decoded to draw them.
pub fn model_pictures_decoded() -> usize {
    DECODED.load(std::sync::atomic::Ordering::Relaxed)
}

/// A model's picture waiting to be read when something is first drawn.
#[derive(Clone, Debug)]
pub(crate) enum Due {
    /// Inside the model, cooked: its bytes, in place in the model's blob.
    Inside(frost_assets::Shared),
    /// Beside the model: its file, and its width and height from its header.
    Beside(std::path::PathBuf, (u32, u32)),
}

impl Due {
    /// About how many bytes it takes decoded, with every level: a third more than its
    /// largest level.
    fn bytes(&self) -> u64 {
        let (width, height) = match self {
            Due::Inside(cooked) => frost_assets::Texture::size_of(cooked).unwrap_or((0, 0)),
            Due::Beside(_, size) => *size,
        };
        u64::from(width) * u64::from(height) * 4 * 4 / 3
    }
}

/// Moves the corners of `primitive` that `data` holds from `first` on as `moved` says:
/// places, normals and tangents (the normals and tangents by the matrix's turn, made one
/// long again).
#[cfg(feature = "protocol")]
fn move_corners(primitive: &Primitive, moved: &Moved, data: &mut MeshData, first: usize) {
    use frost_assets::rig::multiply;
    let extra = |name: &str| primitive.extras.iter().find(|extra| extra.name == name && extra.width == 4);
    let joined: Vec<[f32; 16]> = match moved {
        Moved::Skinned { undo, joints } => joints.iter().map(|joint| multiply(joint, undo)).collect(),
        Moved::Rigid(_) => Vec::new(),
    };
    let (joints, weights) = (extra("JOINTS_0"), extra("WEIGHTS_0"));
    for at in 0..data.positions.len() - first {
        let m = match (moved, joints, weights) {
            (Moved::Rigid(m), ..) => *m,
            (Moved::Skinned { .. }, Some(joints), Some(weights)) => {
                let mut sum = [0.0f32; 16];
                for k in 0..4 {
                    let (joint, weight) = (joints.values[at * 4 + k] as usize, weights.values[at * 4 + k]);
                    if let Some(matrix) = joined.get(joint).filter(|_| weight != 0.0) {
                        sum.iter_mut().zip(matrix).for_each(|(sum, m)| *sum += weight * m);
                    }
                }
                sum
            }
            // A skinned mesh's corner the file gives no joints: where the cook put it.
            (Moved::Skinned { .. }, ..) => continue,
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
        let rgb = |c: usize| srgb_byte(own[c] * base[c]);
        let alpha = ((own[3] * base[3]).clamp(0.0, 1.0) * 255.0).round() as u8;
        data.colors.push([rgb(0), rgb(1), rgb(2), alpha]);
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
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// How many decodes are running now, and the most that ever ran at once. Process-wide:
    /// only the test below decodes through [`decode_all`] in this test binary's threads.
    static RUNNING: AtomicUsize = AtomicUsize::new(0);
    static MOST: AtomicUsize = AtomicUsize::new(0);

    /// Held for one decode in a test build. Each sleeps 20 ms as it starts, so that decodes
    /// meant to run together are seen to overlap however fast the machine decodes; a build
    /// that is not a test has no such wait.
    pub(super) struct Running;

    impl Running {
        pub(super) fn now() -> Self {
            let running = RUNNING.fetch_add(1, Ordering::SeqCst) + 1;
            MOST.fetch_max(running, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(20));
            Running
        }
    }

    impl Drop for Running {
        fn drop(&mut self) {
            RUNNING.fetch_sub(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn pictures_decode_together_to_the_same_bytes_in_any_order_and_no_thread_outlives_it() {
        use frost_assets::Texture;
        let picture = |seed: u8, colour: bool, packed: bool| {
            let rgba: Vec<u8> = (0..16 * 8 * 4).map(|at| (at as u8).wrapping_mul(seed)).collect();
            let texture = Texture::made(16, 8, rgba, colour, 0);
            let cooked: frost_assets::Shared =
                if packed { texture.to_packed_bytes() } else { texture.to_bytes() }.into();
            (texture, cooked)
        };
        let made = [picture(3, true, false), picture(5, false, true), picture(7, true, true)];
        for order in [[0usize, 1, 2], [2, 0, 1], [1, 2, 0]] {
            let read: Vec<Bytes<'_>> = order.iter().map(|at| Bytes::Inside(&made[*at].1)).collect();
            let decoded: Vec<Texture> =
                decode_all(&read, &|_, bytes| texture(bytes)).into_iter().map(Result::unwrap).collect();
            let wanted: Vec<Texture> = order.iter().map(|at| made[*at].0.clone()).collect();
            assert_eq!(decoded, wanted, "order {order:?}");
            assert_eq!(RUNNING.load(Ordering::SeqCst), 0, "every decode has ended when it returns");
        }
        assert!(MOST.load(Ordering::SeqCst) >= 2, "they ran at once");
    }

    #[test]
    fn a_batch_holds_what_fits_in_its_bytes_and_one_too_big_goes_alone() {
        let due = |sides: &[u32]| -> Vec<(String, Due)> {
            sides
                .iter()
                .map(|side| (String::new(), Due::Beside(Default::default(), (*side, *side))))
                .collect()
        };
        // About 21 MB each at 2048, 85 MB at 4096, 341 MB at 8192 (MiB).
        assert_eq!(batch_len(&due(&[2048; 7]), 128 << 20), 6);
        assert_eq!(batch_len(&due(&[4096, 4096, 2048]), 128 << 20), 1);
        assert_eq!(batch_len(&due(&[4096, 2048, 2048, 2048]), 128 << 20), 3, "128 MB exactly fits");
        assert_eq!(batch_len(&due(&[8192, 2048]), 128 << 20), 1, "one over the cap goes alone");
        assert_eq!(batch_len(&due(&[4096, 4096, 4096, 2048]), 256 << 20), 3);
        assert_eq!(batch_len(&due(&[2048; 2]), 128 << 20), 2, "never more than there are");
        assert_eq!(batch_len(&due(&[256; 7]), 0), 1, "with no room at all, as in a browser: one at a time");
    }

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
