//! A game's own menu hosting and joining: Duel with its menu (`fixtures/duel/lobby.toml`)
//! played by two sessions of this program on 127.0.0.1, each walked through its menu by a
//! recording, then the game with the peers, held to Duel's own recording.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use frost_core::{NetPhase, NetRequest, Value};

use crate::net::link::OPENING;
use crate::net::menu::UNNETTED;
use crate::net::NetHands;
use crate::session::Session;

fn duel(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel").join(file)
}

/// A port of this machine no socket holds now.
fn free_port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// Duel with its menu, hosting and joining at `address`, walked by the recording `menu`.
fn lobby(menu: &str, address: &str) -> Session {
    let mut session = Session::load(&duel("lobby.toml")).unwrap();
    session.game.net_address = Some(address.to_owned());
    let text = std::fs::read_to_string(duel(menu)).unwrap();
    session.play_recording(&duel(menu), &text).unwrap();
    session
}

/// What the menu's status line says.
fn status(session: &Session) -> String {
    let world = &session.game.world;
    let (status, text) = (world.named("status").unwrap(), world.component("Text").unwrap());
    match world.get(status, text, "text") {
        Ok(Value::Str(said)) => said,
        other => panic!("{other:?}"),
    }
}

#[test]
fn two_menus_host_and_join_and_both_play_duel_from_its_court_at_step_0() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let address = format!("127.0.0.1:{}", free_port());
    let (mut host, mut peer) = (lobby("host.toml", &address), lobby("join.toml", &address));
    let (mut host_said, mut peer_said) = (Vec::new(), Vec::new());
    let begun = Instant::now();
    // The menus, each on its own machine's steps, until every player is in.
    while !(host.net_live() && peer.net_live()) {
        for (session, said) in [(&mut host, &mut host_said), (&mut peer, &mut peer_said)] {
            if !session.net_live() {
                session.step_recorded().unwrap();
                session.net_answer(NetHands::Recorded).unwrap();
                let phase = session.net_state().phase.name().to_owned();
                if said.last() != Some(&phase) {
                    said.push(phase);
                }
                if session.game.world.named("status").is_some() {
                    let now = status(session);
                    if said.last() != Some(&now) {
                        said.push(now);
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(1));
        assert!(begun.elapsed() < Duration::from_secs(30), "never began: {host_said:?} {peer_said:?}");
    }
    assert!(
        host_said.contains(&format!("waiting for 1 more player to join at {address}")),
        "the host's menu said what it waits for, in the title's words: {host_said:?}"
    );
    assert!(peer_said.contains(&"joining".to_owned()), "{peer_said:?}");
    for session in [&host, &peer] {
        assert_eq!((session.steps(), session.game.scene_now.as_str()), (0, "court.toml"), "loaded again");
        assert_eq!(session.net_state().phase, NetPhase::Playing);
    }
    assert_eq!((host.net_state().player, peer.net_state().player), (Some(0), Some(1)));

    // The game with the peers, each player's input its part of Duel's recording.
    let steps = 300;
    while !(host.net_done(steps) && peer.net_done(steps)) {
        for session in [&mut host, &mut peer] {
            session.net_step(NetHands::Recorded, steps).unwrap();
            session.net_pump(NetHands::Recorded).unwrap();
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "never confirmed {steps} steps");
    }
    let mut alone = Session::load(&duel("game.toml")).unwrap();
    let truth: Vec<u64> = (0..steps)
        .map(|_| {
            alone.step_recorded().unwrap();
            alone.checksum()
        })
        .collect();
    let sums = |session: &Session| session.net_report().unwrap().sums[..steps as usize].to_vec();
    assert_eq!(sums(&host), truth, "every confirmed step is Duel's own, played alone");
    assert_eq!(sums(&peer), truth);
}

#[test]
fn a_menu_is_told_where_it_stands_and_what_was_refused_in_words() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let address = format!("127.0.0.1:{}", free_port());
    let mut menu = Session::load(&duel("lobby.toml")).unwrap();
    assert_eq!(menu.net_state().phase, NetPhase::Alone);
    let ask = |session: &mut Session, request: NetRequest| {
        session.game.net_asked.push(request);
        session.net_answer(NetHands::Held).unwrap();
        session.net_state()
    };
    let refused = |state: &frost_core::NetState| state.refused.clone().unwrap_or_default();

    menu.game.net_address = None;
    let nowhere = ask(&mut menu, NetRequest::Join { address: None });
    let (code, words) = refused(&nowhere);
    assert_eq!(code, "E0548", "{words}");
    assert!(words.contains("no address and the project has no `[net] address`"), "{words}");

    let hosting = ask(&mut menu, NetRequest::Host { address: Some(address.clone()) });
    assert_eq!(hosting.phase, NetPhase::Hosting);
    assert_eq!((hosting.player, hosting.joined, hosting.players), (Some(0), 1, 2));
    assert_eq!(hosting.address.as_deref(), Some(address.as_str()));
    assert_eq!(hosting.words, Some(format!("waiting for 1 more player to join at {address}")));
    assert_eq!(hosting.refused, None, "a request that was done clears the last refusal");

    let twice = ask(&mut menu, NetRequest::Join { address: Some(address.clone()) });
    assert_eq!(twice.phase, NetPhase::Hosting, "still hosting");
    let (code, words) = refused(&twice);
    assert_eq!(code, "E0544");
    assert!(words.contains("a session is open already, so this machine cannot join another"), "{words}");

    let cancelled = ask(&mut menu, NetRequest::Cancel);
    assert_eq!((cancelled.phase, cancelled.address), (NetPhase::Alone, None));
    assert!(!menu.net_live());

    // A game with no `[net]` table: its menu is told the network is off, and refused.
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pong/game.toml");
    let mut pong = Session::load(&file).unwrap();
    let off = ask(&mut pong, NetRequest::Host { address: None });
    assert_eq!(off.phase, NetPhase::Off);
    let (code, words) = refused(&off);
    assert_eq!((code.as_str(), UNNETTED), ("E0565", "E0565"), "multiplayer's second range");
    assert!(words.contains("the game has no `[net]` table"), "{words}");
}

#[test]
fn a_replay_of_a_menu_that_hosts_does_nothing_and_still_replays() {
    let address = format!("127.0.0.1:{}", free_port());
    let mut menu = lobby("host.toml", &address);
    for _ in 0..30 {
        menu.step_recorded().unwrap();
    }
    assert_eq!(menu.game.net_asked, [NetRequest::Host { address: None }], "kept, and not done");
    assert_eq!(menu.net_state().phase, NetPhase::Alone);
    let mut again = lobby("host.toml", &address);
    for _ in 0..30 {
        again.step_recorded().unwrap();
    }
    assert_eq!(again.checksum(), menu.checksum());
}
