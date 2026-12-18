//! Multiplayer by rollback with real processes: `frost serve` peers on 127.0.0.1 playing
//! fixtures/duel, with latency, jitter and loss put on what they send. Nothing leaves
//! this machine: every socket is on the loopback address.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One `frost serve` on standard streams, ended when dropped.
struct Peer {
    child: Child,
    input: Option<ChildStdin>,
    /// Its answers, a line each, read by a thread of their own so a wait can end.
    output: Receiver<String>,
    asked: u64,
    /// The method of the last request sent, named when its answer never comes.
    method: String,
}

/// The longest an answer is waited for. The slowest request here (a run of four peers
/// that waits `WAIT_MS` on a cut-off one) is answered in under 13 s alone: almost twenty
/// times that is for a loaded machine, and under the gate's ten minutes. A peer that waits without end (a
/// differing checksum unseen, its run waiting for peers whose runs had ended) fails
/// here in words, not at the gate's ten minutes in silence.
const ANSWER_WITHIN: Duration = Duration::from_secs(240);

/// How long the peers wait on a silent one before they drop it, in the tests of four
/// whose subject is a drop or a desync. A peer unheard for longer is rightly dropped,
/// and on a busy machine a healthy one was: at load 25 to 30 one step of the debug
/// build took 1.7 to 3.3 s (the host's `slowest_us`), and with 2 s of waiting the host
/// dropped all three, or two peers decided apart and their worlds differed.
/// Three times the longest stall seen; it lengthens only the runs that wait on a cut.
const WAIT_MS: u64 = 10_000;

/// The latency on the link of the peer a test cuts off or silences 300 ms into a run of
/// 3,000 steps, so that the run cannot be over by then. Played as fast as inputs come,
/// such a run took 286 ms: the cut or the silence came after its end, nobody was
/// dropped, and the tests failed the more often the quieter the machine. With it, no step is confirmed before that peer's input for it has come,
/// and no peer plays more than its window and input delay (8 and 2) past what it has
/// confirmed, so at most about 22 steps go by in a latency: 3,000 take 2.7 s at the
/// least (4.8 s measured), on the fastest machine as on any.
const PACED_MS: u64 = 20;

impl Peer {
    fn new(game: &str) -> Self {
        let file = root().join("fixtures/duel").join(game);
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", file.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let (lines, output) = mpsc::channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let Ok(line) = line else { break };
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        let mut peer = Self { child, input, output, asked: 0, method: String::new() };
        // Up, with its game loaded, before anything is timed: a joiner's wait and the
        // host's are for each other, not for a process still starting on a busy
        // machine (a join ran out of its 10 s with four processes starting).
        peer.ask("game.info", json!({}));
        peer
    }

    /// Sends a request without waiting for its answer.
    fn send(&mut self, method: &str, params: Value) {
        self.asked += 1;
        method.clone_into(&mut self.method);
        let line = json!({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params});
        writeln!(self.input.as_mut().unwrap(), "{line}").unwrap();
    }

    /// The answer to the last request sent: its result, or its error.
    fn answer(&mut self) -> Result<Value, Value> {
        loop {
            let line = match self.output.recv_timeout(ANSWER_WITHIN) {
                Ok(line) => line,
                Err(RecvTimeoutError::Disconnected) => {
                    panic!("frost serve ended before answering {}", self.method)
                }
                Err(RecvTimeoutError::Timeout) => {
                    panic!("no answer to {} in {} s", self.method, ANSWER_WITHIN.as_secs())
                }
            };
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == json!(self.asked) {
                return match reply.get("error") {
                    Some(error) => Err(error.clone()),
                    None => Ok(reply["result"].clone()),
                };
            }
        }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.send(method, params);
        self.answer().unwrap_or_else(|error| panic!("{method}: {error}"))
    }

