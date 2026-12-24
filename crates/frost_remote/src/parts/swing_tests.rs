//! `fixtures/swing` as it is played: an imp of hair, ears, a cape and a belly that hops, turns
//! about, runs and stops. No picture is drawn: what one would lay over each pose is read.

use std::path::Path;

use frost_core::{Mat4, Part, Value};

use super::*;
use crate::Session;

/// The fixture, its texts changed by `change`.
fn imp(change: impl Fn(&str, String) -> String) -> Result<Session, crate::RemoteError> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/swing");
    let file = |name: &str| {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        (name.to_owned(), change(name, text).into_bytes())
    };
    let files = ["game.toml", "scene.toml", "drive.luau", "art/imp.shape.toml"].map(file);
    Session::from_files(Path::new("game.toml"), files)
}

fn played() -> Session {
    imp(|_, text| text).unwrap()
}

/// Where the last step's picture has each joint of the thing named `name`, in the world.
fn joints(session: &Session, name: &str) -> Vec<(String, [f32; 3])> {
    joints_as(session, name, true)
}

/// The same, `swung` or as the clips alone have them.
fn joints_as(session: &Session, name: &str, swung: bool) -> Vec<(String, [f32; 3])> {
    let (world, painter) = (&session.game.world, &session.game.painter);
    let entity = world.named(name).unwrap();
    let rig = painter.rigged[0].rig.as_deref().unwrap();
    let mut nodes = crate::bones::nodes(rig, &painter.blends, world, entity, &[]).unwrap();
    painter.swinging.lay(painter.swinging.shown(entity.index()).filter(|_| swung), &mut nodes);
    let place = Mat4::of(&world.place(entity).unwrap()).0;
    let at = |node: &[f32; 16]| {
        let m = frost_assets::rig::multiply(&place, node);
        [m[12], m[13], m[14]]
    };
    rig.nodes.iter().map(|node| node.name.clone()).zip(nodes.iter().map(at)).collect()
}

fn joint(session: &Session, thing: &str, joint: &str) -> [f32; 3] {
    joints(session, thing).into_iter().find(|(name, _)| name == joint).unwrap().1
}

