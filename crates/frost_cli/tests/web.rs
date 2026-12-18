//! The web build, in a real browser: the picture-parity gate and reload in a tab.
//!
//! These tests build the web player with the Emscripten SDK and run it in headless
//! Chrome, which opens no window. They run only when asked for, with `FROST_WEB_TESTS=1`,
//! because they need `emcc` on `PATH`, the `wasm32-unknown-emscripten` Rust target and a
//! Chrome that gives a headless page both WebGL2 and WebGPU. Chrome is found at
//! `FROST_CHROME`, or where macOS installs it, or on `PATH`. Without the variable each test
//! prints `SKIPPED` and passes.
//!
//! The parity gate draws one step of a fixture three ways (natively off-screen, in the
//! browser with WebGL2, in the browser with WebGPU) and requires the same world checksum
//! and the same picture, pixel for pixel. It runs on step 150 of the 2D fixture, which is
//! flat rectangles, and of the sprites fixture, which is pictures and text, and on a step
//! in the middle of the platformer's recorded game: a tilemap under a zoomed camera,
//! see-through pictures, things on the screen, and 1,960 steps of a script's arithmetic
//! behind them. No tolerance is needed or given: every edge is on a whole pixel, pictures
//! are sampled by the nearest pixel at whole multiples of their size, and every backend
//! stores the colour bytes it is handed. Pictures sampled with `filter = "linear"` are
//! not part of the gate.

#[path = "web/around.rs"]
mod around;
#[path = "web/aseprite.rs"]
mod aseprite;
#[path = "web/bloom.rs"]
mod bloom;
#[path = "web/bound.rs"]
mod bound;
mod browser;
#[path = "web/buttons.rs"]
mod buttons;
mod devtools;
#[path = "web/display.rs"]
mod display;
#[path = "web/driven.rs"]
mod driven;
#[path = "web/engine.rs"]
mod engine;
#[path = "web/exported.rs"]
mod exported;
#[path = "web/first.rs"]
mod first;
#[path = "web/glass.rs"]
mod glass;
#[path = "web/heap.rs"]
mod heap;
#[path = "web/lights2d.rs"]
mod lights2d;
#[path = "web/looks.rs"]
mod looks;
#[path = "web/many.rs"]
mod many;
mod nameless;
mod page;
#[path = "web/pixel.rs"]
mod pixel;
#[path = "web/pointer.rs"]
mod pointer;
#[path = "web/saves.rs"]
mod saves;
#[path = "web/shelves.rs"]
mod shelves;
#[path = "web/stack.rs"]
mod stack;
#[path = "web/stopped.rs"]
mod stopped;
#[path = "web/terrain.rs"]
mod terrain;
#[path = "web/threads.rs"]
mod threads;
#[path = "web/three.rs"]
mod three;
#[path = "web/walking.rs"]
mod walking;

use browser::*;

#[test]
fn step_150_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("step_150_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("2d", 150, (960, 540), &["game/game.toml", "game/demo.luau"]);
}

/// Glyphs from font files are drawn by the same C code everywhere: the same pixels.
/// The fixture's panel is laid out by the interface from the widths of a kerned font's
/// letters, one text of it wrapped: those widths are sums of fractions, and each node's
/// place is in the world, so the one checksum is also one measure of text everywhere.
#[test]
fn text_in_font_files_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("text_in_font_files_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("fonts", 2, (320, 180), &["game/DejaVuSans.ttf", "game/Block.ttf"]);
}

/// `fixtures/fonts/field.toml`: styles kept as distance fields, outlined and with soft
/// shadows, each text at its style's own size on whole pixels. The fields are made by
/// whole-number sums, so the pages are the same bytes; a pixel of the frame is then
/// one pixel of a page, read at its middle.
#[test]
fn text_kept_as_fields_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("text_kept_as_fields_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("fonts/field.toml", 2, (320, 180), &["game/DejaVuSans.ttf"]);
}

/// `fixtures/fonts/runs.toml`: markup in texts (runs of another colour and style, an
/// icon), a style slanted from the font's outlines, letter spacing and line height. Every
/// glyph at its style's own size and the icon at its picture's, on whole pixels.
#[test]
fn text_with_runs_slant_and_spacing_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("text_with_runs_slant_and_spacing_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("fonts/runs.toml", 2, (320, 180), &["game/DejaVuSans.ttf", "game/coin.png"]);
}

#[test]
fn sprites_and_text_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("sprites_and_text_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("sprites", 150, (480, 270), &["game/walker.png", "game/walk.luau"]);
}

/// fixtures/blocks: sprites' pictures and an atlas cooked into blocks, made into the
/// device's own as the game loads (`[pictures] sprites = "blocks"`). An unlit picture is
/// held to the pixel, blocks or not: each browser's device must read the blocks the native
/// one reads and decode them alike. The export ships each faithful picture as the KTX2 file
/// of its blocks under its own name, and keeps the others' PNG files.
#[test]
fn pictures_in_blocks_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("pictures_in_blocks_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways(
        "blocks",
        90,
        (320, 180),
        &["game/art/sky.png", "game/art/stones.atlas.toml.vatl"],
    );
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("web_parity_blocks/site/game/game.pack");
    let pack = frost_remote::Pack::open(&out).unwrap();
    let ktx2 = |file: &str| pack.read(&format!("art/{file}")).unwrap().starts_with(b"\xabKTX 20\xbb");
    assert!(
        ktx2("sky.png") && ktx2("hill.png") && ktx2("odd.png"),
        "the faithful ones are shipped in blocks, of any size"
    );
    assert!(!ktx2("pixels.png") && !ktx2("sign.png"), "the others as their pixels");
}

