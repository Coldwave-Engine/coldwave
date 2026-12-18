//! `fixtures/limiter`: a limiter on the mix and a low-pass a script moves on a loop,
//! written down by the mixer with no device.
use std::path::Path;

use frost_core::SoundRequest;
use frost_remote::Session;

/// The fixture as it is, or with its `[sound] limit` or its loop's cut-offs left out.
fn game(limited: bool, filtered: bool) -> Session {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/limiter");
    let read = |name: &str| String::from_utf8(std::fs::read(folder.join(name)).unwrap()).unwrap();
    let (mut project, mut script) = (read("game.toml"), read("limiter.luau"));
    if !limited {
        project = project.replace("[sound]\nlimit = 0.8\n", "");
    }
    if !filtered {
        script =
            script.replace(", cutoff = 380 }", " }").replace("cutoff = 380 + 5620 * speed * speed, ", "");
    }
    assert!(limited || !project.contains("\nlimit = "));
    assert!(filtered || !script.contains("cutoff = "));
    let mut files: Vec<(String, Vec<u8>)> = vec![
        ("game.toml".into(), project.into_bytes()),
        ("limiter.luau".into(), script.into_bytes()),
        ("scene.toml".into(), std::fs::read(folder.join("scene.toml")).unwrap()),
    ];
    files.extend(
        ["engine.wav", "hit.wav"].map(|name| (name.into(), std::fs::read(folder.join(name)).unwrap())),
    );
    Session::from_files(Path::new("game.toml"), files).unwrap()
}

/// The left side of the tape of `steps` steps, and its peak as the mixer says it.
fn taped(session: &mut Session, steps: usize) -> (Vec<f32>, f32) {
    session.tape_sound();
    for _ in 0..steps {
        session.step().unwrap();
    }
    let file = session.taped_sound().unwrap();
    let left =
        file[44..].as_chunks::<4>().0.iter().map(|m| f32::from(i16::from_le_bytes([m[0], m[1]])) / 32_768.0);
    (left.collect(), session.taped_peak().unwrap())
}

#[test]
fn three_hits_at_once_are_held_under_the_limit_and_not_cut_off() {
    let (plain, peak) = taped(&mut game(false, true), 180);
    assert!(peak > 1.2, "with no limit the sum goes well over full scale: {peak}");
    assert!(plain.iter().filter(|sample| sample.abs() > 0.9999).count() > 20, "and is cut off there");
    let (heard, peak) = taped(&mut game(true, true), 180);
    assert!(peak <= 0.8 && peak > 0.79, "with one it is as loud as the limit and no louder: {peak}");
    // Until the hits the sum is under the limit: the same sound, five milliseconds late.
    let hits = 59 * 800;
    assert_eq!(heard[240..hits], plain[..hits - 240]);
    // The same run writes the same bytes.
    assert_eq!(taped(&mut game(true, true), 180).0, heard);
}

#[test]
fn the_engine_note_opens_as_the_script_raises_its_cut_off() {
    let mut session = game(false, true);
    let (heard, _) = taped(&mut session, 128);
    let (open, _) = taped(&mut game(false, false), 128);
    // The power of how a stretch of eight steps moves from one moment to the next: its
    // high part, each overtone counting alike.
    let high = |tape: &[f32], from: usize| -> f32 {
        tape[from * 800..(from + 8) * 800].windows(2).map(|pair| (pair[1] - pair[0]).powi(2)).sum()
    };
    // Muffled at first, under 380 Hz: well under half of the note's high part is heard.
    // Two seconds on the cut-off is past the note's overtones, and it is nearly whole.
    let (first, last) = (high(&heard, 2) / high(&open, 2), high(&heard, 120) / high(&open, 120));
    assert!(first < 0.4, "muffled: {first}");
    assert!(last > 0.9 && last < 1.01, "open: {last}");
    let set = session.sound_requests().iter().filter_map(|(_, request)| match request {
        SoundRequest::SetLoop { cutoff, .. } => *cutoff,
        _ => None,
    });
    assert_eq!(set.count(), 128, "a cut-off asked for every step");
}

#[test]
fn a_game_put_back_goes_on_under_the_cut_off_it_had() {
    let mut session = game(true, true);
    taped(&mut session, 30);
    let (id, _) = session.snapshot().unwrap();
    let before = session.taped_sound().unwrap().len();
    for _ in 0..10 {
        session.step().unwrap();
    }
    let first = session.taped_sound().unwrap()[before..].to_vec();
    session.restore(id).unwrap();
    let before = session.taped_sound().unwrap().len();
    for _ in 0..10 {
        session.step().unwrap();
    }
    // The loop is put back at its sample, gain and cut-off; what its filter and the
    // limiter's line remembered is not kept, so the first moments differ and the rest
    // is the same sound to a few levels of 32,768.
    let again = &session.taped_sound().unwrap()[before..];
    let level = |tape: &[u8], at: usize| i32::from(i16::from_le_bytes([tape[at * 4], tape[at * 4 + 1]]));
    let apart = (2400..8000).map(|at| (level(&first, at) - level(again, at)).abs()).max().unwrap();
    assert!(apart <= 8, "{apart}");
}
