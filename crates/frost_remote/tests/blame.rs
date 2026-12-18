//! Blame over the protocol: why a value is what it is.

mod common;

use common::{fixtures, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn game(name: &str, granted: Trust) -> Server {
    let session = Session::load(&fixtures().join(format!("../{name}/game.toml"))).unwrap();
    Server::new(session, Dialect::Protocol, granted)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply["error"].is_null(), "{method}: {reply}");
    reply["result"].clone()
}

const SCENE: &str = "[dot]\nTransform = { x = 5 }\n\n[wall]\nTransform = { y = 2 }\n";
const PLAY: &str = r#"local function nudge(e, by)
    set(e, "Transform", "x", get(e, "Transform", "x") + by)
end

function step(dt)
    local dot = find("dot")
    nudge(dot, 1)
    if get(dot, "Transform", "x") == 8 then
        set(dot, "Transform", "y", 40)
        state.made = spawn({ name = "spark", Transform = { x = 1 } })
    end
end
"#;

/// A game small enough to know every line of: a scene of two entities and one script.
fn small(granted: Trust) -> Server {
    let project = "scene = \"levels/s.toml\"\nscripts = [\"play.luau\"]\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("levels/s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("play.luau".to_owned(), PLAY.as_bytes().to_vec()),
    ];
    let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, granted)
}

fn value(server: &mut Server, entity: &str, field: &str, history: u64) -> Value {
    let params = json!({"entity": entity, "component": "Transform", "field": field, "history": history});
    ask(server, "blame.value", params)
}

#[test]
fn a_value_names_the_line_that_wrote_it_and_what_it_was_before() {
    let mut server = small(Trust::Read);
    // Nothing is kept until it is asked for, and a question then says how to ask.
    let refused =
        call(&mut server, "blame.value", json!({"entity": "dot", "component": "Transform", "field": "x"}));
    assert_eq!(refused["error"]["data"]["code"], "E0432", "{refused}");
    assert!(refused["error"]["message"].as_str().unwrap().contains("Turn it on with blame.on"), "{refused}");
    // Read trust is enough to turn it on. At step 0 the game is played again from its
    // files, so what the scene wrote is known too.
    let on = ask(&mut server, "blame.on", json!({}));
    assert_eq!(on, json!({"step": 0, "on": true, "since": 0, "whole": true, "fields": 2, "runs": 2}));
    let bad = call(&mut server, "blame.on", json!({"on": 1}));
    assert_eq!(bad["error"]["data"]["code"], "E0413", "{bad}");

    let mut server = small(Trust::Trusted);
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.seek", json!({"step": 5}));
    // The script's helper wrote x in every step; before that the scene file did.
    let x = value(&mut server, "dot", "x", 8);
    let by_script = json!({
        "kind": "script", "file": "play.luau", "line": 2, "function": "nudge",
        // Each with the text of its line, as the code read when it ran.
        "text": r#"set(e, "Transform", "x", get(e, "Transform", "x") + by)"#,
        // The helper wrote; `step` called it, and the engine called `step`.
        "callers": [{"file": "play.luau", "line": 7, "function": "step", "text": "nudge(dot, 1)"}],
        "first": 1, "last": 5, "writes": 5, "old": 5.0, "old_step": 0, "new": 10.0,
    });
    let by_scene = json!({
        "kind": "scene", "file": "levels/s.toml", "line": 2,
        "first": 0, "last": 0, "writes": 1, "old": 0.0, "old_step": null, "new": 5.0,
    });
    assert_eq!((&x["value"], &x["step"], &x["since"]), (&json!(10.0), &json!(5), &json!(0)), "{x}");
    assert_eq!(x["writer"], by_script, "{x}");
    assert_eq!(x["history"], json!([by_script, by_scene]), "the latest first: {x}");
    assert_eq!(value(&mut server, "dot", "x", 0)["history"], json!([]), "none unless asked for");
    // One write, in the third step, by a line of `step` itself.
    let y = value(&mut server, "dot", "y", 1);
    let once = json!({
        "kind": "script", "file": "play.luau", "line": 9, "function": "step", "callers": [],
        "text": r#"set(dot, "Transform", "y", 40)"#,
        "first": 3, "last": 3, "writes": 1, "old": 0.0, "old_step": null, "new": 40.0,
    });
    assert_eq!(y["writer"], once, "{y}");
    // A field nobody wrote has its default, and that is known because all was watched.
    assert_eq!(value(&mut server, "wall", "x", 1)["writer"], json!({"kind": "default"}));
    assert_eq!(value(&mut server, "wall", "y", 1)["writer"]["line"], 5);

    // Who made an entity: a line of the scene, or the line that spawned it.
    let wall = ask(&mut server, "blame.entity", json!({"entity": "wall"}));
    assert_eq!(
        wall["made"],
        json!({"kind": "scene", "file": "levels/s.toml", "line": 4, "step": 0}),
        "{wall}"
    );
    let spark = ask(&mut server, "blame.entity", json!({"entity": "spark"}));
    let spawned = json!({
        "kind": "script", "file": "play.luau", "line": 10, "function": "step", "callers": [], "step": 3,
        "text": r#"state.made = spawn({ name = "spark", Transform = { x = 1 } })"#,
    });
    assert_eq!((&spark["made"], &spark["name"]), (&spawned, &json!("spark")), "{spark}");
    assert_eq!(
        value(&mut server, "spark", "x", 1)["writer"]["line"],
        10,
        "what a spawn fills in is its line's"
    );

    // A client's write is the client's, with the trust it had.
    ask(
        &mut server,
        "world.set",
        json!({"entity": "dot", "component": "Transform", "field": "x", "value": 100.0}),
    );
    let x = value(&mut server, "dot", "x", 2);
    let by_client = json!({
        "kind": "client", "trust": "trusted-project-only", "hand": 0, "who": "a client", "agent": false,
        "first": 5, "last": 5, "writes": 1, "old": 10.0, "old_step": 5, "new": 100.0,
    });
    assert_eq!(x["history"], json!([by_client, by_script]), "{x}");

    // Off, nothing is kept.
    let off = ask(&mut server, "blame.on", json!({"on": false}));
    assert_eq!(off, json!({"step": 5, "on": false, "since": null, "whole": false, "fields": 0, "runs": 0}));
    let refused = call(&mut server, "blame.entity", json!({"entity": "dot"}));
    assert_eq!(refused["error"]["data"]["code"], "E0432", "{refused}");
    // The game has strayed from its recording (a client wrote to it), so turning it on
    // again cannot play it back: what came before is not known, and says so.
    let on = ask(&mut server, "blame.on", json!({}));
    assert_eq!((&on["since"], &on["whole"], &on["step"]), (&json!(5), &json!(false), &json!(5)), "{on}");
    assert_eq!(value(&mut server, "dot", "x", 1)["writer"], json!({"kind": "unknown"}));
    assert_eq!(ask(&mut server, "blame.entity", json!({"entity": "dot"}))["made"], Value::Null);
    ask(&mut server, "game.step", json!({}));
    assert_eq!(value(&mut server, "dot", "x", 1)["writer"]["first"], 6);
    // A reset loads the game again, watched from its first write.
    ask(&mut server, "game.reset", json!({}));
    assert_eq!(value(&mut server, "dot", "x", 1)["writer"], by_scene);
}

