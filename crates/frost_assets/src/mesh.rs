//! A cooked model: what the `model` importer makes of a glTF file. Every mesh the file's
//! default scene draws, placed where the scene puts it (the nodes' transforms are in the
//! vertices), each primitive with one vertex buffer and a chain of index ranges from the
//! whole mesh (level 0) to the coarsest made, each with its error in the model's units;
//! then the materials, and the pictures they name. Little-endian throughout, every part
//! a multiple of 4 bytes; nothing inside is compressed (the archive compresses blobs), but
//! a primitive's numbers are laid out for it (`streams.rs`).
//!
//! ```text
//! "VMSH", version u32 (7), meshes u32, materials u32, images u32
//! a text:      length u32, UTF-8 bytes, zeros to a multiple of 4
//! a mesh:      name (a text), primitives u32
//! a primitive: material i32 (-1: none), flags u32 (1 normals, 2 tangents, 4 uvs),
//!              min f32×3, max f32×3, radius f32 (of the sphere about the box's centre
//!              that holds every vertex), vertices u32, indices u32 (every level's,
//!              together), index size u32 (2 or 4), levels u32, left out u32 (the
//!              file's triangles with no area, a vertex twice once welded, not kept),
//!              each level: first index u32, index count u32, error f32,
//!              the indices, places u32, then the vertices by column: how far back its
//!              place is among those before (0: a new one), the places' x, y and z, the
//!              normal's two, uv's two, the reserved one, the tangent's two and its sign
//!              (these three as they differ from those `tangents.rs` makes), zeros to a
//!              multiple of 4,
//!              extras u32, each extra: name (a text: `COLOR_0`, `JOINTS_0`, `WEIGHTS_0`, or a name the file's
//!              application gave, starting with `_`), width u32 (1 to 4), the numbers,
//!              f32, by column. The seams are worked out as it is read (`hull.rs`).
//!              Before 7: the vertices, 32 bytes each, the indices, zeros to a multiple
//!              of 4, the extras a vertex after another, and in 6 seams u32, each seam:
//!              vertex u32, normal snorm16×2 (octahedral)
//! a column:    each number's difference from the one before (a wrapping one of its own
//!              width, 2 or 4 bytes), turned round nought (0, -1, 1, -2 …), the lowest
//!              byte of every one, then the next of every one
//! a vertex:    position f32×3, normal snorm16×2 (octahedral), tangent snorm16×2
//!              (octahedral), uv f32×2, tangent sign snorm16 (±32767; 0 with no
//!              tangent), reserved u16. Octahedral: the unit vector divided by
//!              |x|+|y|+|z|; when z < 0, (x, y) becomes ((1-|y|)·sign x, (1-|x|)·sign y),
//!              sign 0 counting as +; each written as round(v·32767), clamped to ±1.
//!              [`from_octahedral`] reads it back; use it rather than another decoder.
//!              uv is glTF's: u right, v down the picture, as the file gave it.
//! a material:  name (a text), base colour f32×4, metallic f32, roughness f32,
//!              emissive f32×3, emissive strength f32, normal scale f32, occlusion
//!              strength f32, alpha cutoff f32, alpha mode u32 (0 opaque, 1 mask,
//!              2 blend), double-sided u32, five pictures i32 (-1: none): base colour,
//!              metallic-roughness (G roughness, B metal), normal, occlusion (R), emissive,
//!              uv f32×5: the base colour picture's texture transform, which every
//!              picture of the material is read through (offset x, y, rotation in
//!              radians, scale x, y; `0, 0, 0, 1, 1` for none; not in 2 and 3)
//!              in version 5, five samplers: wrap S, wrap T, mag, min (glTF enums, u32 each)
//! a picture:   colour u32 (1: colour, sampled through an sRGB view; 0: data, linear),
//!              file (a text: the picture's path beside the model, empty when it is
//!              inside), cooked length u32, a cooked texture (VTEX) of that length,
//!              zeros to a multiple of 4. A picture beside the model is cooked on its own
//!              by its path. Unread embedded pictures are refused during cooking.
//! rigged u32:  after the pictures, 1 when a rig follows, 2 a rig and then each of its
//!              clips' pace (f32: the ground a round covers over what it was made to, for
//!              clips carried over from another model), 2 more (3, 4) when after them come
//!              its shapes, 4 more (5 to 8) when after those comes the node its rig file
//!              says is its head (u32), else 0 (not in 2 and 3: a 3 always has a rig, a 2
//!              never)
//! a rig:       after the pictures (`rig.rs` writes and reads it):
//!              nodes u32, each: name (a text), parent i32, kind u32 (0: matrix f32×16;
//!              1: translation f32×3, rotation f32×4, scale f32×3); one a mesh above:
//!              node i32, skin i32; skins u32, each: joints u32, each joint's node u32,
//!              each its inverse bind matrix f32×16; clips u32, each: name (a text),
//!              seconds f32, loops u32, channels u32, each: node u32, path u32 (0 t,
//!              1 r, 2 s; 3 the weight of a shape, node being the shape), how u32 (0 step,
//!              1 linear, 2 cubic), keys u32, the times f32, values u32, the values f32
//! the shapes:  (`moves.rs`) shapes u32, each: name (a text), the joint it is part of u32;
//!              then for each primitive above: shapes u32, each: which u32, corners u32, a
//!              step f32, then by column the vertices, how far each moves along x, y and z
//!              (16-bit, in steps), how its normal changes (in 127ths), zeros to a multiple of 4
//! ```
//!
//! Made, when the file has none: flat normals, as glTF says a renderer should draw a mesh
//! without them; tangents, for a primitive with uvs, from each triangle's uv directions
//! summed at its corners and made square to the normal (Lengyel's method, not MikkTSpace).
//! A primitive placed by a transform that mirrors has its triangles turned back, so a
//! front face is counter-clockwise everywhere. The layout is agreed with the 3D renderer;
//! a change to it raises the version.

