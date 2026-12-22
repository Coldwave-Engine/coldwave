//! A session's own tape: a game played with live input, kept every so often, put back
//! to any of those moments and stepped again with the input it had.
//!
//! This is what an editor's scrub bar does. The recording in the project file is not
//! in it: the input here is set by a client, step by step, and is what `input.history`
//! would give back. After a restore, stepping with the same input must reach the same
//! world after every step as the session reached the first time.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every `game.toml` one folder under `folder`.
fn games(folder: &str) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(root().join(folder))
        .unwrap()
        .map(|entry| entry.unwrap().path().join("game.toml"))
        .filter(|game| game.is_file())
        .collect();
    found.sort();
    found
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

fn ok(server: &mut Server, method: &str, params: Value) -> Value {
    let reply = call(server, method, params);
    assert!(reply.get("error").is_none(), "{method}: {reply}");
    reply["result"].clone()
}

/// One step: the world's checksum after it, or what the step said when it failed.
fn step(server: &mut Server) -> String {
    let reply = call(server, "game.step", json!({}));
    match reply["result"]["checksum"].as_str() {
        Some(checksum) => checksum.to_owned(),
        None => reply["error"]["message"].to_string(),
    }
}

/// The input a client sets before each step: for each step, the `input.set`s made
/// then. Made up from a seed, over the game's own actions and players, so that keys go
/// down, stay down for a while and come up, as a hand does it.
fn made_up(server: &mut Server, steps: usize, seed: u64) -> Vec<Vec<Value>> {
    let info = ok(server, "game.info", json!({}));
    let actions: Vec<String> = info["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|action| action.as_str().unwrap().to_owned())
        .collect();
    let players = info["players"].as_u64().unwrap().max(1);
    let mut state = seed;
    let mut next = |below: u64| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % below
    };
    (0..steps)
        .map(|_| {
            if actions.is_empty() || next(6) != 0 {
                return Vec::new();
            }
            let action = &actions[next(actions.len() as u64) as usize];
            let value = [1.0, 0.0, 1.0, -1.0][next(4) as usize];
            vec![json!({"player": next(players), "action": action, "value": value})]
        })
        .collect()
}

/// Plays `tape` from where the game stands, from the step numbered `from` in it: the
/// checksum after each step. A set the game refuses (a button at -1) is no input.
fn play(
    server: &mut Server,
    tape: &[Vec<Value>],
    from: usize,
    mut each: impl FnMut(&mut Server, usize),
) -> Vec<String> {
    (from..tape.len())
        .map(|at| {
            each(server, at);
            for set in &tape[at] {
                call(server, "input.set", set.clone());
            }
            step(server)
        })
        .collect()
}

/// Plays a game with made-up live input, keeping it every `every` steps, then puts
/// each of those moments back and plays the rest of the tape again. `None` when every
/// step came to the world it came to the first time; or the first moment put back
/// from which one did not, and how many steps on.
fn scrubbed(game: &Path, steps: usize, every: usize) -> Option<(usize, usize)> {
    let session = common::load_game(game)?;
    let mut server = Server::new(session, Dialect::Protocol, Trust::Trusted);
    let tape = made_up(&mut server, steps, 0x5eed);
    let mut kept = Vec::new();
    let first = play(&mut server, &tape, 0, |server, at| {
        if at % every == 0 {
            kept.push((at, ok(server, "game.snapshot", json!({}))));
        }
    });
    // Newest first, then the oldest again: back and forth, as a scrub goes.
    let order = kept.iter().rev().chain(kept.first());
    for (at, taken) in order {
        let back = ok(&mut server, "game.restore", json!({"id": taken["id"]}));
        assert_eq!(back["checksum"], taken["checksum"], "{}: put back to step {at}", game.display());
        let again = play(&mut server, &tape, *at, |_, _| ());
        if let Some(parted) = first[*at..].iter().zip(&again).position(|(one, other)| one != other) {
            return Some((*at, parted));
        }
    }
    None
}

#[test]
fn every_game_put_back_and_stepped_with_its_tape_s_input_reaches_the_same_worlds() {
    let fixtures = games("fixtures");
    assert!(fixtures.len() >= 20, "{} fixtures found", fixtures.len());
    let stress = games("stress");
    // A stress case in a test build is slow: fewer steps, the same back and forth.
    let all = fixtures.iter().map(|game| (game, 600, 60)).chain(stress.iter().map(|game| (game, 60, 20)));
    for (game, steps, every) in all {
        if let Some((at, parted)) = scrubbed(game, steps, every) {
            panic!(
                "{}: put back to step {at} and stepped with the same input, the world first differs {parted} steps on",
                game.display()
            );
        }
    }
}