#[test]
fn the_engine_s_own_systems_sign_what_they_write() {
    let last = |name: &str, steps: u64, entity: &str, component: &str, field: &str| {
        let mut server = game(name, Trust::Write);
        ask(&mut server, "blame.on", json!({}));
        ask(&mut server, "game.seek", json!({"step": steps}));
        let params = json!({"entity": entity, "component": component, "field": field});
        ask(&mut server, "blame.value", params)["writer"].clone()
    };
    // The interface lays a button out and colours it; physics moves a body.
    let ui = last("menu", 20, "play", "Transform", "y");
    assert_eq!(
        (&ui["kind"], &ui["system"], &ui["first"]),
        (&json!("system"), &json!("ui"), &json!(0)),
        "{ui}"
    );
    let colour = last("menu", 20, "open", "Rect", "color");
    assert_eq!(
        (&colour["system"], &colour["last"]),
        (&json!("ui"), &json!(11)),
        "the focus came to it: {colour}"
    );
    let fell = last("ballast", 60, "hero", "Transform", "y");
    assert_eq!((&fell["kind"], &fell["system"]), (&json!("system"), &json!("physics")), "{fell}");
    // Cinder's hero is placed by its script, and was spawned by it.
    let mut cinder = game("platformer", Trust::Write);
    ask(&mut cinder, "blame.on", json!({}));
    ask(&mut cinder, "game.seek", json!({"step": 400}));
    let x =
        ask(&mut cinder, "blame.value", json!({"entity": "hero", "component": "Transform", "field": "x"}));
    let writer = &x["writer"];
    assert_eq!(
        (&writer["kind"], &writer["file"], &writer["last"]),
        (&json!("script"), &json!("main.luau"), &json!(400)),
        "{x}"
    );
    assert!(writer["line"].as_u64().unwrap() > 0 && writer["function"].is_string(), "{x}");
    let made = ask(&mut cinder, "blame.entity", json!({"entity": "hero"}));
    assert_eq!((&made["made"]["kind"], &made["made"]["step"]), (&json!("script"), &json!(0)), "{made}");
}