pub use crate::moves::{Moved, Moves};

const MAGIC: &[u8; 4] = b"VMSH";
/// 7 keeps vertices, indices and extras by column (`streams.rs`), and no seams;
/// 6 adds each primitive's seams (`hull.rs`); 5 per-slot samplers; 4 has texture
/// transforms and says whether a rig follows; 3 (always a rig) and 2 (never) have no
/// transform, and are read as none. A model before 6 has no seams.
const VERSION: u32 = 7;
/// The bytes of one vertex.
pub const VERTEX: usize = 32;
/// A material's texture transform when it has none: no offset, no rotation, scale 1.
pub const NO_TRANSFORM: [f32; 5] = [0.0, 0.0, 0.0, 1.0, 1.0];

/// What a primitive's vertices carry beside their place.
pub mod flags {
    /// Each vertex has a normal.
    pub const NORMALS: u32 = 1;
    /// Each vertex has a tangent and its sign.
    pub const TANGENTS: u32 = 2;
    /// Each vertex has texture coordinates.
    pub const UVS: u32 = 4;
}

/// One level of detail: a range of a primitive's indices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The first index of the range.
    pub first: u32,
    /// How many indices: three a triangle.
    pub count: u32,
    /// How far, at most, its surface lies from the whole mesh's, in the model's units.
    pub error: f32,
}

/// One primitive: its vertices, its indices and the levels they make.
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    /// The material it is drawn with, by its place in [`Model::materials`].
    pub material: Option<u32>,
    /// [`flags`] it has.
    pub flags: u32,
    /// The corners of the box around it.
    pub min: [f32; 3],
    /// See `min`.
    pub max: [f32; 3],
    /// The radius of the sphere about the box's centre that holds every vertex.
    pub radius: f32,
    /// The vertices, [`VERTEX`] bytes each.
    pub vertices: Vec<u8>,
    /// Every level's indices, one after another.
    pub indices: Vec<u32>,
    /// The levels, the whole mesh first.
    pub levels: Vec<Level>,
    /// How many of the file's triangles were left out: those with a vertex twice once
    /// the corners were welded, which have no area.
    pub left_out: u32,
    /// Further numbers a vertex carries, each a stream of its own after the vertices:
    /// its glTF name (`COLOR_0`, a skin's `JOINTS_0` and `WEIGHTS_0`, `JOINTS_1` and `WEIGHTS_1` for
    /// corners of more than four, or an application's own starting with `_`), how many
    /// numbers a vertex, and those numbers, f32, a vertex after another.
    pub extras: Vec<Extra>,
    /// Each vertex whose smoothed normal is not its own, in the vertices' order, with that
    /// normal (octahedral, as a vertex's): the normal of every vertex of its mesh at its
    /// place, averaged, which an outline's hull is pushed out along (`hull.rs`). A vertex
    /// not here is smoothed as it is.
    pub seams: Vec<(u32, [i16; 2])>,
    /// How the model's shapes move it, those that do ([`crate::rig::Rig::shapes`]).
    pub shapes: Vec<Moves>,
}

