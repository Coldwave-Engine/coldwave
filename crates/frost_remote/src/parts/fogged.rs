//! Lamps that light the fog they stand in (`Light.fog`): which games can draw it, so their
//! pipelines have it from the load on, and what `frost check` says of a light that asks for it
//! where it lights none.

use std::path::{Path, PathBuf};

use frost_core::World;

/// Whether a light of `world` asks to light the fog: what is asked before each picture of a
/// game whose texts did not say so.
#[cfg(all(feature = "render", feature = "3d"))]
pub(super) fn asked(world: &World) -> bool {
    let fogs = world.component("Light").and_then(|light| world.column_f32(light, "fog"));
    fogs.is_some_and(|fogs| fogs.iter().any(|fog| fog > 0.0))
}

/// `W0467` for what a light's `fog` is asked of in vain: a sun or light that is everywhere,
/// each; and the lamps of a scene with no fog, once for them all.
pub(crate) fn warnings(world: &World, file: &Path) -> Vec<(PathBuf, String)> {
    let Some(light) = world.component("Light") else { return Vec::new() };
    let (Some(kinds), Some(fogs)) = (world.column_str(light, "kind"), world.column_f32(light, "fog")) else {
        return Vec::new();
    };
    let asks = world.entities(light).zip(kinds).zip(fogs.iter()).filter(|(_, fog)| *fog > 0.0);
    let (lamps, others): (Vec<_>, Vec<_>) =
        asks.map(|(who, _)| who).partition(|(_, kind)| *kind != "sun" && *kind != "ambient");
    let who =
        |entity| world.name_of(entity).map_or_else(|| "an entity".to_owned(), |name| format!("`{name}`"));
    let at = frost_platform::slashed(file);
    let mut found: Vec<String> = others
        .into_iter()
        .map(|(entity, kind)| {
            format!(
                "W0467 {at}: {} has a Light of kind \"{kind}\" with a `fog`, which only a point or a spot light has: it changes nothing. Leave it out.",
                who(entity)
            )
        })
        .collect();
    // The Sky's fog where there is a Sky, else a `Fog`: what the picture is drawn with.
    let any = |part: &str, field: &str| {
        let column = world.component(part).and_then(|part| world.column_f32(part, field));
        column.is_some_and(|column| column.iter().any(|thick| thick > 0.0))
    };
    let sky = world.component("Sky").is_some_and(|sky| world.len(sky) > 0);
    let foggy = if sky { any("Sky", "fog") } else { any("Fog", "density") };
    if let Some((first, _)) = lamps.first().filter(|_| !foggy) {
        let more = match lamps.len() - 1 {
            0 => String::new(),
            more => format!(" (and {more} more)"),
        };
        let give = if sky {
            "Give the Sky a `fog`: 0.03 is a mist"
        } else {
            "Give a thing a `Fog`, or a `Sky` with a `fog`: 0.03 is a mist"
        };
        found.push(format!(
            "W0467 {at}: {}{more} has a Light with a `fog`, and the scene has no fog for it to light: nothing glows. {give}. A check reads the scene as it starts.",
            who(*first)
        ));
    }
    found.into_iter().map(|line| (file.to_owned(), line)).collect()
}
