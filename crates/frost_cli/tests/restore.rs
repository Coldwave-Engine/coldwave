//! `frost test --restore` from the outside: every fixture can be put back to a snapshot,
//! and a game that keeps what it knows in a script's own variable is found out.

mod recorded;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn every_fixture_put_back_at_each_checkpoint_goes_on_as_it_did() {
    // The templates of `frost new` are fixtures, so they are in this.
    let output = frost(&["test", "--restore", fixtures().to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    let lines: Vec<&str> = said.lines().collect();
    let games = recorded::count(&fixtures());
    assert!(
        text(&output.stderr).contains("next: frost projects "),
        "a folder of games: the command that lists them, from here"
    );
    assert_eq!(lines.last(), Some(&format!("tested {games} games: all passed").as_str()), "{said}");
    assert!(
        lines[..games]
            .iter()
            .all(|line| line.contains(".toml: ok: ") && line.ends_with(": each went on the same")),
        "every fixture has a replay, so none passes by saying nothing: {said}"
    );
    let ballast = lines.iter().find(|line| line.contains("/ballast/")).unwrap();
    assert!(ballast.contains(": ok: 2009 steps, put back at "), "{ballast}");

    // And the stress cases, the 5,000 boxes and 500 hinges of `bodies` among them.
    let output = frost(&["test", "--restore", fixtures().join("../stress").to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    assert!(said.contains("/bodies/game.toml: ok: ") && said.ends_with(" games: all passed\n"), "{said}");
}

#[test]
fn a_script_that_keeps_what_it_knows_in_a_local_is_found_and_told_where_to_keep_it() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_restore");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let moved = "  local dot = find(\"dot\")\n  set(dot, \"Transform\", \"x\", get(dot, \"Transform\", \"x\") + SPEED % 7)\nend\n";

    // The speed grows each step and is the script's own: put back to step 0 after 256
    // steps, it is still what 256 steps made it.
    let local = format!(
        "local speed = 0\nfunction step(dt)\n  speed = speed + 1\n{}",
        moved.replace("SPEED", "speed")
    );
    fs::write(folder.join("go.luau"), local).unwrap();
    let output = frost(&["test", "--restore", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(
        said.contains("game.toml: FAILED: put back to step 0 and played again to step 256, the game first goes another way at step 1: its world checksum is "),
        "{said}"
    );
    assert!(
        said.contains("(a `local` outside its functions, or a field of a table it made)")
            && said.contains("Move it into `state`, which a snapshot holds"),
        "{said}"
    );

    // Plain `frost test` plays one stretch twice, from the middle of the run, and finds
    // the same before it asks about the checksum.
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{said}");
    assert!(
        said.contains("game.toml: FAILED: put back to step 300 and played again to step 556, the game first goes another way at step 301: ")
            && said.contains("Move it into `state`, which a snapshot holds"),
        "{said}"
    );

    // The same game with the speed in `state` is put back whole. The replay's checksum
    // is not asked about: this is another question than `frost test` asks.
    let kept = format!(
        "function step(dt)\n  state.speed = (state.speed or 0) + 1\n{}",
        moved.replace("SPEED", "state.speed")
    );
    fs::write(folder.join("go.luau"), kept).unwrap();
    let output = frost(&["test", "--restore", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}");
    assert!(
        said.contains("game.toml: ok: 600 steps, put back at 3 checkpoints: each went on the same\n"),
        "{said}"
    );
    assert!(
        !frost(&["test", game.to_str().unwrap()]).status.success(),
        "`frost test` still holds it to its checksum"
    );

    // A cache of `state` in a local goes stale when the game is put back (it holds a
    // table `state` no longer has), and `on_restore` emptying it makes it right again.
    let cached = |restore: &str| {
        format!(
            "local box = nil\n{restore}function step(dt)\n  state.box = state.box or {{ speed = 0 }}\n  box = box or state.box\n  box.speed += 1\n{}",
            moved.replace("SPEED", "state.box.speed")
        )
    };
    fs::write(folder.join("go.luau"), cached("")).unwrap();
    let output = frost(&["test", "--restore", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "a stale cache is found: {said}");
    assert!(
        said.contains("or, for a cache built from `state`, empty it in the script's `on_restore()`"),
        "{said}"
    );
    fs::write(folder.join("go.luau"), cached("function on_restore()\n  box = nil\nend\n")).unwrap();
    let output = frost(&["test", "--restore", game.to_str().unwrap()]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}");
    let checked = frost(&["check", game.to_str().unwrap()]);
    assert!(
        !text(&checked.stdout).contains("W0309"),
        "a cache on_restore empties is no warning: {}",
        text(&checked.stdout)
    );

    let both = frost(&["test", "--restore", "--write", game.to_str().unwrap()]);
    assert_eq!(both.status.code(), Some(2));
    assert!(
        text(&both.stderr).contains("E0501: `--write` and `--restore` are two runs: give one of them."),
        "{both:?}"
    );
}

#[test]
fn what_a_wrong_guess_left_in_a_local_is_found_and_named() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_guess");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let alone = "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n\n[input]\nplayers = 2\nactions = [\"go\", \"way\"]\n\n[input.keys]\nway = { negative = \"A\", positive = \"D\" }\n";
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    // How far the dot is at each tick, kept by the tick: played twice on the same input it is
    // the same, and played first with an action another player did not hold it is not.
    let cached = |action: &str, restore: &str| {
        format!(
            "local cache = {{}}\n{restore}function step(dt)\n  state.tick = (state.tick or 0) + 1\n  state.far = (state.far or 0) + math.abs(input.get(\"{action}\", 1))\n  cache[state.tick] = cache[state.tick] or state.far\n  set(find(\"dot\"), \"Transform\", \"x\", cache[state.tick])\nend\n"
        )
    };
    let tested = |project: &str, script: &str, args: &[&str]| {
        fs::write(&game, project).unwrap();
        fs::write(folder.join("go.luau"), script).unwrap();
        assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
        let output = frost(&[&["test"], args, &[game.to_str().unwrap()]].concat());
        (output.status.code(), text(&output.stdout))
    };
    let netted = format!("{alone}\n[net]\n");
    for action in ["go", "way"] {
        let (code, said) = tested(alone, &cached(action, ""), &["--restore"]);
        assert_eq!(code, Some(1), "{said}");
        assert!(
            said.contains("game.toml: FAILED: put back to step 0 and played again to step 256, first on other input, as over a network when a player's input is guessed wrong, and then on the recording, the game first goes another way at step ")
                && said.contains(" There dot.Transform.x is ")
                && said.contains(" and was 0.0. Something kept outside `state` and the world survived the wrong guess")
                && said.contains("empty it in the script's `on_restore()`"),
            "{said}"
        );
        // Plain `frost test` asks it of a game that can be played over a network alone.
        let (code, said) = tested(alone, &cached(action, ""), &[]);
        assert_eq!(code, Some(0), "{said}");
        let (code, said) = tested(&netted, &cached(action, ""), &[]);
        assert_eq!(code, Some(1), "{said}");
        assert!(
            said.contains("put back to step 256 and played again to step 512, first on other input"),
            "{said}"
        );
        let emptied = cached(action, "function on_restore()\n  cache = {}\nend\n");
        for args in [&["--restore"][..], &[]] {
            let (code, said) = tested(&netted, &emptied, args);
            assert_eq!(code, Some(0), "{said}");
        }
    }
}
