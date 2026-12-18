//! A game in C# exported to the desktop, its scripts compiled ahead of time into one
//! library, held to .NET's analyzers of trimming and Native AOT. Built and run only with
//! the `dotnet` feature, on a machine that has the .NET SDK:
//! `cargo test -p frost_cli --features dotnet --test csharp_aot`. Every export here asks for
//! .NET (`FROST_FUSION_NATIVE=0`): a game Fusion compiles whole would otherwise be Fusion's.
#![cfg(feature = "dotnet")]

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// One export at a time: every one writes its projects in the same folder of the cache.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn frost(args: &[&str]) -> Output {
    // What the C# compiler writes stays in the build's own folder.
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("FROST_CACHE", cache)
        .env("FROST_FUSION_NATIVE", "0")
        .output()
        .expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A run's checksum as `frost run` prints it, with what it said on its standard error.
fn run_of(game: &Path, steps: u32) -> (String, String) {
    let output = frost(&["run", "--headless", "--steps", &steps.to_string(), game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    let sum =
        said.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap_or_default().to_owned();
    (sum, text(&output.stderr))
}

/// A game exported to the desktop into `out`, and what the export said: it must compile
/// its scripts with no warning of the compiler's or of the analyzers', from what is on
/// this machine, into the one library.
fn exported(source: &Path, out: &Path, scripts: &[&str]) -> String {
    let _ = fs::remove_dir_all(out);
    // With its recording, for `frost` to play it on, wherever the project keeps it; its files
    // loose, for `frost` to read (a sealed pack is the player's: `sealed` below).
    let exported = frost(&[
        "export",
        "desktop",
        source.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--recording",
        "--files",
        "loose",
    ]);
    let said = text(&exported.stderr);
    assert!(exported.status.success(), "{said}{}", text(&exported.stdout));
    let native = format!("csharp/scripts.{}", std::env::consts::DLL_EXTENSION);
    assert!(said.contains(&format!("compiled {} ahead of time into {native}", scripts.join(", "))), "{said}");
    assert!(said.contains("nothing was fetched"), "{said}");
    assert!(out.join("game").join(&native).is_file(), "{said}");
    // The one library, for every script.
    let libraries = fs::read_dir(out.join("game/csharp")).unwrap().count();
    assert_eq!(libraries, 1, "{said}");
    said
}

/// The game exported sealed (the default) into `out`: the player, with nothing of .NET on
/// the path, plays `game/game.pack` and the library beside it to `kept`, the run's checksum
/// at `steps`.
fn sealed(source: &Path, out: &Path, game: &str, steps: u32, kept: &str) {
    let _ = fs::remove_dir_all(out);
    let exported = frost(&[
        "export",
        "desktop",
        source.to_str().unwrap(),
        "--out",
        out.to_str().unwrap(),
        "--recording",
    ]);
    assert!(exported.status.success(), "{}", text(&exported.stderr));
    assert!(out.join("game/game.pack").is_file() && !out.join("game/game.toml").exists());
    let program = out.join(format!("{game}{}", std::env::consts::EXE_SUFFIX));
    let picture = out.join("picture.png");
    let played = Command::new(&program)
        .args(["--picture-at", &steps.to_string(), "--out", picture.to_str().unwrap()])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", out)
        .output()
        .unwrap();
    let said = text(&played.stderr) + &text(&played.stdout);
    if said.contains("E0201") {
        return eprintln!("skipped the sealed player's run: no graphics adapter");
    }
    assert!(played.status.success(), "{said}");
    assert!(said.contains(&format!("run checksum {kept}")), "{game} sealed: {said}");
}

/// What `game.info` says of each C# script of the game: "ahead" or "runtime".
fn ran(game: &Path) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.info\"}\n")
        .unwrap();
    let info: serde_json::Value = serde_json::from_slice(&child.wait_with_output().unwrap().stdout).unwrap();
    info["result"]["csharp"]["scripts"].clone()
}