/// The proof above can fail. A game that keeps part of what it is where a snapshot does
/// not reach (a `local` outside a script's functions) is put back with that part as it
/// was left, and goes another way: on the very first step after the oldest moment. The
/// same game with that value in `state` passes.
#[test]
fn a_game_that_keeps_its_way_in_a_script_s_own_local_is_caught_by_the_tape() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_tape_local");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let game = folder.join("game.toml");
    std::fs::write(&game, "scene = \"s.toml\"\nscripts = [\"go.luau\"]\n").unwrap();
    std::fs::write(folder.join("s.toml"), "[dot]\nTransform = { x = 1, y = 0 }\n").unwrap();
    let moved = "  local dot = find(\"dot\")\n  set(dot, \"Transform\", \"x\", get(dot, \"Transform\", \"x\") + SPEED % 7)\nend\n";

    let local = format!(
        "local speed = 0\nfunction step(dt)\n  speed = speed + 1\n{}",
        moved.replace("SPEED", "speed")
    );
    std::fs::write(folder.join("go.luau"), local).unwrap();
    // Newest first: the newest moment is the end of the run and nothing is stepped from
    // it, so the first one caught is the one before, on its first step.
    assert_eq!(scrubbed(&game, 60, 20), Some((40, 0)), "a local the snapshot does not hold has to show");

    let kept = format!(
        "function step(dt)\n  state.speed = (state.speed or 0) + 1\n{}",
        moved.replace("SPEED", "state.speed")
    );
    std::fs::write(folder.join("go.luau"), kept).unwrap();
    assert_eq!(scrubbed(&game, 60, 20), None, "the same game with its speed in `state`");
}

/// A client's write and a reloaded script are not input: no tape holds them. A moment
/// kept right after one is a moment like any other, and the game put back to it goes
/// on as it did; put back to a moment before one and stepped across it, the game goes
/// on without the write, which is another game. An editor keeps the game after each.
#[test]
fn a_moment_kept_after_a_client_s_write_or_a_reload_is_put_back_whole_and_one_before_is_not() {
    for (name, script, entity) in [("physics", "main.luau", "cart"), ("ballast", "main.luau", "hero")] {
        let game = root().join("fixtures").join(name).join("game.toml");
        let mut server = Server::new(Session::load(&game).unwrap(), Dialect::Protocol, Trust::Trusted);
        let tape = made_up(&mut server, 400, 0xfeed);
        let keep = |server: &mut Server| ok(server, "game.snapshot", json!({}))["id"].clone();
        let put_back = |server: &mut Server, id: &Value| ok(server, "game.restore", json!({"id": id}));

        let mut seen = play(&mut server, &tape[..100], 0, |_, _| ());
        let before = keep(&mut server);
        let moved = json!({"entity": entity, "component": "Transform", "field": "x", "value": 77.5});
        ok(&mut server, "world.set", moved);
        let written = keep(&mut server);
        seen.extend(play(&mut server, &tape[..250], 100, |_, _| ()));
        // The script swapped for itself: its top level runs again, its `state` stays.
        let source = std::fs::read_to_string(game.with_file_name(script)).unwrap();
        ok(&mut server, "script.reload", json!({"name": script, "source": source}));
        let reloaded = keep(&mut server);
        seen.extend(play(&mut server, &tape, 250, |_, _| ()));

        put_back(&mut server, &reloaded);
        assert!(play(&mut server, &tape, 250, |_, _| ()) == seen[250..], "{name}: from after the reload");
        put_back(&mut server, &written);
        assert!(
            play(&mut server, &tape[..250], 100, |_, _| ()) == seen[100..250],
            "{name}: from after the write"
        );
        put_back(&mut server, &before);
        let without = play(&mut server, &tape[..250], 100, |_, _| ());
        assert!(without != seen[100..250], "{name}: from before the write, the write is not made again");
    }
}