/// A stream of further numbers, one group a vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    /// Its name in the glTF file: `COLOR_0`, `JOINTS_0`, `WEIGHTS_0`, or one starting with `_`.
    pub name: String,
    /// Numbers a vertex: 1 to 4.
    pub width: u32,
    /// `width` numbers for each vertex, in the vertices' order.
    pub values: Vec<f32>,
}

/// One mesh of the model, where the scene puts it.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    /// Its node's name in the glTF file, or its mesh's, or `mesh N`.
    pub name: String,
    /// Its primitives.
    pub primitives: Vec<Primitive>,
}

/// How a material is blended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlphaMode {
    /// Alpha is ignored.
    Opaque,
    /// Drawn where alpha is at least the cutoff, else not at all.
    Mask,
    /// Blended by alpha.
    Blend,
    /// As `Mask`, its base colour picture's levels keeping the share its cutoff lets
    /// through (`Texture::keep_coverage`): a glTF `MASK` material whose `extras` say
    /// `"coverage": true`.
    Coverage,
}

/// A material, as glTF's metallic-roughness model has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// Its name in the glTF file, or `material N`.
    pub name: String,
    /// The base colour factor, linear, with alpha.
    pub base_colour: [f32; 4],
    /// The metal factor.
    pub metallic: f32,
    /// The roughness factor.
    pub roughness: f32,
    /// The emissive factor, linear.
    pub emissive: [f32; 3],
    /// How much the emissive colour is multiplied by (`KHR_materials_emissive_strength`).
    pub emissive_strength: f32,
    /// The normal map's strength.
    pub normal_scale: f32,
    /// The occlusion map's strength.
    pub occlusion_strength: f32,
    /// The alpha under which a masked material is not drawn.
    pub alpha_cutoff: f32,
    /// How alpha is used.
    pub alpha_mode: AlphaMode,
    /// Whether both faces are drawn.
    pub double_sided: bool,
    /// Pictures, by their place in [`Model::images`]: base colour, metallic-roughness,
    /// normal, occlusion, emissive.
    pub pictures: [Option<u32>; 5],
    /// Each picture slot's glTF wrap S, wrap T, magFilter and minFilter enums.
    /// Missing filters use linear/trilinear; absent wraps repeat.
    pub samplers: [[u32; 4]; 5],
    /// The texture transform every picture is read through: offset x and y, rotation in
    /// radians, scale x and y (`[0, 0, 0, 1, 1]` for none).
    pub uv: [f32; 5],
}

/// A picture a material names.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// Whether it is a colour (sampled through an sRGB view) rather than data.
    pub colour: bool,
    /// Its path beside the model, cooked on its own; empty when it is inside the model. With
    /// `cooked` too, the picture whole (a `VTEX` texture) that a page fetches while the game
    /// plays, `cooked` being a small level of it to draw until then.
    pub file: String,
    /// A picture inside the model, cooked (a `VTEX` texture); empty when it is beside it
    /// or could not be cooked. Read in place in the model's bytes: a model read from its
    /// blob holds each picture once, and decodes one only when it is asked for
    /// ([`Model::picture`]).
    pub cooked: Shared,
}

/// Bytes kept in a blob that is shared, not copied: a cooked picture inside a model's
/// bytes. Reads as the bytes (`&image.cooked`).
#[derive(Clone, Default)]
pub struct Shared {
    blob: std::sync::Arc<Vec<u8>>,
    from: usize,
    to: usize,
}

impl Shared {
    fn within(blob: &std::sync::Arc<Vec<u8>>, from: usize, to: usize) -> Self {
        if from == to {
            return Self::default();
        }
        Shared { blob: blob.clone(), from, to }
    }
}

