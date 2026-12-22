//! Meshes a script builds (`mesh.make`, `mesh.rewrite`): kept in the world by name, so a
//! snapshot holds each as it was, the world's bytes carry it and the checksum covers it.
//! What draws one and what collides with one read it from here and keep nothing of their
//! own that a seek could leave behind.
//!
//! A mesh is shared between a world and its copies until one of them writes it, and the
//! checksum reads each by a hash of its content worked out once when it is written: so a
//! snapshot copies no corner, a step that writes no mesh hashes none, and a mesh rewritten
//! every step is written into its own lists while no copy shares them.

use std::sync::Arc;

use crate::column::fnv;

/// The most corners a mesh a script builds has.
pub const MESH_CORNERS: usize = 65_536;
/// The most triangles a mesh a script builds has.
pub const MESH_TRIANGLES: usize = 131_072;
/// The most meshes scripts keep in one world.
pub const MESHES: usize = 256;

/// The shapes `Mesh.file` names without a file: a script's mesh may not be called so.
const SHAPES: [&str; 5] = ["box", "sphere", "plane", "capsule", "cylinder"];

/// A mesh a script built: its corners, its triangles (three corners each, counted from 0),
/// and for each corner a normal, a place in its pictures and a colour, each list either
/// empty (none given) or one a corner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    /// Each corner's place, in the frame of the thing whose `Mesh` names it.
    pub points: Vec<[f32; 3]>,
    /// Three corners a triangle, counted from 0.
    pub triangles: Vec<[u32; 3]>,
    /// Each corner's normal; empty: made from the triangles where it is drawn.
    pub normals: Vec<[f32; 3]>,
    /// Each corner's place in its pictures, u right and v down; empty: 0, 0.
    pub uvs: Vec<[f32; 2]>,
    /// Each corner's colour, `0xRRGGBB`; empty: white.
    pub colors: Vec<u32>,
}

impl Built {
    /// What is wrong with it, in words that follow "the mesh ": a list of the wrong length,
    /// a triangle that names a corner it has not, a number that is not finite, or more
    /// than a mesh may have.
    pub fn check(&self) -> Result<(), String> {
        let corners = self.points.len();
        if corners > MESH_CORNERS {
            return Err(format!("has {corners} corners, and a mesh has at most {MESH_CORNERS}"));
        }
        if self.triangles.len() > MESH_TRIANGLES {
            return Err(format!(
                "has {} triangles, and a mesh has at most {MESH_TRIANGLES}",
                self.triangles.len()
            ));
        }
        for (what, count) in
            [("normals", self.normals.len()), ("uvs", self.uvs.len()), ("colors", self.colors.len())]
        {
            if count != 0 && count != corners {
                return Err(format!("has {corners} corners and {count} {what}: give one a corner, or none"));
            }
        }
        if let Some(corner) = self.triangles.iter().flatten().find(|corner| **corner as usize >= corners) {
            return Err(format!("has a triangle that names corner {} of its {corners}", corner + 1));
        }
        let finite = self
            .points
            .iter()
            .flatten()
            .chain(self.normals.iter().flatten())
            .chain(self.uvs.iter().flatten());
        if finite.into_iter().any(|number| !number.is_finite()) {
            return Err("has a number that is not finite".to_owned());
        }
        Ok(())
    }

    /// About how many bytes its lists take.
    pub fn bytes(&self) -> usize {
        self.points.len() * 12
            + self.triangles.len() * 12
            + self.normals.len() * 12
            + self.uvs.len() * 8
            + self.colors.len() * 4
    }

    /// The hash of its content, as the checksum reads it: every number by its bits.
    pub fn hash(&self) -> u64 {
        hash_lists(&self.points, &self.triangles, &self.normals, &self.uvs, &self.colors)
    }

    /// [`Built::hash`] of a mesh of these corners and triangles alone, with no normals,
    /// uvs or colours: what a model's shape is known by to whatever collides with it.
    pub fn shape_hash(points: &[[f32; 3]], triangles: &[[u32; 3]]) -> u64 {
        hash_lists(points, triangles, &[], &[], &[])
    }
}

fn hash_lists(
    points: &[[f32; 3]],
    triangles: &[[u32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    colors: &[u32],
) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325;
    let mut list = |count: usize, bytes: &mut dyn Iterator<Item = [u8; 4]>| {
        fnv(&mut hash, &(count as u64).to_le_bytes());
        for four in bytes {
            fnv(&mut hash, &four);
        }
    };
    let bits = |n: &f32| crate::data::bits32(*n).to_le_bytes();
    list(points.len(), &mut points.iter().flatten().map(bits));
    list(triangles.len(), &mut triangles.iter().flatten().map(|n| n.to_le_bytes()));
    list(normals.len(), &mut normals.iter().flatten().map(bits));
    list(uvs.len(), &mut uvs.iter().flatten().map(bits));
    list(colors.len(), &mut colors.iter().map(|n| n.to_le_bytes()));
    hash
}

/// Why a script's mesh may not be called `name`, in words that follow "a mesh ": an
/// empty name, a model file's or a shape's. None when it may.
pub fn mesh_name_refused(name: &str) -> Option<String> {
    let lower = name.to_ascii_lowercase();
    if name.is_empty() {
        Some("needs a name, which `Mesh.file` names it by".to_owned())
    } else if lower.ends_with(".glb") || lower.ends_with(".gltf") || lower.ends_with(".shape.toml") {
        Some(format!("may not be called \"{name}\", a model file's name: `Mesh.file` would name the file"))
    } else if SHAPES.contains(&name) {
        Some(format!("may not be called \"{name}\", the name of a built-in shape"))
    } else {
        None
    }
}

crate::bytes_struct!(Built { points, triangles, normals, uvs, colors });

/// One mesh as a world keeps it: shared with the world's copies, with the hash of its
/// content and the version of its last write.
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    pub(crate) mesh: Arc<Built>,
    pub(crate) hash: u64,
    pub(crate) version: u64,
}
