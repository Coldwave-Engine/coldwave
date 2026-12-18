//! `world.entities` a page at a time, some things by id, with their parts; and
//! `world.revision`, which moves when the things, their parts or their names do and
//! not when a value is written. Left out, world.entities answers as it ever did.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

fn refused(server: &mut Server, params: Value) -> String {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "world.entities", "params": params});
    let reply = send(server, &request.to_string());
    reply["error"]["message"].as_str().unwrap_or_else(|| panic!("{reply}")).to_owned()
}

fn server() -> Server {
    let project =
        "scene = \"scene.toml\"\n\n[window]\nsize = [320, 180]\n\n[components]\nFoe = { health = 3 }\n";
    let mut scene = String::new();
    for at in 0..12 {
        let foe = if at % 3 == 0 { "Foe = { health = 1 }\n" } else { "" };
        scene += &format!("[thing{at}]\nTransform = {{ x = {at} }}\n{foe}");
    }
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("scene.toml".to_owned(), scene.into_bytes()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

fn ids(listed: &Value) -> Vec<Value> {
    listed["entities"].as_array().unwrap().iter().map(|row| row["id"].clone()).collect()
}

#[test]
fn pages_put_together_are_the_whole_list_and_ids_answer_those_things() {
    let mut server = server();
    let whole = ask(&mut server, "world.entities", json!({}));
    assert!(whole.get("revision").is_none() && whole.get("next").is_none(), "{whole}");
    let rows = whole["entities"].as_array().unwrap().clone();
    // Pages of five, each after the last of the one before.
    let (mut paged, mut after) = (Vec::new(), Value::Null);
    loop {
        let params = match &after {
            Value::Null => json!({"limit": 5}),
            after => json!({"limit": 5, "after": after}),
        };
        let page = ask(&mut server, "world.entities", params);
        paged.extend(page["entities"].as_array().unwrap().iter().cloned());
        assert!(page["entities"].as_array().unwrap().len() <= 5);
        if page["next"].is_null() {
            break;
        }
        assert_eq!(page["next"], *paged.last().unwrap().get("id").unwrap());
        after = page["next"].clone();
    }
    assert_eq!(paged, rows);
    // With parts too: the same rows, each with its components.
    let foes = ask(&mut server, "world.entities", json!({"with": ["Foe"], "limit": 2, "parts": true}));
    let first = &foes["entities"][0];
    assert_eq!((&first["name"], &first["parts"]), (&json!("thing0"), &json!(["Transform", "Foe"])), "{foes}");
    assert_eq!(ids(&foes).len(), 2);
    let rest = ask(&mut server, "world.entities", json!({"with": ["Foe"], "after": foes["next"]}));
    assert_eq!(ids(&rest).len(), 2, "four foes in all: {rest}");
    // Some things by id, in the order asked, and those that are not.
    let asked = json!([rows[7]["id"], "e999.0", rows[2]["id"]]);
    let some = ask(&mut server, "world.entities", json!({"ids": asked}));
    assert_eq!(some["entities"], json!([rows[7], rows[2]]));
    assert_eq!(some["gone"], json!(["e999.0"]));
    for (params, said) in [
        (json!({"limit": 0}), "\"limit\" is 0"),
        (json!({"after": "thing3"}), "\"after\" is \"thing3\""),
        (json!({"ids": ["e1.0"], "limit": 3}), "give one or the other"),
        (json!({"parts": "yes"}), "\"parts\" is \"yes\""),
    ] {
        assert!(refused(&mut server, params.clone()).contains(said), "{params}");
    }
}

#[test]
fn the_revision_moves_with_the_things_and_their_parts_and_not_with_a_value() {
    let mut server = server();
    let revision = |server: &mut Server| ask(server, "world.revision", json!({}));
    let first = revision(&mut server);
    assert_eq!(first["count"], 12);
    // A value written, and steps: the same.
    ask(
        &mut server,
        "world.set",
        json!({"entity": "thing1", "component": "Transform", "field": "x", "value": 50}),
    );
    ask(&mut server, "game.step", json!({"steps": 3}));
    assert_eq!(revision(&mut server)["revision"], first["revision"]);
    // A thing made, then let go: moved each time, never back to what it was.
    let made = ask(&mut server, "world.spawn", json!({"components": {"Transform": {"x": 1}}}));
    let spawned = revision(&mut server);
    assert_ne!(spawned["revision"], first["revision"]);
    assert_eq!(spawned["count"], 13);
    ask(&mut server, "world.despawn", json!({"entity": made["entity"]}));
    let gone = revision(&mut server);
    assert_eq!(gone["count"], 12);
    assert!(gone["revision"] != first["revision"] && gone["revision"] != spawned["revision"]);
    // A part added: moved; world.entities with paging says the same revision.
    ask(&mut server, "world.insert", json!({"entity": "thing1", "component": "Foe"}));
    let inserted = revision(&mut server);
    assert_ne!(inserted["revision"], gone["revision"]);
    assert_eq!(ask(&mut server, "world.entities", json!({"limit": 1}))["revision"], inserted["revision"]);
}
