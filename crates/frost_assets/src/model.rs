//! The `model` importer: a glTF file made into a [`Model`]. Each mesh the default scene
//! draws is placed by its nodes' transforms (a skinned one where its skin binds it at
//! rest, [`crate::rig::Rig::placed`]), its corners welded into one vertex where
//! every byte of them is the same (in the order they first come), a triangle that then
//! has one vertex twice left out (it has no area), normals made flat where the file has
//! none and tangents made where it has uvs and no tangents (see `mesh.rs`); its
//! materials kept, and the pictures they name: one beside the model by its path, one
//! inside it (a PNG or a JPEG, told by its first bytes) cooked as a texture with every
//! level.
//!
//! This is level 0 alone, the whole mesh, with nothing but the engine's own code. Coarser
//! levels are models of their own beside it (`x.lod1.glb`), made by a simplifier outside the engine.

use std::collections::HashMap;

use crate::gltf::{self, Gltf, Image as Source};
use crate::mesh::{
    flags, octahedral, AlphaMode, Extra, Image, Level, Material, Mesh, Model, Primitive, VERTEX,
};
use crate::tangents::{cross, dot, sub, tangents, unit};
use crate::texture::Texture;

/// Cooks a glTF file whose buffers beside it `beside` reads, by their URIs, its pictures
/// inside it no longer on a side than `most` (0: as they are), and `packed` (level 0 as a
/// PNG file, VTEX format 2) or not. With `plain` ([`cook_as`]), a texture that names a KTX2
/// picture and a plain one is read as the plain one, and a KTX2 picture inside the file is
/// not kept.
#[cfg(test)]
pub(crate) fn cook(
    source: &[u8],
    most: u32,
    packed: bool,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    cook_as(("", source), (most, packed, false), None, beside)
}

/// [`cook`], or with `plain` the model with its plain pictures; with `blocks`, each PNG or
/// JPEG picture inside it made into blocks with every level where they are held to it so
/// (`blocks::make_levels`). `path` is the model's name, by which its rig file is found
/// (`rig/file.rs`): the clips it asks for are the model's own once cooked.
pub(crate) fn cook_as(
    (path, source): (&str, &[u8]),
    (most, packed, plain): (u32, bool, bool),
    blocks: Option<crate::Faithful>,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let (mut gltf, mut rig) = read((path, source), plain, beside)?;
    if plain {
        // No texture names a KTX2 picture now (`read_as` refused one that did): what is
        // left of them inside the file is not the game's.
        for image in &mut gltf.images {
            if matches!(image, Source::Inside(bytes) if crate::ktx2::is(bytes)) {
                *image = Source::Beside(String::new());
            }
        }
    }
    // Its nodes, skins, clips and shapes, kept when it has any but the first: what a `Pose`
    // plays.
    crate::rig::file::fit(path, &mut rig, (&gltf.faces, &gltf.rest), beside)?;
    let moves = !rig.skins.is_empty() || !rig.clips.is_empty() || !rig.shapes.is_empty();
    let rigged = moves && rig.drawn.len() == gltf.placed.len();
    let mut model = model(&gltf, (most, packed), blocks)?;
    if rigged {
        model.rig = Some(rig);
    }
    Ok(model.to_bytes())
}

