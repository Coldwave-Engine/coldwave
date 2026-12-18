//! Guard a load's line lookups against reading the text again for each one. What
//! is counted is the steps taken to find lines (`load::looked`): each byte of text read
//! and each line end compared. No clock is asked, so a busy machine changes nothing
//! (as a ratio of two wall-clock times this failed at load 16 to 39).

use std::fmt::Write;

use frost_core::{Schema, Value, World};

use crate::load::looked;

fn scene(count: usize) -> String {
    let mut text = String::new();
    for i in 0..count {
        writeln!(text, "[r{i}]\nTransform = {{ x = {}, y = {} }}", i % 1900, i % 1000).unwrap();
    }
    text
}

/// The steps one load of `count` things took to find its lines, and the text's bytes.
fn steps(count: usize) -> (u64, u64) {
    let text = scene(count);
    let mut world = World::new();
    world.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    looked::take();
    crate::load(&mut world, &text).unwrap();
    let steps = looked::take();
    assert_eq!(world.entity_count(), count);
    // Loading is still in name order, even though the text's numeric suffixes are not.
    assert_eq!(world.name_of(world.entity_at(2).unwrap()), Some("r10"));
    let entity = world.named(&format!("r{}", count - 1)).unwrap();
    let transform = world.component("Transform").unwrap();
    assert_eq!(world.get(entity, transform, "x"), Ok(Value::F32(((count - 1) % 1900) as f32)));
    (steps, text.len() as u64)
}

#[test]
fn four_times_the_scene_does_not_take_quadratic_time() {
    let mut taken = Vec::new();
    for count in [5_000_usize, 20_000] {
        let (steps, bytes) = steps(count);
        // One pass over the text finds where its lines end. Then each thing asks four
        // lines (its name, its part, two fields), each a binary search of the line ends:
        // one comparison a bit of their count and one more, at most. The old prefix scan
        // read half the text for each instead: thousands of times this at 20,000 things.
        let lines = 2 * count;
        let each = u64::from(usize::BITS - lines.leading_zeros()) + 1;
        let most = bytes + 4 * count as u64 * each;
        assert!(steps <= most, "{count} things: {steps} steps to find lines, at most {most}");
        assert!(steps >= bytes, "{count} things: the lookups are counted ({steps} steps, {bytes} bytes)");
        taken.push(steps);
    }
    // Four times the things: four times the steps and two comparisons more each, far
    // from the sixteen times of a scan.
    assert!(taken[1] <= taken[0] * 5, "5k: {} steps; 20k: {} steps", taken[0], taken[1]);
}
