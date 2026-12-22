//! Sprites and text through a session: the pictures a game names are loaded, drawn,
//! replaced when their file changes, and refused when they cannot be shown. Tests that
//! draw skip themselves on a machine with no graphics adapter.

mod common;

use std::path::Path;

use common::{decode, fixtures, no_adapter, send};
use frost_remote::{Changed, Dialect, RemoteError, Server, Session, Trust};
use serde_json::{json, Value};

/// A PNG file of `width` by `height` RGBA pixels.
fn png_file(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().unwrap().write_image_data(rgba).unwrap();
    file
}

/// The frame as it is now: width, height and RGBA pixels. `None`, after saying so, on a
/// machine with no graphics adapter.
fn frame(test: &str, session: &mut Session) -> Option<(u32, u32, Vec<u8>)> {
    match session.capture() {
        Ok(frame) => Some(decode(&frame.png)),
        Err(error) if no_adapter(test, &json!(error.code())) => None,
        Err(error) => panic!("{error}"),
    }
}

/// The pixel at `x`, `y` in world units of a frame with one unit to a pixel, y up.
fn pixel((width, height, rgba): &(u32, u32, Vec<u8>), x: u32, y: u32) -> [u8; 4] {
    let at = (((height - 1 - y) * width + x) * 4) as usize;
    [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
}

const BACKGROUND: [u8; 4] = [0x15, 0x17, 0x1c, 255];
const RED: [u8; 4] = [0xf2, 0x36, 0x4b, 255];
const SAND: [u8; 4] = [0xd9, 0xb9, 0x8a, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

#[test]
fn the_sprites_fixture_draws_pictures_parts_mirrors_tints_and_text() {
    let game = fixtures().join("../sprites/game.toml");
    let mut session = Session::load(&game).unwrap();
    let files: Vec<_> = session.files().iter().map(|file| file.file_name().unwrap().to_owned()).collect();
    assert_eq!(files, ["game.toml", "scene.toml", "walk.luau", "walker.png"]);
    assert_eq!(session.script_file(&game.with_file_name("walk.luau")), Some("walk.luau"));
    assert_eq!(session.script_file(&game.with_file_name("walker.png")), None);
    for _ in 0..150 {
        session.step_recorded().unwrap();
    }
    let test = "the_sprites_fixture_draws_pictures_parts_mirrors_tints_and_text";
    let Some(shot) = frame(test, &mut session) else { return };
    assert_eq!((shot.0, shot.1), (480, 270));

    // The sheet at eight times its size: its top-left corner is at 40, 160, and each
    // image pixel is an 8 by 8 square.
    assert_eq!(pixel(&shot, 44, 156), BACKGROUND, "a clear pixel shows what is behind");
    assert_eq!(pixel(&shot, 60, 156), RED, "the hat");
    assert_eq!((pixel(&shot, 57, 143), pixel(&shot, 63, 137)), (WHITE, WHITE), "an eye, corner to corner");
    assert_eq!(pixel(&shot, 68, 140), SAND);
    // The whole sheet at its own size: the same eye is one pixel, at 18, 151.
    assert_eq!(pixel(&shot, 18, 151), WHITE);
    // The second frame has its eye on the left. Mirrored, it is on the right.
    assert_eq!((pixel(&shot, 228, 140), pixel(&shot, 252, 140)), (SAND, WHITE));
    // Upside down: the feet row is at the top and the eye row below the middle.
    assert_eq!((pixel(&shot, 308, 116), pixel(&shot, 292, 156)), (WHITE, [0x5d, 0x61, 0x6b, 255]));
    // Tinted: red times 0x6fb3ff, channel by channel.
    assert_eq!(pixel(&shot, 388, 156), [105, 38, 75, 255]);
    // Layers: the rectangle covers the tinted sprite's corner, and the text is over it.
    assert_eq!(pixel(&shot, 402, 100), [0x23, 0x26, 0x2e, 255]);

    // "step 150", right-aligned to x = 472 at size 2: the top row of the last 0 is
    // clear, lit, lit, lit, clear, each font pixel two units square.
    let top: Vec<_> = (0..5).map(|column| pixel(&shot, 462 + column * 2 + 1, 27)).collect();
    assert_eq!(top, [BACKGROUND, RED, RED, RED, BACKGROUND]);
    assert_eq!(pixel(&shot, 473, 27), BACKGROUND, "nothing right of the anchor");
    // The script moves the walker and swaps its frame: 150 steps is x = 340, frame 0.
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let walker =
        send(&mut server, r#"{"jsonrpc":"2.0","id":1,"method":"world.get","params":{"entity":"walker"}}"#);
    let walker = &walker["result"]["components"];
    assert_eq!(walker["Transform"]["x"], 340.0);
    assert_eq!(walker["Sprite"]["image"], "walker.png");
    assert_eq!(walker["Sprite"]["src_x"], 0);
    let counter =
        send(&mut server, r#"{"jsonrpc":"2.0","id":2,"method":"world.get","params":{"entity":"counter"}}"#);
    assert_eq!(counter["result"]["components"]["Text"]["text"], "step 150");
}

/// A game of one 10 by 10 sprite that fills a 10 by 10 frame with `dot.png`.
fn dot_game(project_more: &str, dot: Vec<u8>) -> Vec<(String, Vec<u8>)> {
    let project = format!("scene = \"s.toml\"\n{project_more}\n[window]\nsize = [10, 10]\n");
    let scene = "[dot]\nTransform = { x = 5, y = 5 }\nSprite = { image = \"dot.png\", w = 10, h = 10 }\n";
    vec![("game.toml".into(), project.into()), ("s.toml".into(), scene.into()), ("dot.png".into(), dot)]
}

#[test]
fn opacity_lets_what_is_behind_show_through_and_none_of_it_hides_the_entity() {
    let test = "opacity_lets_what_is_behind_show_through_and_none_of_it_hides_the_entity";
    let project =
        "scene = \"s.toml\"\nscripts = [\"fade.luau\"]\n[window]\nsize = [10, 10]\nbackground = 0x000000\n";
    // A white square at half opacity over black, and a script that hides it at step 2.
    let scene =
        "[veil]\nTransform = { x = 5, y = 5 }\nRect = { w = 10, h = 10 }\nOpacity = { alpha = 0.5 }\n";
    let script = "state.n = 0\nfunction step(dt)\n  state.n += 1\n  if state.n == 2 then set(find(\"veil\"), \"Opacity\", \"alpha\", 0) end\nend\n";
    let files = [("game.toml", project), ("s.toml", scene), ("fade.luau", script)];
    let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
    let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    let Some(shot) = frame(test, &mut session) else { return };
    let grey = pixel(&shot, 5, 5);
    assert!(
        (127..=129).contains(&grey[0]) && grey[0] == grey[1] && grey[1] == grey[2],
        "half of white: {grey:?}"
    );
    session.step().unwrap();
    let shot = frame(test, &mut session).unwrap();
    assert_eq!(pixel(&shot, 5, 5), [0, 0, 0, 255], "hidden: the background");
}

#[test]
fn a_changed_picture_is_shown_without_a_restart_and_a_broken_one_is_refused() {
    let test = "a_changed_picture_is_shown_without_a_restart_and_a_broken_one_is_refused";
    let red = png_file(1, 1, &RED);
    let mut session = Session::from_files(Path::new("game.toml"), dot_game("", red)).unwrap();
    session.step().unwrap();
    let Some(shot) = frame(test, &mut session) else { return };
    assert_eq!(pixel(&shot, 5, 5), RED);

    session.put_file("dot.png", png_file(1, 1, &SAND));
    let changed = session.file_changed(Path::new("dot.png"), std::time::SystemTime::now());
    assert_eq!(changed, Ok(Changed::Redrawn("dot.png".to_owned())));
    assert_eq!(session.steps(), 1, "the game went on from where it was");
    assert_eq!(pixel(&frame(test, &mut session).unwrap(), 5, 5), SAND);

    session.put_file("dot.png", "not a picture");
    let refused = session.file_changed(Path::new("dot.png"), std::time::SystemTime::now()).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "E0409: dot.png cannot be shown as a picture: it is not a PNG file. Save it again as a PNG file."
    );
    assert_eq!(pixel(&frame(test, &mut session).unwrap(), 5, 5), SAND, "the picture it had is kept");
}

#[test]
fn pictures_that_are_missing_bad_or_not_loaded_are_errors_that_name_the_file() {
    let load =
        |more: &str, dot: &[u8]| Session::from_files(Path::new("game.toml"), dot_game(more, dot.to_vec()));
    let bad = load("", b"GIF89a").err().unwrap();
    assert_eq!((bad.code(), bad.file()), ("E0409", Some(Path::new("dot.png"))));
    let listed = load("images = [\"gone.png\"]", &png_file(1, 1, &RED)).err().unwrap();
    assert!(matches!(&listed, RemoteError::Read { path, .. } if path == Path::new("gone.png")), "{listed}");
    assert_eq!(listed.code(), "E0401");

    // A sprite may be given a picture only if it was loaded: named in the scene, or
    // listed under `images`.
    let session = load("images = [\"dot.png\", \"dot.png\"]", &png_file(1, 1, &RED)).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let mut call = |method: &str, params: Value| {
        send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    };
    let set = |value: &str| json!({"entity": "dot", "component": "Sprite", "field": "image", "value": value});
    call("world.set", set("other.png"));
    let refused = call("game.step", json!({}));
    assert_eq!(refused["error"]["data"]["code"], "E0420");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.starts_with("E0420: the sprite of entity e0.0 names the picture \"other.png\", which was not loaded with the game. Loaded: dot.png."), "{message}");
    call("world.set", set(""));
    assert_eq!(call("game.step", json!({}))["result"]["step"], 2, "no picture is not an error");
}

#[test]
fn a_bare_scene_names_its_pictures_from_its_own_folder_wherever_it_is_run_from() {
    // The scene is in a folder that is not the current one, with its tileset beside it.
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("frost_remote_bare_scene_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("art")).unwrap();
    std::fs::write(folder.join("art/tiles.png"), png_file(2, 1, &[RED, RED].concat())).unwrap();
    let scene = folder.join("level.toml");
    let text = "[ground]\nTransform = {}\nTilemap = { image = \"art/tiles.png\", tile = 1, legend = \"#\", rows = \"##\" }\n\n[dot]\nTransform = {}\nSprite = { image = \"art/tiles.png\" }\n";
    std::fs::write(&scene, text).unwrap();

    let session = Session::load(&scene).unwrap();
    assert_eq!(session.files(), [scene.clone(), folder.join("art/tiles.png")]);
    let (problems, _) = Session::check(&scene);
    assert_eq!(problems, [], "and a check agrees");

    // A picture that is not there is said from that folder, and the advice says which.
    std::fs::remove_file(folder.join("art/tiles.png")).unwrap();
    let gone = Session::load(&scene).err().unwrap();
    assert_eq!((gone.code(), gone.file()), ("E0401", Some(folder.join("art/tiles.png").as_path())));
    assert!(
        gone.to_string().ends_with("inside a project file or a scene, to the project file's folder, or to the scene's own folder when the scene is run with no project."),
        "{gone}"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn the_project_s_filter_decides_how_a_stretched_picture_is_sampled() {
    let test = "the_project_s_filter_decides_how_a_stretched_picture_is_sampled";
    // Black beside white, stretched over ten pixels.
    let halves = png_file(2, 1, &[0, 0, 0, 255, 255, 255, 255, 255]);
    let row = |filter: &str| {
        let more = format!("[window]\nfilter = \"{filter}\"");
        // The table is closed again by the helper's own [window] lines, so write them here.
        let project = format!("scene = \"s.toml\"\n{more}\nsize = [10, 10]\n");
        let mut files = dot_game("", halves.clone());
        files[0].1 = project.into();
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        frame(test, &mut session).map(|shot| (0..10).map(|x| pixel(&shot, x, 5)[0]).collect::<Vec<u8>>())
    };
    let Some(nearest) = row("nearest") else { return };
    assert_eq!(nearest, [0, 0, 0, 0, 0, 255, 255, 255, 255, 255]);
    let linear = row("linear").unwrap();
    assert!(linear.windows(2).all(|pair| pair[0] <= pair[1]), "{linear:?}");
    assert!(
        (100..=155).contains(&linear[4]) || (100..=155).contains(&linear[5]),
        "a blend in the middle: {linear:?}"
    );
    assert_eq!((linear[0], linear[9]), (0, 255));
}

#[test]
fn a_check_lists_every_problem_loading_would_stop_at_and_the_running_game_is_untouched() {
    let project = "scene = \"s.toml\"\nscripts = [\"rules.luau\", \"idle.luau\"]\nimages = [\"extra.png\"]\n[input]\nactions = [\"jump\"]\n[input.keys]\njump = \"Spacebar\"\n";
    let scene = "[dot]\nTransform = { x = 5, y = 5 }\nSprite = { image = \"dot.png\", w = 10, h = 10 }\n";
    let good = png_file(1, 1, &RED);
    let texts = [
        ("game/game.toml", project),
        ("s.toml", scene),
        ("rules.luau", "function step(dt) end"),
        ("idle.luau", "local x = 1"),
    ];
    let mut files: Vec<_> =
        texts.iter().map(|(name, text)| (name.to_string(), text.as_bytes().to_vec())).collect();
    files.extend([("dot.png".to_owned(), good.clone()), ("extra.png".to_owned(), good)]);
    let session = Session::from_files(Path::new("game/game.toml"), files).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let check = |server: &mut Server| {
        let reply = send(server, r#"{"jsonrpc":"2.0","id":1,"method":"game.check"}"#);
        let found = &reply["result"];
        let lines: Vec<String> = found["problems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|problem| {
                let message = problem["message"].as_str().unwrap();
                assert!(message.contains(problem["code"].as_str().unwrap()), "{message}");
                format!(
                    "{} {} {} {}",
                    problem["severity"].as_str().unwrap(),
                    problem["code"].as_str().unwrap(),
                    problem["file"],
                    problem["line"]
                )
            })
            .collect();
        (found["errors"].as_u64().unwrap(), found["warnings"].as_u64().unwrap(), lines)
    };

    // It loads, and still has a key that is no key and a script that does nothing.
    let (errors, warnings, lines) = check(&mut server);
    assert_eq!((errors, warnings), (1, 1));
    // A file is named as the project names it, from the project file's folder, and never
    // with the separator of the system the engine runs on.
    assert_eq!(lines, ["error E0602 \"game.toml\" 7", "warning W0308 \"idle.luau\" null"]);

    // Its files go bad while it runs. Every one is named, not only the first.
    let session = server.session();
    session.put_file("rules.luau", "function step(dt)\n  local x = = 1\nend");
    session.put_file("dot.png", "not a picture");
    session.put_file("extra.png", "GIF89a");
    let (errors, warnings, lines) = check(&mut server);
    assert_eq!((errors, warnings), (4, 1));
    assert_eq!(
        lines,
        [
            "error E0301 \"rules.luau\" 2",
            "error E0409 \"extra.png\" null",
            "error E0409 \"dot.png\" null",
            "error E0602 \"game.toml\" 7",
            "warning W0308 \"idle.luau\" null",
        ]
    );
    // The game that is running was not loaded again: it steps on with what it had.
    let stepped = send(&mut server, r#"{"jsonrpc":"2.0","id":2,"method":"game.info"}"#);
    assert_eq!(stepped["result"]["step"], 0);
    assert_eq!(stepped["result"]["warnings"].as_array().unwrap().len(), 1);

    // A project file that cannot be read at all is the one problem there is to find.
    server.session().put_file("game/game.toml", "scene = \"s.toml\"\nscript = []\n");
    let (errors, _, lines) = check(&mut server);
    assert_eq!((errors, lines), (1, vec!["error E0404 \"game.toml\" 2".to_owned()]));
    // A scene that does not load does not hide a script that does not compile.
    server.session().put_file("game/game.toml", project);
    server.session().put_file("s.toml", "[dot]\nGhost = {}\n");
    let (_, _, lines) = check(&mut server);
    assert_eq!(lines[..2], ["error E0103 \"s.toml\" 2", "error E0301 \"rules.luau\" 2"], "{lines:?}");
}

#[test]
fn a_picture_named_late_is_still_refused_in_the_step_that_names_it() {
    // Steps that write no picture name are not checked again; the one that does is,
    // whether it writes a sprite's name or makes a new sprite with one.
    for late in [
        "set(find(\"dot\"), \"Sprite\", \"image\", \"gone.png\")",
        "spawn({ Transform = {}, Sprite = { image = \"gone.png\" } })",
    ] {
        let script = format!(
            "state.n = 0\nfunction step(dt)\n  state.n += 1\n  if state.n == 5 then {late} end\nend\n"
        );
        let mut files = dot_game("scripts = [\"late.luau\"]", png_file(1, 1, &RED));
        files.push(("late.luau".to_owned(), script.into_bytes()));
        let mut session = Session::from_files(Path::new("game.toml"), files).unwrap();
        for _ in 0..4 {
            session.step().unwrap();
        }
        let refused = session.step().unwrap_err();
        assert_eq!(refused.code(), "E0420", "{late}: {refused}");
    }
}

/// A game of a picture 30 by 18, its sides no whole number of 4 pixels: `sprite` the
/// fields of its `Sprite` after its image, `more` more of the scene, `pictures` the
/// project's `[pictures]` lines.
fn odd_game(sprite: &str, more: &str, pictures: &str) -> Vec<(String, Vec<u8>)> {
    // Eight levels a pixel across and down: a picture drawn a pixel aside is seen.
    let rgba: Vec<u8> =
        (0..30 * 18).flat_map(|at| [(at % 30 * 8) as u8, (at / 30 * 12) as u8, 90, 255]).collect();
    let project = format!(
        "scene = \"s.toml\"\n[pictures]\n{pictures}\n[window]\nsize = [40, 24]\nfilter = \"linear\"\n"
    );
    let scene = format!(
        "[odd]\nTransform = {{ x = 20, y = 12 }}\nSprite = {{ image = \"odd.png\"{sprite} }}\n{more}"
    );
    vec![
        ("game.toml".into(), project.into()),
        ("s.toml".into(), scene.into()),
        ("odd.png".into(), png_file(30, 18, &rgba)),
    ]
}

#[test]
fn a_picture_of_no_whole_blocks_is_held_in_blocks_and_drawn_as_its_pixels_are() {
    let test = "a_picture_of_no_whole_blocks_is_held_in_blocks_and_drawn_as_its_pixels_are";
    let tileset = "\n[map]\nTransform = { x = 0, y = 0 }\nTilemap = { image = \"odd.png\", tile = 10, tile_h = 6, legend = \"abcdef\", rows = \"fa\\n\" }\n";
    for (sprite, more) in
        [("", ""), (", src_x = 15, src_y = 9, w = 30, h = 18, flip_x = true", ""), ("", tileset)]
    {
        let shot = |pictures: &str| {
            let mut session =
                Session::from_files(Path::new("game.toml"), odd_game(sprite, more, pictures)).unwrap();
            let held = session.pictures()[0].clone();
            frame(test, &mut session).map(|shot| (held, shot))
        };
        let Some((plain, pixels)) = shot("sprites = \"plain\"") else { return };
        let (blocks, drawn) = shot("ktx2 = [\"odd.png\"]").unwrap();
        assert!(!plain.in_blocks() && blocks.in_blocks(), "{sprite}");
        assert_eq!((blocks.width, blocks.height, blocks.gpu_bytes()), (30, 18, 8 * 5 * 16), "its own size");
        // Blocks move a painted picture a few levels; a pixel aside would be eight or more,
        // and what is past the picture is the frame's background on every side.
        let worst = pixels.2.iter().zip(&drawn.2).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(worst <= 5, "{sprite}{more}: a channel {worst} levels from the picture's pixels");
    }
}

#[test]
fn a_repeat_past_a_side_held_in_blocks_that_run_past_it_is_refused_on_every_device() {
    let repeated = |sprite: &str, pictures: &str| {
        Session::from_files(Path::new("game.toml"), odd_game(sprite, "Repeat = {}\n", pictures))
            .map(|_| ())
            .map_err(|error| error.to_string())
    };
    // Past its 30 pixels across, or its 18 down, where blocks hold its edge again.
    for sprite in [", src_w = 60", ", src_x = -4", ", src_y = 2, src_h = 18"] {
        let said = repeated(sprite, "ktx2 = [\"odd.png\"]").expect_err(sprite);
        assert!(said.starts_with("E0557: ") && said.contains("plain = [\"odd.png\"]"), "{said}");
    }
    // Inside the picture nothing is past it, and its pixels repeat as ever.
    assert_eq!(repeated(", src_x = 4, src_w = 20, src_h = 18", "ktx2 = [\"odd.png\"]"), Ok(()));
    assert_eq!(repeated(", src_w = 60", "sprites = \"plain\""), Ok(()));
    assert_eq!(repeated(", src_w = 60", "sprites = \"blocks\"\nplain = [\"odd.png\"]"), Ok(()));
    // Asked for in blocks, a picture a scene repeats past such a side is held as its pixels
    // by the load, and said so; one repeated inside it goes into blocks. With `sprites` left
    // out a picture this small is not asked for in blocks at all.
    let held = |sprite: &str, pictures: &str| {
        let files = odd_game(sprite, "Repeat = {}\n", pictures);
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let picture = session.pictures().iter().find(|picture| picture.name == "odd.png").cloned().unwrap();
        (picture.in_blocks(), picture.kept, session.pictures_chosen().blocks_for("odd.png").is_some())
    };
    let asked = "sprites = \"blocks\"";
    assert_eq!(held(", src_w = 60", asked), (false, Some("repeat"), false), "an export ships its pixels too");
    assert_eq!(held(", src_x = 4, src_w = 20, src_h = 18", asked), (true, None, true));
    assert_eq!(held(", src_x = 4, src_w = 20, src_h = 18", ""), (false, None, false));
}

#[test]
fn a_sprite_s_ktx2_picture_is_held_as_its_blocks_whatever_sprites_says() {
    let crate_ktx2 = std::fs::read(fixtures().join("../packed/art/crate.ktx2")).unwrap();
    for pictures in ["", "sprites = \"plain\""] {
        let files = vec![
            ("game.toml".into(), format!("scene = \"s.toml\"\n[pictures]\n{pictures}\n").into_bytes()),
            (
                "s.toml".into(),
                b"[box]\nTransform = { x = 0, y = 0 }\nSprite = { image = \"crate.ktx2\" }\n".to_vec(),
            ),
            ("crate.ktx2".into(), crate_ktx2.clone()),
        ];
        let session = Session::from_files(Path::new("game.toml"), files).unwrap();
        let held = &session.pictures()[0];
        assert!(held.ktx2 && held.in_blocks() && held.kept.is_none(), "{pictures:?}: {held:?}");
        assert_eq!(held.gpu_bytes(), held.rgba_bytes() / 4, "a quarter of its pixels'");
    }
}

#[test]
fn what_a_game_uses_as_pixels_is_held_so_in_every_scene_beside_it_and_given_as_ktx2() {
    // A lit game's normal maps beside its pictures are pixels too: an export never makes
    // one into blocks, which the light could not read.
    let lit = Session::load(&fixtures().join("../lights2d/normals.toml")).unwrap();
    for normal in ["art/stones_n.png", "art/shield_n.png"] {
        assert_eq!(lit.pictures_chosen().blocks_for(normal), None, "{normal}");
    }
    // A repeat past an odd side in a scene the game goes to later is seen at load.
    let mut files = odd_game("", "", "sprites = \"blocks\"");
    files[0].1 = [b"scenes = [\"b.toml\"]\n".as_slice(), &files[0].1].concat();
    let later =
        b"[belt]\nTransform = { x = 0, y = 0 }\nSprite = { image = \"odd.png\", src_w = 60 }\nRepeat = {}\n";
    files.push(("b.toml".into(), later.to_vec()));
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let odd = session.pictures().iter().find(|picture| picture.name == "odd.png").cloned().unwrap();
    assert_eq!((odd.in_blocks(), odd.kept), (false, Some("repeat")));
    // A light's cookie given as KTX2 is read as its pixels, as a light reads it.
    let crate_ktx2 = std::fs::read(fixtures().join("../packed/art/crate.ktx2")).unwrap();
    let scene =
        b"[torch]\nTransform = { z = 3 }\nLight = { kind = \"spot\", range = 20, cookie = \"crate.ktx2\" }\n";
    let files = vec![
        ("game.toml".into(), b"space = '3d'\nscene = 's.toml'\n".to_vec()),
        ("s.toml".into(), scene.to_vec()),
        ("crate.ktx2".into(), crate_ktx2),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    let cookie = &session.pictures()[0];
    assert!(cookie.ktx2 && !cookie.in_blocks() && cookie.kept == Some("whole"), "{cookie:?}");
}