#[test]
fn a_game_is_the_same_game_with_blame_on() {
    // Every fixture's recorded game, step by step: the same checksums on and off.
    let mut games: Vec<_> = std::fs::read_dir(fixtures().join("..")).unwrap().flatten().collect();
    games.sort_by_key(|entry| entry.path());
    let mut compared = 0;
    for entry in games {
        let path = entry.path().join("game.toml");
        if !path.is_file() {
            continue;
        }
        let play = |on: bool| {
            let session = Session::load(&path).unwrap();
            let steps = session.replay().map_or(0, |replay| replay.steps.min(300));
            let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
            if on {
                assert_eq!(ask(&mut server, "blame.on", json!({}))["whole"], true);
            }
            let sums: Vec<Value> = (0..=steps)
                .step_by(50)
                .map(|step| ask(&mut server, "game.seek", json!({"step": step}))["checksum"].clone())
                .collect();
            (server, sums)
        };
        let ((_, off), (mut watched, on)) = (play(false), play(true));
        assert_eq!(off, on, "{}", path.display());
        // And it was watched: a game that has entities has a history.
        let kept = ask(&mut watched, "blame.on", json!({}));
        let entities = ask(&mut watched, "world.entities", json!({}))["entities"].as_array().unwrap().len();
        assert!(entities == 0 || kept["fields"].as_u64().unwrap() > 0, "{}: {kept}", path.display());
        compared += 1;
    }
    assert!(compared >= 21, "{compared}");

    // The same picture, where this machine can draw one.
    let frame = |on: bool| {
        let mut server = game("menu", Trust::Write);
        if on {
            ask(&mut server, "blame.on", json!({}));
        }
        ask(&mut server, "game.seek", json!({"step": 96}));
        call(&mut server, "frame.capture", json!({}))
    };
    let (plain, watched) = (frame(false), frame(true));
    if common::no_adapter("a_game_is_the_same_game_with_blame_on", &plain["error"]["data"]["code"]) {
        return;
    }
    assert!(plain["error"].is_null(), "{plain}");
    assert_eq!(plain["result"]["png"], watched["result"]["png"]);
}

#[test]
fn a_pixel_names_what_is_drawn_there_who_made_it_and_who_put_it_there() {
    let mut server = game("ballast", Trust::Write);
    let size = ask(&mut server, "game.info", json!({}));
    let asked = call(&mut server, "blame.pixel", json!({"x": 1, "y": 1}));
    assert_eq!(asked["error"]["data"]["code"], "E0432", "{asked}");
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.seek", json!({"step": 60}));
    // The hero is a mover: physics puts it where it is, and says what it stood on.
    let at = |server: &mut Server, field: &str| value(server, "hero", field, 0);
    let (x, y) = (at(&mut server, "x"), at(&mut server, "y"));
    assert_eq!((&y["writer"]["kind"], &y["writer"]["system"]), (&json!("system"), &json!("physics")), "{y}");
    let floor = y["writer"]["on"].as_str().unwrap_or_else(|| panic!("{y}")).to_owned();
    let stood = ask(&mut server, "blame.entity", json!({"entity": floor}));
    assert_eq!(stood["made"]["kind"], "scene", "{stood}");
    // The pixel at the hero's middle. The camera shows the world at twice its size
    // from the frame's bottom-left corner, and a picture's rows count down from the top.
    let column = (x["value"].as_f64().unwrap() * 2.0) as u64;
    let row = size["height"].as_u64().unwrap() - (y["value"].as_f64().unwrap() * 2.0) as u64;
    let seen = ask(&mut server, "blame.pixel", json!({"x": column, "y": row}));
    let hits = seen["hits"].as_array().unwrap();
    let hero = hits.iter().find(|hit| hit["name"] == "hero").unwrap_or_else(|| panic!("{seen}"));
    assert_eq!((&hero["kind"], &hero["layer"], &hero["added"]), (&json!("Sprite"), &json!(3), &json!(false)));
    assert_eq!((&hero["made"]["kind"], &hero["made"]["file"]), (&json!("scene"), &json!("room1.toml")));
    assert_eq!(hero["made"]["line"], 63, "{hero}");
    let placed = hero["placed"].as_array().unwrap();
    let fields: Vec<&str> = placed.iter().map(|field| field["field"].as_str().unwrap()).collect();
    assert_eq!(fields, ["x", "y", "layer"]);
    assert_eq!(placed[1]["writer"], y["writer"]);
    assert_eq!((&placed[2]["component"], &placed[2]["writer"]["kind"]), (&json!("Sprite"), &json!("scene")));
    // What is in front comes first: nothing after the hero is in a layer above its own.
    let layers: Vec<i64> = hits.iter().map(|hit| hit["layer"].as_i64().unwrap()).collect();
    assert!(layers.windows(2).all(|pair| pair[0] >= pair[1]), "{layers:?}");
    // What the hero stood on is not named once it is gone, whatever has its slot now.
    ask(&mut server, "world.despawn", json!({"entity": floor}));
    let gone = at(&mut server, "y");
    assert!(gone["writer"]["on"].is_null() && gone["writer"].get("on").is_some(), "{gone}");
    let new = ask(&mut server, "world.spawn", json!({"components": {}}));
    assert_eq!(new["entity"].as_str().unwrap().split('.').next(), floor.split('.').next(), "the same slot");
    assert!(at(&mut server, "y")["writer"]["on"].is_null());
    // A pixel outside the frame is refused, with the frame's size.
    let outside = call(&mut server, "blame.pixel", json!({"x": 100_000, "y": 0}));
    assert_eq!(outside["error"]["data"]["code"], "E0413", "{outside}");
}

