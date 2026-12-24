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
        nodes(&rig, &blends, world, knight, queued).map(|placed| Mat4(placed[node]).place())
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