impl From<Vec<u8>> for Shared {
    fn from(bytes: Vec<u8>) -> Self {
        let to = bytes.len();
        Shared { blob: std::sync::Arc::new(bytes), from: 0, to }
    }
}

impl std::ops::Deref for Shared {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.blob[self.from..self.to]
    }
}

impl PartialEq for Shared {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} bytes", self.len())
    }
}

/// A cooked model.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Model {
    /// Its nodes, skins and clips, when the file has a skin or a clip: what a `Mesh` with a
    /// `Pose` is posed by. None for a model that never moves its parts.
    pub rig: Option<crate::rig::Rig>,
    /// Its meshes, as the scene places them.
    pub meshes: Vec<Mesh>,
    /// The materials its primitives name.
    pub materials: Vec<Material>,
    /// The pictures its materials name.
    pub images: Vec<Image>,
}

impl Model {
    /// The model drawn at its level of detail `level` alone (1 or 2; a primitive with
    /// fewer levels at its coarsest), when it was cooked with coarser levels in it, as a
    /// shape is: the same vertices, that level's triangles. None for a model of one level.
    pub fn level(&self, level: usize) -> Option<Model> {
        let primitives = || self.meshes.iter().flat_map(|mesh| &mesh.primitives);
        if primitives().all(|primitive| primitive.levels.len() < 2) {
            return None;
        }
        let mut model = self.clone();
        for primitive in model.meshes.iter_mut().flat_map(|mesh| &mut mesh.primitives) {
            let at = level.min(primitive.levels.len().saturating_sub(1));
            primitive.levels = primitive.levels.get(at).copied().into_iter().collect();
        }
        Some(model)
    }
}

impl Primitive {
    /// How many vertices it has.
    pub fn vertex_count(&self) -> usize {
        self.vertices.len() / VERTEX
    }

    /// Refuses indices past `vertices` and levels past its indices.
    pub(crate) fn reaches(&self, vertices: usize) -> Result<(), String> {
        let past =
            |level: &Level| u64::from(level.first) + u64::from(level.count) > self.indices.len() as u64;
        if self.indices.iter().any(|index| *index as usize >= vertices) || self.levels.iter().any(past) {
            return Err("an index or a level reaches past what the primitive has".to_owned());
        }
        Ok(())
    }
}

/// Writes the parts of a cooked blob: words, floats, texts and byte runs, each padded to
/// a multiple of 4.
pub(crate) struct Writer(pub(crate) Vec<u8>);

impl Writer {
    pub(crate) fn words(&mut self, words: &[u32]) {
        for word in words {
            self.0.extend(word.to_le_bytes());
        }
    }
    pub(crate) fn floats(&mut self, floats: &[f32]) {
        for float in floats {
            self.0.extend(float.to_le_bytes());
        }
    }
    pub(crate) fn pad(&mut self) {
        while !self.0.len().is_multiple_of(4) {
            self.0.push(0);
        }
    }
    pub(crate) fn text(&mut self, text: &str) {
        self.words(&[text.len() as u32]);
        self.0.extend(text.as_bytes());
        self.pad();
    }
    pub(crate) fn bytes(&mut self, bytes: &[u8]) {
        self.words(&[bytes.len() as u32]);
        self.0.extend(bytes);
        self.pad();
    }
}

/// Reads the parts of a cooked blob, refusing what runs past its end.
pub(crate) struct Reader<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) at: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let part =
            self.bytes.get(self.at..self.at + count).ok_or("it ends in the middle of what it holds")?;
        self.at += count;
        Ok(part)
    }
    pub(crate) fn word(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }
    pub(crate) fn float(&mut self) -> Result<f32, String> {
        Ok(f32::from_le_bytes(self.take(4)?.try_into().expect("four bytes")))
    }
    pub(crate) fn floats<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut out = [0f32; N];
        for value in &mut out {
            *value = self.float()?;
        }
        Ok(out)
    }
    pub(crate) fn index(&mut self) -> Result<Option<u32>, String> {
        Ok(u32::try_from(self.word()? as i32).ok())
    }
    pub(crate) fn pad(&mut self) -> Result<(), String> {
        self.take((4 - self.at % 4) % 4).map(drop)
    }
    pub(crate) fn bytes(&mut self) -> Result<Vec<u8>, String> {
        let length = self.word()? as usize;
        let bytes = self.take(length)?.to_vec();
        self.pad()?;
        Ok(bytes)
    }
    /// An extra's name and how many numbers a vertex has of it.
    pub(crate) fn extra(&mut self) -> Result<(String, usize), String> {
        let (name, width) = (self.text()?, self.word()?);
        match width {
            1..=4 => Ok((name, width as usize)),
            _ => Err(format!("an extra stream of {width} numbers a vertex, which a model does not have")),
        }
    }
    pub(crate) fn text(&mut self) -> Result<String, String> {
        String::from_utf8(self.bytes()?).map_err(|_| "a name in it is not UTF-8".to_owned())
    }
}

