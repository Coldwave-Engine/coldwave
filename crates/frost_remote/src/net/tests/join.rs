//! A late join in one program: Duel for four begun by three, its fourth seat open, and a
//! fourth session that joins at about step 300, fetches the moment, catches up and is
//! given a step; all four then hold one checksum at every confirmed step.

use std::path::Path;
use std::time::{Duration, Instant};

use frost_core::NetRequest;

use crate::net::link::OPENING;
use crate::net::NetHands;
use crate::session::Session;

fn four(address: &str) -> Session {
    let mut session =
        Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel/four.toml")).unwrap();
    session.game.net_address = Some(address.to_owned());
    session
}

/// Plays every session a turn: a menu's answer, or a step with the peers up to `upto`.
fn turn(sessions: &mut [Session], upto: u64) {
    for session in sessions.iter_mut() {
        if session.net_live() {
            session.net_step(NetHands::Recorded, upto).unwrap();
            session.net_pump(NetHands::Recorded).unwrap();
        } else {
            session.net_answer(NetHands::Recorded).unwrap();
            assert_eq!(session.net_state().refused, None);
        }
    }
}

fn state(sessions: &[Session]) -> String {
    sessions
        .iter()
        .map(|session| {
            let net = session.net.as_ref().unwrap();
            let rollback = net.rollback.as_ref();
            format!(
                "player {}: played {:?} confirmed {:?} open {:?} words {:?} joined {:?}",
                net.me,
                rollback.map(super::super::Rollback::played),
                rollback.map(super::super::Rollback::confirmed),
                net.open,
                net.words(),
                net.joined
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_fourth_session_joins_three_under_way_and_all_four_hold_one_checksum() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let address = format!(
        "127.0.0.1:{}",
        std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    );
    let mut sessions = vec![four(&address), four(&address), four(&address)];
    for (k, session) in sessions.iter_mut().enumerate() {
        session.net_condition(30, 10, 0.1, k as u64 + 1);
    }
    sessions[0].game.net_asked.push(NetRequest::Host { address: None });
    sessions[0].net_answer(NetHands::Recorded).unwrap();
    sessions[0].net.as_mut().unwrap().begin_with = 3;
    for session in &mut sessions[1..] {
        session.game.net_asked.push(NetRequest::Join { address: None });
    }
    let begun = Instant::now();
    while !sessions.iter().all(|session| session.net_done(300)) {
        turn(&mut sessions, 300);
        assert!(
            begun.elapsed() < Duration::from_secs(60),
            "the three never came to 300:\n{}",
            state(&sessions)
        );
    }
    let mut late = four(&address);
    late.net_condition(30, 10, 0.1, 4);
    late.game.net_asked.push(NetRequest::Join { address: None });
    sessions.push(late);
    let until = 600;
    while !sessions.iter().all(|session| session.net_live() && session.net_done(until)) {
        if let Some(desync) =
            sessions.iter().find_map(|session| session.net.as_ref().and_then(|net| net.desync.clone()))
        {
            panic!("{desync:?}\n{}", state(&sessions));
        }
        turn(&mut sessions, until);
        assert!(
            begun.elapsed() < Duration::from_secs(60),
            "the four never came to {until}:\n{}",
            state(&sessions)
        );
    }
    let sums: Vec<Vec<u64>> = sessions.iter().map(|session| session.net_report().unwrap().sums).collect();
    let joined = sessions[3].net.as_ref().unwrap().joined.clone().unwrap();
    println!("{joined:?}");
    for one in &sums[1..3] {
        assert_eq!(*one, sums[0]);
    }
    assert_eq!(sums[3][..], sums[0][joined.step as usize..until as usize]);
    // The seat had no person until the joiner's step, on every machine alike.
    let from = joined.from.unwrap();
    for session in &sessions {
        let runs = session.game.history.iter();
        let fourth = runs.flat_map(|(steps, _, marks)| (0..*steps).map(|_| marks.persons & 8 != 0));
        assert!(fourth.enumerate().all(|(at, person)| person == (at as u64 + 1 >= from)));
    }
    // Each program shows the player it plays, the late one its own too (`For`).
    let shown: Vec<u8> = sessions.iter().map(|session| session.shown_player().0).collect();
    assert_eq!(shown, [0, 1, 2, 3]);
}

/// A seat's token is the operating system's randomness (std's `RandomState`), not the
/// clock: drawn again it differs, it is never 0, and it is session state only. Two hosts
/// of the same game, each playing alone the same 120 steps, draw different tokens and come
/// to the same checksum at every step: no token is in the world, the recording or a sum.
#[test]
fn a_seat_s_token_is_random_never_0_and_in_no_world_or_checksum() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let drawn: std::collections::BTreeSet<u64> = (0..200).map(|_| crate::net::join::draw()).collect();
    assert_eq!(drawn.len(), 200, "200 draws, 200 tokens");
    assert!(!drawn.contains(&0));
    let host = || {
        let address = format!(
            "127.0.0.1:{}",
            std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
        );
        let mut session = four(&address);
        session.game.net_asked.push(NetRequest::Host { address: None });
        session.net_answer(NetHands::Recorded).unwrap();
        session.net.as_mut().unwrap().begin_with = 1;
        while !session.net_done(120) {
            session.net_answer(NetHands::Recorded).unwrap();
            if session.net_live() {
                session.net_step(NetHands::Recorded, 120).unwrap();
            }
        }
        let net = session.net.as_ref().unwrap();
        (net.token, session.net_report().unwrap().sums, format!("{:?}", session.game.history))
    };
    let (one, two) = (host(), host());
    assert_ne!(one.0, two.0, "each host draws its own");
    assert_eq!(one.1, two.1, "and the same checksum at every step");
    assert_eq!(one.2, two.2, "and the same recording");
}
