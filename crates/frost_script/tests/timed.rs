//! What timing the engine calls a script makes costs: the same script with nobody keeping
//! spans (an exported player) and with a step begun (`frost dev`, `frost serve`, `frost bench`).
//! Run in a release build for the numbers that matter: `cargo test --release -p
//! frost_script --test timed -- --nocapture`.

use std::time::Instant;

use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

/// How many calls each step makes, of `find` (timed) and of `has` (not timed).
const CALLS: usize = 20_000;

fn source(call: &str) -> String {
    format!(
        "function step(dt)\n  local ant = find(\"ant\")\n  for _ = 1, {CALLS} do\n    {call}\n  end\nend\n"
    )
}

/// Best of at most 30 steps; a finite limit stops sampling on the first pass.
/// An unbounded calibration takes all 30 so a delayed baseline cannot hide overhead.
fn each_call(host: &mut ScriptHost, world: &mut World, limit: f64) -> (f64, u32) {
    let map = InputMap::new();
    let mut fastest = f64::MAX;
    let mut samples = 0;
    for _ in 0..30 {
        let started = Instant::now();
        host.step(world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
        fastest = fastest.min(started.elapsed().as_nanos() as f64 / CALLS as f64);
        samples += 1;
        if fastest < limit {
            break;
        }
    }
    (fastest, samples)
}

#[test]
fn a_timed_call_costs_little_and_nothing_while_nobody_keeps_spans() {
    let mut world = World::new();
    let ant = world.declare(Schema::new("Ant").field("n", Value::I32(0))).unwrap();
    let entity = world.spawn();
    world.insert(entity, ant).unwrap();
    world.name(entity, "ant").unwrap();
    let host = |call: &str| {
        let mut host = ScriptHost::new();
        host.load("calls.luau", &source(call)).unwrap();
        host
    };
    let (mut finds, mut hases) = (host("find(\"ant\")"), host("has(ant, \"Ant\")"));

    assert!(!frost_profile::keeping());
    let (find_off, _) = each_call(&mut finds, &mut world, f64::NEG_INFINITY);
    let (has_off, _) = each_call(&mut hases, &mut world, f64::NEG_INFINITY);
    frost_profile::begin_step(1, frost_profile::Run::Played);
    let (find_on, samples) = each_call(&mut finds, &mut world, find_off + 2_000.0);
    let (has_on, _) = each_call(&mut hases, &mut world, f64::NEG_INFINITY);
    println!(
        "find: {find_off:.0} ns a call with nobody keeping spans, {find_on:.0} ns timed ({:+.0} ns); has, never timed: {has_off:.0} and {has_on:.0} ns",
        find_on - find_off
    );
    // The calls are all there, in one place, on the line that made them.
    frost_profile::begin_step(2, frost_profile::Run::Played);
    let kept = frost_profile::step_times(1).unwrap();
    let found =
        kept.spans.iter().find(|span| span.name == "find" && span.at.as_deref() == Some("calls.luau:4"));
    assert_eq!(found.map(|span| span.count), Some(samples * CALLS as u32));
    assert!(find_on - find_off < 2_000.0, "a timed call costs {:.0} ns more", find_on - find_off);
}

#[test]
fn engine_calls_are_profiled_only_when_somebody_keeps_spans() {
    let mut world = World::new();
    let entity = world.spawn();
    world.name(entity, "ant").unwrap();
    let mut host = ScriptHost::new();
    host.load("calls.luau", &source("find(\"ant\")")).unwrap();
    let map = InputMap::new();
    let input = InputFrame::new(1, &map);
    assert!(!frost_profile::keeping());
    host.step(&mut world, &input, &map, 1.0 / 60.0).unwrap();
    frost_profile::end_frame();
    assert!(
        frost_profile::last_frame().spans.iter().all(|span| span.name != "find"),
        "an exported player does not time engine calls"
    );
    frost_profile::begin_step(1, frost_profile::Run::Played);
    host.step(&mut world, &input, &map, 1.0 / 60.0).unwrap();
    let kept = frost_profile::step_times(1).unwrap();
    let found =
        kept.spans.iter().find(|span| span.name == "find" && span.at.as_deref() == Some("calls.luau:4"));
    assert_eq!(found.map(|span| span.count), Some(CALLS as u32));
}
