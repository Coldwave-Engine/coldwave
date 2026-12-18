//! A game whose C# runs loops on threads (`fixtures/csharp/parallel`, the engine's `Parallel`):
//! its recorded run, every step of it, is the same at 1, 2, 4 and 8 threads.

use std::path::Path;
use std::process::Command;

#[test]
fn a_game_with_parallel_loops_plays_its_run_to_one_checksum_at_one_two_four_and_eight_threads() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/csharp/parallel/game.toml");
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
    let project = std::fs::read_to_string(&game).unwrap();
    let mut seen = Vec::new();
    for threads in ["1", "2", "4", "8"] {
        // The recorded run, whose run checksum covers the world after every step.
        let tested = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["test", game.to_str().unwrap()])
            .env("FROST_CACHE", &cache)
            .env("FROST_SCRIPT_THREADS", threads)
            .output()
            .unwrap();
        let said =
            String::from_utf8_lossy(&tested.stdout).into_owned() + &String::from_utf8_lossy(&tested.stderr);
        assert!(tested.status.success() && said.contains("all passed"), "{threads} threads: {said}");
        let run = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["run", "--headless", "--steps", "120", game.to_str().unwrap()])
            .env("FROST_CACHE", &cache)
            .env("FROST_SCRIPT_THREADS", threads)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&run.stdout).into_owned();
        let sum = said.lines().find_map(|line| line.strip_prefix("run checksum: ")).unwrap().to_owned();
        assert!(project.contains(&format!("checksum = \"{sum}\"")), "{threads} threads: {said}");
        seen.push(sum);
    }
    assert!(seen.windows(2).all(|two| two[0] == two[1]), "{seen:?}");
    // A number of threads the engine does not take is said, with what it takes.
    let refused = Command::new(env!("CARGO_BIN_EXE_frost"))
        .args(["run", "--headless", "--steps", "1", game.to_str().unwrap()])
        .env("FROST_CACHE", &cache)
        .env("FROST_SCRIPT_THREADS", "9")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(!refused.status.success() && said.contains("E0582") && said.contains("from 1 to 8"), "{said}");
}
