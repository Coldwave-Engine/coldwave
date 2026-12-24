//! Meshes a script builds (`mesh.make`), drawn from the world: a mesh is the world's
//! ([`frost_core::Built`]), so what a seek or a rollback put back is what is drawn, and the
//! renderer keeps of it only what it keeps of any model, by the version of its last write.
//!
//! A mesh new to the renderer is handed over as a model is, once. A mesh written again is
//! written over its own lists here and over its own buffers on the device
//! (`frost_gfx::Gfx::rewrite`), which grow only when it does: a mesh rewritten every frame
//! makes no buffer, asks for no memory once its lists have their size, and leaves every
//! other model's caches as they were.

use frost_core::{Built, World};
use frost_gfx::MeshData;

use crate::casting::ball;
use crate::meshes::Look;
use crate::Renderer;

/// The meshes of the world the renderer holds as models, by name, with the version of the
/// write each is as ([`World::mesh_version`]), and the parts to write over on the device.
#[derive(Debug, Default)]
pub(crate) struct Held {
    pub(crate) names: Vec<(String, u64)>,
    /// [`World::meshes_written`] when the world's meshes were last looked at.
    seen: Option<u64>,
    /// The parts written over since the last upload, and whether each is a speck's (a
    /// ribbon's mesh: in no shadow map).
    pub(crate) rewritten: Vec<(usize, bool)>,
}

/// How a script's mesh is painted: white and rough, coloured by its corners, lit on both
/// sides (a ribbon is seen from both).
fn look() -> Look {
    Look { double_sided: true, ..Look::default() }
}

/// Writes `mesh` into `data`, over what it held: into its own lists, so a mesh of the same
/// size asks for no memory. Normals a script left out are made from the triangles. With
/// `outlined`, a mesh an outline is drawn round, its seams too (`seams`).
fn fill(data: &mut MeshData, mesh: &Built, outlined: bool) {
    data.positions.clear();
    data.positions.extend_from_slice(&mesh.points);
    data.normals.clear();
    match mesh.normals.is_empty() {
        true => smooth(&mesh.points, &mesh.triangles, &mut data.normals),
        false => data.normals.extend_from_slice(&mesh.normals),
    }
    data.colors.clear();
    data.colors.extend(mesh.colors.iter().map(|rgb| {
        let [_, r, g, b] = rgb.to_be_bytes();
        [r, g, b, 255]
    }));
    data.uvs.clear();
    data.uvs.extend_from_slice(&mesh.uvs);
    data.indices.clear();
    data.indices.extend(mesh.triangles.iter().flatten());
    data.seams.clear();
    if outlined {
        seams(data);
    }
}

/// Works out the seams of a script's mesh, its corners whose smoothed normal is not their
/// own, as the cook works out a model's (`frost_assets::hull`), so a hard edge does not part
/// its outline. Only for a mesh an outline is drawn round, when its hull first goes on the
/// device and at each write after: a mesh no outline draws, a ribbon rewritten every frame,
/// pays nothing for it.
pub(crate) fn seams(data: &mut MeshData) {
    frost_assets::hull::seams_of(&data.positions, &data.normals, &mut data.seams);
}

/// Each corner's normal from the triangles it is a corner of: the sum of their faces'
/// normals, each as long as twice its triangle's area, made one long; straight up where it
/// is of no triangle with an area. In 32-bit floats, one operation at a time, so the same
/// bits on every machine.
pub(crate) fn smooth(points: &[[f32; 3]], triangles: &[[u32; 3]], into: &mut Vec<[f32; 3]>) {
    into.clear();
    into.resize(points.len(), [0.0; 3]);
    for &[a, b, c] in triangles {
        let [pa, pb, pc] = [a, b, c].map(|corner| points[corner as usize]);
        let (u, v) = ([0, 1, 2].map(|k| pb[k] - pa[k]), [0, 1, 2].map(|k| pc[k] - pa[k]));
        let face = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        for corner in [a, b, c] {
            let sum = &mut into[corner as usize];
            for k in 0..3 {
                sum[k] += face[k];
            }
        }
    }
    for normal in into.iter_mut() {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        *normal = match length > 0.0 && length.is_finite() {
            true => normal.map(|k| k / length),
            false => [0.0, 1.0, 0.0],
        };
    }
}

