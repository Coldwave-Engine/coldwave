//! Hands on what they hold, read as a script reads them (`bone`: [`World::joint`]).

use std::sync::Arc;

use frost_assets::rig::{Local, Node, Rig};
use frost_core::{Entity, Place, Schema, Value, World};

use super::{long, sub, V};

/// A body with two arms of two bones, 0.3 each and a little bent (the elbow down), and a palm
/// 0.1 past each wrist. It faces +z and stands with both arms ahead.
fn body() -> Rig {
    let node = |name: &str, parent, t| Node {
        name: name.into(),
        parent,
        rest: Local::Parts { t, r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] },
    };
    let mut nodes = vec![node("chest", None, [0.0, 1.0, 0.0])];
    for (side, x) in [("l", 0.2), ("r", -0.2)] {
        let top = nodes.len();
        nodes.push(node(&format!("arm_{side}"), Some(0), [x, 0.0, 0.0]));
        nodes.push(node(&format!("elbow_{side}"), Some(top), [0.0, -0.1, 0.28]));
        nodes.push(node(&format!("hand_{side}"), Some(top + 1), [0.0, 0.1, 0.28]));
        nodes.push(node(&format!("palm_{side}"), Some(top + 2), [0.0, 0.0, 0.1]));
    }
    Rig { nodes, ..Default::default() }
}

struct Scene(World);

impl Scene {
    fn new() -> Self {
        let mut world = World::new();
        world.declare(frost_core::Space::Three.transform()).unwrap();
        world.declare(frost_core::parent_schema()).unwrap();
        world.declare(Schema::new("Mesh").field("file", Value::Str("body".into()))).unwrap();
        world.declare(frost_core::hand_schema()).unwrap();
        let rig = super::super::super::Skeleton(Arc::new(body()), Arc::new([]), Default::default());
        world.set_skeleton("body", Arc::new(rig));
        Self(world)
    }

    fn thing(&mut self, name: &str, at: V, yaw: f64) -> Entity {
        let e = self.0.spawn();
        self.0.name(e, name).unwrap();
        self.0.insert(e, self.0.component("Transform").unwrap()).unwrap();
        self.put(name, at, yaw);
        e
    }

    fn body(&mut self, name: &str, at: V, yaw: f64) {
        let e = self.thing(name, at, yaw);
        self.0.insert(e, self.0.component("Mesh").unwrap()).unwrap();
    }

    fn set(&mut self, e: Entity, part: &str, values: &[(&str, Value)]) {
        let part = self.0.component(part).unwrap();
        if !self.0.has(e, part) {
            self.0.insert(e, part).unwrap();
        }
        for (field, value) in values {
            self.0.set(e, part, field, value.clone()).unwrap();
        }
    }

    fn put(&mut self, name: &str, at: V, yaw: f64) {
        let e = self.0.named(name).unwrap();
        let turn = frost_core::quat::fields(frost_core::quat::turn(yaw, 0.0, 0.0));
        let place = at.map(|n| n as f32).into_iter().chain(turn);
        let fields: Vec<_> =
            ["x", "y", "z", "qx", "qy", "qz", "qw"].into_iter().zip(place.map(Value::F32)).collect();
        self.set(e, "Transform", &fields);
    }

    /// A hand of `of` on `to`, closed at once.
    fn hand(&mut self, of: &str, side: &str, to: &str, more: &[(&str, f32)]) -> Entity {
        let e = self.0.spawn();
        let text = |s: &str| Value::Str(s.to_owned());
        let mut values = vec![("of", text(of)), ("to", text(to)), ("ease", Value::F32(0.0))];
        values.push(("joint", text(&format!("hand_{side}"))));
        values.push(("mark", text(&format!("palm_{side}"))));
        values.extend(more.iter().map(|(field, n)| (*field, Value::F32(*n))));
        self.set(e, "Hand", &values);
        e
    }

    fn joint(&self, of: &str, joint: &str) -> Place {
        self.0.joint(self.0.named(of).unwrap(), joint).unwrap()
    }

    fn at(&self, of: &str, joint: &str) -> V {
        self.joint(of, joint).at
    }
}

fn near(a: V, b: V) -> bool {
    long(sub(a, b)) < 1e-5
}

