//! Real input must replace a prediction bit for bit, including the sign of zero.

use std::path::Path;

use frost_core::PlayerId;

use crate::{Rollback, Session};

fn game() -> Session {
    let files = [
        ("game.toml", "scene = 'scene.toml'\nscripts = ['main.luau']\n[input]\nplayers = 2\nactions = ['move']"),
        ("scene.toml", ""),
        ("main.luau", "state.negative = 0\nfunction step(dt)\n if 1 / input.get('move', 1) < 0 then state.negative += 1 end\nend"),
    ];
    Session::from_files(Path::new("game.toml"), files.map(|(name, text)| (name.to_owned(), text.to_owned())))
        .unwrap()
}

#[test]
fn correcting_the_sign_of_zero_replays_every_affected_step() {
    for (predicted, actual) in [(0.0_f32, -0.0_f32), (-0.0, 0.0)] {
        let (mut late, mut truth) = (game(), game());
        let mut rollback = Rollback::new(&late, 8).unwrap();
        // Start from a confirmed input of either sign, then predict three steps of it.
        for player in [PlayerId(0), PlayerId(1)] {
            rollback.give(1, player, &[predicted, 0.0]).unwrap();
            truth.game.input.set_player(player, &[predicted]);
        }
        rollback.advance(&mut late).unwrap();
        truth.step().unwrap();
        let mut sums = vec![truth.checksum()];
        for step in 2..=4 {
            rollback.give(step, PlayerId(0), &[0.0, 0.0]).unwrap();
            rollback.advance(&mut late).unwrap();
            truth.game.input.set_player(PlayerId(0), &[0.0]);
            truth.game.input.set_player(PlayerId(1), &[actual]);
            truth.step().unwrap();
            sums.push(truth.checksum());
        }
        for step in 2..=4 {
            rollback.give(step, PlayerId(1), &[actual, 0.0]).unwrap();
        }
        rollback.settle(&mut late).unwrap();
        assert_eq!(rollback.sums(), sums, "every confirmed world must use the real input's sign");
        assert_eq!(late.checksum(), truth.checksum());
        assert_eq!(rollback.counters().rollbacks, 1);
        assert_eq!(rollback.counters().replayed, 3);
        assert_eq!(late.game.played.player(PlayerId(1))[0].to_bits(), actual.to_bits());
    }
}

#[test]
fn a_recording_keeps_each_players_zero_sign_through_compression_and_text() {
    let mut original = game();
    let inputs = [[0.0_f32, 0.0_f32], [-0.0, 0.0], [-0.0, -0.0], [0.0, -0.0], [0.0, -0.0]];
    let mut sums = Vec::new();
    for values in inputs {
        for (player, value) in values.into_iter().enumerate() {
            original.game.input.set_player(PlayerId(player as u8), &[value]);
        }
        original.step().unwrap();
        sums.push(original.checksum());
    }
    assert_eq!(original.game.history.len(), 4, "only bit-identical frames may share a run");
    let mut replay = game();
    replay.play_recording(Path::new("run.toml"), &original.recording()).unwrap();
    for (step, values) in inputs.iter().enumerate() {
        replay.step_recorded().unwrap();
        for (player, value) in values.iter().enumerate() {
            assert_eq!(
                replay.game.played.player(PlayerId(player as u8))[0].to_bits(),
                value.to_bits(),
                "player {player}, step {}: {}",
                step + 1,
                original.recording()
            );
        }
        assert_eq!(replay.checksum(), sums[step]);
    }
}