/// fixtures/flipbook: an atlas trimmed, with frames turned on its pages and on two pages,
/// each frame drawn about its pivot, played by clips of its frames forward, backwards and
/// there and back. The export ships the atlas cooked; each browser draws a turned frame as
/// a quad a quarter turn more, as the native renderer does, to the pixel.
#[test]
fn clips_of_a_trimmed_turned_atlas_on_two_pages_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed(
        "clips_of_a_trimmed_turned_atlas_on_two_pages_are_the_same_picture_natively_and_in_both_web_builds",
    ) {
        return;
    }
    same_picture_three_ways("flipbook", 100, (240, 135), &["game/art/hero.atlas.toml.vatl"]);
}

#[test]
fn the_platformer_mid_level_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("the_platformer_mid_level_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    let exported = ["game/kit.luau", "game/art/tiles.png", "game/sounds/theme.wav"];
    same_picture_three_ways("platformer", 1960, (960, 540), &exported);
}

#[test]
fn the_brick_breaker_s_second_level_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("the_brick_breaker_s_second_level_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    // Step 3600 of the recorded game is in the second level: a scene loaded by the script
    // and filled by `on_scene`, an included scene, tiles that are not square, and a
    // recording that is a file of its own, exported because the test asks for it.
    let exported = ["game/common.toml", "game/level2.toml", "game/run.toml", "game/art/bricks.png"];
    same_picture_three_ways("breaker", 3600, (960, 540), &exported);
}

#[test]
fn the_arcade_game_mid_wave_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("the_arcade_game_mid_wave_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    // Step 2600 of the recorded game is in the fourth wave: 2,500 steps of positions worked
    // out with square roots and divisions, and of seeded chance, must agree to the pixel.
    // Its glow is the engine's bloom, which every backend is also held to in whole numbers.
    let exported = ["game/kit.luau", "game/art/things.png", "game/sounds/theme.wav"];
    let game = fixture("arena").join("game.toml");
    pictures_held("arena", &game, 2600, (480, 270), &exported, false, Some((0.5, 1.0)));
}

#[test]
fn a_second_scene_and_see_through_entities_are_the_same_picture_natively_and_in_both_web_builds() {
    let test = "a_second_scene_and_see_through_entities_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(test) {
        return;
    }
    // Step 90 is in the scene the script loaded at step 30, which the export must carry,
    // with a veil a quarter there, a word three quarters there and every other square hidden.
    same_picture_three_ways("scenes", 90, (320, 180), &["game/two.toml", "game/show.luau"]);
}

#[test]
fn turned_rectangles_and_sprites_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("turned_rectangles_and_sprites_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    // Bars at 30, 90 and -45 degrees, arrows at quarter turns, a square the script has
    // spun to 120 degrees and an arrow it aims with math.atan2.
    same_picture_three_ways("turn", 40, (320, 180), &["game/arrow.png", "game/turn.luau"]);
}

#[test]
fn added_light_and_pivoted_bars_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("added_light_and_pivoted_bars_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    // Soft lights added over bars and over each other, the same light covering, half
    // added and faint, and two bars turned about one end: the blending of all three
    // backends, on a linearly filtered picture.
    same_picture_three_ways("glow", 45, (320, 180), &["game/light.png", "game/glow.luau"]);
}

#[test]
fn a_game_s_own_effects_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_game_s_own_effects_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    // Two effects of the game's own, which read whole pixels only, moved each step by the
    // numbers the script writes through `Pass`: the same bytes on all three backends.
    same_picture_three_ways(
        "scan",
        40,
        (320, 180),
        &["game/effects/lines.wgsl", "game/effects/ghost.wgsl", "game/scan.luau"],
    );
}

#[test]
fn sliced_panels_and_figures_sorted_by_height_are_the_same_picture_natively_and_in_both_web_builds() {
    let name =
        "sliced_panels_and_figures_sorted_by_height_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    // One frame picture cut in nine at five sizes, flipped and turned about an end, and
    // a figure that has walked from behind a post to in front of it.
    same_picture_three_ways(
        "panel",
        60,
        (320, 180),
        &["game/frame.png", "game/figure.png", "game/walk.luau"],
    );
}

#[test]
fn menus_walked_through_by_a_recording_are_the_same_picture_natively_and_in_both_web_builds() {
    let name = "menus_walked_through_by_a_recording_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    // The settings menu, reached with directions and accept: a slider moved twice, a
    // choice turned twice and a toggle switched off, laid out by the interface.
    same_picture_three_ways("menu", 96, (320, 180), &["game/menu.luau", "game/keys.toml", "game/tune.ogg"]);
}

