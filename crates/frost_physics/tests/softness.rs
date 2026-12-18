//! What `substeps` buys, in the numbers the reference gives: how far a stack sinks and
//! how far a loaded bridge's joints part at 4, 8 and 16 sub-steps.

mod lab;

use frost_core::Value;
use frost_physics::Settings;
use lab::Lab;

fn number(value: f32) -> Value {
    Value::F32(value)
}

/// Ten crates 16 across stacked on a floor: after ten seconds, how far below where it was
/// made the top one is, and how far any has gone sideways.
fn stack(substeps: u32) -> (f32, f32) {
    let mut lab = Lab::with(Settings { substeps, ..Settings::default() });
    lab.wall((240.0, 8.0), (480.0, 16.0));
    let size = [("Collider.w", number(16.0)), ("Collider.h", number(16.0))];
    let crates: Vec<_> =
        (0..10).map(|n| lab.spawn((240.0, 24.0 + 16.0 * n as f32), &["Collider", "Body"], &size)).collect();
    lab.step(600);
    let aside = crates.iter().map(|&one| (lab.place(one).0 - 240.0).abs()).fold(0.0, f32::max);
    (24.0 + 16.0 * 9.0 - lab.place(crates[9]).1, aside)
}

/// The outside report's bridge: 8 planks 18 long hinged end to end between two fixed
/// points, and 20 crates of density 4 let fall on it. Over ten seconds, the furthest any
/// hinge's two halves were apart.
fn bridge(substeps: u32) -> f32 {
    let mut lab = Lab::with(Settings { substeps, ..Settings::default() });
    let text = |value: &str| Value::Str(value.to_owned());
    for plank in 0..8 {
        let size = [("Collider.w", number(18.0)), ("Collider.h", number(6.0))];
        let made = lab.spawn((109.0 + 18.0 * plank as f32, 100.0), &["Collider", "Body"], &size);
        lab.world.name(made, &format!("p{plank}")).unwrap();
    }
    let mut hinge = |from: String, to: String, x: f32| {
        lab.spawn(
            (0.0, 0.0),
            &["Joint"],
            &[("Joint.from", text(&from)), ("Joint.to", text(&to)), ("Joint.x", number(x))],
        );
    };
    hinge("p0".into(), String::new(), -9.0);
    for plank in 1..8 {
        hinge(format!("p{}", plank - 1), format!("p{plank}"), 9.0);
    }
    hinge("p7".into(), String::new(), 9.0);
    for load in 0..20 {
        let at = (150.0 + (load % 4) as f32 * 17.0, 130.0 + (load / 4) as f32 * 17.0);
        let heavy =
            [("Collider.w", number(16.0)), ("Collider.h", number(16.0)), ("Collider.density", number(4.0))];
        lab.spawn(at, &["Collider", "Body"], &heavy);
    }
    let mut worst = 0.0f32;
    for _ in 0..600 {
        lab.step(1);
        for joint in lab.physics.joints() {
            worst = worst.max((joint.a.0 - joint.b.0).hypot(joint.a.1 - joint.b.1));
        }
    }
    worst
}

#[test]
fn more_sub_steps_buy_stiffer_contacts_and_joints() {
    // The outside report: a stack of 10 settled 3.2 low and a bridge's joints stretched,
    // and more sub-steps changed neither. Each doubling now quarters the stack's sink.
    let within = |value: f32, of: f32| (value - of).abs() <= 0.15 * of;
    for (substeps, low) in [(4, 3.2), (8, 0.8), (16, 0.2)] {
        let (sunk, aside) = stack(substeps);
        assert!(
            within(sunk, low),
            "{substeps} sub-steps: the top crate is {sunk} low, the reference says {low}"
        );
        assert!(aside < 1.0, "{substeps} sub-steps: the stack stands, {aside} aside");
    }
    // With too few it does not stand at all.
    assert!(stack(2).0 > 8.0, "{:?}", stack(2));
    for (substeps, apart) in [(4, 8.5), (8, 2.8), (16, 1.3)] {
        let gap = bridge(substeps);
        assert!(
            within(gap, apart),
            "{substeps} sub-steps: a hinge came {gap} apart, the reference says {apart}"
        );
    }
}
