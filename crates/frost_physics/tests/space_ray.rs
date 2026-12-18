//! What a ray meets in 3D: the first solid collider on its line (one it starts inside, at
//! once), never a sensor, one it ignores or one on a layer it does not look at.
#![cfg(feature = "3d")]

mod lab3d;

use frost_core::{Probe3d, Value};
use lab3d::Lab;

/// A floor whose top is at 0, a crate of 1 metre resting on it at x = 0, and a sensor
/// over the crate.
fn room() -> (Lab, frost_core::Entity, frost_core::Entity) {
    let mut lab = Lab::new();
    let floor = lab.wall([0.0, -0.5, 0.0], [10.0, 1.0, 10.0]);
    let crate_ = lab.spawn([0.0, 0.5, 0.0], &["Collider", "Body"], &[]);
    lab.spawn([0.0, 3.0, 0.0], &["Collider"], &[("Collider.sensor", Value::Bool(true))]);
    lab.physics.settle(&lab.world).unwrap();
    (lab, floor, crate_)
}

#[test]
fn a_ray_meets_the_first_solid_collider_and_says_where_and_which_way_it_faces() {
    let (lab, floor, crate_) = room();
    let asked = lab.physics.queries();
    // Down through the sensor onto the crate's top, a quarter of the way along.
    let hit = asked.ray3d([0.0, 6.0, 0.0], [0.0, -2.0, 0.0], 0xffff, None).unwrap();
    assert_eq!(hit.entity, crate_);
    assert!((hit.at[1] - 1.0).abs() < 1e-3 && (hit.fraction - 5.0 / 8.0).abs() < 1e-3, "{hit:?}");
    assert!((hit.normal[1] - 1.0).abs() < 1e-3, "{hit:?}");
    // Passing over the crate, the floor; and from inside the crate, the crate at once, as
    // in 2D, unless it is passed over.
    let hit = asked.ray3d([0.0, 6.0, 0.0], [0.0, -2.0, 0.0], 0xffff, Some(crate_)).unwrap();
    assert_eq!((hit.entity, hit.at[1].abs() < 1e-3), (floor, true), "{hit:?}");
    let hit = asked.ray3d([0.0, 0.5, 0.0], [0.0, -2.0, 0.0], 0xffff, None).unwrap();
    assert_eq!((hit.entity, hit.fraction), (crate_, 0.0), "{hit:?}");
    let hit = asked.ray3d([0.0, 0.5, 0.0], [0.0, -2.0, 0.0], 0xffff, Some(crate_)).unwrap();
    assert_eq!(hit.entity, floor, "{hit:?}");
    // From the side, the crate's face towards the viewer is met facing +z.
    let hit = asked.ray3d([0.0, 0.5, 5.0], [0.0, 0.5, -5.0], 0xffff, None).unwrap();
    assert_eq!(hit.entity, crate_);
    assert!((hit.at[2] - 0.5).abs() < 1e-3 && (hit.normal[2] - 1.0).abs() < 1e-3, "{hit:?}");
    // Nothing on the line, and a line of no length, meet nothing.
    assert_eq!(asked.ray3d([20.0, 6.0, 0.0], [20.0, 1.0, 0.0], 0xffff, None), None);
    assert_eq!(asked.ray3d([0.0, 6.0, 0.0], [0.0, 6.0, 0.0], 0xffff, None), None);
}

#[test]
fn a_ray_looks_at_the_layers_of_its_mask_only() {
    let (mut lab, floor, crate_) = room();
    lab.set(crate_, "Collider.layer", Value::I32(2));
    lab.step(1);
    let asked = lab.physics.queries();
    assert_eq!(asked.ray3d([0.0, 6.0, 0.0], [0.0, -2.0, 0.0], 1, None).map(|hit| hit.entity), Some(floor));
    assert_eq!(asked.ray3d([0.0, 6.0, 0.0], [0.0, -2.0, 0.0], 2, None).map(|hit| hit.entity), Some(crate_));
    assert_eq!(asked.ray3d([0.0, 6.0, 0.0], [0.0, -2.0, 0.0], 4, None), None);
}

