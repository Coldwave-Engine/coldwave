//! The frame graph over the protocol: how a frame is drawn, which pass drew a pixel, and
//! any target between passes as a picture. Ballast's title through a bloom
//! (`fixtures/ballast/glow.toml`), and a game with no `[render]`.

mod common;

use common::{fixtures, no_adapter, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn served(project: &str) -> Server {
    let session = Session::load(&fixtures().join(project)).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Write)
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

fn names(list: &Value) -> Vec<&str> {
    list.as_array().unwrap().iter().map(|pass| pass["name"].as_str().unwrap()).collect()
}

#[test]
fn render_passes_says_how_the_frame_is_drawn_and_which_targets_share_a_texture() {
    let mut glow = served("../ballast/glow.toml");
    let graph = ask(&mut glow, "render.passes", json!({}));
    assert_eq!(graph["declared"], true);
    assert_eq!(names(&graph["passes"]), ["world", "bright", "soften", "widen", "bloom"]);
    assert_eq!(graph["culled"], json!([]));
    let bloom = &graph["passes"][4];
    assert_eq!(
        (&bloom["effect"], &bloom["into"], &bloom["read"]),
        (&json!("add"), &json!("frame"), &json!(["scene", "wide"]))
    );
    assert_eq!((&bloom["bars"], &graph["passes"][0]["clears"]), (&json!(true), &json!(true)));
    let target =
        |name: &str| graph["targets"].as_array().unwrap().iter().find(|t| t["name"] == name).unwrap().clone();
    assert_eq!(target("glow")["shares"], json!(["wide"]), "never alive at once, so one texture");
    assert_eq!(
        (target("glow")["size"].clone(), target("scene")["size"].clone()),
        (json!("frame/4"), json!("frame"))
    );
    assert_eq!(graph["textures"], 3);
    assert_eq!(
        graph["pipelines"].as_array().unwrap().len(),
        6,
        "the quads, bright, blur, add, the shapes and the quads' twin that mixes shelves"
    );
    let view = ask(&mut glow, "frame.view", json!({}));
    assert_eq!(view["passes"], json!(["world", "bright", "soften", "widen", "bloom"]));

    let mut plain = served("game.toml");
    let graph = ask(&mut plain, "render.passes", json!({}));
    assert_eq!((graph["declared"].clone(), names(&graph["passes"])), (json!(false), vec!["layers"]));
    assert_eq!((graph["passes"][0]["from"].clone(), graph["targets"].clone()), (Value::Null, json!([])));
}

#[test]
fn a_pixel_names_the_pass_that_drew_it_and_the_passes_it_came_through() {
    let mut glow = served("../ballast/glow.toml");
    ask(&mut glow, "blame.on", json!({}));
    ask(&mut glow, "game.step", json!({"steps": 30}));
    // A pixel of the title's first letter.
    let at = ask(&mut glow, "frame.at", json!({"x": 230, "y": 180}));
    let front = &at["hits"][0];
    assert_eq!((&front["pass"], &front["material"]), (&json!("world"), &json!("sprite")), "{at}");
    let why = ask(&mut glow, "blame.pixel", json!({"x": 230, "y": 180}));
    let passes = &why["passes"];
    assert_eq!(names(passes), ["bloom", "widen", "soften", "bright", "world"], "the last first");
    assert_eq!(
        (&passes[0]["x"], &passes[1]["x"], &passes[1]["into"]),
        (&json!(230), &json!(57), &json!("wide"))
    );
    assert_eq!(why["hits"][0]["pass"], "world");
}

#[test]
fn a_target_between_passes_is_captured_as_the_frame_left_it() {
    let mut glow = served("../ballast/glow.toml");
    ask(&mut glow, "game.step", json!({"steps": 30}));
    let reply = call(&mut glow, "frame.capture", json!({"target": "glow"}));
    if reply["error"]["data"]["code"] == "E0201" || reply["error"].to_string().contains("E0201") {
        eprintln!("SKIPPED: no graphics adapter");
        return;
    }
    let glow_picture = &reply["result"];
    assert_eq!(
        (&glow_picture["width"], &glow_picture["height"]),
        (&json!(240), &json!(135)),
        "a quarter of the frame"
    );
    assert!(!unbase64(glow_picture["png"].as_str().unwrap()).is_empty());
    let unknown = call(&mut glow, "frame.capture", json!({"target": "nowhere"}));
    assert!(unknown["error"].to_string().contains("no target `nowhere`"), "{unknown}");
    let both = call(&mut glow, "frame.capture", json!({"target": "glow", "overlay": "physics"}));
    assert!(both["error"].to_string().contains("give one or the other"), "{both}");
}

/// Each pass says the draws it made in the last picture drawn, and nothing before one.
#[test]
fn a_pass_says_the_draws_it_made_in_the_last_picture_drawn() {
    let mut glow = served("../ballast/glow.toml");
    ask(&mut glow, "game.step", json!({"steps": 30}));
    let made = |graph: &Value| -> Vec<Value> {
        graph["passes"].as_array().unwrap().iter().map(|pass| pass["draw_calls"].clone()).collect()
    };
    let before = ask(&mut glow, "render.passes", json!({}));
    assert_eq!(made(&before), vec![Value::Null; 5], "no picture was drawn yet");
    let shot = call(&mut glow, "frame.capture", json!({}));
    if !shot["error"].is_null() && no_adapter("a_pass_says_the_draws", &shot["error"]["data"]["code"]) {
        return;
    }
    let after = ask(&mut glow, "render.passes", json!({}));
    let made = made(&after);
    // The world's quads in at least one draw, and each effect its one triangle; the last
    // pass draws the bars beside the frame too, when there are any.
    assert!(made[0].as_u64().unwrap() >= 1, "{made:?}");
    assert_eq!(made[1..4], [json!(1), json!(1), json!(1)], "{made:?}");
    assert!(made[4].as_u64().unwrap() >= 1, "{made:?}");
    // Asking is not drawing: the same again, and every other key as it was.
    assert_eq!(ask(&mut glow, "render.passes", json!({})), after);
    let mut plain = after.clone();
    for pass in plain["passes"].as_array_mut().unwrap() {
        pass["draw_calls"] = Value::Null;
        pass["cpu_ms"] = Value::Null;
    }
    assert_eq!(plain, before);
}

/// Each pass says the milliseconds the engine took on the CPU to record it in the last
/// picture drawn: a measurement, which moves nothing of the game.
#[test]
fn a_pass_says_its_time_in_the_last_picture_drawn() {
    let mut glow = served("../ballast/glow.toml");
    ask(&mut glow, "game.step", json!({"steps": 30}));
    let took = |graph: &Value| -> Vec<Value> {
        graph["passes"].as_array().unwrap().iter().map(|pass| pass["cpu_ms"].clone()).collect()
    };
    let before = ask(&mut glow, "render.passes", json!({}));
    assert_eq!(took(&before), vec![Value::Null; 5], "no picture was drawn yet");
    let checksum = ask(&mut glow, "world.checksum", json!({}))["checksum"].clone();
    let shot = call(&mut glow, "frame.capture", json!({}));
    if !shot["error"].is_null() && no_adapter("a_pass_says_its_time", &shot["error"]["data"]["code"]) {
        return;
    }
    let after = ask(&mut glow, "render.passes", json!({}));
    for ms in took(&after) {
        assert!(ms.as_f64().is_some_and(|ms| (0.0..1000.0).contains(&ms)), "{after}");
    }
    assert_eq!(ask(&mut glow, "world.checksum", json!({}))["checksum"], checksum);
}

/// A 3D game whose scene gives a thing a `Sky` draws it with no `[render]`, behind the meshes
/// in their pass: one draw, its own pipeline. `world.set` moves its time like any value, and the picture
/// changes with it; the checksum covers it; a 3D game with no Sky draws as it did.
#[test]
fn a_sky_is_a_pass_of_its_own_and_world_set_moves_its_time() {
    let mut sky = served("../sky/game.toml");
    let graph = ask(&mut sky, "render.passes", json!({}));
    assert_eq!(
        (graph["declared"].clone(), names(&graph["passes"])),
        (json!(false), vec!["sky", "meshes", "layers"])
    );
    assert_eq!(graph["passes"][0]["draws"], "sky");
    assert_eq!(
        (&graph["passes"][0]["within"], &graph["passes"][1]["clears"]),
        (&json!("meshes"), &json!(true))
    );
    assert!(graph["pipelines"].as_array().unwrap().contains(&json!({"draws": "sky", "format": "rgba8"})));
    let room = ask(&mut served("../room/game.toml"), "render.passes", json!({}));
    assert_eq!(names(&room["passes"]), ["world", "ui"], "a graph of its own is as it was");
    let wheels = ask(&mut served("../wheels/game.toml"), "render.passes", json!({}));
    assert_eq!(names(&wheels["passes"]), ["meshes", "layers"], "no Sky, no sky pass");

    let noon = json!({"entity": "sky", "component": "Sky", "field": "time", "value": 12.0});
    let before = ask(&mut sky, "world.checksum", json!({}))["checksum"].clone();
    let shot = call(&mut sky, "frame.capture", json!({}));
    if !shot["error"].is_null() && no_adapter("a_sky_is_a_pass_of_its_own", &shot["error"]["data"]["code"]) {
        return;
    }
    ask(&mut sky, "world.set", noon);
    assert_eq!(ask(&mut sky, "world.get", json!({"entity": "sky"}))["components"]["Sky"]["time"], 12.0);
    assert_ne!(ask(&mut sky, "world.checksum", json!({}))["checksum"], before, "the time is in the checksum");
    let later = ask(&mut sky, "frame.capture", json!({}));
    assert_ne!(shot["result"]["png"], later["png"], "five in the morning and noon are two pictures");
    let drawn = ask(&mut sky, "render.passes", json!({}));
    let calls = [&drawn["passes"][0]["draw_calls"], &drawn["passes"][1]["draw_calls"]];
    assert_eq!(calls, [0, 8], "the sky is one triangle more in the pass it is within");
}

/// `ssr` traces in the picture `taa` keeps. A frame that shows a second pass of meshes alone
/// leaves `taa` out with the first, and that pass is drawn with no reflections to trace.
#[test]
fn a_pass_of_meshes_is_drawn_with_ssr_when_the_frame_leaves_taa_out() {
    let project = "space = \"3d\"\nscene = \"s.toml\"\n[window]\nsize = [64, 64]\n[render]\ntaa = {}\nssr = {}\ntargets = { light = { format = \"rgba16f\" }, depth = { format = \"depth\" }, half = { format = \"rgba16f\" }, half_depth = { format = \"depth\" } }\npasses = [\n    { name = \"scene\", draw = \"meshes\", into = \"light\", depth = \"depth\" },\n    { name = \"part\", draw = \"meshes\", into = \"half\", depth = \"half_depth\" },\n    { name = \"show\", effect = \"aces\", read = [\"half\"] },\n]\n";
    let scene = "[camera]\nTransform = { z = 4 }\nCamera = {}\n[box]\nTransform = {}\nMesh = { file = \"box\" }\nEmission = { color = 0xffffff, strength = 1 }\n";
    let files = [("game.toml", project), ("s.toml", scene)]
        .map(|(name, text)| (name.to_owned(), text.as_bytes().to_vec()));
    let session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let graph = ask(&mut server, "render.passes", json!({}));
    assert_eq!(names(&graph["passes"]), ["part", "show"]);
    let shot = call(&mut server, "frame.capture", json!({}));
    let code = &shot["error"]["data"]["code"];
    if no_adapter("a_pass_of_meshes_is_drawn_with_ssr_when_the_frame_leaves_taa_out", code) {
        return;
    }
    let shot = &shot["result"];
    let (width, _, pixels) = common::decode(&unbase64(shot["png"].as_str().unwrap()));
    assert!(pixels[((32 * width + 32) * 4) as usize] > 128, "the box is drawn");
}
