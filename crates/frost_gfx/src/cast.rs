//! The shadow maps a frame draws before its passes: the sun's (one map, or its cascades,
//! each in its square of it), the one spot's, and the atlas of the other lights that cast
//! shadows. A square that holds what the frame asks is kept (`kept.rs`).

use super::draws::shadow_key;
use super::instances::kept::ATLAS;
use super::{Atlas, BufferUse, Command, Dest, Device, Runner, Shadows};
use crate::batch::{Batch, MeshDraw, View3, MESH_INSTANCE_BYTES, SHADOW_SIDE, VIEW_BYTES};
use crate::error::GfxError;
use crate::graph::{Format, MaterialSpec};
use crate::raster::Mode;
use crate::{ShadowFace, ATLAS_FACES, CASCADES};

impl Runner {
    /// Draws one requested shadow map, allocating it on first use: the squares of it that do
    /// not hold what this frame asks (`kept.rs`), each cleared to far when the others are
    /// kept, or the whole map cleared when none is. Returns its draws; None when disabled or a
    /// material pipeline could not be made.
    pub(super) fn shadows<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &Batch<'_>,
        meshes: &[D::Mesh],
        which: usize,
    ) -> Option<u64> {
        let shadow = match which {
            0 => batch.view.shadow?,
            _ => batch.view.spot_shadow?.shadow,
        };
        let placed = self.meshes.as_mut()?;
        let side = if which == 0 { SHADOW_SIDE } else { crate::SPOT_SHADOW_SIDE };
        if placed.shadows[which].is_none() {
            let pipelines = cast_pipelines(device, &self.graph.materials)?;
            let map = device.target(Format::Depth, side, side, 1, false);
            // Separate buffers: queue writes must not replace the sun's matrix before
            // both recorded passes have been submitted.
            let buffer = (which == 1).then(|| device.buffer(VIEW_BYTES, BufferUse::Uniform));
            let cast = device.shadow_group(buffer.unwrap_or(placed.view), placed.joints.0);
            placed.shadows[which] = Some(Shadows { map, buffer, cast, pipelines, cascades: Vec::new() });
        }
        // The squares: the sun's cascades, each its square of the map, the nearest's matrix
        // the view's own; or the whole map.
        let one = [Some(ShadowFace { shadow, at: [0, 0], side })];
        let squares = match which {
            0 if batch.view.cascades.iter().any(Option::is_some) => &batch.view.cascades[..],
            _ => &one[..],
        };
        let mut redrawn = [false; CASCADES];
        for (at, square) in squares.iter().enumerate() {
            redrawn[at] = square.is_some_and(|square| !placed.kept.squares.holds(which, &square));
        }
        // Every square drawn: the map cleared whole by the first, as a map always was.
        let whole = squares.iter().zip(redrawn).all(|(square, redrawn)| square.is_none() || redrawn);
        let mut clear = whole;
        counted(squares.iter().flatten().count(), redrawn.iter().filter(|r| **r).count());
        let mut calls = 0;
        for (at, square) in squares.iter().enumerate() {
            let Some(square) = square.filter(|_| redrawn[at]) else { continue };
            // The sun's cascades past the nearest each have a bit of their own, after the spot's.
            let bit = if which == 0 && at > 0 { 18 + at as u32 } else { 17 + which as u32 };
            placed.select(device, batch, bit, square.shadow.clip, false);
            let shadows = placed.shadows[which].as_mut()?;
            let cast = match (at, shadows.buffer) {
                (0, None) => shadows.cast,
                (0, Some(buffer)) => {
                    let view = View3 { shadow: Some(shadow), ..batch.view.clone() };
                    device.write(buffer, &view.uniform());
                    shadows.cast
                }
                _ => {
                    // A buffer a cascade, as the atlas has a buffer a face.
                    while shadows.cascades.len() < at {
                        let buffer = device.buffer(VIEW_BYTES, BufferUse::Uniform);
                        shadows.cascades.push((buffer, device.shadow_group(buffer, placed.joints.0)));
                    }
                    let (buffer, cast) = shadows.cascades[at - 1];
                    let view = View3 { shadow: Some(square.shadow), ..batch.view.clone() };
                    device.write(buffer, &view.uniform());
                    cast
                }
            };
            self.commands.clear();
            if squares.len() > 1 {
                self.commands.push(Command::Viewport { at: square.at, side: square.side });
            }
            let (pipelines, far) = shadows.pipelines.split_at(shadows.pipelines.len() - 1);
            if !whole {
                farther(&mut self.commands, far[0], cast);
            }
            let (drawn, _) = cast_draws(
                &mut self.commands,
                (placed.instances, &placed.kept.draws),
                pipelines,
                &self.skinned,
                cast,
                meshes.len(),
            );
            calls += drawn;
            let name = if which == 0 { "shadow.sun" } else { "shadow.spot" };
            let map = shadows.map;
            device.pass(
                name,
                Dest::Nothing,
                Some((map, clear)),
                None,
                &self.commands,
                (&[], meshes, &[]),
                None,
            );
            placed.kept.squares.drew(which, square, clear);
            clear = false;
        }
        Some(calls)
    }
}

