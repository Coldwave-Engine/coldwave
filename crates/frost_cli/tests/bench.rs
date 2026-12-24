//! `frost bench` as a real process, and the stress games it is for.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .current_dir(root())
        .output()
        .expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_bench_times_the_step_and_each_stage_and_plays_the_game_frost_run_plays() {
    let out = frost(&["bench", "--json", "--steps", "90", "--warm", "10", "fixtures/pong/game.toml"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said: Value = serde_json::from_slice(&out.stdout).unwrap();
    let game = &said["games"][0];
    assert_eq!(
        (game["key"].as_str(), game["steps"].as_u64(), game["warm"].as_u64()),
        (Some("pong"), Some(90), Some(10))
    );
    // Without --sound nothing is mixed, so there is no peak to say.
    assert!(game["sound_peak"].is_null(), "{game}");
    let spans: Vec<&str> =
        game["spans_ms"].as_array().unwrap().iter().map(|row| row["name"].as_str().unwrap()).collect();
    // The whole frame, the step, every stage of it in the order it runs, then the rest.
    let first =
        ["frame", "step", "input", "ui", "physics", "scripts", "animation", "layout", "events", "sound"];
    assert_eq!(spans[..first.len()], first, "{spans:?}");
    assert!(spans.contains(&"script pong.luau"), "{spans:?}");
    for row in game["spans_ms"].as_array().unwrap() {
        let (median, p99, worst) =
            (row["median"].as_f64().unwrap(), row["p99"].as_f64().unwrap(), row["worst"].as_f64().unwrap());
        assert!(0.0 <= median && median <= p99 && p99 <= worst, "{row}");
    }
    assert!(
        game["steps_per_second"].as_f64().unwrap() > 0.0 && game["script_bytes"].as_u64().unwrap() > 0,
        "{game}"
    );
    assert!(game["allocations"].is_null(), "not counted, and said so");
    // What the engine counts itself: pong is two paddles, a ball, walls and its texts.
    let sizes = &game["sizes"];
    assert!(sizes["entities"].as_u64().unwrap() >= 3 && sizes["bodies"].as_u64() == Some(0), "{sizes}");
    assert_eq!(sizes["script_bytes"], game["script_bytes"]);
    assert_eq!((said["passed"].as_bool(), said["checked"].as_array().map(Vec::len)), (Some(true), Some(0)));

    // Measuring changes nothing: the world is the one `frost run` comes to.
    let ran = text(&frost(&["run", "--headless", "--steps", "90", "fixtures/pong/game.toml"]).stdout);
    let world = ran.lines().find_map(|line| line.strip_prefix("world checksum: ")).unwrap();
    assert_eq!(game["world_checksum"].as_str(), Some(world));

    // As text: a line for the game, one for the machine, then a row a span.
    let out = frost(&["bench", "--steps", "40", "fixtures/pong/game.toml"]);
    let said = text(&out.stdout);
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines[0].starts_with("fixtures/pong/game.toml: 40 steps (30 to warm up, not measured), "),
        "{said}"
    );
    assert!(lines[0].contains("as a played game steps (not checksumming the world each step"), "{said}");
    assert!(lines[1].contains("load average ") && lines[1].ends_with("allocations: not counted"), "{said}");
    assert!(lines[2].starts_with("  at the end: entities "), "{said}");
    // The slowest step is named with its place, so that it can be gone to.
    let slowest = lines[3].strip_prefix("  slowest: ").unwrap_or_else(|| panic!("{said}"));
    let step: u64 =
        slowest.split(" at step ").nth(1).and_then(|rest| rest.split(':').next()?.parse().ok()).unwrap();
    assert!((31..=40).contains(&step), "a measured step: {said}");
    assert!(lines[4].ends_with("(ms a step)"), "{said}");
}

/// macOS's own sandbox, which can refuse a program the card's driver.
const SANDBOX: &str = "/usr/bin/sandbox-exec";

/// `frost` where no program finds a graphics card, as in an agent's sandbox: under one that
/// refuses the card's driver where this machine has it; elsewhere this machine as it is,
/// which may have a card.
fn blind(args: &[&str]) -> Output {
    if !Path::new(SANDBOX).exists() {
        return frost(args);
    }
    Command::new(SANDBOX)
        .args(["-p", "(version 1)(allow default)(deny iokit-open*)", env!("CARGO_BIN_EXE_frost")])
        .args(args)
        .current_dir(root())
        .output()
        .expect("sandbox-exec runs")
}

#[test]
fn a_profile_with_no_graphics_card_tells_the_scripts_cost_and_that_drawing_was_not_measured() {
    let doctor = blind(&["doctor"]);
    if !text(&doctor.stdout).contains("no graphics adapter") {
        if Path::new(SANDBOX).exists() {
            panic!("the sandbox hides the card: {}{}", text(&doctor.stdout), text(&doctor.stderr));
        }
        return println!("SKIPPED a_profile_with_no_graphics_card_...: this machine has a graphics adapter");
    }
    let game = "fixtures/pong/game.toml";
    let out = blind(&["profile", "summary", game, "--steps", "90", "--json"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said: Value = serde_json::from_slice(&out.stdout).unwrap();
    let summary = &said["summary"];
    let why = summary["gpu_unavailable"].as_str().unwrap();
    assert!(why.contains("E0201") && why.contains("nothing was drawn"), "{why}");
    assert!(summary["text"].as_str().unwrap().contains(why), "{summary}");
    assert!(summary["bound"].is_null() && summary["frame"]["gpu_ms"].is_null(), "{summary}");
    assert_eq!((&summary["frames"], &summary["counters"]["draw_calls"]), (&60.into(), &0.into()));
    let top = summary["top"].as_array().unwrap();
    assert!(top.iter().any(|cost| cost["at"].as_str().is_some_and(|at| at.contains(".luau"))), "{summary}");
    assert!(top.iter().all(|cost| cost["name"] != "draw" && cost["name"] != "gpu.wait"), "{summary}");
    let words = blind(&["profile", "summary", game, "--steps", "90"]);
    assert!(text(&words.stdout).contains("90 steps played, none drawn"), "{}", text(&words.stdout));
    // Held to a budget it cannot say that a frame fits; the steps alone can break one.
    for (budget, verdict) in [("1000", "unknown"), ("0", "over")] {
        let out = blind(&["profile", game, "--steps", "90", "--budget-ms", budget, "--json"]);
        assert!(out.status.success(), "{}", text(&out.stderr));
        let said: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(said["verdict"], verdict, "{said}");
    }
}

#[test]
fn check_holds_a_game_to_the_budgets_that_name_it_and_only_reports_without_one() {
    // The checkout's budgets.toml has no `perf.` key for pong: nothing is held.
    let out = frost(&["bench", "--check", "--steps", "40", "fixtures/pong/game.toml"]);
    let said = text(&out.stdout);
    assert!(out.status.success(), "{said}{}", text(&out.stderr));
    assert!(
        said.ends_with("no `perf.` key in budgets.toml names one of these games: nothing is held yet\n"),
        "{said}"
    );

    // Beside a budgets.toml that asks the impossible, it fails with status 1 and says by how much.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bench");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("pong/sounds")).unwrap();
    for entry in
        fs::read_dir(root().join("fixtures/pong")).unwrap().flatten().filter(|entry| entry.path().is_file())
    {
        fs::copy(entry.path(), folder.join("pong").join(entry.file_name())).unwrap();
    }
    for entry in fs::read_dir(root().join("fixtures/pong/sounds")).unwrap().flatten() {
        fs::copy(entry.path(), folder.join("pong/sounds").join(entry.file_name())).unwrap();
    }
    let bench = |budgets: &str| {
        fs::write(folder.join("budgets.toml"), budgets).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
        command.args(["bench", "--check", "--steps", "40", "pong/game.toml"]).current_dir(&folder);
        command.output().unwrap()
    };
    let out = bench("[perf]\npong_step_ms = 0.000001\n");
    let said = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("FAIL  perf.pong_step_ms <= 0.000001: a median step of "), "{said}");
    let out = bench("[perf]\npong_step_ms = 100000\n");
    let said = text(&out.stdout);
    assert!(
        out.status.success() && said.contains("ok    perf.pong_step_ms <= 100000: a median step of "),
        "{said}"
    );
}

/// The stress games are games: each is a project file with a replay, which is how
/// `frost test stress` and `frost bench stress` find it, and none is under `fixtures/`,
/// where every test of the fixtures would play it.
#[test]
fn every_stress_game_is_a_project_with_a_replay_and_none_is_a_fixture() {
    let mut found = Vec::new();
    for folder in fs::read_dir(root().join("stress")).unwrap().flatten() {
        for file in fs::read_dir(folder.path()).into_iter().flatten().flatten() {
            let path = file.path();
            let project = path.extension().is_some_and(|extension| extension == "toml")
                && frost_remote::Session::replayed(&fs::read_to_string(&path).unwrap());
            if project {
                found.push(format!(
                    "{}/{}",
                    folder.file_name().to_string_lossy(),
                    file.file_name().to_string_lossy()
                ));
            }
        }
    }
    found.sort();
    let all = [
        "animation/game.toml",
        "avenue/game.toml",
        "bodies/game.toml",
        "built/game.toml",
        "figures/game.toml",
        "fires/game.toml",
        "game/game.toml",
        "impacts/game.toml",
        "interface/game.toml",
        "knights/game.toml",
        "lamps/game.toml",
        "lights2d/game.toml",
        "lights2d/normals.toml",
        "lights2d/shadows.toml",
        "meshes/game.toml",
        "office/game.toml",
        "scripted/game.toml",
        "specks/game.toml",
        "sprites/50k.toml",
        "sprites/game.toml",
        "street/game.toml",
        "street/taa.toml",
        "tilemap/game.toml",
        "voices/game.toml",
        "woods/far.toml",
        "woods/game.toml",
    ];
    assert_eq!(found, all);
    assert!(!root().join("fixtures/stress").exists());
    // The smallest of them loads and checks clean in a debug build, in a moment.
    let checked = frost(&["check", "stress/voices/game.toml"]);
    assert!(checked.status.success(), "{}", text(&checked.stdout));
}

#[test]
fn a_bench_with_sound_says_how_loud_the_run_gets() {
    let out = frost(&["bench", "--sound", "--steps", "400", "fixtures/pong/game.toml"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    // Pong's first rally: a hit at full volume, which is a little under half of full scale.
    let peak =
        said.lines().find_map(|line| line.strip_prefix("  sound peak ")).unwrap_or_else(|| panic!("{said}"));
    let peak: f32 = peak.strip_suffix(" of full scale").unwrap().parse().unwrap();
    assert!(peak > 0.1 && peak < 0.95, "{peak}");
}

#[test]
fn physics_on_four_threads_comes_to_the_same_checksum_and_a_wrong_count_is_refused() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/physics/game.toml");
    let checksum = |workers: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_frost"))
            .env("FROST_PHYSICS_WORKERS", workers)
            .args(["bench", "--steps", "120", "--warm", "0", "--json", game.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        let checksum = report["games"][0]["world_checksum"].clone();
        assert!(checksum.is_string(), "{report}");
        checksum
    };
    assert_eq!(checksum("4"), checksum("1"));
    let refused = Command::new(env!("CARGO_BIN_EXE_frost"))
        .env("FROST_PHYSICS_WORKERS", "17")
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2));
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(said.starts_with("frost: E0524: FROST_PHYSICS_WORKERS is \"17\""), "{said}");
}

/// `stress/office`: 300 of fixtures/figure's person, most typing or sitting, thirty walking.
/// Posing them stays cheap, held by what it does rather than by a clock: one pose is worked
/// out for every figure that shows it (300 figures on about 120 poses), a picture works out
/// again and sends only the poses that changed, and they are drawn instanced. The times are
/// in the branch's report (`frost bench --draw`, release).
#[test]
fn an_office_of_three_hundred_figures_is_posed_once_a_pose() {
    let out =
        frost(&["bench", "--draw", "--json", "--steps", "40", "--warm", "10", "stress/office/game.toml"]);
    let said: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    if text(&out.stderr).contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    assert!(out.status.success(), "{}", text(&out.stderr));
    let counted = |name: &str| {
        let counters = said["games"][0]["counters"].as_array().cloned().unwrap_or_default();
        let found = counters.iter().find(|counter| counter["name"] == name);
        found.and_then(|counter| counter["median"].as_f64()).unwrap_or_else(|| panic!("no {name} in {said}"))
    };
    let (poses, posed, bytes, draws) =
        (counted("poses"), counted("posed"), counted("posed_bytes"), counted("draw_calls"));
    println!(
        "a picture of the office: {poses} poses, {posed} worked out again, {bytes} bytes sent, {draws} draws"
    );
    assert!(poses <= 130.0, "300 figures share their poses: {poses}");
    assert!(posed <= 40.0, "only the poses that moved are worked out again: {posed}");
    assert!(bytes <= 1_000_000.0, "and sent: {bytes} bytes");
    assert!(draws <= 600.0, "one draw a pose's part a pass, instanced: {draws}");
}

/// `fixtures/crowd`: sixteen posed figures the size of bought ones (65 joints, 29,952
/// triangles in 13 meshes of six materials). They are bent on the device: the CPU works out
/// a pose's joints alone (66 of them, 48 bytes each, sent), and every figure is one
/// instanced draw a part a pass, whatever its pose. `held.toml`: the same figures at one
/// moment, each holding a sword at a joint, among a thousand crates no one poses: what they
/// hold shares one pose, exactly as the world places it.
#[test]
fn a_crowd_of_figures_bent_on_the_device_is_a_draw_a_part_and_what_holds_a_sword_shares_its_pose() {
    let counted = |game: &str| {
        let out = frost(&["bench", "--draw", "--json", "--steps", "20", "--warm", "5", game]);
        if text(&out.stderr).contains("E0201") {
            return None;
        }
        assert!(out.status.success(), "{}", text(&out.stderr));
        let said: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
        let counters = said["games"][0]["counters"].as_array().cloned().unwrap_or_default();
        let count = |name: &str| {
            let found = counters.iter().find(|counter| counter["name"] == name);
            found
                .and_then(|counter| counter["median"].as_f64())
                .unwrap_or_else(|| panic!("no {name} in {said}"))
        };
        // The colour pass's and the shadows' draws: a dense crowd's depth prepass draws
        // each opaque run once more, in a pass of its own.
        let prepass = counters.iter().any(|counter| counter["name"] == "depth_prepass_draws");
        let twins = if prepass { count("depth_prepass_draws") } else { 0.0 };
        Some((count("poses"), count("posed_bytes"), count("draw_calls") - twins))
    };
    let Some((poses, bytes, draws)) = counted("fixtures/crowd/game.toml") else {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    };
    assert_eq!(poses, 16.0, "no two share a pose");
    assert!(bytes <= 16.0 * 66.0 * 48.0, "the joints alone are sent: {bytes} bytes");
    assert!(draws <= 16.0, "six parts and a floor a pass, instanced: {draws} draws");
    let (poses, _, draws) = counted("fixtures/crowd/held.toml").expect("drawn above");
    assert_eq!(poses, 1.0, "sixteen holders at one moment share one pose");
    assert!(draws <= 20.0, "{draws} draws");
}

/// The scoreboard's mixed rows are one draw now: 960 sprites of two pictures of two sizes
/// (fixtures/pixel's coin and hero) in turn are drawn together, and neither tool says a
/// word. Of nine sizes in turn (fixtures/shelves' squares), one more than a draw binds, each
/// round is two draws, the eight's and the ninth's, which the two tools count and say.
#[test]
fn pictures_of_two_sizes_in_turn_are_one_draw_and_of_nine_the_ninth_is_counted_and_said() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bench_two_sizes");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let two = ["coin.png", "hero.png"];
    for picture in two {
        fs::copy(root().join("fixtures/pixel").join(picture), folder.join(picture)).unwrap();
    }
    let nine: Vec<String> = (0..9).map(|n| format!("size{}.png", 4 + 2 * n)).collect();
    for picture in &nine {
        fs::copy(root().join("fixtures/shelves/art").join(picture), folder.join(picture)).unwrap();
    }
    fs::write(folder.join("game.toml"), "scene = \"scene.toml\"\n\n[window]\nsize = [960, 540]\n").unwrap();
    let scene = |pictures: &[&str]| -> String {
        (0..960)
            .map(|n| {
                let (x, y, image) = (24 + (n % 40) * 23, 24 + (n / 40) * 20, pictures[n % pictures.len()]);
                format!("[s{n:03}]\nTransform = {{ x = {x}, y = {y} }}\nSprite = {{ image = \"{image}\", layer = 1 }}\n\n")
            })
            .collect()
    };
    let game = folder.join("game.toml");
    let game = game.to_str().unwrap();
    let counted = |said: &str, name: &str| {
        let line = said.lines().find(|line| line.trim_start().starts_with(name));
        line.map(|line| line.split_whitespace().nth(1).unwrap().parse::<f64>().unwrap())
    };
    fs::write(folder.join("scene.toml"), scene(&two)).unwrap();
    let costs = frost(&["check", "--costs", game]);
    assert!(costs.status.success(), "{}", text(&costs.stderr));
    assert!(!text(&costs.stdout).contains("sprites' pictures come in"), "{}", text(&costs.stdout));
    let out = frost(&["bench", "--draw", "--steps", "3", "--warm", "0", game]);
    if text(&out.stderr).contains("E0201") {
        println!("SKIPPED: this machine has no graphics adapter");
        return;
    }
    assert!(out.status.success(), "{}", text(&out.stderr));
    let said = text(&out.stdout);
    assert_eq!((counted(&said, "draw_calls"), counted(&said, "size_draws")), (Some(1.0), None), "{said}");
    assert!(!said.contains("began where the picture before"), "{said}");
    let nine: Vec<&str> = nine.iter().map(String::as_str).collect();
    fs::write(folder.join("scene.toml"), scene(&nine)).unwrap();
    let costs = frost(&["check", "--costs", game]);
    assert!(text(&costs.stdout).contains("the sprites' pictures come in 9 sizes"), "{}", text(&costs.stdout));
    let said = text(&frost(&["bench", "--draw", "--steps", "3", "--warm", "0", game]).stdout);
    // 960 sprites are 106 rounds of nine and six more: 213 draws.
    assert_eq!(counted(&said, "draw_calls"), Some(213.0), "{said}");
    assert_eq!(counted(&said, "size_draws"), Some(212.0), "every draw but the first: {said}");
    assert!(
        said.contains("pictures of 8 sizes or fewer are drawn together, with no pixel changed"),
        "{said}"
    );
}
