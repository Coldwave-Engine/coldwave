//! A game in C# before a `frost` built without C# (the `dotnet` feature): every released one.
//! It is told so in one sentence, and `frost test` passes over it, said so, rather than fail.
#![cfg(not(feature = "dotnet"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn frost(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().expect("the frost binary runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A folder with a game in C# and one in Luau.
fn games() -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_test_csharp_absent");
    let _ = fs::remove_dir_all(&folder);
    for (game, script, source) in [
        (
            "sharp",
            "go.cs",
            "using Coldwave;\npublic static class Go { public static void Step(float dt) { } }\n",
        ),
        ("plain", "go.luau", "function step(dt) end\n"),
    ] {
        let at = folder.join(game);
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("game.toml"), format!("scene = \"s.toml\"\nscripts = [\"{script}\"]\nreplay = {{ steps = 2, checksum = \"0000000000000000\" }}\n")).unwrap();
        fs::write(at.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
        fs::write(at.join(script), source).unwrap();
    }
    let written = frost(&["test", "--write", folder.join("plain").to_str().unwrap()]);
    assert!(written.status.success(), "{}", text(&written.stdout));
    folder
}

#[test]
fn a_game_in_csharp_is_refused_in_a_sentence_and_passed_over_by_frost_test() {
    let folder = games();
    let run = frost(&["run", "--headless", "--steps", "1", folder.join("sharp/game.toml").to_str().unwrap()]);
    let said = text(&run.stderr);
    assert!(!run.status.success(), "{said}");
    assert!(said.contains("E0482: the project names the C# script go.cs, and this program was built without C# (the `dotnet` feature)"), "{said}");
    assert!(!said.contains("not valid Luau"), "not taken for a Luau script: {said}");
    assert!(
        said.contains("take the download with C#, whose name ends in `-csharp`"),
        "it names the download that plays it: {said}"
    );

    let tested = frost(&["test", folder.to_str().unwrap()]);
    let said = text(&tested.stdout);
    assert!(tested.status.success(), "{said}{}", text(&tested.stderr));
    assert!(said.contains("sharp/game.toml: skipped: a game in C#, and this frost was built without C# (the `dotnet` feature)\n"), "{said}");
    assert!(said.contains("plain/game.toml: ok: "), "{said}");
    assert!(said.ends_with("tested 1 game: all passed\n"), "{said}");
}
