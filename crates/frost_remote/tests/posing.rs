//! A thing outside the picture is posed when the sun's shadow map sees it: in
//! `fixtures/figure` the figure `outside`, beyond the picture's left edge, waves, and only
//! its shadow falls into the picture. The picture differs from the one where it stands at
//! rest, and from the one where it is not drawn at all: its shadow is there, and waving.
//! A pose is the picture's alone: the world's checksum is the same before and after.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

#[test]
fn a_figure_outside_the_picture_whose_shadow_falls_in_it_is_posed() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/game.toml");
    let mut server = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 40}));
    let waving = ask(&mut server, "frame.capture", json!({}));
    if waving["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let sum = ask(&mut server, "world.checksum", json!({}))["result"]["checksum"].clone();
    // Not in the picture itself: nothing of it is drawn at its feet's pixel.
    let at = ask(&mut server, "frame.at", json!({"x": 2, "y": 180}))["result"].clone();
    assert!(!at.to_string().contains("\"outside\""), "{at}");
    let set = |server: &mut Server, component: &str, field: &str, value: Value| {
        let asked = json!({"entity": "outside", "component": component, "field": field, "value": value});
        let answer = ask(server, "world.set", asked);
        assert!(answer.get("error").is_none(), "{answer}");
    };
    set(&mut server, "Pose", "clip", json!(""));
    let rest = ask(&mut server, "frame.capture", json!({}));
    assert_ne!(rest["result"]["png"], waving["result"]["png"], "its shadow waves: it was posed");
    set(&mut server, "Mesh", "file", json!(""));
    let gone = ask(&mut server, "frame.capture", json!({}));
    assert_ne!(gone["result"]["png"], rest["result"]["png"], "its shadow is in the picture");
    set(&mut server, "Mesh", "file", json!("art/figure.gltf"));
    set(&mut server, "Pose", "clip", json!("wave"));
    assert_eq!(ask(&mut server, "frame.capture", json!({}))["result"]["png"], waving["result"]["png"]);
    assert_eq!(
        ask(&mut server, "world.checksum", json!({}))["result"]["checksum"],
        sum,
        "posing wrote nothing"
    );
}

/// A clip of `[poses]` whose length is not the model's is refused in words, both numbers
/// named: every event of it would come at the wrong moment. Whether it goes round is the
/// project's word, which wins over the model's.
#[test]
fn a_pose_clip_said_to_last_another_length_than_the_model_s_is_refused_and_its_loop_is_the_project_s() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure");
    let read = |name: &str| std::fs::read(figure.join(name)).unwrap();
    let game = |project: String| {
        let files = vec![
            ("game.toml".to_owned(), project.into_bytes()),
            ("scene.toml".to_owned(), read("scene.toml")),
            ("walker.luau".to_owned(), read("walker.luau")),
            ("art/figure.gltf".to_owned(), read("art/figure.gltf")),
            ("art/floor.gltf".to_owned(), read("art/floor.gltf")),
        ];
        Session::from_files(Path::new("game.toml"), files)
    };
    let project = String::from_utf8(read("game.toml")).unwrap();
    assert!(game(project.clone()).is_ok(), "as written, the figure's clips agree");
    let longer = project.replace("walk = { seconds = 1.0,", "walk = { seconds = 1.2,");
    let said = game(longer).err().expect("refused").to_string();
    assert!(
        said.starts_with("E0486: game.toml: `[poses] walk` says the clip lasts 1.2 seconds, and art/figure.gltf's clip walk lasts 1 second: write `seconds = 1`"),
        "{said}"
    );
    // Whether it goes round is the project's to say, over the model's: not refused.
    let held = project.replace("walk = { seconds = 1.0,", "walk = { seconds = 1.0, loop = false,");
    assert!(game(held).is_ok(), "a walk the project says holds its end");
}

