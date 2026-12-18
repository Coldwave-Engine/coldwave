//! The arcade template, Vigil: a whole recorded game through a session, and a second
//! game that is lost and started again.

mod common;

use common::{fixtures, send};
use frost_core::SoundRequest;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::{json, Value};

fn vigil() -> Server {
    let session = Session::load(&fixtures().join("../arena/game.toml")).unwrap();
    assert_eq!((session.players(), session.seed(), session.frame_size()), (1, 7, (480, 270)));
    assert_eq!(session.warnings(), [] as [String; 0]);
    Server::new(session, Dialect::Protocol, Trust::Write)
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())["result"].clone()
}

fn game(server: &mut Server) -> Value {
    call(server, "world.get", json!({"entity": "game"}))["components"]["Game"].clone()
}

/// Runs one step and adds what it asked to be heard to `heard`. A session keeps only
/// its latest requests, and a held light makes thousands.
fn step(server: &mut Server, recorded: bool, heard: &mut Vec<(u64, SoundRequest)>) {
    let session = server.session();
    if recorded {
        session.step_recorded().unwrap()
    } else {
        session.step().unwrap()
    }
    let now = session.steps();
    heard.extend(session.sound_requests().iter().filter(|(step, _)| *step == now).cloned());
}

fn played(requests: &[(u64, SoundRequest)], sound: &str) -> Vec<u64> {
    let heard = |request: &SoundRequest| matches!(request, SoundRequest::Play { name, .. } if name == sound);
    requests.iter().filter(|(_, request)| heard(request)).map(|(step, _)| *step).collect()
}

#[test]
fn the_arcade_game_s_recorded_game_goes_from_the_title_through_five_waves_to_dawn() {
    let mut server = vigil();
    // The title waits for a key: the recording presses none for 90 steps.
    // What `on_scene` asked for as the game was loaded is there before any step.
    let mut requests = server.session().sound_requests().to_vec();
    (0..60).for_each(|_| step(&mut server, true, &mut requests));
    assert_eq!(game(&mut server)["mode"], "title");
    (60..3732).for_each(|_| step(&mut server, true, &mut requests));
    assert_eq!(format!("{:016x}", server.session().checksum()), "d4901b8dc8a4446e");
    assert_eq!(
        game(&mut server),
        json!({"mode": "win", "wave": 5, "score": 3500, "lives": 3, "foes": 0, "steps": 3461})
    );

    // What was asked to be heard: the theme as the game is loaded, a call for each wave,
    // and at the end the theme stopped and dawn played on the step the last moth went.
    assert_eq!(requests[0], (0, SoundRequest::Music { name: "sounds/theme.wav".to_owned(), volume: 0.4 }));
    assert_eq!(played(&requests, "sounds/wave.wav"), WAVES);
    assert_eq!(played(&requests, "sounds/hurt.wav"), [] as [u64; 0], "the bot is never stung");
    assert_eq!(played(&requests, "sounds/pop.wav").len(), POPS, "every moth and wasp of five waves");
    assert_eq!(played(&requests, "sounds/dawn.wav"), [3552]);
    assert_eq!(requests[requests.len() - 2], (3552, SoundRequest::StopMusic { seconds: 0.0 }));
}

/// The steps the recorded game's waves are called at.
const WAVES: [u64; 5] = [141, 606, 1274, 2042, 2857];
/// Four moths more each wave from eight, and two wasps more from none: 80 and 20.
const POPS: usize = 100;

#[test]
fn the_arcade_game_takes_a_life_for_a_sting_ends_when_none_are_left_and_starts_again() {
    let mut server = vigil();
    let hold = |server: &mut Server, value: f32| {
        let id = server.session().action("shine").unwrap();
        server.session().set_input(frost_core::PlayerId(0), id, value);
    };
    // A second, short game, not the project's recording: a press to start, and then the
    // keeper stands in the dark and does nothing, so the first three moths reach it.
    let mut changes = Vec::new();
    let mut seen = (String::new(), 0);
    let (mut at, mut requests) = (0u64, Vec::new());
    while seen.0 != "over" {
        at += 1;
        assert!(at < 2000, "the game should be lost long before: {changes:?}");
        match at {
            5 => hold(&mut server, 1.0),
            8 => hold(&mut server, 0.0),
            _ => {}
        }
        step(&mut server, false, &mut requests);
        let game = game(&mut server);
        let now = (game["mode"].as_str().unwrap().to_owned(), game["lives"].as_i64().unwrap());
        if now != seen {
            changes.push((at, now.0.clone(), now.1));
            seen = now;
        }
    }
    let changes: Vec<_> = changes.iter().map(|(step, mode, lives)| (*step, mode.as_str(), *lives)).collect();
    assert_eq!(changes, LOST, "a sting costs a life, and without lives it is over");
    assert_eq!(format!("{:016x}", server.session().checksum()), "c7cd9d743b948023");

    // Each sting is heard, and the music stops with the last one.
    let stings: Vec<u64> = LOST[2..].iter().map(|(step, ..)| *step).collect();
    assert_eq!(played(&requests, "sounds/hurt.wav"), stings);
    assert_eq!(requests[requests.len() - 2], (at, SoundRequest::StopMusic { seconds: 0.0 }));
    assert_eq!(played(&requests, "sounds/over.wav"), [at]);

    // The end screen takes a press after a second. It asks for the scene anew, and the
    // step after it plays in it: three lives, nothing counted, nothing left of the moths.
    (0..61).for_each(|_| server.session().step().unwrap());
    hold(&mut server, 1.0);
    server.session().step().unwrap();
    server.session().step().unwrap();
    assert_eq!(
        game(&mut server),
        json!({"mode": "play", "wave": 0, "score": 0, "lives": 3, "foes": 0, "steps": 1})
    );
    let sprites = call(&mut server, "world.entities", json!({"with": ["Sprite"]}));
    assert_eq!(
        sprites["entities"].as_array().unwrap().len(),
        6,
        "three hearts, the sheet, the keeper, its light"
    );
}

/// What the lost game goes through: the step, the mode and the lives left.
const LOST: [(u64, &str, i64); 5] =
    [(1, "title", 3), (5, "play", 3), (324, "play", 2), (424, "play", 1), (524, "over", 0)];