impl Renderer {
    /// Takes the world's meshes in as models, before a batch: each new one handed over,
    /// each written since written over its own, each the world has no more let go of.
    pub(crate) fn take_meshes(&mut self, world: &World) {
        // A script's mesh is a 3D world's ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return;
        }
        if self.solid.is_none() || self.held.seen == Some(world.meshes_written()) {
            return;
        }
        self.held.seen = Some(world.meshes_written());
        let gone = |(name, _): &(String, u64)| world.mesh_version(name) == 0;
        if self.held.names.iter().any(gone) {
            let names: Vec<String> =
                self.held.names.iter().filter(|held| gone(held)).map(|(n, _)| n.clone()).collect();
            self.held.names.retain(|held| !gone(held));
            self.forget_models(&names);
        }
        for (name, mesh) in world.meshes() {
            let version = world.mesh_version(name);
            match self.held.names.iter().position(|(known, _)| known == name) {
                Some(at) if self.held.names[at].1 == version => {}
                Some(at) => {
                    self.held.names[at].1 = version;
                    self.write_over(name, mesh);
                }
                None => {
                    self.held.names.push((name.to_owned(), version));
                    let mut data = MeshData::default();
                    fill(&mut data, mesh, false);
                    self.set_model(name, vec![(data, look())]);
                }
            }
        }
    }

    /// Lets go of the models `names`, meshes the world has no more.
    fn forget_models(&mut self, names: &[String]) {
        self.meshes.retain(|(name, _)| !names.contains(name));
        self.models_changed();
    }

    /// Writes the mesh `mesh` over the model `name` (one part, as every script's mesh is),
    /// and over its buffers on the device at the next upload; only its own bounds are
    /// worked out again.
    fn write_over(&mut self, name: &str, mesh: &Built) {
        self.rewrite_model(name, false, |data, outlined| fill(data, mesh, outlined));
    }

    /// Has `write` write the first part of the model `name` over, in its own lists (told
    /// whether an outline is drawn round it), and marks it to be written over its buffers on
    /// the device at the next upload; only its own bounds are worked out again. `speck` says
    /// it is drawn with the specks alone (a ribbon's mesh), which have no bounds, no levels
    /// and no shadow: nothing kept of those is touched.
    pub(crate) fn rewrite_model(&mut self, name: &str, speck: bool, write: impl FnOnce(&mut MeshData, bool)) {
        let Some(model) = self.meshes.iter().position(|(known, _)| known == name) else { return };
        let part: usize = self.meshes[..model].iter().map(|(_, parts)| parts.len()).sum();
        let outlined = self.on_device.get(part).is_some_and(frost_gfx::Mesh::has_hull);
        let Some((data, _)) = std::sync::Arc::make_mut(&mut self.meshes[model].1).first_mut() else { return };
        write(data, outlined);
        if part < self.on_device.len() && !self.held.rewritten.iter().any(|(known, _)| *known == part) {
            self.held.rewritten.push((part, speck));
        }
        if speck {
            return;
        }
        // Its ball and its reach, which is the same ball half as large again.
        if let Some(balls) = self.casting.balls.get_mut(part) {
            let own = ball(&data.positions);
            *balls = (own, own.map(|[x, y, z, r]| [x, y, z, r * 1.5]));
        }
        let own = crate::lods::around(&data.positions);
        if let Some(known) = self.lods.boxes.get_mut(model) {
            *known = own;
        }
        if let Some(entry) = self.lods.table.as_mut().and_then(|table| table.get_mut(model)) {
            entry.fit(own);
        }
        if self.has_lods() {
            self.lods.cache.forget();
        }
    }

    /// Writes each mesh written over since the last upload over its buffers on `gfx`.
    pub(crate) fn rewrite_meshes(&mut self, gfx: &mut frost_gfx::Gfx) -> Result<(), frost_gfx::GfxError> {
        for (part, speck) in self.held.rewritten.drain(..) {
            let data = self.meshes.iter().flat_map(|(_, parts)| parts.iter()).nth(part).map(|(data, _)| data);
            match (data, self.on_device.get_mut(part)) {
                (Some(data), Some(mesh)) if speck => gfx.rewrite_unshadowed(mesh, data)?,
                (Some(data), Some(mesh)) => gfx.rewrite(mesh, data)?,
                _ => {}
            }
        }
        Ok(())
    }
}
