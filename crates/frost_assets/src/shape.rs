//! The `shape` importer: a model written as text. `NAME.shape.toml` names parts, each one
//! solid with a place, a turn and a size, joined in the order written; the cook measures
//! how far every point of space is from that surface, meshes where the distance is nought,
//! and makes the model a glTF file becomes (`model.rs` takes it from here: welding, seams,
//! materials, the rig and its rig file's clips), so a `Mesh` draws it, a `Pose` plays it
//! and a `Collider` is made from it like any other.
//!
//! ```toml
//! detail = 0.02                # metres: the smallest thing kept (left out: a 64th of its longest side)
//! triangles = 1500             # the triangles it is thinned to (left out: 4000); many separate pieces keep more
//!
//! [material.iron]              # a material: color, rough, metal, glow
//! color = 0x3a3d42
//! metal = 1.0
//! rough = 0.45
//!
//! [bone.hips]                  # a joint: at, parent, mirror = "x" (its twin: `.l` becomes `.r`)
//! at = [0, 0.5, 0]             # `[bone.leg.l]` is the bone "leg.l": a name may have dots
//!
//! [part.body]                  # a part: one solid, then how it is placed and joined
//! box = [0.4, 0.3, 0.6]        # box, sphere, capsule, cylinder, cone, torus, wedge, lathe, extrude, tube
//! at = [0, 0.5, 0]             # where its middle is; turn = [x, y, z] degrees; round = metres
//! color = 0x8a5a2b             # or material = "iron"
//! bone = "hips"
//!
//! [part.hole]
//! cylinder = [0.05, 1]
//! at = [0, 0.5, 0]
//! op = "cut"                   # "union" (left out), "cut", "intersect"; blend = metres, a smooth join
//! in = "body"                  # joined into that part first; left out: into all before it
//! ```
//!
//! A part's `mirror` and `repeat` copy it with its pieces; `shell` hollows its solid, then
//! `taper`, `twist` and `bend` change it along its own y. `[socket.NAME]` is a named place on
//! a bone.
//!
//! Everything from the text to the bytes is worked out in 64 bits with `+ - * /` and square
//! roots (a turn's sine by `scatter::sin_cos`, a series), in a fixed order, so one text
//! cooks to one file on arm64, x86-64 and wasm32 (`tests.rs` holds the sums). A browser is
//! given what a desktop cooked.

// The submodules read these by `super::`.
mod build;
mod change;
mod contour;
mod field;
mod solid;
mod text;
mod thin;

#[cfg(test)]
mod tests;

pub(crate) use build::quaternion;
pub use text::{BONE_KEYS, KEYS, MATERIAL_KEYS, PART_KEYS, SOCKET_KEYS, SOLIDS};

use crate::gltf::Gltf;
use crate::rig::Rig;

use crate::is_shape as is;
use crate::SHAPE_END as END;

pub(crate) type V3 = [f64; 3];

/// What a part is made of, in its own frame: its middle at the origin, its length along y.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Solid {
    Box {
        half: V3,
    },
    Sphere {
        radii: V3,
    },
    /// `half` is half the way between the two ends' middles.
    Capsule {
        radius: f64,
        half: f64,
    },
    Cylinder {
        radius: f64,
        half: f64,
    },
    Cone {
        bottom: f64,
        top: f64,
        half: f64,
    },
    Torus {
        major: f64,
        minor: f64,
    },
    Wedge {
        half: V3,
    },
    Lathe {
        profile: Vec<[f64; 2]>,
    },
    Extrude {
        outline: Vec<[f64; 2]>,
        half: f64,
    },
    /// Each point with the tube's radius there.
    Tube {
        points: Vec<(V3, f64)>,
        flat: bool,
    },
}

/// How a part joins what is before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Union,
    Cut,
    Intersect,
}

/// Copies of a part.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Repeat {
    Line { count: u32, step: V3 },
    Ring { count: u32, axis: usize, centre: V3 },
}

/// One part: a solid placed in the model, with its pieces (the parts `in` it).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part {
    pub name: String,
    pub line: usize,
    pub solid: Solid,
    pub at: V3,
    /// Its own axes in the model, as the columns of a matrix.
    pub turn: [V3; 3],
    pub round: f64,
    pub taper: f64,
    /// Degrees a metre.
    pub twist: f64,
    pub bend: f64,
    pub shell: f64,
    pub op: Op,
    pub blend: f64,
    pub inside: Option<usize>,
    pub children: Vec<usize>,
    pub mirror: [bool; 3],
    pub repeat: Option<Repeat>,
    /// Its colour and material, by its place in [`Shape::paints`].
    pub paint: usize,
    /// Whether it says a colour or a material of its own: a cut that does paints what it cuts.
    pub painted: bool,
    pub bone: Option<usize>,
    /// The bone of its copy across x: its bone's twin, or its bone.
    pub other: Option<usize>,
}

