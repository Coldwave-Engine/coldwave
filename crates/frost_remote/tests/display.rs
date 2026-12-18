//! The render scale of a 3D game (`[render] scale`, `frame.scale`): its scene is drawn
//! smaller than the frame and brought to it, its interface over that at the frame's own
//! pixels; the world, its checksum and every pick are those of the game unscaled. And its
//! quality tiers (`[tiers]`, `frame.tier`): `fixtures/tiers` asked for each of its two.

mod common;

use std::path::Path;

use common::{decode, send, unbase64};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A crate in the left half of the frame, lit by ambient light alone on black, seen by a
/// camera looking down -z; and a green box of the interface on the black of the right
/// half, its edges on odd pixels.
const SCENE: &str = r#"
[cam]
Transform = { x = 0, y = 0, z = 6 }
Camera = { fov = 40 }

[body]
Transform = { x = -2.05, y = 0.1, z = 0, sx = 2.1, sy = 2.3, sz = 1 }
Mesh = { file = "art/crate.gltf" }

[air]
Light = { kind = "ambient", color = 0xffffff, energy = 1 }

[hud]
Transform = { x = 250.5, y = 90.5 }
Screen = {}
Rect = { w = 41, h = 21, color = 0x20c040 }
"#;

const GREEN: [u8; 3] = [0x20, 0xc0, 0x40];

/// The game with `more` at the end of its project file and `script` as its one script.
fn game(more: &str, script: &str) -> Server {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let project = format!("space = \"3d\"\nscene = \"s.toml\"\nscripts = [\"main.luau\"]\nmodels = [\"art/crate.gltf\"]\n\n[window]\nsize = [320, 180]\nbackground = 0x000000\n{more}");
    let files = [
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("main.luau".to_owned(), script.as_bytes().to_vec()),
        ("art/crate.gltf".to_owned(), std::fs::read(fixtures.join("lens/art/crate.gltf")).unwrap()),
    ];
    Server::new(Session::from_files(Path::new("game.toml"), files).unwrap(), Dialect::Protocol, Trust::Write)
}

fn ask(server: &mut Server, method: &str, params: Value) -> Value {
    let answer =
        send(server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string());
    assert!(answer.get("error").is_none(), "{method}: {answer}");
    answer["result"].clone()
}

fn picture(server: &mut Server, params: Value) -> (u32, u32, Vec<u8>) {
    decode(&unbase64(ask(server, "frame.capture", params)["png"].as_str().unwrap()))
}

/// Counts its steps, and keeps what a ray through the pointer and a point of the world come
/// to: the frame's own units, at any scale.
const COUNTS: &str = "function step(dt)\n  state.n = (state.n or 0) + 1\n  local cam = find(\"cam\")\n  state.ray = { screen.ray(cam, 0.25, -0.5) }\n  state.at = { screen.project(cam, -2, 0.5, 0) }\nend\n";
/// Asks for half the scale in its second step and for the frame's own in its fourth.
const ASKS: &str = "function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 2 then frame.scale(0.5) end\n  if state.n == 4 then frame.scale(1) end\nend\n";

