//! What keeping and putting back a moment costs, and whether a game put back goes on
//! exactly: the measurements a rollback of recorded inputs is built on.
//!
//! Run by hand, alone on the machine, in a release build:
//! `FROST_COST_GAMES=2d,arena,wheels cargo test --release -p frost_remote --lib snapshot::cost -- --ignored --nocapture`
//! (`--features dotnet` for `csharp/vigil`). Each game prints its lines; nothing is held
//! to a number but the checksums, which must be the same at every step whatever was put
//! back on the way.

use std::path::Path;
use std::time::Instant;

use crate::session::Session;

fn fixture(name: &str) -> Session {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name).join("game.toml");
    Session::load(&file).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn games() -> Vec<String> {
    std::env::var("FROST_COST_GAMES")
        .unwrap_or_else(|_| "2d,arena,wheels".to_owned())
        .split(',')
        .map(str::to_owned)
        .collect()
}

fn load() -> String {
    std::process::Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

/// Microseconds: the median, the 99th percentile and the most.
fn spread(mut times: Vec<f64>) -> String {
    if times.is_empty() {
        return "-".to_owned();
    }
    times.sort_by(f64::total_cmp);
    let at = |p: f64| times[((times.len() - 1) as f64 * p) as usize];
    format!("{:.1} / {:.1} / {:.1}", at(0.5), at(0.99), times[times.len() - 1])
}

fn micros(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e6
}

/// The steps the game's recording plays, and the checksum after each.
fn straight(name: &str) -> (u64, Vec<u64>, Vec<f64>) {
    let mut game = fixture(name);
    let steps = game.replay().map_or(600, |replay| replay.steps);
    let mut sums = Vec::new();
    let mut times = Vec::new();
    for _ in 0..steps {
        let start = Instant::now();
        game.step_recorded().unwrap();
        times.push(micros(start));
        sums.push(game.checksum());
    }
    (steps, sums, times)
}

/// (a) What keeping and putting back a moment costs, by part, at every step; the step
/// after a moment is put back against an ordinary one; and the world after each step
/// must be the one of the run never put back.
fn keeping(name: &str, sums: &[u64]) {
    let mut game = fixture(name);
    let (mut world_keep, mut world_back, mut physics_keep, mut physics_back) =
        (vec![], vec![], vec![], vec![]);
    let (mut heard_keep, mut whole_keep, mut whole_back, mut after_back) = (vec![], vec![], vec![], vec![]);
    let (mut most_world, mut most_states, mut most_flat, mut most_deep, mut most_heard, mut most_whole) =
        (0, 0, 0, 0, 0, 0);
    for (step, sum) in sums.iter().enumerate() {
        let start = Instant::now();
        let world = game.game.world.clone();
        world_keep.push(micros(start));
        let start = Instant::now();
        let physics = game.game.physics.keep();
        physics_keep.push(micros(start));
        let start = Instant::now();
        let heard = game.heard_kept();
        heard_keep.push(micros(start));
        let start = Instant::now();
        game.game.world.clone_from(&world);
        world_back.push(micros(start));
        let start = Instant::now();
        game.game.physics.put_back(&physics);
        physics_back.push(micros(start));

        let states: usize = world.states().map(|(name, data)| name.len() + data.bytes()).sum();
        let (flat, deep) = physics.parts();
        most_world = most_world.max(world.bytes() - states);
        most_states = most_states.max(states);
        most_flat = most_flat.max(flat);
        most_deep = most_deep.max(deep);
        most_heard = most_heard.max(heard.bytes());

        let start = Instant::now();
        let (id, bytes) = game.snapshot().unwrap();
        whole_keep.push(micros(start));
        most_whole = most_whole.max(bytes);
        let start = Instant::now();
        game.restore(id).unwrap();
        whole_back.push(micros(start));
        game.forget(Some(id)).unwrap();

        let start = Instant::now();
        game.step_recorded().unwrap();
        after_back.push(micros(start));
        assert_eq!(game.checksum(), *sum, "{name}: put back to itself before step {}", step + 1);
    }
    println!("{name}: bytes at most: world columns {most_world}, script state {most_states}, Box2D {most_flat}, Jolt {most_deep}, heard {most_heard}, whole snapshot {most_whole}");
    println!(
        "{name}: keep us (median / p99 / max): world {}, physics {}, heard {}",
        spread(world_keep),
        spread(physics_keep),
        spread(heard_keep)
    );
    println!("{name}: put back us: world {}, physics {}", spread(world_back), spread(physics_back));
    println!("{name}: game.snapshot us {}; game.restore us {}", spread(whole_keep), spread(whole_back));
    println!("{name}: a step after a restore us {}", spread(after_back));
}

/// (b) The worst a rollback asks of one frame: at every step, go back `back` steps,
/// play them again keeping a moment after each, then play the step itself. Every
/// checksum on the way must be the run's.
fn worst(name: &str, sums: &[u64], back: usize) {
    let mut game = fixture(name);
    let mut ring: Vec<u64> = Vec::new();
    let mut frames = Vec::new();
    let (id, _) = game.snapshot().unwrap();
    ring.push(id);
    for (step, sum) in sums.iter().enumerate() {
        let start = Instant::now();
        if ring.len() > back {
            let from = ring.len() - 1 - back;
            game.restore(ring[from]).unwrap();
            for again in 0..back {
                game.step_recorded().unwrap();
                let at = step - back + again;
                assert_eq!(game.checksum(), sums[at], "{name}: played again, step {}", at + 1);
                let (id, _) = game.snapshot().unwrap();
                game.forget(Some(ring[from + 1 + again])).unwrap();
                ring[from + 1 + again] = id;
            }
        }
        game.step_recorded().unwrap();
        assert_eq!(game.checksum(), *sum, "{name}: step {}", step + 1);
        let (id, _) = game.snapshot().unwrap();
        ring.push(id);
        if ring.len() > back + 1 {
            game.forget(Some(ring.remove(0))).unwrap();
        }
        frames.push(micros(start));
    }
    println!(
        "{name}: a frame that goes back {back} steps and plays {} us (median / p99 / max), against 16,667",
        spread(frames)
    );
}

/// (c) Random rewinds: before each step go back 1 to `back` steps (a seeded choice) and
/// play them again; every checksum, played again or not, must be the run's. The run is
/// played from its start again until `rewinds` were made.
fn random(name: &str, sums: &[u64], back: usize, rewinds: usize) -> usize {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut made = 0;
    let mut rounds = 0;
    while made < rewinds {
        rounds += 1;
        let mut game = fixture(name);
        let mut ring: Vec<(u64, u64)> = vec![(game.snapshot().unwrap().0, 0)];
        for (step, sum) in sums.iter().enumerate() {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let k = (seed % back as u64) as usize + 1;
            if made < rewinds && ring.len() > k {
                made += 1;
                let from = ring.len() - 1 - k;
                game.restore(ring[from].0).unwrap();
                for again in 0..k {
                    game.step_recorded().unwrap();
                    let at = step - k + again;
                    assert_eq!(
                        game.checksum(),
                        sums[at],
                        "{name}: round {rounds}, back {k} from step {step}: step {} played again differs",
                        at + 1
                    );
                    let (id, _) = game.snapshot().unwrap();
                    game.forget(Some(ring[from + 1 + again].0)).unwrap();
                    ring[from + 1 + again] = (id, at as u64 + 1);
                }
            }
            game.step_recorded().unwrap();
            assert_eq!(
                game.checksum(),
                *sum,
                "{name}: round {rounds}: step {} differs after the rewinds",
                step + 1
            );
            ring.push((game.snapshot().unwrap().0, step as u64 + 1));
            if ring.len() > back + 1 {
                game.forget(Some(ring.remove(0).0)).unwrap();
            }
        }
    }
    rounds
}

#[test]
#[ignore = "a measurement: run by hand in a release build (see the top of the file)"]
fn what_keeping_and_putting_back_costs_and_whether_rewinds_are_exact() {
    for name in games() {
        let begun = load();
        let (steps, sums, times) = straight(&name);
        println!("{name}: {steps} steps, load before {begun}; a step us {}", spread(times));
        keeping(&name, &sums);
        worst(&name, &sums, 8);
        let start = Instant::now();
        let rounds = random(&name, &sums, 8, 10_000);
        println!(
            "{name}: 10,000 rewinds of 1 to 8 steps in {rounds} plays of the recording, every checksum the run's ({:.1} s); load after {}",
            start.elapsed().as_secs_f64(),
            load()
        );
    }
}

/// Which fixture keeps the most: the bytes of the world and its physics at the end of
/// each recording.
#[test]
#[ignore = "a measurement: run by hand in a release build (see the top of the file)"]
fn which_fixture_keeps_the_most() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut games: Vec<_> = std::fs::read_dir(root).unwrap().flatten().collect();
    games.sort_by_key(std::fs::DirEntry::file_name);
    for entry in games.iter().filter(|game| game.path().join("game.toml").is_file()) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let mut game = fixture(&name);
        let steps = game.replay().map_or(0, |replay| replay.steps);
        let mut most = 0;
        for _ in 0..steps {
            if game.step_recorded().is_err() {
                break;
            }
            most = most.max(game.game.world.bytes() + game.game.physics.keep().bytes());
        }
        println!("{name}: {steps} steps, at most {most} bytes");
    }
}
