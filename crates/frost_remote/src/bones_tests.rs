//! The check that keeps which things hang from joints says what the one that reads them
//! all says, whatever was done to the world between two of them.
use super::*;
use frost_core::{Schema, World};
use std::sync::Arc;

/// A model's joints, by name.
#[derive(Debug)]
struct Joints(&'static [&'static str]);

impl frost_core::Skeleton for Joints {
    fn joint(
        &self,
        _: &World,
        _: Entity,
        name: &str,
        _: &[frost_core::Written],
    ) -> Result<frost_core::Place, String> {
        match self.0.contains(&name) {
            true => Ok(frost_core::Place::ORIGIN),
            false => Err(format!("E0574: no joint `{name}`")),
        }
    }

    fn named(&self, name: &str) -> Result<(), String> {
        self.0.contains(&name).then_some(()).ok_or_else(|| format!("E0574: no joint `{name}`"))
    }
}

struct Scene {
    world: World,
    watch: Watch,
    things: Vec<Entity>,
}

impl Scene {
    /// A man with a hand and eight things parented to him, none of them by a joint.
    fn new() -> Self {
        let mut world = World::new();
        let parent = world.declare(frost_core::parent_schema()).unwrap();
        let mesh = world.declare(Schema::new("Mesh").field("file", Value::Str(String::new()))).unwrap();
        world.set_skeleton("man", Arc::new(Joints(&["hand"])));
        let man = world.spawn();
        world.name(man, "man").unwrap();
        world.insert(man, mesh).unwrap();
        world.set(man, mesh, "file", Value::Str("man".into())).unwrap();
        let things: Vec<_> = (0..8).map(|_| world.spawn()).collect();
        for &thing in &things {
            world.insert(thing, parent).unwrap();
            world.set(thing, parent, "of", Value::Str("man".into())).unwrap();
        }
        Self { world, watch: Watch::default(), things }
    }

    fn joint(&mut self, thing: usize, joint: &str) {
        let parent = self.world.component("Parent").unwrap();
        self.world.set(self.things[thing], parent, "joint", Value::Str(joint.into())).unwrap();
    }

    /// What the watch says, held to what a look at all says.
    fn says(&self) -> Result<(), String> {
        let said = self.watch.check(&self.world);
        assert_eq!(said, check(&self.world));
        said
    }
}

#[test]
fn a_joint_written_gained_and_lost_is_seen() {
    let mut scene = Scene::new();
    assert!(scene.says().is_ok());
    scene.joint(3, "hand");
    assert!(scene.says().is_ok());
    scene.joint(3, "tail");
    assert!(scene.says().is_err());
    let parent = scene.world.component("Parent").unwrap();
    assert!(scene.world.remove(scene.things[3], parent));
    assert!(scene.says().is_ok());
    scene.world.insert(scene.things[3], parent).unwrap();
    scene.joint(3, "hand");
    // Named by no `of`: a joint of nothing.
    assert!(scene.says().is_err());
}

#[test]
fn a_world_put_back_is_read_again() {
    let mut scene = Scene::new();
    scene.joint(5, "tail");
    let kept = scene.world.clone();
    scene.joint(5, "");
    assert!(scene.says().is_ok());
    scene.world.clone_from(&kept);
    assert!(scene.says().is_err());
}

#[test]
fn more_writes_than_a_journal_keeps_lose_nothing() {
    let mut scene = Scene::new();
    assert!(scene.says().is_ok());
    scene.joint(7, "tail");
    for at in 0..10_000 {
        scene.joint(at % 7, "hand");
    }
    assert!(scene.says().is_err());
}

#[test]
fn what_a_joint_depends_on_is_asked_though_no_parent_was_written() {
    let mut scene = Scene::new();
    scene.joint(2, "hand");
    assert!(scene.says().is_ok());
    // The model was loaded again, without the joint.
    scene.world.set_skeleton("man", Arc::new(Joints(&["foot"])));
    assert!(scene.says().is_err());
    scene.world.set_skeleton("man", Arc::new(Joints(&["hand"])));
    assert!(scene.says().is_ok());
    // The thing it hangs from has another name, so `of` names nothing.
    let man = scene.world.named("man").unwrap();
    scene.world.name(man, "woman").unwrap();
    assert!(scene.says().is_err());
    scene.world.name(man, "man").unwrap();
    assert!(scene.says().is_ok());
    // It went, and what is under a thing goes with it: no joint is left to be wrong.
    scene.world.despawn(man);
    assert!(!scene.world.is_alive(scene.things[2]));
    assert!(scene.says().is_ok());
}

#[test]
fn of_two_wrong_joints_the_first_held_is_told_whichever_was_written_first() {
    let mut scene = Scene::new();
    assert!(scene.says().is_ok());
    scene.joint(6, "tail");
    scene.joint(1, "wing");
    assert_eq!(scene.says().unwrap_err(), "E0574: no joint `wing`");
    // A row that goes moves the last one into its place.
    let parent = scene.world.component("Parent").unwrap();
    scene.world.remove(scene.things[0], parent);
    scene.joint(7, "fin");
    assert_eq!(scene.says().unwrap_err(), "E0574: no joint `fin`");
}