/// A picture is drawn from the world and from what the painter, the animation and the
/// interface keep beside it. A game put back has to draw what it drew: at each of a
/// fixture's shots the game is kept twice, a while before the shot and at it, and after
/// the run is over each is put back (and the first stepped on to the shot's step) and
/// drawn again. `fixtures/relight`'s four recordings are all played: what their frames keep
/// for the next (`taa`'s picture, live light's grid) is what a picture read back starts
/// again (`Session::draw_to_read`). Skips itself on a machine with no graphics adapter.
#[test]
fn a_game_put_back_draws_the_picture_it_drew_the_first_time() {
    let test = "a_game_put_back_draws_the_picture_it_drew_the_first_time";
    let mut drawn = 0;
    for game in games("fixtures").iter().chain(&relit()) {
        let mut session = Session::load(game).unwrap();
        let Some(replay) = session.replay().cloned() else { continue };
        let shots: Vec<(String, u64, bool)> =
            session.shots().iter().map(|shot| (shot.name.clone(), shot.step, shot.overlay)).collect();
        // The moments to keep: a shot's own step, and up to 45 steps before it.
        let mut marks: Vec<u64> =
            shots.iter().flat_map(|(_, step, _)| [step.saturating_sub(45), *step]).collect();
        marks.sort_unstable();
        marks.dedup();
        let (mut kept, mut first) = (Vec::new(), Vec::new());
        for step in 0..=replay.steps {
            if step > 0 {
                session.step_recorded().unwrap();
            }
            if marks.contains(&step) {
                kept.push((step, session.snapshot().unwrap().0));
            }
            for (name, _, overlay) in shots.iter().filter(|(_, at, _)| *at == step) {
                match session.capture_with(u32::MAX, u32::MAX, *overlay) {
                    Ok(frame) => first.push((name.clone(), step, *overlay, frame.png)),
                    Err(error) if common::no_adapter(test, &json!(error.code())) => return,
                    Err(error) => panic!("{}: {error}", game.display()),
                }
            }
        }
        // From the end of the run, where everything beside the world is the future's.
        for (name, step, overlay, png) in first.iter().rev() {
            for from in [*step, step.saturating_sub(45)] {
                let id = kept.iter().find(|(at, _)| *at == from).unwrap().1;
                session.restore(id).unwrap();
                while session.steps() < *step {
                    session.step_recorded().unwrap();
                }
                let again = session.capture_with(u32::MAX, u32::MAX, *overlay).unwrap().png;
                assert!(
                    again == *png,
                    "{}: put back to step {from}, the shot `{name}` at step {step} is another picture",
                    game.display()
                );
                drawn += 1;
            }
        }
    }
    assert!(drawn >= 60, "{drawn} pictures were compared");
}

/// `fixtures/relight`'s recordings beside its `game.toml`: the yard at dusk (`taa`, `ssr`
/// and live light), the lamp without a bake (`taa` and `ssr` alone) and the thin wall (live
/// light alone).
fn relit() -> Vec<PathBuf> {
    ["dusk", "smear", "wall"].map(|name| root().join(format!("fixtures/relight/{name}.toml"))).to_vec()
}

/// A shot is the world's picture, not the frames' before it: a game drawn at every step on
/// the way, as a window draws it, and one drawn at its shots alone, as a test draws it,
/// draw the same picture at each shot, and a shot read twice is the same. Frames keep
/// `taa`'s picture and the place it stands aside for the next, and live light the light of
/// each: `fixtures/relight`'s four recordings have both, each alone and together.
#[test]
fn a_shot_is_the_same_picture_whether_or_not_the_steps_before_it_were_drawn() {
    let test = "a_shot_is_the_same_picture_whether_or_not_the_steps_before_it_were_drawn";
    for game in &std::iter::once(root().join("fixtures/relight/game.toml")).chain(relit()).collect::<Vec<_>>()
    {
        let shots = |every_step: bool| -> Option<Vec<Vec<u8>>> {
            let mut session = Session::load(game).unwrap();
            let replay = session.replay().cloned().unwrap();
            let at: Vec<u64> = session.shots().iter().map(|shot| shot.step).collect();
            assert!(!at.is_empty(), "{}: no shots", game.display());
            let mut pictures = Vec::new();
            for step in 1..=replay.steps {
                session.step_recorded().unwrap();
                if every_step {
                    match session.draw_as_played() {
                        Err(error) if common::no_adapter(test, &json!(error.code())) => return None,
                        drawn => drawn.unwrap(),
                    }
                }
                if at.contains(&step) {
                    let picture = match session.pixels() {
                        Err(error) if common::no_adapter(test, &json!(error.code())) => return None,
                        picture => picture.unwrap().2,
                    };
                    assert!(
                        session.pixels().unwrap().2 == picture,
                        "{}: step {step} read twice",
                        game.display()
                    );
                    pictures.push(picture);
                }
            }
            Some(pictures)
        };
        let (Some(played), Some(alone)) = (shots(true), shots(false)) else { return };
        for (at, (played, alone)) in played.iter().zip(&alone).enumerate() {
            assert!(
                played == alone,
                "{}: shot {at} drawn after every step before it is another picture than drawn alone",
                game.display()
            );
        }
    }
}