fn from(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn long(a: [f32; 3]) -> f32 {
    a.iter().map(|n| n * n).sum::<f32>().sqrt()
}

fn step(session: &mut Session, steps: u32) {
    for _ in 0..steps {
        session.step().unwrap();
    }
}

#[test]
fn the_world_is_the_same_with_and_without_it() {
    let mut with = played();
    // The same things, with a part of the game's own that does nothing where a `Swing` was.
    let mut without = imp(|name, text| match name {
        "game.toml" => format!("{text}\n[components]\nHeld = {{ n = 0 }}\n"),
        "scene.toml" => {
            let line = |line: &str| if line.starts_with("Swing") { "Held = {}" } else { line }.to_owned();
            text.lines().map(line).collect::<Vec<_>>().join("\n")
        }
        _ => text,
    })
    .unwrap();
    let but = |part: Part<'_>| !matches!(part, Part::Field { component: SWING | "Held", .. });
    for at in 0..330 {
        let sums = [&with, &without].map(|session| session.game.world.checksum_of(but));
        assert_eq!(sums[0], sums[1], "after step {at}");
        step(&mut with, 1);
        step(&mut without, 1);
        // A picture reads it and writes nothing.
        let before = with.game.world.checksum();
        with.game.painter.pose_joints(&with.game.world, true);
        assert_eq!(with.game.world.checksum(), before);
    }
    assert_eq!((with.game.painter.swinging.bodies.len(), without.game.painter.swinging.bodies.len()), (1, 0));
}

#[test]
fn no_joint_is_inside_what_it_holds_and_it_all_comes_to_rest() {
    let mut session = played();
    let mut far = 0.0f32;
    let rest = from(joint(&session, "imp", "ear.l.4"), joint(&session, "imp", "ear.l"));
    for _ in 0..330 {
        step(&mut session, 1);
        let all = joints(&session, "imp");
        let at = |name: &str| all.iter().find(|(known, _)| known == name).unwrap().1;
        for (part, [low, high], radius) in
            [("cape", ["hips", "chest"], 0.19), ("hair", ["neck", "head"], 0.16)]
        {
            let (low, high) = (at(low), at(high));
            for (name, p) in all.iter().filter(|(name, _)| name.starts_with(part)) {
                let near = [low[0], p[1].clamp(low[1], high[1]), low[2]];
                // Where a chain is attached is the model's to say.
                let root = name.matches('.').count() == 1;
                let out = long(from(*p, near));
                assert!(root || out > radius - 0.002, "step {}: {name} is {out} out", session.steps());
            }
        }
        far = far.max(long(from(from(at("ear.l.4"), at("ear.l")), rest)));
    }
    assert!(far > 0.15, "its ears swing: {far}");
    // The scene has a wind, which never lets a cape quite rest; its ears hardly feel it.
    let stopped = joint(&session, "imp", "ear.l.4");
    step(&mut session, 30);
    let moved = long(from(joint(&session, "imp", "ear.l.4"), stopped));
    assert!(moved < 0.004, "two seconds after it stopped: {moved}");
}

/// A thing hung on a swinging thing's joint, and one hung on that, each smaller: both feel the
/// whole hop, and the turn of the head they hang on.
#[test]
fn what_hangs_on_a_joint_feels_how_that_joint_goes() {
    let hat = |name: &str, of: &str, size: f64| {
        format!(
            "\n[{name}]\nTransform = {{ sx = {size}, sy = {size}, sz = {size} }}\nMesh = {{ file = \"art/imp.shape.toml\" }}\nParent = {{ of = \"{of}\", joint = \"head\" }}\nSwing = {{ joints = \"ear.l, ear.r\" }}\n"
        )
    };
    let mut session = imp(|name, text| match name {
        "scene.toml" => {
            text + &hat("hat", "imp", 0.5)
                + &hat("top", "hat", 0.8)
                + "\n[neck]\nBone = { of = \"imp\", joint = \"head\", qw = 1 }\n"
        }
        _ => text,
    })
    .unwrap();
    // How far an ear's tip is from where the clips have it, for a hat as large as the imp.
    let hats = [("hat", 0.5), ("top", 0.4)];
    let swung = |session: &Session| {
        hats.map(|(hat, size)| {
            let tip = |swung| {
                joints_as(session, hat, swung).into_iter().find(|(name, _)| name == "ear.l.4").unwrap().1
            };
            from(tip(true), tip(false)).map(|n| n / size)
        })
    };
    let apart = |a: [[f32; 3]; 2], b: [[f32; 3]; 2]| [0, 1].map(|hat| long(from(a[hat], b[hat])));
    step(&mut session, 1);
    let rest = swung(&session);
    let mut most = [0.0f32; 2];
    for _ in 0..114 {
        step(&mut session, 1);
        let now = apart(swung(&session), rest);
        most = [0, 1].map(|hat| most[hat].max(now[hat]));
    }
    assert!(most.iter().all(|most| *most > 0.15), "the hop: {most:?}");
    // The body stands; only its head nods, by 30 degrees at once.
    let world = &mut session.game.world;
    let (neck, bone) = (world.named("neck").unwrap(), world.component("Bone").unwrap());
    world.set(neck, bone, "qx", Value::F32(0.26)).unwrap();
    world.set(neck, bone, "qw", Value::F32(0.966)).unwrap();
    let before = swung(&session);
    step(&mut session, 2);
    let nodded = apart(swung(&session), before);
    assert!(nodded.iter().all(|nodded| *nodded > 0.1), "two steps into the nod: {nodded:?}");
}

/// The net puts a thing right by a few centimetres and plays it back to where it was: what
/// swings goes with it, and swings on as it did.
#[test]
fn put_right_by_the_net_nothing_whips() {
    let run = |by: Option<f32>| {
        let mut session = played();
        step(&mut session, 60);
        // The moments the net keeps, and not a snapshot's.
        let kept = session.game.keep_to_replay();
        step(&mut session, 10);
        let shape = |session: &Session| {
            ["ear.l.4", "cape.5.5", "hair.6.3"]
                .map(|name| from(joint(session, "imp", name), joint(session, "imp", "chest")))
        };
        let mut shapes = vec![shape(&session)];
        if let Some(by) = by {
            session.game.put_back(&kept);
            let world = &mut session.game.world;
            let (imp, transform) = (world.named("imp").unwrap(), world.component("Transform").unwrap());
            world.set(imp, transform, "x", Value::F32(by)).unwrap();
            step(&mut session, 10);
            shapes[0] = shape(&session);
        }
        for _ in 0..40 {
            step(&mut session, 1);
            shapes.push(shape(&session));
        }
        shapes
    };
    let straight = run(None);
    for by in [0.0, 0.06] {
        for (at, (a, b)) in straight.iter().zip(run(Some(by))).enumerate() {
            for (a, b) in a.iter().zip(b) {
                // The gusts are a little other six centimetres away.
                let off = long(from(*a, b));
                assert!(off < if by == 0.0 { 1e-6 } else { 0.004 }, "{by} m, step {at}: {off} m off");
            }
        }
    }
}

/// One clip gives way to another at once: the chains go where the new one has them, and one
/// that hung still hangs still.
#[test]
fn a_clip_cut_to_another_is_no_blow() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/art/figure.gltf");
    let scene = "[camera]\nTransform = { z = 5 }\nCamera = { fov = 40 }\n[imp]\nTransform = {}\nMesh = { file = 'figure.gltf' }\nPose = { clip = 'idle', speed = 0 }\nSwing = { joints = 'shoulder_l', heavy = 0 }\n";
    let mut session = Session::from_files(
        Path::new("game.toml"),
        [
            ("game.toml".to_owned(), b"space = '3d'\nscene = 'scene.toml'\n".to_vec()),
            ("scene.toml".to_owned(), scene.into()),
            ("figure.gltf".to_owned(), std::fs::read(figure).unwrap()),
        ],
    )
    .unwrap();
    let off = |session: &Session| {
        let elbow = |swung| {
            joints_as(session, "imp", swung).into_iter().find(|(name, _)| name == "elbow_l").unwrap().1
        };
        (elbow(false), long(from(elbow(true), elbow(false))))
    };
    step(&mut session, 5);
    let stood = off(&session).0;
    let world = &mut session.game.world;
    let (imp, pose) = (world.named("imp").unwrap(), world.component("Pose").unwrap());
    world.set(imp, pose, "clip", Value::Str("sit".into())).unwrap();
    world.set(imp, pose, "time", Value::F32(1.0)).unwrap();
    for at in 0..30 {
        step(&mut session, 1);
        let (sits, off) = off(&session);
        assert!(long(from(sits, stood)) > 0.2, "it sits at once, {sits:?}");
        assert!(off < 0.005, "{at} steps after the cut its arm is {off} m off");
    }
}

