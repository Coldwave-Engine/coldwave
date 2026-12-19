//! A game played through a relay: two sessions of Duel, sealed and with connect tokens,
//! held to one checksum at every step over links that lose, and how soon inputs come
//! beside the same game played peer to peer (`net/tests/loss.rs`, whose harness this is).

use std::time::Duration;

use super::tests::{settings, Running};
use super::token::Token;
use crate::net::link::{Condition, OPENING};
use crate::net::tests::loss::{played_met, played_over, Late};

/// Duel through a relay on this machine, both links as `condition` says.
fn through_relay(condition: Condition) -> Late {
    let running = Running::start(settings(&[("GAMES", "duel@*".into())]));
    let (relay, key) = (running.address.to_string(), super::secure::hex(&running.settings.key.public()));
    // As the game's server would mint them: for Duel (`duel@0`, its folder's name), to make
    // a room and to join the one made.
    let token_key = running.settings.key.token_key();
    let mint =
        |room| Token { expires: u64::MAX, room, game: "duel@0".into(), user: String::new() }.mint(&token_key);
    let late = played_met(condition, &mut |sides| {
        let made = mint(None);
        let (seat, code) = sides[0].net_relay(&relay, &key, &made, None, Duration::from_secs(5)).unwrap();
        assert_eq!(seat, 0);
        let joins = mint(Some(code.as_bytes().try_into().unwrap()));
        let (seat, _) =
            sides[1].net_relay(&relay, &key, &joins, Some(&code), Duration::from_secs(5)).unwrap();
        assert_eq!(seat, 1);
    });
    let counts = running.stop().counts;
    assert_eq!(counts.rooms_made, 1);
    // A seat that lost a datagram sends early (`pace.rs`): within its rate, every one.
    assert_eq!(counts.dropped_rate, 0, "{condition:?}: {counts:?}");
    late
}

/// Two sessions through a relay come to one checksum at every step of 300, on a clean
/// link and on links that lose 5 and 20 in 100, and how soon inputs come is printed
/// beside the same links peer to peer: the numbers in `docs/multiplayer.md`.
#[test]
fn two_sessions_through_a_relay_hold_one_checksum_over_links_that_lose() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for loss in [0.0, 0.05, 0.2] {
        let condition = Condition { loss, seed: 11, ..Condition::default() };
        let direct = played_over(condition);
        let relayed = through_relay(condition);
        println!("{:.0}% lost, peer to peer: {direct}", loss * 100.0);
        println!("{:.0}% lost, through a relay: {relayed}", loss * 100.0);
    }
}

/// What one seat of a room played: the player it dropped and from which step, the steps
/// confirmed, and the checksum of every confirmed step.
type Played = (Vec<(u8, u64)>, u64, Vec<u64>);

/// Duel for `seats` players through an open relay, each seat a session on a thread of its
/// own playing its recording; the last seat goes silent after `quiet_at` steps, as a
/// crash leaves it (no goodbye). What each other seat played.
fn one_goes_quiet(seats: u8, quiet_at: u64, steps: u64) -> Vec<Played> {
    // The four-player Duel, with `seats` players, in a folder of its own.
    let folder = frost_platform::test_folder()
        .join(format!("relay-quiet-{seats}-{}", std::process::id()))
        .join("duel");
    let _ = std::fs::remove_dir_all(&folder);
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel");
    for file in ["duel.luau", "sounds/hit.wav", "sounds/point.wav"] {
        std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
        std::fs::copy(source.join(file), folder.join(file)).unwrap();
    }
    // The court without the paddles of players it does not have.
    let court = std::fs::read_to_string(source.join("square.toml")).unwrap();
    let court: Vec<&str> = court
        .split("\n\n")
        .filter(|table| (seats..4).all(|gone| !table.contains(&format!("[paddle_{gone}]"))))
        .collect();
    std::fs::write(folder.join("square.toml"), court.join("\n\n")).unwrap();
    let four = std::fs::read_to_string(source.join("four.toml")).unwrap();
    let project = folder.join("game.toml");
    // Without the recording of the players it does not have.
    let kept: String = four
        .lines()
        .filter(|line| (seats..4).all(|gone| !line.contains(&format!("player = {gone}"))))
        .map(|line| format!("{line}\n"))
        .collect();
    std::fs::write(&project, kept.replace("players = 4", &format!("players = {seats}"))).unwrap();

    let running = Running::start(settings(&[
        ("TOKENS", "open".into()),
        ("GAMES", "duel@*".into()),
        ("RATE_ADDRESS", "100,100,100".into()),
    ]));
    let (relay, key) = (running.address.to_string(), super::secure::hex(&running.settings.key.public()));
    // The room's code once made, and how many seats are taken: each seat joins in turn.
    let code = std::sync::Arc::new(std::sync::Mutex::new((None::<String>, 0_u8)));
    let wait = Duration::from_secs(3);
    let played: Vec<_> = (0..seats)
        .map(|seat| {
            let (project, relay, key, code) = (project.clone(), relay.clone(), key.clone(), code.clone());
            std::thread::spawn(move || {
                let mut session = crate::session::Session::load(&project).unwrap();
                let made = loop {
                    let (known, taken) = code.lock().unwrap().clone();
                    match (seat, known) {
                        (0, _) => break None,
                        (_, Some(code)) if taken == seat => break Some(code),
                        _ => std::thread::sleep(Duration::from_millis(5)),
                    }
                };
                let (me, room) = session.net_relay(&relay, &key, "", made.as_deref(), wait).unwrap();
                assert_eq!(me, seat);
                *code.lock().unwrap() = (Some(room), seat + 1);
                let mut net = session.net.take().unwrap();
                let quiet = seat == seats - 1;
                let ran = net.run(
                    &mut session,
                    if quiet { quiet_at } else { steps },
                    crate::net::peer::Hands::Recorded,
                    wait,
                );
                if quiet {
                    // Gone as a crash goes: no goodbye, its socket closed.
                    net.said_bye = true;
                    return None;
                }
                ran.unwrap();
                let dropped = net.peers.iter().filter_map(|peer| Some((peer.number, peer.left?))).collect();
                let confirmed = net.rollback.as_ref().map_or(0, crate::net::Rollback::confirmed);
                session.net = Some(net);
                let sums = session.net_report().unwrap().sums;
                Some((dropped, confirmed, sums))
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .filter_map(|thread| thread.join().unwrap())
        .collect();
    let counts = running.stop().counts;
    assert_eq!(counts.rooms_made, 1);
    played
}

/// In a room of three and of four, a seat that goes silent is dropped by the mesh's own
/// rule (the lowest seat still heard decides, after the run's wait) from one step on every
/// other seat, and they play on to one checksum at every step.
#[test]
fn a_silent_seat_is_dropped_from_one_step_and_the_others_play_on() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for seats in [3, 4] {
        let played = one_goes_quiet(seats, 120, 400);
        assert_eq!(played.len(), usize::from(seats) - 1);
        let (dropped, _, sums) = &played[0];
        assert_eq!(dropped.len(), 1, "{seats} seats: one dropped");
        assert_eq!(dropped[0].0, seats - 1, "{seats} seats: the silent one");
        assert!(dropped[0].1 > 100 && dropped[0].1 < 400, "{seats} seats: {dropped:?}");
        for (others, confirmed, theirs) in &played {
            assert_eq!(others, dropped, "{seats} seats: the same player from the same step");
            assert_eq!(*confirmed, 400, "{seats} seats");
            assert_eq!(theirs, sums, "{seats} seats: one checksum at every confirmed step");
        }
    }
}
