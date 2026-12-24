//! What a game's own menu asks of the network and is told of it: `net.host`, `net.join`,
//! `net.cancel`, `net.state` and `net.player`. The requests are written down, as sounds
//! are, and the world is left alone; once the game plays with other players, each of
//! them is refused (`E0544`), since every peer would be told something different.

use frost_core::{InputFrame, InputMap, NetPhase, NetRequest, NetState, World};
use frost_script::{ScriptError, ScriptHost};

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(2, &map), &map, 0.5)
}

fn kept(world: &World) -> String {
    format!("{:?}", world.state("menu"))
}

#[test]
fn a_menu_s_requests_are_written_down_in_order_and_leave_the_world_alone() {
    let mut world = World::new();
    let mut host = ScriptHost::new();
    let source = r#"
        function step(dt)
            net.host()
            net.join("127.0.0.1:7170")
            net.cancel()
            net.host("127.0.0.1:7171")
            net.join()
        end
    "#;
    host.load("menu", source).unwrap();
    let before = world.checksum();
    step(&mut host, &mut world).unwrap();
    assert_eq!(world.checksum(), before, "a request is not in the world");
    assert_eq!(
        host.take_net(),
        [
            NetRequest::Host { address: None },
            NetRequest::Join { address: Some("127.0.0.1:7170".into()) },
            NetRequest::Cancel,
            NetRequest::Host { address: Some("127.0.0.1:7171".into()) },
            NetRequest::Join { address: None },
        ]
    );
    assert_eq!(host.take_net(), [], "taken once");
    let wrong = r#"function step(dt) net.join(7170) end"#;
    host.reload("menu", wrong).unwrap();
    let error = step(&mut host, &mut world).unwrap_err().to_string();
    assert!(
        error.contains("`net.join` needs an address as text, IP:PORT (\"127.0.0.1:7170\") or a room's code"),
        "{error}"
    );
}

#[test]
fn a_menu_reads_where_it_stands_and_what_was_refused_in_words() {
    let mut world = World::new();
    let mut host = ScriptHost::new();
    let source = r#"
        function step(dt)
            local now = net.state()
            state.seen = now.phase .. " " .. tostring(now.player) .. " " .. now.joined .. "/" .. now.players
                .. " " .. tostring(now.address) .. " " .. tostring(now.words)
                .. " " .. (now.refused and (now.refused.code .. " " .. now.refused.words) or "none")
                .. " " .. tostring(net.player()) .. " " .. tostring(now.room) .. " " .. tostring(now.invited)
        end
    "#;
    host.load("menu", source).unwrap();
    step(&mut host, &mut world).unwrap();
    assert!(
        kept(&world).contains("off nil 0/0 nil nil none nil nil nil"),
        "untold, the network is off: {}",
        kept(&world)
    );
    host.set_net(NetState {
        phase: NetPhase::Hosting,
        player: Some(0),
        players: 2,
        joined: 1,
        window: 8,
        address: Some("127.0.0.1:7170".into()),
        words: Some("waiting for 1 more player to join at 127.0.0.1:7170".into()),
        refused: Some(("E0544".into(), "a session is open already.".into())),
        room: Some("K7MX2Q".into()),
        invited: Some("W3HNP8".into()),
    });
    step(&mut host, &mut world).unwrap();
    assert!(
        kept(&world).contains(
            "hosting 0 1/2 127.0.0.1:7170 waiting for 1 more player to join at 127.0.0.1:7170 E0544 a session is open already. 0 K7MX2Q W3HNP8"
        ),
        "{}",
        kept(&world)
    );
}

/// `net.window` is a number of the project's, the same on every machine: a script may ask
/// it while the game plays, to say a thing once no rollback can take it back.
#[test]
fn how_many_steps_may_be_taken_back_is_told_while_the_game_plays_too() {
    let mut world = World::new();
    let mut host = ScriptHost::new();
    host.load("menu", "function step(dt) state.seen = net.window() end").unwrap();
    for (phase, window) in [(NetPhase::Alone, 12), (NetPhase::Playing, 7)] {
        host.set_net(NetState { phase, window, ..NetState::default() });
        step(&mut host, &mut world).unwrap();
        assert!(kept(&world).contains(&window.to_string()), "{}", kept(&world));
    }
}

#[test]
fn once_the_game_plays_with_others_the_network_is_not_a_script_s_to_ask() {
    let mut world = World::new();
    for call in ["net.state()", "net.player()", "net.host()", "net.join()", "net.cancel()"] {
        let mut host = ScriptHost::new();
        let playing = NetState {
            phase: NetPhase::Playing,
            player: Some(1),
            players: 2,
            joined: 2,
            ..NetState::default()
        };
        host.set_net(playing);
        host.load("menu", &format!("function step(dt) local _ = {call} end")).unwrap();
        let error = step(&mut host, &mut world).unwrap_err().to_string();
        let name = call.trim_end_matches("()");
        assert!(
            error.contains(&format!("E0544: `{name}` is refused while the game plays with other players")),
            "{call}: {error}"
        );
        assert_eq!(host.take_net(), [], "nothing asked");
    }
}
