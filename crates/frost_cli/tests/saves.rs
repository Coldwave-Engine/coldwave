//! Saves from the outside: `frost run` reads and writes no folder unless it is given one.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn tally() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/saves/game.toml")
}

fn run(more: &[&str]) -> Output {
    let output = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "40", "--state"])
        .args(more)
        .arg(tally())
        .output()
        .expect("the frost binary runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    output
}

fn printed(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_run_starts_from_the_declared_saves_and_keeps_a_folder_only_when_given_one() {
    // No folder: the recording's own saves, the same every time, and nothing written.
    let plain = printed(&run(&[]));
    assert_eq!(plain, printed(&run(&[])));
    assert!(plain.contains("\"profile\":{\"best\":20,\"launches\":3}"), "{plain}");
    assert!(!plain.contains("saves: "), "{plain}");
    assert!(!tally().with_file_name("saves").exists(), "a run made a folder beside the project");

    // A folder: each run is one more launch of what the folder holds.
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("run_saves");
    let _ = fs::remove_dir_all(&folder);
    let kept = folder.to_str().unwrap();
    for launch in 1..=3 {
        let said = printed(&run(&["--saves", kept]));
        assert!(said.contains(&format!("\"profile\":{{\"best\":20,\"launches\":{launch}}}")), "{said}");
        assert!(said.contains(&format!("saves: {}\n", kept.replace('\\', "/"))), "{said}");
        // Written and whole by the time the run has ended.
        let profile = fs::read_to_string(folder.join("profile.toml")).unwrap();
        assert_eq!(profile, format!("best = 20\nlaunches = {launch}\n"));
    }
    assert_eq!(
        fs::read_to_string(folder.join("settings.toml")).unwrap(),
        "keys = [\"Space\", \"M\"]\nloud = false\n"
    );

    // A save somebody broke is said on standard error, with its code, and the run goes on.
    fs::write(folder.join("profile.toml"), "best = \n").unwrap();
    let broken = run(&["--saves", kept]);
    let errors = String::from_utf8_lossy(&broken.stderr).into_owned();
    assert!(
        errors.contains("frost run: E0451: the save \"profile\" in ") && errors.contains("is left unread"),
        "{errors}"
    );
    assert!(printed(&broken).contains("\"launches\":1}"), "{}", printed(&broken));
    fs::remove_dir_all(&folder).unwrap();
}

/// `frost check` calls the fixture's `on_scene`, which saves a launch. The check keeps
/// that nowhere: a `saves` folder beside the project is not made, and one that is
/// there (a `frost dev` session's) is neither read into the check nor written by it.
#[test]
fn a_check_makes_no_saves_folder_and_leaves_one_that_is_there_alone() {
    let check = |game: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_frost")).arg("check").arg(game).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    };
    check(&tally());
    assert!(!tally().with_file_name("saves").exists(), "a check made a folder beside the project");

    // A copy of the game with a saves folder beside it, as `frost dev` leaves one.
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join("check_saves");
    let _ = fs::remove_dir_all(&copy);
    fs::create_dir_all(copy.join("saves")).unwrap();
    for file in ["game.toml", "scene.toml", "tally.luau"] {
        fs::copy(tally().with_file_name(file), copy.join(file)).unwrap();
    }
    let held = "best = 7\nlaunches = 9\n";
    fs::write(copy.join("saves/profile.toml"), held).unwrap();
    check(&copy.join("game.toml"));
    assert_eq!(fs::read_to_string(copy.join("saves/profile.toml")).unwrap(), held);
    assert_eq!(fs::read_dir(copy.join("saves")).unwrap().count(), 1);
    fs::remove_dir_all(&copy).unwrap();
}

/// Every file under a folder.
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        match entry.path() {
            path if path.is_dir() => found.extend(files_under(&path)),
            path => found.push(path),
        }
    }
    found
}

