//! `frost schema`: a scene file's JSON Schema, for an editor that checks TOML as it is typed.

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

fn frost(args: &[&str]) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
        output.status.code(),
    )
}

#[test]
fn a_scene_s_schema_is_printed_for_no_game_and_for_a_game_with_its_own_components() {
    let (bare, _, code) = frost(&["schema"]);
    assert_eq!(code, Some(0));
    let bare: Value = serde_json::from_str(&bare).unwrap();
    assert_eq!(bare["$schema"], json!("http://json-schema.org/draft-04/schema#"));
    assert_eq!(bare["x-frost"], json!({"kind": "scene", "space": "2d"}));
    assert_eq!(bare["additionalProperties"], json!({"$ref": "#/definitions/thing"}));
    assert_eq!(bare["definitions"]["Transform"]["properties"]["x"]["type"], json!("number"));
    assert_eq!(
        frost(&["schema", "--kind", "scene"]).0,
        frost(&["schema"]).0,
        "a scene's is the kind when none is named"
    );

    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/platformer/game.toml");
    let (own, _, code) = frost(&["schema", game.to_str().unwrap()]);
    assert_eq!(code, Some(0));
    let own: Value = serde_json::from_str(&own).unwrap();
    let parts = own["definitions"].as_object().unwrap();
    // The game's own components beside the engine's, each a key a thing may have.
    assert!(parts.len() > bare["definitions"].as_object().unwrap().len());
    assert!(parts.contains_key("Rect") && parts.contains_key("Game"), "{:?}", parts.keys());
    assert_eq!(parts["thing"]["properties"]["Game"], json!({"$ref": "#/definitions/Game"}));
    // Printed the same twice: a file of it changes only when the game does.
    assert_eq!(
        frost(&["schema", game.to_str().unwrap()]).0,
        serde_json::to_string_pretty(&own).unwrap() + "\n"
    );
}

#[test]
fn a_wrong_kind_option_or_game_is_said_with_the_usage() {
    for (args, says) in [
        (&["schema", "--kind", "level"][..], "`--kind level` is not a kind: scene, project, ground."),
        (&["schema", "--kind"], "`--kind` needs a kind after it: scene, project, ground."),
        (&["schema", "--json"], "`--json` is not an option."),
        (&["schema", "a.toml", "b.toml"], "`b.toml` is a second game: name one."),
    ] {
        let (out, said, code) = frost(args);
        assert_eq!((out.as_str(), code), ("", Some(2)), "{args:?}");
        assert!(
            said.contains(says)
                && said.contains("Usage: frost schema [--kind scene|project|ground] [GAME.toml]"),
            "{said}"
        );
    }
    let (_, said, code) = frost(&["schema", "no/such/game.toml"]);
    assert_ne!(code, Some(0));
    assert!(said.contains("no/such/game.toml"), "{said}");
}

#[test]
fn a_project_file_s_schema_is_printed_with_the_game_s_space_and_actions() {
    let (bare, _, code) = frost(&["schema", "--kind", "project"]);
    assert_eq!(code, Some(0));
    let bare: Value = serde_json::from_str(&bare).unwrap();
    assert_eq!(bare["x-frost"], json!({"kind": "project", "space": "2d"}));
    assert_eq!(bare["required"], json!(["scene"]));
    assert_eq!(bare["properties"]["window"]["properties"]["fit"]["enum"], json!(["letterbox", "fill"]));
    assert_eq!(bare["properties"]["ui"]["properties"]["accept"].get("enum"), None);

    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/menu/game.toml");
    let (own, _, code) = frost(&["schema", "--kind", "project", game.to_str().unwrap()]);
    assert_eq!(code, Some(0));
    let own: Value = serde_json::from_str(&own).unwrap();
    let actions = own["properties"]["ui"]["properties"]["accept"]["enum"].as_array().unwrap();
    assert!(actions.len() > 1, "{actions:?}");
    let keys = own["properties"]["input"]["properties"]["keys"]["properties"].as_object().unwrap();
    assert_eq!(keys.len(), actions.len(), "each action is a key under [input.keys]");

    let (ground, _, code) = frost(&["schema", "--kind", "ground"]);
    let ground: Value = serde_json::from_str(&ground).unwrap();
    assert_eq!((code, &ground["x-frost"]), (Some(0), &json!({"kind": "ground"})));
    assert_eq!(ground["required"], json!(["heights", "size"]));

    let (_, said, code) = frost(&["schema", "--kind", "project", "no/such/game.toml"]);
    assert_eq!(code, Some(2));
    assert!(said.contains("no/such/game.toml could not be read"), "{said}");
}