/// Screens compiled from TSX (UI 2): the title's settings dialog, the HUD on game data
/// and the shop's list scrolled by the focus, walked by a recording. The page plays what
/// the compiler made (in `screens/`), never the TSX.
#[test]
fn screens_compiled_from_tsx_are_the_same_picture_natively_and_in_both_web_builds() {
    let name = "screens_compiled_from_tsx_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    same_picture_three_ways(
        "ui2",
        640,
        (320, 180),
        &["game/screens/screens.form", "game/screens/shop.toml", "game/walk.toml"],
    );
}

/// A scroll view: a list of 200 rows that follows the focus, drawn inside its box by a
/// scissor of whole pixels.
#[test]
fn a_scroll_view_is_the_same_picture_natively_and_in_both_web_builds() {
    let name = "a_scroll_view_is_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    same_picture_three_ways("scroll", 80, (320, 180), &["game/list.luau", "game/keys.toml"]);
}

/// A frame graph of its own: the bright part of the world taken small, softened and added.
#[test]
fn a_glow_drawn_through_a_frame_graph_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("a_glow_drawn_through_a_frame_graph_is_the_same_picture_natively_and_in_both_web_builds")
    {
        return;
    }
    same_picture_three_ways("ballast/glow.toml", 30, (960, 540), &["game/game.toml", "game/main.luau"]);
}

/// `fixtures/nan` keeps not-a-number made at run time, both ways round, in a component and
/// in `state`: one checksum natively and in both web builds is one reading of it, whatever
/// sign or payload each machine's arithmetic gave.
#[test]
fn not_a_number_is_one_value_natively_and_in_both_web_builds() {
    if !web_allowed("not_a_number_is_one_value_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("nan", 3, (64, 36), &["game/nan.luau"]);
}

/// `fixtures/math` keeps every bit of a few thousand results of each function of `math`
/// in its world, so one checksum natively and in both web builds is one mathematics.
#[test]
fn sin_and_its_kin_give_the_same_bits_natively_and_in_both_web_builds() {
    if !web_allowed("sin_and_its_kin_give_the_same_bits_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("math", 2, (64, 36), &["game/math.luau"]);
}

/// `fixtures/fingers` is two thumbs on a touch screen, as finger slots: its recorded slots
/// (the left one alone, then both, then the right one alone) come to one checksum and one
/// picture natively and in both web builds.
#[test]
fn two_fingers_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("two_fingers_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("fingers", 90, (320, 180), &["game/fingers.luau"]);
}

/// Two fingers on the page, as a phone gives them: real touch events from Chrome's
/// DevTools (`Input.dispatchTouchEvent`, two touch points with their own ids) at the
/// fingers fixture, playing live. After each touch the page's console says what its two
/// slots hold (the fixture prints them when they change), and that is held to what the
/// same fingers give natively, through the platform's finger list and the play loop.
/// The step a finger lands on is the browser's, so the run's checksum is not held here:
/// the recorded replay holds it (`two_fingers_end_the_same_natively_and_in_both_web_builds`).
#[test]
fn two_fingers_touching_the_page_drive_the_slots_as_they_do_natively() {
    if !web_allowed("two_fingers_touching_the_page_drive_the_slots_as_they_do_natively") {
        return;
    }
    use frost_platform::{Devices, Pointer};
    let folder = scratch("web_fingers");
    let out = folder.join("site");
    let game = fixture("fingers").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));

    // The hand: after each touch, the fingers that are down, each its DevTools id and its
    // place in fractions of the canvas, chosen on whole pixels of a 640 by 360 canvas.
    type Down = &'static [(u64, f64, f64)];
    let hand: [(&str, Down); 6] = [
        ("touchStart", &[(1, 0.25, 0.5)]),
        ("touchMove", &[(1, 0.375, 0.25)]),
        ("touchStart", &[(1, 0.375, 0.25), (2, 0.75, 0.75)]),
        ("touchEnd", &[(2, 0.75, 0.75)]),
        ("touchMove", &[(2, 0.875, 0.5)]),
        ("touchEnd", &[]),
    ];
    // Natively: the same fingers into the platform's finger list, through the play loop,
    // written as the fixture prints them.
    let mut session = frost_remote::Session::load(&game).unwrap();
    let mut play = frost_remote::Play::new(&session).unwrap();
    let actions =
        ["move_x", "move_y", "move", "aim_x", "aim_y", "aim"].map(|name| session.action(name).unwrap());
    let mut devices = Devices::default();
    let mut native = Vec::new();
    for (_, down) in hand {
        for finger in devices.fingers.iter().collect::<Vec<_>>() {
            if !down.iter().any(|(id, _, _)| *id == finger.id) {
                devices.fingers.up(finger.id);
            }
        }
        for (id, x, y) in down {
            devices.fingers.down(*id, Pointer::within(*x, *y, 1.0, 1.0).unwrap());
        }
        let frame = session.frame_size();
        // Each touch a frame that runs a step, as the page's are: a frame that runs none
        // keeps its fingers for the next step (`Play::input`).
        play.input(&mut session, devices, frame);
        play.step(&mut session).unwrap();
        let v = actions.map(|action| session.input(frost_core::PlayerId(0), action));
        native.push(format!(
            "slots {:.5} {:.5} {} {:.5} {:.5} {}",
            v[0], v[1], v[2] as i32, v[3], v[4], v[5] as i32
        ));
    }

    let (port, _reports) = serve(out.clone());
    for backend in ["gl", "gpu"] {
        let page = format!("http://127.0.0.1:{port}/");
        let url = format!("{page}?backend={backend}&size=640x360");
        let mut browser = Browser::open_with(
            &url,
            folder.join(format!("chrome-{backend}")),
            &["--remote-debugging-port=0"],
        );
        let lines = browser.console();
        let wait = |want: &dyn Fn(&str) -> bool, what: &str| -> String {
            let until = Instant::now() + Duration::from_secs(30);
            let mut seen = Vec::new();
            while let Some(left) = until.checked_duration_since(Instant::now()) {
                match lines.recv_timeout(left) {
                    Ok(line) if want(&line) => return line,
                    Ok(line) => seen.push(line),
                    Err(_) => break,
                }
            }
            panic!("{backend}: {what} never came; the page said:\n{}", seen.join("\n"))
        };
        let devtools_port =
            devtools::port_in(&wait(&|line| devtools::port_in(line).is_some(), "Chrome's DevTools port"))
                .expect("the line read was the port's");
        wait(&|line| line.starts_with("frost_player: playing"), "the game starting");
        let mut tools = devtools::DevTools::connect(&devtools::page_socket(devtools_port, &page));
        // A desktop Chrome says it has no touch screen; this one says it has, as a phone
        // does, so touch events arrive as pointer events of type "touch".
        tools.call(
            "Emulation.setTouchEmulationEnabled",
            serde_json::json!({ "enabled": true, "maxTouchPoints": 5 }),
        );
        // The loader covers the canvas until the first frame is drawn, and then lets input
        // through: the touches start when the page says so, not after a guessed wait.
        tools.call(
            "Runtime.evaluate",
            serde_json::json!({
                "expression": "new Promise(done => { const through = () => { const l = document.getElementById('loader'); return !l || l.style.pointerEvents === 'none'; }; if (through()) return done(); new MutationObserver((_, o) => { if (through()) { o.disconnect(); done(); } }).observe(document.body, { attributes: true, childList: true, subtree: true }); })",
                "awaitPromise": true,
            }),
        );
        let boxed = tools.call(
            "Runtime.evaluate",
            serde_json::json!({ "expression": "JSON.stringify(document.querySelector('canvas').getBoundingClientRect())", "returnByValue": true }),
        );
        let canvas: serde_json::Value =
            serde_json::from_str(boxed["result"]["value"].as_str().unwrap()).unwrap();
        let [left, top, width, height] =
            ["left", "top", "width", "height"].map(|side| canvas[side].as_f64().unwrap());
        assert_eq!((width, height), (640.0, 360.0), "{backend}: the canvas is the size asked for");
        let under = tools.call(
            "Runtime.evaluate",
            serde_json::json!({
                "expression": format!("document.elementFromPoint({}, {}).tagName", left + 0.25 * width, top + 0.5 * height),
                "returnByValue": true,
            }),
        );
        assert_eq!(under["result"]["value"], "CANVAS", "{backend}: the first touch lands on the canvas");
        let mut before: Down = &[];
        for ((kind, down), want) in hand.iter().zip(&native) {
            // A touchEnd names the fingers it lifts (those down before and not now); the
            // others name the fingers that are down.
            let named: Vec<&(u64, f64, f64)> = if *kind == "touchEnd" {
                before.iter().filter(|(id, _, _)| !down.iter().any(|(now, _, _)| now == id)).collect()
            } else {
                down.iter().collect()
            };
            before = down;
            let points: Vec<serde_json::Value> = named
                .iter()
                .map(|(id, x, y)| serde_json::json!({ "x": left + x * width, "y": top + y * height, "id": id }))
                .collect();
            tools
                .call("Input.dispatchTouchEvent", serde_json::json!({ "type": kind, "touchPoints": points }));
            let got = wait(&|line| line == want, &format!("after {kind} {down:?}, the line \"{want}\""));
            println!("{backend} {kind}: {got}");
        }
    }
}

