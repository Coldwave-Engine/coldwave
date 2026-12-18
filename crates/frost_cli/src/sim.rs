//! `frost sim`: many worlds of one game at once, each from its own seed, with no window,
//! no sound and no picture (`frost_remote::Batch`, whose top says how).
//!
//! ```text
//! $ frost sim fixtures/pong/game.toml --worlds 64 --steps 600 --checksum step
//! worlds: 64
//! steps: 600
//! threads: 14
//! seeds: 7 to 70
//! run checksums: digest 3f0c..., world 0 6647..., world 1 ..., world 2 ..., world 3 ...
//! steps a second: 412000 in all, 6437 a world
//! ```
//!
//! World 0 with no `--seed-from` is the game `frost run` plays, so with `--checksum step`
//! its run checksum is the one `frost run --headless --steps S` prints. Left out, each
//! world sums only its world at the end (`world checksums`), which is a third of a small
//! game's step less. Every world steps its physics on one thread: the threads are the
//! worlds', and the results are the same bits either way.

use std::path::PathBuf;
use std::time::Instant;

use frost_platform::slashed;
use frost_remote::{Batch, Checksum, Plan, Session};
use serde_json::json;

use crate::bench::{load_average, resident};
use crate::run::RunError;

const USAGE: &str =
    "Usage: frost sim GAME.toml --worlds N [--steps S] [--seed-from K] [--threads T] [--checksum step|every N|end|off] [--profile] [--json] [--speed]";

/// Steps run when neither `--steps` nor the game's `replay` says how many.
const STEPS: u64 = 600;

/// How many worlds' checksums a report names one by one: the rest are in the digest.
const NAMED: usize = 4;

#[derive(Debug, PartialEq)]
struct Options {
    game: PathBuf,
    plan: Plan,
    steps: Option<u64>,
    json: bool,
    speed: bool,
}

