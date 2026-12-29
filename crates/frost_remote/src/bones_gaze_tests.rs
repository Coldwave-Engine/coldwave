//! Heads that look, read as a script and a picture read them.

use std::sync::Arc;

use frost_assets::rig::{Node, Rig};
use frost_core::Schema;

use super::super::super::nodes;
use super::*;

/// A chest that leans a quarter to its left, a neck, a head and two eyes; the rig of an
/// exporter whose y is not up: its root lies on its back and the chest makes it stand.
fn body() -> Rig {
    let node = |name: &str, parent, t, r| Node {
        name: name.into(),
        parent,
        rest: Local::Parts { t, r, s: [1.0; 3] },
    };
    let none = [0.0, 0.0, 0.0, 1.0];
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let nodes = vec![
        node("root", None, [0.0; 3], [-half, 0.0, 0.0, half]),
        node("chest", Some(0), [0.0, 0.0, 1.2], [half, 0.0, 0.0, half]),
        node("neck_01", Some(1), [0.0, 0.2, 0.0], none),
        node("Head", Some(2), [0.0, 0.1, 0.0], none),
        node("Eye_L", Some(3), [0.03, 0.08, 0.09], none),
        node("Eye_R", Some(3), [-0.03, 0.08, 0.09], none),
        node("eyebrow_L", Some(3), [0.03, 0.1, 0.1], none),
        node("eyelid_L", Some(4), [0.0, 0.0, 0.01], none),
    ];
    Rig { nodes, ..Default::default() }
}

fn world(rig: &Rig) -> (World, Entity) {
    let mut world = World::new();
    let transform = world.declare(frost_core::Space::Three.transform()).unwrap();
    let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str("body".into()))).unwrap();
    let gaze = world.declare(frost_core::gaze_schema()).unwrap();
    let skeleton = super::super::super::Skeleton(Arc::new(rig.clone()), Arc::new([]), Default::default());
    world.set_skeleton("body", Arc::new(skeleton));
    let e = world.spawn();
    for part in [transform, mesh, gaze] {
        world.insert(e, part).unwrap();
    }
    world.set(e, gaze, "blink", Value::F32(0.0)).unwrap();
    (world, e)
}

fn set(world: &mut World, e: Entity, fields: &[(&str, f32)]) {
    let gaze = world.component("Gaze").unwrap();
    for (field, value) in fields {
        world.set(e, gaze, field, Value::F32(*value)).unwrap();
    }
}

/// The weight is of the turning: a blink that has begun shuts the lids all the way.
#[test]
fn half_a_gaze_blinks_whole() {
    let art = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/art/mia.glb");
    let none = |_: &str| Err("no such file".to_owned());
    let model = crate::cooking::cooked_model(art.as_ref(), &std::fs::read(art).unwrap(), &none).unwrap();
    let rig = model.rig.unwrap();
    let (mut world, e) = world(&rig);
    let lid = rig.shapes.iter().position(|shape| shape.name == "eyeBlinkLeft").unwrap();
    for weight in [0.0, 0.5, 1.0] {
        set(&mut world, e, &[("weight", weight), ("blinked", 0.07)]);
        assert_eq!(nodes(&rig, &[], &world, e, &[]).shapes[lid], 1.0, "at {weight}");
    }
}

/// Which way the front of a node points in the model, from its rest.
fn front(rig: &Rig, placed: &[[f32; 16]], node: usize) -> [f64; 3] {
    let rest = rig.pose(None, 0.0);
    let undo = conj(Mat4(rest[node]).place().turn);
    quat::rotate(mul(Mat4(placed[node]).place().turn, undo), [0.0, 0.0, 1.0])
}

#[test]
fn it_looks_at_a_place_with_its_eyes_and_its_head_a_share_of_the_way() {
    let rig = body();
    let (mut world, e) = world(&rig);
    // Up and to its left, within reach: 30 degrees, and 20 up.
    set(&mut world, e, &[("x", 5.0), ("y", 1.58 + 3.6), ("z", 8.66)]);
    frost_core::gazes(&mut world, 0, 0.0);
    let placed = nodes(&rig, &[], &world, e, &[]).nodes;
    let eye = [4, 5].map(|node| front(&rig, &placed, node));
    let way = |x: f64, y: f64, z: f64| {
        let long = (x * x + y * y + z * z).sqrt();
        [x / long, y / long, z / long]
    };
    let to = way(5.0, 3.6, 8.57);
    for eye in eye {
        let off = (0..3).map(|c| (eye[c] - to[c]).powi(2)).sum::<f64>().sqrt();
        assert!(off < 0.035, "within what the eyes wander: {eye:?} {to:?}");
    }
    let head = front(&rig, &placed, 3);
    assert!(head[0] > 0.2 && head[0] < 0.42 && head[1] > 0.1 && head[1] < 0.3, "{head:?}");
    let neck = front(&rig, &placed, 2);
    assert!(neck[0] > 0.05 && neck[0] < head[0], "the neck a part of it: {neck:?}");
    assert_eq!(placed[1], rig.pose(None, 0.0)[1], "and the chest none");
}

