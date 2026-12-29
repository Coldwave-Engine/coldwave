//! Tests of the project file's reader.

use super::*;

const GAME: &str = r#"
scene = "level.toml"
scripts = ["rules.luau", "hud.luau"]

[components]
Player = { vy = 0.0, lives = 3, grounded = false, name = "ada" }
Note = {}

[input]
actions = ["move_x", "jump"]
recording = [
    { steps = 20 },
    { steps = 2, jump = 1, move_x = -0.5 },
]
"#;

#[test]
fn a_project_reads_into_paths_schemas_actions_and_stretches() {
    let project = parse(GAME).unwrap().expect("it has a `scene` path, so it is a project");
    assert_eq!(project.scene, "level.toml");
    assert_eq!(project.scripts, ["rules.luau", "hud.luau"]);
    assert_eq!(project.actions, ["move_x", "jump"]);
    let player = Schema::new("Player")
        .field("grounded", Value::Bool(false))
        .field("lives", Value::I32(3))
        .field("name", Value::Str("ada".into()))
        .field("vy", Value::F32(0.0));
    assert_eq!(project.components, [Schema::new("Note"), player], "in name order, typed by default");

    let marked = "scene = \"a\"\n[components]\nLamp = { on = true, glow = { color = 0xffec27 } }\n";
    let lamp = Schema::new("Lamp").color("glow", 0xffec27).field("on", Value::Bool(true));
    assert_eq!(parse(marked).unwrap().unwrap().components, [lamp], "a whole number that is a colour");
    let marked = "scene = \"a\"\n[components]\nSeeker = { speed = 2.0, target = { entity = \"\" } }\n";
    let seeker = Schema::new("Seeker").field("speed", Value::F32(2.0)).entity("target", "");
    assert_eq!(parse(marked).unwrap().unwrap().components, [seeker], "a text that names an entity");
    assert_eq!(
        project.recording,
        [
            Stretch { pad: false, captured: false, person: None, player: 0, steps: 20, held: vec![] },
            Stretch {
                pad: false,
                captured: false,
                person: None,
                player: 0,
                steps: 2,
                held: vec![(1, 1.0), (0, -0.5)]
            }
        ]
    );
}

#[test]
fn only_the_scene_path_is_required() {
    let project = parse("scene = \"a.toml\"").unwrap().unwrap();
    let empty = Project { scene: "a.toml".into(), ..Project::default() };
    assert_eq!(project, empty);
    assert_eq!((empty.seed, empty.size, empty.background, empty.players), (0, (960, 540), 0x15171c, 1));
}

#[test]
fn keys_are_read_as_buttons_and_axes_with_their_lines() {
    let text = format!(
        "{GAME}\n[input.keys]\njump = \"Space\"\nmove_x = {{ negative = \"A\", positive = \"D\" }}\n"
    );
    let project = parse(&text).unwrap().unwrap();
    let line = text.lines().position(|line| line.starts_with("jump")).unwrap() + 1;
    assert_eq!(
        project.keys,
        [
            KeyBinding {
                action: "jump".into(),
                player: 0,
                negative: None,
                positive: "Space".into(),
                line: Some(line)
            },
            KeyBinding {
                action: "move_x".into(),
                player: 0,
                negative: Some("A".into()),
                positive: "D".into(),
                line: Some(line + 1)
            },
        ]
    );

    let cases = [
        ("fly = \"F\"", "E0404", "`input.keys.fly` is not known here"),
        ("jump = 32", "E0403", "`input.keys.jump` must be a key name in quotes, or { negative"),
        ("move_x = { positive = \"D\" }", "E0403", "an axis with both `negative` and `positive` key names"),
        (
            "move_x = { negative = \"A\", positive = \"D\", both = \"S\" }",
            "E0404",
            "`input.keys.move_x.both`",
        ),
        (
            "move_x = { negative = 1, positive = \"D\" }",
            "E0403",
            "`input.keys.move_x.negative` must be a string",
        ),
    ];
    for (binding, code, says) in cases {
        let message = parse(&format!("{GAME}\n[input.keys]\n{binding}\n")).unwrap_err().to_string();
        assert!(message.starts_with(code) && message.contains(says), "{binding}: {message}");
    }
}

