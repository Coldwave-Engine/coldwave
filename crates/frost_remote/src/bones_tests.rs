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
        self.watch.look(&self.world);
        let fresh = Watch::default();
        fresh.look(&self.world);
        assert_eq!(self.watch.wrong(), fresh.wrong());
        self.watch.wrong().into_iter().next().map_or(Ok(()), Err)
    }
}

/// A thing's pose is exact while something goes by its joints: its own `Gaze`, a `Bone`, a `Hand` or a
/// `Gaze` of it, a thing that hangs from one. What is only parented to it is no reason.
#[test]
fn a_pose_is_exact_while_something_goes_by_its_joints() {
    let mut scene = Scene::new();
    let parts = [frost_core::bone_schema(), frost_core::hand_schema(), frost_core::gaze_schema()];
    scene.world.declare(frost_core::Space::Three.transform()).unwrap();
    let [bone, hand, gaze] = parts.map(|part| scene.world.declare(part).unwrap());
    let (man, thing) = (scene.world.named("man").unwrap(), scene.things[5]);
    let exact = |world: &World| -> Vec<Entity> {
        let exact = Exact::of(world);
        let all: Vec<_> = world.living().filter(|e| exact.has(world, *e)).collect();
        assert_eq!(exact.is_empty(), all.is_empty());
        all
    };
    assert_eq!(exact(&scene.world), []);
    scene.joint(5, "hand");
    assert_eq!(exact(&scene.world), [man]);
    scene.joint(5, "");
    for (part, whose) in [(bone, vec![man]), (hand, vec![man]), (gaze, vec![man, thing])] {
        scene.world.insert(thing, part).unwrap();
        scene.world.set(thing, part, "of", Value::Str("man".into())).unwrap();
        assert_eq!(exact(&scene.world), whose);
        assert!(scene.world.remove(thing, part));
        assert_eq!(exact(&scene.world), []);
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
    let looked = |session: &crate::Session| session.game.bones.0[6].borrow().at.is_some();
    assert_eq!(CHECKS[6].0, "Parent");
    assert!(looked(&session));
    session.reset().unwrap();
    assert!(!looked(&session));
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

/// A clip set in the middle of a fade: the arm is where it was as the new fade begins, for what
/// the one cut short showed is under it, and a layer laid over it is so too.
#[cfg(feature = "render")]
#[test]
fn a_fade_begun_in_the_middle_of_another_begins_where_the_arm_was() {
    let arm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let scene = "[arm]\nTransform = {}\nMesh = { file = 'arm.gltf' }\nPose = {}\n\
        [over]\nLayer = { of = 'arm' }\nPose = {}\n";
    let files = vec![
        ("game.toml".to_owned(), b"space = '3d'\nscene = 'scene.toml'\n".to_vec()),
        ("scene.toml".to_owned(), scene.as_bytes().to_vec()),
        ("arm.gltf".to_owned(), std::fs::read(arm).unwrap()),
    ];
    let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
    session.step().unwrap();
    let world = session.world();
    let pose = world.component("Pose").unwrap();
    for thing in ["arm", "over"] {
        let thing = world.named(thing).unwrap();
        // Its clip and time, the one it fades from and its time, how far, and what is under.
        let hand = |(clip, time): (&str, f32), (from, then): (&str, f32), blend: f32, under: &str| {
            let mut world = world.clone();
            for (field, text) in [("clip", clip), ("from", from), ("under", under)] {
                world.set(thing, pose, field, Value::Str(text.to_owned())).unwrap();
            }
            for (field, number) in [("time", time), ("from_time", then), ("blend", blend)] {
                world.set(thing, pose, field, Value::F32(number)).unwrap();
            }
            world.joint_local(world.named("arm").unwrap(), "hand").unwrap().at
        };
        let away =
            |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt();
        let shown = hand(("lift", 0.25), ("wave", 0.75), 0.5, "");
        let begun = hand(("wave", 0.0), ("lift", 0.25), 0.0, "0.5 0.5 wave");
        assert!(away(shown, begun) < 1e-5, "{shown:?} {begun:?}");
        let alone = hand(("wave", 0.0), ("lift", 0.25), 0.0, "");
        assert!(away(shown, alone) > 0.05, "from the lift alone it would jump: {shown:?} {alone:?}");
    }
}

/// What goes wrong with a `Bone` or a `Hand` while a game runs stops no player's game: that one
/// is left out, the arm is as without it, and it is told once. `frost check` takes none of it.
#[cfg(all(feature = "render", feature = "luau"))]
#[test]
fn what_goes_wrong_while_a_game_runs_is_left_out_and_told_once() {
    let arm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let arm = std::fs::read(arm).unwrap();
    let things = [
        ("arm", "Transform = {}\nMesh = { file = 'arm.gltf' }"),
        ("tray", "Transform = { x = 0.6, y = 1.2 }"),
        ("elbow", "Bone = { of = 'arm', joint = 'elbow', qz = 0.6, qw = 0.8 }"),
        ("other", "Bone = { of = 'arm', joint = 'shoulder', qz = 0.6, qw = 0.8 }"),
        ("grip", "Hand = { of = 'arm', joint = 'hand', to = 'tray', ease = 0 }"),
    ];
    // Four steps of the game without the things `out`, whose second does `wrong`.
    let played = |out: &[&str], wrong: &str| {
        let kept = things.iter().filter(|(name, _)| !out.contains(name));
        let scene: String = kept.map(|(name, text)| format!("[{name}]\n{text}\n")).collect();
        let script = format!(
            "function step()\n state.n = (state.n or 0) + 1\n if state.n == 2 then {wrong} end\nend\n-- Hand\n"
        );
        let project = "space = '3d'\nscene = 'scene.toml'\nscripts = ['wrong.luau']\n";
        let files = vec![
            ("game.toml".to_owned(), project.as_bytes().to_vec()),
            ("scene.toml".to_owned(), scene.into_bytes()),
            ("wrong.luau".to_owned(), script.into_bytes()),
            ("arm.gltf".to_owned(), arm.clone()),
        ];
        let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        (0..4).for_each(|_| session.step().unwrap());
        session
    };
    let posed = |session: &crate::Session| {
        let world = session.world();
        let arm = world.named("arm").unwrap();
        ["elbow", "hand"].map(|joint| world.joint_local(arm, joint).unwrap())
    };
    for (thing, field, value, tells) in [
        ("elbow", "of", "amr", "Bone.of `amr` names no thing"),
        ("elbow", "joint", "elbwo", "joint `elbwo` is missing"),
        ("other", "joint", "elbow", "two Bone overrides name arm's joint `elbow`"),
        ("grip", "of", "amr", "Hand.of `amr` names no thing"),
        ("grip", "joint", "shoulder", "has no two joints above it"),
        ("grip", "mark", "elbow", "is not under the joint `hand`"),
        ("grip", "to", "gone", "Hand.to `gone` names no thing with a Transform"),
        ("grip", "on", "handle", "a loaded skinned Mesh"),
    ] {
        // Without the hand while a joint is looked at, which puts the arm elsewhere.
        let (part, out) = if thing == "grip" { ("Hand", None) } else { ("Bone", Some("grip")) };
        let out: Vec<&str> = out.into_iter().collect();
        let session = played(&out, &format!("set(find('{thing}'), '{part}', '{field}', '{value}')"));
        let told: Vec<String> =
            session.warnings().into_iter().filter(|said| said.starts_with("W0474 ")).collect();
        assert!(told.len() == 1 && told[0].contains(tells), "{thing}.{field}: {told:?}");
        assert_ne!(posed(&session), posed(&played(&out, "")), "{thing}.{field}");
        let without = [out.as_slice(), &[thing]].concat();
        assert_eq!(posed(&session), posed(&played(&without, "")), "{thing}.{field}");
        let checked = session.problems();
        let refused = checked.iter().find(|problem| problem.error).unwrap();
        assert!(refused.code == "E0574" && refused.message.contains(tells), "{checked:?}");
    }
}

/// The same holds for all that names a joint: the person leaves the scene while what was over
/// him stays, or his model is swapped for one without the joint, and each is told for as long
/// as it is so. Nothing stops the game.
#[cfg(all(feature = "render", feature = "luau"))]
#[test]
fn a_person_who_leaves_and_a_model_without_the_joint_stop_no_game() {
    let arm = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/arm/art/arm.gltf");
    let arm = std::fs::read_to_string(arm).unwrap();
    let other = arm.replace("\"hand\"", "\"fist\"");
    assert_ne!(arm, other);
    const PERSON: &str = "Transform = {}, Mesh = { file = 'arm.gltf' }";
    for (thing, gone) in [
        ("Layer = { of = 'arm', from = 'hand' }\nPose = { clip = 'wave' }", "Layer.of `arm` names no thing"),
        ("Bone = { of = 'arm', joint = 'hand', qw = 1 }", "Bone.of `arm` names no thing"),
        ("Foot = { of = 'arm', joint = 'hand' }", "Foot.of `arm` names no thing"),
        ("Swing = { of = 'arm', joints = 'hand' }", "Swing.of `arm` names no thing"),
        ("Hand = { of = 'arm', joint = 'hand', to = 'tray' }", "Hand.of `arm` names no thing"),
        // What is under a person goes with him.
        ("Transform = {}\nParent = { of = 'arm', joint = 'hand' }", ""),
    ] {
        let scene = format!(
            "[arm]\nTransform = {{}}\nMesh = {{ file = 'arm.gltf' }}\n[tray]\nTransform = {{ y = 1 }}\n[it]\n{thing}\n"
        );
        // A step each: his model without the joint, the one with it, he leaves, he is back.
        let script = format!(
            "function step()\n state.n = (state.n or 0) + 1\n\
             if state.n == 2 then set(find('arm'), 'Mesh', 'file', 'other.gltf') end\n\
             if state.n == 4 then set(find('arm'), 'Mesh', 'file', 'arm.gltf') end\n\
             if state.n == 6 then despawn(find('arm')) end\n\
             if state.n == 8 then spawn({{ name = 'arm', {PERSON} }}) end\nend\n"
        );
        let project =
            "space = '3d'\nscene = 'scene.toml'\nscripts = ['wrong.luau']\nmodels = ['other.gltf']\n";
        let files = vec![
            ("game.toml".to_owned(), project.to_owned()),
            ("scene.toml".to_owned(), scene),
            ("wrong.luau".to_owned(), script),
            ("arm.gltf".to_owned(), arm.clone()),
            ("other.gltf".to_owned(), other.clone()),
        ];
        let mut session = crate::Session::from_files(std::path::Path::new("game.toml"), files).unwrap();
        for step in 1..=9 {
            session.step().unwrap_or_else(|error| panic!("{thing}, step {step}: {error}"));
            let told: Vec<String> =
                session.warnings().into_iter().filter(|said| said.starts_with("W0474 ")).collect();
            let tells = match step {
                2 | 3 => "joint `hand` is missing",
                6 | 7 => gone,
                _ => "",
            };
            let right = if tells.is_empty() { told.is_empty() } else { told.len() == 1 };
            assert!(right && told.iter().all(|said| said.contains(tells)), "{thing}, step {step}: {told:?}");
            // What hangs from a joint that is not there hangs from the thing.
            let place = session.world().named("it").and_then(|it| session.world().place(it));
            assert!(!thing.contains("Parent") || step > 5 || place.is_some());
        }
    }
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
        watch.look(&world);
    }
    let first = |world: &World| {
        watch.look(world);
        watch.wrong().into_iter().next()
    };
    assert_eq!(first(&world), None);
    let [posed, asked] = [&model.0, &model.1].map(|n| n.load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!((posed, asked), (0, 3));
    world.set(tail, swing, "joints", Value::Str("tail".into())).unwrap();
    assert_eq!(first(&world).as_deref(), Some("E0574: no joint `tail`"));
    world.set(tail, swing, "joints", Value::Str("ear.l".into())).unwrap();
    assert_eq!(first(&world), None);
    world.name(man, "woman").unwrap();
    assert!(first(&world).unwrap().contains("names no thing"));
}