fn parse(args: &[String]) -> Result<Options, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let plan = Plan { worlds: 0, seed_from: None, threads: 0, checksum: Checksum::End, profile: false };
    let mut options = Options { game: PathBuf::new(), plan, steps: None, json: false, speed: false };
    let (mut game, mut worlds) = (None, None);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let mut number = |flag: &str| -> Result<u64, RunError> {
            let text = rest.next().ok_or_else(|| wrong(format!("`{flag}` needs a number after it.")))?;
            text.parse().map_err(|_| wrong(format!("`{flag} {text}` is not a whole number.")))
        };
        match arg.as_str() {
            "--worlds" => worlds = Some(number("--worlds")?),
            "--steps" => options.steps = Some(number("--steps")?),
            "--seed-from" => options.plan.seed_from = Some(number("--seed-from")?),
            "--threads" => options.plan.threads = usize::try_from(number("--threads")?).unwrap_or(usize::MAX),
            "--profile" => options.plan.profile = true,
            "--checksum" => {
                let mut text = rest.next().cloned().unwrap_or_default();
                if text == "every" {
                    text = format!("every {}", rest.next().map_or("", String::as_str));
                }
                options.plan.checksum = Checksum::parse(&text).ok_or_else(|| {
                    wrong(format!(
                        "`--checksum {text}` is not one of step, every N (N above 0), end and off."
                    ))
                })?;
            }
            "--json" => options.json = true,
            "--speed" => options.speed = true,
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost sim`.")))
            }
            place if game.is_none() => game = Some(PathBuf::from(place)),
            place => return Err(wrong(format!("`{place}`: `frost sim` plays one game at a time."))),
        }
    }
    options.game = game.ok_or_else(|| wrong("which game? Name its project file.".into()))?;
    let worlds = worlds.ok_or_else(|| wrong("how many worlds? Give `--worlds N`.".into()))?;
    options.plan.worlds = u32::try_from(worlds).unwrap_or(u32::MAX);
    if options.plan.threads == 0 && args.iter().any(|arg| arg == "--threads") {
        return Err(wrong(
            "`--threads 0` steps nothing. Give at least one, or leave it out for one a core.".into(),
        ));
    }
    Ok(options)
}

/// What one batch came to.
struct Report {
    steps: u64,
    load_s: f64,
    step_s: f64,
    /// Resident memory before the worlds were loaded, once they were, and once they stepped.
    memory: Option<(u64, u64, u64)>,
}

pub(crate) fn sim(args: &[String]) -> Result<bool, RunError> {
    let options = parse(args)?;
    // The threads are the worlds': each world's physics steps on one, whatever the
    // environment or the project asks (the same bits on any number).
    frost_physics::set_workers(1);
    let steps = match options.steps {
        Some(steps) => steps,
        None => Session::load(&options.game)?.replay().map_or(STEPS, |replay| replay.steps),
    };
    let before = resident();
    let loading = Instant::now();
    let mut batch = Batch::start(&options.game, &options.plan)?;
    let load_s = loading.elapsed().as_secs_f64();
    let loaded = resident();
    // One ask for every step, and memory looked at (by `ps`, a process of its own) only
    // before and after: what the steps took the allocator mostly keeps, so after is near
    // the most, and a look while stepping cost a step's worth of instructions each.
    batch.step(steps)?;
    let most = resident().zip(loaded).map(|(now, loaded)| now.max(loaded));
    let memory = before.zip(loaded).zip(most).map(|((before, loaded), most)| (before, loaded, most));
    let report = Report { steps, load_s, step_s: batch.step_time().as_secs_f64(), memory };
    match (options.json, options.speed) {
        (true, _) => print_json(&options, &batch, &report),
        (false, true) => print_speed(&batch, &report),
        (false, false) => print_lines(&options, &batch, &report),
    }
    // A world that stopped on an error is said, as `frost run` says its own.
    let failed: Vec<_> =
        batch.worlds().iter().enumerate().filter(|(_, world)| world.error.is_some()).collect();
    for (at, world) in &failed {
        let error = world.error.as_deref().unwrap_or_default();
        eprintln!("frost sim: world {at} (seed {}) stopped in step {}: {error}", world.seed, world.step + 1);
    }
    Ok(failed.is_empty())
}

/// Steps of every world in a second of stepping, and of one world.
fn rates(batch: &Batch, report: &Report) -> (f64, f64) {
    let all = (report.steps * batch.worlds().len() as u64) as f64 / report.step_s.max(1e-9);
    (all, all / batch.worlds().len() as f64)
}

fn print_lines(options: &Options, batch: &Batch, report: &Report) {
    let worlds = batch.worlds();
    let (all, one) = rates(batch, report);
    println!("game: {}", slashed(&options.game));
    println!("worlds: {}", worlds.len());
    println!("steps: {}", report.steps);
    println!("threads: {}", batch.threads());
    println!("seeds: {} to {}", worlds[0].seed, worlds[worlds.len() - 1].seed);
    let summed = match batch.checksum() {
        Checksum::Step => Some(("run checksums", true)),
        Checksum::Every(_) => Some(("run checksums (every N steps)", true)),
        Checksum::End => Some(("world checksums", false)),
        Checksum::Off => None,
    };
    if let (Some((name, run)), Some(digest)) = (summed, batch.digest()) {
        let named: Vec<String> = worlds
            .iter()
            .take(NAMED)
            .enumerate()
            .map(|(at, world)| format!("world {at} {}", hex(if run { world.run } else { world.checksum })))
            .collect();
        println!("{name}: digest {digest:016x}, {}", named.join(", "));
    }
    println!("steps a second: {all:.0} in all, {one:.0} a world");
    let start = batch.start_time().as_secs_f64();
    println!("start: {:.1} ms in all, {:.3} ms a world", start * 1e3, start * 1e3 / worlds.len() as f64);
    println!(
        "wall: {:.3} s ({:.3} s loading, {:.3} s stepping)",
        report.load_s + report.step_s,
        report.load_s,
        report.step_s
    );
    if let Some((before, loaded, most)) = report.memory {
        println!(
            "memory: {:.1} MB at most, {:.1} KB a world loaded",
            most as f64 / 1e6,
            loaded.saturating_sub(before) as f64 / 1e3 / worlds.len() as f64
        );
    }
    if let Some(load) = load_average() {
        println!("load average: {load:.1}");
    }
}

/// The shape MuJoCo's speed test prints, so the numbers can sit beside its own.
fn print_speed(batch: &Batch, report: &Report) {
    let (all, one) = rates(batch, report);
    let worlds = batch.worlds().len() as f64;
    let game_s = report.steps as f64 / f64::from(Session::STEPS_PER_SECOND);
    println!("Summary for {} threads, {} worlds:", batch.threads(), worlds);
    println!();
    println!(" Total simulation time  : {:.4} s", report.step_s);
    println!(" Total steps per second : {all:.0}");
    println!(" Total realtime factor  : {:.2} x", game_s * worlds / report.step_s.max(1e-9));
    println!(" Total time per step    : {:.4} µs", 1e6 / all.max(1e-9));
    println!();
    println!("One world:");
    println!();
    println!(" Steps per second       : {one:.0}");
    println!(" Realtime factor        : {:.2} x", one / f64::from(Session::STEPS_PER_SECOND));
    println!(" Time per step          : {:.4} µs", 1e6 / one.max(1e-9));
    println!(" Contacts per step      : not counted");
}

fn print_json(options: &Options, batch: &Batch, report: &Report) {
    let (all, one) = rates(batch, report);
    let worlds: Vec<_> = batch
        .worlds()
        .iter()
        .map(|world| {
            json!({
                "seed": world.seed,
                "step": world.step,
                "checksum": world.checksum.map(|sum| hex(Some(sum))),
                "run_checksum": world.run.map(|sum| hex(Some(sum))),
                "error": world.error,
            })
        })
        .collect();
    let memory =
        report.memory.map(|(before, loaded, most)| json!({"before": before, "loaded": loaded, "most": most}));
    println!(
        "{}",
        json!({
            "game": slashed(&options.game),
            "worlds": worlds,
            "steps": report.steps,
            "threads": batch.threads(),
            "digest": batch.digest().map(|sum| hex(Some(sum))),
            "steps_per_second": {"all": all.round(), "world": one.round()},
            "start_ms": batch.start_time().as_secs_f64() * 1e3,
            "step_s": report.step_s,
            "memory": memory,
            "load_average": load_average(),
        })
    );
}

/// A checksum as `frost run` prints one, or `off`.
fn hex(sum: Option<u64>) -> String {
    sum.map_or_else(|| "off".into(), |sum| format!("{sum:016x}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn the_arguments_are_read_and_a_wrong_one_is_a_usage_error() {
        let options = parse(&args(
            "a/game.toml --worlds 64 --steps 90 --seed-from 5 --threads 2 --checksum every 30 --json",
        ))
        .unwrap();
        let plan = Plan {
            worlds: 64,
            seed_from: Some(5),
            threads: 2,
            checksum: Checksum::Every(30),
            profile: false,
        };
        let game = PathBuf::from("a/game.toml");
        assert_eq!(options, Options { game, plan, steps: Some(90), json: true, speed: false });
        let options = parse(&args("a/game.toml --worlds 1 --profile --checksum step")).unwrap();
        assert_eq!((options.plan.checksum, options.plan.profile), (Checksum::Step, true));
        assert_eq!(parse(&args("a/game.toml --worlds 1")).unwrap().plan.checksum, Checksum::End);
        for (line, says) in [
            ("a/game.toml", "how many worlds?"),
            ("--worlds 2", "which game?"),
            ("a/game.toml --worlds", "`--worlds` needs a number"),
            ("a/game.toml --worlds many", "`--worlds many` is not a whole number"),
            ("a/game.toml --worlds 2 --threads 0", "`--threads 0` steps nothing"),
            ("a/game.toml b/game.toml --worlds 2", "one game at a time"),
            ("a/game.toml --worlds 2 --fast", "`--fast` is not an option of `frost sim`"),
            ("a/game.toml --worlds 2 --checksum every 0", "`--checksum every 0` is not one of"),
            ("a/game.toml --worlds 2 --checksum often", "`--checksum often` is not one of"),
        ] {
            let message = parse(&args(line)).unwrap_err().to_string();
            assert!(message.starts_with("E0501: ") && message.contains(says), "{line}: {message}");
        }
    }
}
