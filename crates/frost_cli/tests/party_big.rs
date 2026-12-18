//! The proof of the party: 300 scripted agents on one game in one `frost serve`. Each makes a
//! copy of Ballast, claims its own thing, changes a field of its own mark or adds a thing by
//! name, and lands through the queue; 30 change a field another changed (refused), 3 make a
//! change their test does not hold (held). The game at the end loads, `frost test` passes, and
//! it is byte for byte the game the same 267 changes make landed one by one in the same order.
//!
//! Heavy: run by hand, in a release build, with `FROST_PARTY=1 cargo test --release -p frost_cli
//! --test party_big -- --ignored --nocapture`. It prints the time to land all, the longest
//! wait in the queue, the test runs, disk, the server's memory, and what 256 kept copies hold,
//! each with the load.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::time::Instant;

use serde_json::{json, Value};

const AGENTS: usize = 300;
/// The most copies a session keeps (`copies/keep.rs`).
const KEPT: usize = 256;

fn frost(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_frost")).args(args).output().unwrap()
}

fn load() -> String {
    let said =
        Command::new("uptime").output().map(|ran| String::from_utf8_lossy(&ran.stdout).trim().to_owned());
    said.unwrap_or_default().rsplit("averages:").next().unwrap_or_default().trim().to_owned()
}

fn mark(i: usize, x: i32, color: &str) -> String {
    format!(
        "[mark_{i}]\nTransform = {{ x = {x}, y = {} }}\nRect = {{ w = 4, h = 4, color = {color} }}\n",
        i * 8
    )
}

