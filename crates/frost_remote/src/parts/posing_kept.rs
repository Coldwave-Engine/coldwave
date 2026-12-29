//! A joint read off a pose that is kept (`bones_kept.rs`) and the one the picture has.

use frost_core::{Mat4, Skeleton as _, Value, World, Written};

use crate::bones::{kept::Poses, nodes, Skeleton};
use crate::session::Session;

/// Whatever is written, made, let go or gone back to between two reads, a joint is, to the
/// bit, where the picture has it.
#[test]
fn a_joint_read_off_a_kept_pose_is_the_one_the_picture_has() {
    let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/act/game.toml");
    let mut session = Session::load(std::path::Path::new(game)).unwrap();
    for _ in 0..30 {
        session.step().unwrap();
    }
    let blends = session.game.painter.blends.clone();
    let rig = session.game.painter.rigged.iter().find_map(|r| r.rig.clone().filter(|r| !r.clips.is_empty()));
    let rig = rig.expect("the knight's");
    let world = &mut session.game.world;
    let knight = world.named("knight").unwrap();
    let hand = world.declare(frost_core::hand_schema()).unwrap();
    let [pose, layer, bone, place] =
        ["Pose", "Layer", "Bone", "Transform"].map(|part| world.component(part).unwrap());
    let layers: Vec<_> = world.entities(layer).collect();
    let kept = Skeleton(rig.clone(), blends.clone(), Poses::default());
    // The whole pose, as the picture has it: nothing kept, nothing left out.
    let drawn = |world: &World, node: usize, queued: &[Written]| {
        Ok::<_, String>(Mat4(nodes(&rig, &blends, world, knight, queued).nodes[node]).place())
    };
    let ends: Vec<_> = rig.nodes.iter().filter(|n| kept.limb(&n.name, "").is_ok()).collect();
    let word = |text: &str| Value::Str(text.to_owned());
    // The layer plays something too, so its time counts.
    world.set(layers[0], pose, "clip", word(&rig.clips[0].name)).unwrap();
    let mut seed = 7u32;
    let mut dice = move |sides: usize| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as usize % sides
    };
    let (mut before, mut bones, mut hands) = (world.clone(), Vec::new(), Vec::new());
    for round in 0..600 {
        let number = Value::F32(dice(100) as f32 / 100.0);
        match dice(9) {
            0 => world.set(knight, pose, ["time", "blend"][dice(2)], number).unwrap(),
            1 => {
                let clip = &rig.clips[dice(rig.clips.len())].name;
                world.set(knight, pose, ["clip", "from"][dice(2)], word(clip)).unwrap();
            }
            2 => world.set(layers[0], pose, "time", number).unwrap(),
            3 => world.set(layers[0], layer, "weight", number).unwrap(),
            4 if bones.len() < 3 => {
                let made = world.spawn();
                world.insert(made, bone).unwrap();
                world.set(made, bone, "joint", word(&rig.nodes[bones.len()].name)).unwrap();
                world.set(made, bone, "of", word("knight")).unwrap();
                bones.push(made);
            }
            4 => bones.drain(..).for_each(|gone| assert!(world.despawn(gone))),
            5 if hands.len() < 2 => {
                let made = world.spawn();
                world.insert(made, hand).unwrap();
                for (field, value) in [
                    ("of", word("knight")),
                    ("joint", word(&ends[dice(ends.len())].name)),
                    ("ease", Value::F32(0.0)),
                    ("y", number),
                ] {
                    world.set(made, hand, field, value).unwrap();
                }
                hands.push(made);
            }
            5 => hands.drain(..).for_each(|gone| assert!(world.despawn(gone))),
            6 => world.set(knight, place, "x", number).unwrap(),
            7 if !bones.is_empty() => world.set(bones[0], bone, "qx", number).unwrap(),
            // Taken and gone back to: another future is played from the same moment.
            8 if round % 2 == 0 => before = world.clone(),
            8 => {
                *world = before.clone();
                (bones, hands) = (world.entities(bone).collect(), world.entities(hand).collect());
            }
            _ => {}
        }
        for at in 0..4 {
            // The joint an arm hangs from is moved with it, as one far from it is not.
            let end = ends[dice(ends.len())].parent.and_then(|up| rig.nodes[up].parent);
            let node = if at == 0 { end.unwrap() } else { dice(rig.nodes.len()) };
            let name = &rig.nodes[node].name;
            assert_eq!(
                kept.joint(world, knight, name, &[]),
                drawn(world, node, &[]),
                "round {round}, {name}"
            );
        }
    }
    let time = world.field(pose, "time").unwrap();
    let queued = [(knight, time, Value::F32(0.21))];
    let node = rig.nodes.len() - 1;
    assert_eq!(kept.joint(world, knight, &rig.nodes[node].name, &queued), drawn(world, node, &queued));
}

