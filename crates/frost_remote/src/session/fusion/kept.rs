//! Worlds kept by older engines put back: before the engine's `Coroutine` counted its passes
//! (15 Dec 2026), its waits were the passes left and its run of static fields has no number
//! for `passes`; before it kept its waits in a heap (round 10), its run has no `free`,
//! `order` or `later`. Both routes put such a run back so (`AddedStatics` in
//! `dotnet/Fusion.Kept.cs`, `ADDED` in `fusion/kept.rs`), and the game goes on as it went; a
//! run of any other fields Fusion refuses in words.
use super::{exported_natively, parts, tool};
use crate::Session;
use frost_core::{Data, DataKey, World};
use std::{fs, path::Path};

/// What `fixtures/csharp/coroutines` kept of its static fields at step 300 before the
/// change, as the engine of aa44e95a handed them out (under .NET and Fusion alike).
const BEFORE: &str = include_str!("../../../tests/fusion/coroutines-kept-before.txt");

/// The same at step 300 as round 9's engine (6489f6b3) kept it: each wait the pass it is due
/// in, the coroutines in lists in the order started, before they were kept in a heap.
const ROUND9: &str = include_str!("../../../tests/fusion/coroutines-kept-round9.txt");

/// What `tests/fusion/onscene` kept at step 0, as aa44e95a handed it out: every coroutine
/// started by `OnScene`, none yet seen by a pass (`settled` 0).
const ONSCENE_BEFORE: &str = include_str!("../../../tests/fusion/onscene/kept-before.txt");

/// The same as round 9's engine kept it.
const ONSCENE_ROUND9: &str = include_str!("../../../tests/fusion/onscene/kept-round9.txt");

/// The world with `text` as what `script` keeps of its static fields.
fn kept_as(world: &mut World, script: &str, text: &str) {
    let Some(Data::Table(held)) = world.state(script).cloned() else { panic!("no state") };
    let held = held
        .iter()
        .cloned()
        .map(|(key, value)| match &key {
            DataKey::Text(name) if name == "static fields" => (key, Data::Text(text.trim().into())),
            _ => (key, value),
        })
        .collect();
    world.set_state(script, Data::Table(held));
}

/// Every column of every part: the world but what the scripts keep, which the change moves.
fn columns(world: &World) -> String {
    let names: Vec<String> = world.components().map(|id| world.schema(id).name().to_owned()).collect();
    parts(world, &names).to_string()
}

/// A game, the step it is put at, and how many steps it is played on from there.
struct At<'a> {
    script: &'a str,
    step: u64,
    steps: usize,
}

/// The game put at its step with `text` kept, played on: the columns of each step.
fn played(game: &mut Session, at: &At, text: Option<&str>) -> Result<Vec<String>, String> {
    game.seek(at.step).map_err(|error| error.to_string())?;
    if let Some(text) = text {
        kept_as(game.world_mut(), at.script, text);
    }
    let mut seen = Vec::new();
    for _ in 0..at.steps {
        game.step_recorded().map_err(|error| error.to_string())?;
        seen.push(columns(game.world()));
    }
    Ok(seen)
}

/// The game of `folder` under .NET and exported natively, each put at `at` from every old run
/// of `olds`, goes on as it goes from its files; Fusion's session is given back for more.
#[cfg(feature = "fusion-native")]
fn goes_on(folder: &str, at: &At, olds: &[(&str, &str)]) -> Option<(Session, std::path::PathBuf)> {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return None;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => {
            eprintln!("skipping the kept world's put back: {why}");
            return None;
        }
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder).join("game.toml");
    let mut dotnet = Session::load(&game).unwrap();
    let module = dotnet.fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    // The game as it goes from its own step: the columns base and changed engine share at
    // every step of the recording (compared over all of it when each change was made).
    let went = played(&mut dotnet, at, None).unwrap();
    let counted = dotnet.world().state(at.script).cloned();
    assert_eq!(played(&mut native, at, None).unwrap(), went, "{folder}: Fusion as it goes");
    for (kept, text) in olds {
        // Put back from the old run: every coroutine wakes when it would have.
        assert_eq!(played(&mut dotnet, at, Some(text)).unwrap(), went, "{folder}: .NET from {kept}");
        assert_eq!(played(&mut native, at, Some(text)).unwrap(), went, "{folder}: Fusion from {kept}");
        // Converted, both routes keep the same numbers again (past step 0 not those of the
        // game played on, `passes` counted from 0: the old run was put back, not passed over).
        assert_eq!(dotnet.world().state(at.script), native.world().state(at.script), "{folder}: {kept}");
        if at.step > 0 {
            assert_ne!(dotnet.world().state(at.script).cloned(), counted, "{folder}: {kept} put back");
        }
    }
    Some((native, exported))
}