#[test]
fn every_game_in_csharp_exported_to_the_desktop_plays_compiled_ahead_of_time_to_its_own_checksum_with_no_dotnet(
) {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp");
    for (game, script, shot) in [
        ("asked", "asked.cs", None),
        // `string.Compare`'s and `CompareTo`'s very numbers, not only their signs.
        ("compare", "compare.cs", None),
        ("embers", "main.cs", None),
        ("kit", "flight.cs", None),
        ("lent", "main.cs", None),
        // Not-a-numbers made every way, their bits read by the engine's rule.
        ("nans", "nans.cs", None),
        // What a script does as a scene starts, eight scenes in its run.
        ("scenes", "scenes.cs", None),
        ("truths", "main.cs", None),
        ("vigil", "main.cs", Some(("wave-4", 2600))),
        ("wheels", "drive.cs", None),
        // Changes the engine refuses when they are handed over, caught and not.
        ("written", "written.cs", None),
    ] {
        let source = fixtures.join(game).join("game.toml");
        let project = fs::read_to_string(&source).unwrap();
        let replay = project.lines().find(|line| line.starts_with("replay = ")).unwrap();
        let field = |name: &str| {
            replay
                .split(&format!("{name} = "))
                .nth(1)
                .unwrap()
                .split([',', ' '])
                .next()
                .unwrap()
                .trim_matches('"')
                .to_owned()
        };
        let (steps, kept): (u32, String) = (field("steps").parse().unwrap(), field("checksum"));
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("frost_test_aot_{game}"));
        // No warning of the compiler's or of the analyzers of trimming and Native AOT, for the
        // script nor for the engine's side of it (`Aot.cs`), and nothing asked of the network.
        let said = exported(&source, &out, &[script]);
        assert!(!said.contains("warning"), "{game}: {said}");
        // The exported game, played by `frost` on its recording: every step's world is the one
        // the game is kept to, since the run's checksum sums them all.
        let (aot, told) = run_of(&out.join("game/game.toml"), steps);
        assert!(told.contains(&format!("{script} ran compiled ahead of time")), "{told}");
        assert_eq!(aot, kept, "{game}: compiled ahead of time, the game's own run");
        assert_eq!(ran(&out.join("game/game.toml")), serde_json::json!({ script: "ahead" }), "{game}");

        // The player itself, with nothing of .NET on the path or in its environment.
        let program = out.join(format!("{game}{}", std::env::consts::EXE_SUFFIX));
        if let Some((name, at)) = shot {
            let picture = out.join("picture.png");
            let played = Command::new(&program)
                .args(["--picture-at", &at.to_string(), "--out", picture.to_str().unwrap()])
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", &out)
                .output()
                .unwrap();
            let said = text(&played.stderr) + &text(&played.stdout);
            if said.contains("E0201") {
                eprintln!("skipped the player's picture: no graphics adapter");
            } else {
                assert!(played.status.success(), "{said}");
                let pixels = |file: &Path| frost_assets::image::decode(&fs::read(file).unwrap()).unwrap();
                let kept = fixtures.join(game).join("shots").join(format!("{name}.png"));
                assert!(
                    pixels(&picture) == pixels(&kept),
                    "{game}: the player's step {at} is the shot `{name}`"
                );
            }
        }

        // Sealed, as a game ships: the player plays the pack, its C# from the library beside
        // it, to the game's own run.
        sealed(&source, &out.with_extension("sealed"), game, steps, &kept);

        // A script changed after the export is not the one compiled: `frost` compiles it
        // now, and plays the same game.
        let changed = out.join("game").join(script);
        let mut text_of = fs::read_to_string(&changed).unwrap();
        text_of.push_str("\n// changed\n");
        fs::write(&changed, text_of).unwrap();
        let (again, told) = run_of(&out.join("game/game.toml"), steps);
        assert!(!told.contains("ahead of time"), "{told}");
        assert_eq!(again, kept, "{game}: compiled now, the same run");
    }
}

