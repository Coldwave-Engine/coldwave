//! `world.insert` and `world.remove`: an editor puts a component on an entity of the
//! running game and takes one off, and the entity keeps its id.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

/// The result of a call that must succeed.
fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params.clone());
    assert!(reply["error"].is_null(), "{method} {params}: {reply}");
    reply["result"].clone()
}

const PROJECT: &str =
    "scene = \"scene.toml\"\nscripts = [\"look.luau\"]\n\n[components]\nFoe = { health = 3, kind = \"\" }\n";

/// A hero held to a post by a chain, a floor of tiles, and an ant.
const SCENE: &str = "[ant]\nTransform = { x = 10 }\nFoe = { health = 1 }\n\n[hero]\nTransform = { x = 100, y = 100 }\nCollider = {}\nBody = {}\n\n[post]\nTransform = { x = 100, y = 140 }\nCollider = {}\n\n[chain]\nJoint = { from = \"hero\", to = \"post\", kind = \"distance\" }\n\n[ground]\nTransform = {}\nTilemap = { legend = \"#\", rows = \"####\" }\nTileCollider = { solid = \"#\" }\n";

/// What a script sees of the ant's `Foe`, each step.
const LOOK: &str = "function step(dt)\n  local ant = find(\"ant\")\n  state.had = has(ant, \"Foe\")\n  state.count = #each(\"Foe\")\nend\n";

/// A script that reads the ant's `Foe` whether it has one or not.
const READ: &str = "function step(dt)\n  state.health = get(find(\"ant\"), \"Foe\", \"health\")\nend\n";

fn server(granted: Trust) -> Server {
    served(granted, LOOK)
}

