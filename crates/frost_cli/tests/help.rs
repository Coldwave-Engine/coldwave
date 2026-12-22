//! Every command answers `--help`: what a tool asks to learn whether an engine has a
//! command. Each command the commands table in AGENTS.md names, and each `frost help`
//! lists, prints what it takes and exits 0, the same three ways; one the help calls not
//! built yet exits 2.

use std::path::Path;
use std::process::Command;

/// Stdout and the exit status of `frost ARGS`.
fn frost(args: &[&str]) -> (String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap();
    (String::from_utf8_lossy(&output.stdout).into_owned(), output.status.code())
}

/// The commands the table of AGENTS.md names: the first word after each `frost`.
fn table() -> Vec<String> {
    let agents =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../AGENTS.md")).unwrap();
    let rows = agents.lines().filter(|line| line.starts_with("| `frost "));
    let mut verbs: Vec<String> = rows
        .flat_map(|row| row.split('|').nth(1).unwrap_or_default().split("`frost ").skip(1).map(str::to_owned))
        .filter_map(|named| {
            named.split(|letter: char| !letter.is_ascii_alphabetic()).next().map(str::to_owned)
        })
        .filter(|verb| !verb.is_empty())
        .collect();
    verbs.sort();
    verbs.dedup();
    verbs
}