/// A phone game in a browser turned on its side and back: `fixtures/thumbs` (`profile =
/// "phone"`, so it fills) exported for the web, its page shown at a phone's shape on its
/// side and then upright through DevTools' device metrics, as a turned phone gives them.
/// The canvas follows the page each time (the whole of it: the game fills), at the
/// screen's own pixels, and the game goes on: it never starts again.
#[test]
fn a_phone_game_s_page_follows_the_window_as_the_phone_turns() {
    if !web_allowed("a_phone_game_s_page_follows_the_window_as_the_phone_turns") {
        return;
    }
    let folder = scratch("web_turned");
    let out = folder.join("site");
    let game = fixture("thumbs").join("game.toml");
    let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let (port, _reports) = serve(out.clone());
    let page = format!("http://127.0.0.1:{port}/");
    let mut browser = Browser::open_with(&page, folder.join("chrome"), &["--remote-debugging-port=0"]);
    let lines = browser.console();
    let mut seen = Vec::new();
    let mut wait = |want: &dyn Fn(&str) -> bool, what: &str| -> String {
        let until = Instant::now() + Duration::from_secs(30);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match lines.recv_timeout(left) {
                Ok(line) if want(&line) => return line,
                Ok(line) => seen.push(line),
                Err(_) => break,
            }
        }
        panic!("{what} never came; the page said:\n{}", seen.join("\n"))
    };
    let devtools_port =
        devtools::port_in(&wait(&|line| devtools::port_in(line).is_some(), "Chrome's DevTools port"))
            .unwrap();
    wait(&|line| line.starts_with("frost_player: playing"), "the game starting");
    let mut tools = devtools::DevTools::connect(&devtools::page_socket(devtools_port, &page));
    let mut turned = |width: u32, height: u32, angle: u32| {
        let kind = if width > height { "landscapePrimary" } else { "portraitPrimary" };
        tools.call(
            "Emulation.setDeviceMetricsOverride",
            serde_json::json!({ "width": width, "height": height, "deviceScaleFactor": 2, "mobile": true,
                                "screenOrientation": { "type": kind, "angle": angle } }),
        );
        // Two frames after the turn: the page has heard of it and sized the canvas.
        let sized = tools.call(
            "Runtime.evaluate",
            serde_json::json!({
                "expression": "new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => { const c = document.querySelector('canvas'); done(JSON.stringify([c.clientWidth, c.clientHeight, c.width, c.height])); })))",
                "awaitPromise": true,
                "returnByValue": true,
            }),
        );
        serde_json::from_str::<[u32; 4]>(sized["result"]["value"].as_str().unwrap()).unwrap()
    };
    assert_eq!(
        turned(844, 390, 90),
        [844, 390, 1688, 780],
        "on its side: the whole page, at two pixels a point"
    );
    assert_eq!(turned(390, 844, 0), [390, 844, 780, 1688], "upright: the canvas turns with it");
    assert_eq!(turned(844, 390, 90), [844, 390, 1688, 780], "and back");
    // A second of play after the turns, and the game never started again.
    std::thread::sleep(Duration::from_secs(1));
    while let Ok(line) = lines.try_recv() {
        seen.push(line);
    }
    assert!(!seen.iter().any(|line| line.starts_with("frost_player: playing")), "{}", seen.join("\n"));
}