#[test]
fn the_picture_the_players_and_the_seed_are_read_and_bad_values_say_what_is_allowed() {
    let text = "scene = \"a\"\nseed = 42\n[window]\nsize = [320, 180]\nbackground = 0x102030\n[input]\nactions = [\"move\"]\nplayers = 2\nrecording = [{ player = 1, steps = 3, move = -1 }]\n[input.keys]\nmove = [{ negative = \"S\", positive = \"W\" }, { player = 1, key = \"Up\" }]\n";
    let project = parse(text).unwrap().unwrap();
    assert_eq!(
        (project.seed, project.size, project.background, project.players),
        (42, (320, 180), 0x102030, 2)
    );
    assert_eq!(
        project.recording,
        [Stretch { pad: false, captured: false, person: None, player: 1, steps: 3, held: vec![(0, -1.0)] }]
    );
    let bound: Vec<_> = project
        .keys
        .iter()
        .map(|key| (key.player, key.negative.as_deref(), key.positive.as_str(), key.line))
        .collect();
    assert_eq!(bound, [(0, Some("S"), "W", Some(11)), (1, None, "Up", Some(11))]);

    let shown = "scene = \"a\"\nimages = [\"art/coin.png\"]\nsounds = [\"hit.wav\", \"sfx/win.wav\"]\n[window]\nfilter = \"linear\"\n[web]\nloader = \"none\"\ntitle = \"Night Signal\"\nbackground = 0x1d2b53\naccent = 0xffec27\nscript = \"web/page.js\"\n";
    let project = parse(shown).unwrap().unwrap();
    assert_eq!((project.images, project.filter), (vec!["art/coin.png".to_owned()], Filter::Linear));
    assert_eq!(project.sounds, ["hit.wav", "sfx/win.wav"]);
    let web = Web {
        loader: WebLoader::None,
        title: Some("Night Signal".into()),
        background: 0x1d2b53,
        accent: 0xffec27,
        pause: frost_platform::Pause::Page,
        controls: frost_platform::Controls::Stack,
        script: Some(("web/page.js".into(), Some(11))),
    };
    assert_eq!(project.web, web);
    let own = parse("scene = \"a\"\n[web]\npause = \"game\"\ncontrols = \"none\"\n").unwrap().unwrap();
    assert_eq!(
        (own.web.pause, own.web.controls),
        (frost_platform::Pause::Game, frost_platform::Controls::None),
        "a game with a pause of its own, and no controls in the corner"
    );
    let plain = Project::default();
    assert_eq!(
        (plain.filter, plain.web.loader, plain.web.accent),
        (Filter::Nearest, WebLoader::Engine, 0xd3e5ee)
    );
    let tinted = parse("scene = \"a\"\n[window]\nbackground = 0x102030\n").unwrap().unwrap();
    assert_eq!(tinted.web.background, 0x102030, "the page takes the frame's background");

    let with = |line: &str| format!("scene = \"a\"\n{line}\n");
    let input = |line: &str| format!("scene = \"a\"\n[input]\nactions = [\"move\"]\n{line}\n");
    let cases = [
            (with("seed = -1"), "E0408 line 2: `seed` is -1, but a seed is a whole number from 0 to 4294967295."),
            (with("seed = 1.5"), "E0403 line 2: `seed` must be a whole number, but the file has float."),
            (with("[window]\nsize = [960]"), "E0403 line 3: `window.size` must be a list of two whole numbers: [width, height], but the file has array."),
            (with("[window]\nsize = [960, 0]"), "E0408 line 3: `window.size[1]` is 0, but a side of the frame is a whole number from 1 to 4096."),
            (with("[window]\nbackground = 0x1000000"), "E0408 line 3: `window.background` is 16777216, but a colour (0xRRGGBB) is a whole number from 0 to 16777215."),
            (with("[window]\ntitle = \"x\""), "E0404 line 3: `window.title` is not known here. What can be written here: fps, vsync, size, background, filter, orientation, fit, safe, pixel, splash."),
            (with("[window]\nfilter = \"smooth\""), "E0408 line 3: `window.filter` is \"smooth\", but must be \"nearest\" or \"linear\"."),
            (with("[web]\nloader = \"spinner\""), "E0408 line 3: `web.loader` is \"spinner\", but must be \"default\", \"none\" or a file of the project's, like \"web/loading.html\"."),
            (with("[web]\naccent = \"red\""), "E0403 line 3: `web.accent` must be a whole number, but the file has string."),
            (with("[web]\nlogo = \"x\""), "E0404 line 3: `web.logo` is not known here. What can be written here: loader, title, background, accent, pause, controls, script."),
            (with("[web]\npause = \"never\""), "E0408 line 3: `web.pause` is \"never\", but must be \"page\" or \"game\"."),
            (with("[web]\nscript = \"page.ts\""), "E0408 line 3: `web.script` is \"page.ts\", but must be a file of the project's, like \"page.js\"."),
            (with("[web]\ncontrols = \"puck\""), "E0408 line 3: `web.controls` is \"puck\", but must be \"stack\", \"bar\" or \"none\"."),
            (input("players = 0"), "E0408 line 4: `input.players` is 0, but the number of players is a whole number from 1 to 16."),
            (input("players = 17"), "E0408 line 4: `input.players` is 17, "),
            (input("recording = [{ player = 1, steps = 1 }]"), "E0408 line 4: `input.recording[0].player` is 1, but the game has 1 player, counted from 0. Set `players` under `[input]` to how many it has."),
            (input("recording = [{ steps = 1, move = 1.5 }]"), "E0408 line 4: `input.recording[0].move` is 1.5, but an input value is from -1 to 1"),
            (input("[input.keys]\nmove = { player = 3, key = \"W\" }"), "E0408 line 5: `input.keys.move.player` is 3, but the game has 1 player"),
            (input("pointer = { x = \"move\" }"), "E0403 line 4: `input.pointer` must be the two actions that hold the pointer's place: { x = \"aim_x\", y = \"aim_y\" }"),
            (input("pointer = { x = \"move\", y = \"aim\" }"), "E0408 line 4: `input.pointer.y` is \"aim\", which is not an action. List it in `actions` under `[input]`."),
            (input("pointer = { x = \"move\", y = \"move\", player = 1 }"), "E0408 line 4: `input.pointer.player` is 1, but the game has 1 player"),
            (input("pointer = { x = \"move\", y = \"move\", z = 1 }"), "E0404 line 4: `input.pointer.z` is not known here. What can be written here: x, y, player."),
            (input("[input.keys]\nmove = { key = \"W\", positive = \"D\" }"), "E0403 line 5: `input.keys.move` must be either `key` for a button, or `negative` and `positive` for an axis"),
            ("scene = \"a\"\n[input]\nactions = [\"move\", \"steps\"]\n".to_owned(), "E0408 line 3: `input.actions[1]` is \"steps\", which a recording uses for its own key. Give the action another name."),
        ];
    for (text, says) in cases {
        let message = parse(&text).unwrap_err().to_string();
        assert!(message.starts_with(says), "{text:?} gave: {message}");
    }
}