/// The 2D questions answer nothing from 3D physics: the script host says so before it
/// asks them.
#[test]
fn a_3d_simulation_answers_no_2d_question() {
    let (lab, _, crate_) = room();
    let asked = lab.physics.queries();
    assert_eq!(asked.ray((0.0, 6.0), (0.0, -2.0), 0xffff, None), None);
    assert_eq!(asked.mass(crate_), None);
}

/// 2D's `a_ray_says_where_it_met_what_and_an_overlap_lists_entities_in_slot_order`, with
/// 3D's box cast beside it.
#[test]
fn a_box_cast_says_where_it_met_what_and_an_overlap_lists_entities_in_slot_order() {
    let mut lab = Lab::new();
    let floor = lab.wall([0.0, -0.5, 0.0], [20.0, 1.0, 20.0]);
    let near = lab.spawn([3.0, 0.5, 0.0], &["Collider", "Body"], &[]);
    let far = lab.spawn([5.0, 0.5, 0.0], &["Collider", "Body"], &[]);
    let sensor = lab.spawn([4.0, 0.5, 0.0], &["Collider"], &[("Collider.sensor", Value::Bool(true))]);
    lab.physics.settle(&lab.world).unwrap();
    let asked = lab.physics.queries();

    // A box of 0.5 moved 8 metres along x from x = -2 meets the near crate's face at 2.5:
    // its own face at -1.75 goes 4.25 of 8.
    let hit = asked.cast3d(Probe3d::Box, [-2.0, 0.5, 0.0], [0.5; 3], [8.0, 0.0, 0.0], 0xffff, None).unwrap();
    assert_eq!(hit.entity, near);
    assert!((hit.fraction - 4.25 / 8.0).abs() < 0.01, "{hit:?}");
    assert!((hit.at[0] - 2.5).abs() < 0.02 && (hit.normal[0] + 1.0).abs() < 0.01, "{hit:?}");
    // Passing over the near crate, the far one; one that starts in a crate meets it at 0.
    let hit =
        asked.cast3d(Probe3d::Box, [-2.0, 0.5, 0.0], [0.5; 3], [8.0, 0.0, 0.0], 0xffff, Some(near)).unwrap();
    assert_eq!(hit.entity, far);
    let hit = asked.cast3d(Probe3d::Box, [3.0, 0.5, 0.0], [0.5; 3], [0.0, 0.0, 3.0], 0xffff, None).unwrap();
    assert_eq!((hit.entity, hit.fraction), (near, 0.0));
    // Over everything, nothing; a move of nothing, nothing; on no layer, nothing.
    assert_eq!(asked.cast3d(Probe3d::Box, [-2.0, 5.0, 0.0], [0.5; 3], [8.0, 0.0, 0.0], 0xffff, None), None);
    assert_eq!(asked.cast3d(Probe3d::Box, [-2.0, 0.5, 0.0], [0.5; 3], [0.0; 3], 0xffff, None), None);
    assert_eq!(asked.cast3d(Probe3d::Box, [-2.0, 0.5, 0.0], [0.5; 3], [8.0, 0.0, 0.0], 0, None), None);

    assert_eq!(
        asked.overlap3d(Probe3d::Box, [4.0, 0.5, 0.0], [3.0, 0.4, 0.4], 0xffff, None),
        [near, far],
        "the sensor is not seen"
    );
    assert_eq!(
        asked.overlap3d(Probe3d::Box, [4.0, 0.0, 0.0], [3.0, 0.4, 0.4], 0xffff, None),
        [floor, near, far]
    );
    assert_eq!(
        asked.overlap3d(Probe3d::Box, [4.0, 0.0, 0.0], [3.0, 0.4, 0.4], 0xffff, Some(near)),
        [floor, far]
    );
    assert!(asked.overlap3d(Probe3d::Box, [4.0, 5.0, 0.0], [3.0, 0.4, 0.4], 0xffff, None).is_empty());
    let _ = sensor;
}
