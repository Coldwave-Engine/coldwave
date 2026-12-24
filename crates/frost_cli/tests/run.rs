//! `frost run --headless` from the outside: the real binary on the 2D fixture.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use frost_platform::slashed;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d")
}

/// The 2D fixture's project file.
fn fixture() -> PathBuf {
    fixtures().join("game.toml")
}

/// Runs a game with no pictures and returns what it printed. Panics if the run fails.
fn printed(steps: &str, game: &Path, more: &[&str]) -> String {
    let mut args = vec!["run", "--headless", "--steps", steps];
    args.extend(more);
    args.push(game.to_str().unwrap());
    let output = frost(&args);
    assert!(output.status.success(), "{}", text(&output.stderr));
    text(&output.stdout)
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A fresh folder for one test's files, inside the build output.
fn scratch(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// True after saying why, when the run failed only because this machine has no graphics
/// adapter. Any other failure panics.
fn skipped_for_no_adapter(test: &str, output: &Output) -> bool {
    if output.status.success() {
        return false;
    }
    let errors = text(&output.stderr);
    assert!(errors.starts_with("frost run: E0201: "), "frost run failed: {errors}");
    eprintln!("SKIPPED {test}: {}", errors.trim_end());
    true
}

fn decode(path: &Path) -> (u32, u32, Vec<u8>) {
    // A frame of few colours is written with a palette: read it out as RGBA.
    let mut decoder = png::Decoder::new(BufReader::new(File::open(path).unwrap()));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.color_type, info.bit_depth), (png::ColorType::Rgba, png::BitDepth::Eight));
    pixels.truncate(info.buffer_size());
    (info.width, info.height, pixels)
}

#[test]
fn a_run_needs_no_graphics_and_gives_the_same_checksum_every_time() {
    let scene = fixture();
    let scene = scene.to_str().unwrap();
    let first = frost(&["run", "--headless", "--steps", "360", scene]);
    assert!(first.status.success(), "{}", text(&first.stderr));
    let out = text(&first.stdout);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[2].starts_with("run checksum: ") && lines[2].len() == 30, "{out}");
    assert_eq!(lines[0], "steps: 360");
    let checksum = lines[1].strip_prefix("world checksum: ").expect("a checksum line");
    assert!(checksum.len() == 16 && checksum.bytes().all(|b| b.is_ascii_hexdigit()), "{checksum}");

    assert_eq!(text(&frost(&["run", "--headless", "--steps", "360", scene]).stdout), out, "a second run");
    let shorter = text(&frost(&["run", "--headless", "--steps", "100", scene]).stdout);
    assert!(shorter.starts_with("steps: 100\n") && !shorter.contains(checksum), "{shorter}");
}

#[test]
fn a_shot_is_the_last_frame_in_the_palette_colours() {
    let folder = scratch("shot");
    let shot = folder.join("shot.png");
    let output = frost(&[
        "run",
        "--headless",
        "--steps",
        "0",
        "--shot",
        shot.to_str().unwrap(),
        fixture().to_str().unwrap(),
    ]);
    if skipped_for_no_adapter("a_shot_is_the_last_frame_in_the_palette_colours", &output) {
        return;
    }
    let (width, height, rgba) = decode(&shot);
    assert_eq!((width, height), (960, 540));
    // Rows run top to bottom in the file; the scene's y points up.
    let pixel = |x: usize, y: usize| &rgba[((539 - y) * 960 + x) * 4..][..4];
    assert_eq!(pixel(10, 500), [0x15, 0x17, 0x1c, 255], "background");
    assert_eq!(pixel(10, 98), [0x2b, 0x2f, 0x38, 255], "ground line");
    assert_eq!(pixel(640, 172), [0x5d, 0x61, 0x6b, 255], "platform");
    assert_eq!(pixel(120, 118), [0xf2, 0x36, 0x4b, 255], "player");
    assert_eq!(pixel(260, 118), [0xd9, 0xb9, 0x8a, 255], "a note");
    let player = rgba.as_chunks::<4>().0.iter().filter(|p| **p == [0xf2, 0x36, 0x4b, 255]).count();
    assert_eq!(player, 36 * 36, "the player is one 36 by 36 square");
}

#[test]
fn frames_are_numbered_one_file_per_step_and_the_shot_matches_the_last() {
    let folder = scratch("frames");
    let (frames, shot) = (folder.join("out"), folder.join("last.png"));
    let output = frost(&[
        "run",
        "--headless",
        "--steps",
        "3",
        "--frames",
        frames.to_str().unwrap(),
        "--shot",
        shot.to_str().unwrap(),
        fixture().to_str().unwrap(),
    ]);
    if skipped_for_no_adapter("frames_are_numbered_one_file_per_step_and_the_shot_matches_the_last", &output)
    {
        return;
    }
    let mut names: Vec<String> =
        fs::read_dir(&frames).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["frame_00001.png", "frame_00002.png", "frame_00003.png"]);
    assert_eq!(decode(&frames.join("frame_00003.png")), decode(&shot));

    // Some of the frames, and stills of chosen steps, in one run.
    let (some, early, start) = (folder.join("some"), folder.join("early.png"), folder.join("start.png"));
    let (shot_2, shot_0) =
        (format!("2={}", early.to_str().unwrap()), format!("0={}", start.to_str().unwrap()));
    let args = ["--frames", some.to_str().unwrap(), "--from", "2", "--to", "8", "--every", "3"];
    let more = ["--shot", &shot_2, "--shot", &shot_0, "--shot", shot.to_str().unwrap()];
    printed("9", &fixture(), &[&args[..], &more[..]].concat());
    let mut names: Vec<String> =
        fs::read_dir(&some).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["frame_00002.png", "frame_00005.png", "frame_00008.png"]);
    assert_eq!(decode(&early), decode(&frames.join("frame_00002.png")), "a still of step 2");
    assert_eq!(decode(&early), decode(&some.join("frame_00002.png")));
    assert_eq!(decode(&start).0, 960, "step 0 is the game before its first step");
    assert!(shot.exists(), "the bare shot is still the last frame");
}