#[test]
fn a_history_is_written_as_a_recording_that_reads_back_the_same() {
    let actions = ["move".to_owned(), "fire-2".to_owned(), "left stick".to_owned()];
    // Two players, three actions each: player 0 first.
    let history = [
        (3, vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0], frost_core::Marks::default()),
        (2, vec![1.0, 0.0, 0.0, 0.0, 0.0, 0.0], frost_core::Marks::default()),
        (4, vec![1.0, 0.0, 0.0, -0.25, 1.0, 0.0], frost_core::Marks::default()),
        (1, vec![0.0, 0.0, 0.1, 0.0, 0.0, 0.0], frost_core::Marks::default()),
    ]
    .into_iter()
    .collect();
    let text = recording_text(&history, &actions, 2, 0);
    assert_eq!(
            text,
            "recording = [\n    { steps = 3 },\n    { steps = 6, move = 1 },\n    { steps = 1, \"left stick\" = 0.1 },\n    { player = 1, steps = 5 },\n    { player = 1, steps = 4, move = -0.25, fire-2 = 1 },\n]\n"
        );
    let project = format!(
        "scene = \"a\"\n[input]\nactions = [\"move\", \"fire-2\", \"left stick\"]\nplayers = 2\n{text}"
    );
    let read = parse(&project).unwrap().unwrap().recording;
    assert_eq!(read.len(), 5);
    assert_eq!(
        read[2],
        Stretch { pad: false, captured: false, person: None, player: 0, steps: 1, held: vec![(2, 0.1)] }
    );
    assert_eq!(
        read[4],
        Stretch {
            pad: false,
            captured: false,
            person: None,
            player: 1,
            steps: 4,
            held: vec![(1, 1.0), (0, -0.25)]
        }
    );
    assert_eq!(recording_text(&crate::runs::Runs::default(), &actions, 2, 0), "recording = [\n]\n");
}

