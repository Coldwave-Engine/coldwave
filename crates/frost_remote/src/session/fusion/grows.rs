//! A persistent heap that grows (`frost_script`'s `fusion_again.rs`): the game in
//! `tests/fusion/grows` keeps about 12.7 MiB in static lists by step 120, where Fusion's
//! heap begins at 4 MiB. The machine code is held to .NET at every step, every byte, with
//! its heap begun at 64 KiB (it grows many times, and steps that fill it run again) and at
//! 64 MiB (it never grows), and at 4 MiB as a game's does: what the world keeps does not
//! depend on when the heap grew.
//! Then a seek back across the growth and on again, and a snapshot put back.
use super::{bytes_of, exported_natively, tool};
use crate::Session;
use std::{fs, path::Path};

/// How many times the heap was made larger, how many steps ran again, and how many were
/// handed over without a walk by the machine code and by .NET, since the last time asked, on
/// this thread.
fn counted() -> [u64; 4] {
    let frame = frost_profile::take();
    ["fusion.grew", "fusion.again", "fusion.quiet", "csharp.kept.quiet"].map(|name| {
        frame.counters.iter().filter(|counter| counter.name == name).map(|counter| counter.value).sum()
    })
}

#[test]
fn a_heap_that_grows_leaves_dotnet_s_world_at_every_step_however_large_it_began() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the growing heap: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/grows/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    frost_script::first_heap(Some(64 << 10));
    let mut small = Session::load(&exported).unwrap();
    frost_script::first_heap(Some(64 << 20));
    let mut large = Session::load(&exported).unwrap();
    frost_script::first_heap(None);
    let mut begun = Session::load(&exported).unwrap();
    frost_script::first_heap(Some(64 << 10));
    counted();
    let (mut sums, mut moments, mut quiet, mut as_made) = (Vec::new(), Vec::new(), [0; 2], [0; 2]);
    for step in 0..=200u32 {
        if step > 0 {
            dotnet.step_recorded().unwrap();
            small.step_recorded().unwrap();
            let [grew, again, small_quiet, net] = counted();
            large.step_recorded().unwrap();
            let [large_grew, large_again, large_quiet, _] = counted();
            assert_eq!((large_grew, large_again), (0, 0), "a heap of 64 MiB never grows here: step {step}");
            begun.step_recorded().unwrap();
            let [grew_4, again_4, ..] = counted();
            as_made = [as_made[0] + grew_4, as_made[1] + again_4];
            sums.push((grew, again));
            if step > 120 {
                quiet[0] += small_quiet.min(large_quiet);
                quiet[1] += net;
            }
        }
        let bytes = bytes_of(dotnet.world());
        assert_eq!(bytes, bytes_of(small.world()), "every byte after step {step}, begun at 64 KiB");
        assert_eq!(bytes, bytes_of(large.world()), "every byte after step {step}, begun at 64 MiB");
        assert_eq!(bytes, bytes_of(begun.world()), "every byte after step {step}, begun at 4 MiB");
        if step % 60 == 30 {
            moments.push((step, dotnet.snapshot().unwrap().0, small.snapshot().unwrap().0));
        }
    }
    let (grown, again) = sums.iter().fold((0, 0), |(g, a), (one, two)| (g + one, a + two));
    assert!(grown >= 8, "a heap begun at 64 KiB grows to hold 12.7 MiB: it grew {grown} times");
    assert!(again >= 1, "and a list that doubles fills it within a step: {again} steps ran again");
    eprintln!("the heap begun at 64 KiB grew {grown} times and ran {again} steps again; at 4 MiB {as_made:?}; quiet after step 120: {quiet:?}");
    assert!(
        quiet[0] >= 60 && quiet[1] >= 60,
        "the steps after the lists keep still are quiet on both routes: {quiet:?}"
    );
    let at_200 = dotnet.checksum();
    // Each snapshot put back, the latest first.
    for (from, kept_dotnet, kept_small) in moments.into_iter().rev() {
        dotnet.restore(kept_dotnet).unwrap();
        small.restore(kept_small).unwrap();
        for step in from + 1..=(from + 40).min(200) {
            dotnet.step_recorded().unwrap();
            small.step_recorded().unwrap();
            assert_eq!(bytes_of(dotnet.world()), bytes_of(small.world()), "put back to {from}, step {step}");
        }
    }
    // A seek back across the growth, and on again.
    for (to, sought) in [(10u32, 200u32), (150, 200)] {
        dotnet.seek(u64::from(to)).unwrap();
        small.seek(u64::from(to)).unwrap();
        for step in to + 1..=sought {
            dotnet.step_recorded().unwrap();
            small.step_recorded().unwrap();
            assert_eq!(bytes_of(dotnet.world()), bytes_of(small.world()), "sought to {to}, step {step}");
        }
        assert_eq!(dotnet.checksum(), at_200, "the same world at 200 after seeking to {to}");
    }
    frost_script::first_heap(None);
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// What one step of a session prints, the sounds it asks for, and whether it failed.
fn stepped(session: &mut Session) -> (Vec<String>, usize, bool) {
    let before = session.sound_requests().len();
    frost_script::hold_prints();
    let failed = session.step_recorded().is_err();
    (frost_script::hold_prints(), session.sound_requests().len() - before, failed)
}