fn served(granted: Trust, script: &str) -> Server {
    let files = vec![
        ("game.toml".to_owned(), PROJECT.as_bytes().to_vec()),
        ("scene.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("look.luau".to_owned(), script.as_bytes().to_vec()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, granted)
}

fn checksum(server: &mut Server) -> Value {
    ask(server, "game.info", json!({}))["checksum"].clone()
}

fn parts(server: &mut Server, entity: &str) -> Vec<String> {
    let components = ask(server, "world.get", json!({"entity": entity}))["components"].clone();
    components.as_object().unwrap().keys().cloned().collect()
}

#[test]
fn a_part_is_put_on_and_taken_off_and_the_entity_keeps_its_id() {
    let mut server = server(Trust::Write);
    let start = checksum(&mut server);
    let put =
        ask(&mut server, "world.insert", json!({"entity": "ant", "component": "Rect", "fields": {"w": 8}}));
    assert_eq!(
        put,
        json!({"entity": "e0.0", "component": "Rect", "fields": {"w": 8.0, "h": 1.0, "color": 0xffffff, "layer": 0, "alpha": 1.0}})
    );
    assert_eq!(parts(&mut server, "e0.0"), ["Foe", "Rect", "Transform"]);
    assert_ne!(checksum(&mut server), start, "the world changed");
    // At its defaults, with `{}` or with nothing.
    let bare =
        ask(&mut server, "world.insert", json!({"entity": "ant", "component": "Opacity", "fields": {}}));
    assert_eq!(bare["fields"], json!({"alpha": 1.0}));
    ask(&mut server, "world.insert", json!({"entity": "e0.0", "component": "Screen"}));

    let taken = ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Rect"}));
    assert_eq!(taken, json!({"entity": "e0.0", "component": "Rect", "gone": []}));
    ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Opacity"}));
    ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Screen"}));
    assert_eq!(parts(&mut server, "ant"), ["Foe", "Transform"]);
    let read = call(&mut server, "world.get", json!({"entity": "ant", "component": "Rect"}));
    assert_eq!(read["error"]["data"]["code"], "E0003", "{read}");

    // The game steps on with what it was given, and a reset is the scene file again.
    ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Foe"}));
    ask(&mut server, "game.step", json!({"steps": 2}));
    assert_eq!(parts(&mut server, "ant"), ["Transform"]);
    ask(&mut server, "game.reset", json!({}));
    assert_eq!(
        (parts(&mut server, "ant"), checksum(&mut server)),
        (vec!["Foe".into(), "Transform".into()], start)
    );
}

#[test]
fn a_part_with_a_mistake_in_it_or_one_the_entity_has_is_not_put_on() {
    let mut server = server(Trust::Write);
    let start = checksum(&mut server);
    let wrong = [
        (json!({"entity": "bee", "component": "Rect"}), "E0414", "\"bee\""),
        (json!({"entity": "ant", "component": "Rec"}), "E0415", "no component named \"Rec\""),
        (
            json!({"entity": "ant", "component": "Rect", "fields": {"wide": 1}}),
            "E0004",
            "has no field \"wide\"",
        ),
        (
            json!({"entity": "ant", "component": "Rect", "fields": {"w": "big"}}),
            "E0416",
            "\"Rect.w\" holds a number",
        ),
        (json!({"entity": "ant", "component": "Rect", "fields": 3}), "E0413", "\"fields\" must be an object"),
        (
            json!({"entity": "ant", "component": "Transform"}),
            "E0413",
            "`ant` has a `Transform` already. world.set changes its fields",
        ),
        // What a scene and a spawn would be refused for.
        (
            json!({"entity": "ant", "component": "Sprite", "fields": {"image": "nope.png"}}),
            "E0420",
            "nope.png",
        ),
        (json!({"entity": "ant", "component": "Clip", "fields": {"name": "walk"}}), "E1001", "walk"),
        (
            json!({"entity": "ground", "component": "Collider"}),
            "E1107",
            "has a `TileCollider` and a `Collider`",
        ),
        (json!({"entity": "ant", "component": "Tween"}), "E1004", "names no field to change"),
    ];
    for (params, code, says) in wrong {
        let refused = call(&mut server, "world.insert", params.clone());
        assert_eq!(refused["error"]["data"]["code"], code, "{params}: {refused}");
        assert!(refused["error"]["message"].as_str().unwrap().contains(says), "{refused}");
        assert_eq!(checksum(&mut server), start, "{params}");
    }
    assert_eq!(parts(&mut server, "ant"), ["Foe", "Transform"]);
    assert_eq!(parts(&mut server, "ground"), ["TileCollider", "Tilemap", "Transform"]);
    ask(&mut server, "game.step", json!({}));
}

#[test]
fn a_part_something_else_needs_stays_and_the_refusal_says_what_needs_it() {
    let mut server = server(Trust::Write);
    let start = checksum(&mut server);
    let wrong = [
        (json!({"entity": "bee", "component": "Foe"}), "E0414", "\"bee\""),
        (json!({"entity": "ant", "component": "Fo"}), "E0415", "no component named \"Fo\""),
        (json!({"entity": "ant", "component": "Rect"}), "E0003", "the entity has no \"Rect\" component"),
        (
            json!({"entity": "hero", "component": "Collider"}),
            "E1111",
            "E1111: `hero` keeps its `Collider`, which something else needs: without it, the `Joint` of entity chain names \"hero\", which has no `Collider`.",
        ),
        (
            json!({"entity": "ground", "component": "Tilemap"}),
            "E1107",
            "E1107: `ground` keeps its `Tilemap`, which something else needs: without it, entity ground has a `TileCollider` and no `Tilemap`.",
        ),
    ];
    for (params, code, says) in wrong {
        let refused = call(&mut server, "world.remove", params.clone());
        assert_eq!(refused["error"]["data"]["code"], code, "{params}: {refused}");
        assert!(refused["error"]["message"].as_str().unwrap().contains(says), "{refused}");
        assert_eq!(checksum(&mut server), start, "{params}");
    }
    assert_eq!(parts(&mut server, "hero"), ["Body", "Collider", "Transform"]);
    // What needs nothing goes: a body is a still collider without its `Body`, and the
    // chain holds it as well.
    ask(&mut server, "world.remove", json!({"entity": "hero", "component": "Body"}));
    ask(&mut server, "world.remove", json!({"entity": "chain", "component": "Joint"}));
    ask(&mut server, "world.remove", json!({"entity": "hero", "component": "Collider"}));
    ask(&mut server, "game.step", json!({"steps": 3}));
}

#[test]
fn a_node_that_others_are_in_keeps_its_node() {
    let project = "scene = \"scene.toml\"\n\n[ui]\n";
    let scene = "[menu]\nTransform = {}\nScreen = {}\nNode = { w = 100, h = 100 }\n\n[play]\nTransform = {}\nScreen = {}\nNode = { parent = \"menu\", w = 10, h = 10 }\nButton = {}\n";
    let files = vec![("game.toml".to_owned(), project), ("scene.toml".to_owned(), scene)];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let start = checksum(&mut server);
    let refused = call(&mut server, "world.remove", json!({"entity": "menu", "component": "Node"}));
    assert_eq!(refused["error"]["data"]["code"], "E1301", "{refused}");
    assert!(
        refused["error"]["message"].as_str().unwrap().starts_with(
            "E1301: `menu` keeps its `Node`, which something else needs: without it, the `Node` of"
        ),
        "{refused}"
    );
    assert_eq!(checksum(&mut server), start);
    ask(&mut server, "world.remove", json!({"entity": "play", "component": "Button"}));
    ask(&mut server, "world.remove", json!({"entity": "play", "component": "Node"}));
    ask(&mut server, "world.remove", json!({"entity": "menu", "component": "Node"}));
    ask(&mut server, "game.step", json!({}));
}

#[test]
fn the_tweens_of_a_part_go_with_it_and_others_stay() {
    let mut server = server(Trust::Write);
    // The ant is e0.0: two tweens of its `Transform`, one of its `Foe`.
    let tween = |server: &mut Server, component: &str, field: &str| {
        let fields = json!({"slot": 0, "generation": 0, "component": component, "field": field, "to": 50, "seconds": 9});
        ask(server, "world.spawn", json!({"components": {"Tween": fields}}))["entity"].clone()
    };
    let (x, y, health) = (
        tween(&mut server, "Transform", "x"),
        tween(&mut server, "Transform", "y"),
        tween(&mut server, "Foe", "health"),
    );
    ask(&mut server, "game.step", json!({}));
    let taken = ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Transform"}));
    assert_eq!(taken["gone"], json!([x, y]));
    let alive = |server: &mut Server, entity: &Value| {
        call(server, "world.get", json!({"entity": entity}))["error"].is_null()
    };
    assert!(!alive(&mut server, &x) && !alive(&mut server, &y));
    assert!(alive(&mut server, &health), "a tween of another part stays");
    ask(&mut server, "game.step", json!({"steps": 2}));

    // A world that was wrong before is said as it is, not blamed on what is taken off.
    ask(&mut server, "world.insert", json!({"entity": "ant", "component": "Rect"}));
    ask(
        &mut server,
        "world.set",
        json!({"entity": health, "component": "Tween", "field": "field", "value": ""}),
    );
    let refused = call(&mut server, "world.remove", json!({"entity": "ant", "component": "Rect"}));
    let said = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(said.starts_with("E1004: the `Tween` of the entity "), "{refused}");
    assert_eq!(parts(&mut server, "ant"), ["Foe", "Rect"]);
}

#[test]
fn a_script_sees_an_entity_without_the_part_as_any_other() {
    let mut server = server(Trust::Write);
    ask(&mut server, "game.step", json!({}));
    let state = |server: &mut Server| ask(server, "script.state", json!({}))["states"]["look.luau"].clone();
    assert_eq!((&state(&mut server)["had"], &state(&mut server)["count"]), (&json!(true), &json!(1)));
    ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Foe"}));
    ask(&mut server, "game.step", json!({}));
    assert_eq!((&state(&mut server)["had"], &state(&mut server)["count"]), (&json!(false), &json!(0)));
    // Reading it stops the step at that line, as for any entity without it.
    let mut reader = served(Trust::Write, READ);
    ask(&mut reader, "game.step", json!({}));
    ask(&mut reader, "world.remove", json!({"entity": "ant", "component": "Foe"}));
    let stopped = call(&mut reader, "game.step", json!({}));
    let said = stopped["error"]["message"].as_str().unwrap_or_default();
    assert!(
        said.starts_with("E0302 look.luau line 2: ")
            && said.contains("E0003: the entity has no \"Foe\" component"),
        "{stopped}"
    );
}

#[test]
fn a_part_put_on_is_the_client_s_and_a_snapshot_holds_it() {
    let mut server = server(Trust::Write);
    ask(&mut server, "blame.on", json!({}));
    let before = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    let start = checksum(&mut server);
    ask(&mut server, "world.insert", json!({"entity": "ant", "component": "Rect", "fields": {"w": 8}}));
    for field in ["w", "h"] {
        let blamed =
            ask(&mut server, "blame.value", json!({"entity": "ant", "component": "Rect", "field": field}));
        assert_eq!(blamed["writer"]["kind"], "client", "{field}: {blamed}");
    }
    let after = ask(&mut server, "game.snapshot", json!({}))["id"].clone();
    let with = checksum(&mut server);
    ask(&mut server, "game.restore", json!({"id": before}));
    assert_eq!(
        (parts(&mut server, "ant"), checksum(&mut server)),
        (vec!["Foe".into(), "Transform".into()], start)
    );
    ask(&mut server, "game.restore", json!({"id": after}));
    assert_eq!(checksum(&mut server), with);
    assert_eq!(parts(&mut server, "ant"), ["Foe", "Rect", "Transform"]);

    // The same commands on another server come to the same world, step for step.
    let mut other = server_with_rect();
    ask(&mut server, "game.step", json!({"steps": 30}));
    ask(&mut other, "game.step", json!({"steps": 30}));
    assert_eq!(checksum(&mut server), checksum(&mut other));
}

fn server_with_rect() -> Server {
    let mut server = server(Trust::Write);
    ask(&mut server, "world.insert", json!({"entity": "ant", "component": "Rect", "fields": {"w": 8}}));
    server
}

#[test]
fn a_collider_put_on_is_a_body_before_any_step_and_gone_when_taken_off() {
    let mut server = server(Trust::Write);
    let shapes =
        |server: &mut Server| ask(server, "physics.read", json!({}))["shapes"].as_array().unwrap().len();
    let had = shapes(&mut server);
    ask(&mut server, "world.insert", json!({"entity": "ant", "component": "Collider", "fields": {"w": 4}}));
    assert_eq!(shapes(&mut server), had + 1, "an editor's overlay has it without a step");
    ask(&mut server, "world.remove", json!({"entity": "ant", "component": "Collider"}));
    assert_eq!(shapes(&mut server), had);
}

#[test]
fn putting_on_and_taking_off_are_writes() {
    let mut reader = served(Trust::Read, LOOK);
    for method in ["world.insert", "world.remove"] {
        let refused = call(&mut reader, method, json!({"entity": "ant", "component": "Rect"}));
        assert_eq!(refused["error"]["data"]["code"], "E0417", "{refused}");
    }
}

#[test]
fn several_writes_are_made_as_one_and_a_refused_one_leaves_the_world_as_it_was() {
    let mut server = server(Trust::Write);
    ask(&mut server, "blame.on", json!({}));
    let before = checksum(&mut server);
    let count =
        |server: &mut Server| ask(server, "world.entities", json!({}))["entities"].as_array().unwrap().len();
    let things = count(&mut server);
    // "Paint tiles": a thing, a part on it, a value of the part. The third refuses (no such
    // field): nothing is made, the slot the spawn took too.
    let paint = |field: &str| {
        json!({"writes": [
            {"op": "spawn", "name": "tile", "components": {"Transform": {"x": 32}}},
            {"op": "insert", "entity": "$0", "component": "Foe", "fields": {"kind": "rock"}},
            {"op": "set", "entity": "$0", "component": "Foe", "field": field, "value": 9},
        ]})
    };
    let refused = call(&mut server, "world.apply", paint("hp"));
    let message = refused["error"]["message"].as_str().unwrap();
    assert_eq!(refused["error"]["data"]["code"], "E0004", "the refused write's own code: {refused}");
    assert!(message.starts_with("E0004: world.apply wrote nothing: writes[2] was refused: "), "{message}");
    assert_eq!(checksum(&mut server), before, "the world as it was, to the bit");
    assert_eq!(count(&mut server), things);
    assert!(call(&mut server, "world.get", json!({"entity": "tile"}))["error"].is_object(), "no tile");

    // The same with the right field: all three, one answer each.
    let done = ask(&mut server, "world.apply", paint("health"));
    let writes = done["writes"].as_array().unwrap();
    assert_eq!(writes.len(), 3);
    assert_eq!((&writes[0]["name"], &writes[2]["value"]), (&json!("tile"), &json!(9)), "{done}");
    let tile = ask(&mut server, "world.get", json!({"entity": "tile"}));
    assert_eq!(tile["components"]["Foe"], json!({"health": 9, "kind": "rock"}), "{tile}");
    assert_eq!(tile["components"]["Transform"]["x"], 32.0);
    let writer =
        ask(&mut server, "blame.value", json!({"entity": "tile", "component": "Foe", "field": "health"}));
    assert_eq!(writer["writer"]["kind"], "client", "{writer}");

    // A mistake in the list itself: an entity named by a write that is not earlier, an op
    // no command makes. Each is refused before anything is written.
    let ahead = call(&mut server, "world.apply", json!({"writes": [{"op": "despawn", "entity": "$0"}]}));
    assert_eq!(ahead["error"]["data"]["code"], "E0413", "{ahead}");
    assert!(ahead["error"]["message"].as_str().unwrap().contains("writes[0]"), "{ahead}");
    let unknown = call(&mut server, "world.apply", json!({"writes": [{"op": "paint"}]}));
    assert!(
        unknown["error"]["message"]
            .as_str()
            .unwrap()
            .contains("\"spawn\", \"insert\", \"set\", \"remove\", \"despawn\""),
        "{unknown}"
    );
    assert_eq!(call(&mut server, "world.apply", json!({"writes": []}))["error"]["data"]["code"], "E0413");
    // Read trust writes nothing, as with each write's own command.
    let mut reader = served(Trust::Read, LOOK);
    let denied = call(&mut reader, "world.apply", paint("health"));
    assert!(denied["error"].is_object(), "{denied}");
}