impl Model {
    /// The cooked bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Writer(MAGIC.to_vec());
        out.words(&[
            VERSION,
            self.meshes.len() as u32,
            self.materials.len() as u32,
            self.images.len() as u32,
        ]);
        for mesh in &self.meshes {
            out.text(&mesh.name);
            out.words(&[mesh.primitives.len() as u32]);
            for primitive in &mesh.primitives {
                out.words(&[primitive.material.unwrap_or(u32::MAX), primitive.flags]);
                out.floats(&primitive.min);
                out.floats(&primitive.max);
                out.floats(&[primitive.radius]);
                let size = crate::streams::index_bytes(primitive.vertex_count()) as u32;
                out.words(&[
                    primitive.vertex_count() as u32,
                    primitive.indices.len() as u32,
                    size,
                    primitive.levels.len() as u32,
                    primitive.left_out,
                ]);
                for level in &primitive.levels {
                    out.words(&[level.first, level.count]);
                    out.floats(&[level.error]);
                }
                crate::streams::write(primitive, &mut out);
            }
        }
        for material in &self.materials {
            out.text(&material.name);
            out.floats(&material.base_colour);
            out.floats(&[material.metallic, material.roughness]);
            out.floats(&material.emissive);
            out.floats(&[material.emissive_strength, material.normal_scale, material.occlusion_strength]);
            out.floats(&[material.alpha_cutoff]);
            let mode = match material.alpha_mode {
                AlphaMode::Opaque => 0,
                AlphaMode::Mask => 1,
                AlphaMode::Blend => 2,
                AlphaMode::Coverage => 3,
            };
            out.words(&[mode, u32::from(material.double_sided)]);
            out.words(&material.pictures.map(|picture| picture.unwrap_or(u32::MAX)));
            out.floats(&material.uv);
            for sampler in material.samplers {
                out.words(&sampler);
            }
        }
        for image in &self.images {
            out.words(&[u32::from(image.colour)]);
            out.text(&image.file);
            out.bytes(&image.cooked);
        }
        // 2: a rig whose clips each say their pace after them (`rig.rs`); 2 more: its shapes;
        // 4 more: its head.
        let word = |rig: &crate::rig::Rig| {
            1 + u32::from(rig.paced())
                + 2 * u32::from(!rig.shapes.is_empty())
                + 4 * u32::from(rig.head.is_some())
        };
        out.words(&[self.rig.as_ref().map_or(0, word)]);
        if let Some(rig) = &self.rig {
            rig.write(&mut out);
            if !rig.shapes.is_empty() {
                crate::moves::write(&rig.shapes, &self.meshes, &mut out);
            }
            if let Some(head) = rig.head {
                out.words(&[head as u32]);
            }
        }
        out.0
    }

    /// Reads cooked bytes, or says why they are not a model this engine reads. The bytes
    /// are copied once; [`Model::from_blob`] keeps a blob it is given without a copy.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Self::from_blob(bytes.to_vec())
    }

    /// The picture at `at` among [`Model::images`], decoded now from the model's bytes:
    /// `None` for one that is not inside the model (beside it, or not cooked).
    pub fn picture(&self, at: usize) -> Option<Result<crate::Texture, String>> {
        let image = self.images.get(at).filter(|image| !image.cooked.is_empty())?;
        Some(crate::Texture::from_bytes(&image.cooked))
    }

    /// [`Model::from_bytes`] for a blob it keeps: its pictures are read in place in it, not
    /// copied out, so a model's pictures cost their bytes once, and decoded only on asking.
    pub fn from_blob(blob: Vec<u8>) -> Result<Self, String> {
        Self::from_shared(std::sync::Arc::new(blob))
    }

    /// [`Model::from_blob`] of bytes held elsewhere too (a file handed to the program),
    /// which its pictures then share rather than copy.
    pub fn from_shared(blob: std::sync::Arc<Vec<u8>>) -> Result<Self, String> {
        let bytes: &[u8] = &blob;
        let mut read = Reader { bytes, at: 0 };
        if read.take(4)? != MAGIC {
            return Err("it is not a cooked model".to_owned());
        }
        let version = read.word()?;
        if !(2..=VERSION).contains(&version) {
            return Err(format!("it is a model of version {version}; this engine reads 2 to {VERSION}"));
        }
        let (meshes, materials, images) = (read.word()?, read.word()?, read.word()?);
        let mut model = Model::default();
        for _ in 0..meshes {
            let name = read.text()?;
            let mut primitives = Vec::new();
            for _ in 0..read.word()? {
                let (material, flags) = (read.index()?, read.word()?);
                let (min, max, radius) = (read.floats::<3>()?, read.floats::<3>()?, read.float()?);
                let (vertices, indices, size, levels) =
                    (read.word()? as usize, read.word()? as usize, read.word()? as usize, read.word()?);
                let left_out = read.word()?;
                let mut chain = Vec::new();
                for _ in 0..levels {
                    let (first, count, error) = (read.word()?, read.word()?, read.float()?);
                    chain.push(Level { first, count, error });
                }
                if size != 2 && size != 4 {
                    return Err(format!("indices of {size} bytes, which a model does not have"));
                }
                let mut primitive = Primitive {
                    material,
                    flags,
                    min,
                    max,
                    radius,
                    levels: chain,
                    left_out,
                    vertices: Vec::new(),
                    indices: Vec::new(),
                    extras: Vec::new(),
                    seams: Vec::new(),
                    shapes: Vec::new(),
                };
                let counts = (vertices, indices, size);
                match version {
                    ..=6 => before_columns(&mut primitive, counts, version, &mut read)?,
                    _ => crate::streams::read(&mut primitive, counts, &mut read)?,
                }
                primitives.push(primitive);
            }
            let mut mesh = Mesh { name, primitives };
            if version > 6 {
                crate::hull::seams(&mut mesh);
            }
            model.meshes.push(mesh);
        }
        for _ in 0..materials {
            let name = read.text()?;
            let base_colour = read.floats::<4>()?;
            let [metallic, roughness] = read.floats::<2>()?;
            let emissive = read.floats::<3>()?;
            let [emissive_strength, normal_scale, occlusion_strength, alpha_cutoff] = read.floats::<4>()?;
            let alpha_mode = match read.word()? {
                0 => AlphaMode::Opaque,
                1 => AlphaMode::Mask,
                2 => AlphaMode::Blend,
                3 => AlphaMode::Coverage,
                other => return Err(format!("an alpha mode {other}, which a model does not have")),
            };
            let double_sided = read.word()? != 0;
            let mut pictures = [None; 5];
            for picture in &mut pictures {
                *picture = read.index()?;
            }
            let uv = if version < 4 { NO_TRANSFORM } else { read.floats::<5>()? };
            let mut samplers = [[10497, 10497, 9729, 9987]; 5];
            if version >= 5 {
                for sampler in &mut samplers {
                    for value in sampler {
                        *value = read.word()?;
                    }
                }
            }
            model.materials.push(Material {
                name,
                base_colour,
                metallic,
                roughness,
                emissive,
                emissive_strength,
                normal_scale,
                occlusion_strength,
                alpha_cutoff,
                alpha_mode,
                double_sided,
                pictures,
                samplers,
                uv,
            });
        }
        for _ in 0..images {
            let colour = read.word()? != 0;
            let file = read.text()?;
            let length = read.word()? as usize;
            let from = read.at;
            read.take(length)?;
            read.pad()?;
            model.images.push(Image { colour, file, cooked: Shared::within(&blob, from, from + length) });
        }
        let rigged = match version {
            2 => 0,
            3 => 1,
            _ => read.word()?,
        };
        if (1..=8).contains(&rigged) {
            let has = |what: u32| (rigged - 1) & what != 0;
            let mut rig = crate::rig::Rig::read_cooked(&mut read, model.meshes.len(), has(1))?;
            if has(2) {
                rig.shapes = crate::moves::read(&mut read, &mut model.meshes, rig.nodes.len())?;
            }
            if has(4) {
                let head = read.word()? as usize;
                if head >= rig.nodes.len() {
                    return Err("its rig says a head it has not".to_owned());
                }
                rig.head = Some(head);
            }
            rig.weighs()?;
            model.rig = Some(rig);
        }
        if read.at != bytes.len() {
            return Err("it has bytes after its last picture".to_owned());
        }
        let materials = model.materials.len() as u32;
        let named =
            model.meshes.iter().flat_map(|mesh| &mesh.primitives).filter_map(|primitive| primitive.material);
        let pictures = model.images.len() as u32;
        let shown = model.materials.iter().flat_map(|material| material.pictures).flatten();
        if named.chain(std::iter::empty()).any(|at| at >= materials)
            || shown.into_iter().any(|at| at >= pictures)
        {
            return Err("a primitive or a material names one the model does not have".to_owned());
        }
        Ok(model)
    }
}

