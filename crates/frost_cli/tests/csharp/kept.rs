//! The static fields of a game in C# under .NET, handed over without a walk when nothing but
//! the library's counters changed (`frost_script`'s `dotnet/Fusion.Kept.cs`), and walked every
//! step where .NET's lists keep no count of their changes: the same world either way.

use std::path::Path;
use std::process::Command;

/// The run checksum of 42 steps (the 43rd throws), and how many steps of the bench's were handed over
/// without a walk and how many walked for want of a list's count, with the lists' count
/// taken away or not.
fn played(game: &Path, unversioned: bool) -> (String, f64, f64) {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let on = if unversioned { "1" } else { "0" };
    let run = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "42", game.to_str().unwrap()])
        .env("FROST_CACHE", &cache)
        .env("FROST_KEPT_UNVERSIONED", on)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stdout).into_owned() + &String::from_utf8_lossy(&run.stderr);
    let checksum =
        said.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap_or_else(|| panic!("{said}"));
    let bench = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["bench", "--json", "--warm", "5", "--steps", "30", game.to_str().unwrap()])
        .env("FROST_CACHE", &cache)
        .env("FROST_KEPT_UNVERSIONED", on)
        .output()
        .unwrap();
    let said: serde_json::Value = serde_json::from_slice(&bench.stdout)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&bench.stderr)));
    let median = |name: &str| {
        let rows = said.pointer("/games/0/counters").or_else(|| said.pointer("/counters"));
        rows.and_then(|rows| rows.as_array()?.iter().find(|row| row["name"] == name)?["median"].as_f64())
            .unwrap_or(0.0)
    };
    (checksum.to_owned(), median("csharp.kept.quiet"), median("csharp.kept.walked.unversioned"))
}

#[test]
fn without_a_count_of_a_list_s_changes_every_step_is_walked_and_the_world_is_the_same() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../frost_remote/tests/fusion/asleep/game.toml");
    let (counted, quiet, walked) = played(&game, false);
    assert_eq!((quiet, walked), (1.0, 0.0), "most steps of a game asleep are handed over without a walk");
    let (uncounted, quiet, walked) = played(&game, true);
    assert_eq!((quiet, walked), (0.0, 1.0), "with no count of a list's changes, each step is walked");
    assert_eq!(counted, uncounted, "the same world after every step, whose run checksum covers them all");
}
