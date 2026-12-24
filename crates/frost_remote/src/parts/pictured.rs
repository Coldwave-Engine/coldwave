//! What `frost check` says of a pictured sky (`Sky.picture`) that is given clouds.

use std::path::{Path, PathBuf};

use frost_core::World;

/// `W0458` for each `Sky` with a `picture` and a `cloud_coverage` that closes nothing: the
/// picture hides the clouds, and only over 1 do they take its sun. Beside a `look` that is closed
/// by itself it keeps the sun, and nothing is said.
pub(crate) fn warnings(world: &World, file: &Path) -> Vec<(PathBuf, String)> {
    let Some(sky) = world.component("Sky") else { return Vec::new() };
    let words = |field: &str| world.column_str(sky, field);
    let columns = (words("picture"), words("look"), world.column_f32(sky, "cloud_coverage"));
    let (Some(pictures), Some(looks), Some(coverages)) = columns else { return Vec::new() };
    let at = frost_platform::slashed(file);
    let mut found = Vec::new();
    for (row, entity) in world.entities(sky).enumerate() {
        let coverage = coverages.at(row);
        let shut = matches!(looks[row].as_str(), "overcast" | "storm");
        if pictures[row].is_empty() || shut || !(0.0..=1.0).contains(&coverage) {
            continue;
        }
        let who = world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
        let line = format!(
            "W0458 {at}: {who} has a Sky with a `picture` and a `cloud_coverage` of {coverage}, and its clouds are not seen: the picture hides them. Leave it out, or write more than 1 to close them over the sun, which is gone at 2. A check reads the scene as it starts."
        );
        found.push((file.to_owned(), line));
    }
    found
}
