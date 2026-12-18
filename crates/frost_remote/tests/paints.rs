//! What a model's materials are, told to the editor, and a thing's own say over them.
//! `assets.cooked` keeps `material` (each part's material's name, as an editor of r198 and
//! older reads it) and adds `paint` beside it: what the material is. `Mesh.roughness`,
//! `Mesh.metallic` and `Mesh.blend` set one thing's look over its model's, like any value:
//! written by `world.set`, kept by blame, in the checksum once set, and a game that sets
//! none plays to the checksum it did.

mod common;

use std::path::Path;

use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn materials() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/materials/game.toml")).unwrap()
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    common::send(server, &line)
}

fn paint(server: &mut Server, model: &str) -> Value {
    let answer = call(server, "assets.cooked", json!({"path": model}));
    answer["result"]["parts"][0].clone()
}

#[test]
fn assets_cooked_keeps_each_part_s_material_name_and_adds_what_the_material_is() {
    let mut server = Server::new(materials(), Dialect::Protocol, Trust::Read);
    let glass = paint(&mut server, "art/glass.gltf");
    assert_eq!(glass["material"], "glass", "the name, as text: {glass}");
    let said = &glass["paint"];
    assert_eq!(said["alpha_mode"], "blend", "{said}");
    assert_eq!(said["double_sided"], false);
    assert_eq!(said["base_color"].as_array().unwrap().len(), 4);
    assert!((said["base_color"][3].as_f64().unwrap() - 0.4).abs() < 1e-6, "{said}");
    assert!((said["roughness"].as_f64().unwrap() - 0.1).abs() < 1e-6, "{said}");
    assert!(said["base_color_texture"].is_null() && said["normal_texture"].is_null());

    let tiled = paint(&mut server, "art/tiled.gltf")["paint"].clone();
    assert_eq!(tiled["base_color_texture"], "art/checker.png", "by its path in the game: {tiled}");
    assert_eq!(tiled["uv"], json!({"offset": [0.0, 0.0], "rotation": 0.0, "scale": [4.0, 4.0]}));
    let shaded = paint(&mut server, "art/shaded.gltf")["paint"].clone();
    assert_eq!(shaded["occlusion_texture"], "art/shade.png", "{shaded}");
    let holes = paint(&mut server, "art/holes.gltf")["paint"].clone();
    assert_eq!((holes["alpha_mode"].as_str(), holes["alpha_cutoff"].as_f64()), (Some("mask"), Some(0.5)));
    let sheet = paint(&mut server, "art/sheet.gltf")["paint"].clone();
    assert_eq!(sheet["double_sided"], true);
    let glowing = paint(&mut server, "art/glowing.gltf")["paint"].clone();
    assert_eq!(glowing["emissive"], json!([1.0, 1.0, 1.0]));
    assert_eq!(glowing["emissive_texture"], "art/glow.png");
}

/// The rest of what a material is: its metal-roughness picture, how strongly its normal
/// picture bends the light and how much its occlusion picture darkens (glTF's `scale` and
/// `strength`, 1 where it says none).
#[test]
fn assets_cooked_tells_a_material_s_metal_roughness_picture_and_its_normal_and_occlusion_strengths() {
    let mut server = Server::new(materials(), Dialect::Protocol, Trust::Read);
    let surface = paint(&mut server, "art/surface.gltf")["paint"].clone();
    assert_eq!(surface["metallic_roughness_texture"], "art/surface.png", "{surface}");
    let bumps = paint(&mut server, "art/bumps.gltf")["paint"].clone();
    assert_eq!((&bumps["normal_texture"], &bumps["normal_scale"]), (&json!("art/bumps.png"), &json!(1.0)));
    let shaded = paint(&mut server, "art/shaded.gltf")["paint"].clone();
    assert_eq!(shaded["occlusion_strength"], json!(1.0), "{shaded}");
    let plain = paint(&mut server, "art/plain.gltf")["paint"].clone();
    assert_eq!(plain["metallic_roughness_texture"], Value::Null, "{plain}");
    assert_eq!((&plain["normal_scale"], &plain["occlusion_strength"]), (&json!(1.0), &json!(1.0)), "{plain}");
}

/// The fixture's first frame after `set` (each a thing, a field and a value, written with
/// `world.set`), the run checksum at step 30, and the frame's pixels; None with no adapter.
fn after(set: &[(&str, &str, Value)]) -> (String, Option<(u32, Vec<u8>)>) {
    let mut server = Server::new(materials(), Dialect::Protocol, Trust::Write);
    for (entity, field, value) in set {
        let params = json!({"entity": entity, "component": "Mesh", "field": field, "value": value});
        let answer = call(&mut server, "world.set", params);
        assert!(answer.get("error").is_none(), "{answer}");
    }
    let stepped = call(&mut server, "game.step", json!({"steps": 30}));
    let checksum = stepped["result"]["checksum"].as_str().unwrap().to_owned();
    let frame = call(&mut server, "frame.capture", json!({}));
    let picture = frame["result"]["png"].as_str().map(|png| {
        let (width, _, pixels) = common::decode(&common::unbase64(png));
        (width, pixels)
    });
    if picture.is_none() {
        println!("SKIPPED the picture: {frame}");
    }
    (checksum, picture)
}

fn apart((width, a): &(u32, Vec<u8>), (_, b): &(u32, Vec<u8>), (x, y): (u32, u32), half: u32) -> u64 {
    let mut sum = 0;
    for row in y - half..=y + half {
        for column in x - half..=x + half {
            let at = ((row * width + column) * 4) as usize;
            sum += (0..3).map(|c| u64::from(a[at + c].abs_diff(b[at + c]))).sum::<u64>();
        }
    }
    sum
}

const ROUGH: (u32, u32) = (405, 118);
const PLAIN: (u32, u32) = (65, 118);
const METAL: (u32, u32) = (320, 118);

#[test]
fn a_thing_s_own_roughness_metal_and_blend_set_its_look_over_its_model_s() {
    let (untouched, before) = after(&[]);
    // Setting a field to its default changes nothing: the checksum is the game's own.
    let (same, _) = after(&[("rough", "roughness", json!(-1.0))]);
    assert_eq!(same, untouched, "a field at its default is as never set");
    let (shiny, smooth) = after(&[("rough", "roughness", json!(0.1))]);
    assert_ne!(shiny, untouched, "a value set is in the checksum");
    let (_, metal) = after(&[("plain", "metallic", json!(1.0))]);
    let (_, dull) = after(&[("metal", "roughness", json!(1.0)), ("metal", "metallic", json!(0.0))]);
    let (_, faded) = after(&[("plain", "blend", json!("blend"))]);
    let (Some(before), Some(smooth), Some(metal), Some(dull), Some(faded)) =
        (before, smooth, metal, dull, faded)
    else {
        return;
    };
    assert!(apart(&before, &smooth, ROUGH, 12) > 2_000, "the rough ball shines");
    assert_eq!(apart(&before, &smooth, PLAIN, 6), 0, "and nothing else changes");
    assert!(apart(&before, &metal, PLAIN, 12) > 2_000, "the red ball is metal");
    assert!(apart(&before, &dull, METAL, 12) > 2_000, "the gold ball is dull");
    // Blended with nothing see-through in it, a ball whose alpha is 1 is drawn as it was.
    assert_eq!(apart(&before, &faded, PLAIN, 12), 0, "alpha 1 covers whole");
}