/// A picture between two steps has a body between its two poses, whether many share the pose
/// or a `Bone` makes it one's own; and one of a step has it as it always was.
#[test]
fn a_body_is_posed_between_its_steps() {
    let figure = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/figure/art/figure.gltf");
    let person = |name: &str, x: f32| {
        let turned = ["Transform", "Mesh", "Pose"].map(|part| match part {
            "Transform" => format!("Transform = {{ x = {x} }}"),
            "Mesh" => "Mesh = { file = 'figure.gltf' }".to_owned(),
            _ => "Pose = { clip = 'walk' }".to_owned(),
        });
        format!("[{name}]\n{}\n", turned.join("\n"))
    };
    let scene = "[camera]\nTransform = { y = 1, z = 6 }\nCamera = { fov = 40 }\n".to_owned()
        + &person("one", -1.0)
        + &person("two", 1.0)
        + "[turned]\nBone = { of = 'two', joint = 'head' }\n";
    let files = [
        ("game.toml", b"space = '3d'\nscene = 'scene.toml'\n".to_vec()),
        ("scene.toml", scene.into_bytes()),
        ("figure.gltf", std::fs::read(figure).unwrap()),
    ];
    let files = files.map(|(name, bytes)| (name.to_owned(), bytes));
    let mut session = Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    for _ in 0..10 {
        session.step().unwrap();
    }
    // Every joint of both, as a picture `back` of a step behind has them.
    let mut before = frost_core::Moment::default();
    session.game.world.moment(&mut before);
    session.step().unwrap();
    let game = &mut session.game;
    let mut drawn = |back: f32| {
        game.painter.set_clock_back(&game.time, back);
        game.world.drawn_between(&mut before, 1.0 - back, |world| game.painter.pose_joints(world, false));
        assert_eq!(game.painter.slots.len(), 2, "one's pose and two's");
        game.painter.renderer.joints_mut().iter().map(|row| row[3]).collect::<Vec<f32>>()
    };
    let [now, half, was, again] = [0.0, 0.5, 1.0, 0.0].map(&mut drawn);
    assert_eq!(now, again);
    let one = now.len() / 2;
    for person in [0..one, one..2 * one] {
        let moved = |at: &usize| (now[*at] - was[*at]).abs();
        let most = person.clone().max_by(|a, b| moved(a).total_cmp(&moved(b))).unwrap();
        let share = (half[most] - was[most]) / (now[most] - was[most]);
        assert!(moved(&most) > 1e-3 && (0.4..0.6).contains(&share), "{share} of the way");
    }
}

/// The fixture's script plays: what she feels fades in, and she speaks over it and stops.
#[test]
fn the_smiles_fixture_shows_and_says_its_faces() {
    let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/game.toml");
    let mut session = Session::load(std::path::Path::new(game)).unwrap();
    let mut shown = Vec::new();
    for _ in 0..100 {
        session.step().unwrap();
        let world = &session.game.world;
        let pose = world.component("Pose").unwrap();
        let face = ["feeling", "says"].map(|who| {
            let clip = world.get(world.named(who).unwrap(), pose, "clip").unwrap();
            let frost_core::Value::Str(clip) = clip else { panic!("a clip is a text") };
            clip
        });
        if shown.last() != Some(&face) {
            shown.push(face);
        }
    }
    let said: Vec<&str> = shown.iter().map(|[_, says]| says.as_str()).collect();
    assert_eq!(said, ["", "face.aa", "face.oh", "face.ee", "face.aa", "face.oh", ""]);
    assert_eq!([&shown[0][0], &shown[6][0]], ["face.smile", "face.surprised"]);
}

/// So is a face, whose shapes a fade brings, and eyes that follow what goes by.
#[test]
fn a_face_and_a_gaze_are_posed_between_their_steps() {
    let game = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/smiles/game.toml");
    let mut session = Session::load(std::path::Path::new(game)).unwrap();
    // Into the smile that fades in from the first step.
    for _ in 0..7 {
        session.step().unwrap();
    }
    let mut before = frost_core::Moment::default();
    session.game.world.moment(&mut before);
    session.step().unwrap();
    let game = &mut session.game;
    let mia = game.world.named("mia").unwrap();
    // Her smile as the picture has it (six texels of a shape and its weight, twice, before her
    // first joint), and which way an eye points.
    let mut drawn = |back: f32| {
        game.painter.set_clock_back(&game.time, back);
        game.world.drawn_between(&mut before, 1.0 - back, |world| {
            game.painter.pose_joints(world, false);
            let rig = crate::parts::posing::rig_of(&game.painter.rigged, world, mia).unwrap();
            let named = |name: &str| rig.shapes.iter().position(|shape| shape.name == name).unwrap();
            let smile = named("mouthSmileLeft") as f32 + 1.0;
            let texels = &game.painter.renderer.joints_mut()[..6];
            let mut pairs = texels.iter().flat_map(|t| [[t[0], t[1]], [t[2], t[3]]]);
            let smile = pairs.find(|pair| pair[0] == smile).expect("she smiles")[1];
            let eye = rig.nodes.iter().position(|node| node.name == "Eye_L").unwrap();
            let placed = nodes(rig, &game.painter.blends, world, mia, &[]).nodes;
            [smile, placed[eye][8]]
        })
    };
    let [now, half, was, again] = [0.0, 0.5, 1.0, 0.0].map(&mut drawn);
    assert_eq!(now, again);
    for (at, what) in ["the smile", "the eye"].iter().enumerate() {
        let share = (half[at] - was[at]) / (now[at] - was[at]);
        assert!(
            (now[at] - was[at]).abs() > 1e-3 && (0.3..0.7).contains(&share),
            "{what}: {share} of the way"
        );
    }
}
