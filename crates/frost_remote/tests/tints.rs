//! `Tints` (`fixtures/tints`): a named material of a model multiplied by a colour,
//! the model's other parts as they were; a text that cannot tint its model is an error
//! with a code at load and when a script writes it; and things tinted alike or not are
//! drawn in as many draws as before.

mod common;

use std::path::Path;

use common::{fixtures, no_adapter, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// The fixture's files, the scene's text changed by `scene`.
fn files(scene: &dyn Fn(String) -> String) -> Vec<(String, Vec<u8>)> {
    let folder = fixtures().join("../tints");
    let read = |name: &str| std::fs::read(folder.join(name)).unwrap();
    let text = String::from_utf8(read("scene.toml")).unwrap();
    vec![
        ("game.toml".into(), read("game.toml")),
        ("scene.toml".into(), scene(text).into_bytes()),
        ("rank.luau".into(), read("rank.luau")),
        ("art/hero.gltf".into(), read("art/hero.gltf")),
        ("art/figure.gltf".into(), read("art/figure.gltf")),
        ("art/floor.gltf".into(), read("art/floor.gltf")),
    ]
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

#[test]
fn a_material_the_model_has_not_is_refused_at_load_naming_those_it_has() {
    let refused = Session::from_files(
        Path::new("game.toml"),
        files(&|scene| scene.replace("slate = 0xd04030", "seal = 0xd04030")),
    )
    .and_then(|mut session| session.step().map(|_| ()))
    .unwrap_err();
    assert_eq!(refused.code(), "E0483");
    let said = refused.to_string();
    assert!(said.contains("has `list = \"seal = 0xd04030\"`, which cannot tint its model: the model's parts are painted with no material \"seal\"; its materials: #0 \"slate\", #1 \"pale\""), "{said}");
    // A colour with an alpha is not one.
    let refused = Session::from_files(
        Path::new("game.toml"),
        files(&|scene| scene.replace("#0 = 0x30c060", "#0 = 0x30c060ff")),
    )
    .and_then(|mut session| session.step().map(|_| ()))
    .unwrap_err();
    assert!(refused.to_string().contains("a tint has no alpha"), "{refused}");
}

#[test]
fn a_script_that_writes_tints_that_cannot_tint_stops_the_step_with_the_code() {
    let mut session = Session::from_files(Path::new("game.toml"), files(&|scene| scene)).unwrap();
    session.step().unwrap();
    let mut broken = files(&|scene| scene);
    broken[2].1 =
        b"function step(dt)\n  set(find(\"ranked\"), \"Tints\", \"list\", \"slate = blue\")\nend\n".to_vec();
    let mut session = Session::from_files(Path::new("game.toml"), broken).unwrap();
    let refused = session.step().unwrap_err();
    assert_eq!(refused.code(), "E0483", "{refused}");
}

/// Tinted alike, tinted otherwise or not at all: the colour is each thing's own, an input
/// of its instance, so the meshes pass makes the same draws.
#[test]
fn tints_cost_no_draw() {
    let draws = |scene: &dyn Fn(String) -> String| -> Option<Value> {
        let session = Session::from_files(Path::new("game.toml"), files(scene)).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
        let shot = call(&mut server, "frame.capture", json!({}));
        if !shot["error"].is_null() && no_adapter("tints_cost_no_draw", &shot["error"]["data"]["code"]) {
            return None;
        }
        let passes = call(&mut server, "render.passes", json!({}));
        let made =
            passes["result"]["passes"].as_array().unwrap().iter().map(|pass| pass["draw_calls"].clone());
        Some(made.collect())
    };
    let Some(tinted) = draws(&|scene| scene) else { return };
    let untinted = draws(&|scene| {
        scene
            .lines()
            .map(|line| if line.starts_with("Tints") { String::new() } else { line.to_owned() })
            .collect::<Vec<_>>()
            .join("\n")
    })
    .unwrap();
    assert_eq!(tinted, untinted, "the same draws, tinted or not");
    assert_eq!(tinted, json!([6, 0]), "the floor, the hero's three parts and the figure's two");
}
