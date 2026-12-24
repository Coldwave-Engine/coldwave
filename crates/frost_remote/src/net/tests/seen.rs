//! What one player sees of a fight in a full room, held to what is true. One fight is played
//! with every input in time; then again as each player's machine has it: the others' inputs come
//! late by the line, a lost one holds up those behind it, and a frame is as long as the steps
//! played in it. The game is the same either way, so shots and hits are too; what differs is
//! what the shooter was shown. No clock is read: it comes to the same numbers on every machine.

use frost_core::{PlayerId, Value};

use super::{fixture, Dice, Rollback};
use crate::net::rollback::{put_row, AWAY};
use crate::session::Session;

/// The people in the room of sixteen, and the numbers of the actions they use.
const PEOPLE: usize = 8;
const MOVE_X: usize = 0;
const MOVE_Z: usize = 1;
const LOOK_X: usize = 2;
const FIRE: usize = 5;
/// A step's time, and what a frame costs beside its steps, in milliseconds.
const STEP: f64 = 1000.0 / 60.0;
const DRAWN: f64 = 3.5;

/// A runner: where it is, how it is turned, its hits.
#[derive(Clone, Copy, PartialEq)]
struct Runner {
    at: [f32; 3],
    yaw: f32,
    hits: f32,
}

/// Every runner, by its player.
fn runners(game: &Session) -> Vec<Runner> {
    let world = &game.game.world;
    let (runner, place) = (world.component("Runner").unwrap(), world.component("Transform").unwrap());
    let read = |one, part, field: &str| match world.get(one, part, field) {
        Ok(Value::F32(value)) => value,
        Ok(Value::I32(value)) => value as f32,
        other => panic!("{field}: {other:?}"),
    };
    let mut all: Vec<_> = world
        .entities(runner)
        .map(|one| {
            let at = ["x", "y", "z"].map(|axis| read(one, place, axis));
            (
                read(one, runner, "player"),
                Runner { at, yaw: read(one, runner, "yaw"), hits: read(one, runner, "hits") },
            )
        })
        .collect();
    all.sort_by(|(one, _), (other, _)| one.total_cmp(other));
    all.into_iter().map(|(_, runner)| runner).collect()
}

/// The nearest other runner, and how many degrees `me` has to turn to face it.
fn nearest(all: &[Runner], me: usize) -> (usize, f32) {
    let from = all[me];
    let off = |to: &Runner| (to.at[0] - from.at[0], to.at[2] - from.at[2]);
    let far = |one: &usize| off(&all[*one]).0.hypot(off(&all[*one]).1);
    let mark = (0..all.len()).filter(|one| *one != me).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap();
    let (x, z) = off(&all[mark]);
    let turn = (-x).atan2(-z).to_degrees() - from.yaw;
    (mark, (turn + 540.0).rem_euclid(360.0) - 180.0)
}

/// The fight as it is: each step's inputs, the runners after it, and its checksum.
struct Fight {
    inputs: Vec<Vec<Vec<f32>>>,
    runners: Vec<Vec<Runner>>,
    sums: Vec<u64>,
}

/// People who run about, turn to whoever is nearest with a hand that is never still, and fire
/// while they are nearly on them.
fn fight(steps: usize) -> Fight {
    let (mut game, mut dice) = (fixture("sixteen"), Dice(91));
    let (players, actions) = (usize::from(game.game.players), game.game.map.len());
    // Each person's hand; the last value is whether it holds the pointer, which it does not.
    let mut hands = vec![vec![0.0_f32; actions + 1]; PEOPLE];
    let nobody = vec![AWAY; actions + 1];
    for seat in 0..players {
        game.game.input.set_person(PlayerId(seat as u8), seat < PEOPLE);
    }
    let mut fight = Fight { inputs: Vec::new(), runners: Vec::new(), sums: Vec::new() };
    for step in 0..steps {
        for (me, hand) in hands.iter_mut().enumerate() {
            if dice.below(20) == 0 {
                hand[MOVE_X] = dice.below(3) as f32 - 1.0;
                hand[MOVE_Z] = dice.below(3) as f32 - 1.0;
            }
            if let Some(all) = fight.runners.last() {
                let (_, turn) = nearest(all, me);
                hand[LOOK_X] = (-turn).clamp(-9.0, 9.0).round() + dice.below(5) as f32 - 2.0;
                hand[FIRE] = f32::from(u8::from(turn.abs() < 12.0));
            }
        }
        for (player, hand) in hands.iter().enumerate() {
            put_row(&mut game.game.input, PlayerId(player as u8), hand);
        }
        game.step().unwrap_or_else(|error| panic!("step {step}: {error}"));
        fight.inputs.push(hands.iter().cloned().chain(vec![nobody.clone(); players - PEOPLE]).collect());
        fight.runners.push(runners(&game));
        fight.sums.push(game.checksum());
    }
    fight
}

/// The way to a player's machine and what that machine is.
#[derive(Clone, Copy)]
struct Seat {
    /// Milliseconds from any player to the relay, or back.
    way: f64,
    /// Lost, of a thousand.
    lost: u64,
    /// Milliseconds a step takes to play.
    step: f64,
    /// How many steps ahead every input is given (`net.delay`).
    ahead: u64,
}

