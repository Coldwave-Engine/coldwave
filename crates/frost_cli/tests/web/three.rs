//! A 2D game's web players are built without 3D (the `3d` feature): neither the WebGPU nor
//! the WebGL2 one holds the 3D shaders' text, which a 3D game's both hold. The players are
//! the ones `stack.rs` exports, kept, so this builds nothing more. And a 2D game's players
//! hold what draws pixel-perfect (`[window] pixel`), cuts a `Mask` and ranks an `Order` only
//! when the game uses it, and the terrains likewise: the players of `fixtures/pixel`, `fixtures/masks` and `fixtures/terrain` are those
//! their own web tests export. And a game's players hold the scene reader only when the
//! game loads a large scene: a generated one of 2,000 things, held to `frost` in both.

use super::browser::*;
use std::fs;

#[test]
fn a_2d_game_s_web_players_hold_no_3d_shader() {
    if !web_allowed("a_2d_game_s_web_players_hold_no_3d_shader") {
        return;
    }
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    for (name, game) in
        [("2d", fixture("empty").join("scene.toml")), ("3d", fixture("shade").join("game.toml"))]
    {
        let out = scratch(&format!("web_three_{name}"));
        let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        for backend in ["gl", "gpu"] {
            let module = fs::read(out.join(backend).join("frost_player.wasm")).unwrap();
            if name == "3d" {
                assert!(
                    has(&module, "fn mesh_vertex("),
                    "the 3D {backend} player has the lit meshes' shader"
                );
                assert!(
                    !has(&module, "var mirror_map"),
                    "but no flat mirror's: the 3D {backend} player of a game with none has none"
                );
                continue;
            }
            for text in [
                "fn mesh_vertex(",
                "fn mesh_fragment(",
                "fn outline_vertex(",
                "fn sky_vertex(",
                "AO_KERNEL",
                "fn reset_vertex(",
                "var mirror_map",
                "fn mirrored(",
            ] {
                assert!(!has(&module, text), "the 2D {backend} player has no `{text}`");
            }
        }
    }
}

/// What a game's web players hold of pixel-perfect drawing, of masks, of `Order`, of
/// terrains, of 2D lights, of their shadows and of their normal maps: the shader text and the
/// pipelines' names for the first two and the last three, and the code's own files (where a
/// panic would say it happened) for all seven. A game that uses none holds none of it: a lit
/// game with no `Occluder` none of the shadows, one with no normal map none of their reading.
#[test]
fn a_2d_game_s_web_players_hold_pixels_masks_order_and_terrains_only_when_it_uses_them() {
    if !web_allowed("a_2d_game_s_web_players_hold_pixels_masks_order_and_terrains_only_when_it_uses_them") {
        return;
    }
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    let pixel = ["pixel_vertex", "pixel_fragment"];
    let masks = ["mask_fragment", "frost_render/src/masked.rs", "frost_gfx/src/run/stencil.rs"];
    let order = ["frost_render/src/order.rs"];
    let terrain = ["frost_render/src/terrain.rs"];
    let lit = ["lit_fragment", "frost_render/src/lights2d.rs"];
    let shadows = ["shadow_bin", "frost_render/src/lights2d/shadows.rs"];
    let normals = ["lit_normal_fragment", "frost_render/src/lights2d/normals.rs"];
    // Each game, and which of the seven it uses: a mask gathers what is under it as a
    // group does, so a game with one ranks too.
    for (name, game, uses) in [
        ("empty", fixture("empty").join("scene.toml"), [false, false, false, false, false, false, false]),
        // A pixel-perfect game with a porthole, a mask.
        ("pixel", fixture("pixel").join("game.toml"), [true, true, true, false, false, false, false]),
        ("masks", fixture("masks").join("game.toml"), [false, true, true, false, false, false, false]),
        // Maps drawn by terrain sets, pixel-perfect, one through a mask.
        ("terrain", fixture("terrain").join("game.toml"), [true, true, true, true, false, false, false]),
        // A lit yard, the same yard with things that cast shadows, and one with normal maps.
        ("lights2d", fixture("lights2d").join("game.toml"), [false, false, false, false, true, false, false]),
        (
            "shadows",
            fixture("lights2d").join("shadows.toml"),
            [false, false, false, false, true, true, false],
        ),
        (
            "normals",
            fixture("lights2d").join("normals.toml"),
            [false, false, false, false, true, false, true],
        ),
    ] {
        let out = scratch(&format!("web_features_{name}"));
        let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        for backend in ["gl", "gpu"] {
            let module = fs::read(out.join(backend).join("frost_player.wasm")).unwrap();
            let all = [
                (&pixel[..], uses[0]),
                (&masks[..], uses[1]),
                (&order[..], uses[2]),
                (&terrain[..], uses[3]),
                (&lit[..], uses[4]),
                (&shadows[..], uses[5]),
                (&normals[..], uses[6]),
            ];
            for (texts, used) in all {
                for text in texts {
                    assert_eq!(has(&module, text), used, "{name}'s {backend} player holds `{text}`: {used}");
                }
            }
        }
    }
}

