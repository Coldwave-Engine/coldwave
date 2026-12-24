//! What pages say, through a relay (`words.rs`): fixtures/page played by two machines whose
//! lines delay and lose, so that most steps are played on a guess and played again.

use std::path::Path;

use frost_core::{PlayerId, Value};

use super::tests::{settings, Running};
use super::token::Token;
use super::under_way::{agree, frame, until, Machine};
use crate::net::link::OPENING;
use crate::session::Session;

fn game() -> Session {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/page/game.toml");
    Session::load(&file).unwrap()
}

/// What the game heard so far, a `PLAYER NAME` each.
fn heard(machine: &Machine) -> Vec<String> {
    let state =
        machine.session.world().state("talk.luau").map_or_else(Default::default, crate::commands::data_value);
    let said = state["said"].as_array().cloned().unwrap_or_default();
    said.iter().map(|line| line.as_str().unwrap().to_owned()).collect()
}

fn hat(machine: &Machine, name: &str) -> Value {
    let world = &machine.session.game.world;
    let (hat, opacity) = (world.named(name).unwrap(), world.component("Opacity").unwrap());
    world.get(hat, opacity, "alpha").unwrap()
}

#[test]
fn a_page_s_word_is_one_step_s_on_every_machine_and_a_game_s_is_told_once() {
    let _links = OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let running = Running::start(settings(&[("GAMES", "com.example.page@*".into())]));
    let key = running.settings.key.token_key();
    let mint = |user: &str, owned: &[u16], expires| {
        let game = "com.example.page@0".to_owned();
        Token { expires, room: None, game, user: user.into(), owned: owned.into() }.mint(&key)
    };
    let (first, code) = Machine::seated_with(game(), &running, None, &mint("ada", &[7], u64::MAX));
    let mut all = vec![first];
    until(&mut all, "under way", |all| all[0].confirmed() > 30);
    // The relay lets a token without a room make one or be put in any, not come by a code.
    let joins = |user: &str, owned: &[u16]| {
        let (game, room) = ("com.example.page@0".to_owned(), Some(code.as_bytes().try_into().unwrap()));
        Token { expires: u64::MAX, room, game, user: user.into(), owned: owned.into() }.mint(&key)
    };
    all.push(Machine::seated_with(game(), &running, Some(&code), &joins("bo", &[2])).0);
    until(&mut all, "a person", |all| all.iter().all(|machine| machine.person(1)));
    for (seed, machine) in all.iter_mut().enumerate() {
        machine.session.net_condition(60, 15, 0.05, 7 + seed as u64);
    }
    // Each says a word a third of a second apart, and presses its button all the while.
    let mut told = [Vec::new(), Vec::new()];
    let from = all[0].confirmed();
    for n in 0..6 {
        for (me, machine) in all.iter_mut().enumerate() {
            let word = format!("\"word {n}\" = {{ hue = {n} }}");
            machine.session.hear_page(PlayerId(me as u8), &word).unwrap();
        }
        let upto = from + 20 * (n + 1);
        while all.iter().any(|machine| machine.confirmed() < upto) {
            for machine in &mut all {
                let down = machine.session.steps() / 6 % 2 == 0;
                machine.session.net_hold(&[f32::from(u8::from(down))]);
            }
            frame(&mut all);
            for (told, machine) in told.iter_mut().zip(&mut all) {
                told.extend(machine.session.take_page());
            }
        }
    }
    let every = |all: &[Machine]| all.iter().all(|machine| heard(machine).len() >= 14);
    until(&mut all, "every word heard", every);
    // More than the relay takes at once: it is said, and nothing breaks.
    let many = (0..9).map(|_| all[1].session.hear_page(PlayerId(1), "\"many\" = 1")).collect::<Vec<_>>();
    assert!(many[..8].iter().all(Result::is_ok));
    assert!(many[8].as_ref().unwrap_err().to_string().contains("E0544"), "{many:?}");
    until(&mut all, "those too", |all| all.iter().all(|machine| heard(machine).len() >= 22));

    // Bought in the middle of the match; then another player's, and one that has expired.
    assert_eq!((hat(&all[0], "hat_0"), hat(&all[0], "hat_1")), (Value::F32(1.0), Value::F32(0.0)));
    all[1].session.hear_page(PlayerId(1), &format!("token = \"{}\"", mint("bo", &[2, 7], u64::MAX))).unwrap();
    until(&mut all, "a hat", |all| all.iter().all(|machine| hat(machine, "hat_1") == Value::F32(1.0)));
    for (token, why) in [
        (mint("ada", &[7], u64::MAX), "another player's"),
        (mint("bo", &[7], 1), "has expired"),
        ("00".to_owned(), "is not one signed"),
    ] {
        all[1].session.hear_page(PlayerId(1), &format!("token = \"{token}\"")).unwrap();
        let mut refused = None;
        while refused.is_none() {
            frame(&mut all);
            refused = all[1].session.page_refused();
        }
        let refused = refused.unwrap();
        assert!(refused.contains("E0585") && refused.contains(why), "{refused}");
    }
    let to = all[0].confirmed().max(all[1].confirmed()) + 60;
    until(&mut all, "together", |all| all.iter().all(|machine| machine.confirmed() > to));
    agree(&all);

    // Every word once, each player's in the order said, the same on both.
    let said = heard(&all[0]);
    assert_eq!(said, heard(&all[1]));
    for me in 0..2 {
        let of = |line: &&String| line.starts_with(&format!("{me} "));
        let mut expected = vec![format!("{me} token")];
        expected.extend((0..6).map(|n| format!("{me} word {n}")));
        if me == 1 {
            expected.extend((0..8).map(|_| "1 many".to_owned()));
            expected.push("1 token".to_owned());
        }
        assert_eq!(said.iter().filter(of).collect::<Vec<_>>(), expected.iter().collect::<Vec<_>>());
    }
    // And what the game said, once each, to its own player's page, in order, however often
    // its steps were played.
    for (machine, told) in all.iter().zip(&told) {
        let rolled = machine.session.net_report().unwrap().counters;
        println!("{} told, {rolled:?}", told.len());
        assert!(rolled.rollbacks > 5, "{rolled:?}");
        assert!(told.len() > 5, "{told:?}");
        for (n, (name, json)) in told.iter().enumerate() {
            assert_eq!(
                (name.as_str(), json.as_str()),
                ("waved", format!("{{\"times\":{}}}", n + 1).as_str())
            );
        }
    }
    drop(all);
    running.stop();
}