/// A second script for the car, with a class of the same name as `drive.cs`'s and statics
/// of its own, which a game loaded again starts with as written (else `W0317`).
const WATCH: &str = r#"using Coldwave;

public static class Drive
{
    static double seen;

    public static void OnRestore() => seen = 0;

    public static void Step(float dt)
    {
        seen += 1;
        Thing tally = World.Find("tally");
        if (seen % 7 == 0) World.Set(tally, "Tally", "flown", World.Get(tally, "Tally", "flown") + 1);
    }
}
"#;

/// The car of `fixtures/csharp/wheels` with the scripts `scripts` (`watch.cs` is `body`),
/// in a folder of its own: its replay and checkpoints are left out, being another game's.
fn car(folder: &str, scripts: &[&str], body: &str) -> std::path::PathBuf {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/wheels");
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    let _ = fs::remove_dir_all(&game);
    fs::create_dir_all(&game).unwrap();
    for name in ["drive.cs", "scene.toml"] {
        fs::copy(from.join(name), game.join(name)).unwrap();
    }
    fs::write(game.join("watch.cs"), body).unwrap();
    let mut project = String::new();
    let mut checkpoints = false;
    for line in fs::read_to_string(from.join("game.toml")).unwrap().lines() {
        if checkpoints || line.starts_with("checkpoints = [") {
            checkpoints = line != "]";
            continue;
        }
        if line.starts_with("replay = ") || line.starts_with("shots = ") {
            continue;
        }
        match line.starts_with("scripts = ") {
            true => project.push_str(&format!("scripts = {scripts:?}\n")),
            false => project.push_str(&format!("{line}\n")),
        }
    }
    let game = game.join("game.toml");
    fs::write(&game, project).unwrap();
    game
}

#[test]
fn a_game_with_two_scripts_in_csharp_is_one_library_with_one_runtime_and_plays_as_compiled_now() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let game = car("frost_test_aot_two_game", &["drive.cs", "watch.cs"], WATCH);
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_two");
    let said = exported(&game, &out, &["drive.cs", "watch.cs"]);
    assert!(!said.contains("warning"), "{said}");
    let (aot, told) = run_of(&out.join("game/game.toml"), 600);
    for script in ["drive.cs", "watch.cs"] {
        assert!(told.contains(&format!("{script} ran compiled ahead of time")), "{told}");
    }
    assert_eq!(
        ran(&out.join("game/game.toml")),
        serde_json::json!({ "drive.cs": "ahead", "watch.cs": "ahead" })
    );
    let (jit, told) = run_of(&game, 600);
    assert!(!told.contains("ahead of time"), "{told}");
    assert_eq!(aot, jit, "two scripts compiled ahead of time and now, the same run");
    // Each its own: the second one's statics counted its own steps, so the run is not the car's.
    assert_ne!(aot, "f003dbc06a1a2046");

    // One script changed is compiled now, the other still played from the library.
    let changed = out.join("game/watch.cs");
    fs::write(&changed, format!("{WATCH}// changed\n")).unwrap();
    let (again, told) = run_of(&out.join("game/game.toml"), 600);
    assert!(told.contains("drive.cs ran compiled ahead of time") && !told.contains("watch.cs ran"), "{told}");
    assert_eq!(again, jit);
}

/// Lifts the camera by the ground's height under the hill's top, or far up where the
/// script is answered no ground.
const ASK: &str = r#"using Coldwave;

public static class Ask
{
    public static void Step(float dt)
    {
        GroundAt? under = Ground.At(0, 0);
        World.Set(World.Find("camera"), "Transform", "y", under is null ? 60 : 7 + under.Value.Height);
    }
}
"#;

