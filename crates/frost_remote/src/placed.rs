//! What `frost check` says of where a 3D game's scene puts things: a turn of all zeros, which
//! is no quaternion at all (the renderer and physics read it as no turn), and a place more
//! than 8 km from the origin, where 32-bit numbers keep only about a millimetre.

use std::path::{Path, PathBuf};

use frost_core::World;

/// How far from the origin a thing may be before its place is coarse: 8 km.
const FAR: f32 = 8000.0;

/// The warnings, one line each, starting with the code; none in a 2D game.
pub(crate) fn warnings(world: &World, file: &Path) -> Vec<(PathBuf, String)> {
    let Some(transform) = world.component("Transform") else { return Vec::new() };
    let column = |name| world.column_f32(transform, name);
    let (Some(xs), Some(ys), Some(zs)) = (column("x"), column("y"), column("z")) else { return Vec::new() };
    let (Some(qx), Some(qy), Some(qz), Some(qw)) = (column("qx"), column("qy"), column("qz"), column("qw"))
    else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entity in world.entities(transform) {
        let Some(at) = world.row(entity, transform) else { continue };
        let who = world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
        let file_name = frost_platform::slashed(file);
        if [qx.at(at), qy.at(at), qz.at(at), qw.at(at)] == [0.0; 4] {
            found.push((
                file.to_owned(),
                format!(
                    "W0453 {file_name}: {who} has a Transform turned by a quaternion of all zeros, which is no turn: it is drawn and moved unturned. Write `qw = 1`, or a turn in degrees: `turn = {{ y = 90 }}`."
                ),
            ));
        }
        // Where it is in the world: under a placed parent, where the parents put it.
        let place = match world.parent(entity) {
            Some(_) => {
                world.place(entity).map_or([xs.at(at), ys.at(at), zs.at(at)], |p| p.at.map(|n| n as f32))
            }
            None => [xs.at(at), ys.at(at), zs.at(at)],
        };
        let far = place.iter().map(|n| n.abs()).fold(0.0_f32, f32::max);
        if far > FAR {
            found.push((
                file.to_owned(),
                format!(
                    "W0454 {file_name}: {who} is {far} m from the origin. Past 8 km a 32-bit place keeps only about a millimetre, so things there shake and seams open. Build the place nearer the origin."
                ),
            ));
        }
    }
    found
}
