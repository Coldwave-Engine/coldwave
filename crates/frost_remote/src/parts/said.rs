//! What a game's project file, scenes and scripts say in their text of what it has: the
//! physics, 3D, a component, or one field of a component. Read before anything is declared or
//! drawn, so what a program makes for a game never hangs on which scene comes first.

use frost_core::World;

use crate::error::RemoteError;
use crate::project::Project;

/// The physics' components.
const PHYSICS: [&str; 5] = ["Body", "Collider", "TileCollider", "Mover", "Joint"];

/// Whether a game has the physics: its project file has a `[physics]` table, or one of
/// its scenes gives an entity one of the physics' components. Scenes are data and
/// their keys say it exactly; what a script may do is not guessed at, so a game whose
/// scripts alone make colliders writes the table. Decided once, over every scene of
/// the project, before anything is declared, so the order of a world's components
/// never hangs on which scene is loaded first.
pub(crate) fn physical<'a>(project: &Project, mut scenes: impl Iterator<Item = &'a String>) -> bool {
    // A `Vehicle` is the physics' in a 3D game, unless the game declares one of its own
    // (which a game with physics then has to rename).
    let own = project.components.iter().any(|schema| schema.name() == "Vehicle");
    let car = project.space == frost_core::Space::Three && !own;
    let named = |scene: &String| {
        PHYSICS.iter().any(|word| has_key(scene, word)) || (car && has_key(scene, "Vehicle"))
    };
    project.physical || scenes.any(named)
}

/// Whether a game is drawn in 3D: its project file says `space = "3d"`, or its `[render]`
/// graph has a pass that draws meshes, how far ahead they are, or a sky (which a 2D game may
/// declare), or runs ambient occlusion (`ao`, `ao_blur`), which reads how far ahead they are, or it caps its lights (`[render] lights`). Read from the project file alone: a 2D world declares none of the components
/// 3D is drawn from (`Mesh`, `Light`, `Sky`, `Pose`...), so no scene or script of a game
/// this is false for can give a thing one. `frost export` gives the player of a game this
/// is true for the `3d` feature, and a player without it refuses the game (`E0605`).
#[cfg(any(feature = "protocol", not(feature = "3d")))]
pub(crate) fn three(project: &Project) -> bool {
    use frost_gfx::graph::Work;
    let drawn = |work: &Work| match work {
        Work::Meshes | Work::Distance | Work::Sky => true,
        Work::Effect { name, .. } => name == "ao" || name == "ao_blur" || name == "taa",
        _ => false,
    };
    // A game that caps its point and spot lights (`[render] lights`, a tier's): a key only
    // a program that draws 3D knows.
    #[cfg(feature = "3d")]
    if (0..=project.tiers.len() as u8)
        .any(|tier| project.tiered(tier).render.as_ref().is_some_and(|graph| graph.raster.lights != 0))
    {
        return true;
    }
    project.space == frost_core::Space::Three
        || project.render.as_ref().is_some_and(|graph| graph.passes.iter().any(|pass| drawn(&pass.work)))
}

#[cfg(feature = "protocol")]
impl crate::Session {
    /// Whether the game is drawn in 3D (`three`): `frost export` gives its player `3d`.
    pub fn three(&self) -> bool {
        self.game.three
    }
}

/// A scene that gives a thing a `Vehicle` in a 2D game, where nothing declares one, is
/// refused in words that say what a 2D game has instead (`E0459`): `error` is what the
/// scene loader said of `file`.
pub(crate) fn flat_vehicle(
    world: &World,
    file: &std::path::Path,
    error: &frost_scene::SceneError,
) -> Option<RemoteError> {
    let frost_scene::SceneError::UnknownComponent { entity, component, line, .. } = error else {
        return None;
    };
    let flat = world.component("Transform").and_then(|transform| world.field(transform, "z")).is_none();
    (component == "Vehicle" && flat).then(|| RemoteError::Vehicle {
        code: "E0459",
        at: Some((file.to_owned(), *line)),
        problem: format!(
            "`{entity}` has a `Vehicle`, which is a 3D game's part (`space = \"3d\"` in the project file). In a 2D game a car is a body and its wheels, each a round `Collider` with a `Body`, held to the car by a `Joint` of kind \"wheel\": the joint's `speed` and `power` drive it, and its `spring` is the suspension."
        ),
    })
}