/// `fixtures/physics` keeps every body's place and speed in its world: 200 crates, a
/// paddle and a character over 900 steps. One checksum natively and in both web builds
/// is one physics, and one picture is the same crates turned the same way.
/// Ballast, the template made of physics: its whole recorded game (three rooms: a mover,
/// a pushed crate, sensors, a lift, a seesaw, a cart on wheels, a chain let go, darts and
/// a platform) ends on one checksum and one picture natively and in both web builds.
#[test]
fn the_physics_template_plays_to_the_same_end_natively_and_in_both_web_builds() {
    if !web_allowed("the_physics_template_plays_to_the_same_end_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways(
        "ballast",
        2009,
        (960, 540),
        &["game/main.luau", "game/kit.luau", "game/room3.toml", "game/art/things.png", "game/run.toml"],
    );
}

/// `fixtures/machines` is every kind of joint, a motor a script drives, a box cast and
/// bullets: 600 steps of it come to one checksum and one picture natively and in both
/// web builds.
#[test]
fn joints_motors_a_cast_and_bullets_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("joints_motors_a_cast_and_bullets_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("machines", 600, (640, 360), &["game/main.luau"]);
}

/// `fixtures/angles` keeps the angles `placed` answers a script at turns where an atan2 is
/// likeliest to differ in its last bit (next to half a turn, next to none, under a flip):
/// 120 steps come to one checksum and one picture natively and in both web builds.
#[test]
fn the_angles_placed_answers_a_script_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("the_angles_placed_answers_a_script_are_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("angles", 120, (320, 180), &["game/angles.luau"]);
}

/// `fixtures/paths` keeps every path its walkers ask for and are given in its world, with
/// the step each answer came at: 900 steps of it, through a door that opens and a wall that
/// goes, come to one checksum and one picture natively and in both web builds.
#[test]
fn paths_round_what_stands_still_are_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("paths_round_what_stands_still_are_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("paths", 900, (640, 360), &["game/main.luau", "game/art/tiles.png"]);
}

#[path = "web/space.rs"]
mod space;

#[test]
fn two_hundred_crates_and_a_character_end_the_same_natively_and_in_both_web_builds() {
    if !web_allowed("two_hundred_crates_and_a_character_end_the_same_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("physics", 900, (640, 360), &["game/main.luau", "game/art/tiles.png"]);
}

/// Every file under `folder`, however deep, in bytes.
fn bytes_under(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap());
    entries
        .map(
            |entry| {
                if entry.path().is_dir() {
                    bytes_under(&entry.path())
                } else {
                    entry.metadata().unwrap().len()
                }
            },
        )
        .sum()
}

/// fixtures/shapes: rings, discs, arcs and dashed lines whose edges are smoothed per
/// pixel from the shader's derivatives and angles. Measured when it was written: the
/// same picture natively and in both web builds, every pixel; held so. So where a lit 3D
/// picture differs by one level in a browser (fixtures/room: 2 pixels), that comes from
/// the lit pass's floating-point sum, not from edges.
#[test]
fn shapes_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("shapes_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("shapes", 1, (320, 180), &["game/scene.toml"]);
}

/// fixtures/rings: two outline passes ring what two ranges of layers draw, counted in
/// whole levels (`effects/outline.wgsl`), so held exactly: on at step 40, and at step 80
/// off by their `Pass` numbers, which draw nothing.
#[test]
fn rings_round_layers_are_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("rings_round_layers_are_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    for step in [40, 80] {
        same_picture_three_ways("rings", step, (320, 180), &["game/rings.luau"]);
    }
}