/// Frames of steps in a row keep what `taa` kept, as a player's do; the first of them, a
/// frame with a gap before it and a shot are stills.
#[test]
fn frames_in_a_row_follow_one_another_and_a_still_stands_alone() {
    let folder = scratch("follow");
    let game = folder.join("game.toml");
    let project = r#"space = "3d"
scene = "main.scene.toml"
[window]
size = [160, 90]
[render]
taa = {}
"#;
    fs::write(&game, project).unwrap();
    let scene = r#"[eye]
Transform = { z = 4.0 }
Camera = { fov = 40 }
[box]
Transform = { turn = { z = 17 } }
Mesh = { file = "box" }
"#;
    fs::write(folder.join("main.scene.toml"), scene).unwrap();
    let (row, gaps) = (folder.join("row"), folder.join("gaps"));
    let still = |step: u32| folder.join(format!("still_{step}.png"));
    let shots = [2, 4].map(|step| format!("{step}={}", still(step).to_str().unwrap()));
    let run = |more: &[&str]| {
        frost(&[&["run", "--headless", "--steps", "4"], more, &[game.to_str().unwrap()]].concat())
    };
    let output = run(&["--frames", row.to_str().unwrap(), "--from", "2"]);
    if skipped_for_no_adapter("frames_in_a_row_follow_one_another_and_a_still_stands_alone", &output) {
        return;
    }
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let gapped = ["--frames", gaps.to_str().unwrap(), "--from", "2", "--every", "2"];
    let output = run(&[&gapped[..], &["--shot", &shots[0], "--shot", &shots[1]]].concat());
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let frame = |folder: &Path, step: u32| decode(&folder.join(format!("frame_{step:05}.png")));
    assert_eq!(frame(&row, 2), decode(&still(2)), "the first is a still");
    assert_ne!(frame(&row, 4), decode(&still(4)), "one after others keeps what they left");
    assert_eq!(frame(&gaps, 2), decode(&still(2)));
    assert_eq!(frame(&gaps, 4), decode(&still(4)), "one with a gap before it is a still");
}