/// A thing that something hangs from by a joint is posed before the scripts, so a clip one
/// sets begins a step later. The picture of the very step it was set in shows the clip
/// before, going on, and the hat on that head: not the new clip whole and then the old.
#[test]
fn a_fade_a_script_asks_for_is_drawn_from_its_first_step() {
    let figure = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/figure/art/figure.gltf");
    let scene = "[camera]\nTransform = { z = 5 }\nCamera = { fov = 40 }\n[imp]\nTransform = {}\nMesh = { file = 'figure.gltf' }\nPose = { clip = 'idle', fade = 0.2 }\n[hat]\nTransform = { y = 0.2 }\nParent = { of = 'imp', joint = 'head' }\n";
    let sits = "local n = 0\nfunction step()\n n += 1\n if n == 10 then\n  set(find('imp'), 'Pose', 'clip', 'sit')\n  set(find('imp'), 'Pose', 'time', 1)\n end\nend\n";
    let mut session = Session::from_files(
        Path::new("game.toml"),
        [
            (
                "game.toml".to_owned(),
                b"space = '3d'\nscene = 'scene.toml'\nscripts = ['sits.luau']\n".to_vec(),
            ),
            ("scene.toml".to_owned(), scene.into()),
            ("sits.luau".to_owned(), sits.into()),
            ("figure.gltf".to_owned(), std::fs::read(figure).unwrap()),
        ],
    )
    .unwrap();
    // The head's joint and the hat's place, as a picture of this step has them.
    let drawn = |session: &mut Session| {
        session.game.pictured(|world, painter| {
            let imp = world.named("imp").unwrap();
            let rig = painter.rigged[0].rig.as_deref().unwrap();
            let head = rig.nodes.iter().position(|node| node.name == "head").unwrap();
            let nodes = crate::bones::nodes(rig, &painter.blends, world, imp, &[]).unwrap();
            let hat = Mat4::of(&world.place(world.named("hat").unwrap()).unwrap()).0;
            [nodes[head], hat].map(|m| [m[12], m[13], m[14]])
        })
    };
    step(&mut session, 9);
    let before = drawn(&mut session);
    step(&mut session, 1);
    let (imp, pose) =
        (session.game.world.named("imp").unwrap(), session.game.world.component("Pose").unwrap());
    assert_eq!(session.game.world.get(imp, pose, "clip").unwrap(), Value::Str("sit".into()));
    let (sum, set) = (session.game.world.checksum(), joint(&session, "imp", "head"));
    let [head, hat] = drawn(&mut session);
    assert!(long(from(set, before[0])) > 0.2, "the world has it sitting at once: {set:?}");
    assert!(long(from(head, before[0])) < 0.01, "the picture has it as it was: {head:?}");
    assert!(long(from(hat, before[1])) < 0.01, "and its hat on its head: {hat:?}");
    assert_eq!(session.game.world.checksum(), sum, "nothing of it is the world's");
    // A moment put back is drawn as it was.
    let (kept, _) = session.snapshot().unwrap();
    let mut last = [head, hat];
    for at in 11..=25 {
        step(&mut session, 1);
        let now = drawn(&mut session);
        let moved = long(from(now[0], last[0]));
        assert!(moved < 0.06, "step {at}: its head goes {moved} m in one step");
        last = now;
    }
    assert!(long(from(last[0], set)) < 0.02, "it sits: {last:?}");
    session.restore(kept).unwrap();
    assert_eq!(drawn(&mut session), [head, hat]);
}

