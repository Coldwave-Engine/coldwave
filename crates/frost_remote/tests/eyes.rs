//! What one player hears (`sound.play`'s and `sound.loop`'s `player`) and from where: every
//! program asks for every player's sounds, and gives its output those of the player it shows,
//! a thing's sound placed against that player's camera. No checksum moves. And what the
//! frame commands answer when a client names a `player`.

mod common;

use std::path::Path;

use common::{no_adapter, send};
use frost_core::{PlayerId, SoundRequest};
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

const YARD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/eyes/game.toml");

/// Of each sound asked for: its step, its name and whose it is.
fn asked(session: &Session) -> Vec<(u64, &str, Option<PlayerId>)> {
    let requests = session.sound_requests().iter();
    requests
        .map(|(step, request)| match request {
            SoundRequest::Play { name, player, .. } => (*step, name.as_str(), *player),
            SoundRequest::Haptic(kind, player) => (*step, kind.name(), *player),
            other => panic!("{other:?}"),
        })
        .collect()
}

/// Whether any of step `step` of the tape is sound: 800 moments of two channels a step.
fn heard(tape: &[u8], step: u64) -> bool {
    let at = tape.len() % 3200 + (step as usize - 1) * 3200;
    tape[at..at + 3200].iter().any(|byte| *byte != 0)
}

#[test]
fn a_hit_clicks_for_the_one_who_fired_and_a_shot_is_heard_from_each_player_s_camera() {
    let run = |player| {
        let mut session = Session::load(Path::new(YARD)).unwrap();
        session.show_player(PlayerId(player)).unwrap();
        session.tape_sound();
        (0..120).for_each(|_| session.step_recorded().unwrap());
        session
    };
    let both = [run(0), run(1)];
    assert_eq!(both[0].checksum(), both[1].checksum());
    assert_eq!(asked(&both[0]), asked(&both[1]), "every program asks for every player's sounds");
    let hits = asked(&both[0]).into_iter().filter(|(_, name, _)| *name != "shot.wav");
    let hits: Vec<_> = hits.map(|(_, name, player)| (name, player)).collect();
    assert_eq!(hits, [("hit.wav", Some(PlayerId(0))), ("medium", Some(PlayerId(0)))].repeat(2));
    // Player 0's first shot, near their own camera and further from the other's.
    let first = both.each_ref().map(|session| {
        let shot = session.sound_requests().iter().find(|(step, _)| *step == 71);
        let Some((_, SoundRequest::Play { volume, player: None, .. })) = shot else {
            panic!("a shot is everyone's: {shot:?}");
        };
        *volume
    });
    assert!(first[0] > first[1] && first[1] > 0.0, "{first:?}");
}