#[test]
fn masks_ordered_cards_and_grouped_knights_are_the_same_picture_natively_and_in_both_web_builds() {
    let name = "masks_ordered_cards_and_grouped_knights_are_the_same_picture_natively_and_in_both_web_builds";
    if !web_allowed(name) {
        return;
    }
    // A window cut where its picture's alpha is half or more, a mask in it, the stencil
    // cut and taken away per run; cards stacked by `Order`; knights grouped.
    for step in [45, 90] {
        same_picture_three_ways("masks", step, (320, 180), &["game/round.png", "game/drift.luau"]);
    }
}

/// Draws step `step` of a fixture natively and in both web builds and requires one
/// picture. `size` is the fixture's frame and `exported` some files its export must have.
/// `name` is a fixture's folder, whose `game.toml` is played, or a project file in one.
fn same_picture_three_ways(name: &str, step: u32, size: (u32, u32), exported: &[&str]) {
    pictures_three_ways(name, step, size, exported, false);
}

#[test]
fn column_demos_match_natively_and_in_both_web_builds() {
    if !web_allowed("column_demos_match_natively_and_in_both_web_builds") {
        return;
    }
    for demo in ["bunnymark", "boids"] {
        same_picture_three_ways(
            &format!("../demos/{demo}/columns.toml"),
            360,
            (960, 540),
            &["game/columns.luau"],
        );
    }
}

/// The same for a lit 3D fixture, with the world's checksum and the draw list still the
/// same everywhere and the picture held to a bound: at most one level in any channel, on
/// at most 0.01% of its pixels. The lit pass sums light in floating point, and each GPU's
/// shader compiler orders and rounds that sum its own way (measured: fixtures/room differs
/// by one level in 2 of 518,400 pixels, in both browsers; native fast math off moves the
/// two, it does not remove them). The engine's rule: a new lit fixture is held this way,
/// everything else exactly, and the bound is never widened without the maintainers. A fixture
/// with `msaa = 4` has one more rule for WebGL2, at the pixels its resolve mixed, and one
/// that exports a `.ktx2` has a bound of its own in place of this one: see `web/bound.rs`.
fn lit_pictures_three_ways(name: &str, step: u32, size: (u32, u32), exported: &[&str]) {
    pictures_three_ways(name, step, size, exported, true);
}

fn pictures_three_ways(name: &str, step: u32, size: (u32, u32), exported: &[&str], lit: bool) {
    let game = if name.ends_with(".toml") { fixture(name) } else { fixture(name).join("game.toml") };
    pictures_of_game(name, &game, step, size, exported, lit);
}

fn pictures_of_game(name: &str, game: &Path, step: u32, size: (u32, u32), exported: &[&str], lit: bool) {
    pictures_held(name, game, step, size, exported, lit, None);
}