#[test]
fn a_picture_changes_nothing_of_what_comes_after_it() {
    let (mut drawn, mut not) = (played(), played());
    for _ in 0..90 {
        drawn.game.painter.pose_joints(&drawn.game.world, false);
        step(&mut drawn, 1);
        step(&mut not, 1);
    }
    assert_eq!(joints(&drawn, "imp"), joints(&not, "imp"));
}

/// Put back to a snapshot it hangs as it hung there, and swings on as it did.
#[test]
fn put_back_it_hangs_as_it_did() {
    let mut session = played();
    step(&mut session, 60);
    let (kept, _) = session.snapshot().unwrap();
    let seen = |session: &mut Session, on: u32| {
        step(session, on);
        session.game.painter.pose_joints(&session.game.world, false);
        joints(session, "imp")
    };
    let first = [seen(&mut session, 0), seen(&mut session, 14)];
    step(&mut session, 100);
    session.restore(kept).unwrap();
    assert_eq!([seen(&mut session, 0), seen(&mut session, 14)], first);
}

/// Taken to a moment nothing was kept of, it hangs at rest in the first picture there, never
/// as it swung.
#[test]
fn taken_elsewhere_in_time_it_begins_at_rest() {
    let mut session = played();
    let at_rest = joints(&session, "imp");
    let kept = session.game.keep_to_replay();
    step(&mut session, 74);
    session.game.put_back(&kept);
    session.game.painter.pose_joints(&session.game.world, false);
    let back = joints(&session, "imp");
    // Before any step nothing swings: the clip's own places; then settled, a little lower.
    let ear = |all: &[(String, [f32; 3])]| all.iter().find(|(name, _)| name == "ear.l.4").unwrap().1;
    assert!(long(from(ear(&back), ear(&at_rest))) < 0.06);
    assert!(session.game.painter.swinging.last.is_none());
}

