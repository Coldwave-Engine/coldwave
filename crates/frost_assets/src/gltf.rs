//! Reading glTF 2.0: a `.glb` file, or a `.gltf` file with its buffers beside it or inside
//! it as `data:` URIs. What the cook needs and nothing more: the default scene's nodes
//! with the transforms that place them, each mesh's primitives as triangle lists with
//! positions, normals, tangents and the first texture coordinates, and the materials'
//! factors and the pictures they name, and each vertex's joints and weights for a skin
//! (which `rig.rs` reads, with the nodes and their animations) and its morph targets
//! (`targets.rs`). Everything a primitive has that this does not read (a second UV set) is left
//! out, and said by `omissions.rs`.
//!
//! The format is the Khronos specification's; numbers in buffers are little-endian. A
//! file is never trusted about its sizes: every accessor is checked against its buffer.

use serde_json::Value;

use crate::targets::Target;

/// One mesh primitive, as triangles.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Primitive {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    /// Further numbers each vertex carries, kept as they are: `COLOR_0` (four numbers,
    /// alpha 1 when the file gives three; not clamped), `JOINTS_0` and `WEIGHTS_0` (four
    /// each: which joints of its node's skin move it, and by how much; `JOINTS_1` and
    /// `WEIGHTS_1` where a corner has more, `held.rs`) and every attribute whose name
    /// starts with `_` (an application's own), each by name, with its numbers a vertex.
    pub extras: Vec<(String, usize, Vec<f32>)>,
    /// Three a triangle; made 0, 1, 2, … for a primitive without indices.
    pub indices: Vec<u32>,
    pub material: Option<usize>,
    /// Its levels of detail when `indices` holds more than the whole mesh, the whole mesh
    /// first: where each ends in `indices`, and how far its surface is from the whole
    /// one's. Empty for one level, as every glTF file has (a shape has more, `shape.rs`).
    pub levels: Vec<(usize, f32)>,
    /// Its morph targets (`targets.rs`).
    pub targets: Vec<Target>,
}

impl Primitive {
    /// The whole mesh's part of `indices`, its first level.
    pub(crate) fn whole(&self) -> &[u32] {
        &self.indices[..self.levels.first().map_or(self.indices.len(), |level| level.0)]
    }
}

/// One mesh: its name and its primitives.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Mesh {
    pub name: String,
    pub primitives: Vec<Primitive>,
}

/// A material as glTF's metallic-roughness model writes it, with its pictures by index.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub base_colour: [f32; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: [f32; 3],
    pub base_colour_texture: Option<usize>,
    pub metallic_roughness_texture: Option<usize>,
    pub normal_texture: Option<usize>,
    pub occlusion_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    /// The normal map's strength (`normalTexture.scale`).
    pub normal_scale: f32,
    /// The occlusion map's strength (`occlusionTexture.strength`).
    pub occlusion_strength: f32,
    /// `KHR_materials_emissive_strength`, or 1.
    pub emissive_strength: f32,
    /// "OPAQUE", "MASK" or "BLEND"; or "COVERAGE", a "MASK" one whose `extras` say
    /// `"coverage": true` (its picture's levels keep what its cutoff lets through).
    pub alpha_mode: String,
    pub alpha_cutoff: f32,
    pub double_sided: bool,
    /// The base colour picture's `KHR_texture_transform`, which every picture of the
    /// material is read through: offset x and y, rotation (radians), scale x and y.
    pub uv: [f32; 5],
}

/// A picture a material names: inside the file, or a file beside it by its URI.
#[derive(Clone, Debug, PartialEq)]
pub enum Image {
    /// Its bytes as the file holds them (PNG or JPEG).
    Inside(Vec<u8>),
    /// The file beside the glTF it is, by its URI.
    Beside(String),
}

/// A mesh the default scene draws, and the transform that places it there: a column-major
/// matrix, the product of every node's from the scene's root down.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub mesh: usize,
    /// The node that draws it; None in a file with no nodes.
    pub node: Option<usize>,
    /// The node's name, or the mesh's when the node has none.
    pub name: String,
    pub matrix: [f32; 16],
}

