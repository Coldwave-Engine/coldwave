//! The moments a rollback leaves out, of steps that are played over again, held to a rollback
//! that keeps the moment after every step: the same sums, the same game where it stands, and
//! the same moment wherever one is asked for.

use frost_core::PlayerId;

use super::{fixture, said, truth_held, Dice, Rollback};
use crate::session::Session;

/// How late each player's input comes, by the frame it was made in.
type Late = fn(u64, &mut Dice) -> u64;

/// How player 0's inputs come.
#[derive(Clone, Copy, PartialEq)]
enum First {
    /// As every other player's.
    Late,
    /// This many steps before they are due (`net/relay/afford.rs`).
    Ahead(u64),
    /// Known here from the start, as this machine's own, and back from the relay as they count
    /// three frames after the others' ([`Rollback::guess`]). Everybody's change every step.
    Told,
}

/// Plays `steps` steps of `name` through two rollbacks given the same inputs in the same
/// frames, one keeping every moment. Answers the steps each played again, and how often the
/// moment of a step was not kept by the first and was by the second.
fn both(name: &str, steps: u64, window: u64, seed: u64, first: First, late: Late) -> ([u64; 2], u64) {
    let mut dice = Dice(seed);
    let truth = truth_held(name, steps, &mut dice, if first == First::Told { 1 } else { 20 });
    let players = truth.inputs[0].len();
    // An input comes no earlier than the one before it, as a peer sends them.
    let mut arrives: Vec<Vec<u64>> = Vec::new();
    for step in 0..steps {
        let row = (0..players).map(|p| {
            let before = arrives.last().map_or(0, |row: &Vec<u64>| row[p]);
            let after = match first {
                First::Ahead(ahead) if p == 0 => return step.saturating_sub(ahead),
                First::Told if p == 0 => 3,
                _ => 0,
            };
            (step + (late(step, &mut dice) + after).min(window - 1)).max(before)
        });
        let row = row.collect();
        arrives.push(row);
    }
    let mut played: [(Session, Rollback); 2] = [false, true].map(|every| {
        let game = fixture(name);
        let mut rollback = Rollback::new(&game, window).unwrap();
        rollback.every_moment = every;
        rollback.mark_every(50);
        (game, rollback)
    });
    let (mut frame, mut left_out) = (0, 0);
    while played[0].1.confirmed() < steps {
        for (game, rollback) in &mut played {
            for (step, when) in arrives.iter().enumerate() {
                for (p, _) in when.iter().enumerate().filter(|(_, at)| **at == frame) {
                    let row = said(&truth.inputs[step][p]);
                    rollback.give(step as u64 + 1, PlayerId(p as u8), &row).unwrap();
                }
            }
            let next = rollback.played();
            if first == First::Told && next < steps {
                rollback.guess(next + 1, PlayerId(0), said(&truth.inputs[next as usize][0]));
            }
            match next < steps {
                true => drop(rollback.advance(game).unwrap()),
                false => rollback.settle(game).unwrap(),
            }
        }
        let [(game, some), (whole, every)] = &played;
        let at = format!("{name}, frame {frame}");
        assert_eq!((some.played(), some.confirmed()), (every.played(), every.confirmed()), "{at}");
        assert_eq!(some.sums(), every.sums(), "{at}");
        assert_eq!(game.checksum(), whole.checksum(), "{at}: where it stands");
        // What a late joiner is sent, and what peers whose checksums differ compare.
        let (one, other) = (some.confirmed_moment().unwrap(), every.confirmed_moment().unwrap());
        assert_eq!(one.0, other.0, "{at}");
        if frame % 16 == 0 {
            assert!(game.moment_to_join(one.1) == whole.moment_to_join(other.1), "{at}: a joiner's bytes");
        }
        let marked = |rollback: &Rollback| rollback.marked(one.0 / 50 * 50).map(frost_core::World::checksum);
        assert_eq!(marked(some), marked(every), "{at}");
        for (step, kept) in some.moments() {
            let (_, other) = every.moments().find(|(at, _)| at == step).unwrap();
            assert_eq!(kept.checksum(), other.checksum(), "{at}: the moment after step {step}");
        }
        left_out += (every.moments().count() - some.moments().count()) as u64;
        frame += 1;
        assert!(frame < steps * 4 + 100, "{name}: never confirmed every step");
    }
    assert_eq!(played[0].1.sums(), truth.sums, "{name}: the game that had the inputs from the start");
    (played.map(|(_, rollback)| rollback.counters().replayed), left_out)
}

