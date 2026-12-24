//! Pictures the engine reads itself and does not only sample (a coat's `comb`, a sky's light),
//! named by a script, where no load foresees that their pixels are read: of 256 pixels across
//! and more they are in the device's blocks, and are read as if they were not.

mod common;

use std::path::Path;

use common::{decode, fixtures, no_adapter, send};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// How the game has the picture: made into blocks as it loads, in them already as an export
/// ships it, or as its pixels, named in `plain`.
#[derive(Clone, Copy, PartialEq)]
enum As {
    Blocks,
    Shipped,
    Pixels,
}

const COMB: &str = "art/ball.comb.png";

/// `fixtures/fur/combed.toml`, its picture `name` being `side` pixels across, eight of them
/// alike each way. Any other picture than the comb is given to the sky in its first step.
fn game(name: &str, side: u32, held: As, of: impl Fn(f32, f32) -> [u8; 4]) -> Session {
    let folder = fixtures().join("../fur");
    let read = |name: &str| (name.to_owned(), std::fs::read(folder.join(name)).unwrap());
    let project = std::fs::read_to_string(folder.join("combed.toml")).unwrap();
    let (project, _) = project.split_once("\n[window]").unwrap();
    let mut project = project.replace(COMB, name);
    if held == As::Pixels {
        project += &format!("\n[pictures]\nplain = [\"{name}\"]\n");
    }
    let mut files = vec![("combed.toml".to_owned(), project.into_bytes())];
    files.extend(["combed.scene.toml", "comb.luau", "art/ball.gltf", "art/sky.png"].map(read));
    if name != COMB {
        let script =
            format!("function step()\n    set(find(\"sky\"), \"Sky\", \"picture\", \"{name}\")\nend\n");
        files.iter_mut().find(|(name, _)| name == "comb.luau").unwrap().1 = script.into_bytes();
    }
    let mut rgba = Vec::new();
    for at in 0..side * side {
        let [x, y] = [at % side, at / side].map(|n| (n / 8 * 8 + 4) as f32 / side as f32);
        rgba.extend(of(x, y));
    }
    let mut file = Vec::new();
    if held == As::Shipped {
        use frost_assets::blocks::{make, Faithful, Made};
        let Made::Blocks(made) = make(side, side, &rgba, Faithful::Linear).unwrap() else {
            panic!("blocks do not hold {name} of {side}");
        };
        file = made;
    } else {
        let mut encoder = png::Encoder::new(&mut file, side, side);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
    }
    files.push((name.to_owned(), file));
    let session = Session::from_files(Path::new("combed.toml"), files).unwrap();
    let picture = session.pictures().iter().find(|picture| picture.name == name).unwrap();
    assert_eq!(picture.in_blocks(), held != As::Pixels, "{name} of {side}");
    session
}

/// Hair round the ball and a little down; none on the front half of it.
fn comb(x: f32, _: f32) -> [u8; 4] {
    if (0.25..0.75).contains(&x) {
        [128, 128, 0, 0]
    } else {
        [228, 68, 200, 255]
    }
}

fn ask(session: Session, method: &str, params: Value) -> Value {
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(&mut server, &request.to_string());
    assert!(reply.get("error").is_none(), "{reply}");
    reply["result"].clone()
}

#[test]
fn hair_grows_as_a_comb_a_script_names_has_it_whatever_its_size() {
    for side in [256, 2048] {
        let [blocks, shipped, pixels] = [As::Blocks, As::Shipped, As::Pixels].map(|held| {
            let session = game(COMB, side, held, comb);
            let (w, h) = session.frame_size();
            ask(session, "frame.in", json!({"x": 0, "y": 0, "w": w, "h": h, "hairs": true}))["hits"].take()
        });
        let grown = blocks.as_array().unwrap();
        assert!(grown.len() > 1000, "{side}: {} hairs", grown.len());
        // The first ball, whose front the comb leaves bare.
        let bald = grown.iter().filter(|hair| {
            let root = [0, 1, 2].map(|k| hair["line"][0][k].as_f64().unwrap());
            root[0] < -0.15 && root[2] > 0.001
        });
        assert_eq!(bald.count(), 0, "{side}: of {} hairs", grown.len());
        assert!(blocks == pixels, "{side}: another coat than by the comb's pixels");
        assert!(shipped == pixels, "{side}: another coat in an export");
    }
}

#[test]
fn a_coat_drawn_is_the_one_its_comb_s_pixels_grow() {
    let test = "a_coat_drawn_is_the_one_its_comb_s_pixels_grow";
    let [blocks, pixels] = [As::Blocks, As::Pixels].map(|held| match game(COMB, 256, held, comb).capture() {
        Ok(frame) => Some(decode(&frame.png)),
        Err(error) if no_adapter(test, &json!(error.code())) => None,
        Err(error) => panic!("{error}"),
    });
    assert!(blocks == pixels, "the picture is another");
}

#[test]
fn a_sky_a_script_names_lights_the_world_whatever_its_size() {
    // Red above and dark below, where the scene's own is grey.
    let red = |_: f32, y: f32| if y < 0.5 { [220, 30, 20, 255] } else { [20, 20, 20, 255] };
    let [blocks, pixels] = [As::Blocks, As::Pixels].map(|held| {
        let mut session = game("art/red.png", 256, held, red);
        session.step().unwrap();
        let (w, h) = session.frame_size();
        ask(session, "frame.at", json!({"x": w / 2, "y": h - 2}))["drawn"]["light"].take()
    });
    assert!(!pixels.is_null(), "the light was not said");
    assert!(blocks == pixels, "{blocks:#}\nis not as by its pixels\n{pixels:#}");
}

#[test]
fn a_summary_says_how_many_tufts_each_furred_thing_draws_with_no_graphics_card() {
    let mut session = game(COMB, 256, As::Pixels, comb);
    frost_profile::end_frame();
    session.step().unwrap();
    frost_profile::end_frame();
    let last = frost_profile::frame_number() - 1;
    let said = frost_remote::profiling::summary(&mut session, last, last);
    let things = said["fur"]["things"].as_array().unwrap();
    let tufts: Vec<u64> = things.iter().map(|thing| thing["tufts"].as_u64().unwrap()).collect();
    assert!(tufts.len() == 3 && tufts.is_sorted_by(|a, b| a >= b) && tufts[2] > 100, "{}", said["fur"]);
    assert_eq!(said["fur"]["tufts"].as_u64(), Some(tufts.iter().sum()));
    assert!(said["text"].as_str().unwrap().contains("on 3 things; the most: "), "{}", said["text"]);
    // As many as the hairs found one by one, and those turned away or too faint to draw.
    let (w, h) = session.frame_size();
    let all = json!({"x": 0, "y": 0, "w": w, "h": h, "hairs": true});
    let hairs = ask(session, "frame.in", all)["hits"].as_array().unwrap().len() as u64;
    let sum: u64 = tufts.iter().sum();
    assert!(hairs <= sum && hairs * 4 > sum, "{hairs} hairs of {sum} tufts");
}
