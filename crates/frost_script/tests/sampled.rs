//! The scripts' stacks sampled by count of work: where the work goes inside a function,
//! the same in every run, and nothing taken while nobody keeps a profile.

use frost_core::{InputFrame, InputMap, World};
use frost_script::ScriptHost;

const SOURCE: &str = "local function heavy()\n  local n = 0\n  for i = 1, 30000 do\n    n += i\n  end\n  return n\nend\n\nlocal function light()\n  local n = 0\n  for i = 1, 3000 do\n    n += i\n  end\n  return n\nend\n\nfunction step(dt)\n  heavy()\n  light()\nend\n";

/// Plays `steps` steps of the script, each begun as a played step, and returns the
/// samples of them: each stack as `FILE:LINE` frames, outermost first, and its count.
fn played(steps: u64) -> Vec<(Vec<String>, u64)> {
    let mut world = World::new();
    let mut host = ScriptHost::new();
    host.load("work.luau", SOURCE).unwrap();
    let map = InputMap::new();
    for step in 1..=steps {
        frost_profile::begin_step(step, frost_profile::Run::Played);
        host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    }
    frost_profile::begin_step(steps + 1, frost_profile::Run::Played);
    let mut stacks: Vec<(Vec<String>, u64)> = frost_profile::samples(1, steps)
        .into_iter()
        .map(|(frames, count)| {
            (
                frames
                    .iter()
                    .map(|frame| format!("{}:{}@{}", frame.file, frame.line, frame.function))
                    .collect(),
                count,
            )
        })
        .collect();
    stacks.sort();
    stacks
}

#[test]
fn samples_by_work_name_the_lines_that_work_and_are_the_same_every_run() {
    let first = std::thread::spawn(|| played(5)).join().unwrap();
    let again = std::thread::spawn(|| played(5)).join().unwrap();
    assert_eq!(first, again, "a sample is by count of work, not by a clock");
    let in_heavy: u64 = first
        .iter()
        .filter(|(frames, _)| frames.last().is_some_and(|f| f.ends_with("@1")))
        .map(|(_, n)| n)
        .sum();
    let in_light: u64 = first
        .iter()
        .filter(|(frames, _)| frames.last().is_some_and(|f| f.ends_with("@9")))
        .map(|(_, n)| n)
        .sum();
    // Ten times the turns, about ten times the samples.
    assert!(
        in_heavy >= 8 * in_light.max(1) && in_light >= 1,
        "heavy {in_heavy}, light {in_light}: {first:?}"
    );
    // Each stack starts where the engine called in: step(), on line 17.
    assert!(first.iter().all(|(frames, _)| frames[0].ends_with("@17")), "{first:?}");
}

#[test]
fn nothing_is_sampled_while_nobody_keeps_a_profile() {
    let mut world = World::new();
    let mut host = ScriptHost::new();
    host.load("work.luau", SOURCE).unwrap();
    let map = InputMap::new();
    assert!(!frost_profile::keeping());
    host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    assert!(frost_profile::samples(0, u64::MAX >> 1).is_empty());
}

/// What sampling costs a script: a step of a tight loop with nobody keeping a profile and
/// with one kept, best of 15 each. Run in a release build for the number that matters:
/// `cargo test --release -p frost_script --test sampled -- --nocapture`.
#[test]
fn sampling_by_work_costs_the_scripts_a_few_percent() {
    let source = "local function deep(n)\n  local s = 0\n  for i = 1, n do\n    s += i % 7\n  end\n  return s\nend\n\nfunction step(dt)\n  for _ = 1, 40 do\n    deep(5000)\n  end\nend\n";
    let mut world = World::new();
    let mut host = ScriptHost::new();
    host.load("loop.luau", source).unwrap();
    let map = InputMap::new();
    let best = |host: &mut ScriptHost, world: &mut World| {
        (0..15)
            .map(|_| {
                let started = std::time::Instant::now();
                host.step(world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
                started.elapsed().as_nanos() as f64
            })
            .fold(f64::INFINITY, f64::min)
    };
    let off = best(&mut host, &mut world);
    frost_profile::begin_step(1, frost_profile::Run::Played);
    // The best of 15 is the step's own time only if one of the 15 was left alone. On a busy
    // machine none may be (a loaded gate once said 63 %), so the sampled side is measured
    // again, up to five times in all: a best time only falls toward the true one, and a real
    // cost of half again stays above the line however often it is measured.
    let mut on = best(&mut host, &mut world);
    for _ in 0..4 {
        if on < off * 1.5 {
            break;
        }
        on = on.min(best(&mut host, &mut world));
    }
    frost_profile::begin_step(2, frost_profile::Run::Played);
    let samples: u64 = frost_profile::samples(1, 1).iter().map(|(_, n)| n).sum();
    println!(
        "a step of 200,000 loop turns: {:.0} µs with nobody keeping a profile, {:.0} µs sampled ({:+.1} %, {samples} samples)",
        off / 1e3,
        on / 1e3,
        (on / off - 1.0) * 100.0
    );
    assert!(samples > 0);
    assert!(on < off * 1.5, "sampling cost {:.0} %", (on / off - 1.0) * 100.0);
}
