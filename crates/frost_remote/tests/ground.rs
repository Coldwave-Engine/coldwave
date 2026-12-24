//! Grounds over the protocol: `fixtures/ground`'s hill, cooked from its 16-bit picture,
//! asked where it is high and where it is not.

mod common;

use common::{decode, fixtures, no_adapter, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

#[test]
fn ground_at_says_the_height_and_slope_of_the_cooked_hill_and_nothing_off_its_edge() {
    let session = Session::load(&fixtures().join("../ground/game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let top = call(&mut server, "ground.at", json!({"x": 0.0, "z": 0.0}))["result"].clone();
    assert_eq!(top["entity"], "field", "{top}");
    let height = top["height"].as_f64().unwrap();
    assert!(height > 2.4 && height < 2.5, "the hill's top, a sample's width from its peak: {height}");
    assert!(top["normal"][1].as_f64().unwrap() > 0.999, "level at the top: {top}");
    let side = call(&mut server, "ground.at", json!({"x": 6.0, "z": 0.0}))["result"].clone();
    let normal = &side["normal"];
    assert!(
        normal[0].as_f64().unwrap() > 0.15 && normal[2].as_f64().unwrap().abs() < 0.02,
        "it falls along +x: {side}"
    );
    assert!(side["height"].as_f64().unwrap() < height - 0.8);
    let off = call(&mut server, "ground.at", json!({"x": 40.0, "z": 0.0}))["result"].clone();
    assert_eq!(
        (off["entity"].clone(), off["height"].clone()),
        (Value::Null, Value::Null),
        "off its edge: {off}"
    );
    let unasked = call(&mut server, "ground.at", json!({"x": 1.0}));
    assert_eq!(unasked["error"]["data"]["code"], "E0413", "{unasked}");
}

#[test]
fn a_ground_whose_heights_are_not_a_grey_picture_is_e0490() {
    let files = [
        ("game.toml", "space = \"3d\"\nscene = \"s.toml\"\n"),
        ("s.toml", "[field]\nTransform = {}\nGround = { file = \"g.ground.toml\" }\n"),
        ("g.ground.toml", "heights = \"none.png\"\nsize = [10, 10]\n"),
    ]
    .map(|(name, text)| (name.to_owned(), text.to_owned()));
    let Err(error) = Session::from_files(std::path::Path::new("game.toml"), files) else {
        panic!("it loaded")
    };
    assert!(error.to_string().starts_with("E0490: g.ground.toml cannot be a ground"), "{error}");
}

/// A game beside `fixtures/ground`'s art: its own project file, scene and script in a
/// folder of their own, the hill's files copied in.
fn hill_game(name: &str, scene: &str, script: &str) -> std::path::PathBuf {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_ground_{name}_{}", std::process::id()));
    let art = folder.join("art");
    std::fs::create_dir_all(&art).unwrap();
    for file in ["hill.ground.toml", "hill.png"] {
        std::fs::copy(fixtures().join("../ground/art").join(file), art.join(file)).unwrap();
    }
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"walk.luau\"]\n\n[physics]\n";
    for (file, text) in [("game.toml", project), ("scene.toml", scene), ("walk.luau", script)] {
        std::fs::write(folder.join(file), text).unwrap();
    }
    folder.join("game.toml")
}

/// A script's `ground.at` is the protocol's answer, number for number; and a `Mover` on
/// a ground walks up the hill and over it, standing on it all the way.
#[test]
fn a_script_asks_the_ground_as_the_protocol_does_and_a_mover_walks_over_the_hill() {
    let scene = "[field]\nTransform = {}\nGround = { file = \"art/hill.ground.toml\" }\nCollider = { shape = \"ground\" }\n\n[hero]\nTransform = { x = -20, y = 1.5, z = 0.5 }\nCollider = { shape = \"capsule\", w = 0.6, h = 1.8 }\nMover = { slope = 40 }\n";
    let script = r#"
function step(dt)
    local hero = find("hero")
    set(hero, "Mover", "vx", 3)
    -- Gravity is the script's, as for any mover (fixtures/walk): it falls while not on something.
    local vy = if get(hero, "Mover", "grounded") then -0.5 else get(hero, "Mover", "vy") - 9.81 * dt
    set(hero, "Mover", "vy", math.max(vy, -20))
    local x, z = get(hero, "Transform", "x"), get(hero, "Transform", "z")
    local under = ground.at(x, z)
    state.x, state.z, state.feet = x, z, get(hero, "Transform", "y") - 0.9
    state.height, state.ny = under.height, under.ny
    state.grounded = get(hero, "Mover", "grounded")
    state.steps = (state.steps or 0) + 1
    -- Once it has landed from where the scene puts it.
    if state.steps > 60 then
        state.lowest = math.min(state.lowest or 99, state.feet - under.height)
        state.highest = math.max(state.highest or -99, state.feet - under.height)
    end
    state.top = math.max(state.top or 0, state.feet)
    state.off = ground.at(100, 0) == nil
end
"#;
    let game = hill_game("walk", scene, script);
    let session = Session::load(&game).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    // Settled on the flat first, then the walk: 20 metres to the top, 20 down.
    call(&mut server, "game.step", json!({"steps": 60}));
    call(&mut server, "script.state", json!({}));
    let reply = call(&mut server, "game.step", json!({"steps": 780}));
    assert!(reply["error"].is_null(), "{reply}");
    let state = call(&mut server, "script.state", json!({}))["result"]["states"]["walk.luau"].clone();
    let asked = call(&mut server, "ground.at", json!({"x": state["x"], "z": state["z"]}))["result"].clone();
    assert_eq!(
        (asked["height"].clone(), asked["normal"][1].clone()),
        (state["height"].clone(), state["ny"].clone()),
        "{state} {asked}"
    );
    assert_eq!(state["off"], true, "{state}");
    assert!(state["x"].as_f64().unwrap() > 15.0, "it walked over the hill: {state}");
    assert!(state["top"].as_f64().unwrap() > 2.3, "and up it: {state}");
    assert_eq!(state["grounded"], true, "{state}");
    // Its feet on the surface all the way: a capsule's foot is round, so a little off it on a slope.
    let (low, high) = (state["lowest"].as_f64().unwrap(), state["highest"].as_f64().unwrap());
    assert!(low > -0.15 && high < 0.15, "its feet kept to the ground: {low} to {high}");
    let _ = std::fs::remove_dir_all(game.parent().unwrap());
}

/// What `frame.at {x: 320, y: 300}` answers of `game` at its first picture, and the draws
/// each pass made.
fn ground_hits(game: &std::path::Path) -> Option<(Value, Value, Vec<Value>)> {
    let session = Session::load(game).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let shot = call(&mut server, "frame.capture", json!({}));
    if shot.get("error").is_some() && no_adapter("frame_at_meets_the_ground", &shot["error"]["data"]["code"])
    {
        return None;
    }
    let at = call(&mut server, "frame.at", json!({"x": 320, "y": 300}))["result"].clone();
    let (hits, drawn) = (at["hits"].clone(), at["drawn"].clone());
    let passes = call(&mut server, "render.passes", json!({}))["result"]["passes"].clone();
    let draws = passes.as_array().unwrap().iter().map(|pass| pass["draw_calls"].clone()).collect();
    Some((hits, drawn, draws))
}

/// `frame.at` on a pixel of the hill meets the ground where its one mesh was met before it
/// was drawn in tiles: the same things, the same points and distances (the answers below
/// were read from the one-mesh builds, ce5c6571 and 35ffeac2): `fixtures/ground` itself, where its
/// collider is met, and the hill alone with no collider, where the drawn ground's box is.
#[test]
fn frame_at_meets_the_ground_where_its_one_mesh_was() {
    let Some((hits, drawn, draws)) = ground_hits(&fixtures().join("../ground/game.toml")) else { return };
    let scene = "[camera]\nTransform = { x = 0, y = 7, z = 34, turn = { x = -10 } }\nCamera = { fov = 60 }\n\n[sky]\nSky = { time = 15.5, turn = -40 }\n\n[field]\nTransform = {}\nGround = { file = \"art/hill.ground.toml\" }\n";
    let hill = hill_game("alone", scene, "function step(dt)\nend\n");
    let (alone, alone_drawn, alone_draws) = ground_hits(&hill).unwrap();
    let _ = std::fs::remove_dir_all(hill.parent().unwrap());
    let before = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    assert_eq!(hits, before(FIXTURE_HITS));
    assert_eq!(alone, before(ALONE_HITS));
    // `drawn` names a thing with a `Mesh` whose triangle is drawn at the pixel; a ground has
    // no `Mesh`, so a ground's pixel names none, as with one mesh (read from 35ffeac2 too).
    assert_eq!((drawn, alone_drawn), (Value::Null, Value::Null));
    // The hill is one tile (64 samples a side): the frame makes as many draws as it made with
    // one mesh (read from the one-mesh build too), of which one is the sky's. The sky is drawn
    // last in the meshes pass, where nothing covers it, and its own pass makes none.
    assert_eq!((Value::from(draws), Value::from(alone_draws)), (json!([0, 4, 0]), json!([0, 2, 0])));
}

const FIXTURE_HITS: &str = r#"[{"added":false,"alpha":255,"box":{"h":662.275,"w":6264.446,"x":-2812.223,"y":158.495},"coverage":255,"distance":13.539,"entity":"e3.0","fills":0.56,"kind":"Collider","layer":0,"material":null,"name":"field","node":false,"part":null,"pass":null,"point":[0.02,0.0,22.41],"projected":true,"tile":null,"turned":null}]"#;
const ALONE_HITS: &str = r#"[{"added":false,"alpha":255,"box":{"h":1011.002,"w":10867.247,"x":-4953.624,"y":220.154},"coverage":255,"distance":20.105,"entity":"e1.0","fills":0.592,"kind":"Mesh","layer":0,"material":null,"name":"field","node":false,"part":null,"pass":null,"point":[-6.478,2.482,15.511],"projected":true,"tile":null,"turned":null}]"#;

/// `fixtures/fields`, the worst case of the ground fixtures, drawn in tiles against the
/// picture of it drawn as one mesh (`tests/one_mesh/fields.png`, its shot at step 60 before
/// tiles, 35ffeac2), lit by its Sky in its layers: the normals a tile keeps in 16 bits and its
/// corners placed on the device move 168 of its 230,400 pixels, each by one level; held at
/// 200, and nowhere by more than one.
#[test]
fn fields_in_tiles_is_within_one_level_of_its_one_mesh() {
    let session = Session::load(&fixtures().join("../fields/game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    call(&mut server, "game.step", json!({"steps": 60}));
    let reply = call(&mut server, "frame.capture", json!({}));
    if reply.get("error").is_some() && no_adapter("fields_in_tiles", &reply["error"]["data"]["code"]) {
        return;
    }
    let (_, _, now) = decode(&unbase64(reply["result"]["png"].as_str().unwrap()));
    let one_mesh =
        std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/one_mesh/fields.png"))
            .unwrap();
    let (_, _, was) = decode(&one_mesh);
    assert_eq!(now.len(), was.len());
    let (mut differ, mut most) = (0, 0);
    for (a, b) in now.as_chunks::<4>().0.iter().zip(was.as_chunks::<4>().0) {
        let by = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
        differ += usize::from(by > 0);
        most = most.max(by);
    }
    eprintln!("fields in tiles: {differ} pixels differ from its one mesh's, by at most {most}");
    assert!(most <= 1 && differ <= 200, "{differ} pixels differ, by up to {most}");
}
