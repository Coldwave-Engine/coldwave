//! `game.playtest` over the protocol: one report of a play on the recording.

mod common;

use std::path::Path;

use common::send;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

/// A sound of `samples` moments at 8,000 a second, every sample at its loudest.
fn loud_wav(samples: u32) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(8000u32.to_le_bytes());
    file.extend(8000u32.to_le_bytes());
    file.extend(b"\x01\0\x08\0data");
    file.extend(samples.to_le_bytes());
    file.extend(vec![255; samples as usize]);
    file
}

/// `jump` bound to Space and `wave` to nothing (the recording holds it from step 3); the
/// script fails at step 5 and plays two loud sounds at once at step 7 when `loud`; it
/// is `won` once jump has been held.
fn served(loud: bool, recording: &str) -> Server {
    let project = format!(
        "scene = 's.toml'\nscripts = ['play.luau']\nsounds = ['a.wav']\n[input]\nactions = ['jump', 'wave']\n{recording}[input.keys]\njump = ['Space']\n"
    );
    let script = format!(
        "function step(dt)\n  state.n = (state.n or 0) + 1\n  if state.n == 5 then error('boom') end\n  if {loud} and state.n == 7 then sound.play('a.wav') sound.play('a.wav') end\n  if input.get('jump') > 0 then state.won = true end\nend\n"
    );
    let files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".to_owned(), project.into_bytes()),
        ("s.toml".to_owned(), Vec::new()),
        ("play.luau".to_owned(), script.into_bytes()),
        ("a.wav".to_owned(), loud_wav(80)),
    ];
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Read)
}

fn call(server: &mut Server, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "game.playtest", "params": params});
    send(server, &request.to_string())
}

fn report(server: &mut Server, params: Value) -> Value {
    let reply = call(server, params);
    assert!(reply["error"].is_null(), "{reply}");
    reply["result"].clone()
}

fn items<'a>(report: &'a Value, kind: &str) -> Vec<&'a Value> {
    report["items"].as_array().unwrap().iter().filter(|item| item["kind"] == kind).collect()
}

const RECORDING: &str = "recording = [{ steps = 2 }, { steps = 10, wave = 1 }]\n";

#[test]
fn a_play_reports_its_failed_step_its_loud_sound_and_the_action_no_input_reaches() {
    let mut server = served(true, RECORDING);
    let report = report(&mut server, json!({}));
    assert_eq!((report["step"].clone(), report["played"].clone()), (json!(0), json!(12)), "{report}");
    assert_eq!(report["failed"], 1, "the failing step is counted and the play goes on");
    let failed = items(&report, "failed");
    assert_eq!(failed.len(), 1, "{report}");
    assert_eq!(
        (failed[0]["step"].clone(), failed[0]["file"].clone(), failed[0]["line"].clone()),
        (json!(5), json!("play.luau"), json!(3))
    );
    assert!(failed[0]["message"].as_str().unwrap().contains("boom"), "{report}");
    assert_eq!(
        failed[0]["next"],
        json!({"tool": "game_seek", "args": {"step": 4}, "why": failed[0]["next"]["why"]})
    );
    let sound = items(&report, "sound");
    assert_eq!((sound[0]["what"].clone(), sound[0]["step"].clone()), (json!("over"), json!(7)), "{report}");
    assert!(sound[0]["said"].as_str().unwrap().starts_with("W0438"), "{report}");
    let action = items(&report, "action");
    assert_eq!(action.len(), 1, "jump is bound: {report}");
    assert_eq!(
        (action[0]["action"].clone(), action[0]["recorded"].clone(), action[0]["step"].clone()),
        (json!("wave"), json!(true), json!(3))
    );
    assert!(
        action[0]["next"]["tool"].is_null()
            && action[0]["next"]["why"].as_str().unwrap().contains("[input.keys]")
    );
    // The game served is where it was.
    assert_eq!(report["step"], 0);
}

#[test]
fn a_game_with_sounds_that_makes_none_is_silent_and_a_quiet_good_one_reports_no_sound() {
    let mut server = served(false, RECORDING);
    let report = report(&mut server, json!({"steps": 4}));
    assert_eq!((report["played"].clone(), report["failed"].clone()), (json!(4), json!(0)), "{report}");
    let sound = items(&report, "sound");
    assert_eq!((sound[0]["what"].clone(), sound[0]["step"].clone()), (json!("silent"), json!(4)), "{report}");
    assert_eq!(items(&report, "failed"), Vec::<&Value>::new());
}

#[test]
fn a_goal_the_recording_misses_is_searched_for_and_one_no_try_reaches_is_reported() {
    let mut server = served(false, RECORDING);
    let goals = json!([{"state": "won", "value": true}, {"state": "n", "op": ">", "value": 1000}]);
    let report = report(&mut server, json!({"steps": 4, "goals": goals, "budget": 3}));
    let found = report["goals"].as_array().unwrap();
    assert_eq!(
        (found[0]["reached"].clone(), found[0]["by"].clone()),
        (json!(true), json!("search")),
        "{report}"
    );
    assert_eq!(found[0]["inputs"], json!([{"steps": 3, "jump": 1}]));
    assert_eq!(found[1]["reached"], false);
    let unreached = items(&report, "goal");
    assert_eq!(unreached.len(), 1, "{report}");
    assert_eq!(
        (unreached[0]["tried"].clone(), unreached[0]["at_end"].clone()),
        (json!(3), json!(4.0)),
        "{report}"
    );
    assert_eq!(unreached[0]["next"]["tool"], "game_try");
    // Reached on the recording itself, the goal says so and searches nothing.
    let held = report_of(
        &mut served(false, "recording = [{ steps = 3, jump = 1 }]\n"),
        json!([{"state": "won", "value": true}]),
    );
    assert_eq!((held[0]["by"].clone(), held[0]["step"].clone()), (json!("recording"), json!(1)));
}

fn report_of(server: &mut Server, goals: Value) -> Vec<Value> {
    report(server, json!({"goals": goals}))["goals"].as_array().unwrap().clone()
}

#[test]
fn a_goal_naming_what_the_game_has_not_and_a_budget_out_of_range_are_refused() {
    let mut server = served(false, RECORDING);
    let refused = call(&mut server, json!({"goals": [{"scene": "nowhere"}]}));
    assert_eq!(refused["error"]["data"]["code"], "E0423", "{refused}");
    let refused = call(&mut server, json!({"budget": 0}));
    assert_eq!(refused["error"]["data"]["code"], "E0413", "{refused}");
}