#[test]
fn a_palm_is_on_its_point_of_a_thing_wherever_that_thing_and_the_body_are_put() {
    let mut scene = Scene::new();
    scene.body("ann", [3.0, 0.0, 1.0], 90.0);
    scene.thing("tray", [3.5, 1.1, 0.8], 30.0);
    let on = [0.05, 0.0, 0.1];
    let hand = scene.hand("ann", "l", "tray", &[("x", 0.05), ("z", 0.1)]);
    for (at, yaw) in [([3.5, 1.1, 0.8], 30.0), ([3.4, 1.3, 0.6], -80.0), ([3.3, 0.8, 1.0], 200.0)] {
        // Put there now and read now: no step between.
        scene.put("tray", at, yaw);
        let point =
            super::super::add(at, frost_core::quat::rotate(frost_core::quat::turn(yaw, 0.0, 0.0), on), 1.0);
        let palm = scene.at("ann", "palm_l");
        assert!(near(palm, point), "{palm:?} {point:?}");
        // Neither bone is longer, the wrist is as the pose holds it to the forearm, and the
        // elbow hangs, as the pose has it.
        let [arm, elbow, wrist] = ["arm_l", "elbow_l", "hand_l"].map(|joint| scene.at("ann", joint));
        let bone = 0.1f64.hypot(0.28);
        assert!((long(sub(elbow, arm)) - bone).abs() < 1e-5 && (long(sub(wrist, elbow)) - bone).abs() < 1e-5);
        assert!((long(sub(palm, elbow)) - 0.1f64.hypot(0.38)).abs() < 1e-5, "one with the forearm");
        assert!(elbow[1] < (arm[1] + palm[1]) / 2.0, "{elbow:?}");
    }
    // A body half as large again reaches as well; no `mark` is the joint itself, and no `to`
    // a point of the world.
    let ann = scene.0.named("ann").unwrap();
    scene.set(ann, "Transform", &["sx", "sy", "sz"].map(|field| (field, Value::F32(1.5))));
    scene.set(hand, "Hand", &[("mark", Value::Str(String::new())), ("to", Value::Str(String::new()))]);
    let world = [("x", 3.6), ("y", 1.4), ("z", 0.7)];
    scene.set(hand, "Hand", &world.map(|(field, n)| (field, Value::F32(n))));
    let wrist = scene.at("ann", "hand_l");
    assert!(near(wrist, [3.6, 1.4, 0.7]), "{wrist:?}");
}

#[test]
fn out_of_reach_the_arm_is_straight_and_stops_and_stretch_lengthens_both_bones_alike() {
    let mut scene = Scene::new();
    scene.body("ann", [0.0; 3], 0.0);
    scene.thing("tray", [0.2, 1.0, 5.0], 0.0);
    let hand = scene.hand("ann", "l", "tray", &[]);
    let bones = |scene: &Scene| {
        let [arm, elbow, wrist, palm] =
            ["arm_l", "elbow_l", "hand_l", "palm_l"].map(|joint| scene.at("ann", joint));
        (long(sub(elbow, arm)), long(sub(wrist, elbow)), long(sub(palm, wrist)), long(sub(palm, arm)))
    };
    let bone = 0.1f64.hypot(0.28);
    let (upper, lower, palm, whole) = bones(&scene);
    assert!((upper - bone).abs() < 1e-5 && (lower - bone).abs() < 1e-5 && (palm - 0.1).abs() < 1e-5);
    assert!((whole - bone - 0.1f64.hypot(0.38)).abs() < 1e-5, "straight: {whole}");
    // Up to a fifth longer: all of it here, and no more.
    scene.set(hand, "Hand", &[("stretch", Value::F32(1.2))]);
    let (upper, lower, palm, _) = bones(&scene);
    assert!((upper / bone - 1.2).abs() < 1e-5 && (lower / bone - 1.2).abs() < 1e-5, "{upper} {lower}");
    assert!((palm - 0.1).abs() < 1e-5, "the hand is as long as it was");
    // Only as much as it needs.
    scene.put("tray", [0.2, 1.0, 0.75], 0.0);
    let (upper, lower, ..) = bones(&scene);
    assert!(near(scene.at("ann", "palm_l"), [0.2, 1.0, 0.75]));
    assert!(upper / bone > 1.01 && upper / bone < 1.19 && (upper - lower).abs() < 1e-5, "{upper} {lower}");
    scene.put("tray", [0.2, 1.0, 0.6], 0.0);
    assert!((bones(&scene).0 - bone).abs() < 1e-5, "in reach it is no longer than it is");
}