#[test]
fn a_file_with_no_scene_path_is_a_bare_scene() {
    assert_eq!(parse("[player]\nTransform = { x = 1 }\n"), Ok(None));
    assert_eq!(parse("[scene]\nTransform = { x = 1 }\n"), Ok(None), "an entity may be named scene");
    assert_eq!(parse(""), Ok(None));
}

#[test]
fn every_error_has_a_code_a_line_and_a_suggestion() {
    let cases: [(&str, &str); 40] = [
            ("scene = \"a\"\nscripts = [", "E0402 line 2: the file is not valid TOML: "),
            ("scene = 3", "E0403 line 1: `scene` must be a string in quotes, but the file has integer."),
            ("scene = \"a\"\nscripts = \"b\"", "E0403 line 2: `scripts` must be a list of strings, but the file has string."),
            ("scene = \"a\"\nscripts = [\"b\",\n 4]", "E0403 line 3: `scripts[1]` must be a string in quotes"),
            ("scene = \"a\"\nscript = []", "E0404 line 2: `script` is not known here. Did you mean \"scripts\"? What can be written here: scene, space, profile, test_of, id, made_from, scripts, scenes, fatal, shots, replay, checkpoints, work, playtest, libraries, data, title, seed, images, models, sounds, components, clips, poses, acts, skins, rigs, lods, pictures, fonts, terrains, ui, window, web, export, ios, android, csharp, net, sound, physics, navigation, input, tuning, layers, render, tiers, stream."),
            ("scene = \"a\"\n[lods]\nsizes = [0.1, 0.2]", "E0408 line 3: `lods.sizes` is two parts of the picture's height, the first larger, both above 0 and at most 1: below the first a model's level 1 is drawn, below the second its level 2, as `sizes = [0.25, 0.08]`."),
            ("scene = \"a\"\n[lods]\nground = 0", "E0408 line 3: `lods.ground` is how many pixels of the picture a coarser square of a ground may move its surface, above 0 and at most 16, as `ground = 1`."),
            ("scene = \"a\"\n[fonts]\nbody = 3", "E0403 line 3: `fonts.body` must be a table, but the file has integer."),
            ("scene = \"a\"\n[fonts]\nbody = { size = 16 }", "E0408 line 3: `fonts.body` needs `files`: one to eight font files (.ttf or .otf), as `files = [\"fonts/Inter.ttf\"]`. Each character is drawn from the first that has it."),
            ("scene = \"a\"\n[fonts]\nbody = { files = [\"a.ttf\"] }", "E0408 line 3: `fonts.body` has no `size`: the height of the font's em in pixels, as `size = 24`."),
            ("scene = \"a\"\n[fonts]\nbody = { files = [\"a.ttf\"], size = 2 }", "E0408 line 3: `fonts.body.size` is 2, but a size in pixels is a whole number from 4 to 200."),
            ("scene = \"a\"\n[fonts]\nbody = { files = [\"a.ttf\"], size = 16, bold = true }", "E0404 line 3: `fonts.body.bold` is not known here. What can be written here: files, size, field, slant, spacing, line."),
            ("scene = \"a\"\nui = 3", "E0403 line 2: `ui` must be a table, but the file has integer."),
            ("scene = \"a\"\n[ui]\nup = \"jump\"", "E0404 line 3: `ui.up` is not known here. What can be written here: x, y, accept, back, press, start, theme, fit."),
            ("scene = \"a\"\n[input]\nactions = [\"jump\"]\n[ui]\naccept = \"fire\"", "E0408 line 5: `ui.accept` is \"fire\", which is not an action. List it in `actions` under `[input]`."),
            ("scene = \"a\"\n[ui.theme]\nfocus = 0x1000000", "E0408 line 3: `ui.theme.focus` is 16777216, but a colour (0xRRGGBB) is a whole number from 0 to 16777215."),
            ("scene = \"a\"\nshots = 3", "E0403 line 2: `shots` must be a list of tables, but the file has integer."),
            ("scene = \"a\"\nshots = [{ name = \"a\", step = 1, size = 2 }]", "E0404 line 2: `shots[0].size` is not known here. What can be written here: name, step, overlay, player."),
            ("scene = \"a\"\nshots = [{ name = \"a\", step = 1, overlay = \"boxes\" }]", "E0408 line 2: `shots[0].overlay` is \"boxes\". The one overlay is \"physics\": the colliders, joints and contacts drawn over the frame. Leave the key out for the frame alone."),
            ("scene = \"a\"\nshots = [{ step = 1 }]", "E0408 line 2: `shots[0].name` is missing: a shot has a `name` and a `step`."),
            ("scene = \"a\"\nshots = [{ name = \"../a\", step = 1 }]", "E0408 line 2: `shots[0].name` names the shot's picture file, so it is letters, digits, `-` and `_` only."),
            ("scene = \"a\"\nshots = [{ name = \"a\", step = 1 },\n { name = \"a\", step = 2 }]", "E0408 line 3: `shots[1].name` is the name of an earlier shot. Give each shot its own."),
            ("scene = \"a\"\nshots = [{ name = \"a\" }]", "E0408 line 2: `shots[0].name` has no `step` beside it: the step the shot is taken after."),
            ("scene = \"a\"\nshots = [{ name = \"a\", step = -1 }]", "E0408 line 2: `shots[0].step` is -1, but a step is a whole number from 0 to 4294967295."),
            ("scene = \"a\"\n[components]\nPlayer = 3", "E0403 line 3: `components.Player` must be a table, but the file has integer."),
            ("scene = \"a\"\n[components]\nPlayer = { at = [1] }", "E0403 line 3: `components.Player.at` must be { f64 = 0.0 }, { u32 = 0 }, a number, a whole number that fits 32 bits, true or false, a string, { color = 0xRRGGBB }, { entity = \"\" } or { value = 0.0, min = 0, max = 1 }, but the file has array."),
            ("scene = \"a\"\n[components]\nPlayer = { glow = { colour = 1 } }", "E0404 line 3: `components.Player.glow.colour` is not known here. Did you mean \"color\"? What can be written here: color, entity, value, min, max, step, f64, u32."),
            ("scene = \"a\"\n[components]\nPlayer = { glow = {} }", "E0403 line 3: `components.Player.glow` must be a table with `f64`, `u32`, `color`, `entity`, or with `value`, `min` and `max`, but the file has table."),
            ("scene = \"a\"\n[components]\nPlayer = { hp = { value = 1, min = 0, max = \"9\" } }", "E0403 line 3: `components.Player.hp.max` must be a number, but the file has string."),
            ("scene = \"a\"\n[components]\nPlayer = { hp = { value = 1, min = 0, max = 9, step = 0 } }", "E0408 line 3: `components.Player.hp` has a range that holds nothing"),
            ("scene = \"a\"\n[components]\nPlayer = { glow = { color = 0x1000000 } }", "E0408 line 3: `components.Player.glow.color` is 16777216, but a colour (0xRRGGBB) is a whole number from 0 to 16777215."),
            ("scene = \"a\"\n[poses]\nwalk = { events = [] }", "E0408 line 3: `poses.walk` has no `seconds`: how long the model's clip lasts"),
            ("scene = \"a\"\n[poses]\nwalk = { seconds = 1, speed = -1 }", "E0408 line 3: `poses.walk.speed` is the metres a second"),
            ("scene = \"a\"\n[poses]\nidle = { seconds = 1 }\nmove = { phase_by = \"Gait.speed\", clips = { idle = 0 } }", "E0408 line 2: `poses.move.phase_by` goes round by the ground"),
            ("scene = \"a\"\n[poses]\nwalk = { seconds = 1, speed = 1 }\nmove = { phase_by = \"speed\", clips = { walk = 0 } }", "E0408 line 4: `poses.move.phase_by` names the field"),
            ("scene = \"a\"\n[input]\nmouse = []", "E0404 line 3: `input.mouse` is not known here. What can be written here: activity, reloads, actions, players, recording, saves, frame, safe, keys, pointer, fingers, controls, touch."),
            ("scene = \"a\"\n[input]\nactions = [\"jump\"]\nrecording = [\n { steps = 1 },\n { steps = 2, jmp = 1 } ]", "E0404 line 6: `input.recording[1].jmp` is not known here. Did you mean \"jump\"? What can be written here: steps, player, jump."),
            ("scene = \"a\"\n[input]\nactions = [\"jump\"]\nrecording = [{ jump = 1 }]", "E0405 line 4: `input.recording[0]` does not say how long it lasts. Add `steps = N`."),
            ("scene = \"a\"\n[input]\nactions = [\"jump\"]\nrecording = [{ steps = -1 }]", "E0403 line 4: `input.recording[0].steps` must be a whole number of steps, 0 or more, but the file has integer."),
            ("scene = \"a\"\n[input]\nactions = [\"jump\"]\nrecording = [{ steps = 1, jump = true }]", "E0403 line 4: `input.recording[0].jump` must be a number, but the file has boolean."),
        ];
    for (text, says) in cases {
        let message = parse(text).unwrap_err().to_string();
        assert!(message.starts_with(says), "{text:?} gave: {message}");
    }
}

