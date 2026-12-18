//! `assets.picture`: one model drawn alone, apart from the served game, at a moment of one
//! of its clips, with its skeleton. The fixture is `fixtures/arm` (a skinned arm and a hand
//! under its elbow, two clips), and its picture at the middle of "wave" is kept beside the
//! game, `pictures/wave.png` (shots/ holds the game's own shots only), compared as `frost check --shots` compares (a channel
//! off by one allowed). `FROST_WRITE_PICTURES=1` writes it again, for a maintainer who looked.

mod common;

use std::path::{Path, PathBuf};
use std::time::Instant;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

fn served(game: &str) -> Server {
    Server::new(Session::load(&fixtures().join(game)).unwrap(), Dialect::Protocol, Trust::Read)
}

/// Whether this machine draws: the first picture tells.
fn draws(answer: &Value) -> bool {
    let said = answer["error"]["message"].as_str().unwrap_or_default();
    if said.starts_with("E0201") {
        println!("SKIPPED the pictures: this machine has no graphics adapter");
        return false;
    }
    true
}

/// Decodes a PNG to its size and pixels.
fn pixels(png: &[u8]) -> (u32, u32, Vec<u8>) {
    frost_assets::image::decode(png).unwrap()
}

#[test]
fn a_model_is_drawn_alone_at_a_moment_of_its_clip_and_the_game_is_untouched() {
    let mut server = served("arm/game.toml");
    ask(&mut server, "game.step", json!({"steps": 1}));
    let before = (
        ask(&mut server, "game.info", json!({}))["result"].clone(),
        ask(&mut server, "world.checksum", json!({}))["result"].clone(),
    );
    let asked = json!({"path": "art/arm.gltf", "width": 320, "height": 360, "yaw": 20, "pitch": 10, "clip": "wave", "time": 0.5, "skeleton": true});
    let answer = ask(&mut server, "assets.picture", asked.clone());
    if !draws(&answer) {
        return;
    }
    let result = &answer["result"];
    assert_eq!((result["width"].as_u64(), result["height"].as_u64()), (Some(320), Some(360)), "{answer}");
    assert_eq!(
        result["clips"],
        json!([{"name": "wave", "seconds": 1.0, "loops": true}, {"name": "lift", "seconds": 0.5, "loops": false}])
    );
    let bones = result["bones"].as_array().unwrap();
    let names: Vec<(&str, Value)> =
        bones.iter().map(|bone| (bone["name"].as_str().unwrap(), bone["parent"].clone())).collect();
    assert_eq!(names, [("shoulder", Value::Null), ("elbow", json!("shoulder"))]);
    assert_eq!(result["bounds"]["min"][1], 0.0, "{}", result["bounds"]);
    assert!(
        (result["bounds"]["max"][1].as_f64().unwrap() - 2.3).abs() < 1e-5,
        "the hand's top, at rest: {}",
        result["bounds"]
    );
    assert!(result["view"]["view_projection"].as_array().unwrap().len() == 16);

    // The kept picture.
    let png = common::unbase64(result["png"].as_str().unwrap());
    let kept = fixtures().join("arm/pictures/wave.png");
    if std::env::var_os("FROST_WRITE_PICTURES").is_some() {
        std::fs::write(&kept, &png).unwrap();
    }
    let (got, want) = (pixels(&png), pixels(&std::fs::read(&kept).unwrap()));
    assert_eq!((got.0, got.1), (want.0, want.1));
    let off = got.2.iter().zip(&want.2).filter(|(a, b)| a.abs_diff(**b) > 1).count();
    assert_eq!(off, 0, "{off} channels differ from {} by more than one", kept.display());

    // At the end of "lift" the shoulder is turned 45 degrees: the elbow is off to the side,
    // and the forearm and hand went with it, so the picture is another.
    let lift = ask(
        &mut server,
        "assets.picture",
        json!({"path": "art/arm.gltf", "width": 320, "height": 360, "yaw": 20, "pitch": 10, "clip": "lift", "time": 9}),
    );
    let elbow = &lift["result"]["bones"][1]["at"];
    let half = std::f64::consts::FRAC_1_SQRT_2;
    assert!(
        (elbow[0].as_f64().unwrap() - half).abs() < 1e-4 && (elbow[1].as_f64().unwrap() - half).abs() < 1e-4,
        "{elbow}"
    );
    assert_ne!(lift["result"]["png"], result["png"]);
    // The same ask twice is the same picture.
    assert_eq!(ask(&mut server, "assets.picture", asked)["result"]["png"], result["png"]);

    let after = (
        ask(&mut server, "game.info", json!({}))["result"].clone(),
        ask(&mut server, "world.checksum", json!({}))["result"].clone(),
    );
    assert_eq!(before, after, "the game's step, its info and its world are as they were");
}