/// What the model at `path` is made of: a glTF file's meshes and materials, or a shape's
/// text as the source of its own it is, and its rig. Each mesh is where its scene places it,
/// a skinned one where its skin binds it at rest (`Rig::placed`), so it is the model as
/// drawn whether a thing poses it or not.
pub(crate) fn read(
    (path, source): (&str, &[u8]),
    plain: bool,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(Gltf, crate::rig::Rig), String> {
    let (mut gltf, mut rig) = if crate::is_shape(path) {
        crate::shape::read(path, source)?
    } else {
        (gltf::read_as(source, beside, plain)?, crate::rig::read(source, beside)?)
    };
    if !rig.shapes.is_empty() && rig.drawn.len() == gltf.placed.len() {
        let joints = crate::targets::joints(&gltf.meshes, &gltf.placed, &rig, rig.shapes.len());
        rig.shapes.iter_mut().zip(joints).for_each(|(shape, joint)| shape.node = joint);
    }
    if !rig.skins.is_empty() && rig.drawn.len() == gltf.placed.len() {
        let rest = rig.pose(None, 0.0);
        for (at, placed) in gltf.placed.iter_mut().enumerate() {
            if let Some(bound) = rig.drawn[at].skin.and_then(|_| rig.placed(at, &rest)) {
                placed.matrix = bound;
            }
        }
    }
    Ok((gltf, rig))
}

/// The model a read glTF file makes, its pictures inside it with every level, no longer
/// on a side than `most` (0: as they are), packed or not; each PNG or JPEG picture inside it
/// made into blocks where `blocks` asks and they are held to it so: a KTX2 file of every
/// level (VTEX format 3), a colour's in sRGB, data's (a normal, metal and roughness,
/// occlusion) linear.
pub(crate) fn model(
    gltf: &Gltf,
    (most, packed): (u32, bool),
    blocks: Option<crate::Faithful>,
) -> Result<Model, String> {
    let mut meshes = Vec::new();
    let named =
        gltf.meshes.iter().flat_map(|mesh| &mesh.primitives).filter_map(|primitive| primitive.material);
    if let Some(missing) = named.into_iter().find(|at| *at >= gltf.materials.len()) {
        return Err(format!("a primitive names material {missing}, which the file does not have"));
    }
    if let Some(missing) = gltf.textures.iter().find(|at| **at >= gltf.images.len()) {
        return Err(format!("a texture names image {missing}, which the file does not have"));
    }
    for placed in &gltf.placed {
        let mesh = &gltf.meshes[placed.mesh];
        let primitives: Vec<Primitive> =
            mesh.primitives.iter().map(|primitive| self::primitive(primitive, &placed.matrix)).collect();
        if let Some(at) = primitives.iter().position(|part| part.indices.is_empty() && part.left_out > 0) {
            return Err(format!(
                "{}{at} of mesh \"{}\" ({} of them) has a vertex twice once its corners are welded: \
                 the part has no area and would draw nothing",
                crate::ALL_LEFT_OUT,
                placed.name,
                primitives[at].left_out
            ));
        }
        let mut mesh = Mesh { name: placed.name.clone(), primitives };
        crate::hull::seams(&mut mesh);
        meshes.push(mesh);
    }
    let image_of = |texture: Option<usize>| -> Option<u32> {
        texture.and_then(|at| gltf.textures.get(at)).map(|image| *image as u32)
    };
    let materials: Vec<Material> = gltf
        .materials
        .iter()
        .map(|material| Material {
            name: material.name.clone(),
            base_colour: material.base_colour,
            metallic: material.metallic,
            roughness: material.roughness,
            emissive: material.emissive,
            emissive_strength: material.emissive_strength,
            normal_scale: material.normal_scale,
            occlusion_strength: material.occlusion_strength,
            alpha_cutoff: material.alpha_cutoff,
            alpha_mode: match material.alpha_mode.as_str() {
                "MASK" => AlphaMode::Mask,
                "COVERAGE" => AlphaMode::Coverage,
                "BLEND" => AlphaMode::Blend,
                _ => AlphaMode::Opaque,
            },
            double_sided: material.double_sided,
            uv: material.uv,
            samplers: [
                material.base_colour_texture,
                material.metallic_roughness_texture,
                material.normal_texture,
                material.occlusion_texture,
                material.emissive_texture,
            ]
            .map(|texture| {
                texture.and_then(|at| gltf.samplers.get(at)).copied().unwrap_or([10497, 10497, 9729, 9987])
            }),
            pictures: [
                image_of(material.base_colour_texture),
                image_of(material.metallic_roughness_texture),
                image_of(material.normal_texture),
                image_of(material.occlusion_texture),
                image_of(material.emissive_texture),
            ],
        })
        .collect();
    // A picture is a colour when a material shows it as base colour or emissive.
    let colours: Vec<u32> = materials
        .iter()
        .flat_map(|material| [material.pictures[0], material.pictures[4]])
        .flatten()
        .collect();
    // A picture whose levels keep its coverage: the base colour of a material that asks, at
    // that material's cutoff as a byte (1 at least: 0 cuts nothing).
    let kept = |at: usize| {
        let asks = |material: &&Material| {
            material.alpha_mode == AlphaMode::Coverage && material.pictures[0] == Some(at as u32)
        };
        materials
            .iter()
            .find(asks)
            .map(|material| (material.alpha_cutoff * 255.0).round().clamp(1.0, 255.0) as u8)
    };
    let shown: Vec<u32> = materials.iter().flat_map(|material| material.pictures).flatten().collect();
    // A normal map is held to its normals' angles in blocks; other data to its numbers.
    let normals: Vec<u32> = materials.iter().filter_map(|material| material.pictures[2]).collect();
    let mut images = gltf
        .images
        .iter()
        .enumerate()
        .map(|(at, image)| {
            let colour = colours.contains(&(at as u32));
            match image {
                Source::Beside(file) => Ok(Image { colour, file: file.clone(), cooked: Vec::new().into() }),
                Source::Inside(bytes) if crate::ktx2::is(bytes) => {
                    let cooked = Texture::ktx2_bytes(bytes, colour, most).map_err(|reason| {
                        format!("its picture {at} inside it {}", reason.trim_start_matches("it "))
                    })?;
                    Ok(Image { colour, file: String::new(), cooked: cooked.into() })
                }
                Source::Inside(bytes) => {
                    // A JPEG file is kept as it is where its pixels are: not halved.
                    let jpeg = Some(&bytes[..]).filter(|bytes| crate::jpeg::is(bytes));
                    let made = |(width, height, rgba)| -> Result<Vec<u8>, String> {
                        let mut texture = Texture::made(width, height, rgba, colour, most);
                        let jpeg = jpeg.filter(|_| (texture.width, texture.height) == (width, height));
                        if let Some(cutoff) = kept(at) {
                            texture.keep_coverage(cutoff);
                        }
                        if let Some(faithful) = blocks {
                            let kind = match (colour, normals.contains(&(at as u32))) {
                                (true, _) => crate::blocks::Kind::Colour,
                                (false, true) => crate::blocks::Kind::Normal,
                                (false, false) => crate::blocks::Kind::Data,
                            };
                            let made = crate::blocks::make_levels(&texture, kind, faithful)
                                .map_err(|reason| format!("its picture {at}: {reason}"))?;
                            if let crate::blocks::Made::Blocks(file) = made {
                                return Texture::ktx2_bytes(&file, colour, 0);
                            }
                        }
                        if packed {
                            return Ok(texture.to_packed_bytes(jpeg, kept(at).unwrap_or(0)));
                        }
                        let mut cooked = texture.to_bytes();
                        cooked[23] = u8::from(jpeg.is_some());
                        Ok(cooked)
                    };
                    // A JPEG or a PNG, told by its first bytes, is cooked, or the model is
                    // refused, saying which picture and what to do.
                    let cooked = if jpeg.is_some() {
                        made(crate::jpeg::decode(bytes).map_err(|reason| {
                            format!("its picture {at} inside it {}", reason.trim_start_matches("it "))
                        })?)?
                    } else {
                        made(crate::image::decode(bytes).map_err(|reason| {
                            format!(
                                "its picture {at}: {reason}; save the picture as PNG or JPEG and re-embed it"
                            )
                        })?)?
                    };
                    Ok(Image { colour, file: String::new(), cooked: cooked.into() })
                }
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    // One no material shows is read, so a damaged one is refused, and left out: nothing
    // would ever ask for it.
    let unseen = images.iter_mut().enumerate().filter(|(at, _)| !shown.contains(&(*at as u32)));
    unseen.for_each(|(_, image)| image.cooked = Vec::new().into());
    Ok(Model { rig: None, meshes, materials, images })
}

/// A point placed by a column-major matrix.
pub(crate) fn place(m: &[f32; 16], p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|row| m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row])
}

/// A direction turned by a 3×3 matrix (column-major).
pub(crate) fn turn(m: &[[f32; 3]; 3], d: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|row| m[0][row] * d[0] + m[1][row] * d[1] + m[2][row] * d[2])
}

/// The upper 3×3 of a placement, its inverse transpose (for normals) and its determinant.
pub(crate) fn linear(m: &[f32; 16]) -> ([[f32; 3]; 3], [[f32; 3]; 3], f32) {
    let columns = [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]];
    let determinant = dot(columns[0], cross(columns[1], columns[2]));
    // The inverse transpose's columns are the cross products of the others, over the determinant.
    let scale = if determinant != 0.0 { 1.0 / determinant } else { 0.0 };
    let normal = [
        cross(columns[1], columns[2]).map(|x| x * scale),
        cross(columns[2], columns[0]).map(|x| x * scale),
        cross(columns[0], columns[1]).map(|x| x * scale),
    ];
    (columns, normal, determinant)
}