#[cfg(feature = "fusion-native")]
#[test]
fn a_world_kept_before_coroutines_counted_their_passes_goes_on_as_it_went_on_both_routes() {
    let at = At { script: "routines.cs", step: 300, steps: 60 };
    let Some((mut native, exported)) = goes_on(
        "../../fixtures/csharp/coroutines",
        &at,
        &[("aa44e95a's run", BEFORE), ("round 9's run", ROUND9)],
    ) else {
        return;
    };
    // A run of other fields (another mark): Fusion refuses it in words, where it would
    // otherwise read numbers as fields they are not.
    let (mark, rest) = BEFORE.split_once(' ').unwrap();
    let other = format!("{} {rest}", mark.parse::<u64>().unwrap() + 1);
    let refused = played(&mut native, &at, Some(&other)).unwrap_err();
    assert!(refused.contains("another build of the game or of the engine kept them"), "{refused}");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}

/// Kept before the first pass: no coroutine settled, those waiting for seconds not yet
/// counted, one that starts another; each wakes when it would have.
#[cfg(feature = "fusion-native")]
#[test]
fn coroutines_started_as_the_scene_starts_and_kept_before_a_pass_go_on_as_they_went_on_both_routes() {
    let at = At { script: "onscene.cs", step: 0, steps: 40 };
    if let Some((_, exported)) = goes_on(
        "tests/fusion/onscene",
        &at,
        &[("aa44e95a's run", ONSCENE_BEFORE), ("round 9's run", ONSCENE_ROUND9)],
    ) {
        fs::remove_dir_all(exported.parent().unwrap()).unwrap();
    }
}

/// A module whose script has no static field the library added since a world could be kept
/// (`fixtures/csharp/statics`) refuses a run of another mark in words, as one with such fields
/// does, where it read the numbers as its own fields.
#[cfg(feature = "fusion-native")]
#[test]
fn a_run_of_another_mark_is_refused_by_a_module_with_no_added_field() {
    use frost_script::fusion_machine::{Machine, Target};
    if !tool("dotnet") {
        return;
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipping the mark of a module with no added field: {why}"),
    };
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/statics/game.toml");
    let module = Session::load(&game).unwrap().fusion_mixed().unwrap();
    let exported = exported_natively(&game, &module, &machine);
    let mut native = Session::load(&exported).unwrap();
    let at = At { script: "statics.cs", step: 30, steps: 2 };
    played(&mut native, &at, None).unwrap();
    let Some(Data::Table(held)) = native.world().state("statics.cs").cloned() else { panic!("no state") };
    let run = held.iter().find_map(|(key, value)| match (key, value) {
        (DataKey::Text(name), Data::Numbers(numbers)) if name == "static fields" => Some(numbers.to_vec()),
        _ => None,
    });
    let mut run = run.expect("the run of the script's static fields");
    // The same run as its own, put back: the game goes on.
    let text =
        |run: &[f64]| run.iter().map(|x| format!("x{:016x}", x.to_bits())).collect::<Vec<_>>().join(" ");
    played(&mut native, &at, Some(&text(&run))).unwrap();
    run[0] += 1.0;
    let refused = played(&mut native, &at, Some(&text(&run))).unwrap_err();
    assert!(refused.contains("another build of the game or of the engine kept them"), "{refused}");
    fs::remove_dir_all(exported.parent().unwrap()).unwrap();
}