/// `tests/fusion/overflow`: every step does what a step can do outside its module, and two
/// steps fill the heap part way, one by more than a doubling gives at once. Each such step
/// runs again under the machine code; the world, every byte, each line printed, each sound
/// asked for and each save are .NET's, which plays the step once.
#[test]
fn a_step_that_fills_the_heap_runs_again_and_does_what_it_does_once() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the step run again: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/overflow/game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    frost_script::first_heap(Some(64 << 10));
    let mut small = Session::load(&exported).unwrap();
    frost_script::first_heap(None);
    let mut begun = Session::load(&exported).unwrap();
    counted();
    let mut again = Vec::new();
    for step in 1..=60u32 {
        let theirs = stepped(&mut dotnet);
        counted();
        let ours = stepped(&mut small);
        let [_, small_again, ..] = counted();
        let as_made = stepped(&mut begun);
        let [_, begun_again, ..] = counted();
        assert_eq!(theirs, ours, "printed, sounds asked for and failed, step {step}, begun at 64 KiB");
        assert_eq!(theirs, as_made, "printed, sounds asked for and failed, step {step}, begun at 4 MiB");
        // From the fiftieth on every step throws (it keeps no count of its own), after it printed.
        assert_eq!(theirs.2, step >= 50, "the steps that throw: step {step}");
        assert_eq!(theirs.0.len(), if theirs.2 { 1 } else { 2 }, "each line printed once: step {step}");
        let bytes = bytes_of(dotnet.world());
        assert_eq!(bytes, bytes_of(small.world()), "every byte after step {step}, begun at 64 KiB");
        assert_eq!(bytes, bytes_of(begun.world()), "every byte after step {step}, begun at 4 MiB");
        assert_eq!(dotnet.checksum(), begun.checksum(), "the checksum after step {step}");
        if small_again + begun_again > 0 {
            again.push((step, small_again, begun_again));
        }
    }
    eprintln!("steps run again (step, begun at 64 KiB, at 4 MiB): {again:?}");
    let at = |step: u32| again.iter().find(|(at, ..)| *at == step).map(|(_, small, begun)| (*small, *begun));
    assert!(
        at(20).is_some_and(|(small, begun)| small >= 1 && begun >= 1),
        "step 20 fills the heap: {again:?}"
    );
    assert_eq!(
        at(40).map(|(_, begun)| begun),
        Some(1),
        "step 40 asks past a doubling, and runs once more: {again:?}"
    );
    frost_script::first_heap(None);
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// `tests/fusion/toomuch`: a static field given 1.6 GB, past the 1 GiB the heap grows to:
/// the step is refused in words that name the limit and the fix.
#[test]
fn a_heap_asked_past_its_most_is_refused_in_words() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the heap's most: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fusion/toomuch/game.toml");
    let module = Session::load(&game).unwrap().fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    native.step_recorded().unwrap();
    let refused = native.step_recorded().unwrap_err().to_string();
    assert!(refused.contains("1024 MiB") && refused.contains("keep less in static fields"), "{refused}");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// For a person measuring: how often a game's heap grows and its steps run again under the
/// machine code, `FROST_FUSION_GAME` steps (600 unless `FROST_FUSION_STEPS` says) of the game
/// that variable names, on no input. One line on standard error.
#[test]
#[ignore = "a measurement, not a check: it exports and plays a game named by a variable"]
fn how_often_a_game_s_heap_grows() {
    use frost_script::fusion_machine::{Machine, Target};
    let Ok(game) = std::env::var("FROST_FUSION_GAME") else {
        return eprintln!("FROST_FUSION_GAME names no game");
    };
    let steps: u32 = std::env::var("FROST_FUSION_STEPS").ok().and_then(|n| n.parse().ok()).unwrap_or(600);
    let machine = Machine::find(Target::Desktop, None).unwrap();
    let game = Path::new(&game).to_owned();
    let module = Session::load(&game).unwrap().fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    counted();
    for _ in 0..steps {
        native.step_recorded().unwrap();
    }
    let [grew, again, ..] = counted();
    eprintln!(
        "{}: {steps} steps, the heap grew {grew} times, {again} steps ran again",
        frost_platform::slashed(&game)
    );
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}