#[test]
fn a_full_window_stalls_until_the_missing_input_arrives_and_duplicates_change_nothing() {
    let (mut late, mut truth) = (game(), game());
    let mut rollback = Rollback::new(&late, 2).unwrap();
    for step in 1..=2 {
        rollback.give(step, PlayerId(0), &[0.0, 0.0]).unwrap();
        assert!(rollback.advance(&mut late).unwrap());
    }
    let before = late.moment();
    for _ in 0..3 {
        assert!(!rollback.advance(&mut late).unwrap());
        assert_eq!(late.moment(), before, "waiting must not advance or change the game");
    }
    assert_eq!((rollback.played(), rollback.confirmed()), (2, 0));
    assert_eq!(rollback.counters().stalls, 3);
    // The second step arrives first. Acknowledgements must stop at the gap.
    rollback.give(2, PlayerId(1), &[-1.0, 0.0]).unwrap();
    assert_eq!(rollback.given_through(PlayerId(1)), 0);
    rollback.give(2, PlayerId(1), &[1.0, 0.0]).unwrap();
    assert_eq!(rollback.given(2, PlayerId(1)), Some([-1.0, 0.0].as_slice()), "the first real input wins");
    rollback.settle(&mut late).unwrap();
    assert_eq!(rollback.confirmed(), 0);
    rollback.give(1, PlayerId(1), &[-1.0, 0.0]).unwrap();
    assert_eq!(rollback.given_through(PlayerId(1)), 2);
    rollback.settle(&mut late).unwrap();
    truth.game.input.set_player(PlayerId(1), &[-1.0]);
    for step in 1..=2 {
        truth.step().unwrap();
        assert_eq!(rollback.sum(step), Some(truth.checksum()));
    }
    let before = late.moment();
    let sums = rollback.sums().to_vec();
    let corrections = rollback.counters().rollbacks;
    rollback.give(1, PlayerId(1), &[1.0, 0.0]).unwrap();
    rollback.give(2, PlayerId(1), &[1.0, 0.0]).unwrap();
    rollback.settle(&mut late).unwrap();
    assert_eq!(late.moment(), before, "confirmed input must never be rewritten");
    assert_eq!(rollback.sums(), sums);
    assert_eq!(rollback.counters().rollbacks, corrections);
    assert!(rollback.advance(&mut late).unwrap(), "confirmation frees the window");
}

#[test]
fn rollback_from_a_loaded_moment_keeps_checksums_and_logged_inputs_at_their_real_steps() {
    let mut truth = game();
    for _ in 0..12 {
        truth.step().unwrap();
    }
    let mut late = game();
    late.put_moment(&truth.moment()).unwrap();
    let mut rollback = Rollback::new(&late, 2).unwrap();
    rollback.log_inputs(true);
    rollback.keep_confirmed();
    assert_eq!((rollback.played(), rollback.confirmed()), (12, 12));
    for step in 13..=16 {
        rollback.give(step, PlayerId(0), &[0.0, 0.0]).unwrap();
        rollback.advance(&mut late).unwrap();
        rollback.give(step, PlayerId(1), &[-1.0, 0.0]).unwrap();
        rollback.settle(&mut late).unwrap();
        truth.game.input.set_player(PlayerId(1), &[-1.0]);
        truth.step().unwrap();
        assert_eq!(rollback.sum(step), Some(truth.checksum()));
        assert_eq!(rollback.input_of(step, PlayerId(1)), Some([-1.0, 0.0].as_slice()));
        let confirmed = rollback.take_confirmed();
        assert_eq!(confirmed.len(), 1);
        assert_eq!(confirmed[0].0, step);
        assert_eq!(confirmed[0].1.checksum(), truth.checksum());
        assert!(rollback.take_confirmed().is_empty(), "each confirmed world is delivered once");
        assert_eq!(rollback.confirmed_moment().unwrap().0, step);
    }
    assert_eq!(rollback.sum(12), None);
    assert_eq!(rollback.sum(17), None);
    assert_eq!(rollback.sums().len(), 4);
    assert_eq!(rollback.input_of(12, PlayerId(1)), None);
    rollback.log_inputs(false);
    assert_eq!(rollback.input_of(16, PlayerId(1)), None);
}