/// A colour in a material's slot, and how long the hair of a `Fur` grows on it, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Paint {
    pub slot: usize,
    pub colour: [f64; 3],
    pub fur: f64,
}

/// A material of the model: the first is the plain one of parts that name none.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Slot {
    pub name: String,
    pub colour: [f64; 3],
    pub rough: f64,
    pub metal: f64,
    pub glow: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub at: V3,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Socket {
    pub name: String,
    pub bone: Option<usize>,
    pub at: V3,
    /// Degrees, as a part's.
    pub turn: V3,
}

/// What a shape file says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shape {
    pub detail: Option<f64>,
    pub triangles: u32,
    pub parts: Vec<Part>,
    pub paints: Vec<Paint>,
    pub slots: Vec<Slot>,
    pub bones: Vec<Bone>,
    pub sockets: Vec<Socket>,
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// `v` made one long; none when it has no length.
fn unit(v: V3) -> Option<V3> {
    let long = dot(v, v).sqrt();
    (long > 0.0).then(|| v.map(|x| x / long))
}

/// The sine and cosine of `degrees`, the same bits everywhere.
pub(crate) fn sin_cos(degrees: f64) -> (f64, f64) {
    // Whole quarter turns are exact.
    let quarters = degrees / 90.0;
    if quarters.fract() == 0.0 {
        return match (quarters as i64).rem_euclid(4) {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    crate::scatter::sin_cos(degrees * (std::f64::consts::PI / 180.0))
}

/// The turn about one axis by `degrees`, as a matrix's columns.
pub(crate) fn spun(axis: usize, degrees: f64) -> [V3; 3] {
    let (s, c) = sin_cos(degrees);
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut m = [[0.0; 3]; 3];
    m[axis][axis] = 1.0;
    (m[a][a], m[a][b]) = (c, s);
    (m[b][a], m[b][b]) = (-s, c);
    m
}

/// `a` after `b`, both as columns.
pub(crate) fn times(a: &[V3; 3], b: &[V3; 3]) -> [V3; 3] {
    b.map(|column| apply(a, column))
}

/// A point turned by a matrix given as its columns.
pub(crate) fn apply(m: &[V3; 3], p: V3) -> V3 {
    std::array::from_fn(|row| m[0][row] * p[0] + m[1][row] * p[1] + m[2][row] * p[2])
}

/// A scene's `turn`: about y, then its own x, then its own z, in degrees.
pub(crate) fn turned([x, y, z]: V3) -> [V3; 3] {
    times(&times(&spun(1, y), &spun(0, x)), &spun(2, z))
}

/// What a shape file is, said without meshing it: for `frost cook` and `assets.cooked`.
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    /// Its parts' names, in the order written.
    pub parts: Vec<String>,
    /// Its bones' names, a mirrored one's twin after it.
    pub bones: Vec<String>,
    /// Its sockets' names.
    pub sockets: Vec<String>,
    /// The detail it is meshed at, in metres: as written, or a 64th of its longest side.
    pub detail: f64,
    /// The triangles it is thinned to; many separate pieces keep more.
    pub triangles: u32,
}

/// What the shape file `source` says of itself; the cook's own refusal when it is wrong.
pub fn about(source: &[u8]) -> Result<About, String> {
    let shape = text::read(source)?;
    let field = field::Field::of(&shape);
    Ok(About {
        parts: shape.parts.iter().map(|part| part.name.clone()).collect(),
        bones: shape.bones.iter().map(|bone| bone.name.clone()).collect(),
        sockets: shape.sockets.iter().map(|socket| socket.name.clone()).collect(),
        detail: field.detail(),
        triangles: shape.triangles,
    })
}

/// The name of the mesh of the shape file at `path`: the file's, without its ending.
pub(crate) fn mesh_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    if is(name) {
        &name[..name.len() - END.len()]
    } else {
        name
    }
}

/// The rig of the shape file at `path`, with no clip, without meshing it.
pub(crate) fn rig(path: &str, source: &[u8]) -> Result<Rig, String> {
    Ok(build::rig(&text::read(source)?, mesh_name(path)))
}

/// A shape file as the model importer's own source: the meshes and materials a glTF file
/// would hold, and its rig.
pub(crate) fn read(path: &str, source: &[u8]) -> Result<(Gltf, Rig), String> {
    let shape = text::read(source)?;
    let field = field::Field::of(&shape);
    let detail = field.detail();
    let raw = contour::contour(&field, detail)?;
    build::build(&shape, &field, raw, detail, mesh_name(path))
}