#[test]
fn a_game_loaded_again_starts_with_a_watch_that_has_read_nothing() {
    let files = [
        ("game.toml", "space = '3d'\nscene = 'scene.toml'"),
        ("scene.toml", "[a]\nTransform = {}\n[b]\nTransform = {}\nParent = { of = 'a' }"),
    ];
    let files = files.map(|(name, text)| (name.to_owned(), text.to_owned()));
    let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    assert!(session.game.bones.at.get().is_some());
    session.reset().unwrap();
    assert!(session.game.bones.at.get().is_none());
}

/// A joint read with a step's queued `Pose` writes laid over the world answers what the
/// same read answers once they are written: the arm fixture's model, its clips and blends.
#[cfg(feature = "render")]
#[test]
fn a_joint_read_over_queued_pose_writes_is_the_joint_once_they_are_written() {
    let arm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let scene = "[arm]\nTransform = { x = 3 }\nMesh = { file = 'arm.gltf' }\n[arm.Pose]\nclip = 'lift'\n\
        [elbow]\nBone = { of = 'arm', joint = 'elbow' }\n";
    let files = vec![
        ("game.toml".to_owned(), b"space = '3d'\nscene = 'scene.toml'\n".to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
        ("arm.gltf".to_owned(), std::fs::read(arm).unwrap()),
    ];
    let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    let world = session.world().clone();
    let arm = world.named("arm").unwrap();
    let pose = world.component("Pose").unwrap();
    let mut rng = frost_core::Rng::new(9);
    let (mut posed, mut moved) = (0, 0);
    for _ in 0..400 {
        let mut written = Vec::new();
        let mut done = world.clone();
        for _ in 0..rng.below(4) {
            let field = ["clip", "time", "from", "from_time", "blend"][rng.below(5) as usize];
            let value = match field {
                "clip" | "from" => Value::Str(["lift", "", "nope"][rng.below(3) as usize].to_owned()),
                _ => Value::F32(rng.next_f32() * 3.0),
            };
            written.push((arm, world.field(pose, field).unwrap(), value.clone()));
            done.set(arm, pose, field, value).unwrap();
        }
        for joint in ["hand", "elbow", "nope"] {
            let over = world.joint_local_with(arm, joint, &written);
            let after = done.joint_local(arm, joint);
            assert_eq!(over, after, "{joint} over {written:?}");
            posed += usize::from(over.is_ok());
            moved += usize::from(over.is_ok() && over != world.joint_local(arm, joint));
        }
    }
    assert!(posed > 400 && moved > 100, "{posed} posed, {moved} moved");
}

/// A model that counts how often it is asked for a joint.
#[derive(Debug, Default)]
struct Counted(std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize);

impl frost_core::Skeleton for Counted {
    fn joint(
        &self,
        _: &World,
        _: Entity,
        _: &str,
        _: &[frost_core::Written],
    ) -> Result<frost_core::Place, String> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(frost_core::Place::ORIGIN)
    }

    fn named(&self, name: &str) -> Result<(), String> {
        self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        (name != "tail").then_some(()).ok_or_else(|| "E0574: no joint `tail`".to_owned())
    }
}

/// A fight colours and moves its things every step: what swings is looked at again when its
/// model, its joints or a name is another, and no model is posed to learn that it has a joint.
#[test]
fn a_colour_written_does_not_look_for_the_joints_that_swing_again() {
    let mut world = World::new();
    world.declare(frost_core::Space::Three.transform()).unwrap();
    let schema = Schema::new("Mesh").field("file", Value::Str("man".into())).field("tint", Value::I32(0));
    let mesh = world.declare(schema).unwrap();
    let swing = world.declare(frost_core::swing_schema()).unwrap();
    let model = Arc::new(Counted::default());
    world.set_skeleton("man", model.clone());
    let [man, tail] = [world.spawn(), world.spawn()];
    world.name(man, "man").unwrap();
    world.insert(man, mesh).unwrap();
    world.insert(tail, swing).unwrap();
    world.set(tail, swing, "of", Value::Str("man".into())).unwrap();
    world.set(tail, swing, "joints", Value::Str("ear.l, ear.r".into())).unwrap();
    world.set(tail, swing, "hold", Value::Str("head 0.2".into())).unwrap();
    let watch = Watch::default();
    for tint in 0..100 {
        world.set(man, mesh, "tint", Value::I32(tint)).unwrap();
        watch.check(&world).unwrap();
    }
    let [posed, asked] = [&model.0, &model.1].map(|n| n.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!((posed, asked), (0, 3));
    world.set(tail, swing, "joints", Value::Str("tail".into())).unwrap();
    assert_eq!(watch.check(&world).unwrap_err(), "E0574: no joint `tail`");
    world.set(tail, swing, "joints", Value::Str("ear.l".into())).unwrap();
    watch.check(&world).unwrap();
    world.name(man, "woman").unwrap();
    assert!(watch.check(&world).unwrap_err().contains("names no thing"));
}