#[test]
fn a_hand_takes_the_turn_it_is_told_on_the_thing_and_the_elbow_goes_round_by_its_angle() {
    let mut scene = Scene::new();
    scene.body("ann", [0.0; 3], 20.0);
    scene.thing("tray", [0.3, 1.1, 0.4], 50.0);
    let tilt = frost_core::quat::turn(0.0, 25.0, 10.0);
    let turn = frost_core::quat::fields(tilt);
    let fields: Vec<_> = ["qx", "qy", "qz", "qw"].into_iter().zip(turn).collect();
    let hand = scene.hand("ann", "l", "tray", &fields);
    let palm = scene.joint("ann", "palm_l");
    let wanted = frost_core::quat::mul(frost_core::quat::turn(50.0, 0.0, 0.0), tilt);
    let same: f64 = palm.turn.iter().zip(wanted).map(|(a, b)| a * b).sum();
    assert!(near(palm.at, [0.3, 1.1, 0.4]) && same.abs() > 1.0 - 1e-6, "{palm:?} {wanted:?}");
    // The elbow the other way: across the line from the shoulder to the wrist from here.
    let [arm, below, wrist] = ["arm_l", "elbow_l", "hand_l"].map(|joint| scene.at("ann", joint));
    scene.set(hand, "Hand", &[("elbow", Value::F32(180.0))]);
    let above = scene.at("ann", "elbow_l");
    assert!(near(scene.at("ann", "palm_l"), [0.3, 1.1, 0.4]) && near(scene.at("ann", "hand_l"), wrist));
    let middle = super::super::add(below, sub(above, below), 0.5);
    let along = super::super::unit(sub(wrist, arm)).unwrap();
    assert!(long(super::super::cross(sub(middle, arm), along)) < 1e-5 && above[1] > below[1] + 0.05);
}

#[test]
fn half_a_weight_is_half_way_and_none_is_the_pose() {
    let mut scene = Scene::new();
    scene.body("ann", [0.0; 3], 0.0);
    scene.thing("tray", [0.1, 1.2, 0.4], 0.0);
    let free = scene.at("ann", "palm_l");
    let hand = scene.hand("ann", "l", "tray", &[("weight", 0.5), ("qw", 1.0)]);
    let half = super::super::add(free, sub([0.1, 1.2, 0.4], free), 0.5);
    assert!(near(scene.at("ann", "palm_l"), half));
    scene.set(hand, "Hand", &[("weight", Value::F32(0.0))]);
    assert_eq!(scene.at("ann", "palm_l"), free);
    // With an `ease` it is as far as the step has closed it (`held`), whatever its weight.
    scene.set(hand, "Hand", &[("weight", Value::F32(1.0)), ("ease", Value::F32(0.1))]);
    assert_eq!(scene.at("ann", "palm_l"), free);
    frost_core::hands(&mut scene.0, 0.05);
    assert!(near(scene.at("ann", "palm_l"), half));
}

/// What one hand carries (it hangs from that hand's palm) the other holds too, at once and
/// whichever of the two was made first.
#[test]
fn a_hand_on_what_the_other_carries_is_on_it_in_the_same_step() {
    for first in ["l", "r"] {
        let mut scene = Scene::new();
        scene.body("ann", [1.0, 0.0, 0.0], 40.0);
        scene.thing("lever", [0.9, 1.2, 0.4], 0.0);
        let tray = scene.thing("tray", [0.05, 0.0, 0.05], 0.0);
        let text = |s: &str| Value::Str(s.to_owned());
        scene.set(tray, "Parent", &[("of", text("ann")), ("joint", text("palm_r"))]);
        for side in [first, if first == "l" { "r" } else { "l" }] {
            match side {
                "r" => scene.hand("ann", "r", "lever", &[]),
                _ => scene.hand("ann", "l", "tray", &[("x", 0.1)]),
            };
        }
        for at in [[0.9, 1.2, 0.4], [1.1, 0.9, 0.35]] {
            scene.put("lever", at, 0.0);
            assert!(near(scene.at("ann", "palm_r"), at));
            let handle =
                scene.0.place(tray).unwrap().compose(&Place { at: [0.1, 0.0, 0.0], ..Place::ORIGIN });
            let palm = scene.at("ann", "palm_l");
            assert!(near(palm, handle.at), "{first} first: {palm:?} {handle:?}");
        }
    }
}

/// Two bodies that hold each other's wrists: each goes to where the other's pose, before its
/// own hands, has it; and one may hold itself.
#[test]
fn two_bodies_hold_each_other_and_the_reading_ends() {
    let mut scene = Scene::new();
    scene.body("ann", [0.0; 3], 0.0);
    scene.body("bob", [0.0, 0.0, 1.0], 180.0);
    let free = ["ann", "bob"].map(|name| scene.at(name, "hand_r"));
    for (of, to) in [("ann", "bob"), ("bob", "ann")] {
        let hand = scene.hand(of, "l", to, &[]);
        scene.set(hand, "Hand", &[("on", Value::Str("hand_r".into()))]);
    }
    assert!(near(scene.at("ann", "palm_l"), free[1]) && near(scene.at("bob", "palm_l"), free[0]));
    let own = scene.hand("ann", "r", "ann", &[("x", 0.05), ("y", -0.2)]);
    scene.set(own, "Hand", &[("on", Value::Str("chest".into()))]);
    assert!(near(scene.at("ann", "palm_r"), [0.05, 0.8, 0.0]));
}

