//! A flat mirror (`[render] mirror`) gives back no more light than arrives: a white floor
//! that is a mirror, in a room that glows the same every way and under the same light that
//! is everywhere, is as bright as the room, as it is with no mirror. It reflects the room by
//! the environment fit at the angle it is seen at and keeps as diffuse only the rest.
mod common;

use std::path::Path;

use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::json;

/// A white floor 40 metres square at y = 0 whose material is `floor` (roughness 0.05, no
/// metal), as a glTF file with its corners in `floor.bin`.
fn floor() -> [(String, Vec<u8>); 2] {
    let corners: [[f32; 3]; 4] =
        [[-20.0, 0.0, -20.0], [-20.0, 0.0, 20.0], [20.0, 0.0, 20.0], [20.0, 0.0, -20.0]];
    let mut bin: Vec<u8> = corners.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    bin.extend([[0.0f32, 1.0, 0.0]; 4].iter().flatten().flat_map(|v| v.to_le_bytes()));
    bin.extend([0u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()));
    let gltf = json!({
        "asset": {"version": "2.0"},
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1}, "indices": 2, "material": 0}]}],
        "materials": [{"name": "floor", "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 0, "roughnessFactor": 0.05}}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-20, 0, -20], "max": [20, 0, 20]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5123, "count": 6, "type": "SCALAR"}
        ],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 48},
            {"buffer": 0, "byteOffset": 48, "byteLength": 48},
            {"buffer": 0, "byteOffset": 96, "byteLength": 12}
        ],
        "buffers": [{"byteLength": 108, "uri": "floor.bin"}]
    });
    [("art/floor.gltf".to_owned(), gltf.to_string().into_bytes()), ("art/floor.bin".to_owned(), bin)]
}

/// The picture of the room, with the mirror or without: its pixels as RGBA rows, or None
/// on a machine with no graphics adapter.
fn picture(mirror: bool) -> Option<(usize, Vec<u8>)> {
    picture_lit(mirror, "")
}

/// [`picture`] with `baked` more of the project's `[render]` (baked light).
fn picture_lit(mirror: bool, baked: &str) -> Option<(usize, Vec<u8>)> {
    // The room: a box round the eye that glows 0.4 and reflects nothing, and the light that
    // is everywhere, 0.4, which the floor gives back by its colour.
    let scene = "[cam]\nTransform = { x = 0, y = 1.5, z = 6, turn = { x = -12 } }\nCamera = { fov = 50 }\n\n\
                 [floor]\nTransform = {}\nMesh = { file = \"art/floor.gltf\" }\n\n\
                 [room]\nTransform = { sx = 30, sy = 30, sz = 30 }\nMesh = { file = \"box\", tint = 0x000000 }\nEmission = { color = 0xffffff, strength = 0.4 }\n\n\
                 [air]\nLight = { kind = \"ambient\", color = 0xffffff, energy = 0.4 }\n";
    picture_of(scene, mirror, baked)
}

/// The picture of `scene`, its material `floor` a mirror at y = 0 or not, with `more` of the
/// project's `[render]`.
fn picture_of(scene: &str, mirror: bool, more: &str) -> Option<(usize, Vec<u8>)> {
    let mirrored = if mirror { "mirror = { y = 0, materials = [\"floor\"] }\n" } else { "" };
    let project = format!("space = \"3d\"\nscene = \"s.toml\"\nmodels = [\"art/floor.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n\n[render]\nmsaa = 1\n{mirrored}{more}");
    let mut files = vec![
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
    ];
    files.extend(floor());
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {}});
    let picture = send(&mut server, &ask.to_string());
    if picture["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return None;
    }
    let (width, _, pixels) = decode(&unbase64(picture["result"]["png"].as_str().unwrap()));
    Some((width as usize, pixels))
}

#[test]
fn a_white_mirror_in_a_room_that_glows_the_same_every_way_is_as_bright_as_the_room() {
    let Some((width, mirrored)) = picture(true) else { return };
    let (_, plain) = picture(false).unwrap();
    let at = |pixels: &[u8], x: usize, y: usize| i32::from(pixels[(y * width + x) * 4]);
    let room = at(&mirrored, 160, 10);
    assert!(room > 100 && room < 220, "the room glows mid-grey: {room}");
    // The floor below the horizon, from the eye's feet to where it is seen most aslant.
    for y in (60..180).step_by(8) {
        for x in [20, 160, 300] {
            let (with, without) = (at(&mirrored, x, y), at(&plain, x, y));
            assert!((with - without).abs() <= 1, "({x}, {y}): {with} with the mirror, {without} without");
            assert!(with <= room + 1, "({x}, {y}): the floor gives back {with}, more than the room's {room}");
        }
    }
}

