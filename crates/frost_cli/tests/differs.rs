//! A failing `frost test` in a git repository: the step the game first goes another way,
//! the value that differs there and the line that wrote it, from the game as committed
//! played beside the game on disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn git(folder: &Path, args: &[&str]) -> bool {
    let identity =
        ["-c", "user.name=test", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false"];
    Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(identity)
        .args(args)
        .output()
        .is_ok_and(|ran| ran.status.success())
}

const SCRIPT: &str = "function step(dt)
    local ball = find(\"ball\")
    state.n = (state.n or 0) + 1
    local x = get(ball, \"Transform\", \"x\")
    set(ball, \"Transform\", \"x\", x + 1)
end
";

/// A repository of its own with one committed game in it, whose replay holds. `None`,
/// after saying so, on a machine without git.
fn committed(test: &str) -> Option<PathBuf> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    if !git(&folder, &["init", "-q"]) {
        println!("SKIPPED {test}: this machine has no git");
        return None;
    }
    let game = folder.join("game.toml");
    let project =
        "scene = \"s.toml\"\nscripts = [\"go.luau\"]\nreplay = { steps = 600, checksum = \"0000000000000000\" }\n";
    fs::write(&game, project).unwrap();
    fs::write(folder.join("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    fs::write(folder.join("go.luau"), SCRIPT).unwrap();
    assert!(frost(&["test", "--write", game.to_str().unwrap()]).status.success());
    // These are the tests of a game told against git: nothing was accepted beside it.
    fs::remove_dir_all(folder.join(".frost")).unwrap();
    assert!(git(&folder, &["add", "-A"]) && git(&folder, &["commit", "-q", "-m", "the game"]));
    Some(game)
}

/// What `frost test` says of the game, which has to fail.
fn failed(game: &Path) -> String {
    let output = frost(&["test", game.to_str().unwrap()]);
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(1), "{said}");
    said
}

#[test]
fn a_changed_game_is_told_the_step_the_value_and_the_line() {
    let Some(game) = committed("frost_test_differs_value") else { return };
    // The ball goes faster from its 131st step on.
    let faster = SCRIPT.replace("x + 1)", "x + (if state.n > 130 then 1.5 else 1))");
    fs::write(game.with_file_name("go.luau"), faster).unwrap();
    let said = failed(&game);
    // The finding is the message: no window of steps and no checksums before it.
    assert!(
        said.contains(
            "game.toml: FAILED: at step 131 ball.Transform.x is 131.5 and was 131.0; last written by script go.luau:5 in step. That is the first step that differs from the game as committed (the repository's last commit "
        ),
        "{said}"
    );
    assert!(
        said.contains("); changed since then: go.luau. If the change is meant, `frost test --write` writes the new checksums.\n"),
        "the files that changed since, from git: {said}"
    );
    assert!(!said.contains("goes another way") && !said.contains("run checksum"), "{said}");
    assert!(!said.contains("frost changes"), "the engine is not what changed: {said}");
}

#[test]
fn a_change_in_what_a_script_keeps_is_told_by_its_key_and_counted() {
    let Some(game) = committed("frost_test_differs_state") else { return };
    // Counted in twos: nothing but the count differs.
    let other = SCRIPT.replace("(state.n or 0) + 1", "(state.n or 0) + 2");
    fs::write(game.with_file_name("go.luau"), other).unwrap();
    let said = failed(&game);
    assert!(
        said.contains("FAILED: at step 1 `state.n` of go.luau is 2 and was 1. That is the first step"),
        "{said}"
    );

    // An entity more, and a value: the first is said and the rest counted.
    fs::write(game.with_file_name("go.luau"), SCRIPT).unwrap();
    fs::write(
        game.with_file_name("s.toml"),
        "[ball]\nTransform = { x = 3, y = 0 }\n\n[wall]\nTransform = { x = 9, y = 9 }\n",
    )
    .unwrap();
    let said = failed(&game);
    assert!(
        said.contains("FAILED: at step 0 the entity wall (e1.0) is there and was not (1 more value differs there). That is"),
        "{said}"
    );

    // A thing with no name is said by what it is made of, not by its id twice.
    fs::write(game.with_file_name("s.toml"), "[ball]\nTransform = { x = 0, y = 0 }\n").unwrap();
    let spawns = SCRIPT.replace(
        "state.n = (state.n or 0) + 1",
        "state.n = (state.n or 0) + 1\n    if state.n == 2 then spawn({ Transform = { x = 1, y = 1 } }) end",
    );
    fs::write(game.with_file_name("go.luau"), spawns).unwrap();
    let said = failed(&game);
    assert!(
        said.contains("FAILED: at step 2 a thing with no name, e1.0, with Transform, is there and was not"),
        "{said}"
    );
}

#[test]
fn a_run_that_is_the_committed_one_and_a_commit_that_does_not_hold_are_told_as_such() {
    let Some(game) = committed("frost_test_differs_same") else { return };
    let folder = game.parent().unwrap();
    let project = fs::read_to_string(&game).unwrap();
    let at = project.find("checksum = \"").unwrap() + "checksum = \"".len();
    let digit = if &project[at..=at] == "f" { "e" } else { "f" };
    let wrong = format!("{}{digit}{}", &project[..at], &project[at + 1..]);

    // Only the recorded checksum was changed: the two games never differ.
    fs::write(&game, &wrong).unwrap();
    let said = failed(&game);
    assert!(
        said.contains("Beside the game as committed (the repository's last commit ")
            && said.contains("), the run is the same at every step to step 600: what changed is the checksum the project file records"),
        "{said}"
    );

    // A game is committed that does not come to what its project records, and is
    // changed again: the committed one is no witness, and that is said.
    fs::write(&game, &project).unwrap();
    fs::write(game.with_file_name("go.luau"), SCRIPT.replace("x + 1)", "x + 2)")).unwrap();
    assert!(git(folder, &["commit", "-q", "-a", "-m", "a game that does not hold"]));
    fs::write(game.with_file_name("go.luau"), SCRIPT.replace("x + 1)", "x + 3)")).unwrap();
    let said = failed(&game);
    assert!(
        said.contains("The game as committed (the repository's last commit ")
            && said.contains(") cannot say where: it fails this test too (played with this engine it does not come to the checksum it records for step 256)"),
        "{said}"
    );
    assert!(!said.contains("first step that differs"), "{said}");

    // With nothing changed since the commit there is no other game to play beside it.
    assert!(git(folder, &["commit", "-q", "-a", "-m", "the change"]));
    let said = failed(&game);
    assert!(!said.contains("last commit"), "{said}");
}

#[test]
fn a_failing_shot_leads_with_the_step_and_the_value_or_says_the_world_is_the_same() {
    let Some(game) = committed("frost_test_differs_shot") else { return };
    let folder = game.parent().unwrap();
    let path = game.to_str().unwrap();
    // The ball is drawn, and one frame of it is kept and committed.
    fs::write(
        game.with_file_name("s.toml"),
        "[ball]\nTransform = { x = 0, y = 40 }\nRect = { w = 8, h = 8, color = 0xffffff }\n",
    )
    .unwrap();
    let project = fs::read_to_string(&game).unwrap();
    fs::write(&game, format!("shots = [{{ name = \"far\", step = 200 }}]\n{project}")).unwrap();
    let wrote = frost(&["check", "--shots", "--write-shots", path]);
    if !wrote.status.success() {
        println!("SKIPPED: no picture can be taken here: {}", String::from_utf8_lossy(&wrote.stderr));
        return;
    }
    assert!(frost(&["test", "--write", path]).status.success());
    assert!(git(folder, &["add", "-A"]) && git(folder, &["commit", "-q", "-m", "with a shot"]));
    assert!(frost(&["test", path]).status.success());

    // The game is changed and its checksums written again, as an author does, who keeps
    // the committed picture (`--write` holds a kept picture that changed: it fails, and
    // the frame now and what changed, written beside it, are taken away): the run holds,
    // the picture does not, and the line leads with where the game changed.
    let faster = SCRIPT.replace("x + 1)", "x + (if state.n > 130 then 1.5 else 1))");
    fs::write(game.with_file_name("go.luau"), faster).unwrap();
    assert!(!frost(&["test", "--write", path]).status.success());
    fs::remove_file(folder.join("shots/far.diff.png")).unwrap();
    fs::remove_file(folder.join("shots/far.new.png")).unwrap();
    let said = failed(&game);
    assert!(
        said.contains("game.toml: FAILED: at step 131 ball.Transform.x is 131.5 and was 131.0; last written by script go.luau:5 in step. That is the first step that differs from the game as committed (the repository's last commit ")
            && said.contains("); changed since then: game.toml, go.luau. 1 of 1 shot changed or new: `frost check --shots "),
        "{said}"
    );

    // Only the kept picture is another: the world is the committed one's, and the file
    // that changed is named.
    assert!(git(folder, &["checkout", "-q", "--", "."]));
    let shot = folder.join("shots/far.png");
    let other = fs::read(&shot).unwrap();
    fs::write(
        game.with_file_name("s.toml"),
        "[ball]\nTransform = { x = 0, y = 90 }\nRect = { w = 8, h = 8, color = 0xffffff }\n",
    )
    .unwrap();
    assert!(frost(&["check", "--shots", "--write-shots", path]).status.success());
    assert!(fs::read(&shot).unwrap() != other, "the ball is drawn elsewhere");
    assert!(git(folder, &["checkout", "-q", "--", "s.toml"]));
    let said = failed(&game);
    assert!(
        said.contains("1 of 1 shot changed or new: `frost check --shots ")
            && said.contains(" The world is the same as in the game as committed (the repository's last commit ")
            && said.contains(") at every step to step 200, so the change is in what is drawn from it: a picture, a font, or how the engine draws. Changed since then: shots/far.png.\n"),
        "{said}"
    );
}
