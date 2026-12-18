//! Despawning a UI node takes the nodes in it: a card, its button and the button's
//! label go together, by a script or by the protocol, and the next step lays out what is
//! left where it used to stop with `E1301`.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = r#"[card]
Transform = {}
Screen = {}
Node = { w = 200, h = 100 }
Anchor = {}
Rect = { color = 0x223344 }

["card.close"]
Transform = {}
Screen = {}
Node = { parent = "card", w = 40, h = 20 }
Anchor = {}
Rect = { color = 0x445566 }

["card.close.label"]
Transform = {}
Screen = {}
Node = { parent = "card.close" }
Anchor = {}
Text = { text = "X" }

[score]
Transform = {}
Screen = {}
Node = {}
Anchor = {}
Text = { text = "0" }
"#;

/// The card is dismissed in step 5 by the script, or never when `script` is empty.
fn served(script: &str) -> Server {
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"s.toml\"\nscripts = [\"main.luau\"]\n".to_vec()),
        ("s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("main.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let reply =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

fn names(server: &mut Server) -> Vec<String> {
    let listed = call(server, "world.entities", json!({}));
    let mut names: Vec<String> = listed["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names
}

fn checksum(server: &mut Server) -> Value {
    call(server, "game.info", json!({}))["checksum"].clone()
}

const DISMISS: &str = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 5 then despawn(find(\"card\")) end\nend\n";

#[test]
fn a_script_that_despawns_a_node_takes_the_nodes_in_it_and_the_game_plays_on() {
    let mut server = served(DISMISS);
    call(&mut server, "game.step", json!({"steps": 4}));
    assert_eq!(names(&mut server), ["card", "card.close", "card.close.label", "score"]);
    assert_eq!(checksum(&mut server), "73a239e52a6fcda9");
    // Step 5 despawns the card: its button and the button's label went with it, in that
    // step, and the steps after it lay out the one node left.
    call(&mut server, "game.step", json!({"steps": 6}));
    assert_eq!(names(&mut server), ["score"]);
    assert_eq!(checksum(&mut server), "f6273525a532bae8");
    // Gone back before the despawn the three are there again, and played on they go again
    // to the same world.
    call(&mut server, "game.seek", json!({"step": 4}));
    assert_eq!(names(&mut server), ["card", "card.close", "card.close.label", "score"]);
    assert_eq!(checksum(&mut server), "73a239e52a6fcda9");
    call(&mut server, "game.step", json!({"steps": 6}));
    assert_eq!(
        (names(&mut server), checksum(&mut server)),
        (vec!["score".to_owned()], json!("f6273525a532bae8"))
    );
}

#[test]
fn despawning_the_nodes_by_name_first_or_after_is_the_same_world() {
    // What a game written before did: the nodes inside first, then the card. And the card
    // first, then nodes that are gone already, which `despawn` answers false for.
    let inside_first = DISMISS.replace(
        "despawn(find(\"card\"))",
        "despawn(find(\"card.close.label\")) despawn(find(\"card.close\")) despawn(find(\"card\"))",
    );
    let card_first = DISMISS.replace(
        "despawn(find(\"card\"))",
        "local close = find(\"card.close\") despawn(find(\"card\")) assert(despawn(close) == false)",
    );
    for script in [inside_first, card_first] {
        let mut server = served(&script);
        call(&mut server, "game.step", json!({"steps": 10}));
        assert_eq!(names(&mut server), ["score"], "{script}");
    }
}

#[test]
fn the_protocol_despawns_a_node_with_the_nodes_in_it() {
    let mut server = served("function step(dt) end\n");
    call(&mut server, "world.despawn", json!({"entity": "card.close"}));
    assert_eq!(names(&mut server), ["card", "score"]);
    call(&mut server, "game.step", json!({"steps": 2}));
    assert_eq!(names(&mut server), ["card", "score"]);
}