/// What a glTF file holds that the cook uses.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gltf {
    pub meshes: Vec<Mesh>,
    /// What the default scene draws: every node with a mesh, placed.
    pub placed: Vec<Placed>,
    pub materials: Vec<Material>,
    /// Each picture, by image index.
    pub images: Vec<Image>,
    /// Each texture's image index, by texture index.
    pub textures: Vec<usize>,
    /// The faces the file says itself (its VRM expressions).
    pub(crate) faces: Vec<crate::rig::faces::Face>,
    /// What each of its shapes weighs at rest, which its corners are given already.
    pub(crate) rest: Vec<f32>,
    /// Per texture: wrap S, wrap T, magnification, minification (glTF enums).
    pub samplers: Vec<[u32; 4]>,
}

pub(crate) const GLB_MAGIC: &[u8; 4] = b"glTF";
const JSON_CHUNK: u32 = 0x4e4f_534a;
const BIN_CHUNK: u32 = 0x004e_4942;

/// Reads a `.glb` file, or a `.gltf` file's text. `beside` reads a file the glTF names
/// by its URI (an external buffer or picture), relative to the glTF's folder.
#[cfg(test)]
pub fn read(file: &[u8], beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Gltf, String> {
    read_as(file, beside, false)
}

/// [`read`]; with `plain`, a texture that names a KTX2 picture (`KHR_texture_basisu`) and a
/// plain one is read as the plain one, and one that names a KTX2 picture alone is refused
/// (`E0539`, [`crate::ktx2_only`]).
pub fn read_as(
    file: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    plain: bool,
) -> Result<Gltf, String> {
    let (root, buffers) = open(file, beside)?;
    let mut gltf = Gltf::default();
    for (at, mesh) in list(&root, "meshes").iter().enumerate() {
        let name = mesh["name"].as_str().map_or_else(|| format!("mesh {at}"), str::to_owned);
        let mut primitives = Vec::new();
        for primitive in list(mesh, "primitives") {
            // Only triangle lists are read; `model_omissions` says what else, from the file.
            if primitive["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let mut read = read_primitive(&root, &buffers, primitive, &name)?;
            read.targets = crate::targets::read(&root, &buffers, primitive, read.positions.len()).0;
            primitives.push(read);
        }
        gltf.meshes.push(Mesh { name, primitives });
    }
    gltf.materials = list(&root, "materials")
        .iter()
        .enumerate()
        .map(|(at, material)| read_material(material, at))
        .collect();
    gltf.textures = list(&root, "textures")
        .iter()
        .map(|texture| {
            let basis = texture["extensions"]["KHR_texture_basisu"]["source"].as_u64();
            let own = texture["source"].as_u64();
            let first = if plain { own.or(basis) } else { basis.or(own) };
            first.map(|at| at as usize).ok_or("a texture names no image")
        })
        .collect::<Result<_, _>>()?;
    for (at, texture) in list(&root, "textures").iter().enumerate() {
        let sampler = match texture["sampler"].as_u64() {
            Some(index) => list(&root, "samplers")
                .get(index as usize)
                .ok_or_else(|| format!("texture {at} names missing sampler {index}"))?,
            None => &Value::Null,
        };
        let mut values = [10497, 10497, 9729, 9987];
        for (i, key) in ["wrapS", "wrapT", "magFilter", "minFilter"].iter().enumerate() {
            if let Some(value) = sampler.get(key) {
                values[i] = value
                    .as_u64()
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| format!("texture {at}: sampler {key} must be a glTF enum"))?;
            }
            let valid = match i {
                0 | 1 => [10497, 33071, 33648].contains(&values[i]),
                2 => [9728, 9729].contains(&values[i]),
                _ => [9728, 9729, 9984, 9985, 9986, 9987].contains(&values[i]),
            };
            if !valid {
                return Err(format!(
                    "texture {at}: unsupported sampler {key} {}; use a glTF 2.0 sampler enum",
                    values[i]
                ));
            }
        }
        gltf.samplers.push(values);
    }
    for (at, description) in list(&root, "images").iter().enumerate() {
        // A picture's kind is told by its first bytes, never by its name: a JPEG is read
        // like a PNG (one beside the file when it is drawn, one inside when the model is
        // cooked).
        let uri = description["uri"].as_str();
        let image = match (uri, description["bufferView"].as_u64()) {
            (Some(uri), _) if uri.starts_with("data:") => Image::Inside(uri_bytes(uri, beside)?),
            (Some(uri), _) => Image::Beside(percent_decoded(uri)),
            (None, Some(view)) => Image::Inside(view_bytes(&root, &buffers, view as usize)?.to_vec()),
            (None, None) => return Err("an image has neither a uri nor a bufferView".to_owned()),
        };
        if let Image::Inside(bytes) = &image {
            let name = description["name"].as_str().unwrap_or("unnamed");
            // One the file calls a JPEG (its `mimeType`, or a data URI's) whose bytes
            // start as neither a JPEG nor a PNG: the file is refused, saying which.
            let said = description["mimeType"].as_str() == Some("image/jpeg")
                || uri.is_some_and(|uri| uri.starts_with("data:image/jpeg"));
            if said && !crate::jpeg::is(bytes) && !bytes.starts_with(b"\x89PNG") {
                return Err(format!(
                    "its picture {at} inside it {}by its `mimeType`, and its bytes do not start as one: the file is damaged. Export it again from the program that made it",
                    crate::jpeg::REFUSED
                ));
            }
            // A JPEG's own refusal is the cook's (model.rs), with its code, and a KTX2's.
            if !crate::jpeg::is(bytes) && !crate::ktx2::is(bytes) {
                crate::image::size(bytes).map_err(|reason| format!(
                    "its picture {at} ({name}): {reason}; convert the picture to PNG or JPEG and update or re-embed it in the model"
                ))?;
            }
        }
        gltf.images.push(image);
    }
    if plain {
        // A texture left naming a KTX2 picture has no plain one: told by the picture's
        // bytes inside the file, and by what the file calls one beside it.
        for at in &gltf.textures {
            let said = &list(&root, "images").get(*at).unwrap_or(&Value::Null)["mimeType"];
            let named = match gltf.images.get(*at) {
                Some(Image::Inside(bytes)) if crate::ktx2::is(bytes) => format!("its picture {at} inside it"),
                Some(Image::Beside(uri))
                    if uri.to_ascii_lowercase().ends_with(".ktx2") || said == "image/ktx2" =>
                {
                    format!("its picture {uri}")
                }
                _ => continue,
            };
            return Err(crate::ktx2_only(&named, crate::PLAIN_IN_MODEL, crate::THIS_MODEL));
        }
    }
    gltf.placed = placed(&root, &gltf.meshes)?;
    let names = crate::targets::names(&root);
    crate::targets::settle(&mut gltf, &names);
    gltf.faces = crate::rig::faces::vrm(&root, &names);
    Ok(gltf)
}

/// The extensions a file may require: what each changes in how it is read is read.
const READ: [&str; 3] = ["EXT_meshopt_compression", "KHR_mesh_quantization", "KHR_texture_basisu"];

/// Why a model packed with Draco is refused, and how to pack it so that it is read.
const DRACO: &str = "its geometry is packed with Draco (KHR_draco_mesh_compression), which this does not read; pack it with meshopt instead (`gltfpack -i MODEL.glb -o PACKED.glb -cc`, or glTF Transform's `meshopt`), or save it again unpacked";

/// A `.glb` file's JSON, or a `.gltf` file's, and its buffers, the packed ones
/// (`EXT_meshopt_compression`) unpacked: what everything else reads the file by.
pub(crate) fn open(
    file: &[u8],
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<(Value, Vec<Vec<u8>>), String> {
    let (json, bin) = if file.starts_with(GLB_MAGIC) { glb(file)? } else { (file.to_vec(), None) };
    let mut root: Value =
        serde_json::from_slice(&json).map_err(|error| format!("its JSON does not read: {error}"))?;
    let version = root["asset"]["version"].as_str().unwrap_or_default();
    if !version.starts_with("2.") {
        return Err(format!("it is glTF version \"{version}\"; this reads 2.0"));
    }
    let unread = |name: &&Value| !name.as_str().is_some_and(|name| READ.contains(&name));
    if let Some(required) = list(&root, "extensionsRequired").iter().find(unread) {
        if required == "KHR_draco_mesh_compression" {
            return Err(DRACO.to_owned());
        }
        return Err(format!(
            "it requires the extension {required}, which this does not read; save it again without it"
        ));
    }
    let mut buffers = buffers(&root, bin, beside)?;
    crate::meshopt::unpack(&mut root, &mut buffers)?;
    Ok((root, buffers))
}

/// The URIs of the files beside a glTF its buffers need: what the cook reads with it, and
/// hashes into its key. Pictures beside it are not among them; they are cooked on their own.
pub fn buffer_files(file: &[u8]) -> Vec<String> {
    let json = if file.starts_with(GLB_MAGIC) {
        glb(file).map(|(json, _)| json).unwrap_or_default()
    } else {
        file.to_vec()
    };
    let Ok(root) = serde_json::from_slice::<Value>(&json) else { return Vec::new() };
    let buffers = list(&root, "buffers").iter().filter(|buffer| !crate::meshopt::is_fallback(buffer));
    let uris = buffers.filter_map(|buffer| buffer["uri"].as_str());
    uris.filter(|uri| !uri.starts_with("data:")).map(percent_decoded).collect()
}

/// The URIs of the pictures beside a glTF that its materials' base colours, metal and
/// roughness are read from: what the cook that draws the model itself (`far.rs`) reads with
/// it.
pub(crate) fn painted_files(file: &[u8]) -> Vec<String> {
    let json = if file.starts_with(GLB_MAGIC) {
        glb(file).map(|(json, _)| json).unwrap_or_default()
    } else {
        file.to_vec()
    };
    let Ok(root) = serde_json::from_slice::<Value>(&json) else { return Vec::new() };
    let mut files: Vec<String> = Vec::new();
    let painted = |material: &Value| {
        ["baseColorTexture", "metallicRoughnessTexture"]
            .map(|picture| material["pbrMetallicRoughness"][picture]["index"].as_u64())
    };
    for texture in list(&root, "materials").iter().flat_map(painted) {
        let Some(texture) = texture.and_then(|at| list(&root, "textures").get(at as usize)) else { continue };
        let Some(image) = texture["source"].as_u64() else { continue };
        let uri = list(&root, "images").get(image as usize).and_then(|image| image["uri"].as_str());
        let Some(uri) = uri.filter(|uri| !uri.starts_with("data:")).map(percent_decoded) else { continue };
        if !files.contains(&uri) {
            files.push(uri);
        }
    }
    files
}

/// A 4×4 column-major product, `a × b`.
pub fn multiply(a: &[f32; 16], b: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|at| {
        let (column, row) = (at / 4, at % 4);
        (0..4).map(|k| a[k * 4 + row] * b[column * 4 + k]).sum()
    })
}

/// A node's own transform: its `matrix`, or its translation, rotation and scale.
pub(crate) fn local(node: &Value) -> [f32; 16] {
    let numbers = |key: &str, default: &[f32]| -> Vec<f32> {
        match node[key].as_array() {
            Some(list) if list.len() == default.len() => {
                list.iter().map(|value| value.as_f64().unwrap_or(0.0) as f32).collect()
            }
            _ => default.to_vec(),
        }
    };
    if node.get("matrix").is_some() {
        let matrix = numbers(
            "matrix",
            &[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        );
        return std::array::from_fn(|at| matrix[at]);
    }
    let t = numbers("translation", &[0.0; 3]);
    let q = numbers("rotation", &[0.0, 0.0, 0.0, 1.0]);
    let s = numbers("scale", &[1.0; 3]);
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    // The rotation's columns, each scaled, then the translation.
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    [
        r[0][0] * s[0],
        r[0][1] * s[0],
        r[0][2] * s[0],
        0.0,
        r[1][0] * s[1],
        r[1][1] * s[1],
        r[1][2] * s[1],
        0.0,
        r[2][0] * s[2],
        r[2][1] * s[2],
        r[2][2] * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

/// Every node of the default scene that draws a mesh, placed. A file with no scene draws
/// every node that is no other's child; one with no nodes at all, every mesh as it is.
fn placed(root: &Value, meshes: &[Mesh]) -> Result<Vec<Placed>, String> {
    const IDENTITY: [f32; 16] =
        [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let nodes = list(root, "nodes");
    if nodes.is_empty() {
        return Ok(meshes
            .iter()
            .enumerate()
            .map(|(mesh, m)| Placed { mesh, node: None, name: m.name.clone(), matrix: IDENTITY })
            .collect());
    }
    let scene = root["scene"].as_u64().unwrap_or(0) as usize;
    let tops: Vec<usize> = match list(root, "scenes").get(scene) {
        Some(scene) => list(scene, "nodes").iter().filter_map(Value::as_u64).map(|at| at as usize).collect(),
        None => {
            let children: Vec<u64> =
                nodes.iter().flat_map(|node| list(node, "children")).filter_map(Value::as_u64).collect();
            (0..nodes.len()).filter(|at| !children.contains(&(*at as u64))).collect()
        }
    };
    let mut out = Vec::new();
    let mut stack: Vec<(usize, [f32; 16], usize)> =
        tops.into_iter().rev().map(|at| (at, IDENTITY, 0)).collect();
    while let Some((at, parent, depth)) = stack.pop() {
        if depth > 64 {
            return Err("its nodes are nested more than 64 deep, or in a loop".to_owned());
        }
        let node =
            nodes.get(at).ok_or_else(|| format!("its scene names node {at}, which it does not have"))?;
        let matrix = multiply(&parent, &local(node));
        if let Some(mesh) = node["mesh"].as_u64().map(|at| at as usize) {
            let named = meshes
                .get(mesh)
                .ok_or_else(|| format!("a node names mesh {mesh}, which it does not have"))?;
            let name = node["name"].as_str().map_or_else(|| named.name.clone(), str::to_owned);
            out.push(Placed { mesh, node: Some(at), name, matrix });
        }
        for child in list(node, "children").iter().rev().filter_map(Value::as_u64) {
            stack.push((child as usize, matrix, depth + 1));
        }
    }
    Ok(out)
}

pub(crate) fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// A `.glb` file's JSON and its binary chunk.
pub(crate) fn glb(file: &[u8]) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let word =
        |at: usize| file.get(at..at + 4).map(|four| u32::from_le_bytes([four[0], four[1], four[2], four[3]]));
    let cut = || "the file ends in the middle of a chunk".to_owned();
    if word(4) != Some(2) {
        return Err("it is a .glb file of a version other than 2".to_owned());
    }
    let length = (word(8).ok_or_else(cut)? as usize).min(file.len());
    let (mut at, mut json, mut bin) = (12, None, None);
    while at + 8 <= length {
        let size = word(at).ok_or_else(cut)? as usize;
        let kind = word(at + 4).ok_or_else(cut)?;
        let body = file.get(at + 8..at + 8 + size).ok_or_else(cut)?;
        match kind {
            JSON_CHUNK if json.is_none() => json = Some(body.to_vec()),
            BIN_CHUNK if bin.is_none() => bin = Some(body.to_vec()),
            _ => {}
        }
        at += 8 + size;
    }
    Ok((json.ok_or("it has no JSON chunk")?, bin))
}

/// Every buffer's bytes: the `.glb`'s own for the first buffer with no URI, else what its
/// URI names.
fn buffers(
    root: &Value,
    bin: Option<Vec<u8>>,
    beside: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<Vec<u8>>, String> {
    let mut bin = bin;
    list(root, "buffers")
        .iter()
        .map(|buffer| {
            // Its views are packed in another: what it would hold is never read.
            if crate::meshopt::is_fallback(buffer) {
                return Ok(Vec::new());
            }
            let bytes = match buffer["uri"].as_str() {
                Some(uri) => uri_bytes(uri, beside)?,
                None => bin.take().ok_or("a buffer has no uri and the file has no binary chunk")?,
            };
            let length = buffer["byteLength"].as_u64().unwrap_or(0) as usize;
            if bytes.len() < length {
                return Err(format!("a buffer says it is {length} bytes and holds {}", bytes.len()));
            }
            Ok(bytes)
        })
        .collect()
}

/// What a URI names: a `data:` URI's own bytes, or a file beside the glTF.
fn uri_bytes(uri: &str, beside: &dyn Fn(&str) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    match uri.strip_prefix("data:") {
        Some(data) => {
            let (_, encoded) = data.split_once(";base64,").ok_or("a data: URI that is not base64")?;
            unbase64(encoded)
        }
        None => beside(&percent_decoded(uri)),
    }
}

fn percent_decoded(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|byte| (*byte as char).to_digit(16));
        match (bytes[at], hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                at += 3;
            }
            (byte, ..) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn unbase64(text: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    let (mut group, mut bits) = (0u32, 0);
    for letter in text.bytes().filter(|letter| !matches!(letter, b'=' | b'\n' | b'\r')) {
        let six = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return Err("a data: URI holds a letter that is not base64".to_owned()),
        };
        group = group << 6 | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((group >> bits) as u8);
        }
    }
    Ok(bytes)
}

fn view_bytes<'a>(root: &Value, buffers: &'a [Vec<u8>], view: usize) -> Result<&'a [u8], String> {
    let view = &root["bufferViews"][view];
    let buffer = buffers
        .get(view["buffer"].as_u64().unwrap_or(u64::MAX) as usize)
        .ok_or("a bufferView names no buffer")?;
    let start = view["byteOffset"].as_u64().unwrap_or(0) as usize;
    let length = view["byteLength"].as_u64().ok_or("a bufferView has no byteLength")? as usize;
    buffer
        .get(start..start + length)
        .ok_or_else(|| "a bufferView reaches past the end of its buffer".to_owned())
}

/// An accessor's elements as `f32`s, `width` of them each, normalised integers made
/// fractions as the specification says. A sparse one's (a morph target that moves a few
/// corners) are those of its view, or nought, with the ones it says itself over them.
pub(crate) fn floats(
    root: &Value,
    buffers: &[Vec<u8>],
    accessor: usize,
    width: usize,
) -> Result<Vec<f32>, String> {
    let accessor = &root["accessors"][accessor];
    let count = accessor["count"].as_u64().ok_or("an accessor has no count")? as usize;
    let kind = accessor["componentType"].as_u64().ok_or("an accessor has no componentType")?;
    let kind = (kind, accessor["normalized"].as_bool().unwrap_or(false));
    let mut out = match accessor["bufferView"].is_null() {
        true => vec![0.0; count * width],
        false => numbers(root, buffers, accessor, kind, (count, width))?,
    };
    let sparse = &accessor["sparse"];
    if let Some(said) = sparse["count"].as_u64() {
        let (at, values) = (&sparse["indices"], &sparse["values"]);
        let whole = at["componentType"].as_u64().unwrap_or(0);
        let at = numbers(root, buffers, at, (whole, false), (said as usize, 1))?;
        let values = numbers(root, buffers, values, kind, (said as usize, width))?;
        for (at, value) in at.into_iter().zip(values.chunks_exact(width)) {
            let from = at as usize * width;
            let over = out.get_mut(from..from + width);
            over.ok_or("a sparse accessor names an element it does not have")?.copy_from_slice(value);
        }
    }
    Ok(out)
}

/// `count` elements of `width` numbers of the kind given (a componentType, normalised or
/// not), from the bufferView and the byteOffset `at` names.
fn numbers(
    root: &Value,
    buffers: &[Vec<u8>],
    at: &Value,
    kind: (u64, bool),
    (count, width): (usize, usize),
) -> Result<Vec<f32>, String> {
    let size = match kind.0 {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        other => return Err(format!("an accessor of componentType {other}, which glTF does not have")),
    };
    let view = at["bufferView"].as_u64().ok_or("an accessor names no bufferView")? as usize;
    let bytes = view_bytes(root, buffers, view)?;
    let stride = root["bufferViews"][view]["byteStride"].as_u64();
    let stride = stride.map_or(size * width, |stride| stride as usize);
    let offset = at["byteOffset"].as_u64().unwrap_or(0) as usize;
    let mut out = Vec::with_capacity(count * width);
    for element in 0..count {
        for part in 0..width {
            let at = offset + element * stride + part * size;
            let raw = bytes.get(at..at + size).ok_or("an accessor reaches past the end of its bufferView")?;
            let value = match kind {
                (5126, _) => f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
                (5120, true) => (f32::from(raw[0] as i8) / 127.0).max(-1.0),
                (5121, true) => f32::from(raw[0]) / 255.0,
                (5122, true) => (f32::from(i16::from_le_bytes([raw[0], raw[1]])) / 32767.0).max(-1.0),
                (5123, true) => f32::from(u16::from_le_bytes([raw[0], raw[1]])) / 65535.0,
                (5120, false) => f32::from(raw[0] as i8),
                (5121, false) => f32::from(raw[0]),
                (5122, false) => f32::from(i16::from_le_bytes([raw[0], raw[1]])),
                (5123, false) => f32::from(u16::from_le_bytes([raw[0], raw[1]])),
                _ => u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as f32,
            };
            out.push(value);
        }
    }
    Ok(out)
}

/// An index accessor's elements, exactly.
fn indices(root: &Value, buffers: &[Vec<u8>], accessor: usize) -> Result<Vec<u32>, String> {
    let at = &root["accessors"][accessor];
    let count = at["count"].as_u64().ok_or("an accessor has no count")? as usize;
    let size = match at["componentType"].as_u64() {
        Some(5121) => 1,
        Some(5123) => 2,
        Some(5125) => 4,
        _ => return Err("indices that are not unsigned whole numbers".to_owned()),
    };
    let view = at["bufferView"].as_u64().ok_or("indices with no bufferView")? as usize;
    let bytes = view_bytes(root, buffers, view)?;
    let offset = at["byteOffset"].as_u64().unwrap_or(0) as usize;
    (0..count)
        .map(|element| {
            let start = offset + element * size;
            let raw =
                bytes.get(start..start + size).ok_or("indices reach past the end of their bufferView")?;
            Ok(match size {
                1 => u32::from(raw[0]),
                2 => u32::from(u16::from_le_bytes([raw[0], raw[1]])),
                _ => u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
            })
        })
        .collect::<Result<_, &str>>()
        .map_err(str::to_owned)
}

fn read_primitive(
    root: &Value,
    buffers: &[Vec<u8>],
    primitive: &Value,
    mesh: &str,
) -> Result<Primitive, String> {
    let attributes = &primitive["attributes"];
    let accessor = |name: &str| attributes[name].as_u64().map(|at| at as usize);
    let position = accessor("POSITION").ok_or_else(|| format!("{mesh}: a primitive with no POSITION"))?;
    let grouped3 = |flat: Vec<f32>| flat.as_chunks::<3>().0.to_vec();
    let positions = grouped3(floats(root, buffers, position, 3)?);
    let normals = accessor("NORMAL")
        .map(|at| floats(root, buffers, at, 3).map(grouped3))
        .transpose()?
        .unwrap_or_default();
    let tangents = accessor("TANGENT")
        .map(|at| floats(root, buffers, at, 4).map(|flat| flat.as_chunks::<4>().0.to_vec()))
        .transpose()?
        .unwrap_or_default();
    let uvs = accessor("TEXCOORD_0")
        .map(|at| floats(root, buffers, at, 2).map(|flat| flat.as_chunks::<2>().0.to_vec()))
        .transpose()?
        .unwrap_or_default();
    let indices = match primitive["indices"].as_u64() {
        Some(at) => indices(root, buffers, at as usize)?,
        None => (0..positions.len() as u32).collect(),
    };
    if indices.len() % 3 != 0 || indices.iter().any(|index| *index as usize >= positions.len()) {
        return Err(format!("{mesh}: a primitive's indices are not whole triangles of its vertices"));
    }
    let mut extras = Vec::new();
    for (name, at) in attributes.as_object().into_iter().flatten() {
        let Some(at) = at.as_u64().map(|at| at as usize) else { continue };
        let width = match root["accessors"][at]["type"].as_str() {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            _ => 0,
        };
        match name.as_str() {
            "POSITION" | "NORMAL" | "TANGENT" | "TEXCOORD_0" => {}
            "COLOR_0" if width == 3 || width == 4 => {
                let flat = floats(root, buffers, at, width)?;
                let colours = flat
                    .chunks_exact(width)
                    .flat_map(|c| [c[0], c[1], c[2], if width == 4 { c[3] } else { 1.0 }]);
                extras.push((name.clone(), 4, colours.collect()));
            }
            // The second uvs, which a material reads as `uv2` (a light map laid over a
            // whole model whose first uvs tile).
            "TEXCOORD_1" if width == 2 => {
                extras.push((name.clone(), 2, floats(root, buffers, at, 2)?));
            }
            custom if custom.starts_with('_') && width > 0 => {
                extras.push((name.clone(), width, floats(root, buffers, at, width)?));
            }
            _ => {}
        }
    }
    let held = crate::held::held(root, buffers, attributes, positions.len());
    extras.extend(held.map_err(|reason| format!("{mesh}: {reason}"))?.0);
    extras.sort_by(|a, b| a.0.cmp(&b.0));
    if extras.iter().any(|(_, width, values)| values.len() != positions.len() * width) {
        return Err(format!("{mesh}: a primitive's attributes do not all have one value a vertex"));
    }
    Ok(Primitive {
        positions,
        normals,
        tangents,
        uvs,
        extras,
        indices,
        material: primitive["material"].as_u64().map(|at| at as usize),
        levels: Vec::new(),
        targets: Vec::new(),
    })
}

fn read_material(material: &Value, at: usize) -> Material {
    let pbr = &material["pbrMetallicRoughness"];
    let number = |value: &Value, default: f32| value.as_f64().map_or(default, |value| value as f32);
    let texture = |value: &Value| value["index"].as_u64().map(|at| at as usize);
    let colour = pbr["baseColorFactor"].as_array();
    let base_colour = std::array::from_fn(|part| {
        colour.and_then(|colour| colour.get(part)).map_or(1.0, |value| number(value, 1.0))
    });
    let glow = material["emissiveFactor"].as_array();
    let emissive = std::array::from_fn(|part| {
        glow.and_then(|glow| glow.get(part)).map_or(0.0, |value| number(value, 0.0))
    });
    Material {
        name: material["name"].as_str().map_or_else(|| format!("material {at}"), str::to_owned),
        base_colour,
        metallic: number(&pbr["metallicFactor"], 1.0),
        roughness: number(&pbr["roughnessFactor"], 1.0),
        emissive,
        base_colour_texture: texture(&pbr["baseColorTexture"]),
        metallic_roughness_texture: texture(&pbr["metallicRoughnessTexture"]),
        normal_texture: texture(&material["normalTexture"]),
        occlusion_texture: texture(&material["occlusionTexture"]),
        emissive_texture: texture(&material["emissiveTexture"]),
        normal_scale: number(&material["normalTexture"]["scale"], 1.0),
        occlusion_strength: number(&material["occlusionTexture"]["strength"], 1.0),
        emissive_strength: number(
            &material["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"],
            1.0,
        ),
        alpha_mode: match material["alphaMode"].as_str().unwrap_or("OPAQUE") {
            "MASK" if material["extras"]["coverage"].as_bool() == Some(true) => "COVERAGE".to_owned(),
            mode => mode.to_owned(),
        },
        alpha_cutoff: number(&material["alphaCutoff"], 0.5),
        double_sided: material["doubleSided"].as_bool().unwrap_or(false),
        uv: transform(&pbr["baseColorTexture"]["extensions"]["KHR_texture_transform"]),
    }
}

/// A texture's `KHR_texture_transform` as offset x and y, rotation and scale x and y: none
/// (`[0, 0, 0, 1, 1]`) when it has none.
fn transform(given: &Value) -> [f32; 5] {
    let pair = |value: &Value, default: f32| {
        let at = |part: usize| value.get(part).and_then(Value::as_f64).map_or(default, |n| n as f32);
        [at(0), at(1)]
    };
    let [ox, oy] = pair(&given["offset"], 0.0);
    let [sx, sy] = pair(&given["scale"], 1.0);
    [ox, oy, given["rotation"].as_f64().map_or(0.0, |n| n as f32), sx, sy]
}