#[test]
fn what_cannot_be_drawn_is_refused_in_words_and_a_picture_is_itself() {
    let mut server = served("arm/game.toml");
    let base = json!({"path": "art/arm.gltf", "width": 64, "height": 64, "yaw": 0, "pitch": 0});
    let with = |extra: Value| {
        let mut asked = base.clone();
        asked.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        asked
    };
    let said = |answer: Value| answer["error"]["message"].as_str().unwrap_or_default().to_owned();
    let first = ask(&mut server, "assets.picture", with(json!({"clip": "jump"})));
    if !draws(&first) {
        return;
    }
    assert!(said(first.clone()).contains("has no clip \"jump\": it has wave, lift"), "{first}");
    assert!(said(ask(&mut server, "assets.picture", with(json!({"time": 1})))).contains("no \"clip\""));
    assert!(said(ask(&mut server, "assets.picture", with(json!({"path": "game.toml"}))))
        .contains("is not a model"));
    assert!(said(ask(&mut server, "assets.picture", with(json!({"path": "../x.glb"})))).contains("\"path\""));
    assert!(said(ask(&mut server, "assets.picture", with(json!({"width": 0})))).contains("\"width\""));
    assert!(
        said(ask(&mut server, "assets.picture", with(json!({"path": "art/none.glb"})))).contains("no file")
    );

    // A picture, as itself: fitted inside the size asked.
    let mut sprites = served("sprites/game.toml");
    let picture = ask(
        &mut sprites,
        "assets.picture",
        json!({"path": "walker.png", "width": 4096, "height": 4096, "yaw": 0, "pitch": 0}),
    );
    let result = &picture["result"];
    let (width, height, _) = pixels(&common::unbase64(result["png"].as_str().unwrap_or_default()));
    assert_eq!(
        (result["width"].as_u64(), result["height"].as_u64()),
        (Some(u64::from(width)), Some(u64::from(height))),
        "{picture}"
    );
    assert!(result["view"].is_null() && result["clips"] == json!([]));
}

/// The budget: a second ask of a model under 30 ms at 852 by 628, best of at most
/// twenty warm pictures, stopping on the first passing sample. The
/// engine's fixtures have no car model (fixtures/wheels draws its car as a Rect), so it is
/// measured on the room, the largest model they have, and on the arm.
#[test]
#[ignore]
fn a_second_picture_is_within_its_budget() {
    for (game, path) in [("room/game.toml", "art/room.gltf"), ("arm/game.toml", "art/arm.gltf")] {
        let mut server = served(game);
        let asked = json!({"path": path, "width": 852, "height": 628, "yaw": 30, "pitch": 20});
        let started = Instant::now();
        if !draws(&ask(&mut server, "assets.picture", asked.clone())) {
            return;
        }
        let first = started.elapsed();
        let mut best = f64::INFINITY;
        for turn in 0..20 {
            let mut asked = asked.clone();
            asked["yaw"] = json!(30 + turn);
            let started = Instant::now();
            let answer = ask(&mut server, "assets.picture", asked);
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            assert!(answer["result"]["png"].is_string(), "{answer}");
            best = best.min(ms);
            if best < 30.0 {
                break;
            }
        }
        println!("{path}: first {:.1} ms, best of at most 20: {best:.1} ms", first.as_secs_f64() * 1000.0);
        assert!(best < 30.0, "{path}: {best} ms");
    }
}
