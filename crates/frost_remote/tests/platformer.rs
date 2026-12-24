//! The platformer template, Cinder: a whole recorded game through a session, and the
//! library of helpers it ships.

mod common;

use std::fs;
use std::path::Path;

use common::{fixtures, send};
use frost_core::SoundRequest;
use frost_remote::{Dialect, Server, Session, Trust};
use serde_json::json;

/// The template's folder.
fn cinder() -> std::path::PathBuf {
    fixtures().join("../platformer")
}

#[test]
fn the_platformer_s_recorded_game_goes_from_the_title_to_the_burning_beacon() {
    let session = Session::load(&cinder().join("game.toml")).unwrap();
    assert_eq!((session.players(), session.seed(), session.frame_size()), (1, 1, (960, 540)));
    assert_eq!(session.warnings(), [] as [String; 0]);
    assert_eq!(session.scripts(), ["main.luau"]);

    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let game = |server: &mut Server| {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": "world.get", "params": {"entity": "game"}});
        send(server, &request.to_string())["result"]["components"]["Game"].clone()
    };
    // The title waits for a key: the recording presses none for 101 steps.
    for _ in 0..60 {
        server.session().step_recorded().unwrap();
    }
    let waiting = game(&mut server);
    assert_eq!(
        (&waiting["mode"], &waiting["steps"], &waiting["total"]),
        (&json!("title"), &json!(0), &json!(59))
    );

    for _ in 60..3509 {
        server.session().step_recorded().unwrap();
    }
    assert_eq!(format!("{:016x}", server.session().checksum()), "81beadcef02f82f2");
    assert_eq!(
        game(&mut server),
        json!({"mode": "win", "embers": 33, "total": 59, "lives": 3, "deaths": 0, "steps": 3167, "score": 7760})
    );

    // What was asked to be heard: the theme as the game is loaded, and at the end the theme
    // stopped and the win played, on the step the beacon was reached.
    let requests = server.session().sound_requests();
    let music = SoundRequest::Music { name: "sounds/theme.wav".to_owned(), volume: 0.45 };
    assert_eq!(requests[0], (0, music));
    let (last, before) = (&requests[requests.len() - 1], &requests[requests.len() - 2]);
    assert_eq!(before.1, SoundRequest::StopMusic { seconds: 0.0 });
    assert_eq!(
        last.1,
        SoundRequest::Play {
            name: "sounds/win.wav".to_owned(),
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            player: None
        }
    );
    assert_eq!((before.0, last.0), (3269, 3269), "102 steps of title, then 3167 of play");
    let embers = requests
        .iter()
        .filter(
            |(_, request)| matches!(request, SoundRequest::Play { name, .. } if name == "sounds/ember.wav"),
        )
        .count();
    assert_eq!(embers, 33);
}

/// Cinder keeps its best time in a save. A recording says which saves it starts from, so
/// the same input ends on another screen, and another checksum, for each.
#[test]
fn the_platformer_keeps_its_best_time_and_shows_the_one_it_started_from() {
    let ended = |start: &str| {
        let mut session = Session::load(&cinder().join("game.toml")).unwrap();
        // The project's own recording, after the saves this run is to start from.
        let project = fs::read_to_string(cinder().join("game.toml")).unwrap();
        let from = project.find("recording = [").unwrap();
        let input = &project[from..from + project[from..].find("\n]\n").unwrap() + 3];
        session.play_recording(Path::new("run.toml"), &format!("{start}{input}")).unwrap();
        let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
        let read = |server: &mut Server, method: &str, params: serde_json::Value| {
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
            send(server, &request.to_string())["result"].clone()
        };
        for _ in 0..60 {
            server.session().step_recorded().unwrap();
        }
        let title =
            read(&mut server, "world.get", json!({"entity": "stats"}))["components"]["Text"]["text"].clone();
        for _ in 60..3509 {
            server.session().step_recorded().unwrap();
        }
        let end =
            read(&mut server, "world.get", json!({"entity": "stats"}))["components"]["Text"]["text"].clone();
        let kept = read(&mut server, "save.list", json!({}))["slots"].clone();
        (title, end, kept, format!("{:016x}", server.session().checksum()))
    };
    // No saves, as the project's recording is played by `frost test`: this run is the best.
    let first = ended("");
    assert_eq!(
        first,
        (
            json!(""),
            json!("33 of 59 embers\n0:52.7  new best\n0 falls"),
            json!({"best": {"steps": 3167}}),
            "81beadcef02f82f2".to_owned()
        )
    );
    // A slower best is beaten and written over; a faster one stands and is shown.
    let slower = ended("saves = { best = { steps = 4000 } }\n");
    assert_eq!((&slower.0, &slower.1, &slower.2), (&json!("BEST 1:06.6"), &first.1, &first.2));
    let faster = ended("saves = { best = { steps = 3000 } }\n");
    assert_eq!(
        (faster.0, faster.1, faster.2),
        (
            json!("BEST 0:50.0"),
            json!("33 of 59 embers\n0:52.7  best 0:50.0\n0 falls"),
            json!({"best": {"steps": 3000}})
        )
    );
    assert_ne!(faster.3, first.3, "what the run started from is part of how it went");
}