#[test]
fn what_is_drawn_at_a_pixel_and_in_a_box_is_answered_with_no_blame_and_is_what_blame_says() {
    let mut server = game("ballast", Trust::Write);
    ask(&mut server, "game.seek", json!({"step": 60}));
    let size = ask(&mut server, "game.info", json!({}));
    let (width, height) = (size["width"].as_u64().unwrap(), size["height"].as_u64().unwrap());
    // The hero's middle, as the test above finds it: no blame is on, and none is needed.
    let hero = ask(&mut server, "world.get", json!({"entity": "hero", "component": "Transform"}));
    let place = |field: &str| hero["components"]["Transform"][field].as_f64().unwrap();
    let (column, row) = ((place("x") * 2.0) as u64, height - (place("y") * 2.0) as u64);
    let seen = ask(&mut server, "frame.at", json!({"x": column, "y": row}));
    let hits = seen["hits"].as_array().unwrap();
    let front = &hits[0];
    assert_eq!(
        (&front["name"], &front["kind"], &front["node"]),
        (&json!("hero"), &json!("Sprite"), &json!(false))
    );
    assert_eq!(
        (&front["tile"], &front["coverage"], &front["alpha"]),
        (&Value::Null, &json!(255), &json!(255))
    );
    assert!(front["fills"].as_f64().unwrap() < 0.05, "{front}");
    // The backdrop is behind everything and fills the frame.
    let back = hits.last().unwrap();
    assert_eq!((&back["name"], &back["fills"]), (&json!("hold"), &json!(1.0)), "{seen}");
    // Its box is the whole frame, though its scene gives the sprite no size; the hero's
    // is a box around the pixel asked, in the same pixels.
    let frame = json!({"x": 0.0, "y": 0.0, "w": width as f64, "h": height as f64});
    assert_eq!(back["box"], frame, "{back}");
    let side = |name: &str| front["box"][name].as_f64().unwrap();
    let (left, top) = (side("x"), side("y"));
    assert!(left <= column as f64 && column as f64 <= left + side("w"), "{front}");
    assert!(top <= row as f64 && row as f64 <= top + side("h") && side("h") < 100.0, "{front}");
    // A wall of the room is a tile, named by its column and its row from the top.
    let corner = ask(&mut server, "frame.at", json!({"x": 3, "y": height - 3}));
    let wall = &corner["hits"][0];
    assert_eq!(
        (&wall["name"], &wall["kind"], &wall["tile"]["column"]),
        (&json!("room"), &json!("Tilemap"), &json!(0))
    );
    // The cell it names is the character of the map's `rows` that draws there.
    let map = ask(&mut server, "world.get", json!({"entity": "room", "component": "Tilemap"}));
    let map = &map["components"]["Tilemap"];
    let line = map["rows"].as_str().unwrap().lines().nth(wall["tile"]["row"].as_u64().unwrap() as usize);
    let drawn = line.and_then(|line| line.chars().next()).unwrap_or_else(|| panic!("{wall}"));
    assert!(map["legend"].as_str().unwrap().contains(drawn), "{drawn:?} draws no tile: {wall}");
    // The shade over the room is there at no opacity: what covers nothing is not
    // listed. Given some, it is in front of the room and fills the frame.
    let named = |seen: &Value, name: &str| {
        seen["hits"].as_array().unwrap().iter().find(|hit| hit["name"] == name).cloned()
    };
    assert_eq!(named(&seen, "shade"), None, "{seen}");
    let dim = json!({"entity": "shade", "component": "Opacity", "field": "alpha", "value": 170.0 / 255.0});
    ask(&mut server, "world.set", dim);
    let dimmed = ask(&mut server, "frame.at", json!({"x": column, "y": row}));
    let shade = named(&dimmed, "shade").unwrap_or_else(|| panic!("{dimmed}"));
    assert_eq!((&shade["fills"], &shade["kind"]), (&json!(1.0), &json!("Sprite")), "{shade}");
    let (covers, clear) = (shade["alpha"].as_u64().unwrap(), shade["coverage"].as_u64().unwrap());
    assert_eq!(covers, (clear * 170 + 127) / 255, "its picture's alpha times its opacity: {shade}");
    assert_eq!(dimmed["hits"][0]["name"], "shade", "layer 28 is in front of the room: {dimmed}");
    ask(
        &mut server,
        "world.set",
        json!({"entity": "shade", "component": "Opacity", "field": "alpha", "value": 0.0}),
    );

    // blame.pixel answers the same hits, and of each who made it and who placed it.
    let mut blamed = game("ballast", Trust::Write);
    ask(&mut blamed, "blame.on", json!({}));
    ask(&mut blamed, "game.seek", json!({"step": 60}));
    let mut why = ask(&mut blamed, "blame.pixel", json!({"x": column, "y": row}));
    for hit in why["hits"].as_array_mut().unwrap() {
        let hit = hit.as_object_mut().unwrap();
        assert!(hit.remove("made").is_some() && hit.remove("placed").is_some());
    }
    assert_eq!(why["hits"], seen["hits"]);

    // A box takes what touches it, by boxes: the hero's, cut to one pixel, is the hero,
    // the tile under the pixel if there is one, and the backdrop.
    let boxed = ask(&mut server, "frame.in", json!({"x": column, "y": row, "w": 1, "h": 1}));
    let names: Vec<&str> =
        boxed["hits"].as_array().unwrap().iter().filter_map(|hit| hit["name"].as_str()).collect();
    assert!(names.contains(&"hero") && names.last() == Some(&"hold"), "{boxed}");
    assert!(boxed["hits"]
        .as_array()
        .unwrap()
        .iter()
        .all(|hit| hit["coverage"].is_null() && hit["tile"].is_null()));
    // One that runs past the frame is cut at its edge, and one with no size is refused.
    let wide = ask(&mut server, "frame.in", json!({"x": width - 4, "y": 0, "w": 900, "h": 900}));
    assert_eq!((&wide["w"], &wide["h"]), (&json!(4), &json!(height)));
    for (method, params) in [
        ("frame.at", json!({"x": width, "y": 0})),
        ("frame.in", json!({"x": 0, "y": height, "w": 1, "h": 1})),
        ("frame.in", json!({"x": 0, "y": 0, "w": 0, "h": 1})),
    ] {
        let refused = call(&mut server, method, params);
        assert_eq!(refused["error"]["data"]["code"], "E0413", "{method}: {refused}");
    }

    // An interface's node says that it is one.
    let mut menu = game("menu", Trust::Read);
    let tree = ask(&mut menu, "ui.tree", json!({}));
    let drawn = tree["nodes"].as_array().unwrap().iter().find_map(|node| {
        let middle = (node["x"].as_f64()? as u64, node["y"].as_f64()? as u64);
        let frame = ask(&mut menu, "game.info", json!({}));
        let at = json!({"x": middle.0, "y": (frame["height"].as_u64()?).checked_sub(middle.1)?});
        let hits = ask(&mut menu, "frame.at", at);
        hits["hits"].as_array()?.iter().find(|hit| hit["node"] == true).cloned()
    });
    assert!(drawn.is_some(), "no node of the menu is drawn at its own middle: {tree}");
    // A letter is a hit where it has ink: somewhere in the top half of the frame the
    // menu writes something.
    let frame = ask(&mut menu, "game.info", json!({}));
    let (wide, tall) = (frame["width"].as_u64().unwrap(), frame["height"].as_u64().unwrap());
    let mut pixels = (0..tall / 2).step_by(3).flat_map(|y| (0..wide).step_by(3).map(move |x| (x, y)));
    let inked = pixels.find_map(|(x, y)| {
        let seen = ask(&mut menu, "frame.at", json!({"x": x, "y": y}));
        seen["hits"].as_array()?.iter().find(|hit| hit["kind"] == "Text").cloned()
    });
    let inked = inked.expect("the menu has no letter in the top half of its frame");
    assert!(inked["coverage"].as_u64().unwrap() > 0 && inked["tile"].is_null(), "{inked}");
}