#[test]
fn what_a_hand_names_wrong_is_said_with_what_to_write() {
    let mut scene = Scene::new();
    scene.body("ann", [0.0; 3], 0.0);
    scene.thing("tray", [0.0; 3], 0.0);
    let hand = scene.hand("ann", "l", "tray", &[("held", 1.0)]);
    let check = |scene: &Scene| {
        super::super::super::checked(&scene.0, "game.toml".as_ref()).map_err(|refused| refused.to_string())
    };
    check(&scene).unwrap();
    for (field, wrong, right, said) in [
        ("of", "andy", "ann", "Hand.of `andy` names no thing"),
        ("joint", "elbow", "hand_l", "missing or ambiguous"),
        ("joint", "arm_l", "hand_l", "no two joints above it"),
        ("mark", "palm_r", "palm_l", "not under the joint `hand_l`"),
        ("to", "try", "tray", "names no thing with a Transform"),
        ("on", "handle", "", "a joint needs a loaded skinned Mesh"),
    ] {
        scene.set(hand, "Hand", &[(field, Value::Str(wrong.into()))]);
        let found = check(&scene).unwrap_err();
        assert!(found.contains("E0574") && found.contains(said), "{field}: {found}");
        scene.set(hand, "Hand", &[(field, Value::Str(right.into()))]);
        check(&scene).unwrap();
    }
    // Let go, it may name what is gone.
    scene.set(hand, "Hand", &[("to", Value::Str("gone".into())), ("weight", Value::F32(0.0))]);
    check(&scene).unwrap();
    assert!(scene.at("ann", "palm_l")[2] > 0.5, "and is as the pose has it");
}

/// In a game that runs, a hand that is wrong is let go and told once, until it is put right; a
/// client's change is refused for what it makes wrong and not for what was.
#[test]
fn a_hand_that_goes_wrong_while_a_game_runs_is_let_go() {
    let mut scene = Scene::new();
    scene.body("ann", [0.0; 3], 0.0);
    scene.thing("tray", [0.1, 1.2, 0.4], 0.0);
    let free = scene.at("ann", "palm_l");
    let hand = scene.hand("ann", "l", "tray", &[]);
    let (watch, path) = (super::super::super::Watch::default(), std::path::Path::new("game.toml"));
    watch.look(&scene.0);
    assert!(watch.warnings().is_empty());
    scene.set(hand, "Hand", &[("to", Value::Str("gone".into()))]);
    for _ in 0..3 {
        watch.look(&scene.0);
        scene.put("ann", [0.0; 3], 0.0);
    }
    let told = watch.warnings();
    assert!(told.len() == 1 && told[0].starts_with("W0474 Hand.to `gone`"), "{told:?}");
    assert_eq!(scene.at("ann", "palm_l"), free);
    // A joint of nothing is no point of the world.
    scene.set(hand, "Hand", &[("to", Value::Str(String::new())), ("on", Value::Str("lid".into()))]);
    assert_eq!(scene.at("ann", "palm_l"), free);
    scene.set(hand, "Hand", &[("to", Value::Str("gone".into())), ("on", Value::Str(String::new()))]);
    // What was wrong before a client's change is none of it, whatever else it moves; what the
    // change makes wrong is, beside it or in its place.
    watch.look(&scene.0);
    scene.put("tray", [0.1, 1.0, 0.4], 0.0);
    let other = scene.hand("ann", "r", "tray", &[]);
    watch.changed(&scene.0, path).unwrap();
    scene.set(other, "Hand", &[("to", Value::Str("gone".into()))]);
    let refused = watch.changed(&scene.0, path).unwrap_err().to_string();
    assert!(refused.contains("Hand.to `gone` names no thing"), "one more of the same: {refused}");
    scene.0.despawn(other);
    scene.set(hand, "Hand", &[("joint", Value::Str("arm_l".into()))]);
    let refused = watch.changed(&scene.0, path).unwrap_err().to_string();
    assert!(refused.contains("no two joints above it"), "{refused}");
    assert_eq!(watch.warnings().len(), 1);
    // Put right, it holds, and nothing is told any more.
    scene.set(hand, "Hand", &[("joint", Value::Str("hand_l".into())), ("to", Value::Str("tray".into()))]);
    watch.changed(&scene.0, path).unwrap();
    watch.look(&scene.0);
    assert!(watch.warnings().is_empty());
    assert!(near(scene.at("ann", "palm_l"), [0.1, 1.0, 0.4]));
}
