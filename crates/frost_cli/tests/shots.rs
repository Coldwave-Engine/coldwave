//! `frost check --shots`: every fixture's named frames against the pictures checked in,
//! and what the command says when a frame changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn check(game: &Path, more: &[&str]) -> Output {
    let mut args = vec!["check", "--shots"];
    args.extend(more);
    args.push(game.to_str().unwrap());
    Command::new(env!("CARGO_BIN_EXE_frost")).args(&args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// True after saying why, when the command failed only because this machine has no
/// graphics adapter.
fn no_adapter(test: &str, output: &Output) -> bool {
    let errors = text(&output.stderr);
    let none = output.status.code() == Some(2) && errors.starts_with("frost check: E0201: ");
    if none {
        eprintln!("SKIPPED {test}: {}", errors.trim_end());
    }
    none
}

/// The pictures in `shots/` are what every backend must draw: the first was drawn on
/// Metal, and both web builds give the fixtures' frames pixel for pixel (`tests/web.rs`).
/// Here the machine's own adapter draws them, a software one included. A channel may be
/// off by one, because converting a colour to sRGB may round the other way in another
/// rasteriser.
#[test]
fn every_fixture_s_shots_are_the_pictures_checked_in() {
    let mut fixtures: Vec<PathBuf> = fs::read_dir(root().join("fixtures"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path().join("game.toml"))
        .filter(|game| game.is_file())
        .collect();
    fixtures.sort();
    let mut shots = 0;
    // A second recording of a game beside its game.toml keeps its shots in the same folder.
    for game in fixtures.clone() {
        for other in fs::read_dir(game.parent().unwrap()).unwrap().flatten().map(|entry| entry.path()) {
            let toml = other != game && other.extension().is_some_and(|extension| extension == "toml");
            if toml
                && fs::read_to_string(&other)
                    .is_ok_and(|text| text.lines().any(|l| l.starts_with("replay =")))
            {
                fixtures.push(other);
            }
        }
    }
    let mut per_folder = std::collections::BTreeMap::new();
    for game in &fixtures {
        let checked = check(game, &[]);
        if no_adapter("every_fixture_s_shots_are_the_pictures_checked_in", &checked) {
            return;
        }
        let said = text(&checked.stdout);
        let name = game.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert!(checked.status.success(), "fixtures/{name}:\n{said}{}", text(&checked.stderr));
        let last = said.lines().last().unwrap();
        let count: usize =
            last.strip_prefix("checked ").and_then(|rest| rest.split(' ').next()).unwrap().parse().unwrap();
        assert!(count > 0, "fixtures/{name} lists no shots");
        assert!(last.ends_with(&format!(": 0 changed, 0 new, {count} the same")), "fixtures/{name}: {last}");
        *per_folder.entry(game.parent().unwrap().to_owned()).or_insert(0) += count;
        shots += count;
    }
    // Every picture in a folder is a shot of one of its project files: none is left
    // behind by a renamed one.
    for (folder, count) in per_folder {
        let kept = fs::read_dir(folder.join("shots")).unwrap().count();
        assert_eq!(kept, count, "{}/shots", folder.display());
    }
    // The folder is the count: a new fixture is held to its shots by being there.
    assert!(!fixtures.is_empty() && shots >= fixtures.len(), "{} fixtures, {shots} shots", fixtures.len());
}

#[test]
fn changed_shots_are_listed_most_changed_first_and_a_frame_that_did_not_draw_is_said() {
    let test = "changed_shots_are_listed_most_changed_first_and_a_frame_that_did_not_draw_is_said";
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project =
        |shots: &str| format!("scene = \"scene.toml\"\nshots = [{shots}]\n\n[window]\nsize = [64, 36]\n");
    let scene = |width: u32, color: &str| {
        format!(
            "[box]\nTransform = {{ x = 32, y = 18 }}\nRect = {{ w = {width}, h = 18, color = {color} }}\n"
        )
    };
    fs::write(&game, project("{ name = \"late\", step = 3 }, { name = \"first\", step = 1 }")).unwrap();
    fs::write(folder.join("scene.toml"), scene(32, "0xf2364b")).unwrap();

    // No pictures yet: both shots are new, and that is not a pass.
    let new = check(&game, &[]);
    if no_adapter(test, &new) {
        return;
    }
    assert_eq!(new.status.code(), Some(1));
    let said = text(&new.stdout);
    assert!(said.contains("shots/first.png: new: no picture of it is kept yet (step 1)\n"), "{said}");
    assert!(said.contains("checked 2 shots: 0 changed, 2 new, 0 the same\n"), "{said}");
    assert!(!folder.join("shots").exists(), "checking writes nothing");

    // Kept, they are the same; `--write-shots` alone is a usage error.
    let wrote = text(&check(&game, &["--write-shots"]).stdout);
    assert!(
        wrote.contains("shots/first.png: written (step 1)\n") && wrote.ends_with("wrote 2 shots\n"),
        "{wrote}"
    );
    let same = check(&game, &[]);
    assert!(same.status.success());
    assert!(text(&same.stdout).ends_with("checked 2 shots: 0 changed, 0 new, 2 the same\n"));

    // The box a little redder: a quarter of the frame differs in both, by a small step.
    fs::write(folder.join("scene.toml"), scene(32, "0xff364b")).unwrap();
    let redder = check(&game, &[]);
    assert_eq!(redder.status.code(), Some(1));
    let said = text(&redder.stdout);
    assert!(
        said.contains("shots/first.png: changed: 25.00% of the frame differs, by up to 13 of 255 (step 1)\n"),
        "{said}"
    );
    assert!(said.contains("checked 2 shots: 2 changed, 0 new, 0 the same\n"), "{said}");

    // One shot's picture replaced by a frame with a wider box: it now differs more than
    // the other, so it is listed first, whichever step it is.
    fs::write(folder.join("scene.toml"), scene(64, "0xf2364b")).unwrap();
    check(&game, &["--write-shots"]);
    let wide = fs::read(folder.join("shots/late.png")).unwrap();
    fs::write(folder.join("scene.toml"), scene(32, "0xf2364b")).unwrap();
    check(&game, &["--write-shots"]);
    fs::write(folder.join("shots/late.png"), wide).unwrap();
    fs::write(folder.join("scene.toml"), scene(32, "0xff364b")).unwrap();
    let said = text(&check(&game, &[]).stdout);
    let listed: Vec<&str> = said.lines().filter(|line| line.contains(": changed: ")).collect();
    assert!(listed[0].starts_with("shots/late.png: changed: 50.00%"), "{said}");
    assert!(listed[1].starts_with("shots/first.png: changed: 25.00%"), "{said}");

    // Nothing drawn at all: the frame is one colour, and its picture was not.
    fs::write(folder.join("scene.toml"), "[box]\nTransform = { x = 32, y = 18 }\n").unwrap();
    let said = text(&check(&game, &[]).stdout);
    assert!(said.contains("by up to 221 of 255; it is all one colour (step 1)\n"), "{said}");

    // A picture that is not one is a coded error, and a game that does not load takes none.
    fs::write(folder.join("shots/first.png"), "not a picture").unwrap();
    let unread = check(&game, &[]);
    assert_eq!(unread.status.code(), Some(2));
    assert!(text(&unread.stderr).starts_with("frost check: E0409: "), "{}", text(&unread.stderr));
    fs::write(&game, project("{ name = \"a b\", step = 1 }")).unwrap();
    let unnamed = check(&game, &[]);
    assert_eq!(unnamed.status.code(), Some(1));
    let said = text(&unnamed.stdout);
    assert!(
        said.contains("E0408")
            && said.contains("letters, digits, `-` and `_` only")
            && !said.contains(".png"),
        "{said}"
    );
}

/// `frost test --write` accepts a game's run, and a shot with no picture kept yet is part
/// of what it accepts: it takes that first picture and says so. A picture that is kept
/// is a golden: `--write` never replaces it, and a changed one still fails, for the
/// maintainer's `frost check --shots --write-shots` after looking.
#[test]
fn test_write_takes_a_shot_that_has_no_picture_and_never_replaces_one() {
    let test = "test_write_takes_a_shot_that_has_no_picture_and_never_replaces_one";
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shots_first");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    let project = |shots: &str| {
        format!(
            "scene = \"scene.toml\"\nshots = [{shots}]\nreplay = {{ steps = 3, checksum = \"0000000000000000\" }}\n\n[window]\nsize = [64, 36]\n"
        )
    };
    let scene = |color: &str| {
        format!("[box]\nTransform = {{ x = 32, y = 18 }}\nRect = {{ w = 32, h = 18, color = {color} }}\n")
    };
    let frost = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap();
    fs::write(&game, project("{ name = \"first\", step = 1 }")).unwrap();
    fs::write(folder.join("scene.toml"), scene("0xf2364b")).unwrap();
    let path = game.to_str().unwrap();

    let wrote = frost(&["test", "--write", path]);
    let said = text(&wrote.stdout);
    if said.contains("(E0201)") {
        eprintln!("SKIPPED {test}: this machine has no graphics adapter");
        return;
    }
    assert!(wrote.status.success(), "{said}{}", text(&wrote.stderr));
    assert!(said.contains("took shots/first.png (step 1), its first picture"), "{said}");
    let first = fs::read(folder.join("shots/first.png")).expect("the first picture is kept");
    assert!(text(&frost(&["test", path]).stdout).contains("1 shot the same"));

    // A second shot is new and the first is changed. `--write` alone takes the new one but
    // does not replace the changed one. It is left as it was, the frame now and what
    // changed are written beside it, and the line says NOT FINISHED, names both and the
    // command that accepts them; the exit status is 1, so no agent passes it by.
    fs::write(&game, project("{ name = \"first\", step = 1 }, { name = \"second\", step = 2 }")).unwrap();
    fs::write(folder.join("scene.toml"), scene("0x2b6cf2")).unwrap();
    let held = frost(&["test", "--write", path]);
    let said = text(&held.stdout);
    assert_eq!(held.status.code(), Some(1), "{said}");
    assert!(
        said.contains(": NOT FINISHED: 1 kept picture changed and was NOT replaced; the run was written\n")
            && said.contains("\n  shots/first.png (step 1): new frame shots/first.new.png, difference shots/first.diff.png\n  look at it; if the change is meant, accept it: frost test --write --accept-shots ")
            && said.contains("took shots/second.png (step 2), its first picture"),
        "{said}"
    );
    assert_eq!(fs::read(folder.join("shots/first.png")).unwrap(), first, "the kept picture is not replaced");
    assert!(fs::read(folder.join("shots/first.new.png")).unwrap().starts_with(b"\x89PNG"));
    let flag = frost(&["test", "--accept-shots", path]);
    assert_eq!(flag.status.code(), Some(2), "--accept-shots goes with --write");

    // `--write --accept-shots` is the author accepting both: the changed one is written
    // over and what the held run left beside it goes; the line says ACCEPTED and passes.
    let again = frost(&["test", "--write", "--accept-shots", path]);
    let said = text(&again.stdout);
    assert_eq!(again.status.code(), Some(0), "{said}");
    assert!(said.contains(": ACCEPTED: "), "{said}");
    assert!(said.contains("accepted the changed picture of shots/first.png (step 1)"), "{said}");
    assert!(folder.join("shots/second.png").is_file());
    assert_ne!(fs::read(folder.join("shots/first.png")).unwrap(), first, "the changed picture is accepted");
    assert!(!folder.join("shots/first.new.png").exists(), "the held frame goes once accepted");
    assert!(!folder.join("shots/first.diff.png").exists(), "what changed goes once accepted");
    // Accepted, the run holds as it is now.
    assert!(text(&frost(&["test", path]).stdout).contains(": ok: "));
}
