//! The CLI's worker override must reach Jolt as well as Box2D.

use std::path::Path;
use std::process::Command;

#[test]
fn the_environment_selects_jolt_workers_without_changing_the_world() {
    let mut checksum = None;
    let available = std::thread::available_parallelism().map_or(1, |n| n.get());
    for workers in [1, 2, 4, 8] {
        let out = Command::new(env!("CARGO_BIN_EXE_frost"))
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env("FROST_PHYSICS_WORKERS", workers.to_string())
            .args(["bench", "fixtures/space/game.toml", "--steps", "90", "--warm", "10", "--json"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let game = &report["games"][0];
        let counters = game["counters"].as_array().unwrap();
        let actual = counters.iter().find(|row| row["name"] == "physics.workers").unwrap();
        assert_eq!(actual["median"].as_f64(), Some(workers.min(available) as f64));
        assert!(counters.iter().all(|row| row["name"] != "physics.capacity_errors"), "{counters:?}");
        match &checksum {
            Some(before) => assert_eq!(before, &game["world_checksum"]),
            None => checksum = Some(game["world_checksum"].clone()),
        }
    }
}
