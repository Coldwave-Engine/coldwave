//! A mover and the dynamic bodies it stands on: its weight is on them, they carry it,
//! and the physics says which one it is on.

mod lab;

use frost_core::{Entity, Queries, Value};
use lab::Lab;

fn text(value: &str) -> Value {
    Value::Str(value.to_owned())
}

fn sized(w: f32, h: f32) -> [(&'static str, Value); 2] {
    [("Collider.w", Value::F32(w)), ("Collider.h", Value::F32(h))]
}

/// A capsule 10 wide and 20 tall that is a mover, with a `Mover.mass`.
fn hero(lab: &mut Lab, at: (f32, f32), mass: f32) -> Entity {
    let capsule = [
        ("Collider.shape", text("capsule")),
        ("Collider.w", Value::F32(10.0)),
        ("Collider.h", Value::F32(20.0)),
    ];
    let hero = lab.spawn(at, &["Collider", "Mover"], &capsule);
    lab.set(hero, "Mover.mass", Value::F32(mass));
    hero
}

/// The outside report's seesaw: a plank 160 long hinged at its middle on a post, and
/// something set down 60 from the hinge. How far the plank has turned after 3 seconds.
fn seesaw(load: Option<f32>) -> f32 {
    let mut lab = Lab::new();
    lab.wall((240.0, 8.0), (480.0, 16.0));
    lab.wall((240.0, 40.0), (6.0, 48.0));
    let plank = lab.spawn((240.0, 67.0), &["Rotation", "Collider", "Body", "Joint"], &sized(160.0, 6.0));
    match load {
        Some(mass) => {
            let hero = hero(&mut lab, (300.0, 80.0), mass);
            lab.walk(hero, 0.0, 180, &[], 0.0);
            assert_eq!(lab.physics.ground(hero), Some(plank), "it stands on the plank");
            assert!(lab.flag(hero, "Mover.grounded"));
        }
        // A dynamic box of the mover's size, for comparison.
        None => {
            lab.spawn((300.0, 80.0), &["Collider", "Body"], &sized(10.0, 20.0));
            lab.step(180);
        }
    }
    lab.get(plank, "Rotation.angle")
}

#[test]
fn a_mover_weighs_on_a_seesaw_what_a_body_of_its_size_and_density_weighs() {
    let (none, one, two, body) = (seesaw(Some(0.0)), seesaw(Some(1.0)), seesaw(Some(2.0)), seesaw(None));
    // The plank rests on the post and gives a little under a load: the end goes down.
    assert!(none.abs() < 0.05, "a mover with no mass turns nothing: {none}");
    assert!(body < -0.4, "the box turns it: {body}");
    // A capsule 10 by 20 has 0.89 of the area of a box 10 by 20.
    assert!(one < 0.8 * body && one > 1.0 * body, "the mover turns it as the box does: {one} and {body}");
    assert!(two < one - 0.2, "and twice the mass turns it further: {two} after {one}");
}

/// A bridge of eight planks hinged end to end between two points of the world.
fn bridge(lab: &mut Lab) -> Vec<Entity> {
    let (count, long) = (8, 18.0);
    let planks: Vec<Entity> = (0..count)
        .map(|k| {
            let plank = lab.spawn(
                (100.0 + long * (k as f32 + 0.5), 100.0),
                &["Rotation", "Collider", "Body"],
                &sized(long, 6.0),
            );
            // Damped, so that it hangs still soon after it is let go and after a landing.
            lab.set(plank, "Body.damping", Value::F32(2.0));
            lab.world.name(plank, &format!("p{k}")).unwrap();
            plank
        })
        .collect();
    for k in 0..=count {
        let (from, to, x) = match k {
            0 => ("p0".to_owned(), String::new(), -long / 2.0),
            k if k == count => (format!("p{}", count - 1), String::new(), long / 2.0),
            k => (format!("p{}", k - 1), format!("p{k}"), long / 2.0),
        };
        let fields = [("Joint.from", text(&from)), ("Joint.to", text(&to)), ("Joint.x", Value::F32(x))];
        lab.spawn((0.0, 0.0), &["Joint"], &fields);
    }
    planks
}

#[test]
fn a_rope_bridge_sags_under_a_mover_and_holds_it() {
    let lowest = |mass: Option<f32>| {
        let mut lab = Lab::new();
        let planks = bridge(&mut lab);
        lab.step(120);
        let low = lab.place(planks[4]).1;
        let hero = mass.map(|mass| hero(&mut lab, (172.0, low + 14.0), mass));
        let mut air = 0;
        for step in 0..360 {
            match hero {
                Some(hero) => lab.walk(hero, 0.0, 1, &[], 0.0),
                None => lab.step(1),
            }
            if let Some(hero) = hero.filter(|_| step > 120) {
                air += u32::from(!lab.flag(hero, "Mover.grounded"));
                assert!(planks.contains(&lab.physics.ground(hero).unwrap()), "step {step}: on a plank");
            }
        }
        assert_eq!(air, 0, "it stands on the bridge all the while");
        planks.iter().map(|plank| lab.place(*plank).1).fold(f32::MAX, f32::min)
    };
    let (empty, light, heavy) = (lowest(None), lowest(Some(0.0)), lowest(Some(4.0)));
    assert!((empty - light).abs() < 0.05, "no mass, no sag: {empty} and {light}");
    assert!(heavy < empty - 2.0, "the bridge sags under a heavy mover: {heavy} from {empty}");
}

#[test]
fn a_dynamic_body_that_moves_carries_the_mover_on_it() {
    let mut lab = Lab::new();
    let floor = lab.wall((2000.0, 8.0), (4000.0, 16.0));
    lab.set(floor, "Collider.friction", Value::F32(0.0));
    // A cart with no wheels: a heavy slab that slides on a floor without friction.
    let cart = lab.spawn((100.0, 24.0), &["Collider", "Body"], &sized(64.0, 16.0));
    for (field, value) in [("Collider.friction", 0.0), ("Collider.density", 20.0), ("Body.vx", 120.0)] {
        lab.set(cart, field, Value::F32(value));
    }
    let hero = lab.mover((100.0, 48.0));
    assert_eq!(lab.physics.ground(hero), None, "nothing is known before the first step");
    for step in 0..180 {
        lab.walk(hero, 0.0, 1, &[], 0.0);
        let (on, under) = (lab.place(hero), lab.place(cart));
        assert!((on.0 - under.0).abs() < 0.01, "step {step}: mover at {}, cart at {}", on.0, under.0);
        assert!(lab.flag(hero, "Mover.grounded") && lab.physics.ground(hero) == Some(cart), "step {step}");
    }
    assert!(lab.place(cart).0 > 440.0, "the cart went on: {:?}", lab.place(cart));
    // It walks along the cart as on any floor, on top of the cart's own move.
    lab.walk(hero, 30.0, 30, &[], 0.0);
    let ahead = lab.place(hero).0 - lab.place(cart).0;
    assert!((ahead - 15.0).abs() < 0.2, "15 along the cart in half a second: {ahead}");
    // In the air it is on nothing, and on the floor it is on the floor.
    lab.walk(hero, 200.0, 12, &[0], 300.0);
    assert_eq!(lab.physics.ground(hero), None);
    lab.walk(hero, 200.0, 120, &[], 0.0);
    assert_eq!(lab.physics.ground(hero), Some(floor));
}

#[test]
fn mass_is_told_of_dynamic_bodies_only() {
    let mut lab = Lab::new();
    let floor = lab.wall((240.0, 8.0), (480.0, 16.0));
    let small = lab.spawn((100.0, 32.0), &["Collider", "Body"], &sized(32.0, 32.0));
    let dense = lab.spawn((200.0, 48.0), &["Collider", "Body"], &sized(64.0, 64.0));
    lab.set(dense, "Collider.density", Value::F32(3.0));
    let lift = lab.spawn((300.0, 100.0), &["Collider", "Body"], &[("Body.kind", text("kinematic"))]);
    let hero = lab.mover((400.0, 32.0));
    lab.step(1);
    // A box of one physics unit (32) a side at a density of 1 has a mass of 1.
    let mass = lab.physics.mass(small).unwrap();
    assert!((mass.mass - 1.0).abs() < 1e-4 && (mass.x - 100.0).abs() < 0.01, "{mass:?}");
    // A box turns about its middle as its mass times (w² + h²) / 12.
    assert!((mass.turning - 32.0 * 32.0 / 6.0).abs() < 0.5, "{mass:?}");
    assert!((lab.physics.mass(dense).unwrap().mass - 12.0).abs() < 1e-3);
    for other in [floor, lift, hero] {
        assert_eq!(lab.physics.mass(other), None);
    }
}