#[test]
fn non_finite_peer_input_is_refused_and_the_accepted_recording_round_trips() {
    let mut session = game();
    let mut rollback = Rollback::new(&session, 8).unwrap();
    for bits in [0x7fc00000, 0xffc00001, 0x7f800000, 0xff800000] {
        let error = rollback
            .give(1, PlayerId(1), &[f32::from_bits(bits), 0.0])
            .expect_err("non-finite input must not enter the recording");
        assert_eq!(error.code(), "E0547");
        assert!(error.to_string().contains("finite"));
        assert!(rollback.given(1, PlayerId(1)).is_none());
    }
    for (index, value) in [0.0_f32, -0.0, 1.0, -1.0, f32::MIN_POSITIVE].into_iter().enumerate() {
        let step = index as u64 + 1;
        rollback.give(step, PlayerId(0), &[0.0, 0.0]).unwrap();
        rollback.give(step, PlayerId(1), &[value, 0.0]).unwrap();
        rollback.advance(&mut session).unwrap();
    }
    let mut replay = game();
    replay.play_recording(Path::new("run.toml"), &session.recording()).unwrap();
    for _ in 0..5 {
        replay.step_recorded().unwrap();
    }
    assert_eq!(session.checksum(), replay.checksum());
}

#[test]
fn session_record_keeps_both_transitions_between_signed_zero() {
    let mut session = game();
    let (mut record, _) = crate::Record::begin(&session, 60);
    for value in [-0.0_f32, 0.0] {
        session.game.input.set_player(PlayerId(1), &[value]);
        session.step().unwrap();
        let text = record.step(&session);
        let inputs: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .filter(|line: &serde_json::Value| line["k"] == "input")
            .collect();
        assert_eq!(inputs.len(), 1, "{text}");
        assert_eq!((inputs[0]["value"].as_f64().unwrap() as f32).to_bits(), value.to_bits());
        assert_eq!(inputs[0]["player"], 1);
    }
}

/// A seat found to have no person after its steps were guessed: they are played again, and
/// the game's own bot plays them, on this machine as on one that knew it all along; and the
/// recording of it, read back, replays the same.
#[test]
fn a_seat_nobody_plays_is_the_games_own_to_play() {
    let game = || {
        let files = [
            ("game.toml", "scene = 'scene.toml'\nscripts = ['main.luau']\n[input]\nplayers = 2\nactions = ['move']"),
            ("scene.toml", ""),
            ("main.luau", "state.bot = 0\nfunction step(dt)\n if not input.person(1) then state.bot += 1 end\n assert(input.person(1) or input.get('move', 1) == 0)\nend"),
        ];
        let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
        Session::from_files(Path::new("game.toml"), files).unwrap()
    };
    let nobody = [super::super::rollback::AWAY; 2];
    let played = |told_late: bool| {
        let mut session = game();
        let mut rollback = Rollback::new(&session, 8).unwrap();
        let theirs = |step: u64| if (3..=5).contains(&step) { nobody } else { [1.0, 0.0] };
        for step in 1..=8 {
            rollback.give(step, PlayerId(0), &[0.5, 0.0]).unwrap();
            if !told_late {
                rollback.give(step, PlayerId(1), &theirs(step)).unwrap();
            }
            assert!(rollback.advance(&mut session).unwrap());
        }
        for step in 1..=8 {
            rollback.give(step, PlayerId(1), &theirs(step)).unwrap();
        }
        rollback.settle(&mut session).unwrap();
        assert_eq!(rollback.confirmed(), 8);
        (rollback.sums().to_vec(), session)
    };
    let ((knew, session), (guessed, _)) = (played(false), played(true));
    assert_eq!(knew, guessed);
    let text = session.recording();
    let said = "{ player = { id = 1, device = \"keys\", person = true }, steps = 2, move = 1 }";
    assert!(text.contains(said) && text.contains("{ player = 1, steps = 3 }"), "{text}");
    let mut replay = game();
    replay.play_recording(Path::new("run.toml"), &text).unwrap();
    for sum in knew {
        replay.step_recorded().unwrap();
        assert_eq!(replay.checksum(), sum);
    }
}
