//! `game.seek` going back by a keyframe: the game it comes to is the game a load and a
//! replay from step 0 comes to, in every way a client can ask about, and it loads
//! wherever a keyframe could be another game.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn games(folder: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(root().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("game.toml"))
        .filter(|game| game.is_file())
        .collect();
    found.sort();
    found
}

fn ok(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let reply = send(server, &request.to_string());
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// Whether the last seek loaded the game: a load forgets the session's snapshots, and
/// a keyframe does not. One snapshot is kept again for the next question.
fn loaded(session: &mut Session) -> bool {
    let loaded = session.snapshots().0 == 0;
    session.forget(None).unwrap();
    session.snapshot().unwrap();
    loaded
}

/// A copy of a fixture's folder in a place of the test's own.
fn copy(fixture: &str, test: &str) -> PathBuf {
    fn all(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            match entry.path().is_dir() {
                true => all(&entry.path(), &to.join(entry.file_name())),
                false => drop(fs::copy(entry.path(), to.join(entry.file_name())).unwrap()),
            }
        }
    }
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    all(&root().join("fixtures").join(fixture), &folder);
    folder.join("game.toml")
}

/// Seeks one session of `game` to `end` and then to each of `targets`, and holds it at
/// each to what a load and a replay from step 0 comes to there: one game that only ever
/// goes forward, which neither loads again nor is put back. The same checksum, input so
/// far, sound asked and warnings. Says how many of the seeks went back by a keyframe.
fn sweep(game: &Path, end: u64, targets: &[u64]) -> usize {
    let mut session = Session::load(game).unwrap();
    session.seek(end).unwrap();
    loaded(&mut session);
    let mut fresh = Session::load(game).unwrap();
    let mut sorted = targets.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let loads: Vec<_> = sorted
        .iter()
        .map(|step| {
            fresh.seek(*step).unwrap();
            let heard = (fresh.sound_requests().to_vec(), fresh.sounds_made());
            (*step, fresh.checksum(), fresh.recording(), heard, fresh.warnings())
        })
        .collect();
    let mut used = 0;
    for &step in targets {
        let behind = step < session.steps();
        session.seek(step).unwrap();
        let (_, checksum, recording, heard, warnings) = loads.iter().find(|load| load.0 == step).unwrap();
        assert_eq!(session.checksum(), *checksum, "{}: at step {step}", game.display());
        assert_eq!(session.recording(), *recording, "{}: the input so far", game.display());
        let now = (session.sound_requests().to_vec(), session.sounds_made());
        assert!(now == *heard, "{}: what was asked to be heard to step {step}", game.display());
        let by_keyframe = !loaded(&mut session);
        assert!(by_keyframe || behind, "{}: a seek forward loads nothing", game.display());
        used += usize::from(by_keyframe && behind);
        assert_eq!(session.warnings(), *warnings, "{}", game.display());
    }
    assert!(session.keyframes().0 >= 1, "{}", game.display());
    used
}

/// The steps of a game's recording, to at most `most`; one with none is played 700, at rest.
fn length(game: &Path, most: u64) -> u64 {
    Session::load(game).unwrap().replay().map_or(700, |replay| replay.steps).min(most)
}

#[test]
fn a_seek_back_by_a_keyframe_comes_to_the_world_a_load_comes_to_in_every_game() {
    // In every fixture, a seek back through each keyframe of its first 700 steps (0, 300
    // and 600), one onto a keyframe, and one back to the start.
    let fixtures = games("fixtures");
    let mut used = 0;
    for game in &fixtures {
        let end = length(game, 700);
        let targets: Vec<u64> = [601, 301, 600, 1, 0].into_iter().filter(|step| *step <= end).collect();
        used += sweep(game, end, &targets);
    }
    assert!(used >= fixtures.len() * 2, "{used} seeks went back by a keyframe");
}