#[test]
fn a_scaled_scene_is_half_the_pixels_under_an_interface_at_the_frame_s_and_the_game_is_the_same() {
    let mut plain = game("", COUNTS);
    let first = send(&mut plain, &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture"}).to_string());
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let mut scaled = game("\n[render]\nscale = 0.5\n", COUNTS);
    assert_eq!(
        ask(&mut plain, "game.info", json!({}))["display"],
        json!({"fps": 0, "scale": 1.0, "tier": null})
    );
    assert_eq!(
        ask(&mut scaled, "game.info", json!({}))["display"],
        json!({"fps": 0, "scale": 0.5, "tier": null})
    );
    for server in [&mut plain, &mut scaled] {
        ask(server, "game.step", json!({"steps": 2}));
    }
    let (w, h, whole) = picture(&mut plain, json!({}));
    let (_, _, half) = picture(&mut scaled, json!({}));
    assert_eq!((w, h), (320, 180), "a picture is the frame's size at any scale");
    let rgb = |rgba: &[u8], x: u32, y: u32| {
        let at = ((y * w + x) * 4) as usize;
        [rgba[at], rgba[at + 1], rgba[at + 2]]
    };

    // The scene's own target is half the frame each way; the unscaled game has none.
    let (tw, th, _) = picture(&mut scaled, json!({"target": "frame.scaled"}));
    assert_eq!((tw, th), (160, 90));
    let none = send(
        &mut plain,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture", "params": {"target": "frame.scaled"}})
            .to_string(),
    );
    assert!(none.get("error").is_some(), "a game at scale 1 draws through its own graph: {none}");

    // The interface: its box is from x 230 to 270 and y 79 to 99, every pixel of it its
    // colour and every pixel round it the black behind, at both scales alike: a sharp edge.
    for picture in [&whole, &half] {
        for y in 75..=103 {
            for x in 226..=274 {
                let inside = (230..=270).contains(&x) && (79..=99).contains(&y);
                assert_eq!(rgb(picture, x, y), if inside { GREEN } else { [0, 0, 0] }, "at {x}, {y}");
            }
        }
    }
    // The scene: the crate is drawn in both, and its edges, which fall between the smaller
    // pixels, are smoothed up: where the pictures differ is along the crate, never the box.
    let lit = |rgba: &[u8]| {
        let all = (0..h).flat_map(|y| (0..200).map(move |x| (x, y)));
        all.filter(|(x, y)| rgb(rgba, *x, *y) != [0, 0, 0]).collect::<Vec<(u32, u32)>>()
    };
    let (lit_whole, lit_half) = (lit(&whole), lit(&half));
    assert!(lit_whole.len() > 2000 && lit_half.len() > 2000, "the crate is drawn in both");
    let differ: Vec<(u32, u32)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|(x, y)| rgb(&whole, *x, *y) != rgb(&half, *x, *y))
        .collect();
    assert!(
        differ.len() > 50,
        "a scene edge drawn at half the pixels is not the edge at all of them: {}",
        differ.len()
    );
    assert!(differ.iter().all(|(x, _)| *x < 200), "only the scene differs");
    // An edge of the crate at the frame's pixels is one step from black to lit; from half
    // of them it passes through a pixel between the two.
    let span = |of: fn(&(u32, u32)) -> u32| {
        (lit_whole.iter().map(of).min().unwrap() + lit_whole.iter().map(of).max().unwrap()) / 2
    };
    let (middle, row) = (span(|at| at.0), span(|at| at.1));
    let steps = |rgba: &[u8]| {
        let lit = rgb(rgba, middle, row);
        (0..200).filter(|x| rgb(rgba, *x, row) != lit && rgb(rgba, *x, row) != [0, 0, 0]).count()
    };
    assert!(steps(&half) > steps(&whole), "{} against {}", steps(&half), steps(&whole));

    // The game is the same game: its world, and what is picked at any pixel.
    let sum = |server: &mut Server| ask(server, "game.info", json!({}))["checksum"].clone();
    assert_eq!(sum(&mut plain), sum(&mut scaled), "the scale is no part of the world");
    for (x, y) in [(middle, row), (middle + 9, row - 7), (250, 90), (300, 20), differ[0]] {
        let at = |server: &mut Server| ask(server, "frame.at", json!({"x": x, "y": y}));
        assert_eq!(at(&mut plain), at(&mut scaled), "what is at {x}, {y} is asked in the frame's pixels");
    }
    assert_eq!(ask(&mut plain, "frame.at", json!({"x": middle, "y": row}))["drawn"]["name"], "body");
    let (view, small) = (ask(&mut plain, "frame.view", json!({})), ask(&mut scaled, "frame.view", json!({})));
    for same in ["view", "view_projection", "width", "height"] {
        assert_eq!(view[same], small[same], "{same}: the frame the game sees is the frame");
    }
    assert_eq!(
        small["passes"],
        json!(["meshes", "frame.scale", "layers"]),
        "and the passes say what is drawn"
    );

    // Asked by a script while the game runs: the same pictures, step for step, and the
    // frame's own pixels again, byte for byte, once it asks for 1.
    let mut asks = game("", ASKS);
    ask(&mut asks, "game.step", json!({"steps": 1}));
    assert_eq!(picture(&mut asks, json!({})).2, whole, "before it asks");
    ask(&mut asks, "game.step", json!({"steps": 1}));
    assert_eq!(ask(&mut asks, "game.info", json!({}))["display"]["scale"], 0.5);
    assert_eq!(
        picture(&mut asks, json!({})).2,
        half,
        "the project file's scale and a script's draw one picture"
    );
    ask(&mut asks, "game.step", json!({"steps": 2}));
    assert_eq!(picture(&mut asks, json!({})).2, whole, "and scale 1 is the game as it always was");
    assert_eq!(ask(&mut asks, "game.info", json!({}))["display"]["scale"], 1.0);
    // What the profiler says of its frames names the cap and the scale they were drawn at.
    let summary = ask(&mut scaled, "profile.summary", json!({}));
    assert_eq!(summary["display"], json!({"fps": 0, "scale": 0.5, "tier": null}), "{summary}");
}