/// A game of one script that uses the template's `kit.luau` on a small map. The script
/// raises an error when a helper answers wrongly, so a step that passes is the test.
fn with_kit(script: &str) -> Session {
    let kit = fs::read(cinder().join("kit.luau")).unwrap();
    let scene = "[land]\nTransform = { x = 100, y = 0 }\n\n[land.Tilemap]\nimage = \"\"\nrows = \"\"\"\n.....\n.o..#\n###.#\n\"\"\"\n";
    let project = "scene = \"s.toml\"\nscripts = [\"try.luau\"]\nlibraries = [\"kit.luau\"]\n";
    let script = format!("local kit = library(\"kit.luau\")\nfunction step(dt)\nlocal map = kit.map(find(\"land\"), \"#\")\n{script}\nend\n");
    let files = vec![
        ("game.toml".to_owned(), project.as_bytes().to_vec()),
        ("s.toml".to_owned(), scene.as_bytes().to_vec()),
        ("try.luau".to_owned(), script.into_bytes()),
        ("kit.luau".to_owned(), kit),
    ];
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

#[test]
fn the_kit_reads_a_tilemap_and_stops_a_body_at_its_solid_tiles() {
    // The map is 5 by 3 tiles of 16 with its corner at x 100: ground under the first
    // three columns, a hole, and a wall two high in the last.
    let mut session = with_kit(
        r##"
        assert(map.width == 5 and map.height == 3 and map.tile == 16)
        assert(kit.char(map, 101, 1) == "#" and kit.char(map, 125, 20) == "o" and kit.char(map, 99, 1) == "")
        assert(kit.solid(map, 150, 15) == false and kit.solid(map, 165, 31) and not kit.solid(map, 165, 33))
        local found = kit.cells(map, "o")
        assert(#found == 1 and found[1].column == 1 and found[1].row == 1 and found[1].x == 124 and found[1].y == 24)

        -- A body 8 by 14 dropped onto the ground comes to rest on it.
        local body = { x = 110, y = 30, hw = 4, hh = 7 }
        local side, floor
        for _ = 1, 10 do
            side, floor = kit.move(map, body, 0, -3)
        end
        assert(floor and not side and body.y == 23, "it stands on the ground: " .. body.y)
        -- Walking right it crosses the hole's edge without being stopped, then meets the wall.
        for _ = 1, 30 do
            side, floor = kit.move(map, body, 2, 0)
        end
        assert(side and body.x == 160, "it is stopped at the wall: " .. body.x)
        -- Over the hole there is nothing to stand on.
        body.x = 152
        side, floor = kit.move(map, body, 0, -3)
        assert(not floor and body.y == 20)
        -- A jump under the wall's overhang is stopped by nothing here; into a tile above it is.
        local low = { x = 110, y = 23, hw = 4, hh = 7 }
        kit.put(map, 0, 2, "#")
        kit.write(map)
        side, floor = kit.move(map, low, 0, 5)
        assert(floor and low.y == 25, "the head meets the tile that was put there: " .. low.y)
        "##,
    );
    session.step().unwrap();
    // `kit.write` put the changed row back into the world.
    let mut server = Server::new(session, Dialect::Protocol, Trust::Read);
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "world.get", "params": {"entity": "land", "component": "Tilemap"}});
    assert_eq!(
        send(&mut server, &request.to_string())["result"]["components"]["Tilemap"]["rows"],
        "#....\n.o..#\n###.#\n"
    );
}

#[test]
fn the_kit_s_small_helpers_count_ease_and_follow() {
    let mut session = with_kit(
        r##"
        assert(kit.clamp(5, 0, 3) == 3 and kit.approach(1, 4, 2) == 3 and kit.approach(1, 0, 2) == 0)
        assert(kit.round(2.5) == 3 and kit.round(-0.4) == 0 and kit.lerp(2, 4, 0.5) == 3)
        for _, ease in kit.ease do
            assert(math.abs(ease(0)) < 1e-9 and math.abs(ease(1) - 1) < 1e-9)
        end
        assert(kit.tween(10, 20, 2, kit.ease.in_quad) == 20 and kit.tween(10, 20, 0.5, kit.ease.in_quad) == 12.5)
        assert(kit.overlap(0, 0, 2, 2, 3, 0, 2, 2) and not kit.overlap(0, 0, 2, 2, 4, 0, 2, 2))
        assert(kit.loop(0.49, 4, 3) == 1 and kit.loop(1.0, 4, 3) == 1)
        local w, h = kit.text_size("score\n12", 2)
        assert(w == 58 and h == 36 and kit.text_size("", 3) == 0, w .. " by " .. h)

        -- A timer runs down once and says so on the step it ends; a press is one step long.
        local store = { wait = 0.25 }
        assert(not kit.tick(store, "wait", 0.125) and kit.tick(store, "wait", 0.125) and not kit.tick(store, "wait", 0.125))
        assert(kit.pressed(store, "jump", true) and not kit.pressed(store, "jump", true))
        assert(not kit.pressed(store, "jump", false) and kit.pressed(store, "jump", true))

        -- The camera goes a share of the way, stays in its bounds and lands on the grain.
        local eye = { x = 0, y = 0 }
        kit.follow(find("land"), eye, 10, 50, 0.5, { left = 0, right = 100, bottom = 0, top = 20 }, 0.5)
        assert(eye.x == 5 and eye.y == 20 and get(find("land"), "Transform", "x") == 5)
        kit.follow(find("land"), eye, 5.3, 20, 1, { left = 0, right = 100, bottom = 0, top = 20 }, 0.5)
        assert(get(find("land"), "Transform", "x") == 5.5)
        "##,
    );
    session.step().unwrap();
}