#[test]
fn a_turned_thing_has_its_outline_and_the_frame_says_which_part_of_the_world_it_shows() {
    let mut server = small(Trust::Write);
    let size = ask(&mut server, "game.info", json!({}));
    let (width, height) = (size["width"].as_f64().unwrap(), size["height"].as_f64().unwrap());
    // With no camera the frame shows the world from its own corner, a unit a pixel.
    let seen = ask(&mut server, "frame.view", json!({}));
    assert_eq!((&seen["width"], &seen["height"]), (&size["width"], &size["height"]));
    let whole = json!({"left": 0.0, "bottom": 0.0, "right": width, "top": height});
    assert_eq!((&seen["step"], &seen["view"]), (&json!(0), &whole), "{seen}");

    // A bar of 40 by 4 about 100, 50, stood on end: its box is upright, 4 by 40, and it
    // is turned 90 degrees from a box of 40 by 4 about the same middle.
    let bar = json!({"Transform": {"x": 100, "y": 50}, "Rect": {"w": 40, "h": 4}, "Rotation": {"angle": 90}});
    ask(&mut server, "world.spawn", json!({"name": "bar", "components": bar}));
    let row = height - 60.0;
    let hit = |server: &mut Server, x: f64, y: f64| {
        let seen = ask(server, "frame.at", json!({"x": x as u64, "y": y as u64}));
        seen["hits"][0].clone()
    };
    let stood = hit(&mut server, 100.0, row);
    assert_eq!(stood["name"], "bar", "{stood}");
    let upright = json!({"x": 98.0, "y": height - 70.0, "w": 4.0, "h": 40.0});
    let own = json!({"x": 80.0, "y": height - 52.0, "w": 40.0, "h": 4.0, "angle": 90.0});
    assert_eq!((&stood["box"], &stood["turned"]), (&upright, &own), "{stood}");
    // A box of the frame and blame.pixel say the same of it.
    let boxed = ask(&mut server, "frame.in", json!({"x": 99, "y": row as u64, "w": 2, "h": 2}));
    assert_eq!(boxed["hits"][0]["turned"], own, "{boxed}");
    ask(&mut server, "blame.on", json!({}));
    let blamed = ask(&mut server, "blame.pixel", json!({"x": 100, "y": row as u64}));
    assert_eq!(blamed["hits"][0]["turned"], own, "{blamed}");
    // Not turned, it has the box it stands in and no other.
    let flat = json!({"entity": "bar", "component": "Rotation", "field": "angle", "value": 0.0});
    ask(&mut server, "world.set", flat);
    let lying = hit(&mut server, 100.0, height - 50.0);
    assert_eq!(lying["box"], json!({"x": 80.0, "y": height - 52.0, "w": 40.0, "h": 4.0}), "{lying}");
    assert!(lying["turned"].is_null() && lying.get("turned").is_some(), "{lying}");

    // A camera at 200, 10 that shows twice the size: the frame's middle is that point,
    // and the frame shows half as much of the world each way.
    let eye = json!({"Transform": {"x": 200, "y": 10}, "Camera": {"zoom": 2}});
    ask(&mut server, "world.spawn", json!({"name": "eye", "components": eye}));
    let seen = ask(&mut server, "frame.view", json!({}));
    let (across, up) = (width / 4.0, height / 4.0);
    let view =
        json!({"left": 200.0 - across, "bottom": 10.0 - up, "right": 200.0 + across, "top": 10.0 + up});
    assert_eq!(seen["view"], view, "{seen}");
    // What is drawn agrees: a square just inside the view's top-left corner is drawn
    // at the frame's.
    let corner =
        json!({"Transform": {"x": 200.0 - across + 3.0, "y": 10.0 + up - 3.0}, "Rect": {"w": 2, "h": 2}});
    ask(&mut server, "world.spawn", json!({"name": "corner", "components": corner}));
    let found = hit(&mut server, 6.0, 6.0);
    assert_eq!(found["name"], "corner", "{found}");
    assert_eq!(found["box"], json!({"x": 4.0, "y": 4.0, "w": 4.0, "h": 4.0}), "{found}");
}