#[test]
fn the_player_answers_a_script_compiled_ahead_of_time_the_ground_as_frost_does() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // `fixtures/ground` with the one script, in a folder of its own, without its recording.
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ground");
    let game = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_ground_game");
    let _ = fs::remove_dir_all(&game);
    fs::create_dir_all(game.join("art")).unwrap();
    for name in ["scene.toml", "art/crate.gltf", "art/hill.ground.toml", "art/hill.png"] {
        fs::copy(from.join(name), game.join(name)).unwrap();
    }
    fs::write(game.join("ask.cs"), ASK).unwrap();
    let mut project = String::new();
    let mut checkpoints = false;
    for line in fs::read_to_string(from.join("game.toml")).unwrap().lines() {
        if checkpoints || line.starts_with("checkpoints = [") {
            checkpoints = line != "]";
            continue;
        }
        if line.starts_with("replay = ") || line.starts_with("shots = ") {
            continue;
        }
        match line.starts_with("scripts = ") {
            true => project.push_str("scripts = [\"ask.cs\"]\n"),
            false => project.push_str(&format!("{line}\n")),
        }
    }
    let game = game.join("game.toml");
    fs::write(&game, project).unwrap();
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_ground");
    exported(&game, &out, &["ask.cs"]);

    // The step's picture as `frost` draws it, its scripts compiled now, and as the player
    // does, which has the library alone: the camera stands where the ground said.
    let pixels = |file: &Path| frost_assets::image::decode(&fs::read(file).unwrap()).unwrap();
    let (ours, theirs) = (out.join("frost.png"), out.join("player.png"));
    let drawn = frost(&[
        "run",
        "--headless",
        "--steps",
        "5",
        "--shot",
        ours.to_str().unwrap(),
        game.to_str().unwrap(),
    ]);
    let said = text(&drawn.stderr) + &text(&drawn.stdout);
    if said.contains("E0201") {
        eprintln!("skipped the player's ground: no graphics adapter");
        return;
    }
    assert!(drawn.status.success(), "{said}");
    let program = out.join(format!("frost_test_aot_ground_game{}", std::env::consts::EXE_SUFFIX));
    let played = Command::new(&program)
        .args(["--picture-at", "5", "--out", theirs.to_str().unwrap()])
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &out)
        .output()
        .unwrap();
    assert!(played.status.success(), "{}{}", text(&played.stderr), text(&played.stdout));
    assert!(pixels(&ours) == pixels(&theirs), "the player's camera is not where the ground put `frost`'s");
}

#[test]
fn what_trimming_or_native_aot_cannot_keep_is_warned_of_as_a_script_is_compiled_ahead_of_time() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // A type found by a name only known as the game runs: Native AOT may have trimmed it away.
    let reflected = "using Coldwave;\n\npublic static class Drive\n{\n    public static void Step(float dt)\n    {\n        var type = System.Type.GetType(World.Find(\"tally\").ToString());\n        World.Print(type?.Name ?? \"\");\n    }\n}\n";
    let game = car("frost_test_aot_warned_game", &["watch.cs"], reflected);
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_warned");
    let said = exported(&game, &out, &["watch.cs"]);
    assert!(said.contains("watch.cs(7,20): warning IL2057"), "{said}");
}

