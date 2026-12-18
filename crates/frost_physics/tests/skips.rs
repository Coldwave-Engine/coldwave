//! A step looks only at the bodies somebody else wrote to: what the `physics.synced`
//! counter says, and that nothing a full look would have found is missed.

mod lab;

use frost_core::Value;
use lab::Lab;

/// One step, and how many entities it compared with their bodies.
fn looked_at(lab: &mut Lab) -> (u64, bool) {
    frost_profile::end_frame();
    lab.world.clear_events();
    let fine = lab.physics.step(&mut lab.world, 1.0 / 60.0).is_ok();
    frost_profile::end_frame();
    let counters = frost_profile::last_frame().counters;
    (
        counters.iter().find(|counter| counter.name == "physics.synced").map_or(0, |counter| counter.value),
        fine,
    )
}

#[test]
fn a_step_looks_at_the_bodies_somebody_wrote_to_and_at_no_other() {
    let mut lab = Lab::new();
    lab.wall((400.0, 0.0), (2000.0, 16.0));
    let crates: Vec<_> = (0..40).map(|at| lab.crate_at((at as f32 * 20.0, 100.0))).collect();
    assert_eq!(looked_at(&mut lab), (41, true), "the first time, everything");
    // They fall: every one of them is written each step, by this crate, and none is
    // looked at.
    let before = lab.get(crates[7], "Transform.y");
    assert_eq!(looked_at(&mut lab), (0, true));
    assert!(lab.get(crates[7], "Transform.y") < before);

    // A script moves one: that one is looked at, and its body is where it was put.
    lab.set(crates[7], "Transform.x", Value::F32(900.0));
    lab.set(crates[7], "Body.vy", Value::F32(0.0));
    assert_eq!(looked_at(&mut lab), (1, true));
    assert!((lab.get(crates[7], "Transform.x") - 900.0).abs() < 0.01);
    assert_eq!(looked_at(&mut lab), (0, true));

    // A new one is the only one looked at. One that goes leaves no trace on the rest,
    // so everything is.
    let late = lab.crate_at((0.0, 300.0));
    assert_eq!(looked_at(&mut lab), (1, true));
    lab.world.despawn(crates[3]);
    assert_eq!(looked_at(&mut lab), (41, true));
    assert_eq!(lab.physics.sizes().0, 41);
    let body = lab.world.component("Body").unwrap();
    lab.world.remove(late, body);
    assert_eq!(looked_at(&mut lab), (41, true), "it is a wall now");
    let still = lab.get(late, "Transform.y");
    assert_eq!(looked_at(&mut lab), (0, true));
    assert_eq!(lab.get(late, "Transform.y"), still);

    // A mistake is this step's and the next one's, until it is put right.
    lab.set(crates[9], "Collider.w", Value::F32(-1.0));
    assert_eq!(looked_at(&mut lab), (1, false));
    assert_eq!(looked_at(&mut lab), (1, false));
    assert_eq!(lab.physics.sizes().0, 40);
    lab.set(crates[9], "Collider.w", Value::F32(16.0));
    assert_eq!(looked_at(&mut lab), (1, true));
    assert_eq!((looked_at(&mut lab), lab.physics.sizes().0), ((0, true), 41));

    // A world put back from a copy is another world, whatever was written to it.
    let kept = lab.world.clone();
    looked_at(&mut lab);
    lab.world = kept;
    assert_eq!(looked_at(&mut lab), (41, true));
    assert_eq!(looked_at(&mut lab), (0, true));
}
