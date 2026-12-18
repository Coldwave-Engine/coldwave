//! Named layers: a project names its drawing layers, a scene writes a name for the
//! number, and the game is the same game. The protocol lists the names.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const LAYERS: &str = "\n[layers]\nactors = 3\nbackdrop = -1\ntiles = 1\n";

const SCRIPT: &str = "function step(dt)
    local hero = find(\"hero\")
    set(hero, \"Transform\", \"x\", get(hero, \"Transform\", \"x\") + 1)
    if get(hero, \"Rect\", \"layer\") == 3 then state.on_actors = true end
end
";

fn session(project: &str, scene: &str) -> Result<Session, String> {
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("go.luau".to_owned(), SCRIPT.as_bytes().to_vec()),
    ];
    Session::from_files(Path::new("game.toml"), files).map_err(|error| error.to_string())
}

/// Why a game does not load.
fn why_not(project: &str, scene: &str) -> String {
    session(project, scene).err().expect("the game is refused")
}

fn scene(hero: &str, sky: &str) -> String {
    format!(
        "[hero]\nTransform = {{ x = 0, y = 0 }}\nRect = {{ w = 4, h = 4, layer = {hero} }}\n\n\
         [sky]\nTransform = {{ x = 0, y = 0 }}\nSprite = {{ layer = {sky} }}\nText = {{ text = \"hi\", layer = {sky} }}\n"
    )
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

/// The checksum of every world from the start to step 30.
fn run(mut session: Session) -> Vec<u64> {
    let mut sums = vec![session.checksum()];
    for _ in 0..30 {
        session.step().unwrap();
        sums.push(session.checksum());
    }
    sums
}

#[test]
fn a_game_that_names_its_layers_is_the_game_it_was_with_numbers() {
    let plain = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n";
    let numbered = run(session(plain, &scene("3", "-1")).unwrap());
    // The names declared and not used; then used, in the scene, for the same numbers.
    let declared = run(session(&format!("{plain}{LAYERS}"), &scene("3", "-1")).unwrap());
    let named = run(session(&format!("{plain}{LAYERS}"), &scene("\"actors\"", "\"backdrop\"")).unwrap());
    assert_eq!(declared, numbered, "declaring names moves no checksum");
    assert_eq!(named, numbered, "a name is its number");
}

#[test]
fn the_protocol_lists_the_layers_and_reads_and_writes_the_number() {
    let project = format!("scene = \"s.toml\"\nscripts = [\"go.luau\"]\n{LAYERS}");
    let session = session(&project, &scene("\"actors\"", "\"backdrop\"")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    // Lowest first, as they are drawn.
    let layers = json!([
        {"name": "backdrop", "number": -1},
        {"name": "tiles", "number": 1},
        {"name": "actors", "number": 3},
    ]);
    let info = call(&mut server, "game.info", json!({}));
    assert_eq!(info["result"]["layers"], layers, "{info}");
    // Each drawn component's `layer` says them, and no other field does.
    let components = call(&mut server, "world.components", json!({}))["result"]["components"].clone();
    for component in components.as_array().unwrap() {
        for field in component["fields"].as_array().unwrap() {
            let drawn = ["Rect", "Sprite", "Text", "Tilemap", "Shape", "Emitter"]
                .contains(&component["name"].as_str().unwrap());
            let expected = if drawn && field["name"] == "layer" { layers.clone() } else { json!([]) };
            assert_eq!(field["names"], expected, "{}.{}", component["name"], field["name"]);
        }
    }
    // The world holds the number: that is what is read, and what a write takes.
    let hero = call(&mut server, "world.get", json!({"entity": "hero", "component": "Rect"}));
    assert_eq!(hero["result"]["components"]["Rect"]["layer"], 3, "{hero}");
    let set = json!({"entity": "hero", "component": "Rect", "field": "layer", "value": 1});
    assert!(call(&mut server, "world.set", set).get("error").is_none());
    let hero = call(&mut server, "world.get", json!({"entity": "hero", "component": "Rect"}));
    assert_eq!(hero["result"]["components"]["Rect"]["layer"], 1, "{hero}");
    // A script reads the number too.
    call(&mut server, "game.reset", json!({}));
    call(&mut server, "game.step", json!({}));
    let state = call(&mut server, "script.state", json!({}));
    assert_eq!(state["result"]["states"]["go.luau"]["on_actors"], true, "{state}");
}

#[test]
fn a_game_with_no_layers_lists_none_and_refuses_a_name() {
    let plain = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n";
    let mut server = Server::new(session(plain, &scene("3", "-1")).unwrap(), Dialect::Protocol, Trust::Write);
    assert_eq!(call(&mut server, "game.info", json!({}))["result"]["layers"], json!([]));
    // With no names a layer is a whole number, as it was.
    let refused = why_not(plain, &scene("\"actors\"", "0"));
    assert!(
        refused.contains("E0105") && refused.contains("`hero.Rect.layer` must be a whole number"),
        "{refused}"
    );
}

#[test]
fn a_name_no_layer_has_and_a_table_that_names_badly_are_refused_in_words() {
    let project = format!("scene = \"s.toml\"\nscripts = [\"go.luau\"]\n{LAYERS}");
    let refused = why_not(&project, &scene("\"actor\"", "0"));
    assert_eq!(
        refused,
        "s.toml: E0108 line 3: `hero.Rect.layer` is \"actor\", which is no name the game gives. Did you mean \"actors\"? Its names: backdrop, tiles, actors. Write one of them, or the whole number."
    );
    // A field that is not a layer takes no name.
    let other = "[hero]\nTransform = { x = 0, y = 0 }\nText = { text = \"hi\", size = \"actors\" }\n";
    assert!(why_not(&project, other).contains("E0105"));
    let bad = |table: &str| {
        why_not(
            &format!("scene = \"s.toml\"\nscripts = [\"go.luau\"]\n\n[layers]\n{table}"),
            &scene("0", "0"),
        )
    };
    let twice = bad("actors = 3\nfoes = 3\n");
    assert!(
        twice.contains("E0408") && twice.contains("`layers.foes` is 3, which `actors` names already"),
        "{twice}"
    );
    assert!(bad("actors = 1.5\n").contains("`layers.actors` must be a whole number"));
    assert!(bad("actors = 3000000000\n").contains("a layer is a whole number that fits 32 bits"));
    assert!(bad("\"3\" = 3\n").contains("is not a name a layer can have"));
}
