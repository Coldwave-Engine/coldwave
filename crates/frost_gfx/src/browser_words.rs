//! A pass's commands as the C side reads them (`frost_webgpu_pass` in `browser.c`): four
//! numbers each, what to do and up to three numbers for it; a mesh's draw is preceded by
//! the commands that set its buffers, its paint and, for an outline's hull, its smoothed
//! normals.

use crate::batch::WRAPPED;
use crate::run::Command;
use crate::shelf::MIXED;

/// Writes `commands` into `out`, in place of what it held.
pub(super) fn encode(
    commands: &[Command],
    (images, meshes, sets): crate::run::Things<'_, super::Browser>,
    owned: &crate::stage::Owned,
    out: &mut Vec<u32>,
) {
    out.clear();
    // A flat mirror's target and what `taa` kept, which each pipeline that reads them binds
    // after it as group 3 (u32::MAX for none: a white pixel).
    #[cfg(feature = "mirror")]
    let mut reflections = [u32::MAX; 2];
    // The group a painted ground's pipeline reads its atlases from, each mesh its own.
    let mut by_mesh = None;
    for command in commands {
        if let Command::Pipeline(pipeline) = *command {
            by_mesh = owned.by_mesh(pipeline);
        }
        #[cfg(feature = "mirror")]
        match *command {
            Command::Reflections { mirror, kept } => {
                reflections = [mirror, kept].map(|target| target.unwrap_or(u32::MAX));
                continue;
            }
            Command::Pipeline(pipeline) if owned.mirror(pipeline) => {
                let [mirror, kept] = reflections;
                out.extend_from_slice(&[1, pipeline, 0, 0, 22, mirror, kept, 0]);
                continue;
            }
            _ => {}
        }
        let words: [u32; 4] = match *command {
            // A pipeline with pictures of its own binds them after it: their two numbers on
            // the C side in one word (0: white), then the group (`stage::Owned`).
            Command::Pipeline(pipeline) => match owned.of(pipeline) {
                Some((group, pictures)) => {
                    let slot = |at: usize| {
                        pictures[at]
                            .checked_sub(1)
                            .and_then(|at| images.get(at as usize))
                            .map_or(0, |image| image.picture)
                    };
                    out.extend_from_slice(&[1, pipeline, 0, 0]);
                    [17, slot(0) | slot(1) << 16, group, 0]
                }
                None => [1, pipeline, 0, 0],
            },
            // A picture is named by its number on the C side, 0 being the white pixel.
            Command::Uniforms(group) => [2, group, 0, 0],
            // A target bound as a picture: a glass box's backdrop.
            Command::Picture(group) => [18, group, 0, 0],
            // The twin's shelves, a set's (`shelf::Seen`), by their numbers on the C side, two to
            // a word, then whether they repeat. Shelf numbers stay under 65,536: one is a class
            // of picture, and many pictures share one.
            Command::Image(image) if image & MIXED != 0 => {
                let set = sets[(image & !(WRAPPED | MIXED)) as usize - 1];
                let slots =
                    set.map(|first| first.checked_sub(1).map_or(0, |at| images[at as usize].placed.1));
                let pair = |at: usize| slots[at] | slots[at + 1] << 16;
                out.extend_from_slice(&[20, pair(0), pair(2), pair(4)]);
                [21, pair(6), u32::from(image & WRAPPED != 0), 0]
            }
            // A picture is named by its number on the C side, 0 being the white pixel. With the
            // top bit set the picture is drawn repeating past its edges.
            Command::Image(image) | Command::Cookie(image) => {
                let picture = (image & !WRAPPED).checked_sub(1).map_or(0, |at| images[at as usize].picture);
                [
                    3,
                    picture,
                    u32::from(image & WRAPPED != 0),
                    u32::from(matches!(command, Command::Cookie(_))),
                ]
            }
            Command::Instances(buffer, bytes) => [4, buffer, bytes as u32, (bytes >> 32) as u32],
            Command::Draw { vertices, first, count } => [5, vertices, first, count],
            Command::Viewport { at, side } => [14, at[0] | at[1] << 16, side, 0],
            Command::Scissor([x, y, width, height]) => [16, x | y << 16, width | height << 16, 0],
            #[cfg(feature = "masks")]
            Command::Stencil(level) => [19, level, 0, 0],
            Command::Effect(group) | Command::View(group) => [6, group, 0, 0],
            #[cfg(feature = "mirror")]
            Command::Reflections { .. } => continue,
            Command::Shapes(buffer, bytes) => [7, buffer, bytes as u32, (bytes >> 32) as u32],
            Command::MeshInstances(buffer, bytes) => [10, buffer, bytes as u32, (bytes >> 32) as u32],
            Command::Mesh { mesh, first, count, tile, outline, .. } => {
                let Some(mesh) = meshes.get(mesh as usize) else { continue };
                // An outline's hull reads the mesh's smoothed normals beside its corners;
                // with none on the device it is not drawn (its arguments are kept in step).
                let hull = if outline { mesh.hull.map_or(u32::MAX, |(buffer, _)| buffer) } else { 0 };
                let (level, at) = tile.unwrap_or((0, 0));
                let Some(level) = mesh.levels.get(level as usize) else { continue };
                if level.tile == 0 {
                    out.extend_from_slice(&[8, level.corners, level.indices, level.count]);
                } else {
                    // A tile's own run of the level's corners, which its triangles name
                    // from 0: its first byte and its length, then the 16-bit triangles.
                    let from = u64::from(at) * level.tile;
                    if from + level.tile > level.size {
                        continue;
                    }
                    out.extend_from_slice(&[12, level.corners, from as u32, level.tile as u32]);
                    out.extend_from_slice(&[13, level.indices, level.count, 0]);
                }
                #[cfg(not(feature = "mirror"))]
                out.extend_from_slice(&[11, mesh.paint, 0, 0]);
                // Its top bit says a flat mirror's part (`images::Part`): not the group's.
                #[cfg(feature = "mirror")]
                out.extend_from_slice(&[11, mesh.paint & !(1 << 31), 0, 0]);
                if outline {
                    out.extend_from_slice(&[15, hull, 0, 0]);
                }
                if let (Some(group), Some(own)) = (by_mesh, mesh.own) {
                    out.extend_from_slice(&[17, own, group, 0]);
                }
                [9, first, count, 0]
            }
        };
        out.extend_from_slice(&words);
    }
}
