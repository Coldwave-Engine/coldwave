//! How much of a 3D pixel's light each light gives: `frame.at`'s `drawn.light`, worked out
//! on the CPU by `frost_gfx::lit`, the lit pass's twin. Held against the device: on a grid of
//! a picture lit by every kind of light, the twin's pixel is the device's within the lit
//! bound, so a change to the shader modules the twin does not follow fails here.

mod common;

use std::path::Path;

use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// Crates and figures on a floor, lit by an ambient light, a sun casting shadows, two point
/// lights and a spot, one figure tinted.
const SCENE: &str = r#"
[cam]
Transform = { x = 0, y = 3.2, z = 7, turn = { x = -22 } }
Camera = { fov = 45 }

[floor]
Transform = { x = 0, y = -0.1, z = 0, sx = 14, sy = 0.1, sz = 10 }
Mesh = { file = "art/crate.gltf" }

[crate_a]
Transform = { x = -2.2, y = 0, z = 0.5, turn = { y = 30 } }
Mesh = { file = "art/crate.gltf" }

[crate_b]
Transform = { x = 2.4, y = 0, z = -1, sx = 1.5, sy = 2, sz = 1.5, turn = { y = -20 } }
Mesh = { file = "art/crate.gltf" }

[walker]
Transform = { x = 0, y = 0, z = 0.8, turn = { y = 25 } }
Mesh = { file = "art/figure.gltf", tint = 0xc08060 }
Pose = { clip = "walk", time = 0.3, speed = 0 }

[waver]
Transform = { x = 0.9, y = 0, z = -1.5, turn = { y = -40 } }
Mesh = { file = "art/figure.gltf" }
Pose = { clip = "wave", time = 0.5, speed = 0 }

[air]
Light = { kind = "ambient", color = 0x8090a0, energy = 0.3 }

[sun]
Transform = { turn = { y = -50, x = -35 } }
Light = { kind = "sun", color = 0xfff0d8, energy = 1.2, shadows = true, range = 8 }

[lamp]
Transform = { x = -1.5, y = 1.6, z = 2 }
Light = { kind = "point", color = 0xff9040, energy = 2.5, range = 5 }

[blue]
Transform = { x = 3, y = 1.2, z = 1.2 }
Light = { kind = "point", color = 0x4080ff, energy = 3, range = 4 }

[spot]
Transform = { x = 0.5, y = 4, z = 1, turn = { x = -80 } }
Light = { kind = "spot", color = 0xffffff, energy = 2, range = 7, inner = 12, outer = 22 }
"#;

fn game(scene: &str) -> Server {
    game_with(scene, "")
}