/// Ballast with `AGENTS` still things in room1.toml, off the frame, its run and shots
/// written again: in `root/name`.
fn base(root: &Path) -> PathBuf {
    let folder = root.join("base");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ballast");
    assert!(Command::new("cp")
        .args(["-R", from.to_str().unwrap(), folder.to_str().unwrap()])
        .status()
        .unwrap()
        .success());
    let room = folder.join("room1.toml");
    let mut text = fs::read_to_string(&room).unwrap();
    for i in 0..AGENTS {
        text.push('\n');
        text.push_str(&mark(i, -2000, "0x203040"));
    }
    fs::write(&room, text).unwrap();
    let game = folder.join("game.toml");
    let path = game.to_str().unwrap();
    frost(&["test", "--write", path]);
    assert!(frost(&["check", "--shots", "--write-shots", path]).status.success());
    let tested = frost(&["test", path]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    let _ = fs::remove_dir_all(folder.join(".frost"));
    folder
}

struct Served {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Served {
    fn start(game: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (input, output) = (child.stdin.take(), BufReader::new(child.stdout.take().unwrap()));
        Self { child, input, output, id: 0 }
    }

    fn ask(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        let request = json!({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params});
        writeln!(self.input.as_mut().unwrap(), "{request}").unwrap();
        let mut reply = String::new();
        self.output.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap_or_else(|_| panic!("{method}: no reply: {reply:?}"))
    }

    fn call(&mut self, method: &str, params: Value) -> Value {
        let reply = self.ask(method, params);
        assert!(reply.get("error").is_none(), "{method} failed: {reply}");
        reply["result"].clone()
    }

    /// The server's resident memory, in KB.
    fn rss(&self) -> u64 {
        let ran =
            Command::new("ps").args(["-o", "rss=", "-p", &self.child.id().to_string()]).output().unwrap();
        String::from_utf8_lossy(&ran.stdout).trim().parse().unwrap_or(0)
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// What agent `i` does: its copy's name, its thing, the change to room1.toml (from, to;
/// an empty from adds at the end) and what it says.
fn agent(i: usize) -> (String, String, String, String, Vec<String>) {
    let name = format!("a{i}");
    match i {
        // A field of its own mark.
        0..120 => {
            let thing = format!("mark_{i}");
            let to = mark(i, -2000, &format!("0x{:06x}", 0x40_0000 + i));
            (name, thing.clone(), mark(i, -2000, "0x203040"), to, vec![format!("{thing}.Rect.color")])
        }
        // A thing of its own, by name.
        120..267 => {
            let thing = format!("added_{i}");
            let to =
                format!("\n[{thing}]\nTransform = {{ x = -3000, y = {i} }}\nRect = {{ w = 2, h = 2 }}\n");
            (name, thing.clone(), String::new(), to, vec![thing])
        }
        // Moves its mark too, which it does not say: held.
        267..270 => {
            let thing = format!("mark_{i}");
            let to = mark(i, -2100, "0x010101");
            (name, thing.clone(), mark(i, -2000, "0x203040"), to, vec![format!("{thing}.Rect.color")])
        }
        // The same field another agent changed, two ways: refused.
        _ => {
            let k = i - 270;
            let thing = format!("mark_{k}");
            let to = mark(k, -2000, "0x7f7f7f");
            (name, thing.clone(), mark(k, -2000, "0x203040"), to, vec![format!("{thing}.Rect.color")])
        }
    }
}

/// Makes the agent's change in its copy's folder.
fn change(folder: &Path, from: &str, to: &str) {
    let room = folder.join("room1.toml");
    let text = fs::read_to_string(&room).unwrap();
    let text = match from.is_empty() {
        true => format!("{text}{to}"),
        false => {
            assert!(text.contains(from), "{from}");
            text.replacen(from, to, 1)
        }
    };
    fs::write(&room, text).unwrap();
}

/// Every file under `folder` but what starts with a dot, with its bytes.
fn all_bytes(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(&at).unwrap().flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            match entry.file_type().unwrap().is_dir() {
                true => folders.push(entry.path()),
                false => found.push((
                    entry.path().strip_prefix(folder).unwrap().to_owned(),
                    fs::read(entry.path()).unwrap(),
                )),
            }
        }
    }
    found.sort();
    found
}

fn used_kb(at: &Path) -> u64 {
    let ran = Command::new("df").args(["-k", at.to_str().unwrap()]).output().unwrap();
    let text = String::from_utf8_lossy(&ran.stdout).into_owned();
    text.lines()
        .last()
        .and_then(|line| line.split_whitespace().nth(2))
        .and_then(|used| used.parse().ok())
        .unwrap_or(0)
}

#[test]
#[ignore = "300 agents on Ballast: minutes; run by hand with FROST_PARTY=1, in a release build"]
fn three_hundred_agents_build_one_game_and_it_is_the_game_their_changes_make_one_by_one() {
    if std::env::var("FROST_PARTY").is_err() {
        println!("skipped: set FROST_PARTY=1 to run the party of 300");
        return;
    }
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("party_big");
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    println!("load at the start: {}", load());
    let base = base(&root);
    let (queued_game, one_by_one) = (root.join("queued"), root.join("one_by_one"));
    for to in [&queued_game, &one_by_one] {
        assert!(Command::new("cp")
            .args(["-R", base.to_str().unwrap(), to.to_str().unwrap()])
            .status()
            .unwrap()
            .success());
    }
    // Who goes first: fields, then those held, then those that clash, then adds; the first
    // 256 in one wave (a session keeps 256 copies), the rest in a second.
    let order: Vec<usize> = (0..120).chain(267..300).chain(120..267).collect();
    let mut served = Served::start(&queued_game.join("game.toml"));
    let (mut landed, mut held, mut refused) = (Vec::new(), Vec::new(), Vec::new());
    let (mut runs, mut longest, mut flushing) = (0, 0.0f64, 0.0f64);
    let started = Instant::now();
    let disk_before = used_kb(&root);
    let (mut rss_16, mut rss_256, mut rss_most) = (0, 0, 0);
    let mut timings_256 = String::new();
    for wave in order.chunks(KEPT) {
        let wave_started = Instant::now();
        for (at, &i) in wave.iter().enumerate() {
            let (name, thing, from, to, _) = agent(i);
            let folder =
                PathBuf::from(served.call("copy.make", json!({"name": name}))["folder"].as_str().unwrap());
            served.call("copy.claim", json!({"copy": name, "things": [thing]}));
            change(&folder, &from, &to);
            if at + 1 == 16 && wave.len() == KEPT {
                rss_16 = served.rss();
            }
        }
        if wave.len() == KEPT {
            rss_256 = served.rss();
            // What a party of 256 costs to watch.
            let time = |served: &mut Served, method: &str, params: Value| {
                let asked = Instant::now();
                served.call(method, params);
                asked.elapsed().as_secs_f64() * 1000.0
            };
            let summary = time(&mut served, "copy.list", json!({"summary": true}));
            let whole = time(&mut served, "copy.list", json!({"limit": KEPT}));
            let again = time(&mut served, "copy.list", json!({"limit": KEPT}));
            let events = time(&mut served, "copy.events", json!({}));
            timings_256 = format!(
                "at 256 kept: copy.list summary {summary:.1} ms, whole {whole:.0} ms then {again:.0} ms, copy.events {events:.0} ms"
            );
        }
        for &i in wave {
            let (name, _, _, _, says) = agent(i);
            served.call("copy.queue", json!({"copy": name, "says": says}));
        }
        let flushed_at = Instant::now();
        let flushed = served.call("copy.flush", json!({}));
        flushing += flushed_at.elapsed().as_secs_f64();
        longest = longest.max(wave_started.elapsed().as_secs_f64());
        runs += flushed["runs"].as_u64().unwrap();
        rss_most = rss_most.max(served.rss());
        let names = |key: &str| -> Vec<String> {
            flushed[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|one| one["copy"].as_str().unwrap().to_owned())
                .collect()
        };
        landed.extend(names("landed"));
        held.extend(names("held"));
        refused.extend(names("refused"));
        for &i in wave {
            served.call("copy.drop", json!({"copy": agent(i).0}));
        }
    }
    let to_land = started.elapsed().as_secs_f64();
    let disk = used_kb(&root).saturating_sub(disk_before);
    drop(served);
    let mut held_sorted = held.clone();
    held_sorted.sort();
    assert_eq!(held_sorted, ["a267", "a268", "a269"], "the three that move their mark unsaid");
    assert_eq!(refused.len(), 30, "the thirty that clash: {refused:?}");
    assert_eq!(landed.len(), 267);
    let tested = frost(&["test", queued_game.join("game.toml").to_str().unwrap()]);
    assert!(tested.status.success(), "{}", String::from_utf8_lossy(&tested.stdout));
    println!("load after the queued party: {}", load());
    // The same changes landed one by one, in the order they landed.
    let one_started = Instant::now();
    let mut served = Served::start(&one_by_one.join("game.toml"));
    for name in &landed {
        let i: usize = name[1..].parse().unwrap();
        let (name, _, from, to, says) = agent(i);
        let folder =
            PathBuf::from(served.call("copy.make", json!({"name": name}))["folder"].as_str().unwrap());
        change(&folder, &from, &to);
        let answer = served.call("copy.land", json!({"copy": name, "says": says}));
        assert_eq!(answer["landed"], true, "{name}: {answer}");
        served.call("copy.drop", json!({"copy": name}));
    }
    drop(served);
    let one_by_one_s = one_started.elapsed().as_secs_f64();
    assert!(
        all_bytes(&queued_game) == all_bytes(&one_by_one),
        "the queued game is the one-by-one game, byte for byte"
    );
    println!(
        "300 agents: {} landed, {} held, {} refused; to make, claim, change and land all: {to_land:.1} s ({flushing:.1} s of it landing, {runs} test runs); the longest wait from a copy made to its landing: {longest:.1} s; one by one, the same {} landings: {one_by_one_s:.1} s",
        landed.len(),
        held.len(),
        refused.len(),
        landed.len()
    );
    println!("disk (df, a shared disk): {disk} KB for {AGENTS} copies made and dropped in two waves");
    println!(
        "server memory: {rss_16} KB at 16 copies made, {rss_256} KB at 256 kept ({} KB a kept copy past 16), at most {rss_most} KB",
        (rss_256.saturating_sub(rss_16)) / 240
    );
    println!("{timings_256}");
    println!("load at the end: {}", load());
}
