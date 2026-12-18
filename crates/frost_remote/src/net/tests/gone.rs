//! A player dropped for silence, in one program: Duel for four, the fourth unheard. The
//! step its input rests from is agreed once; what it still sends of its own from that
//! step on is let go by every peer that knows, and it sends no more once it is told. No
//! clock decides anything here: the silence is written into the host's memory of when
//! it heard the peer, and each wait is for an event (with real processes on a busy
//! machine, a dropped peer's last inputs reached one of the others and two worlds differed).

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::{NetRequest, PlayerId};

use crate::net::link::OPENING;
use crate::net::wire::{self, Message};
use crate::net::NetHands;
use crate::session::Session;

fn four(address: &str) -> Session {
    let mut session =
        Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/four.toml")).unwrap();
    session.game.net_address = Some(address.to_owned());
    session
}

fn turn(session: &mut Session, upto: u64) {
    if session.net_live() {
        session.net_step(NetHands::Recorded, upto).unwrap();
        session.net_pump(NetHands::Recorded).unwrap();
    } else {
        session.net_answer(NetHands::Recorded).unwrap();
        assert_eq!(session.net_state().refused, None);
    }
}

/// Turns `sessions` until `done` says so. The minute only ends a test that would never
/// end, in words: nothing passes or fails by how long a turn took.
fn until(sessions: &mut [Session], upto: u64, what: &str, done: impl Fn(&[Session]) -> bool) {
    let begun = Instant::now();
    while !done(sessions) {
        for session in sessions.iter_mut() {
            turn(session, upto);
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "never came: {what}");
    }
}

#[test]
fn a_dropped_player_s_inputs_past_the_step_it_rests_from_are_let_go() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let address = format!(
        "127.0.0.1:{}",
        std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    );
    let mut sessions = vec![four(&address), four(&address), four(&address), four(&address)];
    sessions[0].game.net_asked.push(NetRequest::Host { address: None });
    sessions[0].net_answer(NetHands::Recorded).unwrap();
    for session in &mut sessions[1..] {
        session.game.net_asked.push(NetRequest::Join { address: None });
    }
    until(&mut sessions, 120, "all four at step 120", |all| {
        all.iter().all(|session| session.net_live() && session.net_done(120))
    });
    // The last session is the one dropped: it is turned no more, so it sends nothing.
    let mut silent = sessions.pop().unwrap();
    let gone = silent.net.as_ref().unwrap().me;
    let left = |session: &Session| {
        let net = session.net.as_ref().unwrap();
        net.peers.iter().find(|peer| peer.number == gone).and_then(|peer| peer.left)
    };
    // The three are turned, to step 120 and no further, until each knows of the drop:
    // they go on hearing each other, and no one plays on, so the steps past the agreed
    // one are still open. Before each turn the host is made to remember hearing the
    // silent peer longer ago than it waits (what it sent last may still be on the way).
    let begun = Instant::now();
    while !sessions.iter().all(|one| left(one).is_some()) {
        let host = sessions[0].net.as_mut().unwrap();
        let long_ago = Instant::now().checked_sub(host.drop_after + Duration::from_secs(1)).unwrap();
        host.peers.iter_mut().find(|peer| peer.number == gone).unwrap().heard = long_ago;
        for session in &mut sessions {
            turn(session, 120);
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "never came: the three know of the drop");
    }
    let from = left(&sessions[0]).unwrap();
    for session in &sessions[1..] {
        assert_eq!(left(session), Some(from), "one step for all");
    }
    // The dropped peer is told, and ends in words; from then on its link's thread holds
    // none of its inputs to answer with, and its goodbye sends none.
    let told = Instant::now();
    let said = loop {
        for session in &mut sessions {
            turn(session, 120);
        }
        match silent.net_step(NetHands::Recorded, 600) {
            Err(error) => break error.to_string(),
            Ok(_) => assert!(told.elapsed() < Duration::from_secs(60), "the dropped peer was never told"),
        }
    };
    assert!(said.contains(&format!("the others played on without you from step {from}:")), "{said}");
    assert!(silent.net.as_ref().unwrap().link.answering().last.is_empty(), "nothing left to answer with");
    // What it had on the way all the same: twenty steps of its own from the agreed step
    // on, a held key, sent to one peer only. Taken, that peer would play them where the
    // host rests the seat.
    let (session_number, actions, to) = {
        let net = sessions[1].net.as_ref().unwrap();
        (net.session, net.rollback.as_ref().unwrap().actions(), net.link.address().unwrap())
    };
    let late = Message::Input {
        player: gone,
        first: from,
        actions: actions as u16,
        values: vec![1.0; 20 * actions],
        acks: Vec::new(),
        played: 0,
    };
    let before = sessions[1].net.as_ref().unwrap().link.received;
    silent.net.as_mut().unwrap().link.send(to, wire::write(session_number, gone, &late));
    until(&mut sessions, 120, "the late datagram is read", |all| {
        all[1].net.as_ref().unwrap().link.received > before
    });
    let rollback = sessions[1].net.as_ref().unwrap().rollback.as_ref().unwrap();
    for step in from..from + 20 {
        let held = rollback.given(step, PlayerId(gone));
        assert!(held.is_none_or(|values| values.iter().all(|value| *value == 0.0)), "step {step}: {held:?}");
    }
    // The three play on to 600 and hold one checksum at every confirmed step.
    until(&mut sessions, 600, "the three at step 600", |all| {
        if let Some(desync) = all.iter().find_map(|session| session.net.as_ref().unwrap().desync.clone()) {
            panic!("two worlds differ: {desync:?}");
        }
        all.iter().all(|session| session.net_done(600))
    });
    let sums: Vec<Vec<u64>> = sessions.iter().map(|session| session.net_report().unwrap().sums).collect();
    assert_eq!(sums[0].len(), 600);
    assert!(sums.iter().all(|one| *one == sums[0]), "one checksum at every confirmed step");
    // Its goodbye says nothing: no bye, and none of its inputs past the agreed step.
    let mut net = silent.net.take().unwrap();
    let sent = net.link.sent;
    net.leave();
    assert_eq!(net.link.sent, sent, "a dropped peer's goodbye sends nothing");
}