/// Whether a scene's text has the component `word` as a key: given a value
/// (`Collider = {`) or as the last part of a table's name (`[level.Tilemap]`).
pub(crate) fn has_key(text: &str, word: &str) -> bool {
    lines_with(text, word).any(|line| {
        let line = line.trim();
        let given = line.strip_prefix(word).is_some_and(|rest| rest.trim_start().starts_with('='));
        let table = line.strip_prefix('[').and_then(|rest| rest.split(']').next());
        given || table.is_some_and(|name| name.trim().rsplit('.').next().map(str::trim) == Some(word))
    })
}

/// Whether a scene's text gives an entity a `Node`: a line that starts with the word.
pub(crate) fn has_node(text: &str) -> bool {
    let rest =
        |line: &str| line.trim_start().strip_prefix("Node").map(|rest| rest.trim_start().starts_with('='));
    lines_with(text, "Node").any(|line| rest(line) == Some(true))
}

/// The lines of `text` that hold `word`, each as `str::lines` gives it but for a `\r`
/// before its end, which every test of a line here trims: only such a line can pass one,
/// so a search for the word stands for a walk over every line of a scene of a million things.
fn lines_with<'t>(text: &'t str, word: &'t str) -> impl Iterator<Item = &'t str> {
    text.match_indices(word).map(move |(at, _)| {
        let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
        let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
        &text[start..end]
    })
}

/// Whether the text of a scene or a script gives the component `name` its `field`: as the next
/// word (`set(lamp, "Light", "fog", 1)`, `Light.fog = 1`), or as a key among its fields
/// (`Light = { fog = 1 }`, the lines under `[lamp.Light]`).
#[cfg(all(feature = "render", feature = "3d"))]
pub(super) fn gives(text: &str, name: &str, field: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let after = &text[at + name.len()..];
        if text[..at].ends_with(word) || after.starts_with(word) {
            return false;
        }
        let after = after.trim_start_matches(['"', '\'']);
        if let Some(next) = after.strip_prefix(['.', ',']) {
            let next = next.trim_start_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'');
            return next.strip_prefix(field).is_some_and(|rest| !rest.starts_with(word));
        }
        if !after.starts_with(']') && !after.trim_start().starts_with('=') {
            return false;
        }
        let fields = after.split('}').next().unwrap_or("").split("\n[").next().unwrap_or("");
        fields.match_indices(field).any(|(at, _)| {
            !fields[..at].ends_with(word) && fields[at + field.len()..].trim_start().starts_with('=')
        })
    })
}

/// The point and spot lights the text of a scene or a script gives things by a table
/// (`Light = {`, `["Light"] = {`, the lines under `[lamp.Light]`), by where each is in it: every
/// one but those that say another kind.
#[cfg(all(feature = "render", feature = "3d"))]
pub(super) fn lamps(text: &str) -> impl Iterator<Item = usize> + '_ {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices("Light").map(|(at, _)| at).filter(move |at| {
        let after = text[at + "Light".len()..].trim_start_matches(['"', '\'']).trim_start();
        let after = after.strip_prefix(']').unwrap_or(after);
        let given = after.trim_start().strip_prefix('=').is_some_and(|rest| !rest.starts_with('='));
        let table = text[..*at].ends_with('.') && after.starts_with('\n');
        let fields = after.split('}').next().unwrap_or("").split("\n[").next().unwrap_or("");
        let other = ["\"sun\"", "\"ambient\"", "'sun'", "'ambient'"].iter().any(|kind| fields.contains(kind));
        !text[..*at].ends_with(word) && (given || table) && !other
    })
}

