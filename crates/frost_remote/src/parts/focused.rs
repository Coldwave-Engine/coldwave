//! The camera's lens (`Camera.focus`, `focus_on` and `blur`): which games draw it, and what
//! `frost check` says of one that has nothing in focus.

use std::path::{Path, PathBuf};

use frost_core::World;

/// Whether a camera of `world` has a blur: what is asked before each picture of a game whose
/// texts did not say so.
#[cfg(all(feature = "render", feature = "3d"))]
pub(super) fn asked(world: &World) -> bool {
    let blurs = world.component("Camera").and_then(|camera| world.column_f32(camera, "blur"));
    blurs.is_some_and(|blurs| blurs.iter().any(|blur| blur > 0.0))
}

/// `W0468` for each camera with a `blur` and nothing in focus: a `focus_on` that names no
/// thing with a place, or no focus at all. Its picture is sharp all over.
pub(crate) fn warnings(world: &World, file: &Path) -> Vec<(PathBuf, String)> {
    let Some(camera) = world.component("Camera") else { return Vec::new() };
    let numbers = |field: &str| world.column_f32(camera, field);
    let (Some(blurs), Some(focuses), Some(names)) =
        (numbers("blur"), numbers("focus"), world.column_str(camera, "focus_on"))
    else {
        return Vec::new();
    };
    let placed = |name: &str| {
        let transform = world.component("Transform");
        world.named(name).zip(transform).is_some_and(|(on, transform)| world.has(on, transform))
    };
    let at = frost_platform::slashed(file);
    let mut found = Vec::new();
    for (row, entity) in world.entities(camera).enumerate() {
        let on = names[row].as_str();
        let seen = if on.is_empty() { focuses.at(row) > 0.0 } else { placed(on) };
        if seen || blurs.at(row) <= 0.0 {
            continue;
        }
        let who = world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
        let why = if on.is_empty() {
            "nothing in focus: give it a `focus`, in metres, or a `focus_on`, a thing's name".to_owned()
        } else {
            format!("`focus_on = \"{on}\"`, and no thing of that name has a Transform: name one that has")
        };
        let line = format!(
            "W0468 {at}: {who} has a Camera with a `blur` and {why}. Until then all is sharp. A check reads the scene as it starts."
        );
        found.push((file.to_owned(), line));
    }
    found
}