/// Hardly seen for a while it rests as it hung, and wakes hanging where the thing is.
#[test]
fn a_thing_not_seen_is_not_stepped() {
    let mut session = played();
    step(&mut session, 40);
    let imp = session.game.world.named("imp").unwrap();
    let seen = |session: &mut Session, pixels: f32, pictures: u32| {
        (0..pictures).for_each(|_| session.game.painter.swing_seen(imp, pixels));
    };
    let turns = |session: &Session| session.game.painter.swinging.bodies[&imp.index()].turns;
    seen(&mut session, 0.0, QUIET);
    let before = turns(&session);
    step(&mut session, 1);
    assert!(turns(&session) > before, "half a second is not a while");
    seen(&mut session, 0.0, 1);
    let before = turns(&session);
    step(&mut session, 20);
    assert_eq!(turns(&session), before);
    seen(&mut session, 300.0, 1);
    step(&mut session, 1);
    assert!(turns(&session) > before);
}

#[test]
fn a_swing_that_names_what_is_not_there_is_told_with_its_fix() {
    let said = |from: &str, to: &str| {
        let changed = imp(|name, text| match name {
            "scene.toml" => {
                assert!(text.contains(from), "{from}");
                text.replacen(from, to, 1)
            }
            _ => text,
        });
        changed.map(|_| ()).unwrap_err().to_string()
    };
    for (from, to, tells) in [
        ("ear.l, ear.r", "ear.l, ear.q", "joint `ear.q` is missing"),
        ("ear.l, ear.r", "", "names no joint; write the joints"),
        ("ear.l, ear.r", "ear.l, ear.l", "begins two chains"),
        ("of = \"imp\"", "of = \"imb\"", "Swing.of `imb` names no thing"),
        ("of = \"imp\"", "of = \"floor\"", "a loaded skinned Mesh; give the thing one"),
        ("head 0.15", "head", "Swing.hold `head` is not a joint and its radius"),
        ("head 0.15", "haed 0.15", "joint `haed` is missing"),
    ] {
        let error = said(from, to);
        assert!(error.contains("E0574") && error.contains(tells), "{error}");
    }
}

/// A hat a script puts on a head has no parent: its wearer's collider, inside which or on
/// which it stands, is not the ground it hangs down to; what the wearer stands on is.
#[test]
fn the_one_who_wears_it_is_no_ground() {
    let hung = |wearer: &str, high: f32| {
        let mut session = imp(|name, text| match name {
            "scene.toml" => {
                format!(
                    "{text}\n[hat]\nTransform = {{ x = 5, y = {high} }}\nMesh = {{ file = \"art/imp.shape.toml\" }}\nSwing = {{ joints = \"cape.1, cape.5, ear.l\", stiff = 0.2 }}\n{wearer}"
                )
            }
            _ => text,
        })
        .unwrap();
        step(&mut session, 60);
        ["cape.1.5", "cape.5.5", "ear.l.4"].map(|tip| joint(&session, "hat", tip))
    };
    let one = |parts: &str, tall: f32| {
        format!(
            "\n[wearer]\nTransform = {{ x = 5, y = {} }}\nCollider = {{ shape = \"capsule\", w = 0.76, h = {tall} }}\n{parts}\n",
            tall / 2.0
        )
    };
    for tall in [1.75, 2.4] {
        assert_eq!(hung(&one("Mover = {}", tall), 1.5), hung("", 1.5), "worn by one {tall} tall");
    }
    assert_ne!(hung(&one("", 1.75), 1.5), hung("", 1.5), "a post it lies on is its ground");
}