impl Runner {
    /// Draws the shadow atlas: every face of `batch.view.faces` that does not hold what this
    /// frame asks (`kept.rs`), each into its square, of the meshes whose bounds meet it
    /// (`batch.atlas_casts`). Returns its draws; None when no face is asked for, or a
    /// material pipeline could not be made.
    pub(super) fn atlas<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &Batch<'_>,
        meshes: &[D::Mesh],
    ) -> Option<u64> {
        if batch.view.faces.iter().all(Option::is_none) {
            return None;
        }
        let placed = self.meshes.as_mut()?;
        if placed.atlas.is_none() {
            let pipelines = cast_pipelines(device, &self.graph.materials)?;
            let map = device.target(Format::Depth, crate::ATLAS_SIDE, crate::ATLAS_SIDE, 1, false);
            placed.atlas = Some(Atlas { map, faces: Vec::new(), pipelines });
        }
        let faces = &batch.view.faces;
        let mut redrawn = [false; ATLAS_FACES];
        for (at, face) in faces.iter().enumerate() {
            redrawn[at] = face.is_some_and(|face| !placed.kept.squares.holds(ATLAS, &face));
        }
        let whole = faces.iter().zip(redrawn).all(|(face, redrawn)| face.is_none() || redrawn);
        let mut clear = whole;
        counted(faces.iter().flatten().count(), redrawn.iter().filter(|r| **r).count());
        let (mut calls, mut casters) = (0u64, 0u64);
        for (at, face) in faces.iter().enumerate() {
            let Some(face) = face.filter(|_| redrawn[at]) else { continue };
            placed.select(device, batch, at as u32, face.shadow.clip, false);
            let atlas = placed.atlas.as_mut()?;
            // A buffer a face: queue writes must not replace one face's matrix before every
            // face's draws have been submitted.
            while atlas.faces.len() <= at {
                let buffer = device.buffer(VIEW_BYTES, BufferUse::Uniform);
                atlas.faces.push((buffer, device.shadow_group(buffer, placed.joints.0)));
            }
            let (buffer, cast) = atlas.faces[at];
            device.write(buffer, &View3 { shadow: Some(face.shadow), ..batch.view.clone() }.uniform());
            self.commands.clear();
            self.commands.push(Command::Viewport { at: face.at, side: face.side });
            let (pipelines, far) = atlas.pipelines.split_at(atlas.pipelines.len() - 1);
            if !whole {
                farther(&mut self.commands, far[0], cast);
            }
            let (drawn, cast) = cast_draws(
                &mut self.commands,
                (placed.instances, &placed.kept.draws),
                pipelines,
                &self.skinned,
                cast,
                meshes.len(),
            );
            calls += drawn;
            casters += cast;
            let map = atlas.map;
            device.pass(
                "shadow.atlas",
                Dest::Nothing,
                Some((map, clear)),
                None,
                &self.commands,
                (&[], meshes, &[]),
                None,
            );
            placed.kept.squares.drew(ATLAS, face, clear);
            clear = false;
        }
        frost_profile::count("atlas_casters", casters);
        Some(calls)
    }
}

