//! Recorded input, script state and seeded randomness over the protocol.

use super::*;

/// A small game with two players, a script that keeps state and draws random numbers.
fn two_player_game(seed_line: &str) -> Vec<(String, String)> {
    let project = format!(
        "scene = \"s.toml\"\nscripts = [\"rules.luau\"]\n{seed_line}\n[components]\nSpot = {{ x = 0.0, roll = 0 }}\n[input]\nactions = [\"move\", \"fire\"]\nplayers = 2\n"
    );
    let rules = r#"
        state.fired = { 0, 0 }
        state.log = {}
        function step(dt)
            for player = 0, 1 do
                local spot = find("spot_" .. player)
                set(spot, "Spot", "x", get(spot, "Spot", "x") + input.get("move", player) * 60 * dt)
                if input.held("fire", player) then
                    state.fired[player + 1] += 1
                    set(spot, "Spot", "roll", math.random(1000))
                    state.log.last = "player " .. player
                end
            end
        end
    "#;
    vec![
        ("game.toml".to_owned(), project),
        ("s.toml".to_owned(), "[spot_0]\nSpot = {}\n[spot_1]\nSpot = {}\n".to_owned()),
        ("rules.luau".to_owned(), rules.to_owned()),
    ]
}

pub(super) fn serve_texts(files: Vec<(String, String)>) -> Server {
    let session = Session::from_files(Path::new("game.toml"), files).unwrap();
    Server::new(session, Dialect::Protocol, Trust::Trusted)
}

/// Holds inputs for two players over a few stretches, as a bot would.
fn play_two_players(server: &mut Server) {
    type Held<'a> = &'a [(u64, &'a str, f64)];
    let moves: [(u64, Held); 5] = [
        (7, &[(0, "move", 1.0)]),
        (3, &[(1, "move", -0.5), (1, "fire", 1.0)]),
        (11, &[(0, "move", 0.0), (0, "fire", 1.0), (1, "fire", 0.0)]),
        (5, &[(0, "fire", 0.0), (1, "move", 0.25)]),
        (4, &[(1, "move", 0.0)]),
    ];
    for (steps, sets) in moves {
        for (player, action, value) in sets {
            call(server, "input.set", json!({"player": player, "action": action, "value": value}));
        }
        call(server, "game.step", json!({"steps": steps}));
    }
}

#[test]
fn a_played_session_is_dumped_and_replays_to_the_same_checksum() {
    let mut live = serve_texts(two_player_game("seed = 11"));
    play_two_players(&mut live);
    let end = call(&mut live, "game.info", json!({}));
    assert_eq!(
        (end["step"].as_u64(), end["players"].as_u64(), end["seed"].as_u64()),
        (Some(30), Some(2), Some(11))
    );

    let history = call(&mut live, "input.history", json!({}));
    assert_eq!((history["step"].as_u64(), history["seed"].as_u64()), (Some(30), Some(11)));
    let recording = history["recording"].as_str().unwrap();
    assert_eq!(
        recording,
        "recording = [\n    { steps = 10, move = 1 },\n    { steps = 11, fire = 1 },\n    { steps = 9 },\n    { player = 1, steps = 7 },\n    { player = 1, steps = 3, move = -0.5, fire = 1 },\n    { player = 1, steps = 11, move = -0.5 },\n    { player = 1, steps = 5, move = 0.25 },\n]\n"
    );

    // The same game with the dumped recording, stepped the way `frost run` steps it.
    let mut files = two_player_game("seed = 11");
    files[0].1 += recording;
    let mut replay = Session::from_files(Path::new("game.toml"), files).unwrap();
    for _ in 0..30 {
        replay.step_recorded().unwrap();
    }
    assert_eq!(format!("{:016x}", replay.checksum()), end["checksum"].as_str().unwrap());
    assert_eq!(replay.recording(), recording, "and the replay's own history is the same text");

    // A reset starts the history again.
    call(&mut live, "game.reset", json!({}));
    assert_eq!(call(&mut live, "input.history", json!({}))["recording"], "recording = [\n]\n");
}

#[test]
fn script_state_is_read_through_the_protocol_and_is_part_of_the_checksum() {
    let mut server = serve_texts(two_player_game(""));
    let fresh = call(&mut server, "script.state", json!({}));
    assert_eq!(
        fresh,
        json!({"step": 0, "states": {"rules.luau": {"fired": [0, 0], "log": {}}}, "kinds": {}})
    );
    play_two_players(&mut server);
    let state = call(&mut server, "script.state", json!({"name": "rules.luau"}));
    assert_eq!(
        state,
        json!({"step": 30, "states": {"rules.luau": {"fired": [11, 3], "log": {"last": "player 0"}}}, "kinds": {}})
    );

    // Two sessions that differ only in what the script remembers have different checksums.
    let mut other = serve_texts(two_player_game(""));
    play_two_players(&mut other);
    let same = call(&mut other, "game.info", json!({}))["checksum"].clone();
    assert_eq!(same, call(&mut server, "game.info", json!({}))["checksum"]);
    let forgetful = "function step(dt) end";
    call(
        &mut other,
        "script.reload",
        json!({"name": "rules.luau", "source": format!("state.fired = nil\n{forgetful}")}),
    );
    call(&mut server, "script.reload", json!({"name": "rules.luau", "source": forgetful}));
    let a = call(&mut server, "game.step", json!({}));
    let b = call(&mut other, "game.step", json!({}));
    assert_ne!(a["checksum"], b["checksum"], "the worlds' components are equal; the states are not");
    assert_eq!(
        call(&mut other, "script.state", json!({}))["states"]["rules.luau"],
        json!({"log": {"last": "player 0"}})
    );
}

#[test]
fn the_seed_comes_from_the_project_or_from_a_reset_and_decides_the_random_numbers() {
    let rolls = |server: &mut Server| {
        call(server, "input.set", json!({"player": 0, "action": "fire", "value": 1}));
        call(server, "game.step", json!({"steps": 3}));
        call(server, "world.get", json!({"entity": "spot_0"}))["components"]["Spot"]["roll"].as_i64().unwrap()
    };
    let mut plain = serve_texts(two_player_game(""));
    let mut seeded = serve_texts(two_player_game("seed = 1860"));
    assert_eq!(call(&mut plain, "game.info", json!({}))["seed"], 0);
    let (zero, project) = (rolls(&mut plain), rolls(&mut seeded));
    assert_ne!(zero, project, "another seed, another sequence");

    let reset = call(&mut plain, "game.reset", json!({"seed": 1860}));
    assert_eq!((reset["step"].as_u64(), reset["seed"].as_u64()), (Some(0), Some(1860)));
    assert_eq!(rolls(&mut plain), project, "a reset with the project's seed plays the project's game");
    assert_eq!(
        call(&mut plain, "game.reset", json!({}))["seed"],
        0,
        "left out: the project's own seed again"
    );
    assert_eq!(rolls(&mut plain), zero);
}
