//! The engine's effects in a browser: `fixtures/forge` (the `fire`, `embers` and `sparks`
//! presets, drawn from the effect sheet the engine makes, with a hot core, a dark halo and a
//! dissolve, blooming in rgba16f) and `fixtures/impact` (the `impact` flash, a `scorch`
//! lying across uneven stone by the distance pass, sparks streaked along their flight and a
//! shaken 3D camera) and `fixtures/ribbons` (a blade's streak between two things, a bolt's
//! soft tail and a covering, painted one, as the world's kept ends make them) and
//! `fixtures/decals` (marks on a ramp, steps and a rock by the distance pass), each held to
//! the native picture in both web builds by the lit bound.

use super::browser::*;

#[test]
fn a_forge_fire_of_presets_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_forge_fire_of_presets_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("forge", 120, (480, 270), &["game/scene.toml"]);
}

#[test]
fn a_heavy_blow_of_presets_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_heavy_blow_of_presets_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("impact", 13, (480, 270), &["game/scene.toml", "game/strike.luau"]);
}

#[test]
fn ribbons_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("ribbons_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("ribbons", 22, (480, 270), &["game/scene.toml", "game/swing.luau"]);
}

#[test]
fn decals_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("decals_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    super::lit_pictures_three_ways("decals", 24, (480, 270), &["game/scene.toml", "game/marks.luau"]);
}

/// A game's own effect that reads `distance` beside the picture: bands of light by how many
/// metres ahead each surface is, in a graph with no other use for it and in one with `taa`,
/// whose distances it then shares.
#[test]
fn distances_an_effect_reads_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("distances_an_effect_reads_are_the_same_natively_and_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_distance_scene");
    let scene = "[camera]\nTransform = { y = 2, z = 7, turn = { x = -12 } }\nCamera = { fov = 55 }\n[sun]\nTransform = { turn = { x = -50, y = 30 } }\nLight = { kind = \"sun\", energy = 0.8 }\n[air]\nLight = { kind = \"ambient\", energy = 0.3 }\n[floor]\nTransform = { y = -0.1, z = -6, sx = 14, sy = 0.2, sz = 24 }\nMesh = { file = \"box\", tint = 0x707880 }\n[near]\nTransform = { x = -1, y = 0.8, z = 2, sx = 1.4, sy = 1.6, sz = 1.4 }\nMesh = { file = \"box\", tint = 0xb06030 }\n[ball]\nTransform = { x = 1.6, y = 1, z = -4, sx = 2, sy = 2, sz = 2 }\nMesh = { file = \"sphere\", tint = 0x4080a0 }\n";
    let bands = "fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32> {\n    let far = ahead_at(under_two(at));\n    let band = step(0.5, fract(min(far, 64.0) * 0.5));\n    return vec4<f32>(one(under_one(at)).rgb * (0.4 + 0.6 * band), 1.0);\n}\n";
    fs::write(folder.join("scene.toml"), scene).unwrap();
    fs::write(folder.join("bands.wgsl"), bands).unwrap();
    for (name, more) in [("distance", ""), ("distance-taa", "taa = {}\n")] {
        let game = folder.join(format!("{name}.toml"));
        let render = "effects = { bands = { file = \"bands.wgsl\", reads = 2 } }\ntargets = { light = {}, depth = { format = \"depth\" } }\npasses = [\n    { name = \"world\", draw = \"meshes\", into = \"light\", depth = \"depth\" },\n    { name = \"bands\", effect = \"bands\", read = [\"light\", \"distance\"] },\n]\n";
        let project = format!("space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [480, 270]\nbackground = 0x101418\n[render]\n{more}{render}");
        fs::write(&game, project).unwrap();
        super::pictures_of_game(name, &game, 3, (480, 270), &[], true);
    }
}