/// One vertex as the cooked bytes have it.
fn packed(
    position: [f32; 3],
    normal: [f32; 3],
    tangent: Option<[f32; 4]>,
    uv: Option<[f32; 2]>,
) -> [u8; VERTEX] {
    let mut bytes = [0u8; VERTEX];
    for (at, value) in position.iter().enumerate() {
        bytes[at * 4..at * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    let [x, y] = octahedral(normal);
    bytes[12..14].copy_from_slice(&x.to_le_bytes());
    bytes[14..16].copy_from_slice(&y.to_le_bytes());
    if let Some(tangent) = tangent {
        let [x, y] = octahedral([tangent[0], tangent[1], tangent[2]]);
        bytes[16..18].copy_from_slice(&x.to_le_bytes());
        bytes[18..20].copy_from_slice(&y.to_le_bytes());
        let sign: i16 = if tangent[3] < 0.0 { -32767 } else { 32767 };
        bytes[28..30].copy_from_slice(&sign.to_le_bytes());
    }
    if let Some(uv) = uv {
        bytes[20..24].copy_from_slice(&uv[0].to_le_bytes());
        bytes[24..28].copy_from_slice(&uv[1].to_le_bytes());
    }
    bytes
}

fn primitive(source: &gltf::Primitive, matrix: &[f32; 16]) -> Primitive {
    let (columns, normal_matrix, determinant) = linear(matrix);
    let count = source.positions.len();
    let has = |length: usize| length == count && count > 0;
    let positions: Vec<[f32; 3]> = source.positions.iter().map(|p| place(matrix, *p)).collect();
    let uvs = has(source.uvs.len()).then_some(&source.uvs);
    // A mirroring placement turns every triangle over: they are turned back.
    let mut triangles = source.indices.clone();
    if determinant < 0.0 {
        for triangle in triangles.as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
    }
    // With no normals in the file, every triangle's own: a vertex for each corner.
    // Each vertex below comes from one of the source's: `origin` says which, for its extras.
    let (positions, normals, uvs, source_tangents, triangles, origin) = if has(source.normals.len()) {
        let normals: Vec<[f32; 3]> =
            source.normals.iter().map(|n| unit(turn(&normal_matrix, *n), [0.0, 0.0, 1.0])).collect();
        let tangents = has(source.tangents.len()).then(|| {
            let sign = if determinant < 0.0 { -1.0 } else { 1.0 };
            source
                .tangents
                .iter()
                .map(|t| {
                    let d = unit(turn(&columns, [t[0], t[1], t[2]]), [1.0, 0.0, 0.0]);
                    [d[0], d[1], d[2], t[3] * sign]
                })
                .collect::<Vec<_>>()
        });
        let origin = (0..count).collect::<Vec<usize>>();
        (positions, normals, uvs.cloned(), tangents, triangles, origin)
    } else {
        let mut flat = (Vec::new(), Vec::new(), Vec::new());
        let mut origin = Vec::new();
        for triangle in triangles.as_chunks::<3>().0 {
            let corners = triangle.map(|at| at as usize);
            let [a, b, c] = corners.map(|at| positions[at]);
            let face = unit(cross(sub(b, a), sub(c, a)), [0.0, 0.0, 1.0]);
            for at in corners {
                origin.push(at);
                flat.0.push(positions[at]);
                flat.1.push(face);
                if let Some(uvs) = uvs {
                    flat.2.push(uvs[at]);
                }
            }
        }
        let corners = (0..flat.0.len() as u32).collect();
        (flat.0, flat.1, uvs.map(|_| flat.2), None, corners, origin)
    };
    let flat = !has(source.normals.len());
    let whole = crate::targets::Whole {
        positions: &positions,
        normals: &normals,
        triangles: &triangles,
        origin: &origin,
        flat,
    };
    let changes = crate::targets::changes(source, &whole, (&columns, &normal_matrix));
    let tangents =
        source_tangents.or_else(|| uvs.as_ref().map(|uvs| tangents(&positions, &normals, uvs, &triangles)));

    // Welding: a corner whose bytes, extras and all, are those of an earlier one is that one.
    let mut slots: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut found: Vec<([u8; VERTEX], usize)> = Vec::new();
    let mut welded = Vec::with_capacity(triangles.len());
    for corner in &triangles {
        let at = *corner as usize;
        let bytes = packed(
            positions[at],
            normals[at],
            tangents.as_ref().map(|tangents| tangents[at]),
            uvs.as_ref().map(|uvs| uvs[at]),
        );
        let from = origin[at];
        let mut key = bytes.to_vec();
        for (_, width, values) in &source.extras {
            key.extend(values[from * width..(from + 1) * width].iter().flat_map(|value| value.to_le_bytes()));
        }
        changes.iter().for_each(|change| change.key(at, &mut key));
        let next = slots.len() as u32;
        let slot = *slots.entry(key).or_insert(next);
        if slot == next {
            found.push((bytes, at));
        }
        welded.push(slot);
    }
    // A triangle with a vertex twice has no area and draws nothing: it is left out, and so
    // is a vertex only such triangles had. The rest keep the order they first come in.
    let mut renumbered = vec![u32::MAX; found.len()];
    let mut vertices: Vec<u8> = Vec::new();
    let mut kept: Vec<usize> = Vec::new();
    let mut extras: Vec<Extra> = source
        .extras
        .iter()
        .map(|(name, width, _)| Extra { name: name.clone(), width: *width as u32, values: Vec::new() })
        .collect();
    let mut indices = Vec::with_capacity(welded.len());
    // Where each level ends among the indices kept: the whole mesh alone when the source
    // says no levels.
    let whole = [(welded.len(), 0.0)];
    let ends = if source.levels.is_empty() { &whole[..] } else { &source.levels[..] };
    let mut levels: Vec<Level> = Vec::with_capacity(ends.len());
    // Whole triangles only, as the file's corners are read three at a time.
    for (at, slot) in welded[..welded.len() - welded.len() % 3].iter().enumerate() {
        if levels.len() < ends.len() && at == levels.len().checked_sub(1).map_or(0, |last| ends[last].0) {
            levels.push(Level { first: indices.len() as u32, count: 0, error: ends[levels.len()].1 });
        }
        let corners = &welded[at - at % 3..at - at % 3 + 3];
        if corners[0] == corners[1] || corners[1] == corners[2] || corners[0] == corners[2] {
            continue;
        }
        if let Some(level) = levels.last_mut() {
            level.count += 1;
        }
        let slot = *slot as usize;
        if renumbered[slot] == u32::MAX {
            renumbered[slot] = (vertices.len() / VERTEX) as u32;
            let (bytes, at) = &found[slot];
            let from = origin[*at];
            vertices.extend(bytes);
            kept.push(*at);
            for (extra, (_, width, values)) in extras.iter_mut().zip(&source.extras) {
                extra.values.extend(&values[from * width..(from + 1) * width]);
            }
        }
        indices.push(renumbered[slot]);
    }

    let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
    for vertex in vertices.as_chunks::<VERTEX>().0 {
        for axis in 0..3 {
            let value = f32::from_le_bytes(vertex[axis * 4..axis * 4 + 4].try_into().expect("four bytes"));
            min[axis] = min[axis].min(value);
            max[axis] = max[axis].max(value);
        }
    }
    if vertices.is_empty() {
        (min, max) = ([0.0; 3], [0.0; 3]);
    }
    let centre: [f32; 3] = std::array::from_fn(|axis| (min[axis] + max[axis]) / 2.0);
    let radius = vertices
        .as_chunks::<VERTEX>()
        .0
        .iter()
        .map(|vertex| {
            let p: [f32; 3] = std::array::from_fn(|axis| {
                f32::from_le_bytes(vertex[axis * 4..axis * 4 + 4].try_into().expect("four bytes"))
            });
            dot(sub(p, centre), sub(p, centre)).sqrt()
        })
        .fold(0.0, f32::max);
    let flags = flags::NORMALS
        | if tangents.is_some() { flags::TANGENTS } else { 0 }
        | if uvs.is_some() { flags::UVS } else { 0 };
    Primitive {
        material: source.material.map(|at| at as u32),
        flags,
        min,
        max,
        radius,
        vertices,
        levels: if levels.is_empty() { vec![Level { first: 0, count: 0, error: 0.0 }] } else { levels },
        left_out: ((welded.len() - indices.len()) / 3) as u32,
        indices,
        extras,
        seams: Vec::new(),
        shapes: changes.iter().filter_map(|change| change.moves(&kept)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::from_octahedral;
    use serde_json::{json, Value};

    /// A glTF file's JSON and its binary buffer, built from lists.
    struct File {
        bin: Vec<u8>,
        views: Vec<Value>,
        accessors: Vec<Value>,
    }

    impl File {
        fn new() -> Self {
            File { bin: Vec::new(), views: Vec::new(), accessors: Vec::new() }
        }
        /// Adds floats as an accessor of `kind`, its index.
        fn floats(&mut self, values: &[f32], kind: &str, count: usize) -> usize {
            let start = self.bin.len();
            for value in values {
                self.bin.extend(value.to_le_bytes());
            }
            self.views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": self.bin.len() - start}));
            let view = self.views.len() - 1;
            self.accessors
                .push(json!({"bufferView": view, "componentType": 5126, "count": count, "type": kind}));
            self.accessors.len() - 1
        }
        fn indices(&mut self, indices: &[u32]) -> usize {
            let start = self.bin.len();
            for index in indices {
                self.bin.extend(index.to_le_bytes());
            }
            self.views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": self.bin.len() - start}));
            let view = self.views.len() - 1;
            self.accessors.push(
                json!({"bufferView": view, "componentType": 5125, "count": indices.len(), "type": "SCALAR"}),
            );
            self.accessors.len() - 1
        }
        /// The `.glb`, with `rest` (meshes, nodes, materials...) beside the buffers.
        fn glb(mut self, rest: Value) -> Vec<u8> {
            let mut root = json!({"asset": {"version": "2.0"}, "buffers": [{"byteLength": self.bin.len()}],
                "bufferViews": self.views, "accessors": self.accessors});
            for (key, value) in rest.as_object().unwrap() {
                root[key] = value.clone();
            }
            let mut text = root.to_string().into_bytes();
            while !text.len().is_multiple_of(4) {
                text.push(b' ');
            }
            while !self.bin.len().is_multiple_of(4) {
                self.bin.push(0);
            }
            let mut file = b"glTF".to_vec();
            for word in [2, (12 + 8 + text.len() + 8 + self.bin.len()) as u32, text.len() as u32, 0x4e4f_534a]
            {
                file.extend(word.to_le_bytes());
            }
            file.extend(text);
            file.extend((self.bin.len() as u32).to_le_bytes());
            file.extend(0x004e_4942u32.to_le_bytes());
            file.extend(self.bin);
            file
        }
    }

    /// A unit square in the xy plane, facing +z, as two triangles with uvs.
    fn square(file: &mut File, normals: bool) -> Value {
        let position = file.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0], "VEC3", 4);
        let uv = file.floats(&[0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], "VEC2", 4);
        let indices = file.indices(&[0, 1, 2, 0, 2, 3]);
        let mut attributes = json!({"POSITION": position, "TEXCOORD_0": uv});
        if normals {
            attributes["NORMAL"] = json!(file.floats(&[0.0, 0.0, 1.0].repeat(4), "VEC3", 4));
        }
        json!({"attributes": attributes, "indices": indices})
    }

    fn position(primitive: &Primitive, at: usize) -> [f32; 3] {
        let vertex = &primitive.vertices[at * VERTEX..];
        std::array::from_fn(|axis| f32::from_le_bytes(vertex[axis * 4..axis * 4 + 4].try_into().unwrap()))
    }

    fn normal(primitive: &Primitive, at: usize) -> [f32; 3] {
        let v = &primitive.vertices[at * VERTEX..];
        from_octahedral([i16::from_le_bytes([v[12], v[13]]), i16::from_le_bytes([v[14], v[15]])])
    }

    fn tangent(primitive: &Primitive, at: usize) -> ([f32; 3], i16) {
        let v = &primitive.vertices[at * VERTEX..];
        let map = [i16::from_le_bytes([v[16], v[17]]), i16::from_le_bytes([v[18], v[19]])];
        (from_octahedral(map), i16::from_le_bytes([v[28], v[29]]))
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-3)
    }

    fn cooked(file: Vec<u8>) -> Model {
        let none = |uri: &str| Err(format!("no {uri}"));
        let bytes = cook(&file, 0, false, &none).unwrap();
        assert_eq!(bytes, cook(&file, 0, false, &none).unwrap(), "the same bytes every time");
        Model::from_bytes(&bytes).unwrap()
    }

    #[test]
    fn a_triangle_with_a_vertex_twice_is_left_out_with_a_vertex_only_it_had() {
        // The square, then a corner the same as its second (it welds to it) and one far
        // off: a triangle on the second corner and its copy, and one on the far corner
        // twice, have no area.
        let mut file = File::new();
        let corners =
            [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 9.0, 9.0, 9.0];
        let position = file.floats(&corners, "VEC3", 6);
        let normal = file.floats(&[0.0, 0.0, 1.0].repeat(6), "VEC3", 6);
        let indices = file.indices(&[0, 1, 4, 0, 1, 2, 5, 5, 2, 0, 2, 3]);
        let model = cooked(file.glb(json!({"meshes": [{"primitives": [{
            "attributes": {"POSITION": position, "NORMAL": normal}, "indices": indices}]}]})));
        let primitive = &model.meshes[0].primitives[0];
        assert_eq!(primitive.indices, [0, 1, 2, 0, 2, 3], "the square's two triangles, in order");
        assert_eq!(primitive.vertex_count(), 4, "the far corner is gone");
        assert_eq!((primitive.min, primitive.max), ([0.0; 3], [1.0, 1.0, 0.0]));
        assert_eq!(primitive.levels, [Level { first: 0, count: 6, error: 0.0 }]);
        assert_eq!(primitive.left_out, 2, "and the cook counts them");

        // A part all of whose triangles are such is refused: it would draw nothing.
        let mut file = File::new();
        let position = file.floats(&[0.0, 0.0, 0.0, 9.0, 9.0, 9.0], "VEC3", 2);
        let normal = file.floats(&[0.0, 0.0, 1.0].repeat(2), "VEC3", 2);
        let indices = file.indices(&[0, 0, 1, 1, 1, 0]);
        let glb = file.glb(json!({"meshes": [{"name": "dust", "primitives": [{
            "attributes": {"POSITION": position, "NORMAL": normal}, "indices": indices}]}]}));
        let refused = cook(&glb, 0, false, &|uri: &str| Err(format!("no {uri}"))).unwrap_err();
        assert!(refused.starts_with(crate::ALL_LEFT_OUT), "{refused}");
        assert!(refused.contains("part 0 of mesh \"dust\" (2 of them)"), "{refused}");
    }

    #[test]
    fn a_square_is_welded_to_four_corners_with_its_material_and_tangents_made() {
        let mut file = File::new();
        let mut tile = square(&mut file, true);
        tile["material"] = json!(0);
        let model = cooked(file.glb(json!({
            "meshes": [{"name": "tile", "primitives": [tile]}],
            "materials": [{"name": "stone", "pbrMetallicRoughness": {"baseColorFactor": [0.5, 0.25, 1.0, 1.0], "roughnessFactor": 0.7},
                "normalTexture": {"index": 0, "scale": 0.8}, "alphaMode": "MASK", "alphaCutoff": 0.3, "doubleSided": true}],
            "textures": [{"source": 0}],
            "images": [{"uri": "stone_n.png"}],
        })));
        let primitive = &model.meshes[0].primitives[0];
        assert_eq!(model.meshes[0].name, "tile");
        assert_eq!(
            (primitive.vertex_count(), primitive.indices.len()),
            (4, 6),
            "two triangles on four corners"
        );
        assert_eq!(primitive.flags, flags::NORMALS | flags::TANGENTS | flags::UVS);
        assert_eq!(primitive.levels, [Level { first: 0, count: 6, error: 0.0 }], "the whole mesh, one level");
        assert!((primitive.radius - 0.5f32.sqrt()).abs() < 1e-6, "{}", primitive.radius);
        // u grows along +x: the tangent is +x, and v grows down the picture (glTF's uvs).
        for at in 0..4 {
            assert!(near(normal(primitive, at), [0.0, 0.0, 1.0]));
            assert!(near(tangent(primitive, at).0, [1.0, 0.0, 0.0]), "{:?}", tangent(primitive, at));
        }
        let material = &model.materials[0];
        assert_eq!(
            (material.name.as_str(), material.alpha_mode, material.double_sided),
            ("stone", AlphaMode::Mask, true)
        );
        assert_eq!((material.normal_scale, material.alpha_cutoff, material.roughness), (0.8, 0.3, 0.7));
        assert_eq!(material.pictures, [None, None, Some(0), None, None]);
        assert_eq!(material.uv, [0.0, 0.0, 0.0, 1.0, 1.0], "no texture transform: none");
        assert_eq!(
            model.images,
            [Image { colour: false, file: "stone_n.png".into(), cooked: Vec::new().into() }],
            "data, beside"
        );
    }

    #[test]
    fn a_base_colour_picture_s_texture_transform_is_kept_for_the_material() {
        let mut file = File::new();
        let mut tile = square(&mut file, true);
        tile["material"] = json!(0);
        let transform = json!({"offset": [0.5, 0.25], "rotation": 1.5, "scale": [4, 2]});
        let model = cooked(file.glb(json!({
            "meshes": [{"name": "tile", "primitives": [tile]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0,
                "extensions": {"KHR_texture_transform": transform}}}}],
            "textures": [{"source": 0}],
            "images": [{"uri": "tiles.png"}],
        })));
        assert_eq!(model.materials[0].uv, [0.5, 0.25, 1.5, 4.0, 2.0]);
    }

    #[test]
    fn nodes_place_the_mesh_and_a_mirror_keeps_its_faces_counter_clockwise() {
        let mut file = File::new();
        let tile = square(&mut file, false);
        let model = cooked(file.glb(json!({
            "meshes": [{"primitives": [tile]}],
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [
                {"name": "root", "translation": [10.0, 0.0, 0.0], "children": [1, 2]},
                {"name": "big", "mesh": 0, "scale": [2.0, 2.0, 2.0]},
                {"name": "mirrored", "mesh": 0, "scale": [-1.0, 1.0, 1.0], "rotation": [0.0, 0.0, 0.0, 1.0]},
            ],
        })));
        let names: Vec<&str> = model.meshes.iter().map(|mesh| mesh.name.as_str()).collect();
        assert_eq!(names, ["big", "mirrored"], "each node that draws the mesh, by its name");
        let big = &model.meshes[0].primitives[0];
        assert_eq!(
            (big.min, big.max),
            ([10.0, 0.0, 0.0], [12.0, 2.0, 0.0]),
            "moved by the parent, scaled by its own"
        );
        // No normals in the file: flat ones, facing +z, and +z after the mirror too.
        let mirrored = &model.meshes[1].primitives[0];
        assert_eq!((mirrored.min, mirrored.max), ([9.0, 0.0, 0.0], [10.0, 1.0, 0.0]));
        for primitive in [big, mirrored] {
            for triangle in primitive.indices.as_chunks::<3>().0 {
                let [a, b, c] = triangle.map(|at| position(primitive, at as usize));
                let face = cross(sub(b, a), sub(c, a));
                assert!(face[2] > 0.0, "counter-clockwise seen from +z");
                assert!(near(normal(primitive, triangle[0] as usize), [0.0, 0.0, 1.0]));
            }
        }
        assert_eq!(
            tangent(mirrored, 0).1.signum(),
            -tangent(big, 0).1.signum(),
            "a mirror flips the tangent's sign"
        );
    }

    #[test]
    fn a_buffer_beside_a_gltf_is_read_and_a_picture_inside_is_cooked() {
        let mut file = File::new();
        let tile = square(&mut file, true);
        let bin = file.bin.clone();
        let root = json!({"asset": {"version": "2.0"}, "buffers": [{"byteLength": bin.len(), "uri": "tile%20data.bin"}],
            "bufferViews": file.views, "accessors": file.accessors, "meshes": [{"primitives": [tile]}]});
        let text = root.to_string().into_bytes();
        let beside =
            |uri: &str| if uri == "tile data.bin" { Ok(bin.clone()) } else { Err(format!("no {uri}")) };
        let model = Model::from_bytes(&cook(&text, 0, false, &beside).unwrap()).unwrap();
        assert_eq!(model.meshes[0].primitives[0].vertex_count(), 4);
        assert!(cook(&text, 0, false, &|uri: &str| Err(format!("no {uri}")))
            .unwrap_err()
            .contains("no tile data.bin"));

        // A PNG inside a .glb, shown as base colour: a colour, cooked as a texture.
        let mut file = File::new();
        let mut tile = square(&mut file, true);
        tile["material"] = json!(0);
        let mut png = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(::png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&[9, 8, 7, 255]).unwrap();
        let start = file.bin.len();
        file.bin.extend(&png);
        file.views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": png.len()}));
        let view = file.views.len() - 1;
        let model = cooked(file.glb(json!({
            "meshes": [{"primitives": [tile]}],
            "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
            "textures": [{"source": 0}, {"source": 1}],
            "images": [{"bufferView": view, "mimeType": "image/png"}, {"bufferView": view, "mimeType": "image/png"}],
        })));
        assert!(model.images[1].cooked.is_empty(), "a picture no material shows is left out");
        assert!(model.images[0].colour && model.images[0].file.is_empty());
        let texture = Texture::from_bytes(&model.images[0].cooked).unwrap();
        assert_eq!((texture.width, texture.height, texture.rgba), (1, 1, vec![9, 8, 7, 255]));
        assert!(texture.colour && texture.mips.is_empty(), "1 by 1 is its only level");
    }

    #[test]
    fn a_picture_inside_a_model_has_every_level_and_is_halved_to_fit_the_profile() {
        // A 4 by 2 picture inside, as data (a normal map): levels 2 by 1 and 1 by 1; for a
        // profile that caps a side at 2, level 0 is the picture halved.
        let mut file = File::new();
        let mut tile = square(&mut file, true);
        tile["material"] = json!(0);
        let mut png = Vec::new();
        let mut encoder = ::png::Encoder::new(&mut png, 4, 2);
        encoder.set_color(::png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&[200u8, 100, 50, 255].repeat(8)).unwrap();
        let start = file.bin.len();
        file.bin.extend(&png);
        file.views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": png.len()}));
        let view = file.views.len() - 1;
        let glb = file.glb(json!({
            "meshes": [{"primitives": [tile]}],
            "materials": [{"normalTexture": {"index": 0}}],
            "textures": [{"source": 0}],
            "images": [{"bufferView": view, "mimeType": "image/png"}],
        }));
        let none = |uri: &str| Err(format!("no {uri}"));
        let picture = |most: u32| {
            let model = Model::from_bytes(&cook(&glb, most, false, &none).unwrap()).unwrap();
            Texture::from_bytes(&model.images[0].cooked).unwrap()
        };
        let whole = picture(0);
        assert!(!whole.colour, "a normal map is data");
        assert_eq!((whole.width, whole.height), (4, 2));
        assert_eq!(whole.mips, [[200u8, 100, 50, 255].repeat(2), vec![200, 100, 50, 255]]);
        // Packed (the web's and the phone's way): level 0 as a PNG file, the same texture.
        let packed = Model::from_bytes(&cook(&glb, 0, true, &none).unwrap()).unwrap();
        assert_eq!(packed.images[0].cooked[20], 2, "format 2");
        assert_eq!(packed.picture(0).unwrap().unwrap(), whole, "the same levels, byte for byte");
        let capped = picture(2);
        assert_eq!((capped.width, capped.height, capped.mips.len()), (2, 1, 1));
        assert_eq!(capped.rgba, whole.mips[0], "level 0 is the whole picture's level 1");
    }

    #[test]
    fn a_jpeg_inside_a_model_is_kept_packed_but_for_one_that_is_halved() {
        // 50 by 37, a cut-out's colour whose levels keep its coverage: the hardest to keep.
        let jpeg = include_bytes!("../tests/data/jpeg/base420.jpg");
        let mut file = File::new();
        let mut tile = square(&mut file, true);
        tile["material"] = json!(0);
        let start = file.bin.len();
        file.bin.extend(jpeg);
        file.views.push(json!({"buffer": 0, "byteOffset": start, "byteLength": jpeg.len()}));
        let view = file.views.len() - 1;
        let glb = file.glb(json!({
            "meshes": [{"primitives": [tile]}],
            "materials": [{"alphaMode": "MASK", "extras": {"coverage": true},
                "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}],
            "textures": [{"source": 0}],
            "images": [{"bufferView": view, "mimeType": "image/jpeg"}],
        }));
        let none = |uri: &str| Err(format!("no {uri}"));
        let model = |most, packed| Model::from_bytes(&cook(&glb, most, packed, &none).unwrap()).unwrap();
        for (most, format) in [(0, 4), (50, 4), (49, 2)] {
            let (packed, plain) = (model(most, true), model(most, false));
            assert_eq!(
                packed.images[0].cooked[20..],
                *[&[format, 1, 128, 0], &packed.images[0].cooked[24..]].concat()
            );
            assert_eq!(
                packed.images[0].cooked[24..] == jpeg[..],
                format == 4,
                "at most {most}: the file's bytes"
            );
            assert_eq!(packed.picture(0).unwrap(), plain.picture(0).unwrap(), "every level, byte for byte");
            assert_eq!(Texture::from_jpeg(&packed.images[0].cooked), format == 4);
            assert_eq!(
                Texture::from_jpeg(&plain.images[0].cooked),
                format == 4,
                "and one with its levels says it"
            );
        }
    }

    #[test]
    fn colours_and_an_applications_own_numbers_are_kept_and_keep_vertices_apart() {
        // Two quads at one place, as a shader that moves them wants them, every corner told
        // apart only by `_SEED` (its quad, its corner); their colours above 1, which is a
        // tint, not a mistake. Their triangles are kept: no corner is another's, though
        // they have no area where they are.
        let mut file = File::new();
        let corners: Vec<f32> = [0.0f32; 3].repeat(8);
        let position = file.floats(&corners, "VEC3", 8);
        let colour: Vec<f32> = [1.25f32, 1.0, 0.5, 0.0].repeat(8);
        let colour = file.floats(&colour, "VEC4", 8);
        let seeds: Vec<f32> = (0..8).flat_map(|at| [(at / 4) as f32, (at % 4) as f32, 0.0, 0.0]).collect();
        let seed = file.floats(&seeds, "VEC4", 8);
        let indices = file.indices(&[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]);
        let model = cooked(file.glb(json!({"meshes": [{"primitives": [{
            "attributes": {"POSITION": position, "COLOR_0": colour, "_SEED": seed},
            "indices": indices}]}]})));
        let primitive = &model.meshes[0].primitives[0];
        let names: Vec<&str> = primitive.extras.iter().map(|extra| extra.name.as_str()).collect();
        assert_eq!(names, ["COLOR_0", "_SEED"]);
        assert_eq!(primitive.vertex_count(), 8, "the seeds keep every corner apart");
        assert_eq!((primitive.indices.len(), primitive.left_out), (12, 0), "and every triangle is kept");
        assert_eq!(primitive.extras[0].values[..4], [1.25, 1.0, 0.5, 0.0], "not clamped");
        assert_eq!(primitive.extras[1].values[..8], [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    /// A packer that quantizes a skinned mesh's corners puts their undoing in its skin's
    /// inverse bind matrices, where glTF reads it, not in the node: `fixtures/crowd`'s figure
    /// as a packer packed it cooks, mesh by mesh, to the box of the figure as it was.
    #[test]
    fn a_packed_skinned_model_cooks_to_the_corners_of_the_model_as_it_was() {
        let none = |uri: &str| Err(format!("no {uri}"));
        let model = |file: &[u8]| Model::from_bytes(&cook(file, 0, false, &none).unwrap()).unwrap();
        let packed = model(include_bytes!("../tests/data/figure_packed.glb"));
        let plain = model(include_bytes!("../../../fixtures/crowd/art/figure.glb"));
        let boxes = |model: &Model| -> Vec<(String, [f32; 3], [f32; 3])> {
            let corners = |mesh: &Mesh| -> Vec<[f32; 3]> {
                let primitives = mesh.primitives.iter();
                primitives
                    .flat_map(|primitive| (0..primitive.vertex_count()).map(|at| position(primitive, at)))
                    .collect()
            };
            let low = |corners: &[[f32; 3]]| {
                std::array::from_fn(|a| corners.iter().map(|p| p[a]).fold(f32::MAX, f32::min))
            };
            let high = |corners: &[[f32; 3]]| {
                std::array::from_fn(|a| corners.iter().map(|p| p[a]).fold(f32::MIN, f32::max))
            };
            model
                .meshes
                .iter()
                .map(|mesh| (mesh.name.clone(), low(&corners(mesh)), high(&corners(mesh))))
                .collect()
        };
        let (packed, plain) = (boxes(&packed), boxes(&plain));
        assert_eq!(packed.len(), plain.len());
        for ((name, low, high), (was, low_was, high_was)) in packed.iter().zip(&plain) {
            assert_eq!(name, was);
            assert!(
                near(*low, *low_was) && near(*high, *high_was),
                "{name}: {low:?} to {high:?}, was {low_was:?} to {high_was:?}"
            );
        }
    }

    #[test]
    fn a_file_the_cook_cannot_read_says_why() {
        let none = |uri: &str| Err(format!("no {uri}"));
        assert!(cook(b"not a model", 0, false, &none).unwrap_err().starts_with("its JSON does not read"));
        let old = br#"{"asset": {"version": "1.0"}}"#;
        assert_eq!(cook(old, 0, false, &none).unwrap_err(), "it is glTF version \"1.0\"; this reads 2.0");
        let draco = br#"{"asset": {"version": "2.0"}, "extensionsRequired": ["KHR_draco_mesh_compression"]}"#;
        assert!(cook(draco, 0, false, &none).unwrap_err().contains("KHR_draco_mesh_compression"));
        let mut file = File::new();
        let mut tile = square(&mut file, true);
        tile["material"] = json!(3);
        let dangling = file.glb(json!({"meshes": [{"primitives": [tile]}]}));
        assert_eq!(
            cook(&dangling, 0, false, &none).unwrap_err(),
            "a primitive names material 3, which the file does not have"
        );
    }
}