/// What the seats of a fight were shown.
#[derive(Default)]
struct Seen {
    shots: u32,
    hits: u32,
    /// Own hits that were shown and then were none.
    taken_back: u32,
    /// Shots whose mark was drawn over 0.3 m from where it was.
    off: u32,
    /// Milliseconds each frame took.
    frames: Vec<f64>,
    /// Steps played again.
    again: u64,
}

impl Seen {
    fn frame(&self, part: f64) -> f64 {
        let mut frames = self.frames.clone();
        frames.sort_by(f64::total_cmp);
        frames[(part * (frames.len() - 1) as f64) as usize]
    }
}

/// Plays the fight as the machine of player `me` has it, and adds what it was shown.
fn watch(fight: &Fight, me: usize, seat: Seat, seen: &mut Seen) {
    let steps = fight.inputs.len();
    let (mut game, mut dice) = (fixture("sixteen"), Dice(me as u64 + 7));
    let mut rollback = Rollback::new(&game, 12).unwrap();
    // When each player's input of each step comes.
    let mut comes = vec![vec![f64::MIN; steps]; PEOPLE];
    for (player, row) in comes.iter_mut().enumerate() {
        if player == me {
            continue;
        }
        let mut before = f64::MIN;
        for (step, at) in row.iter_mut().enumerate() {
            let lost = if dice.below(1000) < seat.lost { (2.0 * seat.way).min(100.0) } else { 0.0 };
            let given = (step as f64 - seat.ahead as f64) * STEP;
            before = before.max(given + 2.0 * seat.way + dice.below(5) as f64 + lost);
            *at = before;
        }
    }
    let mut next = vec![0; fight.inputs[0].len()];
    let (mut now, mut hit) = (0.0, 0.0);
    while rollback.confirmed() < steps as u64 {
        for (player, next) in next.iter_mut().enumerate() {
            let ahead = (rollback.played() + rollback.window()).min(steps as u64) as usize;
            while *next < ahead && comes.get(player).is_none_or(|row| row[*next] <= now) {
                rollback
                    .give(*next as u64 + 1, PlayerId(player as u8), &fight.inputs[*next][player])
                    .unwrap();
                *next += 1;
            }
        }
        let before = rollback.counters().clone();
        let owed = ((now / STEP) as u64 + 1).min(steps as u64).saturating_sub(rollback.played()).min(8);
        if owed == 0 {
            rollback.settle(&mut game).unwrap();
        }
        for _ in 0..owed {
            let step = rollback.played() as usize;
            if !rollback.advance(&mut game).unwrap() {
                break;
            }
            let (truth, shown) = (&fight.runners[step], runners(&game));
            // The script fires at every sixth step.
            if (step + 1).is_multiple_of(6) && fight.inputs[step][me][FIRE] > 0.0 {
                let mark = nearest(truth, me).0;
                let far = |axis: usize| shown[mark].at[axis] - truth[mark].at[axis];
                seen.shots += 1;
                seen.off += u32::from(far(0).hypot(far(1)).hypot(far(2)) > 0.3);
            }
        }
        // What the frame shows, after all of its steps.
        let hits = runners(&game)[me].hits;
        seen.taken_back += (hit - hits).max(0.0) as u32;
        hit = hits;
        let played = rollback.counters();
        let again = played.replayed - before.replayed;
        let frame = (played.steps - before.steps + again) as f64 * seat.step + DRAWN;
        seen.again += again;
        seen.frames.push(frame);
        now = ((now + frame) / STEP).ceil() * STEP;
    }
    seen.hits += fight.runners[steps - 1][me].hits as u32;
    let parted = rollback.sums().iter().zip(&fight.sums).position(|(one, other)| one != other);
    assert_eq!(parted, None, "the step player {me}'s game went another way at");
    assert_eq!(game.checksum(), fight.sums[steps - 1], "player {me}");
}

/// Near the relay nothing a player was shown is taken back, and whoever gives its inputs as far
/// ahead as the way is long plays nothing again.
#[test]
fn a_shooter_is_shown_what_is_true() {
    let fight = fight(600);
    let near = Seat { way: 10.0, lost: 0, step: 1.0, ahead: 0 };
    let watched = |seat| {
        let mut seen = Seen::default();
        watch(&fight, 0, seat, &mut seen);
        seen
    };
    let seen = watched(near);
    assert!(seen.shots > 10 && seen.hits > 5, "{} shots, {} hits", seen.shots, seen.hits);
    assert!(seen.again > 0, "others' aim came late");
    assert_eq!((seen.taken_back, seen.off), (0, 0));
    let seen = watched(Seat { ahead: 2, ..near });
    assert_eq!(seen.again, 0, "everything was here in time");
}

/// The table: `cargo test -p frost_remote --lib seen::table -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, minutes long"]
fn table() {
    let fight = fight(6000);
    println!("way lost step ahead | shots hits taken-back off | frame p50 p95 | again a frame");
    for (way, lost) in [(40.0, 10), (100.0, 20)] {
        for ahead in [0, 1, 2, 3, 4, 6] {
            let (seat, mut seen) = (Seat { way, lost, step: 2.3, ahead }, Seen::default());
            [0, 2, 5].iter().for_each(|me| watch(&fight, *me, seat, &mut seen));
            println!(
                "{way} {lost} {} {ahead} | {} {} {} {} | {:.1} {:.1} | {:.1}",
                seat.step,
                seen.shots,
                seen.hits,
                seen.taken_back,
                seen.off,
                seen.frame(0.5),
                seen.frame(0.95),
                seen.again as f64 / seen.frames.len() as f64
            );
        }
    }
}
