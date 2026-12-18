//! Many worlds at once over the protocol (`src/sim.rs`): `sim.start`, `sim.step`,
//! `sim.read` and `sim.drop`, and what a batch refuses. That each world is its seed
//! played alone, at any number of worlds and threads, is `frost_cli`'s `tests/sim.rs`,
//! which has the program's physics on worker threads to hold it against.

mod common;

use std::path::{Path, PathBuf};

use common::send;
use frost_remote::{Batch, Checksum, Dialect, Plan, RunSum, Server, Session, Trust};
use serde_json::{json, Value};

fn game(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml")
}

fn plan(worlds: u32, threads: usize) -> Plan {
    Plan { worlds, seed_from: None, threads, checksum: Checksum::Step, profile: false }
}

/// The world checksum and the run checksum of the game played alone from `seed`.
fn alone(path: &Path, seed: u64, steps: u64) -> (u64, u64) {
    let mut session = Session::load(path).unwrap();
    session.reset_seeded(seed).unwrap();
    let mut sum = RunSum::new();
    sum.add(session.checksum());
    for _ in 0..steps {
        session.step_recorded().unwrap();
        sum.add(session.checksum());
    }
    (session.checksum(), sum.get())
}

fn call(server: &mut Server, method: &str, params: Value) -> Value {
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    send(server, &request.to_string())
}

#[test]
fn the_protocol_starts_steps_reads_and_drops_a_batch_and_leaves_the_game_as_it_was() {
    let session = Session::load(&game("pong")).unwrap();
    let before = session.checksum();
    let mut server = Server::new(session, Dialect::Protocol, Trust::Write);
    let none = call(&mut server, "sim.read", json!({}));
    assert!(none["error"]["message"].as_str().unwrap().starts_with("E0487"), "{none}");
    let wrong = call(&mut server, "sim.start", json!({"worlds": 4, "checksum": "every 0"}));
    assert!(wrong["error"]["message"].as_str().unwrap().contains("\"every N\""), "{wrong}");
    let started = call(
        &mut server,
        "sim.start",
        json!({"worlds": 4, "seed_from": 100, "threads": 2, "checksum": "step"}),
    );
    assert_eq!(started["result"]["worlds"], 4, "{started}");
    assert_eq!(started["result"]["threads"], 2);
    let stepped = call(&mut server, "sim.step", json!({"steps": 60}));
    assert_eq!(stepped["result"]["failed"], 0, "{stepped}");
    let read = call(&mut server, "sim.read", json!({"from": 1, "count": 2}));
    let worlds = read["result"]["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), 2);
    for (world, seed) in worlds.iter().zip([101, 102]) {
        let (checksum, run) = alone(&game("pong"), seed, 60);
        assert_eq!((world["seed"].clone(), world["step"].clone()), (json!(seed), json!(60)), "{read}");
        assert_eq!(world["checksum"], format!("{checksum:016x}"));
        assert_eq!(world["run_checksum"], format!("{run:016x}"));
    }
    // Left out, a world sums only itself as each stretch ends: no run.
    call(&mut server, "sim.start", json!({"worlds": 2, "seed_from": 101}));
    call(&mut server, "sim.step", json!({"steps": 60}));
    let ended = call(&mut server, "sim.read", json!({}));
    let first = &ended["result"]["worlds"][0];
    assert_eq!(first["checksum"], format!("{:016x}", alone(&game("pong"), 101, 60).0), "{ended}");
    assert_eq!(first["run_checksum"], Value::Null);
    let dropped = call(&mut server, "sim.drop", json!({}));
    assert_eq!(dropped["result"]["dropped"], 2);
    assert_eq!(call(&mut server, "sim.drop", json!({}))["result"]["dropped"], 0);
    let checksum = call(&mut server, "world.checksum", json!({}));
    assert_eq!(checksum["result"]["checksum"], format!("{before:016x}"), "the served game did not move");
}

#[test]
fn what_a_batch_sums_changes_no_world() {
    let mut sums = Vec::new();
    for checksum in [Checksum::Step, Checksum::Every(7), Checksum::End, Checksum::Off] {
        let mut batch = Batch::start(&game("ballast"), &Plan { checksum, ..plan(3, 2) }).unwrap();
        batch.step(100).unwrap();
        sums.push(
            batch.worlds().iter().map(|world| (world.step, world.checksum, world.run)).collect::<Vec<_>>(),
        );
    }
    let [step, every, end, off] = &sums[..] else { unreachable!() };
    for (((step, every), end), off) in step.iter().zip(every).zip(end).zip(off) {
        assert_eq!(step.0, 100);
        assert_eq!(*end, (100, step.1, None), "end is step's last world checksum");
        assert_eq!(every.1, step.1, "every 7 ends at the same world");
        assert_ne!(every.2, step.2, "every 7 sums fewer steps than step");
        assert_eq!(*off, (100, None, None), "off sums nothing");
    }
}

#[test]
fn a_batch_out_of_range_or_of_a_game_in_csharp_is_refused_with_its_code() {
    let refused =
        |worlds, threads| Batch::start(&game("pong"), &plan(worlds, threads)).err().unwrap().to_string();
    assert!(refused(0, 1).starts_with("E0484: a batch has from 1 to 65536 worlds"), "{}", refused(0, 1));
    assert!(refused(70_000, 1).starts_with("E0484"));
    assert!(refused(2, 1_000).starts_with("E0484: a batch steps on at most 256 threads"));
    let physics = Batch::start(&game("ballast"), &plan(20_000, 1)).err().unwrap().to_string();
    assert!(
        physics.starts_with("E0484: the game has 2D physics, and one program holds at most"),
        "{physics}"
    );
    // Without C# compiled in, the load says so first (E0482); with it, the batch does.
    let csharp = Batch::start(&game("csharp/vigil"), &plan(2, 1)).err().unwrap();
    assert!(["E0482", "E0485"].contains(&csharp.code()), "{csharp}");
}
