//! Two `frost run --headless --host/--join` processes playing Duel in real time on
//! 127.0.0.1, 60 steps a second by the clock, with latency, jitter and loss on what each
//! sends. A complete run repeats only after a timing miss, at most three times;
//! every attempted run must pass all checksum, count and prediction checks.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frost() -> Command {
    Command::new(env!("CARGO_BIN_EXE_frost"))
}

/// The world's checksum after every step of the recording played alone, to `steps`.
fn alone(game: &Path, steps: u64) -> Vec<String> {
    let mut serve = frost()
        .args(["serve", game.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = serve.stdin.take().unwrap();
    let mut output = BufReader::new(serve.stdout.take().unwrap());
    let mut sums = Vec::new();
    for step in 1..=steps {
        use std::io::Write;
        writeln!(input, r#"{{"jsonrpc":"2.0","id":{step},"method":"game.seek","params":{{"step":{step}}}}}"#)
            .unwrap();
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        let reply: serde_json::Value = serde_json::from_str(&line).unwrap();
        sums.push(reply["result"]["checksum"].as_str().unwrap().to_owned());
    }
    drop(input);
    serve.wait().unwrap();
    sums
}

#[test]
#[ignore = "real time: 60 s of play, by hand in a release build"]
fn two_peers_play_duel_in_real_time_for_a_minute_over_a_bad_loopback() {
    let mut error = f64::INFINITY;
    for _ in 0..3 {
        error = error.min(live(&[]));
        if error < 0.5 {
            break;
        }
    }
    assert!(error < 0.5, "60 s of play, best of at most 3: {error} s from real time");
}

/// The same with each player's input read as held keys, the recording held step by step
/// by the clock (`--keys`): the path a keyboard takes.
#[test]
#[ignore = "real time: 60 s of play, by hand in a release build"]
fn two_peers_play_duel_with_held_keys_in_real_time_for_a_minute() {
    let mut error = f64::INFINITY;
    for _ in 0..3 {
        error = error.min(live(&["--keys"]));
        if error < 0.5 {
            break;
        }
    }
    assert!(error < 0.5, "60 s of play, best of at most 3: {error} s from real time");
}

fn live(extra: &[&str]) -> f64 {
    let seconds = 60;
    let game = root().join("fixtures/duel/game.toml");
    let folder = root().join("target/tmp").join(format!("net_live{}", extra.join("")));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let sums = [folder.join("host.txt"), folder.join("peer.txt")];
    let common = |sums: &Path| {
        vec![
            "run".to_owned(),
            "--headless".to_owned(),
            "--seconds".to_owned(),
            seconds.to_string(),
            "--condition".to_owned(),
            "30,10,0.1".to_owned(),
            "--shown".to_owned(),
            "--sums".to_owned(),
            sums.to_str().unwrap().to_owned(),
        ]
        .into_iter()
        .chain(extra.iter().map(|arg| (*arg).to_owned()))
        .collect::<Vec<_>>()
    };
    let begun = Instant::now();
    let mut host =
        frost().args(common(&sums[0])).arg("--host").arg(&game).stdout(Stdio::piped()).spawn().unwrap();
    let mut said = BufReader::new(host.stdout.take().unwrap());
    let mut first = String::new();
    said.read_line(&mut first).unwrap();
    let address = first.trim().strip_prefix("hosting at ").unwrap_or_else(|| panic!("{first}")).to_owned();
    let peer = frost().args(common(&sums[1])).args(["--join", &address]).arg(&game).output().unwrap();
    let mut rest = String::new();
    std::io::Read::read_to_string(&mut said, &mut rest).unwrap();
    assert!(host.wait().unwrap().success());
    assert!(peer.status.success(), "{}", String::from_utf8_lossy(&peer.stderr));
    let peer_said = String::from_utf8_lossy(&peer.stdout).into_owned();
    println!("host:\n{rest}peer:\n{peer_said}took {:.1} s", begun.elapsed().as_secs_f64());

    let steps = seconds * 60;
    let mut error = 0.0_f64;
    for said in [&rest, &peer_said] {
        // The clock kept: 3600 steps in 60 s, give or take half a second.
        let line = said.lines().next().unwrap();
        let took: f64 = line.split(" steps in ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!(took.is_finite(), "{line}");
        error = error.max((took - seconds as f64).abs());
        assert!(
            line.contains(&format!("{steps} steps")) && line.ends_with(&format!("{steps} confirmed")),
            "{line}"
        );
        // No frame showed a world whose predicted part went back more than the window:
        // whatever a correction took back of a picture was at most 8 steps old. (A run
        // of wrong frames may be longer: a player who keeps changing what they press
        // keeps the newest steps predicted, each corrected within the window.)
        let frames = said.lines().find(|line| line.starts_with("frames shown")).unwrap();
        let deepest: u64 = frames
            .split("deepest prediction shown ")
            .nth(1)
            .unwrap()
            .split(' ')
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert!(deepest <= 8, "{frames}");
    }
    let read =
        |file: &Path| std::fs::read_to_string(file).unwrap().lines().map(str::to_owned).collect::<Vec<_>>();
    let (host_sums, peer_sums) = (read(&sums[0]), read(&sums[1]));
    assert_eq!(host_sums.len() as u64, steps);
    assert_eq!(host_sums, peer_sums, "the two peers' checksums at every confirmed step");
    assert_eq!(host_sums, alone(&game, steps), "and the recording's, played alone");
    error
}
