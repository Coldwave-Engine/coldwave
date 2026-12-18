//! Many worlds at once (`frost sim`, `frost_remote::Batch`): world i of a batch is the
//! game one session plays from seed `first + i` on the project's recording, its
//! checksums the same after every step, whatever the number of worlds and of threads,
//! and whatever number of threads one session alone steps its physics on. World 0 from
//! the project's own seed is the game `frost run` plays.
//!
//! The gate plays a few worlds a short way; the batches of 1,024 worlds and the whole
//! recordings are left out for their time: after a change to the batch, a session's
//! load or what a world holds, run `cargo test --release -p frost_cli --test sim --
//! --ignored`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use frost_remote::{Batch, Checksum, Plan, RunSum, Session};
use serde_json::Value;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn game(name: &str) -> PathBuf {
    root().join("fixtures").join(name).join("game.toml")
}

/// Each world's world checksum and run checksum, played one session at a time: the
/// first from the project's seed as loaded (as `frost run` plays it), the rest from
/// `first + i`.
fn one_at_a_time(path: &Path, worlds: u32, first: Option<u64>, steps: u64) -> Vec<(u64, u64)> {
    (0..worlds)
        .map(|at| {
            let mut session = Session::load(path).unwrap();
            if first.is_some() || at > 0 {
                let seed = first.unwrap_or(session.seed()) + u64::from(at);
                session.reset_seeded(seed).unwrap();
            }
            let mut sum = RunSum::new();
            sum.add(session.checksum());
            for _ in 0..steps {
                session.step_recorded().unwrap();
                sum.add(session.checksum());
            }
            (session.checksum(), sum.get())
        })
        .collect()
}

/// Each world's checksums after `steps` steps of a batch on `threads` threads, every
/// step summed, the steps asked in two stretches so a lane is asked more than once.
fn batched(path: &Path, worlds: u32, first: Option<u64>, threads: usize, steps: u64) -> Vec<(u64, u64)> {
    let plan = Plan { worlds, seed_from: first, threads, checksum: Checksum::Step, profile: false };
    let mut batch = Batch::start(path, &plan).unwrap();
    batch.step(steps / 3).unwrap();
    batch.step(steps - steps / 3).unwrap();
    assert_eq!(batch.threads(), threads.min(worlds as usize));
    batch
        .worlds()
        .iter()
        .map(|world| {
            assert_eq!((world.step, &world.error), (steps, &None));
            (world.checksum.unwrap(), world.run.unwrap())
        })
        .collect()
}

/// Holds every world of `name` to the session that plays its seed alone, for each count
/// of worlds and of threads, from each first seed.
fn holds(name: &str, counts: &[u32], threads: &[usize], steps: u64, firsts: &[Option<u64>]) {
    let path = game(name);
    let most = *counts.iter().max().unwrap();
    for &first in firsts {
        let alone = one_at_a_time(&path, most, first, steps);
        let distinct: BTreeSet<_> = alone.iter().map(|(_, run)| run).collect();
        assert!(most < 2 || distinct.len() > 1, "{name}: every seed played the same game");
        for &worlds in counts {
            for &threads in threads {
                let batch = batched(&path, worlds, first, threads, steps);
                assert_eq!(batch, alone[..worlds as usize], "{name}: {worlds} worlds on {threads} threads");
            }
        }
    }
}

#[test]
fn each_world_of_a_batch_is_its_seed_played_alone_on_any_number_of_threads() {
    let both = [None, Some(1_000)];
    holds("pong", &[1, 2, 9], &[1, 2, 4, 8], 240, &both);
    holds("ballast", &[2, 5], &[1, 4], 120, &both);
    holds("space", &[2, 5], &[1, 4], 90, &both);
}

#[test]
#[ignore = "minutes in release: run after a change to the batch or a session's load"]
fn a_thousand_worlds_of_each_game_are_their_seeds_played_alone() {
    let counts = [1, 2, 64, 1024];
    holds("pong", &counts, &[1, 2, 4, 8], 600, &[None]);
    holds("ballast", &counts, &[1, 2, 4, 8], 300, &[None]);
    holds("space", &counts, &[1, 2, 4, 8], 300, &[None]);
    holds("wheels", &[1, 2, 64], &[1, 8], 600, &[None]);
}

fn frost(args: &[&str], workers: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(args)
        .env("FROST_PHYSICS_WORKERS", workers)
        .current_dir(root())
        .output()
        .expect("the frost binary runs");
    assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// What a line `NAME: VALUE` of `text` says.
fn said<'a>(text: &'a str, name: &str) -> &'a str {
    let line = text.lines().find_map(|line| line.strip_prefix(name).and_then(|rest| rest.strip_prefix(": ")));
    line.unwrap_or_else(|| panic!("no `{name}:` in {text}"))
}

#[test]
fn world_0_of_frost_sim_is_frost_run_with_the_physics_on_four_threads() {
    for (name, steps) in [("pong", "2124"), ("ballast", "400"), ("space", "200")] {
        let path = format!("fixtures/{name}/game.toml");
        // `frost run` with its physics on four threads; `frost sim` steps each world's on one.
        let run = frost(&["run", "--headless", "--steps", steps, &path], "4");
        let sim =
            frost(&["sim", &path, "--worlds", "3", "--steps", steps, "--checksum", "step", "--json"], "4");
        let sim: Value = serde_json::from_str(&sim).unwrap();
        let world = &sim["worlds"][0];
        assert_eq!(world["run_checksum"], said(&run, "run checksum"), "{name}");
        assert_eq!(world["checksum"], said(&run, "world checksum"), "{name}");
        assert_eq!((sim["steps"].as_u64(), sim["threads"].as_u64()), (steps.parse().ok(), Some(3)));
        let sim = frost(&["sim", &path, "--worlds", "3", "--steps", steps], "1");
        let ended = said(&sim, "world checksums");
        assert!(
            ended.ends_with(&format!(
                "world 0 {}, world 1 {}, world 2 {}",
                said(&run, "world checksum"),
                world_checksum(name, 1, steps),
                world_checksum(name, 2, steps)
            )),
            "{name}: {ended}"
        );
    }
}

/// The world checksum of `name` played alone from its seed plus `plus` for `steps` steps.
fn world_checksum(name: &str, plus: u64, steps: &str) -> String {
    let path = game(name);
    let seed = Session::load(&path).unwrap().seed() + plus;
    let alone = one_at_a_time(&path, 1, Some(seed), steps.parse().unwrap());
    format!("{:016x}", alone[0].0)
}