/// `frame.capture {pose}` draws one thing at a moment of a clip for that picture alone, as
/// an editor scrubbing a clip on a thing in the game asks: the picture differs, nothing of
/// the world, its checksum or what the recording replays moves, and the next picture
/// without it is as before. A clip the thing's model has not is refused, naming its clips.
#[test]
fn a_pose_asked_for_one_picture_draws_it_and_writes_nothing() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/game.toml");
    let mut server = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Read);
    ask(&mut server, "game.step", json!({"steps": 40}));
    let first = ask(&mut server, "frame.capture", json!({}));
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let sum = ask(&mut server, "world.checksum", json!({}))["result"]["checksum"].clone();
    let posed =
        ask(&mut server, "frame.capture", json!({"pose": {"entity": "idle", "clip": "wave", "time": 0.4}}));
    assert!(posed.get("error").is_none(), "{posed}");
    assert_ne!(posed["result"]["png"], first["result"]["png"], "the idle figure waves in this picture");
    assert_eq!(ask(&mut server, "world.checksum", json!({}))["result"]["checksum"], sum, "nothing written");
    let clip = ask(&mut server, "world.get", json!({"entity": "idle", "component": "Pose"}));
    assert!(clip.to_string().contains("\"idle\""), "its Pose is as it was: {clip}");
    assert_eq!(ask(&mut server, "frame.capture", json!({}))["result"]["png"], first["result"]["png"]);
    for command in ["frame.at", "frame.in"] {
        let mut asked =
            json!({"x": 10, "y": 10, "w": 4, "h": 4, "pose": {"entity": "idle", "clip": "run", "time": 0.1}});
        if command == "frame.at" {
            asked.as_object_mut().unwrap().retain(|key, _| key != "w" && key != "h");
        }
        let answer = ask(&mut server, command, asked);
        assert!(answer.get("error").is_none(), "{command}: {answer}");
    }
    let refused = ask(&mut server, "frame.capture", json!({"pose": {"entity": "idle", "clip": "dance"}}));
    let said = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(
        said.contains("\"dance\"") && said.contains("idle, walk, run, sit, type, carry, wave"),
        "{refused}"
    );
    assert_eq!(ask(&mut server, "world.checksum", json!({}))["result"]["checksum"], sum);
}

/// `assets.cooked` says a model's clips and bones, from the rig the cook keeps in it: what an
/// inspector's menu of a `Pose`'s clips is filled from without drawing a picture.
#[test]
fn assets_cooked_says_a_model_s_clips_and_bones() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/game.toml");
    let mut server = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Read);
    let cooked = ask(&mut server, "assets.cooked", json!({"path": "art/figure.gltf"}))["result"].clone();
    let clips: Vec<(String, f64, bool)> = cooked["clips"]
        .as_array()
        .unwrap_or_else(|| panic!("{cooked}"))
        .iter()
        .map(|clip| {
            (
                clip["name"].as_str().unwrap().to_owned(),
                clip["seconds"].as_f64().unwrap(),
                clip["loops"].as_bool().unwrap(),
            )
        })
        .collect();
    let names: Vec<&str> = clips.iter().map(|(name, _, _)| name.as_str()).collect();
    assert_eq!(names, ["idle", "walk", "run", "sit", "type", "carry", "wave"]);
    assert_eq!(clips[3], ("sit".to_owned(), 0.8f32 as f64, false));
    let bones = cooked["bones"].as_array().unwrap();
    assert_eq!(bones.len(), 11);
    assert_eq!(bones[0], json!({"name": "hips", "parent": null}));
    assert_eq!(bones[4], json!({"name": "elbow_l", "parent": "shoulder_l"}));
    let floor = ask(&mut server, "assets.cooked", json!({"path": "art/floor.gltf"}))["result"].clone();
    assert_eq!(
        (floor["clips"].clone(), floor["bones"].clone()),
        (json!([]), json!([])),
        "a model with no rig"
    );
    let script = ask(&mut server, "assets.cooked", json!({"path": "walker.luau"}))["result"].clone();
    assert!(script["clips"].is_null() && script["bones"].is_null(), "not a model: {script}");
}

/// `game.info` says the project's `[poses]`, as it says its `[tuning]`: what each model clip
/// sends as it plays, so an editor draws the events on a clip's timeline and parses no TOML.
#[test]
fn game_info_says_the_project_s_poses() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/game.toml");
    let mut server = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Read);
    let info = ask(&mut server, "game.info", json!({}))["result"].clone();
    let poses = info["poses"].as_array().unwrap_or_else(|| panic!("{info}"));
    let clips: Vec<&str> = poses.iter().map(|pose| pose["clip"].as_str().unwrap()).collect();
    assert_eq!(clips, ["run", "type", "walk"], "in name order");
    assert_eq!(
        poses[2],
        json!({"clip": "walk", "seconds": 1.0, "loops": true, "events": [{"at": 0.25, "name": "step"}, {"at": 0.75, "name": "step"}]})
    );
    let arm = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/game.toml");
    let mut server = Server::new(Session::load(&arm).unwrap(), Dialect::Protocol, Trust::Read);
    assert_eq!(ask(&mut server, "game.info", json!({}))["result"]["poses"], json!([]), "a project with none");
}