/// The same, and with `bloomed`, the threshold and strength of the game's `[render] bloom`,
/// each of the three pictures is also held to that bloom worked out in whole numbers on
/// the CPU over the native picture of what is under it (`bloom::whole`).
fn pictures_held(
    name: &str,
    game: &Path,
    step: u32,
    size: (u32, u32),
    exported: &[&str],
    lit: bool,
    bloomed: Option<(f32, f32)>,
) {
    let step = step.to_string();
    let folder = scratch(&format!("web_parity_{}", name.replace(['/', '.'], "_")));
    let (out, shot) = (folder.join("site"), folder.join("native.png"));

    let native = frost()
        .args(["run", "--headless", "--steps", &step, "--shot"])
        .arg(&shot)
        .arg(game)
        .env("FROST_VIEW_PROJECTION", "1")
        .output()
        .unwrap();
    assert!(native.status.success(), "{}", String::from_utf8_lossy(&native.stderr));
    let printed = String::from_utf8(native.stdout).unwrap();
    let checksum = printed.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap().to_owned();
    let (width, height, native) = rgb(&fs::read(&shot).unwrap());
    assert_eq!((width, height), size);
    // A lit fixture drawn with four samples: its picture with one, which says where the
    // resolve mixed samples (`bound`).
    let single = if lit { bound::single_sample(game, &folder, &step) } else { None };
    let whole = bloomed.map(|numbers| bloom::whole(game, &folder, &step, numbers));

    // The page replays the recorded game (`?hold=`), so a recording that is a file of its
    // own, which an export leaves out, is asked for.
    let export = frost()
        .args(["export", "web", "--recording", "--verbose"])
        .arg(game)
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let sizes = String::from_utf8(export.stdout).unwrap();
    println!("{sizes}");
    assert!(sizes.contains("a browser with WebGPU downloads "), "{sizes}");
    assert!(sizes.contains("a browser without it (WebGL2) downloads "), "{sizes}");
    for file in ["index.html", "gpu/frost_player.wasm", "gl/frost_player.js", "game/game.pack"] {
        assert!(out.join(file).is_file(), "{file} was not exported");
    }
    // Nothing the page hands a browser holds this machine's folders or its user's name.
    nameless::nameless(&out);
    // The game's own files are sealed in the pack the page fetches.
    let pack = frost_remote::Pack::open(&out.join("game/game.pack")).unwrap();
    for file in exported {
        let inside = file.strip_prefix("game/").unwrap_or(file);
        assert!(pack.read(inside).is_ok(), "{file} was not exported");
    }

    let (port, reports) = serve(out.clone());
    // Both builds are measured before either fails the test.
    let mut past = Vec::new();
    if let Some(Err(why)) =
        whole.as_deref().map(|whole| bloom::held(&format!("{name} native"), &native, whole))
    {
        past.push(why);
    }
    for backend in ["gl", "gpu"] {
        // Everything this browser downloads beside the page: its build and the game. The
        // pages here are isolated, so a game with 3D physics on threads takes its threaded
        // build: these bytes are then that build's, and say it was the one loaded.
        let threaded = out.join(format!("{backend}-threads"));
        let build = if threaded.is_dir() { threaded } else { out.join(backend) };
        let bytes = bytes_under(&build) + bytes_under(&out.join("game"));
        let url = format!(
            "http://127.0.0.1:{port}/?backend={backend}&size={width}x{height}&hold={step}&report=/report"
        );
        let _browser = Browser::open(&url, folder.join(format!("chrome-{backend}")));
        let report = reports
            .recv_timeout(Duration::from_secs(60))
            .unwrap_or_else(|_| panic!("the {backend} page never reported a picture"));
        assert_eq!(report.backend, backend, "the page loaded the build that was asked for");
        assert_eq!(
            report.download,
            format!("{bytes} of {bytes} loader"),
            "the loader's line counted every byte"
        );
        let holding = format!("frost_player: holding at step {step} checksum {checksum}");
        assert!(report.lines.lines().any(|line| line == holding), "{backend} printed:\n{}", report.lines);
        // In 3D, the page drew its meshes with the very matrix the native picture was drawn
        // with: frame.capture's view_projection, the same numbers on every backend.
        if let Some(matrix) = printed.lines().find(|line| line.starts_with("view projection: ")) {
            let web = format!("frost_player: {matrix}");
            assert!(
                report.lines.lines().any(|line| line == web),
                "{backend} drew with another matrix than\n{matrix}\nit printed:\n{}",
                report.lines
            );
        } else {
            // A 2D game held to the bound is one whose fields of text over a gradient may
            // round a level apart (`web/looks.rs`): it has no matrix to print.
            let flat = !fs::read_to_string(game).unwrap().contains("space = \"3d\"");
            assert!(
                !lit || flat,
                "a lit picture is a 3D one, and frost run printed no view projection:\n{printed}"
            );
        }

        fs::write(folder.join(format!("web-{backend}.png")), &report.png).unwrap();
        let (web_width, web_height, web) = rgb(&report.png);
        assert_eq!((web_width, web_height), (width, height), "{backend}");
        let pairs = || web.as_chunks::<3>().0.iter().zip(native.as_chunks::<3>().0);
        let differing = pairs().filter(|(a, b)| a != b).count();
        let largest = pairs().flat_map(|(a, b)| (0..3).map(move |c| a[c].abs_diff(b[c]))).max().unwrap_or(0);
        println!(
            "{name} {backend}: checksum {checksum}, {differing} of {} pixels differ from native, by at most {largest}",
            width * height
        );
        // A lit picture with KTX2 pictures in it is in the device's blocks, which each device
        // decodes its own way: it has a bound of its own (`bound::blocks_held`). So is one
        // whose models' pictures the cook made into blocks (`[pictures] models = "blocks"`).
        let in_blocks =
            std::fs::read_to_string(game).is_ok_and(|project| project.contains("models = \"blocks\""));
        let blocks = in_blocks || exported.iter().any(|file| file.ends_with(".ktx2"));
        if lit {
            let within = if blocks {
                bound::blocks_held(backend, &native, &web)
            } else {
                bound::held(backend, &native, &web, single.as_deref())
            };
            if let Err(why) = within {
                past.push(why);
            }
        } else if differing != 0 {
            past.push(format!("the {backend} picture differs from the native one"));
        }
        if let Some(Err(why)) =
            whole.as_deref().map(|whole| bloom::held(&format!("{name} {backend}"), &web, whole))
        {
            past.push(why);
        }
    }
    assert!(past.is_empty(), "{name}: {}", past.join("; "));
}