/// The camera's lens (`Camera.focus_on`, `blur`): a post in focus before what is far behind it,
/// and a ball nearer than the focus spread over both, in a graph drawn into the frame and in one
/// with `taa`.
#[test]
fn a_camera_s_lens_is_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("a_camera_s_lens_is_the_same_natively_and_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_lens_scene");
    let scene = "[camera]\nTransform = { y = 2, z = 7, turn = { x = -8 } }\nCamera = { fov = 50, focus_on = \"post\", blur = 0.025 }\n[sun]\nTransform = { turn = { x = -50, y = 30 } }\nLight = { kind = \"sun\", energy = 0.8 }\n[air]\nLight = { kind = \"ambient\", energy = 0.3 }\n[floor]\nTransform = { y = -0.1, z = -14, sx = 24, sy = 0.2, sz = 44 }\nMesh = { file = \"box\", tint = 0x707880 }\n[post]\nTransform = { x = 0.2, y = 1.5, z = 2, sx = 0.25, sy = 3, sz = 0.25 }\nMesh = { file = \"box\", tint = 0xd08040 }\n[near]\nTransform = { x = -0.7, y = 1.6, z = 5, sx = 0.5, sy = 0.5, sz = 0.5 }\nMesh = { file = \"sphere\", tint = 0xe0d0a0 }\n[far]\nTransform = { x = 3, y = 2, z = -14, sx = 4, sy = 4, sz = 4 }\nMesh = { file = \"sphere\", tint = 0x4080a0 }\n[lit]\nTransform = { x = -4, y = 2, z = -18, sx = 1, sy = 4, sz = 1 }\nMesh = { file = \"box\", tint = 0xffffff }\nEmission = { strength = 1 }\n";
    fs::write(folder.join("scene.toml"), scene).unwrap();
    for (name, render) in [("lens", ""), ("lens-taa", "[render]\ntaa = {}\n")] {
        let game = folder.join(format!("{name}.toml"));
        let project = format!("space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [480, 270]\nbackground = 0x101418\n{render}");
        fs::write(&game, project).unwrap();
        super::pictures_of_game(name, &game, 3, (480, 270), &[], true);
    }
}

/// Passes at rest (`Pass.on`): a flat mirror whose floor shows the sky's light alone, and a
/// second pass of meshes that clears nothing, with one sample and with four.
#[test]
fn passes_at_rest_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("passes_at_rest_are_the_same_natively_and_in_both_web_builds") {
        return;
    }
    let folder = scratch("web_rest_scene");
    let scene = "[camera]\nTransform = { y = 2, z = 7, turn = { x = -12 } }\nCamera = { fov = 55 }\n[sun]\nTransform = { turn = { x = -50, y = 30 } }\nLight = { kind = \"sun\", energy = 0.8 }\n[air]\nLight = { kind = \"ambient\", energy = 0.3 }\n[floor]\nTransform = { y = 0, sx = 14, sy = 1, sz = 24 }\nMesh = { file = \"plane.shape.toml\" }\n[ball]\nTransform = { x = 1.6, y = 1.2, z = -2, sx = 2, sy = 2, sz = 2 }\nMesh = { file = \"sphere\", tint = 0x4080a0 }\n[rest]\nPass = { of = \"RESTS\", on = false }\n";
    let plane = "[material.floor]\ncolor = 0x707880\nrough = 0.05\n[part.floor]\nbox = [1, 0.2, 1]\nat = [0, -0.1, 0]\nmaterial = \"floor\"\n";
    fs::write(folder.join("plane.shape.toml"), plane).unwrap();
    let mirror = "mirror = { y = 0, materials = [\"floor\"] }\n";
    let twice = "targets = { depth = { format = \"depth\" } }\npasses = [{ name = \"world\", draw = \"meshes\", depth = \"depth\" }, { name = \"more\", draw = \"meshes\", depth = \"depth\" }]\n";
    for (name, rests, render) in [
        ("rest-mirror", "mirrored", mirror.to_owned()),
        ("rest-more", "more", format!("msaa = 1\n{twice}")),
        ("rest-more-msaa", "more", format!("msaa = 4\n{twice}")),
    ] {
        fs::write(folder.join(format!("{name}-scene.toml")), scene.replace("RESTS", rests)).unwrap();
        let game = folder.join(format!("{name}.toml"));
        let project = format!("space = \"3d\"\nscene = \"{name}-scene.toml\"\nmodels = [\"plane.shape.toml\"]\n[window]\nsize = [480, 270]\nbackground = 0x101418\n[render]\n{render}");
        fs::write(&game, project).unwrap();
        super::pictures_of_game(name, &game, 3, (480, 270), &[], true);
    }
}