/// `frame.capture {overlay: "skeleton"}` draws each posed thing's bones over the picture, a
/// yellow line from each bone to the bone above it and a white square at each joint, as the
/// pose drawn has them: a pose asked for the picture moves them too. Nothing is written,
/// and a game with no rigged model refuses it.
#[test]
fn the_skeleton_overlay_draws_the_bones_of_the_pose_drawn() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/game.toml");
    let mut server = Server::new(Session::load(&figure).unwrap(), Dialect::Protocol, Trust::Read);
    ask(&mut server, "game.step", json!({"steps": 40}));
    let plain = ask(&mut server, "frame.capture", json!({}));
    if plain["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let sum = ask(&mut server, "world.checksum", json!({}))["result"]["checksum"].clone();
    let pixels =
        |answer: &Value| common::decode(&common::unbase64(answer["result"]["png"].as_str().unwrap())).2;
    let boned = ask(&mut server, "frame.capture", json!({"overlay": "skeleton"}));
    assert!(boned.get("error").is_none(), "{boned}");
    let (was, now) = (pixels(&plain), pixels(&boned));
    let changed: Vec<&[u8]> =
        was.chunks(4).zip(now.chunks(4)).filter(|(a, b)| a != b).map(|(_, b)| b).collect();
    assert!(changed.len() > 200, "bones drawn: {} pixels", changed.len());
    assert!(
        changed.iter().all(|p| p[..3] == [0xff, 0xec, 0x27] || p[..3] == [0xff, 0xff, 0xff]),
        "only bone yellow and joint white change"
    );
    let waving = ask(
        &mut server,
        "frame.capture",
        json!({"overlay": "skeleton", "pose": {"entity": "idle", "clip": "wave", "time": 0.4}}),
    );
    assert_ne!(pixels(&waving), now, "the bones of the pose asked");
    let eyed = ask(
        &mut server,
        "frame.capture",
        json!({"overlay": "skeleton", "eye": {"at": [0, 3, 12], "turn": [0, 0, 0, 1]}, "width": 64, "height": 48}),
    );
    assert!(eyed.get("error").is_none(), "{eyed}");
    assert_eq!(ask(&mut server, "frame.capture", json!({}))["result"]["png"], plain["result"]["png"]);
    assert_eq!(ask(&mut server, "world.checksum", json!({}))["result"]["checksum"], sum, "nothing written");

    let pong = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    let mut flat = Server::new(Session::load(&pong).unwrap(), Dialect::Protocol, Trust::Read);
    let refused = ask(&mut flat, "frame.capture", json!({"overlay": "skeleton"}));
    let said = refused["error"]["message"].as_str().unwrap_or_default();
    assert!(said.contains("no rigged model"), "{refused}");
}

/// A packed skinned model that is never posed is drawn as it is posed at its rest: in
/// `fixtures/packed/unposed.toml` the packed figure stands twice, once with no `Pose` and
/// once with a `Pose` of no clip, each throwing its sun's shadow on itself. Swapped, the
/// picture is the same within the lit bound (one level, on at most 0.01% of its pixels),
/// and what is drawn at a pixel of one is the other after the swap.
#[test]
fn a_packed_skinned_model_never_posed_is_drawn_as_it_is_posed_at_rest() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/packed/unposed.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Write);
    ask(&mut server, "game.step", json!({"steps": 1}));
    let before = ask(&mut server, "frame.capture", json!({}));
    if before["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let drawn_at = |server: &mut Server| {
        let at = ask(server, "frame.at", json!({"x": 300, "y": 110}))["result"]["drawn"].clone();
        at["name"].as_str().unwrap_or_else(|| panic!("nothing named drawn there: {at}")).to_owned()
    };
    assert_eq!(drawn_at(&mut server), "rest");
    for (entity, x) in [("unposed", 0.7), ("rest", -0.7)] {
        let asked = json!({"entity": entity, "component": "Transform", "field": "x", "value": x});
        let answer = ask(&mut server, "world.set", asked);
        assert!(answer.get("error").is_none(), "{answer}");
    }
    let after = ask(&mut server, "frame.capture", json!({}));
    assert_eq!(drawn_at(&mut server), "unposed");
    let pixels =
        |answer: &Value| common::decode(&common::unbase64(answer["result"]["png"].as_str().unwrap())).2;
    let (was, now) = (pixels(&before), pixels(&after));
    let off: Vec<u8> = was.iter().zip(&now).map(|(a, b)| a.abs_diff(*b)).collect();
    let most = off.iter().copied().max().unwrap_or(0);
    let pixels_off = off.chunks(4).filter(|pixel| pixel.iter().any(|c| *c > 0)).count();
    let allowed = (was.len() / 4) / 10_000;
    assert!(
        most <= 1 && pixels_off <= allowed,
        "swapped, {pixels_off} pixels differ (at most {allowed} may), by up to {most} levels"
    );
}