#[test]
fn a_gaze_of_no_weight_is_the_pose_to_the_bit() {
    let rig = body();
    let (mut world, e) = world(&rig);
    set(&mut world, e, &[("x", 5.0), ("z", 5.0), ("weight", 0.0), ("blink", 0.01)]);
    for at in 0..30 {
        frost_core::gazes(&mut world, at, 1.0 / 60.0);
        assert_eq!(nodes(&rig, &[], &world, e, &[]).nodes, rig.pose(None, 0.0));
    }
}

#[test]
fn a_joint_read_is_the_joint_drawn_and_a_kept_pose_follows_the_gaze() {
    let rig = body();
    let (mut world, e) = world(&rig);
    set(&mut world, e, &[("z", 5.0)]);
    let mut last = None;
    // Eyes hold still between two darts, so what they look at moves, a little each step.
    for x in 0..20_u8 {
        set(&mut world, e, &[("x", 5.0 - 0.1 * f32::from(x))]);
        frost_core::gazes(&mut world, x.into(), 1.0 / 60.0);
        let drawn = nodes(&rig, &[], &world, e, &[]).nodes[4];
        let read = world.skeleton_of(e).unwrap().joint(&world, e, "Eye_L", &[]).unwrap();
        assert_eq!(read, Mat4(drawn).place());
        assert_ne!(last.replace(read), Some(read), "it goes after what moves");
    }
}

#[test]
fn a_model_with_no_eyes_to_turn_looks_by_its_shapes_and_blinks_by_them() {
    // Mia, her eyes no joints of a head any more, and a shape of hers for the face they look
    // aside by.
    let art = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/art/mia.glb");
    let none = |_: &str| Err("no such file".to_owned());
    let model = crate::cooking::cooked_model(art.as_ref(), &std::fs::read(art).unwrap(), &none).unwrap();
    let mut rig = model.rig.unwrap();
    for node in &mut rig.nodes {
        node.name = node.name.replace("Eye", "Ball");
    }
    assert!(!sight(&rig, &rig.locals_mixed(&[])).unwrap().eyes, "her head goes all the way");
    let face = rig.clips.iter_mut().find(|clip| clip.name == "face.jawOpen").unwrap();
    face.name = "face.lookLeft".into();
    let (mut world, e) = world(&rig);
    set(&mut world, e, &[("x", 5.0), ("y", 0.26), ("z", 8.66), ("blink", 4.0)]);
    frost_core::gazes(&mut world, 0, 0.0);
    let weight = |world: &World, name: &str| {
        let at = rig.shapes.iter().position(|shape| shape.name == name).unwrap();
        nodes(&rig, &[], world, e, &[]).shapes[at]
    };
    let aside = weight(&world, "jawOpen");
    assert!((0.36..0.5).contains(&aside), "12 degrees of 28, and what they wander: {aside}");
    assert_eq!(weight(&world, "eyeBlinkLeft"), 0.0);
    // In the middle of a blink.
    set(&mut world, e, &[("blinked", 0.07)]);
    assert_eq!(["eyeBlinkLeft", "eyeBlinkRight"].map(|name| weight(&world, name)), [1.0, 1.0]);
}

#[test]
fn one_with_no_head_says_which_joints_it_has() {
    let mut rig = body();
    rig.nodes.truncate(3);
    let said = sight(&rig, &rig.locals_mixed(&[])).unwrap_err();
    assert_eq!(
        said,
        "E0574: no joint's name ends in `head`; say which it is in the model's rig file, NAME.rig.toml beside it, as `head = \"JOINT\"` (root, chest, neck_01)"
    );
    // What the rig file says is the head, whatever the names are.
    rig.head = Some(2);
    assert!(!sight(&rig, &rig.locals_mixed(&[])).unwrap().eyes);
}

/// What hangs beside an eye is none, and turns and shifts nothing.
#[test]
fn an_eyepatch_is_no_eye() {
    let bare = body();
    let mut worn = body();
    for name in ["eyepatch", "eyeglasses_L"] {
        let rest = Local::Parts { t: [0.0, 0.5, 0.0], r: [0.0, 0.0, 0.0, 1.0], s: [1.0; 3] };
        worn.nodes.push(Node { name: name.into(), parent: Some(3), rest });
    }
    let at = |rig: &Rig| sight(rig, &rig.locals_mixed(&[])).unwrap().place.at;
    assert_eq!(at(&bare), at(&worn));
}