/// One answer of `fixtures/csharp/text`: a number, or a text.
#[derive(Debug)]
enum Said {
    Number(f64),
    Text(&'static str),
}

/// What C# makes of text where no rule is named, as `fixtures/csharp/text/main.cs` asks it
/// and in its order: .NET's answers with invariant globalization, which is every route's.
/// A text is compared by its code units (a soft hyphen, U+00AD, is a character like any
/// other, capitals come before small letters and accented ones after `z`), case is .NET's
/// own table (the long s, U+017F, keeps its shape), a number and a date are written one
/// way, a comma groups thousands, and no culture can be made.
const SAID: &[(&str, Said)] = &[
    ("starts", Said::Number(0.0)),
    ("ends", Said::Number(0.0)),
    ("index", Said::Number(-1.0)),
    ("index_soft", Said::Number(-1.0)),
    ("last", Said::Number(-1.0)),
    ("contains", Said::Number(0.0)),
    ("starts_accent", Said::Number(0.0)),
    ("compare_to", Said::Number(1.0)),
    ("compare", Said::Number(1.0)),
    ("compare_case", Said::Number(1.0)),
    ("compare_ignoring", Said::Number(0.0)),
    ("compare_hyphen", Said::Number(-1.0)),
    ("equals_invariant", Said::Number(0.0)),
    ("equals_ignoring", Said::Number(1.0)),
    ("ignoring_marks", Said::Number(1.0)),
    ("comparer", Said::Number(1.0)),
    ("culture_comparer", Said::Number(1.0)),
    ("upper", Said::Text("STRA\u{df}E \u{c9}\u{c0} \u{1c4} \u{17f} \u{131} I \u{3a3} \u{178}0")),
    ("lower", Said::Text("\u{130} i \u{3c3} \u{e9} \u{1c6} \u{df} \u{ff}0")),
    ("upper_invariant", Said::Text("STRA\u{df}E \u{c9}\u{c0} \u{1c4} \u{17f} \u{131} I \u{3a3} \u{178}0")),
    ("lower_invariant", Said::Text("\u{130} i \u{3c3} \u{e9} \u{1c6} \u{df} \u{ff}0")),
    ("dotless_upper", Said::Number(305.0)),
    ("dotted_lower", Said::Number(304.0)),
    ("i_upper", Said::Number(73.0)),
    ("capital_i_lower", Said::Number(105.0)),
    ("long_s_upper", Said::Number(383.0)),
    ("title", Said::Text("Hello W\u{f6}rld \u{1c5}x0")),
    ("normalized_length", Said::Number(3.0)),
    ("sorted", Said::Text("Resume,Zoo,apple,co-op,coop,co\u{ad}op,eclair,resume,r\u{e9}sum\u{e9},zebra,\u{c4}pfel,\u{d6}l,\u{e9}clair")),
    ("sorted_as_ordinal", Said::Number(1.0)),
    ("array_sorted", Said::Text("Resume,Zoo,apple,co-op,coop,co\u{ad}op,eclair,resume,r\u{e9}sum\u{e9},zebra,\u{c4}pfel,\u{d6}l,\u{e9}clair")),
    ("ordered", Said::Text("Resume,Zoo,apple,co-op,coop,co\u{ad}op,eclair,resume,r\u{e9}sum\u{e9},zebra,\u{c4}pfel,\u{d6}l,\u{e9}clair")),
    ("set_first", Said::Text("Resume")),
    ("number", Said::Text("1234567.891")),
    ("single", Said::Text("0.1")),
    ("interpolated", Said::Text("0.1|1.5|-1234567.891|1.234567891E+21|3.4028235E+38|0.3|13")),
    ("grouped", Said::Text("1,234,567.89")),
    ("currency", Said::Text("\u{a4}1,234,567.89")),
    ("percent", Said::Text("50 %")),
    ("money", Said::Text("1.50")),
    ("formatted", Said::Text("1,234,567.9|1.23E+006|0.100")),
    ("date", Said::Text("12/06/2026 13:05:09")),
    ("date_long", Said::Text("Sunday, 06 December 2026")),
    ("date_named", Said::Text("December Sunday PM|12/06/2026 13:05|12/06/2026")),
    ("span", Said::Text("01:02:05.5000000")),
    ("parsed_comma", Said::Number(15.0)),
    ("parsed_point", Said::Number(1.5)),
    ("tried_comma", Said::Number(15.0)),
    ("whole_comma", Said::Number(1.0)),
    ("converted", Said::Number(25.0)),
    ("parsed_date", Said::Number(6.0)),
    ("culture_named", Said::Number(0.0)),
    ("turkish", Said::Number(1.0)),
    ("turkish_upper", Said::Text("")),
];

/// The fields of the one `Said` after `steps` steps, asked of `frost serve`.
fn said(game: &Path, steps: u32) -> serde_json::Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let asked = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"game.step\",\"params\":{{\"steps\":{steps}}}}}\n{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"world.get\",\"params\":{{\"entity\":\"said\",\"component\":\"Said\"}}}}\n"
    );
    child.stdin.take().unwrap().write_all(asked.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let answers = text(&output.stdout);
    let last = answers.lines().last().unwrap_or_else(|| panic!("{}", text(&output.stderr)));
    let answer: serde_json::Value = serde_json::from_str(last).unwrap();
    answer["result"]["components"]["Said"].clone()
}