/// A 2D game of two players: its script, and `mid.wav`, a tenth of a second.
fn game(script: &str) -> Session {
    let project = "scene='s.toml'\nscripts=['s.luau']\nsounds=['a.wav']\n[input]\nplayers=2\n";
    let files = vec![
        ("game.toml".into(), project.as_bytes().to_vec()),
        ("s.toml".into(), Vec::new()),
        ("s.luau".into(), script.as_bytes().to_vec()),
        ("a.wav".into(), include_bytes!("../../../fixtures/loops/mid.wav").to_vec()),
    ];
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

#[test]
fn what_another_player_hears_makes_no_sound() {
    for (whose, sounds) in
        [("{ player = 1 }", [false, true]), ("{ player = 0 }", [true, false]), ("{}", [true; 2])]
    {
        for (shown, sounds) in sounds.into_iter().enumerate() {
            let mut session = game(&format!("function step(dt) sound.play('a.wav', {whose}) end"));
            session.show_player(PlayerId(shown as u8)).unwrap();
            session.tape_sound();
            session.step().unwrap();
            assert_eq!(heard(&session.taped_sound().unwrap(), 1), sounds, "{whose} shown {shown}");
        }
    }
}

#[test]
fn a_loop_of_one_player_s_starts_and_stops_as_the_program_shows_them() {
    // Asked for as the game loads, before a program with peers knows who it plays, and set
    // at every step.
    let mut session = game(
        "function on_scene() state.h = sound.loop('a.wav', { player = 1 }) end\nfunction step(dt) state.h:set{ volume = 0.9 } end",
    );
    session.tape_sound();
    let step = |session: &mut Session| {
        session.step().unwrap();
        let tape = session.taped_sound().unwrap();
        heard(&tape, (tape.len() / 3200) as u64)
    };
    assert!(!step(&mut session) && !step(&mut session), "a set does not start it for player 0");
    session.show_player(PlayerId(1)).unwrap();
    assert!(step(&mut session));
    let (kept, sum) = (session.snapshot().unwrap().0, session.checksum());
    session.show_player(PlayerId(0)).unwrap();
    assert!(!step(&mut session) || !step(&mut session), "it stops where another player is shown");
    session.restore(kept).unwrap();
    assert_eq!(session.checksum(), sum);
    assert!(!step(&mut session) || !step(&mut session), "a restore starts nothing another player hears");
    session.show_player(PlayerId(1)).unwrap();
    assert!(step(&mut session));
}

#[test]
fn a_player_the_game_has_not_is_refused_by_every_call() {
    for (call, said) in [
        ("sound.play('a.wav', { player = 2 })", "there is no player 2. This game has 2"),
        ("sound.loop('a.wav', { player = 2 })", "there is no player 2. This game has 2"),
        ("haptic.play('light', { player = 2 })", "there is no player 2. This game has 2"),
        ("haptic.play('light', { players = 1 })", "`haptic.play` does not know the option `players`"),
        ("sound.play('a.wav', { player = 'me' })", "`sound.play` needs `player` to be the number"),
    ] {
        let error = game(&format!("function step(dt) {call} end")).step().unwrap_err().to_string();
        assert!(error.contains(said), "{call}: {error}");
    }
}

#[test]
fn the_frame_commands_answer_as_the_player_named_sees_it_and_the_game_stays_as_it_was() {
    let mut server = Server::new(Session::load(Path::new(YARD)).unwrap(), Dialect::Protocol, Trust::Read);
    let mut ask = |method: &str, params: Value| {
        send(&mut server, &json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string())
    };
    // The middle of the HUD in the corner, which each player has of their own.
    let hud = |ask: &mut dyn FnMut(&str, Value) -> Value, player: Value| {
        let mut asked = json!({"x": 60, "y": 21});
        asked.as_object_mut().unwrap().extend(player.as_object().unwrap().clone());
        let answer = ask("frame.at", asked);
        let hits = answer["result"]["hits"].as_array().unwrap_or_else(|| panic!("{answer}"));
        hits.iter().filter_map(|hit| hit["name"].as_str().map(str::to_owned)).collect::<Vec<_>>()
    };
    let (own, first, second) =
        (hud(&mut ask, json!({})), hud(&mut ask, json!({"player": 0})), hud(&mut ask, json!({"player": 1})));
    assert_eq!(own, first, "with no player named, the one the program shows");
    assert!(first.contains(&"hud-0".to_owned()) && !first.contains(&"hud-1".to_owned()), "{first:?}");
    assert!(second.contains(&"hud-1".to_owned()) && !second.contains(&"hud-0".to_owned()), "{second:?}");
    let all = |player: u8| json!({"x": 0, "y": 0, "w": 640, "h": 360, "ids": true, "player": player});
    assert_ne!(ask("frame.in", all(0))["result"]["ids"], ask("frame.in", all(1))["result"]["ids"]);
    let looked = |answer: Value| answer["result"]["view_projection"].clone();
    let eyes =
        [json!({}), json!({"player": 0}), json!({"player": 1})].map(|who| looked(ask("frame.view", who)));
    assert!(eyes[0] == eyes[1] && eyes[1] != eyes[2] && eyes[2].is_array(), "{eyes:?}");
    assert_eq!(hud(&mut ask, json!({})), first, "an answer for player 1 changes nothing after it");

    let refused = ask("frame.view", json!({"player": 2}));
    assert_eq!(refused["error"]["data"]["code"], "E0415", "{refused}");
    let behind = ask("frame.capture", json!({"player": 1, "behind": true}));
    assert!(behind["error"]["message"].as_str().unwrap().contains("\"player\""), "{behind}");
    let taken = [0, 1].map(|player| ask("frame.capture", json!({"player": player, "step": 80})));
    if no_adapter("the_frame_commands_answer_as_the_player", &taken[0]["error"]["data"]["code"]) {
        return;
    }
    let [one, other] = taken.each_ref().map(|answer| answer["result"]["png"].as_str().unwrap());
    assert_ne!(one, other);
    let yard = Path::new(YARD).with_file_name("shots");
    for (png, kept) in [(one, "player-0.png"), (other, "player-1.png")] {
        let kept = common::decode(&std::fs::read(yard.join(kept)).unwrap());
        assert!(common::decode(&common::unbase64(png)) == kept, "a step's picture is its player's shot");
    }
}
