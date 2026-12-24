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

/// Every download has the relay: it is among the features `frost` has when none is named, and
/// `scripts/release` builds its `frost` with those. The help tells of it, and a `frost` built
/// without it says where to get one. Playing through one every `frost` can.
#[test]
fn every_download_has_the_relay_and_the_help_tells_of_it() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = std::fs::read_to_string(here.join("Cargo.toml")).unwrap();
    let default = manifest.lines().find(|line| line.starts_with("default = ")).expect("its default features");
    assert!(default.contains("\"relay\""), "{default}");
    let release = std::fs::read_to_string(here.join("../../scripts/release")).unwrap();
    let built = release
        .split_once("def build(")
        .and_then(|(_, rest)| rest.split_once("\ndef "))
        .expect("its build")
        .0;
    assert!(built.contains("\"frost_cli\"") && !built.contains("--no-default-features"), "{built}");
    let help = frost(&["help", "--all"]).0.split_whitespace().collect::<Vec<_>>().join(" ");
    for said in [
        "The same through the relay the project names (`[net] relay`)",
        "Run a relay for games played over the internet. One UDP socket",
    ] {
        assert!(help.contains(said), "{said}");
    }
    assert!(!help.contains("No download"), "the help says a download lacks something");
    let asked = Command::new(env!("CARGO_BIN_EXE_frost")).args(["relay", "--public-key"]).output().unwrap();
    let said = String::from_utf8_lossy(&asked.stderr);
    assert_eq!(said.contains("built without the relay"), !cfg!(feature = "relay"), "{said}");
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
    let set = if cfg!(windows) { "$env:Path = \"" } else { "export PATH=\"" };
    assert!(lines[path + 1].trim_start().starts_with(set), "{said}");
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