/// The format's reference is an example that must itself be a project file: every key
/// it shows is one the reader takes, where the reader takes it.
#[cfg(feature = "anim")]
#[test]
fn the_reference_s_example_is_a_project_file_the_reader_takes() {
    let text = crate::REFERENCE.split("```toml\n").nth(1).unwrap().split("```").next().unwrap();
    let project = parse(text).unwrap().unwrap();
    assert_eq!(project.shots.len(), 2, "top-level keys come before the first table");
    assert_eq!((project.components.len(), project.clips.len(), project.fonts.len()), (2, 4, 3));
    assert_eq!(
        (project.fonts[0].name.as_str(), project.fonts[0].files.len(), project.fonts[0].size),
        ("body", 2, 24)
    );
    // Clips, like components, are kept in name order.
    assert_eq!((project.clips[0].name.as_str(), project.clips[0].looped), ("land", false));
    assert_eq!(project.clips[1].events, [(2, "footstep".to_owned())]);
    // A clip of keys moves bones; a clip of an atlas's frames keeps them as written until
    // the atlas is loaded.
    assert_eq!((project.clips[2].name.as_str(), project.clips[2].keys.len()), ("sway", 1));
    assert_eq!((project.clips[3].name.as_str(), project.clips[3].order), ("wave", 2));
    assert_eq!(project.clips[3].frames, ["wave_*"]);
    assert!(project.images.contains(&"art/hero.png".to_owned()), "a clip's picture is loaded with the game");
    let arm = &project.skins[0];
    assert_eq!((arm.name.as_str(), arm.points.len(), arm.triangles.len()), ("arm", 3, 1));
    assert!(project.images.contains(&"art/arm.png".to_owned()), "a skin's picture is loaded with the game");
    // A blend by the ground, over its clips' strides.
    let run = project.poses.iter().find(|said| said.clip == "run").unwrap();
    assert_eq!((run.seconds, run.speed), (0.6, 4.0));
    let gaits = &project.acting.blends[0];
    assert_eq!(gaits.phase_by, Some(("Gait".to_owned(), "speed".to_owned())));
    let lunge = project.poses.iter().find(|said| said.clip == "lunge").unwrap();
    assert_eq!(lunge.root, "Hips", "root motion from the hips");
}

