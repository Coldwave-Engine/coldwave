//! What `frost cook FILE.shape.toml` says a shape became, and `frost cook FILE --stills
//! OUT.png`: a model drawn alone from four fixed sides, with no game, so an agent that
//! changed a shape's text sees it in one call. The pictures are `assets.picture`'s
//! (`frost_remote::stills`), which a served game answers the same.

use std::path::Path;

use frost_platform::slashed;

use crate::export::grouped;
use crate::run::RunError;

/// The sides `--stills` draws, left to right, and each picture's size.
const SIDES: [&str; 4] = ["front", "side", "top", "three-quarter"];
const SIZE: (u32, u32) = (512, 512);

/// Says what the shape file `source` became as `model`: its parts, bones and sockets by
/// name, its triangles against what it asked for, its detail and its box.
pub(crate) fn said(source: &[u8], model: &frost_assets::Model) {
    let Ok(about) = frost_assets::shape::about(source) else { return };
    let primitives = || model.meshes.iter().flat_map(|mesh| &mesh.primitives);
    let triangles: u64 = primitives()
        .map(|primitive| u64::from(primitive.levels.first().map_or(0, |level| level.count / 3)))
        .sum();
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for primitive in primitives() {
        for axis in 0..3 {
            low[axis] = low[axis].min(primitive.min[axis]);
            high[axis] = high[axis].max(primitive.max[axis]);
        }
    }
    let list = |names: &[String]| if names.is_empty() { "none".to_owned() } else { names.join(", ") };
    println!("  a shape of {} parts: {}", about.parts.len(), list(&about.parts));
    println!(
        "  {} triangles of the {} asked for, meshed at a detail of {} m",
        grouped(triangles),
        grouped(u64::from(about.triangles)),
        about.detail
    );
    println!(
        "  bounds: {:.3} {:.3} {:.3} to {:.3} {:.3} {:.3} (metres; {:.3} wide, {:.3} high, {:.3} deep)",
        low[0],
        low[1],
        low[2],
        high[0],
        high[1],
        high[2],
        high[0] - low[0],
        high[1] - low[1],
        high[2] - low[2]
    );
    println!("  bones: {}", list(&about.bones));
    if !about.sockets.is_empty() {
        println!("  sockets: {}", list(&about.sockets));
    }
}

/// Draws the model `file` from each of [`SIDES`] and writes the pictures, side by side, to `to`.
pub(crate) fn write(file: &Path, to: &Path) -> Result<(), RunError> {
    let (png, _) = frost_remote::stills(file, &SIDES, SIZE).map_err(RunError::Game)?;
    std::fs::write(to, png)
        .map_err(|error| RunError::Write { path: to.to_owned(), reason: error.to_string() })?;
    println!(
        "stills: {} ({} by {}: {}, left to right)",
        slashed(to),
        SIZE.0 * SIDES.len() as u32,
        SIZE.1,
        SIDES.join(", ")
    );
    Ok(())
}