#[test]
fn text_with_no_rule_named_is_one_world_under_frost_and_exported_to_the_desktop() {
    // Before: `frost` ran C# with the system's Unicode library and an export without, so
    // `("\u{ad}Pad").StartsWith("Pad")` was true in `frost run` and false in the game a
    // player got. Both are .NET with invariant globalization now, and this holds them to it:
    // every answer by its name, to the table above, and the two runs to one checksum.
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/text/game.toml");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_text");
    let told = exported(&source, &out, &["main.cs"]);
    assert!(!told.contains("warning"), "{told}");
    let shipped = out.join("game/game.toml");
    assert_eq!(ran(&shipped), serde_json::json!({ "main.cs": "ahead" }));

    let (host, ahead) = (said(&source, 4), said(&shipped, 4));
    for (field, answer) in SAID {
        let wanted = match answer {
            Said::Number(number) => serde_json::json!(number),
            Said::Text(text) => serde_json::json!(text),
        };
        assert_eq!(host[field], wanted, "`{field}` under frost run");
        assert_eq!(ahead[field], wanted, "`{field}` compiled ahead of time, in the exported game");
    }
    // Every answer the script gives is in the table.
    assert_eq!(host.as_object().map(serde_json::Map::len), Some(SAID.len()), "{host}");

    // And the whole of both worlds at every step: the run the project records.
    let project = fs::read_to_string(&source).unwrap();
    let (now, told) = run_of(&source, 4);
    assert!(!told.contains("ahead of time"), "{told}");
    let (aot, told) = run_of(&shipped, 4);
    assert!(told.contains("main.cs ran compiled ahead of time"), "{told}");
    assert_eq!(aot, now, "compiled ahead of time and by frost, the same run");
    assert!(project.contains(&format!("replay = {{ steps = 4, checksum = \"{now}\"")), "{now}: {project}");
}