#[test]
fn a_name_only_for_the_page_or_written_twice_is_warned_of() {
    let said = |text: &str| parse(text).unwrap().unwrap().doubled_title();
    let only = said("scene = \"s.toml\"\n[web]\ntitle = \"Plumb\"\n").unwrap();
    assert!(
        only.starts_with("W0439 the project gives its name only as `title = \"Plumb\"` under `[web]`"),
        "{only}"
    );
    assert!(only.contains("Move the line to the top of the file"), "{only}");
    let twice = said("title = \"Plumb\"\nscene = \"s.toml\"\n[web]\ntitle = \"Plumb\"\n").unwrap();
    assert!(twice.contains("written twice") && twice.contains("take the `[web]` line out"), "{twice}");
    // A page named otherwise than the game is what the second key is for.
    assert_eq!(said("title = \"Plumb\"\nscene = \"s.toml\"\n[web]\ntitle = \"Plumb, the demo\"\n"), None);
    assert_eq!(said("title = \"Plumb\"\nscene = \"s.toml\"\n[web]\n"), None);
    assert_eq!(said("scene = \"s.toml\"\n"), None);
}

#[test]
fn phone_tables_coexist_with_network_sound_and_materials() {
    let project = parse(
        r#"
scene = "menu.toml"
space = "3d"
[window]
size = [960, 540]
fit = "fill"
orientation = "portrait"
[export]
icon = "icon.png"
credits = "full"
[net]
start = "arena.toml"
address = "127.0.0.1:7170"
begin_with = 1
[sound]
near = 3.0
far = 40.0
[render]
bloom = {}
[input]
players = 2
actions = ["jump"]
frame = [1060, 540]
saves = { profile = { best = 7 } }
controls = { size = 80, alpha = 0.5 }
fingers = [{ region = { x = 0, y = -1, w = 1, h = 2 }, press = "jump", shown = true, while_hidden = "menu" }]
"#,
    )
    .unwrap()
    .unwrap();
    assert!(project.fill && project.credits_full && project.netted);
    assert_eq!(project.icon.as_deref(), Some("icon.png"));
    assert_eq!(project.landscape, Some(false));
    assert_eq!(project.recorded_frame, Some((1060, 540)));
    assert_eq!(project.net_start.as_deref(), Some("arena.toml"));
    assert_eq!(project.net_address.as_deref(), Some("127.0.0.1:7170"));
    assert_eq!(project.net_begin_with, Some(1));
    assert_eq!(project.hearing, (3.0, 40.0));
    assert!(project.bloom.is_some());
    assert_eq!(project.controls.size, 80.0);
    assert_eq!(project.fingers[0].while_node, Some(("menu".into(), false)));
    assert_eq!(project.saves[0].0, "profile");
}