/// One head has one `Gaze`, of who is there at what is there: else a project is refused as it
/// loads, and a game that runs leaves that one out, tells it for as long as it is so and goes on.
#[test]
fn a_gaze_that_is_wrong_is_refused_as_a_project_loads_and_left_out_while_it_runs() {
    let (mut world, e) = world(&body());
    let gaze = world.component("Gaze").unwrap();
    let watch = super::super::super::Watch::default();
    let loaded = |world: &World| {
        super::super::super::checked(world, "game.toml".as_ref()).map_err(|refused| refused.to_string())
    };
    world.name(e, "ann").unwrap();
    let other = world.spawn();
    world.insert(other, gaze).unwrap();
    let wrong = |world: &mut World, thing: Entity, texts: &[(&str, &str)], tells: &str| {
        for (field, text) in texts {
            world.set(thing, gaze, field, Value::Str((*text).to_owned())).unwrap();
        }
        let refused = loaded(world).unwrap_err();
        assert!(refused.contains("E0574") && refused.contains(tells), "{refused}");
        for at in 0..3 {
            frost_core::gazes(world, at, 1.0 / 60.0);
            watch.look(world);
        }
        let said = watch.warnings();
        assert!(said.len() == 1 && said[0].contains(tells), "{said:?}");
        nodes(&body(), &[], world, e, &[]);
    };
    wrong(&mut world, other, &[("of", "ann")], "two Gazes turn ann's head; keep one");
    wrong(&mut world, other, &[("of", "bob")], "Gaze.of `bob` names no thing");
    world.despawn(other);
    wrong(&mut world, e, &[("to", "bob")], "Gaze.to `bob` names no thing with a Transform");
    wrong(&mut world, e, &[("to", ""), ("on", "Head")], "Gaze.to `` names no thing with a Transform");
    wrong(&mut world, e, &[("to", "ann"), ("on", "Haed")], "joint `Haed` is missing");
    // Let go, or with the joint it has, it is right, and nothing is told any more.
    set(&mut world, e, &[("weight", 0.0)]);
    assert_eq!(loaded(&world), Ok(()));
    set(&mut world, e, &[("weight", 1.0)]);
    world.set(e, gaze, "on", Value::Str("Head".to_owned())).unwrap();
    assert_eq!(loaded(&world), Ok(()));
    watch.look(&world);
    assert_eq!(watch.warnings(), [] as [String; 0]);
    // What it looks at loses its place and gets it again: nothing else of the world changed.
    let (transform, seen) = (world.component("Transform").unwrap(), world.spawn());
    world.name(seen, "lamp").unwrap();
    world.insert(seen, transform).unwrap();
    for (field, text) in [("to", "lamp"), ("on", "")] {
        world.set(e, gaze, field, Value::Str(text.to_owned())).unwrap();
    }
    for there in [true, false, true] {
        if there {
            world.insert(seen, transform).unwrap();
        } else {
            assert!(world.remove(seen, transform));
        }
        watch.look(&world);
        assert_eq!(watch.warnings().len(), usize::from(!there), "there: {there}");
    }
}

/// A room with this many people who look about, and rules that roll a number each step but
/// while they pause.
fn room(people: usize) -> crate::Session {
    let project = "space = \"3d\"\nscene = \"scene.toml\"\nscripts = [\"rules.luau\"]\n";
    let person =
        |n| format!("[p{n}]\nTransform = {{ x = {n} }}\nMesh = {{ file = \"mia.glb\" }}\nGaze = {{}}\n");
    let scene = "[dice]\nTransform = {}\n".to_owned() + &(0..people).map(person).collect::<String>();
    let rules = "state.at = 0\nfunction step()\n    state.at += 1\n    local paused = state.at > 100 and state.at <= 300\n    physics.pause(paused)\n    if not paused then set(find(\"dice\"), \"Transform\", \"x\", math.random()) end\nend\n";
    let mia = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/art/mia.glb");
    let files = [
        ("game.toml", project.as_bytes().to_vec()),
        ("scene.toml", scene.into_bytes()),
        ("rules.luau", rules.as_bytes().to_vec()),
        ("mia.glb", std::fs::read(mia).unwrap()),
    ];
    let files = files.map(|(name, bytes)| (name.to_owned(), bytes)).to_vec();
    crate::Session::from_files("game.toml".as_ref(), files).unwrap()
}

/// Eyes are a picture: the rules roll the same numbers whoever looks about, and none of them
/// goes by while the rules pause.
#[test]
fn eyes_that_wander_and_blink_leave_the_rules_their_dice() {
    let stands = |people| -> Vec<u64> {
        let mut game = room(people);
        let step = |_| {
            game.step().unwrap();
            game.random_stands()
        };
        (0..600).map(step).collect()
    };
    let alone = stands(0);
    assert!(alone[99] == alone[299] && alone[299] != alone[300], "the rules roll, and pause");
    for people in [1, 3] {
        assert!(alone == stands(people), "with {people} who look about");
    }
}

#[test]
fn eyes_put_back_to_a_moment_look_about_as_they_did() {
    let play = |game: &mut crate::Session, steps| {
        for _ in 0..steps {
            game.step().unwrap();
        }
        game.checksum()
    };
    let mut game = room(3);
    play(&mut game, 250);
    let (kept, _) = game.snapshot().unwrap();
    let once = play(&mut game, 350);
    game.restore(kept).unwrap();
    assert_eq!(play(&mut game, 350), once);
    assert_eq!(play(&mut room(3), 600), once, "and in another run");
}
