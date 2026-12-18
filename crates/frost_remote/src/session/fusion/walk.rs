//! .NET's walk of what the static fields of a script's `[FusionCompile]` classes hold
//! (`frost_script`'s `dotnet/Fusion.KeptWalk.cs`): what the generated code cannot name, a
//! coroutine's or a job's frame above all, is walked by shapes made once for each type and,
//! where .NET compiles code as it runs, by getters made once for each field. Debug builds run
//! the checking mode, which walks every step again by reflection as it was walked before
//! and stops the step on any difference; these games are held to it at every step.
use super::tool;
use crate::Session;
use std::path::Path;

/// How many hand-overs the checking mode held to the reflection walk since the last time
/// asked, on this thread (`frost_script`'s `csharp/calls.rs`, `KEPT_CHECKED`).
fn checked() -> u64 {
    let frame = frost_profile::take();
    frame
        .counters
        .iter()
        .filter(|counter| counter.name == "csharp.kept.checked")
        .map(|counter| counter.value)
        .sum()
}

#[test]
fn the_fast_walk_gives_the_reflection_walk_s_numbers_at_every_step() {
    if !tool("dotnet") {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Coroutines and jobs (frames), a job owned by a thing, churn's lists, dictionaries and
    // objects made and dropped for 3,000 steps, and every kind of static field.
    let games = [
        ("fixtures/csharp/coroutines/game.toml", 600),
        ("fixtures/csharp/jobs/game.toml", 600),
        ("fixtures/csharp/jobs/owned.toml", 120),
        ("fixtures/csharp/churn/game.toml", 3000),
        ("fixtures/csharp/statics/game.toml", 600),
        ("crates/frost_remote/tests/fusion/onscene/game.toml", 40),
    ];
    for (game, steps) in games {
        let mut session = Session::load(&root.join(game)).unwrap();
        checked();
        for step in 0..steps {
            session.step_recorded().unwrap_or_else(|error| panic!("{game} step {step}: {error:?}"));
        }
        let held = checked();
        assert!(held >= steps, "{game}: {held} of {steps} steps were held to the reflection walk");
    }
}

/// How each step of some games was handed over under .NET: not walked, or walked and why
/// (`frost_script`'s `csharp/statics.rs`, `HANDED`). Run by hand, with the games' project
/// files in `FROST_KEPT_REPORT` (separated by `:`) and how many steps each in
/// `FROST_KEPT_STEPS` (600 when not given); it prints a line a game.
#[test]
#[ignore = "a report, run by hand"]
fn how_each_step_s_static_fields_were_handed_over() {
    let names = ["quiet", "first", "library", "script", "frame", "unversioned"];
    let steps: u32 =
        std::env::var("FROST_KEPT_STEPS").ok().and_then(|steps| steps.parse().ok()).unwrap_or(600);
    for game in
        std::env::var("FROST_KEPT_REPORT").unwrap_or_default().split(':').filter(|game| !game.is_empty())
    {
        let mut session = match Session::load(Path::new(game)) {
            Ok(session) => session,
            Err(error) => {
                println!("{game}: does not load: {error:?}");
                continue;
            }
        };
        frost_profile::take();
        let mut failed = 0;
        for _ in 0..steps {
            failed += u32::from(session.step_recorded().is_err());
        }
        let frame = frost_profile::take();
        let counted = names.map(|name| {
            let name = format!("csharp.kept.{}{name}", if name == "quiet" { "" } else { "walked." });
            frame
                .counters
                .iter()
                .filter(|counter| counter.name == name)
                .map(|counter| counter.value)
                .sum::<u64>()
        });
        let said: Vec<String> = names
            .iter()
            .zip(counted)
            .filter(|(_, n)| *n > 0)
            .map(|(name, n)| format!("{name} {n}"))
            .collect();
        println!(
            "{game}: {steps} steps, {failed} failed: {}",
            if said.is_empty() { "no static fields kept".to_owned() } else { said.join(", ") }
        );
    }
}
