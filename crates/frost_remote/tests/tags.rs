//! Tags: a `Tags = { list = "pushable, heavy" }` part in every game, a list of words a thing
//! is known by, and `world.query {tag}`, the things that have one. A game with no tags plays
//! to the checksum it did.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const SCENE: &str = "[crate]\nTransform = { x = 10, y = 10 }\nRect = { w = 4, h = 4 }\nTags = { list = \"pushable, heavy\" }\n\n\
[barrel]\nTransform = { x = 20, y = 10 }\nRect = { w = 4, h = 4 }\nTags = { list = \"pushable rolls\" }\n\n\
[wall]\nTransform = { x = 30, y = 10 }\nRect = { w = 4, h = 4 }\n";

fn served() -> Server {
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"scene.toml\"\n".to_vec()),
        ("scene.toml".to_owned(), SCENE.as_bytes().to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

fn names(answer: &Value) -> Vec<String> {
    let entities = answer["result"]["entities"].as_array().unwrap_or_else(|| panic!("{answer}"));
    let mut names: Vec<String> =
        entities.iter().map(|entity| entity["name"].as_str().unwrap().to_owned()).collect();
    names.sort();
    names
}

fn query(server: &mut Server, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "world.query", "params": params}).to_string();
    common::send(server, &line)
}

#[test]
fn a_tag_finds_the_things_whose_list_holds_it_as_a_word() {
    let mut server = served();
    assert_eq!(names(&query(&mut server, json!({"tag": "pushable"}))), ["barrel", "crate"]);
    assert_eq!(names(&query(&mut server, json!({"tag": "heavy"}))), ["crate"]);
    assert_eq!(names(&query(&mut server, json!({"tag": "rolls", "fields": ["Tags.list"]}))), ["barrel"]);
    assert!(names(&query(&mut server, json!({"tag": "push"}))).is_empty(), "a whole word, not a part of one");
    assert!(names(&query(&mut server, json!({"tag": "wall"}))).is_empty());
    // A tag set by world.set is found at once.
    let set = json!({"jsonrpc": "2.0", "id": 2, "method": "world.set", "params":
        {"entity": "barrel", "component": "Tags", "field": "list", "value": "heavy"}});
    let answer = common::send(&mut server, &set.to_string());
    assert!(answer.get("error").is_none(), "{answer}");
    assert_eq!(names(&query(&mut server, json!({"tag": "heavy"}))), ["barrel", "crate"]);
}

#[test]
fn every_game_has_tags() {
    let pong = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    let mut server = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Read);
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "world.components", "params": {}}).to_string();
    let answer = common::send(&mut server, &line);
    let listed = answer["result"]["components"].as_array().unwrap_or_else(|| panic!("{answer}"));
    let tags =
        listed.iter().find(|part| part["name"] == "Tags").unwrap_or_else(|| panic!("no Tags: {answer}"));
    assert_eq!(tags["fields"][0]["name"], "list", "{tags}");
}