/// A game of `things` things in one scene, each a box, written into `folder` as scenes are
/// written: 2,000 of them make 100 KB of scene, more than a large scene's 64 KB. Its run
/// of 30 steps is written by `frost test --write`.
pub(crate) fn large_game(folder: &Path, things: usize) -> PathBuf {
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder).unwrap();
    let mut scene = String::from("[camera]\nTransform = { x = 160, y = 90 }\nCamera = {}\n");
    for at in 0..things {
        let (x, y) = (at % 50 * 6 + 13, at / 50 % 30 * 6 + 3);
        let color = 0x203040 + at * 0x010203 % 0xdfcfbf;
        scene.push_str(&format!("\n[box_{at:05}]\nTransform = {{ x = {x}, y = {y} }}\nRect = {{ w = 4, h = 4, color = 0x{color:06x} }}\n"));
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    let game = folder.join("game.toml");
    fs::write(
        &game,
        "scene = \"scene.toml\"\nreplay = { steps = 30, checksum = \"0000000000000000\" }\n\n[window]\nsize = [320, 180]\n",
    )
    .unwrap();
    let wrote = frost().args(["test", "--write"]).arg(&game).output().unwrap();
    assert!(wrote.status.success(), "{}", String::from_utf8_lossy(&wrote.stdout));
    game
}

/// The scene reader is in a game's web players only when the game loads a large scene
/// (64 KB of text at once): its code's file, where a panic would say it happened, is in
/// neither of the empty game's and in both of a large game's, which plays in each to the
/// world `frost` plays.
#[test]
fn a_game_s_web_players_hold_the_scene_reader_only_when_it_loads_a_large_scene() {
    let test = "a_game_s_web_players_hold_the_scene_reader_only_when_it_loads_a_large_scene";
    if !web_allowed(test) {
        return;
    }
    let has = |bytes: &[u8], text: &str| bytes.windows(text.len()).any(|window| window == text.as_bytes());
    let large = large_game(&scratch("web_reader_game"), 2000);
    for (name, game, reads) in
        [("empty", fixture("empty").join("scene.toml"), false), ("large", large.clone(), true)]
    {
        let out = scratch(&format!("web_reader_{name}"));
        let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        for backend in ["gl", "gpu"] {
            let module = fs::read(out.join(backend).join("frost_player.wasm")).unwrap();
            let held = has(&module, "frost_scene/src/read.rs");
            assert_eq!(held, reads, "{name}'s {backend} player holds the scene reader: {held}");
        }
    }
    let tested = frost().args(["test", "--exported", "web"]).arg(&large).output().unwrap();
    let said = String::from_utf8_lossy(&tested.stdout).into_owned();
    assert!(tested.status.success(), "{said}{}", String::from_utf8_lossy(&tested.stderr));
    assert!(said.ends_with("tested 1 game exported: all passed\n"), "{said}");
}