/// Reads what a primitive of a model before version 7 keeps: whole vertices, indices, the
/// extras a vertex after another, and its seams in version 6.
fn before_columns(
    primitive: &mut Primitive,
    (vertices, indices, size): (usize, usize, usize),
    version: u32,
    read: &mut Reader<'_>,
) -> Result<(), String> {
    primitive.vertices = read.take(vertices.saturating_mul(VERTEX))?.to_vec();
    primitive.indices = read
        .take(indices.saturating_mul(size))?
        .chunks_exact(size)
        .map(|index| match size {
            2 => u32::from(u16::from_le_bytes([index[0], index[1]])),
            _ => u32::from_le_bytes([index[0], index[1], index[2], index[3]]),
        })
        .collect();
    read.pad()?;
    primitive.reaches(vertices)?;
    for _ in 0..read.word()? {
        let (name, width) = read.extra()?;
        let values = (0..vertices * width).map(|_| read.float()).collect::<Result<_, _>>()?;
        primitive.extras.push(Extra { name, width: width as u32, values });
    }
    for _ in 0..if version >= 6 { read.word()? } else { 0 } {
        let (vertex, normal) = (read.word()?, read.word()?);
        if vertex as usize >= vertices {
            return Err("a seam names a vertex the primitive does not have".to_owned());
        }
        primitive.seams.push((vertex, [normal as u16 as i16, (normal >> 16) as u16 as i16]));
    }
    Ok(())
}