/// The game with `more` at the end of its project file.
fn game_with(scene: &str, more: &str) -> Server {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    // `more` is more of the project file, after its `[window]`.
    let project = format!("space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/crate.gltf\", \"art/figure.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n{more}");
    let files = [
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
        ("art/figure.gltf".to_owned(), std::fs::read(fixtures.join("figure/art/figure.gltf")).unwrap()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Read)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
}

/// What a grid of the picture says: how many pixels were compared, each one past one level
/// from the device's, how many one level off, the kinds of light that lit some pixel, the
/// first words of every why, and the hazes seen. None on a machine with no graphics adapter.
/// A pixel past one level: where, the twin's, the device's, and the thing drawn there.
type Off = ((usize, usize), Vec<i64>, Vec<i64>, Value);

struct Grid {
    compared: usize,
    off: Vec<Off>,
    by_one: usize,
    kinds: std::collections::BTreeSet<String>,
    words: std::collections::BTreeSet<String>,
    hazes: Vec<f64>,
    clouds: bool,
    /// Whether a lamp past the strongest, which casts no shadow, gave some pixel light.
    casting_none: bool,
}

fn grid(scene: &str) -> Option<Grid> {
    grid_with(scene, "")
}

fn grid_with(scene: &str, more: &str) -> Option<Grid> {
    grid_seen(scene, more, Value::Null)
}

/// The grid of the picture seen from `eye`, or by the game's own Camera (null).
fn grid_seen(scene: &str, more: &str, eye: Value) -> Option<Grid> {
    let mut server = game_with(scene, more);
    let seen = |mut params: Value| {
        if !eye.is_null() {
            params["eye"] = eye.clone();
        }
        params
    };
    let picture = ask(&mut server, "frame.capture", seen(json!({})));
    if picture["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return None;
    }
    let (w, _, pixels) = decode(&unbase64(picture["result"]["png"].as_str().unwrap()));
    let mut found = Grid {
        compared: 0,
        off: Vec::new(),
        by_one: 0,
        kinds: Default::default(),
        words: Default::default(),
        hazes: Vec::new(),
        clouds: false,
        casting_none: false,
    };
    for y in (3..180).step_by(9) {
        for x in (3..320).step_by(9) {
            let answer = ask(&mut server, "frame.at", seen(json!({"x": x, "y": y})));
            let drawn = &answer["result"]["drawn"];
            if drawn.is_null() {
                continue;
            }
            assert_eq!(drawn["unread"], json!([]), "the grid must be fully followed: {drawn}");
            let twin: Vec<i64> = drawn["color"]
                .as_array()
                .unwrap_or_else(|| panic!("{drawn}"))
                .iter()
                .map(|c| c.as_i64().unwrap())
                .collect();
            let at = (y * w as usize + x) * 4;
            let device: Vec<i64> = pixels[at..at + 3].iter().map(|c| i64::from(*c)).collect();
            let differs = twin.iter().zip(&device).map(|(a, b)| (a - b).abs()).max().unwrap();
            found.compared += 1;
            found.by_one += usize::from(differs == 1);
            if differs > 1 {
                found.off.push(((x, y), twin.clone(), device.clone(), drawn["name"].clone()));
            }
            let lights = drawn["light"].as_array().unwrap();
            // A lamp too far to give the pixel anything is counted, not listed.
            if drawn["lights_left_out"]["out_of_reach"].as_u64().unwrap_or_else(|| panic!("{drawn}")) > 0 {
                found.words.insert("lamp out of its reach".to_owned());
            }
            for light in lights {
                let (kind, why) = (light["kind"].as_str().unwrap(), light["why"].as_str().unwrap());
                if light["share"].as_f64().unwrap() > 0.0 {
                    found.kinds.insert(kind.to_owned());
                }
                found.clouds |= why.contains("cloud shadow");
                found.casting_none |=
                    why.contains("casts no shadow") && light["share"].as_f64().unwrap() > 0.0;
                let first = why.split([':', ',', '(']).next().unwrap().trim();
                found.words.insert(format!("{kind} {first}"));
                if kind == "haze" {
                    found.hazes.push(light["share"].as_f64().unwrap());
                }
            }
            let shares: f64 = lights.iter().map(|l| l["share"].as_f64().unwrap()).sum();
            let lit: f64 = lights
                .iter()
                .filter(|l| l["kind"] != "haze" && l["kind"] != "aerial")
                .map(|l| l["share"].as_f64().unwrap())
                .sum();
            assert!((shares - 1.0).abs() < 0.01 || lit == 0.0, "shares sum to 1, not {shares}: {drawn}");
        }
    }
    println!(
        "compared {}, {} past one level, {} one level off: {:?}; lit by {:?}",
        found.compared,
        found.off.len(),
        found.by_one,
        &found.off[..found.off.len().min(8)],
        found.kinds
    );
    assert!(found.compared > 300, "{} pixels compared", found.compared);
    assert!(found.off.is_empty(), "past the lit bound at {} of {} pixels", found.off.len(), found.compared);
    Some(found)
}

#[test]
fn the_twin_s_pixel_is_the_device_s_within_the_lit_bound() {
    let Some(found) = grid(SCENE) else { return };
    for kind in ["ambient", "sun", "point", "spot"] {
        assert!(found.kinds.contains(kind), "some pixel is lit by a {kind} light: {:?}", found.kinds);
    }
    // The frame's words for a light that gives nothing, each said somewhere on the grid;
    // a lamp out of its reach only counted (`lights_left_out`).
    for said in
        ["sun in shadow", "lamp out of its reach", "spot outside its cone", "sun lit", "ambient everywhere"]
    {
        assert!(found.words.iter().any(|word| word.starts_with(said)), "{said}: {:?}", found.words);
    }
    assert!(found.hazes.is_empty(), "no Sky, no haze");
}

/// The same with baked light (`[render.baked]`): the grid of probes giving what the scene
/// gives back and the share of the light that is everywhere each point sees, on the twin as
/// on the device, the posed figures left out of the bake and lit by it.
#[test]
fn a_baked_pixel_is_the_device_s_within_the_lit_bound() {
    let baked = "\n[render]\nbaked = { spacing = 1, rays = 64, bounces = 2 }\n";
    let Some(found) = grid_with(SCENE, baked) else { return };
    assert!(found.kinds.contains("baked"), "{:?}", found.kinds);
    assert!(found.kinds.contains("ambient"), "the ambient light, as much as walls let in: {:?}", found.kinds);
    assert!(
        found
            .words
            .iter()
            .any(|word| word.starts_with("ambient everywhere") && !word.contains("same on every side")),
        "{:?}",
        found.words
    );
}

/// The same with visibility (`visibility = true`): each of the eight probes round a point
/// weighed by what it sees, read texel by texel on the device as on the twin.
#[test]
fn a_baked_pixel_weighed_by_what_its_probes_see_is_the_device_s_within_the_lit_bound() {
    let baked = "\n[render]\nbaked = { spacing = 1, rays = 64, bounces = 2, visibility = true }\n";
    let Some(found) = grid_with(SCENE, baked) else { return };
    assert!(found.kinds.contains("baked"), "{:?}", found.kinds);
}

/// The same with the light kept live (`live`), which the card traces and keeps: from a
/// bake of one bounce it settles to many, and the answer is lit by what the picture is lit by,
/// not by the bake it started from.
#[test]
fn a_pixel_lit_by_live_light_is_the_device_s_within_the_lit_bound() {
    let live = "\n[render]\nbaked = { spacing = 1, rays = 64, bounces = 1, live = { probes = 64 } }\n";
    let Some(found) = grid_with(SCENE, live) else { return };
    assert!(found.kinds.contains("baked"), "{:?}", found.kinds);
}

/// The same under a Sky whose haze fades the scene into its horizon from 4 to 11 away: the
/// sky's sun and light in place of the sun Light's, and every pixel faded as the device fades it.
#[test]
fn a_hazed_pixel_is_the_device_s_within_the_lit_bound() {
    let hazed = format!("{SCENE}\n[sky]\nSky = {{ time = 15, turn = 180, haze = 4, haze_far = 11 }}\n");
    let Some(found) = grid(&hazed) else { return };
    assert!(found.kinds.contains("sky") && found.kinds.contains("haze"), "{:?}", found.kinds);
    let partly = found.hazes.iter().filter(|share| **share > 0.0 && **share < 1.0).count();
    assert!(partly > 50, "pixels partly in the haze: {partly} of {}", found.hazes.len());
    assert!(found.words.iter().any(|word| word.starts_with("sun a Sky's sun")), "{:?}", found.words);
}

/// Forty lamps over a floor, more than the strongest sixteen: the pixel worked out here, which
/// adds every lamp in reach, is the device's, which adds those of each pixel's cell, within the
/// lit bound; some pixel is lit by a lamp past the strongest, said to cast no shadow.
#[test]
fn a_pixel_lit_by_lamps_past_the_strongest_is_the_device_s_within_the_lit_bound() {
    let mut scene = String::from(
        "[cam]\nTransform = { x = 0, y = 5, z = 9, turn = { x = -32 } }\nCamera = { fov = 60 }\n\n[floor]\nTransform = { x = 0, y = -0.1, z = -2, sx = 24, sy = 0.1, sz = 20 }\nMesh = { file = \"art/crate.gltf\" }\n\n[air]\nLight = { kind = \"ambient\", color = 0x202830, energy = 0.2 }\n",
    );
    for i in 0..40 {
        let (x, z) = ((i % 8) as f32 * 2.6 - 9.1, (i / 8) as f32 * -2.9 + 2.0);
        let color = [0xff9040, 0x40a0ff, 0xffe0a0, 0x80ff60][i % 4];
        scene += &format!(
            "\n[lamp{i}]\nTransform = {{ x = {x}, y = 0.9, z = {z} }}\nLight = {{ kind = \"point\", color = {color:#08x}, energy = 1.5, range = 2.6 }}\n"
        );
    }
    let Some(found) = grid(&scene) else { return };
    assert!(found.kinds.contains("point"), "{:?}", found.kinds);
    assert!(
        found.words.iter().any(|word| word.starts_with("point ") && word.contains("away")),
        "{:?}",
        found.words
    );
    assert!(found.casting_none, "some pixel is lit by a lamp past the strongest");
}

/// All numeric material inputs are followed; only the unseen destination remains
/// partial for a surface whose inherited opacity makes it see-through.
#[test]
fn numeric_materials_leave_only_the_destination_unread() {
    let mut server = game(
        r#"
[cam]
Transform = { y = 0.5, z = 5 }
Camera = {}
[crate]
Transform = {}
Mesh = { file = "art/crate.gltf", roughness = 0.2, metallic = 1, blend = "blend" }
Parent = { of = "group" }
Opacity = { alpha = 0.8 }
Tint = { color = 0xff0000 }
Emission = { color = 0x00ff00, strength = 1 }
[group]
Opacity = { alpha = 0.5 }
Tint = { color = 0x808080 }
Emission = { color = 0x0000ff, strength = 2 }
[sky]
Sky = { time = 12 }
"#,
    );
    let answer = ask(&mut server, "frame.at", json!({"x": 160, "y": 90}));
    let unread = answer["result"]["drawn"]["unread"].as_array().unwrap();
    assert_eq!(unread.len(), 1, "{answer}");
    assert!(unread[0].as_str().unwrap().contains("behind"), "{answer}");
}

/// The engine's speck paint bypasses lighting, including when added as a burst: the square
/// a game with specks (here an emitter's) draws them as.
#[test]
fn unlit_paint_is_named_as_unread_by_the_light_twin() {
    let mut server = game(
        r#"
[cam]
Transform = { z = 5 }
Camera = {}
[speck]
Transform = {}
Mesh = { file = "speck" }
[fire]
Transform = { z = -50 }
Emitter = {}
"#,
    );
    let answer = ask(&mut server, "frame.at", json!({"x": 160, "y": 90}));
    let unread = answer["result"]["drawn"]["unread"].as_array().unwrap_or_else(|| panic!("{answer}"));
    assert!(unread.iter().any(|entry| entry == "its unlit paint (including added specks)"), "{answer}");
}

#[path = "light/fog.rs"]
mod fog;
#[path = "light/lens.rs"]
mod lens;
#[path = "light/materials.rs"]
mod materials;

/// Numeric inputs exercised together over the original grid, including haze and all
/// light kinds. No texture is substituted and no destination colour is missing.
#[test]
fn material_inputs_match_the_device_over_a_hazed_grid() {
    let scene = SCENE.replace(
        "Mesh = { file = \"art/crate.gltf\" }",
        "Mesh = { file = \"art/crate.gltf\", roughness = 0.65, metallic = 0.6 }\nParent = { of = \"group\" }\nTint = { color = 0xc0d0e0 }\nEmission = { color = 0x201008, strength = 0.2 }",
    );
    let scene = format!("{scene}\n[group]\nTint = {{ color = 0x80c0e0 }}\nEmission = {{ color = 0x102040, strength = 0.4 }}\n[sky]\nSky = {{ time = 15, turn = 180, haze = 4, haze_far = 11 }}\n");
    let Some(found) = grid(&scene) else { return };
    for kind in ["reflection", "glow", "haze"] {
        assert!(found.kinds.contains(kind), "{kind}: {:?}", found.kinds);
    }
}

#[test]
fn a_shadowed_spot_is_named_unread_instead_of_claiming_its_unoccluded_colour() {
    let mut server = game(
        r#"
[cam]
Transform = { y = 0.5, z = 5 }
Camera = {}
[box]
Transform = {}
Mesh = { file = "art/crate.gltf" }
[torch]
Transform = { y = 0.5, z = 3 }
Light = { kind = "spot", shadows = true, range = 20 }
"#,
    );
    let answer = ask(&mut server, "frame.at", json!({"x":160, "y":90}));
    let unread = answer["result"]["drawn"]["unread"].as_array().unwrap_or_else(|| panic!("{answer}"));
    assert!(
        unread.iter().any(|entry| entry.as_str().is_some_and(|text| text.contains("spot shadow map"))),
        "{answer}"
    );
}

#[test]
fn independent_fog_is_explained_without_a_sky() {
    let mut server = game(
        r#"
[cam]
Transform = { y = 0.5, z = 5 }
Camera = {}
[box]
Transform = {}
Mesh = { file = "art/crate.gltf" }
[mist]
Fog = { color = 0x183040, density = 0.058 }
"#,
    );
    let answer = ask(&mut server, "frame.at", json!({"x":160, "y":90}));
    let drawn = &answer["result"]["drawn"];
    let fog = drawn["light"].as_array().unwrap().iter().find(|l| l["kind"] == "fog").unwrap();
    assert_eq!(fog["name"], "mist");
    assert!(fog["share"].as_f64().unwrap() > 0.05, "{answer}");
    assert_eq!(drawn["unread"], json!([]));
    assert!(drawn["color"].as_array().unwrap().iter().any(|c| c.as_u64().unwrap() > 0));
}

#[test]
fn independent_fog_pixels_match_the_device_within_the_lit_bound() {
    let scene = format!("{SCENE}\n[mist]\nFog = {{ color = 0x183040, density = 0.058 }}\n");
    let Some(found) = grid(&scene) else { return };
    assert!(found.off.is_empty(), "{:?}", found.off);
    assert!(found.kinds.contains("fog"));
    assert!(!found.kinds.contains("sky"));
}

#[test]
fn physical_sky_terms_and_aerial_perspective_follow_the_device() {
    // The look's moon is full (phase 0.5): up from dusk to dawn, so it lights the grid at
    // midnight and at six, low in the west, and nothing at noon or just before it rises.
    for (time, moon_up) in [(0.0, true), (6.0, true), (12.0, false), (17.75, false)] {
        let scene=format!("{SCENE}\n[sky]\nSky = {{ model = \"physical\", look = \"desert\", time = {time}, haze = 4, haze_far = 11 }}\n");
        let Some(found) = grid(&scene) else { return };
        assert!(found.off.is_empty(), "{:?}", found.off);
        for kind in ["sky", "reflection", "aerial"] {
            assert!(found.kinds.contains(kind), "missing {kind} at {time}");
        }
        assert_eq!(found.kinds.contains("moonlight"), moon_up, "moonlight at {time}");
        assert!(found.clouds);
    }
}

/// Under clouds closing over the sky (`cloud_coverage` over 1) the twin's pixel is the
/// device's too. Half way the sun still gives some light; at 2 none, and the answer says why.
#[test]
fn a_pixel_under_closed_clouds_is_the_device_s_within_the_lit_bound() {
    for (coverage, sun) in [(1.5, true), (2.0, false)] {
        let scene = format!("{SCENE}\n[sky]\nSky = {{ look = \"overcast\", cloud_coverage = {coverage}, time = 14, turn = 180, shadows = true, haze = 3, haze_far = 400, fog = 0.1, fog_height = 2 }}\n");
        let Some(found) = grid(&scene) else { return };
        assert_eq!(found.kinds.contains("sun"), sun, "{coverage}: {:?}", found.kinds);
        let answer = ask(&mut game(&scene), "frame.at", json!({"x": 160, "y": 150}));
        let lights = answer["result"]["drawn"]["light"].as_array().unwrap_or_else(|| panic!("{answer}"));
        let why =
            lights.iter().find_map(|l| l["why"].as_str().filter(|why| why.starts_with("the sky's sun")));
        let said = if sun { "the closing clouds leave 0.5 of it" } else { "the clouds are closed over it" };
        assert!(why.is_some_and(|why| why.contains(said)), "{coverage}: {answer}");
    }
}

/// A Sky's ground fog, thick on the floor and thin a crate's height up, met past the haze's
/// start: the twin's pixel is the device's within the lit bound, under the painted sky and
/// the physical one, and the pixels in it say how much of the fog they are behind.
#[test]
fn a_pixel_in_a_sky_s_ground_fog_is_the_device_s_within_the_lit_bound() {
    for sky in ["time = 15, turn = 180", "model = \"physical\", look = \"desert\", time = 15"] {
        let scene = format!("{SCENE}\n[sky]\nSky = {{ {sky}, haze = 3, fog = 0.5, fog_height = 1.2 }}\n");
        let Some(found) = grid(&scene) else { return };
        assert!(found.off.is_empty(), "{sky}: {:?}", found.off);
        let said = if sky.contains("physical") { "aerial" } else { "ground_fog" };
        assert!(found.kinds.contains(said), "{sky}: {:?}", found.kinds);
    }
}