/// The commands `frost help --all` lists: the word after each `frost` a line starts with.
fn listed(help: &str) -> Vec<String> {
    help.lines()
        .filter_map(|line| line.strip_prefix("  frost ")?.split_whitespace().next())
        .filter(|word| word.chars().all(|letter| letter.is_ascii_lowercase()))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_command_says_what_it_takes_and_one_not_built_says_so() {
    let (help, status) = frost(&["help", "--all"]);
    assert_eq!(status, Some(0));
    assert_eq!(frost(&["--help", "--all"]), (help.clone(), Some(0)));
    let unbuilt: Vec<String> = help
        .lines()
        .find_map(|line| line.strip_prefix("Not built yet: "))
        .unwrap()
        .trim_end_matches('.')
        .split(", ")
        .map(str::to_owned)
        .collect();
    let mut verbs = listed(&help);
    verbs.extend(table());
    verbs.sort();
    verbs.dedup();
    assert!(verbs.len() >= 18, "{verbs:?}");
    for verb in &verbs {
        let ways = [
            frost(&[verb, "--help"]),
            frost(&[verb, "-h"]),
            frost(&["help", verb]),
            frost(&[verb, "x.toml", "--help"]),
        ];
        if unbuilt.contains(verb) {
            assert!(
                ways.iter().all(|(said, status)| said.is_empty() && *status == Some(2)),
                "{verb}: {ways:?}"
            );
            continue;
        }
        let (said, status) = &ways[0];
        assert_eq!(*status, Some(0), "frost {verb} --help");
        assert!(said.contains(&format!("frost {verb}")), "frost {verb} --help says:\n{said}");
        assert!(ways.iter().all(|way| way == &ways[0]), "{verb}: the four ways differ");
    }
    assert_eq!(frost(&["frobnicate", "--help"]).1, Some(2), "a word that is no command");
}

/// `frost`, `frost help` and `frost --help` are short: the commands a game is made with, in
/// the order they are first used, then the name of every other one this frost has (`film` was
/// missing, and nothing said so), then where every command's lines are.
#[test]
fn the_first_help_is_short_and_starts_with_making_a_game() {
    let (short, status) = frost(&["--help"]);
    assert_eq!(status, Some(0));
    for same in [frost(&[]), frost(&["help"]), frost(&["-h"])] {
        assert_eq!(same, (short.clone(), Some(0)));
    }
    assert!(short.lines().count() < 25, "{short}");
    let verbs: Vec<&str> =
        short.lines().filter_map(|line| line.strip_prefix("  frost ")?.split_whitespace().next()).collect();
    assert_eq!(
        verbs,
        [
            "new",
            "dev",
            "check",
            "test",
            "playtest",
            "profile",
            "optimize",
            "prove",
            "review",
            "run",
            "export",
            "reference",
            "mcp"
        ]
    );
    assert!(short.ends_with(
        "Every command: `frost help --all`. One command: `frost help COMMAND` or `frost COMMAND --help`.\n"
    ));
    let (making, others) = short.split_once("\nAlso: ").expect(&short);
    assert!(!making.contains("budgets"), "a maintainer's tool is not the first thing a maker reads");
    let named: Vec<&str> = (making.split("frost ").skip(1))
        .chain(others.split(',').map(str::trim_start))
        .filter_map(|rest| rest.split(|letter: char| !letter.is_ascii_lowercase()).next())
        .collect();
    for verb in listed(&frost(&["help", "--all"]).0) {
        let has = verb != "relay" || cfg!(feature = "relay");
        assert_eq!(named.contains(&verb.as_str()), has, "frost --help and {verb}:\n{short}");
    }
}

/// No download has the relay (`scripts/release` names what its `frost` is built with), and
/// wherever the help tells of one it says so, as a `frost` without it does when asked for it.
#[test]
fn the_help_says_no_download_has_the_relay_and_none_has() {
    let release = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release");
    assert!(!std::fs::read_to_string(release).unwrap().contains("relay"), "a download has it: say so");
    let help = frost(&["help", "--all"]).0.split_whitespace().collect::<Vec<_>>().join(" ");
    for said in [
        "The same through a relay (`frost relay`, which no download has yet)",
        "Run a relay for games played over the internet. No download has it yet",
    ] {
        assert!(help.contains(said), "{said}");
    }
    if !cfg!(feature = "relay") {
        let asked = Command::new(env!("CARGO_BIN_EXE_frost")).arg("relay").output().unwrap();
        assert!(String::from_utf8_lossy(&asked.stderr).contains("no download has the relay yet"));
        assert_eq!(asked.status.code(), Some(2));
    }
}

/// `frost doctor` checks this machine and this `frost` and changes nothing: a line a check,
/// `ok`, `FIX` with the line that fixes it, `warn` or `skip`, then a count; `--json` is
/// the same in 4 KB at most, and `--why NAME` explains one check.
#[test]
fn doctor_says_what_is_ready_and_what_to_fix() {
    let doctor = |args: &[&str]| {
        let started = std::time::Instant::now();
        let output = Command::new(env!("CARGO_BIN_EXE_frost"))
            .arg("doctor")
            .args(args)
            .env("PATH", "/usr/bin:/bin")
            .output()
            .unwrap();
        (String::from_utf8_lossy(&output.stdout).into_owned(), output.status.code(), started.elapsed())
    };
    let (said, code, took) = doctor(&[]);
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines[0].starts_with("ok   version     frost "), "{said}");
    // With a PATH that has no `frost`, the path check says so and how to fix it.
    let path =
        lines.iter().position(|line| line.starts_with("FIX  path        frost is not on PATH")).expect(&said);
    assert!(lines[path + 1].trim_start().starts_with("export PATH=\""), "{said}");
    assert!(said.contains("templates"), "{said}");
    let last = lines.last().unwrap();
    assert!(last.contains("to fix (") && last.ends_with("explains one"), "{said}");
    assert_eq!(code, Some(1));
    for line in lines.iter().filter(|line| !line.starts_with(' ')) {
        // A check's line opens with how it went; a part's with `part`: here, or what gets it.
        let status =
            ["ok   ", "FIX  ", "warn ", "skip ", "part "].iter().any(|status| line.starts_with(status));
        assert!(status || *line == *last, "{line}");
    }
    // Every check at once, each program stopped when slow: well under the time a person waits.
    assert!(took < std::time::Duration::from_secs(4), "{took:?}");

    let (json, code, _) = doctor(&["--json"]);
    assert!(json.trim_end().len() <= 4096, "{} bytes", json.len());
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!((json["ready"].as_bool(), code), (Some(false), Some(1)));
    assert_eq!(json["checks"][0]["name"], "version");
    assert!(json["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|check| check["name"] == "path" && check["status"] == "fix"));

    let (why, _, _) = doctor(&["--why", "gpu-timing"]);
    assert!(
        why.starts_with("gpu-timing\n\n") && why.contains("GPU time is null") && why.contains("\nNow: "),
        "{why}"
    );
    let refused =
        Command::new(env!("CARGO_BIN_EXE_frost")).args(["doctor", "--why", "gpu-timng"]).output().unwrap();
    assert_eq!(refused.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&refused.stderr).contains("gpu-timing"));
}

/// A phone's tools are looked at when they are wanted: on a machine with no Android SDK,
/// `frost doctor` says Android's checks are skipped and how to have them, and exits 1 only
/// for what it did look at; `--android`, or a game made for Android in the folder it runs
/// in, says what to fix and exits 1.
#[test]
fn doctor_looks_at_a_phone_when_it_is_wanted() {
    let home = std::env::temp_dir().join(format!("frost-doctor-phone-{}", std::process::id()));
    let game = home.join("game");
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("game.toml"), "[android]\n").unwrap();
    let doctor = |args: &[&str], here: &Path| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_frost"));
        command.arg("doctor").args(args).current_dir(here).env("HOME", &home).env("PATH", "/usr/bin:/bin");
        for name in ["ANDROID_HOME", "ANDROID_SDK_ROOT", "ANDROID_NDK_HOME"] {
            command.env_remove(name);
        }
        let output = command.output().unwrap();
        (String::from_utf8_lossy(&output.stdout).into_owned(), output.status.code())
    };
    let (said, code) = doctor(&[], &home);
    let sdk = said.lines().find(|line| line.starts_with("skip android-sdk ")).expect(&said);
    assert!(sdk.contains("`frost doctor --android`") && sdk.contains("a game made for Android"), "{said}");
    for name in ["adb", "ndk", "xcode"] {
        assert!(
            said.lines().any(|line| line.starts_with("skip ") && line[5..].starts_with(&format!("{name} "))),
            "{said}"
        );
    }
    let fixes = said.lines().any(|line| line.starts_with("FIX "));
    assert_eq!(code, Some(i32::from(fixes)), "exit 1 only for a check looked at\n{said}");

    for (args, here) in [(&["--android"][..], &home), (&[][..], &game)] {
        let (said, code) = doctor(args, here);
        assert!(said.lines().any(|line| line.starts_with("FIX  android-sdk ")), "{args:?}\n{said}");
        assert_eq!(code, Some(1), "{said}");
    }
    let _ = std::fs::remove_dir_all(&home);
}