/// A unit vector as two signed 16-bit numbers: its octahedral map.
pub fn octahedral(vector: [f32; 3]) -> [i16; 2] {
    let sum = vector[0].abs() + vector[1].abs() + vector[2].abs();
    if sum == 0.0 {
        return [0, 0];
    }
    let (mut x, mut y) = (vector[0] / sum, vector[1] / sum);
    if vector[2] < 0.0 {
        let sign = |value: f32| if value >= 0.0 { 1.0 } else { -1.0 };
        (x, y) = ((1.0 - y.abs()) * sign(x), (1.0 - x.abs()) * sign(y));
    }
    let snorm = |value: f32| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
    [snorm(x), snorm(y)]
}

/// The unit vector an octahedral map stands for.
pub fn from_octahedral(map: [i16; 2]) -> [f32; 3] {
    let (x, y) = (f32::from(map[0]) / 32767.0, f32::from(map[1]) / 32767.0);
    let z = 1.0 - x.abs() - y.abs();
    let fold = (-z).max(0.0);
    let (x, y) = (x + if x >= 0.0 { -fold } else { fold }, y + if y >= 0.0 { -fold } else { fold });
    let length = (x * x + y * y + z * z).sqrt();
    [x / length, y / length, z / length]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_reads_back_as_it_was_written() {
        let vertex = |x: f32| {
            let mut bytes = [0u8; VERTEX];
            bytes[..4].copy_from_slice(&x.to_le_bytes());
            bytes
        };
        let vertices: Vec<u8> = (0..4).flat_map(|at| vertex(at as f32)).collect();
        let model = Model {
            rig: None,
            meshes: vec![Mesh {
                name: "crate".into(),
                primitives: vec![Primitive {
                    material: Some(0),
                    flags: flags::NORMALS,
                    min: [0.0; 3],
                    max: [3.0, 0.0, 0.0],
                    radius: 1.5,
                    vertices,
                    indices: vec![0, 1, 2, 0, 2, 3, 0, 1, 3],
                    levels: vec![
                        Level { first: 0, count: 6, error: 0.0 },
                        Level { first: 6, count: 3, error: 0.5 },
                    ],
                    left_out: 2,
                    extras: vec![Extra { name: "COLOR_0".into(), width: 4, values: vec![1.25; 16] }],
                    // Worked out as it is read: its corners are at four places.
                    seams: Vec::new(),
                    shapes: Vec::new(),
                }],
            }],
            materials: vec![Material {
                name: "paint".into(),
                base_colour: [1.0, 0.5, 0.25, 1.0],
                metallic: 0.0,
                roughness: 0.8,
                emissive: [0.0; 3],
                emissive_strength: 1.0,
                normal_scale: 1.0,
                occlusion_strength: 1.0,
                alpha_cutoff: 0.5,
                alpha_mode: AlphaMode::Mask,
                double_sided: true,
                samplers: [[10497, 10497, 9729, 9987]; 5],
                pictures: [Some(0), None, Some(1), None, None],
                uv: [0.25, 0.0, 0.5, 4.0, 2.0],
            }],
            images: vec![
                Image { colour: true, file: "crate_c.jpg".into(), cooked: Vec::new().into() },
                Image { colour: false, file: String::new(), cooked: vec![1, 2, 3].into() },
            ],
        };
        let bytes = model.to_bytes();
        assert_eq!(bytes.len() % 4, 0);
        assert_eq!(Model::from_bytes(&bytes), Ok(model.clone()));
        // Read from its blob, a picture inside is the blob's own bytes, not a copy of them.
        let kept = Model::from_blob(bytes.clone()).unwrap();
        let inside = &kept.images[1].cooked;
        assert_eq!(**inside, [1, 2, 3]);
        let start = bytes.windows(3).position(|run| run == [1, 2, 3]).unwrap();
        assert_eq!(start % 4, 0, "a picture starts on a word");
        assert!(kept.picture(0).is_none(), "beside the model: nothing inside to decode");
        assert!(kept.picture(1).unwrap().is_err(), "three bytes are no texture, and it says so");
        assert!(Model::from_bytes(&bytes[..bytes.len() - 4]).is_err());
        assert_eq!(Model::from_bytes(b"VTEX").unwrap_err(), "it is not a cooked model");
    }

    #[test]
    fn a_parsed_model_keeps_its_blob_only_until_its_embedded_pictures_are_consumed() {
        let mut model = Model::default();
        model.images.push(Image { colour: true, file: "beside.png".into(), cooked: Shared::default() });
        let bytes = std::sync::Arc::new(model.to_bytes());
        let weak = std::sync::Arc::downgrade(&bytes);
        let parsed = Model::from_shared(bytes).unwrap();
        assert!(weak.upgrade().is_none(), "an empty image slice must not pin the model blob");
        assert_eq!(parsed, model);
        model.images.push(Image { colour: true, file: String::new(), cooked: vec![1, 2, 3].into() });
        let bytes = std::sync::Arc::new(model.to_bytes());
        let weak = std::sync::Arc::downgrade(&bytes);
        let mut parsed = Model::from_shared(bytes).unwrap();
        assert!(weak.upgrade().is_some(), "lazy embedded pictures still need their bytes");
        parsed.images[1].cooked = Shared::default();
        assert!(weak.upgrade().is_none(), "consumed pictures release the last blob owner");
    }

    #[test]
    fn a_normal_survives_its_octahedral_map_to_a_ten_thousandth() {
        for vector in
            [[0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.6, -0.48, -0.64], [-0.36, 0.48, 0.8]]
        {
            let back = from_octahedral(octahedral(vector));
            let off = (0..3).map(|at| (back[at] - vector[at]).abs()).fold(0.0, f32::max);
            assert!(off < 1e-4, "{vector:?} came back as {back:?}");
        }
    }
}
