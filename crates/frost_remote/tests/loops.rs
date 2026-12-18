//! Loop output is replayable without a device and independent of the world checksum.
use frost_core::SoundRequest;
use frost_remote::Session;
use std::path::Path;
fn game() -> Session {
    Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/loops/game.toml")).unwrap()
}
#[test]
fn three_loops_crossfade_and_stop_with_the_scene() {
    let mut session = game();
    session.tape_sound();
    for _ in 0..240 {
        session.step_recorded().unwrap();
    }
    assert!(session.taped_peak().unwrap() < 1.0);
    assert!(session.taped_peak().unwrap() > 0.01);
    assert!(session.sound_requests().iter().any(|(_, r)| matches!(r, SoundRequest::StopLoops)));
    let file = session.taped_sound().unwrap();
    assert!(file[file.len() - 3200..].iter().all(|n| *n == 0), "scene loops and the music have stopped");
}
#[test]
fn restore_after_the_request_log_wraps_recovers_the_exact_loop_samples() {
    // Music deliberately absent: its established restore contract restarts its track.
    let project = b"scene='s.toml'\nscripts=['s.luau']\nsounds=['a.wav']\n";
    let source = br#"function step(dt)
        state.n = (state.n or 0) + 1
        state.h = state.h or sound.loop('a.wav', {pitch=1.13})
        state.h:set{volume=0.1+(state.n%9)/20, pitch=0.3+(state.n%19)/10}
    end"#;
    let mut session = Session::from_files(
        Path::new("game.toml"),
        vec![
            ("game.toml".into(), project.to_vec()),
            ("s.toml".into(), Vec::new()),
            ("s.luau".into(), source.to_vec()),
            ("a.wav".into(), include_bytes!("../../../fixtures/loops/mid.wav").to_vec()),
        ],
    )
    .unwrap();
    session.tape_sound();
    for _ in 0..300 {
        session.step().unwrap();
    }
    let (id, _) = session.snapshot().unwrap();
    let before = session.taped_sound().unwrap().len();
    for _ in 0..20 {
        session.step().unwrap();
    }
    let first = session.taped_sound().unwrap()[before..].to_vec();
    let sum = session.checksum();
    session.restore(id).unwrap();
    let before = session.taped_sound().unwrap().len();
    for _ in 0..20 {
        session.step().unwrap();
    }
    assert_eq!(session.checksum(), sum);
    assert_eq!(session.taped_sound().unwrap()[before..], first);
}

/// A game of one sound, `mid.wav` (a tenth of a second), and one script.
fn one_sound(source: &str) -> Session {
    let project = b"scene='s.toml'\nscripts=['s.luau']\nsounds=['a.wav']\n";
    let mut session = Session::from_files(
        Path::new("game.toml"),
        vec![
            ("game.toml".into(), project.to_vec()),
            ("s.toml".into(), Vec::new()),
            ("s.luau".into(), source.as_bytes().to_vec()),
            ("a.wav".into(), include_bytes!("../../../fixtures/loops/mid.wav").to_vec()),
        ],
    )
    .unwrap();
    session.tape_sound();
    session
}
/// The tape of `steps` more steps: 3,200 bytes each.
fn taped(session: &mut Session, steps: usize) -> Vec<u8> {
    let before = session.taped_sound().unwrap().len();
    for _ in 0..steps {
        session.step().unwrap();
    }
    session.taped_sound().unwrap()[before..].to_vec()
}
#[test]
fn a_sound_with_a_handle_heard_once_is_the_sound_played_once_and_can_be_cut_off() {
    let step = |call: &str| {
        format!("function step(dt)\n state.n = (state.n or 0) + 1\n if state.n == 2 then {call} end\n if state.n == 4 and state.h then state.h:stop() end\nend")
    };
    let played = taped(&mut one_sound(&step("sound.play('a.wav', {volume=0.5, pitch=0.5})")), 20);
    let once =
        taped(&mut one_sound(&step("local h = sound.loop('a.wav', {times=1, volume=0.5, pitch=0.5})")), 20);
    assert!(played == once, "a loop heard once is the samples of the sound played once");
    // Half speed: it is heard for 12 steps from the second, and no longer.
    assert!(played[3200 * 12..3200 * 13].iter().any(|n| *n != 0));
    assert!(played[3200 * 13..].iter().all(|n| *n == 0));
    // Kept and stopped in step 4, it is cut off there: two steps of it and no more.
    let cut =
        taped(&mut one_sound(&step("state.h = sound.loop('a.wav', {times=1, volume=0.5, pitch=0.5})")), 20);
    assert!(cut[..3200 * 3] == once[..3200 * 3]);
    assert!(cut[3200 * 3..].iter().all(|n| *n == 0));
}
#[test]
fn a_restore_puts_a_sound_heard_once_back_where_it_was_and_not_one_that_ended() {
    // A quarter of its speed: heard from step 1 for 24 steps, changed on the way.
    let mut session = one_sound(
        "function step(dt)\n state.n = (state.n or 0) + 1\n state.h = state.h or sound.loop('a.wav', {times=1, pitch=0.25})\n state.h:set{volume=0.2+(state.n%5)/10}\nend",
    );
    taped(&mut session, 10);
    let (middle, _) = session.snapshot().unwrap();
    let rest = taped(&mut session, 30);
    assert!(rest[3200 * 13..3200 * 14].iter().any(|n| *n != 0), "its last step");
    assert!(rest[3200 * 14..].iter().all(|n| *n == 0), "it ended by itself");
    let (after, _) = session.snapshot().unwrap();
    let sum = session.checksum();
    // Put back to its middle it is heard on from there, to the sample, and ends when it did.
    session.restore(middle).unwrap();
    assert!(taped(&mut session, 30) == rest);
    assert_eq!(session.checksum(), sum);
    // Put back to after its end nothing of it is heard again: the handle is kept, the sound is over.
    session.restore(after).unwrap();
    assert!(taped(&mut session, 5).iter().all(|n| *n == 0));
}