impl super::Meshes {
    /// Makes every group a shadow is drawn with again, over the frame's floats as they are
    /// now (`skin.rs` makes them again when they grow or the sky takes other rows): the sun's
    /// and the spot's, each of the sun's cascades past the nearest, and each face of the atlas.
    pub(crate) fn rebind_casts<D: Device + ?Sized>(&mut self, device: &mut D) {
        let (view, joints) = (self.view, self.joints.0);
        let mut again = |buffer: u32, cast: &mut u32| {
            device.free_group(*cast);
            *cast = device.shadow_group(buffer, joints);
        };
        for shadows in self.shadows.iter_mut().flatten() {
            again(shadows.buffer.unwrap_or(view), &mut shadows.cast);
            for (buffer, cast) in &mut shadows.cascades {
                again(*buffer, cast);
            }
        }
        for (buffer, cast) in self.atlas.iter_mut().flat_map(|atlas| &mut atlas.faces) {
            again(*buffer, cast);
        }
    }
}

/// Counts a map's squares this frame: those drawn again and those kept as they were.
fn counted(asked: usize, drawn: usize) {
    frost_profile::count("shadow_squares_drawn", drawn as u64);
    frost_profile::count("shadow_squares_kept", (asked - drawn) as u64);
}

/// Pushes what clears the square a viewport chose to far, with the pipeline `far` and the
/// view group `cast`, when a map keeps its other squares.
fn farther(commands: &mut Vec<Command>, far: u32, cast: u32) {
    commands.push(Command::Pipeline(far));
    commands.push(Command::View(cast));
    commands.push(Command::Draw { vertices: 3, first: 0, count: 1 });
}

/// Each material's casting pipeline, then a ground's tiles', then the one that clears a
/// square to far. None when one could not be made.
fn cast_pipelines<D: Device + ?Sized>(device: &mut D, materials: &[MaterialSpec]) -> Option<Vec<u32>> {
    let pipelines: Result<Vec<u32>, GfxError> = (0..=materials.len() as u32)
        .chain([crate::stage::GROUND, crate::stage::FAR])
        .map(|material| device.shadow_pipeline(materials, material, Mode::default()))
        .collect();
    pipelines.ok()
}

/// Pushes the commands that draw the `draws` kept for a shadow map, whose instances are in
/// the buffer `instances` (after any viewport already pushed): those, then a run of draws for each mesh, material and tile,
/// with `pipelines` (each material's, the last a ground's tiles') and the view group
/// `cast`. Returns the draws and how many things they cast.
fn cast_draws(
    commands: &mut Vec<Command>,
    (instances, draws): (u32, &[MeshDraw]),
    pipelines: &[u32],
    skinned: &crate::skin::Skinned,
    cast: u32,
    meshes: usize,
) -> (u64, u64) {
    // A speck casts no shadow.
    if !draws.is_empty() {
        commands.push(Command::MeshInstances(instances, (draws.len() * MESH_INSTANCE_BYTES) as u64));
    }
    let (mut first, mut calls, mut casters, mut bound) = (0, 0, 0, None);
    while first < draws.len() {
        let key = shadow_key(&draws[first]);
        let count = draws[first..].iter().take_while(|draw| shadow_key(draw) == key).count();
        let (mesh, material, tile, skin, adds) = key;
        // Only tiles in at least one shadow volume were retained as casters, and light
        // that is added to what is behind it casts no shadow.
        if adds || tile.is_some_and(|tile| !tile.casts) || (mesh as usize) >= meshes {
            first += count;
            continue;
        }
        let wanted = match (tile, skinned.shadow(material, skin)) {
            // A scatter's far places, from their cards (`impostor.rs`).
            _ if draws[first].impostors => skinned.far.cards,
            (Some(_), _) => pipelines.last().copied(),
            (None, Some(bent)) => Some(bent),
            (None, None) => pipelines.get(material as usize).or(pipelines.first()).copied(),
        };
        let Some(wanted) = wanted else {
            first += count;
            continue;
        };
        if bound != Some(wanted) {
            commands.push(Command::Pipeline(wanted));
            commands.push(Command::View(cast));
            bound = Some(wanted);
        }
        let tile = tile.map(|tile| (tile.level, tile.at));
        commands.push(Command::Mesh {
            mesh,
            first: first as u32,
            count: count as u32,
            tile,
            opaque: false,
            outline: false,
        });
        calls += 1;
        casters += count as u64;
        first += count;
    }
    (calls, casters)
}