#[test]
fn a_2d_game_is_drawn_as_ever_at_any_scale() {
    let files = |more: &str| {
        [
            (
                "game.toml".to_owned(),
                format!("scene = \"s.toml\"\n[window]\nsize = [64, 36]\n{more}").into_bytes(),
            ),
            (
                "s.toml".to_owned(),
                b"[box]\nTransform = { x = 21.5, y = 18.5 }\nRect = { w = 11, h = 7, color = 0xf2364b }\n"
                    .to_vec(),
            ),
        ]
    };
    let load = |more: &str| Session::from_files(Path::new("game.toml"), files(more)).unwrap();
    let (mut plain, mut scaled) = (load(""), load("[render]\nscale = 0.5\n"));
    let whole = match plain.pixels() {
        Ok(pixels) => pixels,
        Err(error) if error.to_string().starts_with("E0201") => {
            println!("SKIPPED: this machine has no graphics adapter");
            return;
        }
        Err(error) => panic!("{error}"),
    };
    assert_eq!(scaled.displayed().scale, 0.5, "the game asks for it");
    assert_eq!(
        scaled.pixels().unwrap(),
        whole,
        "and a 2D game's layers are its whole picture: nothing is scaled"
    );
    assert_eq!(plain.checksum(), scaled.checksum());
}

#[test]
fn a_cap_or_a_scale_that_is_none_is_refused_in_the_project_file_with_a_sentence() {
    let refused = |more: &str| {
        let files = [
            ("game.toml".to_owned(), format!("scene = \"s.toml\"\n{more}").into_bytes()),
            ("s.toml".to_owned(), b"[box]\nTransform = {}\n".to_vec()),
        ];
        Session::from_files(Path::new("game.toml"), files).err().expect("refused").to_string()
    };
    let said = refused("[render]\nscale = 0.25\n");
    assert!(
        said.contains("`render.scale`") && said.contains("from 0.5") && said.contains("is 0.25"),
        "{said}"
    );
    let said = refused("[render]\nscale = 1.5\n");
    assert!(said.contains("`render.scale`") && said.contains("to 1"), "{said}");
    let said = refused("[window]\nfps = 241\n");
    assert!(said.contains("`window.fps`") && said.contains("from 0 to 240"), "{said}");
    let said = refused("[window]\nvsync = 1\n");
    assert!(said.contains("`window.vsync`") && said.contains("true or false"), "{said}");
}

/// A player's choice is a save (`docs/display.md`): the game keeps what was chosen in a
/// slot and asks for it when it next starts. The engine keeps no settings of its own.
#[test]
fn a_cap_and_a_scale_a_player_chose_are_kept_in_a_save_and_asked_again_at_the_next_start() {
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost-display-saves-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let script = r#"
function step(dt)
    if not state.asked then
        local kept = save.get("settings")
        if kept then frame.fps(kept.fps) frame.scale(kept.scale) end
        state.asked = true
    end
    if input.just_pressed("saver") then
        frame.fps(30)
        frame.scale(0.75)
        save.set("settings", { fps = frame.fps(), scale = frame.scale() })
    end
end
"#;
    let start = || {
        let project = "scene = \"s.toml\"\nscripts = [\"k.luau\"]\n[input]\nactions = [\"saver\"]\n";
        let files = [("game.toml", project), ("s.toml", ""), ("k.luau", script)];
        let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
        let place = |_: Option<&str>, _| Some(frost_platform::SavePlace::folder(folder.clone()));
        Session::from_files_keeping(Path::new("game.toml"), files, place).unwrap()
    };
    let mut first = start();
    first.step().unwrap();
    assert_eq!(first.displayed(), frost_core::Display::default(), "a first start: the project file's");
    let saver = first.action("saver").unwrap();
    first.set_input(frost_core::PlayerId(0), saver, 1.0);
    first.step().unwrap();
    let chosen = frost_core::Display { fps: 30, scale: 0.75, tier: 0 };
    assert_eq!(first.displayed(), chosen);
    first.settle_saves();
    assert_eq!(std::fs::read_to_string(folder.join("settings.toml")).unwrap(), "fps = 30\nscale = 0.75\n");
    drop(first);
    let mut next = start();
    assert_eq!(next.displayed(), frost_core::Display::default(), "until the game asks");
    next.step().unwrap();
    assert_eq!(next.displayed(), chosen, "the next start asks for what the player chose");
    let _ = std::fs::remove_dir_all(&folder);
}