/// The same under baked light: a floor that is a mirror keeps as diffuse only what it does not
/// reflect, once, whether that light is baked or everywhere (the bake's diffuse part says so
/// itself, and the mirror's reader scaled it again: 160 against 164 here). It gives back no
/// more than the room, and over the floor nearer the eye, where the bake's own glossy part
/// stands for what the room shows, it is as bright as the same floor with no mirror. Seen most
/// aslant the bake's glossy part, first-order light toward the reflected way, is darker than
/// the room the mirror shows (147 against 168 at 68 rows down), which is the bake's, not the
/// mirror's.
#[test]
fn under_baked_light_a_white_mirror_keeps_its_diffuse_once() {
    let baked = "baked = { spacing = 4, rays = 64, bounces = 2 }\n";
    let Some((width, mirrored)) = picture_lit(true, baked) else { return };
    let (_, plain) = picture_lit(false, baked).unwrap();
    let at = |pixels: &[u8], x: usize, y: usize| i32::from(pixels[(y * width + x) * 4]);
    let room = at(&mirrored, 160, 10);
    let (mut with, mut without, mut count) = (0, 0, 0);
    for y in (60..180).step_by(8) {
        for x in [20, 160, 300] {
            let shown = at(&mirrored, x, y);
            assert!(
                shown <= room + 1,
                "({x}, {y}): the floor gives back {shown}, more than the room's {room}"
            );
            if y >= 100 {
                (with, without, count) = (with + shown, without + at(&plain, x, y), count + 1);
            }
        }
    }
    let (with, without) = (f64::from(with) / f64::from(count), f64::from(without) / f64::from(count));
    assert!(
        (with - without).abs() <= 1.0,
        "the floor's mean: {with:.1} with the mirror, {without:.1} without"
    );
}

/// A mirror shows the fog a lamp over it lights (`Light.fog`): before a wall it is in what the
/// mirror's own pass drew, before nothing its reader adds it, and the two are one.
#[test]
fn a_mirror_shows_the_fog_a_lamp_lights_before_a_wall_and_before_nothing_alike() {
    // The lamp is too far up to light the floor, which mirrors it near the picture's middle.
    let scene = |fog: f32, wall: f32| {
        format!(
            "[cam]\nTransform = {{ y = 2, z = 6, turn = {{ x = -25 }} }}\nCamera = {{ fov = 50 }}\n\n\
             [mist]\nFog = {{ color = 0x000000, density = 0.08 }}\n\n\
             [lamp]\nTransform = {{ y = 3.1, z = -5 }}\nLight = {{ kind = \"point\", color = 0xffffff, energy = 12, range = 2.5, fog = {fog} }}\n\n\
             [floor]\nTransform = {{}}\nMesh = {{ file = \"art/floor.gltf\" }}\n\n\
             [wall]\nTransform = {{ z = {wall}, sx = 400, sy = 400, sz = 0.1 }}\nMesh = {{ file = \"box\", tint = 0x000000 }}\n"
        )
    };
    // A wall past all the lamp reaches, and one behind the eye, which is none.
    let Some((width, open)) = picture_of(&scene(1.0, 60.0), true, "") else { return };
    let (_, walled) = picture_of(&scene(1.0, -40.0), true, "").unwrap();
    let (_, dark) = picture_of(&scene(0.0, 60.0), true, "").unwrap();
    let at = |pixels: &[u8], x: usize, y: usize| i32::from(pixels[(y * width + x) * 4]);
    let glow = at(&open, 160, 90) - at(&dark, 160, 90);
    assert!(glow > 10, "the mirror shows the lamp's glow: {glow}");
    for y in (0..180).step_by(6) {
        for x in (0..320).step_by(8) {
            let (before_nothing, before_wall) = (at(&open, x, y), at(&walled, x, y));
            assert!((before_nothing - before_wall).abs() <= 2, "({x}, {y}): {before_nothing}, {before_wall}");
        }
    }
}

/// A mirror that rests (`Pass.on`) mirrors nothing: its floor shows the sky's light there as
/// one with nothing over it.
#[test]
fn a_mirror_at_rest_shows_nothing_of_what_is_over_it() {
    let scene = |on: &str, block: f32| {
        format!(
            "[cam]\nTransform = {{ y = 2, z = 6, turn = {{ x = -20 }} }}\nCamera = {{ fov = 50 }}\n\n\
             [air]\nLight = {{ kind = \"ambient\", color = 0xffffff, energy = 0.4 }}\n\n\
             [floor]\nTransform = {{}}\nMesh = {{ file = \"art/floor.gltf\" }}\n\n\
             [block]\nTransform = {{ y = {block}, z = -2, sx = 2, sy = 2, sz = 2 }}\nMesh = {{ file = \"box\" }}\nEmission = {{ color = 0xffffff, strength = 1 }}\n{on}"
        )
    };
    let rest = "\n[rest]\nPass = { of = \"mirrored\", on = false }\n";
    let Some((width, mirrored)) = picture_of(&scene("", 1.2), true, "") else { return };
    let (_, resting) = picture_of(&scene(rest, 1.2), true, "").unwrap();
    // The floor with nothing over it to mirror.
    let (_, empty) = picture_of(&scene("", 900.0), true, "").unwrap();
    let at = |pixels: &[u8], x: usize, y: usize| i32::from(pixels[(y * width + x) * 4]);
    let shown = (0..180).map(|y| at(&mirrored, 160, y) - at(&resting, 160, y)).max().unwrap();
    assert!(shown > 10, "the block is seen in the mirror and not in one at rest: {shown}");
    // Below the block's foot, where the floor is.
    for y in (120..180).step_by(4) {
        for x in (0..320).step_by(16) {
            assert_eq!(at(&resting, x, y), at(&empty, x, y), "({x}, {y})");
        }
    }
}