/// The fixture exported for this system and started as a person starts it, twice. The
/// folder a person's data goes to is set by the environment to one of the test's own,
/// so the real one is never written: the exported player keeps `profile.toml` there
/// under the game's id, and the second start is the second launch.
#[test]
fn an_exported_player_keeps_its_saves_in_the_folder_for_a_persons_data() {
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("exported_saves");
    let _ = fs::remove_dir_all(&scratch);
    let (out, home) = (scratch.join("out"), scratch.join("home"));
    fs::create_dir_all(&home).unwrap();
    let export = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["export", "desktop"])
        .arg(tally())
        .arg("--out")
        .arg(&out)
        .output()
        .unwrap();
    assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
    let pack = frost_remote::Pack::open(&out.join("game/game.pack")).unwrap();
    let shipped = String::from_utf8(pack.read("game.toml").unwrap()).unwrap();
    assert!(shipped.contains("\nid = \"frost.fixtures.tally\"\n"), "{shipped}");
    // The player is the one file beside the game that is not a text (`licences.txt` is).
    let player = files_under(&out)
        .into_iter()
        .find(|file| file.parent() == Some(&out) && file.extension().is_none_or(|e| e != "txt"))
        .unwrap();

    // What the real folder holds is what it held: nothing the test does reaches it.
    let real = |name: &str| std::env::var_os(name).map(PathBuf::from).unwrap_or_default();
    let real = [
        real("HOME").join("Library/Application Support/frost.fixtures.tally"),
        real("HOME").join(".local/share/frost.fixtures.tally"),
        real("APPDATA").join("frost.fixtures.tally"),
    ];
    let before: Vec<_> = real.iter().map(|folder| files_under(folder)).collect();

    let kept = "frost.fixtures.tally/saves/profile.toml";
    for launch in 1..=2 {
        let mut child = Command::new(&player)
            .current_dir(&out)
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("APPDATA", home.join("roaming"))
            .env("USERPROFILE", &home)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // The game saves as it starts. Wait for that launch's save, or for the player
        // to end by itself (a machine with no screen), then stop it.
        let wanted = format!("best = 0\nlaunches = {launch}\n");
        let saved = || {
            let files = files_under(&home);
            let file = files.iter().find(|file| frost_platform::slashed(file).ends_with(kept))?;
            fs::read_to_string(file).ok().filter(|text| *text == wanted)
        };
        let started = std::time::Instant::now();
        while saved().is_none() && started.elapsed().as_secs() < 60 && child.try_wait().unwrap().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = child.kill();
        let output = child.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&output.stdout).into_owned();
        let failed = String::from_utf8_lossy(&output.stderr).into_owned();
        assert_eq!(saved(), Some(wanted), "launch {launch}: {said}{failed}");
        assert!(
            said.contains("frost_player: saves are kept in ") && said.contains("frost.fixtures.tally/saves"),
            "{said}"
        );
    }
    // One game folder under the home, holding the saves and no leftover.
    let files: Vec<_> = files_under(&home).iter().map(|file| frost_platform::slashed(file)).collect();
    assert_eq!(files.len(), 1, "{files:?}");
    if std::env::consts::OS == "macos" {
        let folder = frost_platform::slashed(&home.join("Library/Application Support"));
        assert!(files[0].starts_with(&folder), "{files:?}");
    }
    assert_eq!(real.iter().map(|folder| files_under(folder)).collect::<Vec<_>>(), before);
    assert!(!out.join("saves").is_dir() && !out.join("game/saves").exists(), "nothing beside the game");
    fs::remove_dir_all(&scratch).unwrap();
}

/// `frost serve --saves DIR`: a client closes the game and comes back to it. What it set
/// and what the game saved are in the folder, a reset is one more launch from it, and
/// a second server on the same folder goes on from there.
#[test]
fn a_served_game_given_a_folder_keeps_its_saves_across_a_reset_and_the_next_server() {
    use std::io::Write as _;
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("serve_saves");
    let _ = fs::remove_dir_all(&folder);
    let serve = |lines: &[&str]| -> Vec<serde_json::Value> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .arg("serve")
            .arg(tally())
            .arg("--saves")
            .arg(&folder)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all((lines.join("\n") + "\n").as_bytes()).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        printed(&output).lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    };
    let list = r#"{"jsonrpc":"2.0","id":1,"method":"save.list"}"#;
    let set =
        r#"{"jsonrpc":"2.0","id":2,"method":"save.set","params":{"slot":"notes","data":{"seen":true}}}"#;
    let reset = r#"{"jsonrpc":"2.0","id":3,"method":"game.reset"}"#;
    let first = serve(&[list, set, reset, list]);
    assert_eq!(first[0]["result"]["place"], frost_platform::slashed(&folder), "{}", first[0]);
    assert_eq!(first[0]["result"]["slots"]["profile"]["launches"], 1);
    assert!(first[2]["error"].is_null(), "{}", first[2]);
    let after = &first[3]["result"]["slots"];
    assert_eq!(
        (&after["profile"]["launches"], &after["notes"]["seen"]),
        (&serde_json::json!(2), &serde_json::json!(true))
    );

    let second = serve(&[list]);
    let found = &second[0]["result"]["slots"];
    assert_eq!(
        (&found["profile"]["launches"], &found["notes"]["seen"]),
        (&serde_json::json!(3), &serde_json::json!(true))
    );
    assert_eq!(fs::read_to_string(folder.join("notes.toml")).unwrap(), "seen = true\n");
    fs::remove_dir_all(&folder).unwrap();
}