/// `fixtures/tiers` asks for its tier "low" after 20 steps and for "high", which writes
/// nothing, after 40.
#[test]
fn a_tier_is_drawn_through_the_graph_its_keys_make_and_put_back_with_a_moment() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tiers/game.toml");
    let mut server = Server::new(Session::load(&fixture).unwrap(), Dialect::Protocol, Trust::Write);
    let first = send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": "frame.capture"}).to_string());
    if first["error"]["message"].as_str().is_some_and(|said| said.starts_with("E0201")) {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    let passes = |server: &mut Server| -> Vec<String> {
        let passes = ask(server, "render.passes", json!({}))["passes"].clone();
        passes.as_array().unwrap().iter().map(|pass| pass["name"].as_str().unwrap().to_owned()).collect()
    };
    let has = |names: &[String], name: &str| names.iter().any(|pass| pass == name);
    ask(&mut server, "game.step", json!({"steps": 10}));
    assert_eq!(
        ask(&mut server, "game.info", json!({}))["display"],
        json!({"fps": 0, "scale": 1.0, "tier": null})
    );
    let written = picture(&mut server, json!({}));
    let own = passes(&mut server);
    assert!(has(&own, "ao_occlude") && has(&own, "bloom") && !has(&own, "frame.scale"), "{own:?}");
    let moment = ask(&mut server, "game.snapshot", json!({}))["id"].clone();

    ask(&mut server, "game.step", json!({"steps": 20}));
    assert_eq!(
        ask(&mut server, "game.info", json!({}))["display"],
        json!({"fps": 30, "scale": 0.5, "tier": "low"})
    );
    let low = picture(&mut server, json!({}));
    let lower = passes(&mut server);
    assert!(
        !has(&lower, "ao_occlude") && !has(&lower, "bloom") && has(&lower, "frame.scale"),
        "no occlusion, no bloom, and a scaled scene: {lower:?}"
    );
    assert_eq!((low.0, low.1), (written.0, written.1), "a picture is the frame's size in any tier");
    assert!(low.2 != written.2, "the tier's picture is another");
    let summary = ask(&mut server, "profile.summary", json!({}));
    assert_eq!(summary["display"]["tier"], json!("low"), "{summary}");

    // A moment put back is drawn as it was asked to be then: in no tier.
    ask(&mut server, "game.restore", json!({"id": moment}));
    assert_eq!(ask(&mut server, "game.info", json!({}))["display"]["tier"], json!(null));
    assert!(picture(&mut server, json!({})).2 == written.2, "and its picture is that moment's");

    // A tier that writes nothing is the file as written: the same bytes as before any.
    ask(&mut server, "game.step", json!({"steps": 40}));
    assert_eq!(
        ask(&mut server, "game.info", json!({}))["display"],
        json!({"fps": 0, "scale": 1.0, "tier": "high"})
    );
    assert_eq!(passes(&mut server), own);
    assert!(picture(&mut server, json!({})).2 == written.2, "the file's own picture again");
}

#[test]
fn a_tier_the_file_has_not_is_an_error_that_lists_those_it_has() {
    let asks = "function step(dt)\n  frame.tier(\"medium\")\nend\n";
    let mut server = game("\n[tiers.low]\nscale = 0.5\n\n[tiers.high]\n", asks);
    let answer = send(
        &mut server,
        &json!({"jsonrpc": "2.0", "id": 1, "method": "game.step", "params": {"steps": 1}}).to_string(),
    );
    let said = answer["error"]["message"].as_str().unwrap_or_default();
    assert!(
        said.contains("needs a tier of the project file's `[tiers]` (high, low); this is \"medium\""),
        "{answer}"
    );
}
