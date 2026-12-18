//! The meshes scripts build, kept in the world by name: see `built.rs`.

use std::sync::Arc;

use super::{next_version, World};
use crate::built::{Built, Kept, MESHES};

impl World {
    /// The mesh a script built as `name`, as it is now. None when there is none.
    pub fn mesh(&self, name: &str) -> Option<&Built> {
        self.meshes.get(name).map(|kept| &*kept.mesh)
    }

    /// The hash of the content of the mesh built as `name` ([`Built::hash`]): two meshes
    /// with one hash are the same mesh. None when there is none.
    pub fn mesh_hash(&self, name: &str) -> Option<u64> {
        self.meshes.get(name).map(|kept| kept.hash)
    }

    /// The version of the last write of the mesh built as `name`, 0 when there is none: as
    /// [`World::state_version`] is to a state, the same version is the same write.
    pub fn mesh_version(&self, name: &str) -> u64 {
        self.meshes.get(name).map_or(0, |kept| kept.version)
    }

    /// Every mesh scripts built, with its name, in the order of the names.
    pub fn meshes(&self) -> impl Iterator<Item = (&str, &Built)> {
        self.meshes.iter().map(|(name, kept)| (name.as_str(), &*kept.mesh))
    }

    /// The version of the last time a mesh was built, rewritten or removed: one that has
    /// not changed since a look says no mesh changed. A copy keeps it.
    pub fn meshes_written(&self) -> u64 {
        self.meshes_written
    }

    /// Keeps `mesh` as the mesh `name`, in place of any there: removed when it has no
    /// corners. Refused, changing nothing, when it is not whole ([`Built::check`]), when
    /// a mesh may not have that name ([`crate::mesh_name_refused`]) or when it would be
    /// one more than [`MESHES`]; the error is a sentence.
    pub fn make_mesh(&mut self, name: &str, mesh: Built) -> Result<(), String> {
        if let Some(refused) = crate::built::mesh_name_refused(name) {
            return Err(format!("A mesh {refused}."));
        }
        mesh.check().map_err(|why| format!("The mesh \"{name}\" {why}."))?;
        if mesh.points.is_empty() {
            if self.meshes.remove(name).is_some() {
                self.meshes_written = next_version();
            }
            return Ok(());
        }
        if !self.meshes.contains_key(name) && self.meshes.len() >= MESHES {
            return Err(format!(
                "A world keeps at most {MESHES} meshes, and \"{name}\" would be one more: make a mesh with no corners to remove one."
            ));
        }
        self.meshes_written = next_version();
        let hash = mesh.hash();
        self.meshes
            .insert(name.to_owned(), Kept { mesh: Arc::new(mesh), hash, version: self.meshes_written });
        Ok(())
    }

    /// Writes new places for the corners of the mesh `name`, and their normals (none: made
    /// from the triangles where it is drawn), keeping its triangles, uvs and colours. While
    /// no copy of the world shares the mesh they are written into its own lists, so a
    /// rewrite asks for no memory. Refused, changing nothing, when there is no such mesh,
    /// when `points` (or `normals`) are not one a corner, or a number is not finite.
    pub fn rewrite_mesh(
        &mut self,
        name: &str,
        points: &[[f32; 3]],
        normals: &[[f32; 3]],
    ) -> Result<(), String> {
        let Some(kept) = self.meshes.get_mut(name) else {
            return Err(format!("There is no mesh \"{name}\" to rewrite: make it first."));
        };
        let corners = kept.mesh.points.len();
        if points.len() != corners || !(normals.is_empty() || normals.len() == corners) {
            let (given, what) = match points.len() == corners {
                true => (normals.len(), "normals"),
                false => (points.len(), "corners"),
            };
            return Err(format!(
                "The mesh \"{name}\" has {corners} corners, and its rewrite gives {given} {what}: a rewrite keeps the corners' count (make it again to change it)."
            ));
        }
        if points.iter().chain(normals).flatten().any(|number| !number.is_finite()) {
            return Err(format!("The rewrite of the mesh \"{name}\" has a number that is not finite."));
        }
        let mesh = Arc::make_mut(&mut kept.mesh);
        mesh.points.copy_from_slice(points);
        mesh.normals.clear();
        mesh.normals.extend_from_slice(normals);
        self.meshes_written = next_version();
        kept.hash = mesh.hash();
        kept.version = self.meshes_written;
        Ok(())
    }
}