/// The world's checksum `frost serve` answers each of `asks` with, in order: a command and
/// its parameters each, of one session of the game.
fn sums(game: &Path, asks: &[(&str, serde_json::Value)]) -> Vec<String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["serve", game.to_str().unwrap()])
        .env("FROST_CACHE", Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut requests = String::new();
    for (id, (method, params)) in asks.iter().enumerate() {
        let request = serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        requests += &format!("{request}\n");
    }
    child.stdin.take().unwrap().write_all(requests.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    let answers = text(&output.stdout);
    let sums: Vec<String> = answers
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter_map(|answer| answer["result"]["checksum"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(sums.len(), asks.len(), "{answers}{}", text(&output.stderr));
    sums
}

/// Scripts compiled ahead of time are loaded once for the program, so a game loaded
/// again finds their static fields as the game before left them, where scripts compiled
/// now start anew. The engine calls `OnRestore` of such a script before anything else of
/// it in the game loaded again, as after a put back: `fixtures/csharp/again` keeps in a
/// static field the width it last gave its mark, emptied only there, and without the call
/// plays its first twenty steps after a reset with the scene's width.
#[test]
fn a_game_loaded_again_with_scripts_compiled_ahead_of_time_plays_as_one_whose_program_started_anew() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/again/game.toml");
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_again");
    exported(&source, &out, &["main.cs"]);
    let game = out.join("game/game.toml");
    assert_eq!(ran(&game), serde_json::json!({ "main.cs": "ahead" }));
    let step = |step: u32| ("game.seek", serde_json::json!({ "step": step }));
    let reset = ("game.reset", serde_json::json!({}));
    // Compiled now, each load is a program of its own to the script.
    let anew = sums(&source, &[step(10), reset.clone(), step(70)]);
    let again = sums(&game, &[step(70), reset.clone(), step(10), reset, step(70)]);
    assert_eq!(again[0], anew[2], "the first game of the program");
    assert_eq!(again[2], anew[0], "step 10 of the game loaded again");
    assert_eq!(again[4], anew[2], "step 70 of the game loaded a third time");
}

/// `frost test --exported GAME`, with what it printed.
fn tested(game: &Path) -> (bool, String) {
    let output = frost(&["test", "--exported", game.to_str().unwrap()]);
    (output.status.success(), text(&output.stdout) + &text(&output.stderr))
}

/// `frost test --exported` is the test above as a command of the engine's, for any
/// game: it exports the game, plays the scripts compiled ahead of time, again after a
/// reset and after seeks, and holds every world to the one `frost` has. The fixture, which
/// empties its cache in `OnRestore`, passes. The same game with that method taken away
/// holds its recorded run under `frost`, as ever, and fails exported, at the first step
/// of the game loaded again, with the value: the mark is never given its width there.
/// `frost check` warns of that script's field (`W0317`) and not of the fixture's.
#[test]
fn a_static_field_left_by_the_game_before_fails_the_exported_game_with_the_step_and_the_value() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/again");
    let (passed, said) = tested(&fixture.join("game.toml"));
    assert!(passed, "{said}");
    assert!(
        said.contains("game.toml: ok: exported for the desktop, 70 steps to run checksum 2776acfda723efdb; the same again after a reset, and at steps 35, 0 and 70 after seeks\n"),
        "{said}"
    );
    let checked = frost(&["check", fixture.join("game.toml").to_str().unwrap()]);
    assert!(!(text(&checked.stdout) + &text(&checked.stderr)).contains("W0317"), "{checked:?}");

    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_aot_left");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    for name in ["game.toml", "scene.toml"] {
        fs::copy(fixture.join(name), folder.join(name)).unwrap();
    }
    let script = fs::read_to_string(fixture.join("main.cs")).unwrap();
    let forgets = "    public static void OnRestore() => shown = -1;\n";
    assert!(script.contains(forgets));
    fs::write(folder.join("main.cs"), script.replace(forgets, "")).unwrap();
    let game = folder.join("game.toml");
    // Under `frost` it is the fixture's own run: every load compiles the script anew.
    assert_eq!(run_of(&game, 70).0, "2776acfda723efdb");
    let (passed, said) = tested(&game);
    assert!(!passed, "{said}");
    assert!(
        said.contains("game.toml: FAILED: exported for the desktop the game goes another way at step 1, played again after a reset: `mark.Rect.w` is 2.0 exported and 4.0 under `frost`. The world's checksum there is "),
        "{said}"
    );
    assert!(said.contains("tested 1 game exported: 1 failed\n"), "{said}");
    let checked = frost(&["check", game.to_str().unwrap()]);
    let warned = text(&checked.stdout) + &text(&checked.stderr);
    assert!(
        warned.contains("W0317 main.cs: line 14: `shown` is a static field that `Step` writes and `OnRestore` does not put back"),
        "{warned}"
    );
}

/// What the world keeps of a `[FusionCompile]` class's static fields is the same
/// compiled ahead of time. `statics` keeps a struct of its own, a tuple, a class with type
/// parameters and a dictionary the walk makes anew, which a library trimmed of their
/// fields' metadata and constructors kept otherwise from step 0; `churn` is put back to
/// its fields as before any step when the game is loaded again, which the library, loaded
/// once, had kept as the game before left them.
#[test]
fn a_fusion_class_static_fields_are_the_world_frost_keeps_in_a_game_exported_and_loaded_again() {
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp");
    let games = ["statics", "churn"].map(|name| fixtures.join(name).join("game.toml"));
    let mut args = vec!["test", "--exported"];
    args.extend(games.iter().map(|game| game.to_str().unwrap()));
    let output = frost(&args);
    let said = text(&output.stdout) + &text(&output.stderr);
    assert!(output.status.success(), "{said}");
    assert!(said.contains("tested 2 games exported: all passed\n"), "{said}");
}