#[test]
fn the_platformer_takes_a_life_for_a_fall_puts_the_hero_back_and_ends_when_none_are_left() {
    let session = Session::load(&cinder().join("game.toml")).unwrap();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let call = |server: &mut Server, method: &str, params: serde_json::Value| {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        send(server, &request.to_string())["result"].clone()
    };
    let hold = |server: &mut Server, action: &str, value: f32| {
        let id = server.session().action(action).unwrap();
        server.session().set_input(frost_core::PlayerId(0), id, value);
    };
    // A second, short game, not the project's recording: a press to start, then right
    // and nothing else, which walks the hero into the first thing that hurts, three times.
    let mut changes = Vec::new();
    let mut seen = (String::new(), 0, 0);
    let mut hero = Vec::new();
    for step in 1..=560u64 {
        match step {
            5 => hold(&mut server, "jump", 1.0),
            8 => {
                hold(&mut server, "jump", 0.0);
                hold(&mut server, "move", 1.0);
            }
            540 => hold(&mut server, "move", 0.0),
            _ => {}
        }
        server.session().step().unwrap();
        let game = call(&mut server, "world.get", json!({"entity": "game"}))["components"]["Game"].clone();
        let now = (
            game["mode"].as_str().unwrap().to_owned(),
            game["lives"].as_i64().unwrap(),
            game["deaths"].as_i64().unwrap(),
        );
        if now != seen {
            let state = call(&mut server, "script.state", json!({}))["states"]["main.luau"].clone();
            hero.push((state["hero"]["x"].as_f64().unwrap(), state["checkpoint"]["x"].as_f64().unwrap()));
            changes.push((step, now.0.clone(), now.1, now.2));
            seen = now;
        }
    }
    let expected = [
        (1, "title", 3, 0),
        (5, "play", 3, 0),
        (235, "dead", 2, 1),
        (285, "play", 2, 1),
        (355, "dead", 1, 2),
        (405, "play", 1, 2),
        (475, "dead", 0, 3),
        (525, "over", 0, 3),
    ];
    let changes: Vec<_> =
        changes.iter().map(|(step, mode, lives, deaths)| (*step, mode.as_str(), *lives, *deaths)).collect();
    assert_eq!(
        changes, expected,
        "a fall costs a life, fifty steps later the game goes on, and without lives it is over"
    );
    // Back in play after a fall, the hero stands at the checkpoint, not where it fell.
    for back in [3, 5] {
        assert_eq!(hero[back].0, hero[back].1, "the hero is put back at the checkpoint");
        assert!(hero[back - 1].0 > hero[back].0 + 16.0, "which is behind where it fell: {hero:?}");
    }
    assert_eq!(format!("{:016x}", server.session().checksum()), "7c418a9b3cf62604");

    // Each fall is heard, and the music stops with the last one.
    let requests = server.session().sound_requests().to_vec();
    let hurt = SoundRequest::Play {
        name: "sounds/hurt.wav".to_owned(),
        volume: 1.0,
        pitch: 1.0,
        pan: 0.0,
        player: None,
    };
    let falls: Vec<u64> =
        requests.iter().filter(|(_, request)| *request == hurt).map(|(step, _)| *step).collect();
    assert_eq!(falls, [235, 355, 475]);
    assert_eq!(requests.last(), Some(&(525, SoundRequest::StopMusic { seconds: 0.0 })));

    // A press on the end screen starts a new game: three lives, nothing counted. The
    // press asks for the scene anew, and the step after it plays in it.
    hold(&mut server, "jump", 1.0);
    server.session().step().unwrap();
    server.session().step().unwrap();
    let game = call(&mut server, "world.get", json!({"entity": "game"}))["components"]["Game"].clone();
    assert_eq!(
        (&game["mode"], &game["lives"], &game["deaths"], &game["embers"]),
        (&json!("play"), &json!(3), &json!(0), &json!(0))
    );
    let state = call(&mut server, "script.state", json!({}))["states"]["main.luau"].clone();
    assert!(state["hero"]["x"].as_f64().unwrap() < hero[2].0, "and the hero is at the start again");
}
