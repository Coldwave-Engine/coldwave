//! The rollback core held to the game that had the right inputs from the start.

use std::path::Path;

use frost_core::{PlayerId, SoundRequest};

use super::Rollback;

mod at_once;
mod checked;
mod eyes;
mod gone;
mod inputs;
mod join;
mod looked;
pub(super) mod loss;
mod menu;
mod moment;
mod passed_over;
mod scale;
mod seen;
mod version;
use crate::session::Session;

fn fixture(name: &str) -> Session {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml");
    Session::load(&file).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The game played on its recording: each step's input, player by player, the checksum
/// after it and the sounds it asked for.
struct Truth {
    inputs: Vec<Vec<Vec<f32>>>,
    sums: Vec<u64>,
    sounds: Vec<String>,
}

/// A player's step as a peer says it: its actions' values, and no pointer held.
fn said(values: &[f32]) -> Vec<f32> {
    [values, &[0.0]].concat()
}

/// The game played with inputs made by dice: each player's every action held at -1, 0
/// or 1 for 1 to 20 steps at a time.
fn truth(name: &str, steps: u64, dice: &mut Dice) -> Truth {
    truth_held(name, steps, dice, 20)
}

/// The same with each value held for at most `most` steps.
fn truth_held(name: &str, steps: u64, dice: &mut Dice, most: u64) -> Truth {
    let mut game = fixture(name);
    let (players, actions) = (game.game.players, game.game.map.len());
    let mut values = vec![vec![0.0_f32; actions]; usize::from(players)];
    let mut until = vec![vec![0_u64; actions]; usize::from(players)];
    let (mut inputs, mut sums) = (Vec::new(), Vec::new());
    for step in 0..steps {
        for p in 0..usize::from(players) {
            for a in 0..actions {
                if until[p][a] <= step {
                    values[p][a] = dice.below(3) as f32 - 1.0;
                    until[p][a] = step + 1 + dice.below(most);
                }
            }
            game.game.input.set_player(PlayerId(p as u8), &values[p]);
        }
        game.step().unwrap();
        inputs.push(values.clone());
        sums.push(game.checksum());
    }
    Truth { inputs, sums, sounds: played(&game) }
}

/// The names of the sounds a session played once, in order.
fn played(game: &Session) -> Vec<String> {
    game.sound_requests()
        .iter()
        .filter_map(|(_, request)| match request {
            SoundRequest::Play { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect()
}

/// A seeded xorshift.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Plays `steps` of the game through a rollback of `window` steps whose players' real
/// inputs (made by dice) each arrive 0 to `window - 1` frames late (seeded, player 0 of `local` on
/// time), and requires the checksum of every confirmed step to be the one of the game
/// that had the right inputs from the start.
fn held_to_the_truth(
    name: &str,
    steps: u64,
    window: u64,
    local: bool,
    seed: u64,
) -> (Session, super::Counters, Truth) {
    let mut dice = Dice(seed);
    let truth = truth(name, steps, &mut dice);
    let mut game = fixture(name);
    let mut rollback = Rollback::new(&game, window).unwrap();
    let players = truth.inputs[0].len();
    // When each player's input of each step arrives, in frames.
    let arrives: Vec<Vec<u64>> = (0..steps)
        .map(|step| {
            (0..players).map(|p| if local && p == 0 { step } else { step + dice.below(window) }).collect()
        })
        .collect();
    let mut frame = 0;
    while rollback.confirmed() < steps {
        for (step, when) in arrives.iter().enumerate() {
            for (p, at) in when.iter().enumerate() {
                if *at == frame {
                    rollback.give(step as u64 + 1, PlayerId(p as u8), &said(&truth.inputs[step][p])).unwrap();
                }
            }
        }
        // A step not confirmed yet played again at random, as a correction that
        // happens to equal what was played makes no rollback: a game with no input
        // (wheels) is put back and played again too.
        if rollback.played() > rollback.confirmed() && dice.below(4) == 0 {
            let span = rollback.played() - rollback.confirmed();
            rollback.again_from(rollback.confirmed() + 1 + dice.below(span));
        }
        if rollback.played() < steps {
            rollback.advance(&mut game).unwrap();
        } else {
            rollback.settle(&mut game).unwrap();
        }
        frame += 1;
        assert!(frame < steps * 4 + 100, "{name}: never confirmed every step");
    }
    let parted = rollback.sums().iter().zip(&truth.sums).position(|(one, other)| one != other);
    assert_eq!(parted, None, "{name}: the first confirmed step whose checksum is not the truth's (from 0)");
    assert_eq!(rollback.sums().len() as u64, steps);
    assert_eq!(game.checksum(), truth.sums[steps as usize - 1], "{name}: where it stands");
    let counters = rollback.counters().clone();
    (game, counters, truth)
}

#[test]
fn inputs_corrected_inside_the_window_come_to_the_game_that_had_them_from_the_start() {
    for (name, steps, seed) in [("2d", 150, 1), ("arena", 1200, 2), ("wheels", 600, 3), ("pong", 900, 4)] {
        let (_, counters, _) = held_to_the_truth(name, steps, 8, false, seed);
        assert!(counters.rollbacks > 0, "{name}: never put back: {counters:?}");
        assert!(counters.deepest <= 8, "{name}: {counters:?}");
        println!("{name}: {counters:?}");
    }
}

#[test]
fn a_window_of_one_and_one_of_sixteen_hold_too() {
    held_to_the_truth("pong", 400, 1, true, 5);
    held_to_the_truth("pong", 400, 16, true, 6);
}

/// Every sound the right game played was heard; one asked for only in a mispredicted
/// step is let finish and never played twice; one the correction asks for is played
/// once, late.
#[test]
fn a_sound_is_heard_once_whether_a_step_is_played_again_or_not() {
    // Vigil's hits, shots and pickups move with the player, whose input comes late.
    let (game, counters, truth) = held_to_the_truth("arena", 1200, 8, false, 7);
    let heard = played(&game);
    let count = |list: &[String], name: &str| list.iter().filter(|one| *one == name).count();
    for name in &truth.sounds {
        assert!(
            count(&heard, name) >= count(&truth.sounds, name),
            "{name}: every sound of the right game is heard"
        );
    }
    let extra = heard.len() as u64 - truth.sounds.len() as u64;
    assert!(extra <= counters.stray_sounds, "{extra} heard more than the right game, {counters:?}");
    assert!(counters.late_sounds > 0 && counters.stray_sounds > 0, "{counters:?}");
}

/// A haptic a step asked for is the same one when the step is played again: no second buzz.
#[test]
fn a_haptic_is_asked_of_the_hand_once_whether_its_step_is_played_again_or_not() {
    // The fixture asks for each kind in its turn; the made input touches SUCCESS alone.
    let (game, counters, _) = held_to_the_truth("haptics", 370, 8, false, 9);
    assert!(counters.rollbacks > 50, "{counters:?}");
    let [light, medium, heavy, _, warning, error] = game.haptics_made();
    assert_eq!([light, medium, heavy, warning, error], [1; 5]);
}

#[test]
fn a_window_out_of_range_and_an_input_that_cannot_be_taken_are_refused() {
    let game = fixture("pong");
    assert_eq!(Rollback::new(&game, 0).err().map(|error| error.code()), Some("E0544"));
    assert_eq!(Rollback::new(&game, 17).err().map(|error| error.code()), Some("E0544"));
    let mut rollback = Rollback::new(&game, 8).unwrap();
    assert_eq!(rollback.give(1, PlayerId(2), &[0.0, 0.0]).unwrap_err().code(), "E0547");
    assert_eq!(rollback.give(1, PlayerId(0), &[0.0, 1.0, 0.0]).unwrap_err().code(), "E0547");
    assert_eq!(rollback.give(700, PlayerId(0), &[0.0, 0.0]).unwrap_err().code(), "E0547");
}

#[test]
#[ignore = "a measurement: cargo test --release -p frost_remote --lib net::tests -- --ignored --nocapture"]
fn what_a_frame_of_rollback_costs() {
    for (name, steps) in [("2d", 150), ("arena", 3732), ("wheels", 600), ("physics", 900)] {
        let start = std::time::Instant::now();
        let (_, counters, _) = held_to_the_truth(name, steps, 8, false, 9);
        let took = start.elapsed().as_secs_f64() * 1e6 / steps as f64;
        println!("{name}: {took:.0} us a step played through the rollback, all told; {counters:?}");
    }
}