    fn refused(&mut self, method: &str, params: Value) -> String {
        self.send(method, params);
        let error = self.answer().expect_err(method);
        error["data"]["code"].as_str().unwrap().to_owned()
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        // Its input closed first, then the process, so nothing is left listening.
        self.input.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A host and `others` peers joined to it, every one's link made worse as `condition`
/// says (seeded apart), and the host's `net.run` sent: what remains is to send each
/// joiner's `net.run` and read every answer.
fn session(game: &str, others: usize, condition: Value, steps: u64) -> Vec<Peer> {
    let mut host = Peer::new(game);
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    assert!(address.starts_with("127.0.0.1:"), "{address}");
    let mut seeded = condition.clone();
    seeded["seed"] = json!(1);
    host.ask("net.condition", seeded);
    let mut peers = vec![host];
    for _ in 0..others {
        let mut peer = Peer::new(game);
        peer.send("net.join", json!({"address": address}));
        peers.push(peer);
    }
    peers[0].send("net.run", json!({"steps": steps, "input": "recorded"}));
    let mut given = Vec::new();
    for (k, peer) in peers.iter_mut().enumerate().skip(1) {
        let joined = peer.answer().unwrap();
        given.push(joined["player"].as_u64().unwrap());
        let mut seeded = condition.clone();
        seeded["seed"] = json!(k + 1);
        peer.ask("net.condition", seeded);
        peer.send("net.run", json!({"steps": steps, "input": "recorded"}));
    }
    given.sort_unstable();
    assert_eq!(given, (1..=others as u64).collect::<Vec<_>>(), "each joiner is given a player of its own");
    peers
}

/// The checksum after every step of the recording, played alone.
fn alone(game: &str, steps: u64) -> Vec<String> {
    let mut peer = Peer::new(game);
    (1..=steps)
        .map(|step| peer.ask("game.seek", json!({"step": step}))["checksum"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn two_peers_over_a_bad_loopback_come_to_the_checksum_of_the_recording_at_every_confirmed_step() {
    let steps = 1200;
    let condition = json!({"latency_ms": 30, "jitter_ms": 12, "loss": 0.1});
    let mut peers = session("game.toml", 1, condition, steps);
    let mut sums = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!(ran["desync"], Value::Null, "{ran}");
        assert_eq!((ran["played"].as_u64(), ran["confirmed"].as_u64()), (Some(steps), Some(steps)), "{ran}");
        assert!(ran["link"]["dropped"].as_u64().unwrap() > 0, "datagrams were lost on purpose: {ran}");
        let status = peer.ask("net.status", json!({"sums": true}));
        sums.push(
            status["sums"]
                .as_array()
                .unwrap()
                .iter()
                .map(|sum| sum.as_str().unwrap().to_owned())
                .collect::<Vec<_>>(),
        );
        println!("player {}: {}", ran["player"], ran["counters"]);
    }
    let rolled: u64 = peers
        .iter_mut()
        .map(|peer| peer.ask("net.status", json!({}))["counters"]["rollbacks"].as_u64().unwrap())
        .sum();
    assert!(rolled > 0, "with 30 ms of latency some prediction was wrong");
    assert_eq!(sums[0], sums[1], "the two peers' checksums at every confirmed step");
    assert_eq!(sums[0], alone("game.toml", steps), "and the recording's, played alone");

    // What each peer played is the recording `frost test` holds: the project's own, in
    // the file it names.
    let project = std::fs::read_to_string(root().join("fixtures/duel/run.toml")).unwrap();
    for peer in &mut peers {
        let history = peer.ask("input.history", json!({}));
        let recording = history["recording"].as_str().unwrap();
        assert!(
            project.contains(recording.trim()),
            "the net session's input is the fixture's recording:\n{recording}"
        );
        let left = peer.ask("net.leave", json!({}));
        assert_eq!(left["step"], json!(steps));
    }
}

#[test]
fn four_peers_come_to_one_checksum_at_every_confirmed_step() {
    let steps = 600;
    let mut peers = session("four.toml", 3, json!({"latency_ms": 12, "jitter_ms": 6, "loss": 0.05}), steps);
    let mut sums = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!(ran["confirmed"], json!(steps), "{ran}");
        assert_eq!(ran["peers"].as_array().unwrap().len(), 3);
        sums.push(peer.ask("net.status", json!({"sums": true}))["sums"].clone());
    }
    assert!(sums.iter().all(|one| *one == sums[0]), "every peer's checksums");
    assert_eq!(sums[0], json!(alone("four.toml", steps)));
}

#[test]
fn a_world_changed_on_one_peer_is_caught_at_the_next_checksum_and_the_value_named() {
    let mut host = Peer::new("game.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut other = Peer::new("game.toml");
    other.send("net.join", json!({"address": address}));
    host.send("net.run", json!({"steps": 300, "input": "recorded"}));
    other.answer().unwrap();
    other.ask("net.desync", json!({"step": 100}));
    other.send("net.run", json!({"steps": 300, "input": "recorded"}));
    for peer in [&mut host, &mut other] {
        let ran = peer.answer().unwrap();
        let desync = &ran["desync"];
        // The first checksum after step 100 is step 120's (one every 30 steps).
        assert_eq!(desync["step"], json!(120), "{ran}");
        assert_ne!(desync["here"], desync["there"]);
        assert_eq!(desync["part"], json!("Transform.x"), "{desync}");
        // The thing moved: by one unit at step 100, by whatever the physics made of
        // that by step 120, named by both peers with both values.
        assert!(desync["thing"].is_string(), "{desync}");
        let here: f64 = desync["value_here"].as_str().unwrap().parse().unwrap();
        let there: f64 = desync["value_there"].as_str().unwrap().parse().unwrap();
        assert!(here != there, "{desync}");
        // Who wrote it, on each side, played again with blame on: the physics moves the
        // thing on both after the client's write of step 100.
        assert!(desync["written_here"].is_object() && desync["written_there"].is_object(), "{desync}");
    }
}

/// One world of four made to differ: every peer's run ends and says so, the three that
/// agree too. Each holds the checksum of every other peer for a step, not only the last
/// one heard: a peer that heard the differing one and then an agreeing one for the same
/// step once knew nothing, and waited without end for the peers whose runs had ended.
#[test]
fn a_world_changed_on_one_peer_of_four_ends_every_peer_s_run_in_words() {
    let mut host = Peer::new("four.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut peers = vec![host];
    for _ in 0..3 {
        let mut peer = Peer::new("four.toml");
        peer.send("net.join", json!({"address": address}));
        peers.push(peer);
    }
    let run = json!({"steps": 300, "input": "recorded", "timeout_ms": WAIT_MS});
    peers[0].send("net.run", run.clone());
    for peer in &mut peers[1..] {
        peer.answer().unwrap();
    }
    peers[3].ask("net.desync", json!({"step": 100}));
    for peer in &mut peers[1..] {
        peer.send("net.run", run.clone());
    }
    for (k, peer) in peers.iter_mut().enumerate() {
        let ran = peer.answer().unwrap_or_else(|error| panic!("peer {k}: {error}"));
        // The first checksum after step 100 is step 120's (one every 30 steps).
        assert_eq!(ran["desync"]["step"], json!(120), "peer {k}: {ran}");
        assert_ne!(ran["desync"]["here"], ran["desync"]["there"], "peer {k}: {ran}");
    }
}

/// A value a script writes every step, made to differ on one peer: both name the script's
/// file, line and the line's text as the last to write it, played again aside from the
/// last moment both agreed on with blame on.
#[test]
fn a_desync_names_the_script_line_that_last_wrote_the_value() {
    let mut host = Peer::new("game.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut other = Peer::new("game.toml");
    other.send("net.join", json!({"address": address}));
    host.send("net.run", json!({"steps": 300, "input": "recorded"}));
    other.answer().unwrap();
    other.ask("net.desync", json!({"step": 100, "entity": "match", "component": "Match", "field": "travel"}));
    other.send("net.run", json!({"steps": 300, "input": "recorded"}));
    let script = std::fs::read_to_string(root().join("fixtures/duel/duel.luau")).unwrap();
    let line = 1 + script.lines().position(|line| line.contains(r#"set(m, "Match", "travel""#)).unwrap();
    for peer in [&mut host, &mut other] {
        let ran = peer.answer().unwrap();
        let desync = &ran["desync"];
        assert_eq!(
            (&desync["step"], &desync["part"], &desync["thing"]),
            (&json!(120), &json!("Match.travel"), &json!("match")),
            "{desync}"
        );
        for side in ["written_here", "written_there"] {
            let written = &desync[side];
            assert_eq!(written["kind"], json!("script"), "{side}: {desync}");
            assert_eq!(written["file"], json!("duel.luau"), "{side}: {desync}");
            assert_eq!(written["line"], json!(line), "{side}: {desync}");
            assert!(written["text"].as_str().unwrap().contains("travel"), "{side}: {desync}");
        }
    }
}

#[test]
fn what_cannot_be_played_over_a_network_is_refused_with_its_code() {
    let mut single = Peer::new("../2d/game.toml");
    assert_eq!(single.refused("net.host", json!({})), "E0545");
    assert_eq!(single.refused("net.status", json!({})), "E0544");

    let mut host = Peer::new("game.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    assert_eq!(host.refused("net.host", json!({})), "E0544", "one session at a time");
    let mut stranger = Peer::new("four.toml");
    // The host's refusal comes from its link's own thread, whatever the host is doing:
    // no give-up of the joiner's can outrun it, and the joiner may wait long.
    stranger.send("net.join", json!({"address": address, "timeout_ms": 60000}));
    host.send("net.run", json!({"steps": 10, "timeout_ms": 1500}));
    let joined = stranger.answer().expect_err("another game's files");
    assert_eq!(joined["data"]["code"], json!("E0541"), "{joined}");
    let ran = host.answer().expect_err("nobody joined");
    assert_eq!(ran["data"]["code"], json!("E0549"), "{ran}");
    let mut late = Peer::new("game.toml");
    assert_eq!(late.refused("net.join", json!({"address": "nowhere"})), "E0548");
}

/// E0543's lift, written before it can pass: a game in C# is played over a network once
/// (1) the C# generator that refuses wall clocks, unseeded random and Guid.NewGuid at
/// compile time (CW105, reported as E0309) built it, and (2) a second kind of CPU has
/// played every C# fixture to the bit (fixtures/csharp/witness.toml). Then Duel in C#
/// plays over loopback to one checksum at every confirmed step, and a C# script that
/// reads the clock is refused when it loads, before net.host is reached.
#[test]
#[ignore = "E0543 lifts when csharp4's CW105 and an x86 witness land"]
fn a_game_in_csharp_plays_over_a_network_once_its_analyzer_and_a_second_cpu_vouch_for_it() {
    let steps = 600;
    let mut host = Peer::new("../csharp/duel/game.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut other = Peer::new("../csharp/duel/game.toml");
    other.send("net.join", json!({"address": address}));
    host.send("net.run", json!({"steps": steps, "input": "recorded"}));
    other.answer().unwrap();
    other.send("net.run", json!({"steps": steps, "input": "recorded"}));
    let mut sums = Vec::new();
    for peer in [&mut host, &mut other] {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!(ran["desync"], Value::Null, "{ran}");
        sums.push(peer.ask("net.status", json!({"sums": true}))["sums"].clone());
    }
    assert_eq!(sums[0], sums[1]);
    assert_eq!(sums[0], json!(alone("../csharp/duel/game.toml", steps)));

    let clock = root().join("target/tmp/net_csharp_clock");
    let _ = std::fs::remove_dir_all(&clock);
    std::fs::create_dir_all(&clock).unwrap();
    for name in ["game.toml", "court.toml"] {
        std::fs::copy(root().join("fixtures/csharp/duel").join(name), clock.join(name)).unwrap();
    }
    std::fs::write(
        clock.join("main.cs"),
        "using Coldwave;\npublic class Duel : Script {\n    public override void Step(float dt) {\n        var now = System.DateTime.Now;\n    }\n}\n",
    )
    .unwrap();
    let checked = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["check", clock.join("game.toml").to_str().unwrap()])
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&checked.stdout).into_owned() + &String::from_utf8_lossy(&checked.stderr);
    assert!(
        said.contains("E0309"),
        "the clock is refused when the script is built, before any net.host: {said}"
    );
}

/// A peer that goes silent (its process ended with no goodbye) is dropped by the peer
/// that decides once `timeout_ms` passes, from one step, the same on every peer still
/// in: the others play on to the end and come to one checksum at every confirmed step.
#[test]
fn a_silent_peer_is_dropped_from_one_step_and_the_others_play_on() {
    let steps = 3000;
    let mut host = Peer::new("four.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut peers = vec![host];
    for _ in 0..3 {
        let mut peer = Peer::new("four.toml");
        peer.send("net.join", json!({"address": address}));
        peers.push(peer);
    }
    let run = json!({"steps": steps, "input": "recorded", "timeout_ms": WAIT_MS});
    peers[0].send("net.run", run.clone());
    for peer in &mut peers[1..] {
        peer.answer().unwrap();
    }
    // Paced by the one to go silent, so the run is under way when it does.
    peers[3].ask("net.condition", json!({"latency_ms": PACED_MS}));
    for peer in &mut peers[1..] {
        peer.send("net.run", run.clone());
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    // The last to join, ended as a crash ends it: no goodbye.
    let silent = peers.pop().unwrap();
    drop(silent);
    let mut sums = Vec::new();
    let mut froms = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!((ran["confirmed"].as_u64(), &ran["desync"]), (Some(steps), &Value::Null), "{ran}");
        let gone: Vec<&Value> =
            ran["peers"].as_array().unwrap().iter().filter(|peer| peer["left"] == json!(true)).collect();
        assert_eq!(gone.len(), 1, "{ran}");
        froms.push((gone[0]["player"].clone(), gone[0]["from"].clone()));
        sums.push(peer.ask("net.status", json!({"sums": true}))["sums"].clone());
    }
    assert!(
        froms.iter().all(|from| *from == froms[0]),
        "one player, from one step, on every peer: {froms:?}"
    );
    assert!(froms[0].1.as_u64().unwrap() < steps, "{froms:?}");
    assert!(
        sums.iter().all(|one| *one == sums[0]),
        "every peer still in, one checksum at every confirmed step"
    );
}

/// A peer whose link is cut for longer than the others wait is dropped by them; when it
/// hears from them again it is told so, and its run ends in words with a code, never a
/// silent stall; the others play on, unaffected, once the cut is mended.
#[test]
fn a_cut_off_peer_is_told_the_others_played_on_without_it() {
    let steps = 3000;
    let mut host = Peer::new("four.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut peers = vec![host];
    for _ in 0..3 {
        let mut peer = Peer::new("four.toml");
        peer.send("net.join", json!({"address": address}));
        peers.push(peer);
    }
    let run = json!({"steps": steps, "input": "recorded", "timeout_ms": WAIT_MS});
    peers[0].send("net.run", run.clone());
    for peer in &mut peers[1..] {
        peer.answer().unwrap();
    }
    // The last to join sends nothing from 300 ms on, for three times as long as the
    // others wait: its run ends when it is told, long before the cut is over. What
    // comes to it still comes. Until the cut, what it sends is late by PACED_MS, so the
    // run is under way when the cut comes.
    peers[3].ask(
        "net.condition",
        json!({"latency_ms": PACED_MS, "cut_after_ms": 300, "cut_for_ms": 3 * WAIT_MS}),
    );
    for peer in &mut peers[1..] {
        peer.send("net.run", run.clone());
    }
    let cut = peers[3].answer().expect_err("the cut-off peer's run ends");
    assert_eq!(cut["data"]["code"], json!("E0549"), "{cut}");
    let said = cut["message"].as_str().unwrap();
    assert!(said.contains("the others played on without you from step"), "{said}");
    let mut sums = Vec::new();
    for peer in &mut peers[..3] {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!((ran["confirmed"].as_u64(), &ran["desync"]), (Some(steps), &Value::Null), "{ran}");
        let gone: Vec<&Value> =
            ran["peers"].as_array().unwrap().iter().filter(|peer| peer["left"] == json!(true)).collect();
        assert_eq!(gone.len(), 1, "{ran}");
        assert!(
            said.contains(&format!("step {}:", gone[0]["from"])),
            "the step it was told is theirs: {said} {}",
            gone[0]
        );
        sums.push(peer.ask("net.status", json!({"sums": true}))["sums"].clone());
    }
    assert!(sums.iter().all(|one| *one == sums[0]), "the others, one checksum at every confirmed step");
}

/// Duel for four, begun by three (`begin_with`), the fourth seat open: its input at rest,
/// which the host gives and sends as it does its own. The host waits `WAIT_MS` for the
/// two joiners whatever the test waits later (with 1 s, joins on a busy machine
/// came too late for the host and ran out of their own 10 s).
fn three_of_four(condition: &Value, steps: u64) -> Vec<Peer> {
    let mut host = Peer::new("four.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    let mut seeded = condition.clone();
    seeded["seed"] = json!(1);
    host.ask("net.condition", seeded);
    let mut peers = vec![host];
    for _ in 0..2 {
        let mut peer = Peer::new("four.toml");
        peer.send("net.join", json!({"address": address}));
        peers.push(peer);
    }
    let run = json!({"steps": steps, "input": "recorded", "timeout_ms": WAIT_MS});
    let mut first = run.clone();
    first["begin_with"] = json!(3);
    peers[0].send("net.run", first);
    for (k, peer) in peers.iter_mut().enumerate().skip(1) {
        peer.answer().unwrap();
        let mut seeded = condition.clone();
        seeded["seed"] = json!(k + 1);
        peer.ask("net.condition", seeded);
        peer.send("net.run", run.clone());
    }
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!(ran["confirmed"], json!(steps), "{ran}");
        assert_eq!(ran["open"], json!([{"player": 3, "from": null}]), "the fourth seat is open: {ran}");
    }
    peers
}

/// A fourth peer, started before the three play on (so its start is not raced against
/// their steps), that joins them and plays to `until`: its answer to net.join, and the
/// peer, its net.run sent.
fn late_joiner(mut late: Peer, address: &str, condition: &Value, until: u64) -> (Value, Peer) {
    let seated = late.ask("net.join", json!({"address": address, "timeout_ms": 10_000}));
    let mut seeded = condition.clone();
    seeded["seed"] = json!(4);
    late.ask("net.condition", seeded);
    late.send("net.run", json!({"steps": 1, "until": until, "input": "recorded", "timeout_ms": 10_000}));
    (seated, late)
}

/// Every confirmed checksum a peer holds, as text.
fn sums_of(peer: &mut Peer) -> Vec<String> {
    let status = peer.ask("net.status", json!({"sums": true}));
    status["sums"].as_array().unwrap().iter().map(|sum| sum.as_str().unwrap().to_owned()).collect()
}

/// The game the peers played, alone: their confirmed inputs (`input.history`) played by
/// `frost run` to `steps`, the world's checksum then.
fn played_alone(peer: &mut Peer, steps: u64, name: &str) -> String {
    let recording = peer.ask("input.history", json!({}))["recording"].as_str().unwrap().to_owned();
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.toml"));
    std::fs::write(&file, recording).unwrap();
    let game = root().join("fixtures/duel/four.toml");
    let ran = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", &steps.to_string(), "--input"])
        .arg(&file)
        .arg(&game)
        .env("FROST_CACHE", root().join("target/frost-cache"))
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    said.lines()
        .find_map(|line| line.strip_prefix("world checksum: "))
        .unwrap_or_else(|| panic!("{said}"))
        .to_owned()
}

/// Three peers play Duel for four with its fourth seat open; at about step 300 a fourth
/// joins under 30 ms +-10 and 10% loss each way: it fetches the confirmed moment, catches
/// up on the inputs since, and is given a step; all four then hold one checksum at every
/// confirmed step, and it is the game of their inputs played alone (the fourth player's at
/// rest until its step). The join's own numbers are printed: the moment, the datagrams
/// sent again and asked for again, and the time from asking to playing.
#[test]
fn a_fourth_player_joins_a_game_under_way_and_all_four_hold_one_checksum() {
    let condition = json!({"latency_ms": 30, "jitter_ms": 10, "loss": 0.1});
    let mut peers = three_of_four(&condition, 300);
    let address = peers[0].ask("net.status", json!({}))["address"].as_str().unwrap().to_owned();
    let (until, run) = (900, json!({"steps": 600, "input": "recorded", "timeout_ms": 10_000}));
    let late = Peer::new("four.toml");
    for peer in &mut peers {
        peer.send("net.run", run.clone());
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    let (seated, late) = late_joiner(late, &address, &condition, until);
    assert_eq!(seated["player"], json!(3), "the open seat: {seated}");
    peers.push(late);
    let mut all = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!((ran["confirmed"].as_u64(), &ran["desync"]), (Some(until), &Value::Null), "{ran}");
        all.push(sums_of(peer));
    }
    let host = peers[0].ask("net.status", json!({}));
    let joiner = peers[3].ask("net.status", json!({}));
    let (join, served) = (&joiner["join"], &host["join"]);
    let (step, from) = (join["step"].as_u64().unwrap(), join["from"].as_u64().unwrap());
    println!(
        "joined at step {from} from the moment of step {step}: {} bytes in {} datagrams, {} sent again, {} asked for again, {} ms from asking to its step; host's link {}, joiner's {}",
        join["bytes"], join["chunks"], served["resent"], join["asked"], join["ms"], host["link"], joiner["link"]
    );
    assert!((290..=600).contains(&step) && from > step, "{join}");
    assert_eq!(host["open"], json!([{"player": 3, "from": from}]), "{host}");
    for sums in &all[1..3] {
        assert_eq!(*sums, all[0], "the three who began, one checksum at every confirmed step");
    }
    assert_eq!(all[3][..], all[0][step as usize..], "the joiner's, from the moment's step on");
    assert_eq!(all[0][until as usize - 1], played_alone(&mut peers[0], until, "late_join"));
}

/// A joiner that dies while it fetches the moment: the three never wait for it and keep
/// one checksum, the host gives it up after the session's timeout, and its seat is open
/// again, as a second joiner that takes it shows.
#[test]
fn a_joiner_that_dies_while_it_fetches_frees_its_seat_and_the_others_play_on() {
    // 30 ms each way: a window of steps takes a round trip, so 1,200 steps outlast the
    // host's 1 s of waiting for the joiner.
    let condition = json!({"latency_ms": 30, "jitter_ms": 0, "loss": 0.0});
    let mut peers = three_of_four(&condition, 300);
    let address = peers[0].ask("net.status", json!({}))["address"].as_str().unwrap().to_owned();
    let run = json!({"steps": 1200, "input": "recorded", "timeout_ms": 1000});
    let mut dying = Peer::new("four.toml");
    for peer in &mut peers {
        peer.send("net.run", run.clone());
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    let seated = dying.ask("net.join", json!({"address": address}));
    assert_eq!(seated["player"], json!(3));
    // Ended as a crash ends it, while the host sends it the moment.
    drop(dying);
    let mut all = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!((ran["confirmed"].as_u64(), &ran["desync"]), (Some(1500), &Value::Null), "{ran}");
        all.push(sums_of(peer));
    }
    assert!(all.iter().all(|sums| *sums == all[0]), "the three, one checksum at every confirmed step");
    let host = peers[0].ask("net.status", json!({}));
    assert_eq!(host["join"]["gave_up"], json!(true), "{host}");
    assert_eq!(host["open"], json!([{"player": 3, "from": null}]), "the seat is open again: {host}");
    // The seat taken by another.
    let run = json!({"steps": 600, "input": "recorded", "timeout_ms": 10_000});
    let late = Peer::new("four.toml");
    for peer in &mut peers {
        peer.send("net.run", run.clone());
    }
    let (seated, late) = late_joiner(late, &address, &condition, 2100);
    assert_eq!(seated["player"], json!(3));
    peers.push(late);
    let mut tails = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!(ran["confirmed"], json!(2100), "{ran}");
        let sums = sums_of(peer);
        tails.push(sums[sums.len() - 300..].to_vec());
    }
    assert!(tails.iter().all(|tail| *tail == tails[0]), "all four, one checksum at the last 300 steps");
}

/// A player dropped for silence comes back to its own seat with the token the host gave it
/// (`net.status`'s `token`): its seat is at rest meanwhile, as an open one, and is refused
/// to a stranger (`E0569`); back, it fetches the moment and catches up as a late joiner
/// does, and all four hold one checksum throughout, that of their inputs played alone.
#[test]
fn a_dropped_player_comes_back_to_its_own_seat_with_its_token_and_a_stranger_is_refused() {
    let condition = json!({"latency_ms": 30, "jitter_ms": 0, "loss": 0.0});
    let mut host = Peer::new("four.toml");
    let address = host.ask("net.host", json!({}))["address"].as_str().unwrap().to_owned();
    host.ask("net.condition", condition.clone());
    let mut peers = vec![host];
    for _ in 0..3 {
        let mut peer = Peer::new("four.toml");
        peer.send("net.join", json!({"address": address}));
        peers.push(peer);
    }
    let run = |steps: u64| json!({"steps": steps, "input": "recorded", "timeout_ms": WAIT_MS});
    peers[0].send("net.run", run(300));
    for peer in &mut peers[1..] {
        peer.answer().unwrap();
        peer.ask("net.condition", condition.clone());
        peer.send("net.run", run(300));
    }
    for peer in &mut peers {
        assert_eq!(peer.answer().unwrap()["confirmed"], json!(300));
    }
    let mine = peers[3].ask("net.status", json!({}));
    let (token, seat) = (mine["token"].as_u64().unwrap(), mine["player"].clone());
    assert_ne!(token, 0, "each seat has a token");
    // The last to join ended as a crash ends it; the three play on, its seat at rest.
    drop(peers.pop());
    for peer in &mut peers {
        peer.send("net.run", run(400));
    }
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!((ran["confirmed"].as_u64(), &ran["desync"]), (Some(700), &Value::Null), "{ran}");
    }
    let host = peers[0].ask("net.status", json!({}));
    assert_eq!(host["open"][0]["player"], seat, "its seat is at rest: {host}");
    // A stranger is refused the seat; its player takes it back. Both are up first, and
    // the host alone plays on until they have asked: it stalls at the window, the two
    // others answered for by their links while idle, so it is still playing when they
    // ask however slow the machine (the three played their 300 steps out before
    // the one coming back had started, and its join ran out of its 10 s).
    let mut stranger = Peer::new("four.toml");
    let mut back = Peer::new("four.toml");
    peers[0].send("net.run", run(300));
    assert_eq!(stranger.refused("net.join", json!({"address": address, "timeout_ms": 5000})), "E0569");
    let seated = back.ask("net.join", json!({"address": address, "token": token, "timeout_ms": WAIT_MS}));
    assert_eq!(seated["player"], seat, "{seated}");
    for peer in &mut peers[1..] {
        peer.send("net.run", run(300));
    }
    back.ask("net.condition", condition.clone());
    back.send("net.run", json!({"steps": 1, "until": 1000, "input": "recorded", "timeout_ms": WAIT_MS}));
    peers.push(back);
    let mut all = Vec::new();
    for peer in &mut peers {
        let ran = peer.answer().unwrap_or_else(|error| panic!("net.run: {error}"));
        assert_eq!((ran["confirmed"].as_u64(), &ran["desync"]), (Some(1000), &Value::Null), "{ran}");
        all.push(sums_of(peer));
    }
    let join = peers[3].ask("net.status", json!({}))["join"].clone();
    println!("came back: {join}");
    let step = join["step"].as_u64().unwrap();
    assert!((700..1000).contains(&step), "{join}");
    for sums in &all[1..3] {
        assert_eq!(*sums, all[0], "the three who stayed, one checksum at every confirmed step");
    }
    assert_eq!(all[3][..], all[0][step as usize..], "the one who came back, from its moment on");
    assert_eq!(all[0][999], played_alone(&mut peers[0], 1000, "rejoin"));
}