/// The same over the whole of each fixture's and stress game's recording: a seek back
/// through every keyframe, onto it and just before it. Long in a debug build, so it is
/// run on purpose, in release: `cargo test --release -p frost_remote --test keyframes --
/// --ignored` (AGENTS.md says so).
#[test]
#[ignore = "long: cargo test --release -p frost_remote --test keyframes -- --ignored"]
fn a_seek_back_by_every_keyframe_of_every_whole_recording_comes_to_the_world_a_load_comes_to() {
    let mut used = 0;
    for game in games("fixtures").iter().chain(&games("stress")) {
        let end = length(game, 36_000);
        let mut targets: Vec<u64> =
            (0..=end).step_by(300).flat_map(|at| [at + 1, at, at.saturating_sub(1)]).collect();
        targets.retain(|step| *step <= end);
        targets.reverse();
        targets.extend([end / 2, end, 0]);
        used += sweep(game, end, &targets);
    }
    assert!(used > 100, "{used} seeks went back by a keyframe");
}

#[test]
fn a_seek_back_by_a_keyframe_draws_and_tells_what_a_load_does() {
    for name in ["ballast", "menu", "platformer", "arena"] {
        let game = root().join("fixtures").join(name).join("game.toml");
        let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
        let mut fresh = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
        ok(&mut server, "game.seek", json!({"step": 1500}));
        let kept = ok(&mut server, "game.snapshot", json!({}));
        for step in [700, 1250, 90] {
            ok(&mut server, "game.seek", json!({"step": step}));
            ok(&mut fresh, "game.seek", json!({"step": step}));
            for (command, params) in [
                ("game.info", json!({})),
                ("world.entities", json!({})),
                ("script.state", json!({})),
                ("audio.requests", json!({})),
                ("events.read", json!({})),
                ("input.history", json!({})),
            ] {
                let (mut one, mut other) =
                    (ok(&mut server, command, params.clone()), ok(&mut fresh, command, params));
                // The server that loaded has no snapshot; this one kept its own. What each
                // load cooked, and how long it took, is each session's own.
                for answer in [&mut one, &mut other] {
                    answer.as_object_mut().unwrap().remove("snapshots");
                    answer.as_object_mut().unwrap().remove("cooked");
                }
                assert_eq!(one, other, "{name}: {command} at step {step}");
            }
            // Printed lines: those of the steps to here, as a load has them.
            let lines = |server: &mut Server| ok(server, "log.since", json!({}))["lines"].clone();
            assert_eq!(lines(&mut server), lines(&mut fresh), "{name}: log.since at step {step}");
            // The events log starts at the keyframe, and says so.
            let events = ok(&mut server, "events.since", json!({}));
            // (700 goes back to the keyframe at 600, 1250 forward from there, 90 back to 0.)
            let from = if step == 90 { 0 } else { 600 };
            assert_eq!(events["from"], json!(from), "{name}: events.since at step {step}");
            let picture = |server: &mut Server| {
                let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.capture", "params": {}});
                send(server, &request.to_string())
            };
            let (one, other) = (picture(&mut server), picture(&mut fresh));
            if one["error"]["data"]["code"] == "E0201" {
                println!("SKIPPED the pictures: this machine has no graphics adapter (E0201)");
            } else {
                assert!(one == other, "{name}: the picture at step {step}");
            }
        }
        // The snapshot taken before the seeks is still there to go back to.
        ok(&mut server, "game.restore", json!({"id": kept["id"]}));
    }
}