#[test]
fn the_text_of_a_line_that_wrote_is_the_code_that_ran_not_the_code_there_now() {
    let mut server = small(Trust::Trusted);
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.step", json!({"steps": 2}));
    // The helper's line is changed while the game runs: what it wrote before still reads
    // as it was, and what it writes after reads as it is.
    let faster = PLAY.replace("+ by)", "+ by * 2)");
    ask(&mut server, "script.reload", json!({"name": "play.luau", "source": faster}));
    let before = value(&mut server, "dot", "x", 1)["writer"]["text"].clone();
    assert_eq!(before, r#"set(e, "Transform", "x", get(e, "Transform", "x") + by)"#);
    ask(&mut server, "game.step", json!({"steps": 1}));
    let after = value(&mut server, "dot", "x", 2);
    assert_eq!(
        after["writer"]["text"], r#"set(e, "Transform", "x", get(e, "Transform", "x") + by * 2)"#,
        "{after}"
    );
    assert_eq!(after["history"][1]["text"], before, "the run before the reload keeps its text: {after}");
}

#[test]
fn the_text_of_a_version_older_than_the_newest_32_of_its_file_is_not_kept() {
    let mut server = small(Trust::Trusted);
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.step", json!({"steps": 1}));
    let quoted = |server: &mut Server| value(server, "dot", "x", 1)["writer"]["text"].clone();
    assert!(quoted(&mut server).is_string());
    // 32 other versions, none of which runs a step: the one that wrote is the 33rd newest.
    for version in 0..32 {
        let source = format!("{PLAY}-- version {version}\n");
        ask(&mut server, "script.reload", json!({"name": "play.luau", "source": source}));
    }
    let writer = value(&mut server, "dot", "x", 1)["writer"].clone();
    assert_eq!(
        (&writer["text"], &writer["file"], &writer["line"]),
        (&Value::Null, &json!("play.luau"), &json!(2)),
        "{writer}"
    );
    // What the newest version writes is quoted.
    ask(&mut server, "game.step", json!({"steps": 1}));
    assert!(quoted(&mut server).is_string());
}

#[test]
fn a_thing_that_is_gone_says_who_let_it_go_and_when() {
    // The wall goes at the dot's fourth step, from line 4 of the script.
    let play = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 4 then\n        despawn(find(\"wall\"))\n    end\nend\n";
    let project = "scene = \"levels/s.toml\"\nscripts = [\"play.luau\"]\n";
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("levels/s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("play.luau".to_owned(), play.as_bytes().to_vec()),
    ];
    let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let refused = call(&mut server, "blame.gone", json!({"name": "wall"}));
    assert!(refused["error"]["message"].as_str().unwrap().contains("Turn it on with blame.on"), "{refused}");
    ask(&mut server, "blame.on", json!({}));
    let alive = ask(&mut server, "blame.gone", json!({"name": "wall"}));
    assert_eq!((&alive["alive"], &alive["gone"]), (&json!(true), &Value::Null), "{alive}");

    ask(&mut server, "game.step", json!({"steps": 6}));
    let gone = ask(&mut server, "blame.gone", json!({"name": "wall"}));
    assert_eq!(gone["alive"], false, "{gone}");
    let by = &gone["gone"];
    assert_eq!(
        (&by["step"], &by["kind"], &by["file"], &by["line"]),
        (&json!(4), &json!("script"), &json!("play.luau"), &json!(4)),
        "{gone}"
    );
    assert!(by["entity"].as_str().is_some_and(|id| id.starts_with('e')), "{gone}");
    assert_eq!(
        (&by["scenes"], &gone["said"]),
        (&Value::Null, &json!("wall was despawned at step 4 by play.luau:4"))
    );
    // A client's despawn is the client's, and a name nothing ever had has no answer.
    ask(&mut server, "world.despawn", json!({"entity": "dot"}));
    let dot = ask(&mut server, "blame.gone", json!({"name": "dot"}));
    assert_eq!((&dot["gone"]["kind"], &dot["gone"]["step"]), (&json!("client"), &json!(6)), "{dot}");
    let never = ask(&mut server, "blame.gone", json!({"name": "nobody"}));
    assert_eq!((&never["alive"], &never["gone"]), (&json!(false), &Value::Null));
}

#[test]
fn a_thing_that_went_with_its_scene_names_the_scenes_and_the_line_that_changed_them() {
    // The hero is in room1 alone; at the third step the script, line 3, loads room2.
    let play = "function step(dt)\n    state.n = (state.n or 0) + 1\n    if state.n == 3 then scene.load(\"room2.toml\") end\nend\n";
    let files = vec![
        (
            "game.toml".to_owned(),
            b"scene = \"room1.toml\"\nscenes = [\"room2.toml\"]\nscripts = [\"play.luau\"]\n".to_vec(),
        ),
        ("room1.toml".to_owned(), b"[hero]\nTransform = { x = 1 }\n".to_vec()),
        ("room2.toml".to_owned(), b"[door]\nTransform = { x = 2 }\n".to_vec()),
        ("play.luau".to_owned(), play.as_bytes().to_vec()),
    ];
    let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.step", json!({"steps": 5}));
    let hero = ask(&mut server, "blame.gone", json!({"name": "hero"}));
    let gone = &hero["gone"];
    assert_eq!(
        (&gone["scenes"], &gone["kind"], &gone["file"], &gone["line"], &gone["step"]),
        (
            &json!({"from": "room1.toml", "to": "room2.toml"}),
            &json!("script"),
            &json!("play.luau"),
            &json!(3),
            &json!(3)
        ),
        "{hero}"
    );
    assert_eq!(hero["said"], "hero went with room1.toml at step 3, when play.luau:3 loaded room2.toml");
    // A client that loads a scene is the one that let what was there go.
    ask(&mut server, "scene.load", json!({"name": "room1.toml"}));
    let door = ask(&mut server, "blame.gone", json!({"name": "door"}));
    assert_eq!(
        (&door["gone"]["kind"], &door["gone"]["scenes"]["to"]),
        (&json!("client"), &json!("room1.toml")),
        "{door}"
    );
    assert!(
        door["said"].as_str().unwrap().starts_with("door went with room2.toml at step 5, when the client "),
        "{door}"
    );
}

#[test]
fn a_person_s_edits_are_each_their_own_run_numbered_from_the_step_they_were_made_at() {
    // No recording: stepping strays the game, so blame comes on mid-game.
    let files = vec![
        ("game.toml".to_owned(), b"scene = \"s.toml\"\nscripts = []\n".to_vec()),
        ("s.toml".to_owned(), b"[platform]\nTransform = { x = 640 }\n".to_vec()),
    ];
    let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    ask(&mut server, "session.hello", json!({"who": "You", "kind": "person"}));
    ask(&mut server, "game.step", json!({"steps": 60}));
    let on = ask(&mut server, "blame.on", json!({}));
    assert_eq!((&on["since"], &on["whole"]), (&json!(60), &json!(false)), "{on}");
    let set = |x: f64| json!({"entity": "platform", "component": "Transform", "field": "x", "value": x});
    // An edit, its undo, another edit: three acts, ten steps apart.
    for x in [700.0, 640.0, 650.0] {
        ask(&mut server, "world.set", set(x));
        ask(&mut server, "game.step", json!({"steps": 10}));
    }
    let asked = value(&mut server, "platform", "x", 4);
    let writer = &asked["writer"];
    assert_eq!(
        (
            &writer["who"],
            &writer["first"],
            &writer["last"],
            &writer["writes"],
            &writer["old"],
            &writer["new"]
        ),
        (&json!("You"), &json!(80), &json!(80), &json!(1), &json!(640.0), &json!(650.0)),
        "{asked}"
    );
    let firsts: Vec<&Value> = asked["history"].as_array().unwrap().iter().map(|run| &run["first"]).collect();
    assert_eq!(firsts, [&json!(80), &json!(70), &json!(60)], "{asked}");
}

#[test]
fn a_reloaded_script_whose_lines_moved_is_named_by_its_new_line() {
    let mut server = small(Trust::Trusted);
    ask(&mut server, "blame.on", json!({}));
    ask(&mut server, "game.step", json!({"steps": 1}));
    let line = |server: &mut Server| value(server, "dot", "x", 1)["writer"]["line"].clone();
    // `nudge`'s write is line 2 of PLAY.
    assert_eq!(line(&mut server), json!(2));
    // Three lines more above it: the same chunk's name, its write three lines down.
    let moved = format!("-- one\n-- two\n-- three\n{PLAY}");
    ask(&mut server, "script.reload", json!({"name": "play.luau", "source": moved}));
    ask(&mut server, "game.step", json!({"steps": 1}));
    assert_eq!(line(&mut server), json!(5));
    // And back: the first code's place again.
    ask(&mut server, "script.reload", json!({"name": "play.luau", "source": PLAY}));
    ask(&mut server, "game.step", json!({"steps": 1}));
    assert_eq!(line(&mut server), json!(2));
}