/// Whether a script's `text` can give a thing a point or a spot light: by a table ([`lamps`]) or
/// by its name in a `spawn`. A script that only reads or sets those a scene has cannot.
#[cfg(all(feature = "render", feature = "3d"))]
pub(super) fn spawns_lamps(text: &str) -> bool {
    let named = ["\"Light\"", "'Light'"].into_iter().flat_map(|name| text.match_indices(name));
    let mut calls = named.filter_map(|(at, _)| text[..at].rfind('(').map(|open| text[..open].trim_end()));
    lamps(text).next().is_some() || calls.any(|call| call.ends_with("spawn") || call.ends_with("Spawn"))
}

#[cfg(all(test, feature = "render", feature = "3d"))]
mod tests {
    use super::{gives, lamps, spawns_lamps};

    #[test]
    fn a_text_gives_a_component_its_field_only_where_it_says_so_of_that_one() {
        for says in [
            "[lamp]\nLight = { kind = \"point\", fog = 1 }\n",
            "[lamp]\nLight.fog = 0.5\n",
            "[lamp.Light]\nkind = \"spot\"\nfog=2\n",
            "set(lamp, \"Light\", \"fog\", 1)",
            "World.Set(lamp, \"Light\",\n    \"fog\", 1);",
            "spawn({ Light = { energy = math.max(1, 2), fog = 1 } })",
            "spawn({ [\"Light\"] = { fog = 1 } })",
        ] {
            assert!(gives(says, "Light", "fog"), "{says}");
        }
        for not in [
            "",
            "[sky]\nSky = { fog = 0.02 }\n[lamp]\nLight = { kind = \"point\" }\n",
            "[lamp]\nLight = { kind = \"point\" }\n[sky]\nSky = { fog = 0.02 }\n",
            "[lamp.Light]\nkind = \"spot\"\n[sky.Sky]\nfog = 0.02\n",
            "set(lamp, \"Light\", \"energy\", 1)\nset(sky, \"Sky\", \"fog\", 0.02)",
            "-- Light\nlocal fog = 0.02",
            "[lamp]\nStreetLight = { fog = 1 }\nLightning = { fog = 1 }\n",
            "[lamp]\nLight = { kind = \"point\" } # fog = 1 is another's\n",
            "[a]\nLight = { fog_height = 2 }\n",
        ] {
            assert!(!gives(not, "Light", "fog"), "{not}");
        }
        assert!(gives("set(\"camera\", \"Camera\", \"blur\", 0.01)", "Camera", "blur"));
        assert!(!gives("[pass]\nPass = { of = \"blur\" }\n[camera]\nCamera = {}\n", "Camera", "blur"));
    }

    #[test]
    fn a_scene_s_lamps_are_counted_and_a_script_s_are_any_number_only_where_it_gives_one() {
        let scene = "[a]\nLight = { kind = \"point\" }\n[b]\nLight = { energy = 2 }\n[c.Light]\nkind = \"spot\"\n[sun]\nLight = { kind = \"sun\" }\n[air.Light]\nkind = \"ambient\"\n[d]\nStreetLight = {}\n";
        assert_eq!(lamps(scene).count(), 3, "two of three kinds of light are no lamps");
        for gives in [
            "spawn({ Transform = { y = 2 }, Light = { kind = \"point\", range = 6 } })",
            "spawn({Transform={x=x},\n    Light={kind=\"spot\",energy=power*2.05}})",
            "spawn({ [\"Light\"] = { energy = 2 } })",
            "local lamp = spawn(\"Transform\", \"Light\")",
            "v.Lamp = World.Spawn(\"Transform\", \"Light\", name: \"lamp\");",
        ] {
            assert!(spawns_lamps(gives), "{gives}");
        }
        for not in [
            "",
            "set(find(\"skylight\"), \"Light\", \"energy\", 2)",
            "for _, lamp in each(\"Light\") do end",
            "if has(e, \"Light\") then get(e, \"Light\", \"range\") end",
            "spawn({ Light = { kind = \"ambient\", energy = 0.1 } })",
            "-- Light the beacon\nif v.Light == nil then return end",
        ] {
            assert!(!spawns_lamps(not), "{not}");
        }
    }
}