const WALK: &str = "local way = 1
function step(dt)
    local dot = find(\"dot\")
    local x = get(dot, \"Transform\", \"x\") + way
    if x > 300 or x < 0 then way = -way end
    set(dot, \"Transform\", \"x\", x)
    if x % 50 == 0 then print(\"at\", x) end
end
";

/// A game of the test's own: a dot that walks to and fro, with its way in a `local` or
/// in `state`.
fn walker(test: &str, in_state: bool) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let script = match in_state {
        true => WALK
            .replace("local way = 1\n", "")
            .replace("way", "state.way")
            .replace("function step(dt)\n", "function step(dt)\n    state.way = state.way or 1\n"),
        false => WALK.to_owned(),
    };
    fs::write(folder.join("go.luau"), script).unwrap();
    fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    fs::write(folder.join("game.toml"), "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n").unwrap();
    folder.join("game.toml")
}

#[test]
fn a_game_that_keeps_its_way_in_a_local_is_found_on_the_first_seek_back_and_loaded_from_then_on() {
    let game = walker("frost_keyframes_local", false);
    let mut session = Session::load(&game).unwrap();
    let at = |step: u64| {
        let mut fresh = Session::load(&game).unwrap();
        fresh.seek(step).unwrap();
        fresh.checksum()
    };
    session.seek(1500).unwrap();
    assert!(session.keyframes().0 == 5 && session.warnings().is_empty());
    loaded(&mut session);
    // Put back to step 600 the dot would walk the way it walked at step 1500.
    session.seek(700).unwrap();
    assert_eq!(session.checksum(), at(700), "the seek is right all the same: it loaded");
    assert!(loaded(&mut session));
    let warnings = session.warnings();
    assert!(
        warnings.len() == 1
            && warnings[0].starts_with("W0445 game.seek put the game back to a moment it kept and the game then went another way than it did the first time, by step 900: a script keeps part of what the game is in a variable of its own (a `local` outside its functions)")
            && warnings[0].contains("`frost test --restore` says the step."),
        "{warnings:?}"
    );
    // No keyframe is kept again in this session, and every seek is a load.
    for step in [1400, 650, 1300, 0] {
        session.seek(step).unwrap();
        assert_eq!(session.checksum(), at(step), "step {step}");
        assert_eq!(session.keyframes().0, 0);
    }
    assert_eq!(session.warnings().len(), 1, "said once");

    // The same game with its way in `state` goes back by keyframes and prints the same.
    let game = walker("frost_keyframes_state", true);
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let mut fresh = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    let first = ok(&mut server, "game.seek", json!({"step": 1500}));
    // What is kept, as the seek says it: steps 0, 300, 600, 900 and 1200, each a snapshot.
    let kept = &first["keyframes"];
    assert_eq!(
        (&kept["every"], &kept["kept"], &kept["most_bytes"]),
        (&json!(300), &json!(5), &json!(64 << 20))
    );
    assert!(kept["bytes"].as_u64().unwrap() > 0, "{kept}");
    assert_eq!(kept["steps"], json!([0, 300, 600, 900, 1200]));
    // The first seek ran on from step 0, where the new game stood; it says so, and how long.
    assert_eq!(
        (&first["from"], &first["started"], &first["replayed"]),
        (&json!(0), &json!("here"), &json!(1500))
    );
    assert!(first["ms"].as_f64().unwrap() > 0.0);
    // Back: from the keyframe before, and only the steps after it.
    let back = ok(&mut server, "game.seek", json!({"step": 1000}));
    assert_eq!(
        (&back["from"], &back["started"], &back["replayed"]),
        (&json!(900), &json!("keyframe"), &json!(100))
    );
    // On: from where it stands.
    let on = ok(&mut server, "game.seek", json!({"step": 1100}));
    assert_eq!((&on["from"], &on["started"], &on["replayed"]), (&json!(1000), &json!("here"), &json!(100)));
    for step in [700, 1450, 20] {
        let (one, other) = (
            ok(&mut server, "game.seek", json!({"step": step})),
            ok(&mut fresh, "game.seek", json!({"step": step})),
        );
        assert_eq!((&one["step"], &one["checksum"]), (&other["step"], &other["checksum"]));
        let (one, other) = (ok(&mut server, "log.since", json!({})), ok(&mut fresh, "log.since", json!({})));
        assert!(!one["lines"].as_array().unwrap().is_empty() || step == 20, "{one}");
        assert_eq!(one, other, "the lines printed to step {step}, numbered as a load numbers them");
    }
    assert!(ok(&mut server, "game.info", json!({}))["warnings"].as_array().is_none_or(Vec::is_empty));
}

#[test]
fn a_seek_back_loads_the_game_wherever_a_keyframe_could_be_another_game() {
    let game = copy("platformer", "frost_keyframes_files");
    let script = game.with_file_name("main.luau");
    let mut session = Session::load(&game).unwrap();
    let at = |step: u64| {
        let mut fresh = Session::load(&game).unwrap();
        fresh.seek(step).unwrap();
        fresh.checksum()
    };
    session.seek(1500).unwrap();
    loaded(&mut session);
    session.seek(900).unwrap();
    assert!(!loaded(&mut session), "nothing changed: by a keyframe");
    let before = at(700);

    // The same text saved again is no change, whatever its time says.
    let text = fs::read_to_string(&script).unwrap();
    fs::write(&script, &text).unwrap();
    session.seek(800).unwrap();
    assert!(!loaded(&mut session), "a file saved with what it had");

    // Another text is: the seek loads it, and is the game the new file makes.
    let higher =
        text.replace("local JUMP, RISE, FALL, MAX_FALL = 262", "local JUMP, RISE, FALL, MAX_FALL = 300");
    assert_ne!(higher, text);
    fs::write(&script, higher).unwrap();
    session.seek(700).unwrap();
    assert!(loaded(&mut session), "a changed script is loaded");
    assert_eq!(session.checksum(), at(700));
    assert_ne!(session.checksum(), before, "and it is another game");
    // From the new load keyframes are kept again.
    session.seek(1500).unwrap();
    loaded(&mut session);
    session.seek(1000).unwrap();
    assert!(!loaded(&mut session));

    // A picture by its size and time.
    let picture = fs::read_dir(game.parent().unwrap().join("art"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|kind| kind == "png"))
        .unwrap();
    let mut bytes = fs::read(&picture).unwrap();
    bytes.push(0);
    fs::write(&picture, bytes).unwrap();
    session.seek(900).unwrap();
    assert!(loaded(&mut session), "a changed picture is loaded");

    // What changes what the recording comes to drops the keyframes at once.
    let mut dropped = |change: &dyn Fn(&mut Session), what: &str| {
        session.seek(1500).unwrap();
        loaded(&mut session);
        session.seek(1000).unwrap();
        assert!(!loaded(&mut session), "{what}: by a keyframe before it");
        change(&mut session);
        assert_eq!(session.keyframes().0, 0, "{what}");
        session.seek(900).unwrap();
        assert!(loaded(&mut session), "{what}: loaded after it");
        assert_eq!(session.checksum(), at(900), "{what}");
    };
    let text = fs::read_to_string(&script).unwrap();
    dropped(&|session| session.reload("main.luau", &text).unwrap(), "script.reload");
    let recording = Session::load(&game).unwrap().recording();
    dropped(&|session| session.play_recording(Path::new("r.toml"), &recording).unwrap(), "another recording");

    // A change a client made to the world is not one of those: the keyframes are of
    // the recording, and the seek goes back to it.
    session.seek(1500).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let kept = ok(&mut server, "game.snapshot", json!({}));
    ok(
        &mut server,
        "world.set",
        json!({"entity": "hero", "component": "Transform", "field": "x", "value": 5.0}),
    );
    let back = ok(&mut server, "game.seek", json!({"step": 1500}));
    assert_eq!(back["checksum"], kept["checksum"]);
    assert_eq!(ok(&mut server, "game.forget", json!({}))["kept"], 0);
    // Put back to the recording, the game holds none of the client's edits.
    assert!(ok(&mut server, "input.history", json!({}))["edits"].as_array().unwrap().is_empty());
}

#[test]
fn the_steps_a_seek_plays_from_a_keyframe_are_replayed_and_those_that_prove_it_are_kept_nowhere() {
    let game = root().join("fixtures/ballast/game.toml");
    let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
    ok(&mut server, "game.seek", json!({"step": 1500}));
    ok(&mut server, "game.seek", json!({"step": 700}));
    // From the keyframe at 600 to 700: the engine's replay.
    let steps = ok(&mut server, "profile.steps", json!({"from": 601, "to": 700}));
    let listed = steps["steps"].as_array().unwrap();
    assert!(listed.len() == 100 && listed.iter().all(|step| step["replayed"] == true), "{steps}");
    // The first use of a keyframe is proven by playing it on to step 900, a stretch of
    // the game that is not the session's: its steps keep what the first seek's did,
    // whose sound is taken as each step ends.
    let record = ok(&mut server, "profile.steps", json!({"from": 800, "to": 800, "spans": true}));
    let spans = record["steps"][0]["spans"].as_array().unwrap();
    assert!(spans.iter().any(|span| span["name"] == "sound"), "{record}");
}
