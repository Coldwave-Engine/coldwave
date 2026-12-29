//! The names the engine owns. A game's `[components]` that declares one (a name the engine
//! took after the game was written, say) is refused with `E0528`: which name, that it is
//! the engine's and since which revision of CHANGES.md, the line, and to rename the game's
//! own. And no fixture or template declares one: a new engine component's name is checked
//! against every game here before it is chosen.

mod common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};
use toml::de::{DeTable, DeValue};

/// What loading a `space` game whose project declares `[components] NAME = {}` on line 5
/// says, or None when it loads.
fn declaring(space: &str, name: &str) -> Option<String> {
    let project = format!("space = \"{space}\"\nscene = \"s.toml\"\n\n[components]\n{name} = {{}}\n");
    let files =
        [("game.toml".to_owned(), project), ("s.toml".to_owned(), "[a]\nTransform = {}\n".to_owned())];
    Session::from_files(Path::new("game.toml"), files).err().map(|error| error.to_string())
}

#[test]
fn a_game_declaring_a_component_the_engine_owns_is_told_which_since_when_and_to_rename_it() {
    // Pose's revision is on main for good; Tags' moves as entries land below it.
    for (space, name, since) in [
        ("3d", "Pose", Some("(taken in r211:")),
        ("2d", "Tags", Some("(taken in r")),
        ("3d", "Gaze", Some("(taken in r")),
        ("3d", "Tint", None),
    ] {
        let said = declaring(space, name).unwrap_or_else(|| panic!("{name} loads"));
        assert!(said.contains("E0528"), "{said}");
        assert!(said.contains(&format!("`{name}`")) && said.contains("line 5"), "{said}");
        assert!(said.contains("the engine's own") && said.contains("Rename yours"), "{said}");
        if let Some(since) = since {
            assert!(said.contains(since), "the revision that took it: {said}");
        }
    }
    // A name the engine owns in 3D only is a 2D game's to take.
    assert_eq!(declaring("2d", "Pose"), None);
    assert_eq!(declaring("2d", "Gaze"), None);
}

/// The components every `space` game has before its own: the engine's.
fn engine_s(space: &str) -> BTreeSet<String> {
    let project = format!("space = \"{space}\"\nscene = \"s.toml\"\n");
    let files =
        [("game.toml".to_owned(), project), ("s.toml".to_owned(), "[a]\nTransform = {}\n".to_owned())];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "world.components", "params": {}}).to_string();
    let answer: Value = common::send(&mut server, &line);
    let all = answer["result"]["components"].as_array().unwrap().clone();
    all.iter().filter(|c| c["declared"].is_null()).map(|c| c["name"].as_str().unwrap().to_owned()).collect()
}

/// Every `.toml` file under `folder`.
fn tomls(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() && !path.ends_with(".frost") {
            tomls(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "toml") {
            out.push(path);
        }
    }
}

#[test]
fn no_fixture_or_template_declares_a_component_the_engine_owns() {
    let (flat, solid) = (engine_s("2d"), engine_s("3d"));
    assert!(solid.contains("Mesh") && flat.contains("Tags") && !flat.contains("Mesh"));
    let mut files = Vec::new();
    tomls(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures"), &mut files);
    let mut taken = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let Ok(root) = DeTable::parse(&text) else { continue };
        let root = root.get_ref();
        let get =
            |name: &str| root.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value.get_ref());
        let Some(DeValue::Table(components)) = get("components") else { continue };
        let engine = match get("space") {
            Some(DeValue::String(space)) if space == "3d" => &solid,
            _ => &flat,
        };
        let names: Vec<String> = components.iter().map(|(key, _)| key.get_ref().to_string()).collect();
        taken.extend(
            names
                .iter()
                .filter(|name| engine.contains(*name))
                .map(|name| format!("{}: {name}", file.display())),
        );
    }
    assert!(taken.is_empty(), "a game declares a name the engine owns: {taken:?}");
}

/// The engine's components from before CHANGES.md said, of each new one, that a game's own
/// of that name must be renamed: the only names E0528 may give no revision for. A name
/// the engine takes from now on is not here, so its CHANGES.md entry must say so. (`Follow`
/// is newer, and its entry does not say it: kept here as it was taken.)
const BEFORE_REVISIONS: &[&str] = &[
    "Blend",
    "Camera",
    "Clip",
    "Follow",
    "Light",
    "Material",
    "Opacity",
    "Parent",
    "Pivot",
    "Rect",
    "Repeat",
    "Rotation",
    "Scale",
    "Screen",
    "Shadow",
    "Shape",
    "Slice",
    "Spin",
    "Sprite",
    "Text",
    "Tilemap",
    "Tint",
    "Transform",
    "Tween",
    "Wrap",
    "YSort",
];

#[test]
fn every_name_the_engine_takes_from_now_on_has_the_revision_that_took_it() {
    let mut missing = Vec::new();
    for space in ["2d", "3d"] {
        for name in engine_s(space) {
            let said = declaring(space, &name).unwrap_or_default();
            if !said.contains("(taken in r") && !BEFORE_REVISIONS.contains(&name.as_str()) {
                missing.push(format!("{space} {name}"));
            }
        }
    }
    missing.dedup();
    assert!(
        missing.is_empty(),
        "no CHANGES.md entry says a game's own of these must be renamed: {missing:?}"
    );
}