/// Every input late by one number of frames, so nearly every frame has a wrong guess.
#[test]
fn wrong_guesses_in_a_row_come_to_the_game_that_keeps_every_moment() {
    let depths: [Late; 4] = [|_, _| 2, |_, _| 4, |_, _| 7, |_, _| 15];
    for (seed, late) in (20..).zip(depths) {
        let (_, left_out) = both("duel", 240, 16, seed, First::Late, late);
        // Two steps back there is none to leave out: one is certain, the other the first guess.
        assert_eq!(left_out > 0, seed != 20, "{left_out} moments left out, seed {seed}");
    }
    both("pong", 400, 8, 24, First::Late, |_, _| 7);
    both("wheels", 120, 8, 25, First::Late, |_, _| 7);
}

/// A slow machine gives its own inputs ahead of the steps it plays (`net/relay/afford.rs`):
/// they are there when a step is first played, and only the others' are guessed.
#[test]
fn inputs_given_ahead_come_to_the_game_that_keeps_every_moment() {
    for (seed, ahead) in (40..).zip([1, 2, 4]) {
        let (_, left_out) = both("duel", 360, 12, seed, First::Ahead(ahead), |_, dice| 5 + dice.below(4));
        assert!(left_out > 0, "no moment was left out {ahead} steps ahead");
        both(
            "pong",
            360,
            12,
            seed,
            First::Ahead(ahead),
            |step, dice| if step % 90 < 45 { 8 } else { dice.below(3) },
        );
    }
}

/// A relay hands a player's own input back after the others' have come: the steps between are
/// certain but for that. Their moments are kept, so hardly a step is played again that would
/// not be where every moment is kept.
#[test]
fn a_players_own_input_on_its_way_back_plays_little_more_again() {
    let paces: [Late; 5] = [|_, _| 3, |_, _| 5, |_, _| 8, |_, _| 12, |step, _| 9 - step % 4];
    let (mut again, mut less) = ([0, 0], 0);
    for (seed, late) in (50..).zip(paces) {
        let (played, left_out) = both("duel", 360, 16, seed, First::Told, late);
        less += left_out;
        again = [again[0] + played[0], again[1] + played[1]];
    }
    assert!(less > 0, "no moment was left out");
    assert!(again[0] * 20 < again[1] * 21, "more than one step in twenty more: {again:?}");
}

/// Bursts that confirm many steps at once, and inputs that come late, then on time: the
/// guesses of a held key are right for a while, and a step is confirmed whose moment was not
/// kept while it was played over.
#[test]
fn a_moment_that_was_left_out_is_there_when_it_is_asked_for() {
    let paces: [Late; 3] = [
        |step, _| 12 - step % 4,
        |step, dice| if step % 60 < 30 { 9 } else { dice.below(3) },
        |_, dice| dice.below(16),
    ];
    let (mut again, mut less) = ([0, 0], 0);
    for (seed, late) in (30..).zip(paces) {
        for name in ["duel", "arena", "pong"] {
            let (played, left_out) = both(name, 480, 16, seed, First::Late, late);
            less += left_out;
            again = [again[0] + played[0], again[1] + played[1]];
        }
    }
    assert!(less > 0, "no moment was left out");
    assert!(again[0] > again[1], "no step was played once more for its moment: {again:?}");
    println!("played again: {} steps, and {} where every moment is kept", again[0], again[1]);
}

/// A shipped game's window sums only the steps whose checksums are compared, and they are the
/// ones every step has.
#[test]
fn only_the_steps_that_are_compared_are_summed_where_nobody_asks_for_the_others() {
    let mut dice = Dice(60);
    let truth = truth_held("duel", 90, &mut dice, 20);
    let mut game = fixture("duel");
    let mut rollback = Rollback::new(&game, 8).unwrap();
    rollback.mark_every(30);
    rollback.sum_compared();
    for (step, inputs) in (1..).zip(&truth.inputs) {
        for (player, values) in (0..).zip(inputs) {
            rollback.give(step, PlayerId(player), &said(values)).unwrap();
        }
        rollback.advance(&mut game).unwrap();
    }
    for (step, sum) in (1..=90).zip(&truth.sums) {
        assert_eq!(rollback.sum(step), (step % 30 == 0).then_some(*sum), "step {step}");
    }
}