#[test]
fn a_saved_script_reaches_an_open_tab_and_a_broken_one_does_not() {
    if !web_allowed("a_saved_script_reaches_an_open_tab_and_a_broken_one_does_not") {
        return;
    }
    let folder = scratch("web_dev");
    let project = folder.join("project");
    fs::create_dir_all(&project).unwrap();
    for file in ["game.toml", "demo.toml", "demo.luau"] {
        fs::copy(fixtures().join(file), project.join(file)).unwrap();
    }
    let script = project.join("demo.luau");
    let original = fs::read_to_string(&script).unwrap();

    let mut dev = frost()
        .args(["dev", "--web", "--exit-after", "90"])
        .arg(project.join("game.toml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut told = dev.stdin.take().unwrap();
    let mut printed = BufReader::new(dev.stdout.take().unwrap());
    let mut first = String::new();
    printed.read_line(&mut first).unwrap();
    let url = first
        .trim()
        .strip_prefix("serving ")
        .unwrap_or_else(|| panic!("frost dev printed: {first}"))
        .to_owned();

    let mut browser = Browser::open(&format!("{url}?size=960x540"), folder.join("chrome"));
    let console = browser.console();
    let wait_for = |start: &str| {
        let ends = Instant::now() + Duration::from_secs(30);
        loop {
            let left = ends.saturating_duration_since(Instant::now());
            match console.recv_timeout(left) {
                Ok(line) if line.starts_with(start) => return line,
                Ok(_) => {}
                Err(_) => panic!("the tab never printed a line starting with: {start}"),
            }
        }
    };
    wait_for("frost_player: playing game.toml");
    // Let the tab's socket open and the game run a little.
    std::thread::sleep(Duration::from_millis(1500));

    let saved = Instant::now();
    fs::write(&script, original.replace("jump_speed = 620", "jump_speed = 900")).unwrap();
    let reloaded = wait_for("frost_player: reloaded demo.luau at step ");
    println!("{reloaded}, {} ms after the save", saved.elapsed().as_millis());
    let step: u64 = reloaded.rsplit(' ').next().unwrap().parse().unwrap();
    assert!(step > 30, "the game was running, and went on: {reloaded}");

    // A save that does not compile is stopped at the server: the tab hears nothing.
    fs::write(&script, "function step(dt)\n  oops(\n").unwrap();
    std::thread::sleep(Duration::from_millis(700));
    assert!(console.try_recv().is_err(), "the tab was sent nothing");
    fs::write(&script, &original).unwrap();
    wait_for("frost_player: reloaded demo.luau at step ");

    // Time, in the protocol's words on standard input: pause, single steps, slow motion.
    let step_of = |line: String| line.rsplit(' ').next().unwrap().parse::<u64>().unwrap();
    writeln!(told, r#"{{"jsonrpc":"2.0","id":1,"method":"game.time","params":{{"rate":0}}}}"#).unwrap();
    let paused = step_of(wait_for("frost_player: rate 0 at step "));
    std::thread::sleep(Duration::from_millis(500));
    writeln!(told, r#"{{"jsonrpc":"2.0","id":2,"method":"game.step","params":{{"steps":3}}}}"#).unwrap();
    let stepped = step_of(wait_for("frost_player: stepped to step "));
    assert_eq!(stepped, paused + 3, "half a second passed and only the three steps ran");
    writeln!(told, r#"{{"jsonrpc":"2.0","id":3,"method":"game.time","params":{{"rate":0.25}}}}"#).unwrap();
    assert_eq!(step_of(wait_for("frost_player: rate 0.25 at step ")), stepped);
    std::thread::sleep(Duration::from_millis(2000));
    writeln!(told, r#"{{"jsonrpc":"2.0","id":4,"method":"game.time","params":{{"rate":1}}}}"#).unwrap();
    let slow = step_of(wait_for("frost_player: rate 1 at step ")) - stepped;
    println!("two seconds at a quarter speed ran {slow} steps");
    assert!((15..=45).contains(&slow), "about 30 steps in two seconds at a quarter speed, not 120: {slow}");
    // What is not about time, or is out of range, is refused here and sent to no tab.
    writeln!(told, r#"{{"jsonrpc":"2.0","id":5,"method":"game.time","params":{{"rate":9}}}}"#).unwrap();
    writeln!(told, r#"{{"jsonrpc":"2.0","id":6,"method":"world.entities"}}"#).unwrap();

    // A saved scene is fetched by the tab and handed to its engine, which loads the game
    // again from the files as they are now: no new page, no new download of the player.
    let scene = fs::read_to_string(project.join("demo.toml")).unwrap();
    fs::write(project.join("demo.toml"), scene.replace("x = 120, y = 118", "x = 400, y = 118")).unwrap();
    wait_for("frost_player: restarted, demo.toml changed");

    drop(browser);
    dev.kill().unwrap();
    let mut rest = String::new();
    printed.read_to_string(&mut rest).unwrap();
    let mut errors = String::new();
    dev.stderr.take().unwrap().read_to_string(&mut errors).unwrap();
    dev.wait().unwrap();
    assert_eq!(rest.matches("demo.luau: sent script.reload to 1 tab").count(), 2, "{rest}");
    assert!(rest.contains("demo.toml: sent files.changed to 1 tab"), "{rest}");
    assert_eq!(rest.matches("game.time: sent to 1 tab").count(), 3, "{rest}");
    assert!(rest.contains("game.step: sent to 1 tab"), "{rest}");
    assert!(
        errors.contains("frost dev: E0413") && errors.contains("must be 0 (paused) or from 0.1 to 4."),
        "{errors}"
    );
    assert!(errors.contains("frost dev: E0516: only game.time and game.step are taken here"), "{errors}");
    assert!(
        errors.contains("frost dev: demo.luau does not load, so the tabs keep what they have.\n  E0301"),
        "{errors}"
    );
}

/// `fixtures/halftext`: the engine's own font in a picture half the size its interface is
/// designed for, each letter on whole pixels of it.
#[test]
fn text_at_half_size_is_the_same_picture_natively_and_in_both_web_builds() {
    if !web_allowed("text_at_half_size_is_the_same_picture_natively_and_in_both_web_builds") {
        return;
    }
    same_picture_three_ways("halftext", 1, (480, 270), &["game/scene.toml"]);
}