#[test]
fn a_reload_swaps_the_script_mid_run_without_a_restart() {
    let folder = scratch("reload");
    let script = fs::read_to_string(fixtures().join("demo.luau")).unwrap();
    let (same, higher) = (folder.join("same"), folder.join("higher"));
    for (variant, source) in
        [(&same, script.clone()), (&higher, script.replace("jump_speed = 620", "jump_speed = 900"))]
    {
        fs::create_dir_all(variant).unwrap();
        fs::write(variant.join("demo.luau"), source).unwrap();
    }
    let plain = printed("360", &fixture(), &[]);
    let reload = |variant: &Path, step: &str| {
        let flag = format!("{step}={}", variant.join("demo.luau").display());
        printed("360", &fixture(), &["--reload", &flag])
    };

    // The same code swapped in changes nothing: the world and the script's state carry over.
    let unchanged = reload(&same, "150");
    assert_eq!(unchanged, format!("reloaded: demo.luau before step 150\n{plain}"));
    // New code changes the run from that step on, and only from there.
    let changed = reload(&higher, "150");
    assert!(changed.starts_with("reloaded: demo.luau before step 150\nsteps: 360\n"), "{changed}");
    assert_ne!(changed.lines().last(), plain.lines().last(), "a higher jump ends in a different world");
    assert_eq!(reload(&higher, "361"), plain, "a reload after the last step never happens");

    let flag = format!("150={}", folder.join("other.luau").display());
    let output =
        frost(&["run", "--headless", "--steps", "1", "--reload", &flag, fixture().to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    let errors = text(&output.stderr);
    assert!(errors.starts_with("frost run: E0501: `--reload` names "), "{errors}");
    assert!(errors.contains("has no script with that file name. Its scripts: demo.luau."), "{errors}");
}

#[test]
fn a_bare_scene_runs_with_no_scripts_and_a_small_project_runs_its_own() {
    let folder = scratch("small");
    let scene = folder.join("scene.toml");
    fs::write(&scene, "[box]\nTransform = { x = 1, y = 50 }\nRect = { w = 2, h = 2 }\n").unwrap();
    // The world's: the run's grows with every step, whatever the world does.
    let checksum = |out: String| out.lines().nth(1).unwrap().to_owned();
    let still = checksum(printed("0", &scene, &[]));
    assert_eq!(checksum(printed("60", &scene, &[])), still, "nothing moves a bare scene");

    // The same scene in a project whose script drops the box onto y = 0 and leaves it there.
    fs::write(folder.join("fall.luau"), "function step(dt)\n for _, e in each(\"Transform\") do\n  set(e, \"Transform\", \"y\", math.max(0, get(e, \"Transform\", \"y\") - 1))\n end\nend\n").unwrap();
    let project = folder.join("game.toml");
    fs::write(&project, "scene = \"scene.toml\"\nscripts = [\"fall.luau\"]\n").unwrap();
    assert_eq!(checksum(printed("0", &project, &[])), still, "the same world before the first step");
    let landed = checksum(printed("50", &project, &[]));
    assert_ne!(landed, still);
    assert_ne!(checksum(printed("49", &project, &[])), landed, "still falling one step earlier");
    assert_eq!(checksum(printed("120", &project, &[])), landed, "and at rest afterwards");
}

#[test]
fn failures_exit_with_2_and_a_coded_message() {
    let folder = scratch("failures");
    let broken = folder.join("broken.toml");
    fs::write(&broken, "[a]\nGhost = {}\n").unwrap();
    let missing = folder.join("missing.toml");
    let write = |name: &str, text: &str| {
        let path = folder.join(name);
        fs::write(&path, text).unwrap();
        path
    };
    let bad_project = write("bad_project.toml", "scene = \"broken.toml\"\nscript = []\n");
    let bad_scene = write("bad_scene.toml", "scene = \"broken.toml\"\n");
    let no_script = write("no_script.toml", "scene = \"ok.toml\"\nscripts = [\"gone.luau\"]\n");
    write("ok.toml", "");
    write("typo.luau", "function step(dt)\n  local x = = 1\nend\n");
    let bad_script = write("bad_script.toml", "scene = \"ok.toml\"\nscripts = [\"typo.luau\"]\n");
    write("stuck.luau", "function step(dt)\n  while true do end\nend\n");
    let stuck = write("stuck.toml", "scene = \"ok.toml\"\nscripts = [\"stuck.luau\"]\n");
    let twice = write("twice.toml", "scene = \"ok.toml\"\n[components]\nRect = {}\n");
    write("sprite.toml", "[a]\nTransform = {}\nSprite = { image = \"art/gone.png\" }\n");
    let no_picture = write("no_picture.toml", "scene = \"sprite.toml\"\n");
    write("not.png", "this is text");
    let bad_picture = write("bad_picture.toml", "scene = \"ok.toml\"\nimages = [\"not.png\"]\n");
    write("swap.luau", "function step(dt) set(find(\"a\"), \"Sprite\", \"image\", \"other.png\") end\n");
    write("blank.toml", "[a]\nTransform = {}\nSprite = {}\n");
    let unloaded = write("unloaded.toml", "scene = \"blank.toml\"\nscripts = [\"swap.luau\"]\n");
    let cases: [(&Path, String); 11] = [
        (&no_picture, format!("E0401: cannot read {}", slashed(&folder.join("art/gone.png")))),
        (
            &bad_picture,
            format!("E0409: {} cannot be shown as a picture: it is not a PNG file.", slashed(&folder.join("not.png"))),
        ),
        (&unloaded, "E0420: the sprite of entity e0.0 names the picture \"other.png\", which was not loaded with the game. Loaded: none.".into()),
        (&bad_project, format!("{}: E0404 line 2: `script` is not known here.", slashed(&bad_project))),
        (&bad_scene, format!("{}: E0103 line 2: entity `a` uses component `Ghost`", slashed(&broken))),
        (&no_script, format!("E0401: cannot read {}", slashed(&folder.join("gone.luau")))),
        (&bad_script, "E0301 typo.luau line 2: the script is not valid Luau: ".into()),
        (&stuck, "E0305 stuck.luau: the script did not finish within one step's budget".into()),
        (&twice, format!("E0528: {} line 3: `Rect` is the engine's own component, so the game's [components] cannot declare one", slashed(&twice))),
        (&missing, format!("E0401: cannot read {}", slashed(&missing))),
        (&broken, format!("{}: E0103 line 2: entity `a` uses component `Ghost`", slashed(&broken))),
    ];
    for (game, says) in cases {
        let output = frost(&["run", "--headless", "--steps", "1", game.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(2), "{}", game.display());
        let errors = text(&output.stderr);
        assert!(errors.starts_with(&format!("frost run: {says}")), "{errors}");
        assert!(output.stdout.is_empty());
    }

    let output = frost(&["run", "--steps", "1", "x.toml"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).starts_with("frost run: E0501: `frost run` cannot open a window yet."));
}

#[test]
fn the_recorded_pong_match_is_played_to_a_win_and_can_be_saved_and_replayed() {
    use std::io::Write;
    use std::process::Stdio;

    // The match in the project file, replayed with no window: 2124 steps to a 5 to 1 win.
    let pong = fixtures().join("../pong");
    let game = pong.join("game.toml");
    let run = printed("2124", &game, &[]);
    // The second number is the whole run's: the one the project's `replay` holds.
    assert!(fs::read_to_string(&game)
        .unwrap()
        .contains("replay = { steps = 2124, checksum = \"6647a5b3f2657606\", engine = \"0.0.1 r"));
    assert_eq!(run, "steps: 2124\nworld checksum: c9017ffb53a25238\nrun checksum: 6647a5b3f2657606\n");

    // The same match stepped through the protocol on the same recorded input: held by
    // input.set, read back with world.get, saved with input.history.
    let lines = [
        r#"{"jsonrpc":"2.0","id":1,"method":"game.info"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"input.set","params":{"player":1,"action":"move","value":-1}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"input.set","params":{"player":0,"action":"move","value":0.5}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"game.step","params":{"steps":700}}"#,
        r#"{"jsonrpc":"2.0","id":5,"method":"input.set","params":{"player":0,"action":"move","value":-1}}"#,
        r#"{"jsonrpc":"2.0","id":6,"method":"game.step","params":{"steps":900}}"#,
        r#"{"jsonrpc":"2.0","id":7,"method":"world.get","params":{"entity":"match"}}"#,
        r#"{"jsonrpc":"2.0","id":8,"method":"input.history"}"#,
        r#"{"jsonrpc":"2.0","id":9,"method":"game.info"}"#,
    ];
    let mut serve = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    serve.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
    let replies = text(&serve.wait_with_output().unwrap().stdout);
    let replies: Vec<serde_json::Value> =
        replies.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    assert_eq!(
        (replies[0]["result"]["players"].as_u64(), replies[0]["result"]["seed"].as_u64()),
        (Some(2), Some(7))
    );
    let live = &replies[8]["result"];
    assert_eq!(live["step"], 1600);
    let recording = replies[7]["result"]["recording"].as_str().unwrap();
    assert_eq!(
        recording,
        "recording = [\n    { steps = 700, move = 0.5 },\n    { steps = 900, move = -1 },\n    { player = 1, steps = 1600, move = -1 },\n]\n"
    );

    // Saved into a copy of the project in place of its recording, `frost run` plays the
    // live session again and ends on the live session's checksum.
    let folder = scratch("pong_replay");
    let project = fs::read_to_string(&game).unwrap();
    let (before, rest) = project.split_once("recording = [").unwrap();
    let (_, after) = rest.split_once("\n]\n").unwrap();
    fs::write(folder.join("game.toml"), format!("{before}{recording}{after}")).unwrap();
    fs::create_dir_all(folder.join("sounds")).unwrap();
    let sounds = ["sounds/hit.wav", "sounds/wall.wav", "sounds/point.wav", "sounds/win.wav"];
    for file in ["court.toml", "pong.luau"].into_iter().chain(sounds) {
        fs::copy(pong.join(file), folder.join(file)).unwrap();
    }
    let replay = printed("1600", &folder.join("game.toml"), &[]);
    let world =
        format!("steps: 1600\nworld checksum: {}\nrun checksum: ", live["checksum"].as_str().unwrap());
    assert!(replay.starts_with(&world), "{replay}");
    let same = replay;

    // The same text in a file of its own: given to a run of the untouched project, or
    // named by the project in place of the list.
    let saved = folder.join("run.toml");
    fs::write(&saved, recording).unwrap();
    assert_eq!(printed("1600", &game, &["--input", saved.to_str().unwrap()]), same);
    let named = folder.join("named.toml");
    fs::write(&named, format!("{before}recording = \"run.toml\"\n{after}")).unwrap();
    assert_eq!(printed("1600", &named, &[]), same);
    let checked = frost(&["check", named.to_str().unwrap()]);
    assert!(checked.status.success(), "{}", text(&checked.stderr));

    // A recording that is wrong is reported in its own file, by a run and by a check.
    fs::write(&saved, "recording = [\n    { steps = 2, leap = 1 },\n]\n").unwrap();
    let run = frost(&["run", "--headless", "--steps", "3", named.to_str().unwrap()]);
    let said = text(&run.stderr);
    assert!(said.contains("run.toml: E0404 line 2: `input.recording[0].leap` is not known here"), "{said}");
    let checked = frost(&["check", named.to_str().unwrap()]);
    assert_eq!(checked.status.code(), Some(1));
    assert!(
        text(&checked.stdout).contains("run.toml:2: E0404: `input.recording[0].leap`"),
        "{}",
        text(&checked.stdout)
    );
    fs::remove_file(&saved).unwrap();
    let run = frost(&["run", "--headless", "--steps", "3", named.to_str().unwrap()]);
    assert!(text(&run.stderr).contains("E0401: cannot read"), "{}", text(&run.stderr));
}

#[test]
fn a_script_with_no_step_function_runs_with_a_warning_on_standard_error() {
    let folder = scratch("no_step");
    fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\nscripts = [\"idle.luau\"]\n").unwrap();
    fs::write(folder.join("scene.toml"), "").unwrap();
    fs::write(folder.join("idle.luau"), "function Step(dt) end\n").unwrap();
    let output = frost(&["run", "--headless", "--steps", "3", folder.join("game.toml").to_str().unwrap()]);
    assert!(output.status.success(), "a warning is not a failure");
    assert!(text(&output.stdout).starts_with("steps: 3\n"));
    let warned = text(&output.stderr);
    assert!(
        warned.starts_with("frost run: warning: W0308 idle.luau: the script defines no `step` function"),
        "{warned}"
    );
}

#[test]
fn check_lists_every_problem_with_its_file_and_line_and_exits_1_when_the_game_would_not_load() {
    // Every fixture is clean.
    for (fixture, files) in
        [("2d/game.toml", 3), ("pong/game.toml", 7), ("sprites/game.toml", 4), ("empty/scene.toml", 1)]
    {
        let clean = frost(&["check", fixtures().join("..").join(fixture).to_str().unwrap()]);
        assert_eq!(clean.status.code(), Some(0), "{fixture}: {}", text(&clean.stdout));
        // One line, readable with no docs: what was checked and what was not. The
        // profile's defaults are said only with `--explain-touch`.
        let said = text(&clean.stdout);
        assert_eq!(
            said,
            format!("checked {files} files: no problems (it loads and plays its first second; `frost test` plays the whole recording)\n")
                .replace("1 files", "1 file"),
        );
    }

    let folder = scratch("check");
    let write = |name: &str, contents: &str| fs::write(folder.join(name), contents).unwrap();
    write("game.toml", "scene = \"scene.toml\"\nscripts = [\"typo.luau\", \"idle.luau\", \"gone.luau\"]\nimages = [\"not.png\", \"gone.png\"]\n[input]\nactions = [\"jump\"]\n[input.keys]\njump = \"Spacebar\"\n");
    write("scene.toml", "[a]\nTransform = {}\n");
    write("typo.luau", "function step(dt)\n  local x = = 1\nend\n");
    write("idle.luau", "local x = 1\n");
    write("not.png", "this is text");
    let game = folder.join("game.toml");
    let found = frost(&["check", game.to_str().unwrap()]);
    assert_eq!(found.status.code(), Some(1), "{}", text(&found.stderr));
    let printed = text(&found.stdout);
    let lines: Vec<_> = printed.lines().collect();
    let at = |file: &str| slashed(&folder.join(file));
    let starts = [
        format!("{}:2: E0301", at("typo.luau")),
        format!("{}: E0401: cannot read {}", at("gone.luau"), at("gone.luau")),
        format!("{}: E0409: {} cannot be shown as a picture", at("not.png"), at("not.png")),
        format!("{}: E0401: cannot read {}", at("gone.png"), at("gone.png")),
        // The place once, then what the name most likely meant, then the list.
        format!(
            "{}:7: E0602: \"Spacebar\" is not a key name. Did you mean \"Space\"? Use a letter",
            at("game.toml")
        ),
        format!("{}: warning: W0308 idle.luau: the script defines no `step` function", at("idle.luau")),
        "checked 7 files: 5 errors, 1 warning".to_owned(),
    ];
    assert_eq!(lines.len(), starts.len(), "{printed}");
    for (line, start) in lines.iter().zip(&starts) {
        assert!(line.starts_with(start), "{line}\n  does not start with\n{start}");
    }
    // A file that is not there is said with the place that names it.
    assert!(lines[1].contains("), named at game.toml:2. Check the path"), "{}", lines[1]);
    assert!(lines[3].contains("), named at game.toml:3. Check the path"), "{}", lines[3]);

    // `--json` prints what `game.check` returns, in one line, with the same status.
    let json = frost(&["check", "--json", game.to_str().unwrap()]);
    assert_eq!(json.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_str(text(&json.stdout).trim_end()).unwrap();
    assert_eq!((report["errors"].as_u64(), report["warnings"].as_u64()), (Some(5), Some(1)));
    assert_eq!(
        report["problems"][0],
        serde_json::json!({"severity": "error", "code": "E0301", "file": "typo.luau", "line": 2,
            // The protocol's message keeps its place; the line printed says it once.
            "message": lines[0].replacen(&format!("{}:2: E0301: ", at("typo.luau")), "E0301 typo.luau line 2: ", 1)})
    );
    assert_eq!(report["problems"][5]["severity"], "warning");
    let clean = frost(&["check", "--json", fixtures().join("game.toml").to_str().unwrap()]);
    let mut report: serde_json::Value = serde_json::from_str(text(&clean.stdout).trim_end()).unwrap();
    assert!(report["took_ms"].is_u64(), "{report}");
    report.as_object_mut().unwrap().remove("took_ms");
    assert_eq!(
        report,
        serde_json::json!({"csharp": null, "errors": 0, "problems": [], "warnings": 0, "next": "frost test"})
    );
    assert_eq!(clean.status.code(), Some(0));

    // `--costs` adds what the game's files cost a download, as `costs` in the same line;
    // a game that does not load has no list of files, and is not costed.
    let costed = frost(&["check", "--json", "--costs", fixtures().join("game.toml").to_str().unwrap()]);
    assert_eq!(costed.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_str(text(&costed.stdout).trim_end()).unwrap();
    assert_eq!(report["costs"]["files"][0]["path"], "game.toml");
    assert!(report["costs"]["gzip"].as_u64().unwrap() > 0, "{report}");
    let broken = frost(&["check", "--json", "--costs", game.to_str().unwrap()]);
    assert_eq!(broken.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_str(text(&broken.stdout).trim_end()).unwrap();
    assert!(report.get("costs").is_none(), "{report}");

    // What `frost run` stops at is the first problem of the list, word for word.
    let run = frost(&["run", "--headless", "--steps", "1", game.to_str().unwrap()]);
    let stopped = text(&run.stderr);
    let message = stopped.trim_end().strip_prefix("frost run: ").unwrap();
    assert_eq!(report["problems"][0]["message"], message.lines().next().unwrap(), "{message}");

    let usage = frost(&["check"]);
    assert_eq!(usage.status.code(), Some(2));
    assert!(text(&usage.stderr).starts_with("frost check: E0501: which game?"));
}

#[test]
fn state_prints_what_the_scripts_keep_as_the_last_line() {
    let out = printed("5", &fixture(), &["--state"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(lines[3], r#"state: {"demo.luau":{"score":0}}"#);
    assert_eq!(printed("5", &fixture(), &[]).lines().count(), 3, "and only when asked for");
}

/// FNV-1a over bytes, as 16 hex digits.
fn hash(bytes: &[u8]) -> String {
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// `--wav` writes what a sound device would have been handed, were there one: every
/// sound, the streamed music, its hold and its fades, as a file that is the same bytes
/// on every run. The hash is the golden for the music fixture's sound; it moves when
/// the mixer, the decoder or the fixture changes what is heard, and only then.
#[test]
fn wav_writes_the_run_s_sound_as_the_same_file_every_time() {
    let folder = scratch("run_wav");
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/music/game.toml");
    let taped = |name: &str| {
        let file = folder.join(name);
        let said = printed("60", &game, &["--wav", file.to_str().unwrap()]);
        // How loud it gets, where 1 is all a machine can play.
        assert!(said.contains("peak: 0.512\nsteps: 60\nworld checksum: "), "{said}");
        fs::read(file).unwrap()
    };
    let (first, second) = (taped("a.wav"), taped("b.wav"));
    assert!(first == second, "two runs wrote different sound");
    // A header, then 60 steps of 800 moments of two 16-bit samples, at 48,000 a second.
    assert_eq!(first.len(), 44 + 60 * 800 * 4);
    assert_eq!(first[..4], *b"RIFF");
    assert_eq!(first[24..28], 48000u32.to_le_bytes());
    // The music is asked for in step 5: the four steps before it are silence, and the
    // step itself is not.
    let step = |number: usize| &first[44 + (number - 1) * 3200..][..3200];
    assert!((1..=4).all(|number| step(number).iter().all(|byte| *byte == 0)));
    assert!(step(5).iter().any(|byte| *byte != 0));
    assert_eq!(hash(&first), "9736b3e9d1643b0f");

    // A game with no sounds is that much silence, and the tape changes nothing else.
    let quiet = folder.join("quiet.wav");
    let said = printed("3", &fixture(), &["--wav", quiet.to_str().unwrap()]);
    assert_eq!(said, format!("peak: 0.000\n{}", printed("3", &fixture(), &[])));
    let quiet = fs::read(quiet).unwrap();
    assert_eq!(quiet.len(), 44 + 3 * 800 * 4);
    assert!(quiet[44..].iter().all(|byte| *byte == 0));
}

/// The golden for the mixer's limiter and a loop's low-pass: `fixtures/limiter`, whose
/// three hits at once over an engine note would sum past full scale, is written held
/// under its `[sound] limit`, the same bytes on every run. The hash moves when the
/// mixer or the fixture changes what is heard, and only then.
#[test]
fn wav_of_a_game_with_a_limit_is_held_under_it_and_is_the_same_file_every_time() {
    let folder = scratch("run_wav_limit");
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/limiter/game.toml");
    let taped = |name: &str| {
        let file = folder.join(name);
        let run = frost(&[
            "run",
            "--headless",
            "--steps",
            "180",
            "--wav",
            file.to_str().unwrap(),
            game.to_str().unwrap(),
        ]);
        assert!(text(&run.stdout).contains("peak: 0.800\nsteps: 180\n"), "{}", text(&run.stdout));
        assert!(!text(&run.stderr).contains("W0438"), "nothing is cut off: {}", text(&run.stderr));
        fs::read(file).unwrap()
    };
    let (first, second) = (taped("a.wav"), taped("b.wav"));
    assert!(first == second, "two runs wrote different sound");
    assert_eq!(hash(&first), "ef65197d39071d82");
}

#[test]
fn set_runs_the_recording_with_a_tuning_value_changed_from_before_the_scripts_load() {
    let folder = scratch("run-set");
    let game = folder.join("game.toml");
    fs::write(&game, "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n\n[tuning]\nspeed = { value = 2, min = 0, max = 10 }\n\n[input]\nactions = [\"go\"]\nrecording = [{ steps = 10, go = 1 }]\n").unwrap();
    fs::write(folder.join("scene.toml"), "[ball]\nTransform = { x = 0 }\n").unwrap();
    fs::write(folder.join("main.luau"), "print(\"loaded\")\nlocal AT_LOAD = tuning.speed\nfunction step(dt)\n    state.x = (state.x or 0) + tuning.speed\n    state.at_load = AT_LOAD\nend\n").unwrap();

    let plain = printed("10", &game, &["--state"]);
    assert!(plain.contains("\"at_load\":2") && plain.contains("\"x\":20"), "{plain}");
    assert_eq!(
        printed("10", &game, &["--state", "--set", "tuning.speed=2"]),
        plain,
        "the project's own value"
    );
    let tuned = printed("10", &game, &["--state", "--set", "tuning.speed=3.5"]);
    assert!(tuned.contains("\"at_load\":3.5") && tuned.contains("\"x\":35"), "{tuned}");
    let sum =
        |printed: &str| printed.lines().find(|line| line.starts_with("world checksum")).map(str::to_owned);
    assert!(sum(&plain).is_some() && sum(&tuned) != sum(&plain), "another value, another checksum");

    let run =
        |set: &str| frost(&["run", "--headless", "--steps", "10", "--set", set, game.to_str().unwrap()]);
    // The game is loaded once, with the value in place: the top of its script runs once.
    let once = text(&run("tuning.speed=3.5").stderr);
    assert_eq!(once.matches("loaded").count(), 1, "{once}");
    let over = text(&run("tuning.speed=11").stderr);
    assert!(over.contains("E0435: the tuning value `speed` cannot be 11: it is from 0 to 10."), "{over}");
    let unknown = text(&run("tuning.sped=1").stderr);
    assert!(unknown.contains("E0415") && unknown.contains("speed"), "{unknown}");
    assert_eq!(printed("10", &game, &["--state", "--set", "speed=3.5"]), tuned, "`tuning.` may be left out");
    let shape = text(&run("speed").stderr);
    assert!(shape.contains("`--set speed` is not a tuning value and a number."), "{shape}");
}

/// Each `--json` answer of `frost check` and `frost test` carries `took_ms`, the engine's own
/// time for the run in whole milliseconds. It is the one field that differs from run to
/// run: two runs of the same thing answer the same once it is taken out.
#[test]
fn every_json_answer_says_how_long_it_took_and_is_otherwise_the_same_run_to_run() {
    let game = fixtures().join("game.toml");
    let game = game.to_str().unwrap();
    let answer = |args: &[&str]| {
        let output = frost(args);
        let mut report: serde_json::Value =
            serde_json::from_str(String::from_utf8_lossy(&output.stdout).trim_end()).unwrap();
        let took = report.as_object_mut().unwrap().remove("took_ms");
        assert!(took.as_ref().is_some_and(serde_json::Value::is_u64), "{args:?}: {report}");
        report
    };
    for args in [
        vec!["check", "--json", game],
        vec!["check", "--json", "--costs", game],
        vec!["test", "--json", game],
    ] {
        assert_eq!(answer(&args), answer(&args), "{args:?}");
    }
}

/// `--frame` replays a recording in another frame than the one it was made in, and the game
/// sees its frame, so it plays differently: W0456 says so, and says to use `--size` for
/// bigger pictures of the same run. In the recording's own frame, or with nothing recorded,
/// it says nothing; `--size` never says it.
#[test]
fn a_recording_replayed_in_another_frame_is_said_to_play_differently() {
    let pointer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pointer/game.toml");
    let empty = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/empty/scene.toml");
    let said = |game: &Path, more: &[&str]| {
        let mut args = vec!["run", "--headless", "--steps", "3"];
        args.extend_from_slice(more);
        args.push(game.to_str().unwrap());
        let output = frost(&args);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let other = said(&pointer, &["--frame", "640x360"]);
    let warned = "frost run: warning: W0456 the recording was made in a 320 x 180 frame, and `--frame 640x360` plays it in another";
    assert!(other.contains(warned) && other.contains("use `--size 640x360` instead"), "{other}");
    assert!(!said(&pointer, &[]).contains("W0456"));
    assert!(!said(&pointer, &["--frame", "320x180"]).contains("W0456"), "the recording's own frame");
    assert!(!said(&pointer, &["--size", "640x360"]).contains("W0456"), "pictures of another size");
    assert!(!said(&empty, &["--frame", "640x360"]).contains("W0456"), "nothing recorded");
}

/// Same seed, same input, same outcome, at any picture size: a 2D game (Pong) and a 3D one
/// (Embers, whose interface is anchored to the frame's edges and whose camera's sides are
/// the frame's) run with `--size` at three sizes and shapes come to the run checksum they
/// come to at their own frame, and a picture asked for is that size.
#[test]
fn a_run_has_one_checksum_at_every_picture_size() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_sizes");
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).unwrap();
    for (game, steps) in [("pong", "240"), ("embers", "240")] {
        let path = fixtures.join(game).join("game.toml");
        let run = |more: &[&str]| {
            let mut args = vec!["run", "--headless", "--steps", steps];
            args.extend_from_slice(more);
            args.push(path.to_str().unwrap());
            let output = frost(&args);
            let said = String::from_utf8_lossy(&output.stdout).into_owned();
            let errors = String::from_utf8_lossy(&output.stderr);
            // A picture asked for needs a graphics adapter; the checksum does not.
            if !output.status.success() && errors.contains("E0201") {
                println!("SKIPPED {game} with {more:?}: this machine has no graphics adapter (E0201)");
                return None;
            }
            assert!(output.status.success(), "{said}{errors}");
            Some(said.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap().to_owned())
        };
        let own = run(&[]).unwrap();
        for (size, (width, height)) in
            [("1920x1080", (1920, 1080)), ("640x640", (640, 640)), ("540x1170", (540, 1170))]
        {
            let shot = out.join(format!("{game}-{size}.png"));
            let Some(sized) = run(&["--size", size, "--shot", shot.to_str().unwrap()]) else { continue };
            assert_eq!(sized, own, "{game} at {size}");
            if let Ok(bytes) = fs::read(&shot) {
                let sides = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap());
                assert_eq!((sides(16), sides(20)), (width, height), "{game} at {size}");
            }
        }
    }
}

/// Two copies of one model on one pose (and each holding a sword at a joint, which poses
/// both exactly and shares that pose) are bent on the device by one run of the frame's
/// joints: the same pictures and the same checksums run after run.
#[test]
fn two_copies_sharing_a_pose_are_the_same_picture_and_checksum_every_run() {
    let folder = scratch("twins");
    let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/art");
    fs::create_dir_all(folder.join("art")).unwrap();
    for file in ["figure.gltf", "floor.gltf"] {
        fs::copy(art.join(file), folder.join("art").join(file)).unwrap();
    }
    fs::write(
        folder.join("game.toml"),
        "space = \"3d\"\nscene = \"scene.toml\"\n[window]\nsize = [320, 240]\n",
    )
    .unwrap();
    let mut scene = String::from(concat!(
        "[camera]\nTransform = { y = 1.2, z = 4, turn = { x = -8 } }\nCamera = { fov = 40 }\n",
        "[floor]\nTransform = { y = -0.05, sx = 8, sy = 0.1, sz = 8 }\nMesh = { file = \"art/floor.gltf\" }\n",
        "[sun]\nTransform = { turn = { y = -60, x = -20 } }\n",
        "Light = { kind = \"sun\", color = 0xfff1e0, energy = 1.1, shadows = true, range = 9 }\n",
    ));
    for (name, x) in [("a", -0.5), ("b", 0.5)] {
        scene += &format!(
            "[{name}]\nTransform = {{ x = {x} }}\nMesh = {{ file = \"art/figure.gltf\" }}\nPose = {{ clip = \"walk\", time = 0.3 }}\n"
        );
        scene += &format!(
            "[{name}_sword]\nTransform = {{ y = -0.3, sx = 0.05, sy = 0.6, sz = 0.05 }}\nParent = {{ of = \"{name}\", joint = \"elbow_r\" }}\nMesh = {{ file = \"art/floor.gltf\" }}\n"
        );
    }
    fs::write(folder.join("scene.toml"), scene).unwrap();
    let game = folder.join("game.toml");
    let mut runs = Vec::new();
    for run in 0..3 {
        let (early, late) = (folder.join(format!("early{run}.png")), folder.join(format!("late{run}.png")));
        let shots = [format!("5={}", early.to_str().unwrap()), format!("20={}", late.to_str().unwrap())];
        let out = frost(&[
            "run",
            "--headless",
            "--steps",
            "20",
            "--shot",
            &shots[0],
            "--shot",
            &shots[1],
            game.to_str().unwrap(),
        ]);
        if text(&out.stderr).contains("E0201") {
            println!("SKIPPED: this machine has no graphics adapter");
            return;
        }
        assert!(out.status.success(), "{}", text(&out.stderr));
        runs.push((text(&out.stdout), fs::read(early).unwrap(), fs::read(late).unwrap()));
    }
    assert!(runs.iter().all(|run| *run == runs[0]), "every run the same pictures and checksums");
    assert_ne!(runs[0].1, runs[0].2, "and the figures walked");
}

/// A sound a script plays by its name written out, which the project does not list, is
/// found by reading the script: wherever in the run it would play, not only in the first
/// second `frost check` plays. A name made as the script runs is not followed.
#[test]
fn check_finds_a_sound_a_script_names_that_the_project_does_not_list() {
    let folder = scratch("check-sounds");
    let write = |name: &str, contents: &str| fs::write(folder.join(name), contents).unwrap();
    write("game.toml", "scene = \"scene.toml\"\nscripts = [\"main.luau\"]\n");
    write("scene.toml", "[a]\nTransform = {}\n");
    let late = "local n = 0\nfunction step(dt)\n  n += 1\n  if n > 6000 then\n    sound.play(\"sounds/late.wav\")\n  end\n  sound.play(\"sounds/\" .. n .. \".wav\", nil)\nend\n";
    write("main.luau", &late.replace("  sound.play(\"sounds/\" .. n .. \".wav\", nil)\n", ""));
    let found = frost(&["check", folder.join("game.toml").to_str().unwrap()]);
    let said = text(&found.stdout);
    assert_eq!(found.status.code(), Some(1), "{said}");
    assert!(
        said.starts_with(&format!(
            "{}:5: E0421: a script asked for the sound \"sounds/late.wav\", which was not loaded with the game.",
            slashed(&folder.join("main.luau"))
        )) && said.contains("(found in the script's text by `frost check`, without playing it.)\n"),
        "{said}"
    );
}