/// A bot's steps and a person's, in a player the game binds nothing to and in one it does:
/// only what the bindings do not say is written, and it reads back.
#[test]
fn a_recording_says_who_was_a_person_where_the_bindings_do_not() {
    let actions = ["move".to_owned()];
    let run = |steps, persons| (steps, vec![0.0; 3], frost_core::Marks { persons, ..Default::default() });
    let history = [run(4, 0b011), run(3, 0b101), run(2, 0b011)].into_iter().collect();
    let text = recording_text(&history, &actions, 3, 0b011);
    assert_eq!(
        text,
        "recording = [\n    { steps = 9 },\n    { player = 1, steps = 4 },\n    { player = { id = 1, device = \"keys\", person = false }, steps = 3 },\n    { player = 1, steps = 2 },\n    { player = 2, steps = 4 },\n    { player = { id = 2, device = \"keys\", person = true }, steps = 3 },\n    { player = 2, steps = 2 },\n]\n"
    );
    let project = format!("scene = \"a\"\n[input]\nactions = [\"move\"]\nplayers = 3\n{text}");
    let read = parse(&project).unwrap().unwrap().recording;
    let persons: Vec<_> = read.iter().map(|stretch| (stretch.player, stretch.person)).collect();
    assert_eq!(
        persons,
        [(0, None), (1, None), (1, Some(false)), (1, None), (2, None), (2, Some(true)), (2, None)]
    );
}
