//! A spatial read that passes over the queued changes answers what the read that does them
//! on a copy of the world answers: the same numbers to the bit, or the same failure, over
//! random writes, spans written through, steps ending and reads, on four worlds.
use super::super::calls::{apply, numbers_of, Answer, Calls, Change, Target, ROOM};
use frost_core::{bone_schema, parent_schema, ComponentId, Entity, PlayerId, Rng, Schema, Value, World};
use std::sync::Arc;

/// A model whose joint's place is read from the thing's `Pose`, written or not, and from
/// every `Bone` over it, as the real one reads them.
#[derive(Debug)]
struct Model;

impl frost_core::Skeleton for Model {
    fn joint(
        &self,
        world: &World,
        entity: Entity,
        name: &str,
        written: &[frost_core::Written],
    ) -> Result<frost_core::Place, String> {
        if name != "hand" && name != "head" {
            return Err(format!("E0574: no joint `{name}`"));
        }
        let number = |e: Entity, part: &str, field: &str| match world
            .component(part)
            .map(|c| world.get(e, c, field))
        {
            Some(Ok(Value::F32(n))) => f64::from(n),
            _ => 0.0,
        };
        let owner = world.name_of(entity).unwrap_or_default();
        let bone = world.component("Bone").unwrap();
        let mut turned = 0.0;
        for e in world.entities(bone) {
            if matches!(world.get(e, bone, "of"), Ok(Value::Str(of)) if of == owner) {
                turned += number(e, "Bone", "qz") + 2.0 * number(e, "Bone", "qx");
            }
        }
        let pose = world.component("Pose").unwrap();
        let read = |field: &str| {
            let handle = world.field(pose, field);
            let over = written.iter().rev().find(|(e, at, _)| *e == entity && Some(*at) == handle);
            match over {
                Some((_, _, value)) => Ok(value.clone()),
                None => world.get(entity, pose, field),
            }
        };
        let time = match read("time") {
            Ok(Value::F32(n)) => f64::from(n),
            _ => 0.0,
        };
        let clip = match read("clip") {
            Ok(Value::Str(clip)) => clip.len() as f64,
            _ => 0.0,
        };
        let up = if name == "head" { 2.0 } else { 1.0 };
        let turn = frost_core::quat::turn(0.0, 0.0, turned);
        Ok(frost_core::Place { at: [time, up, clip], turn, scale: [1.0; 3] })
    }
}

const NAMES: [&str; 10] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];

struct Fixture {
    world: World,
    parts: Vec<ComponentId>,
    things: Vec<Entity>,
}

fn pick<T: Copy>(rng: &mut Rng, from: &[T]) -> T {
    from[rng.below(from.len() as u32) as usize]
}

fn number(rng: &mut Rng) -> f32 {
    (rng.next_f32() - 0.5) * 20.0
}

/// One of four worlds: 2D with nothing under anything; 2D under parents, groups and
/// mirrors; 3D with cameras, deep chains and a loop; 3D with things on joints.
fn fixture(kind: u32, rng: &mut Rng) -> Fixture {
    let mut world = World::new();
    let three = kind >= 2;
    let mut transform = Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0));
    if three {
        transform = transform.field("z", Value::F32(0.0));
        for (field, default) in
            [("qx", 0.0), ("qy", 0.0), ("qz", 0.0), ("qw", 1.0), ("sx", 1.0), ("sy", 1.0), ("sz", 1.0)]
        {
            transform = transform.field(field, Value::F32(default));
        }
    }
    let mut parts = vec![world.declare(transform).unwrap(), world.declare(parent_schema()).unwrap()];
    if !three {
        parts.push(world.declare(Schema::new("Rotation").field("angle", Value::F32(0.0))).unwrap());
        parts.push(
            world
                .declare(Schema::new("Scale").field("x", Value::F32(1.0)).field("y", Value::F32(1.0)))
                .unwrap(),
        );
    } else {
        let camera = Schema::new("Camera")
            .field("fov", Value::F32(60.0))
            .field("near", Value::F32(0.1))
            .field("far", Value::F32(100.0));
        parts.push(world.declare(camera).unwrap());
        parts.push(world.declare(Schema::new("Mesh").field("file", Value::Str(String::new()))).unwrap());
        let pose =
            Schema::new("Pose").field("time", Value::F32(0.0)).field("clip", Value::Str(String::new()));
        parts.push(world.declare(pose).unwrap());
        parts.push(world.declare(bone_schema()).unwrap());
        world.set_skeleton("man", Arc::new(Model));
    }
    parts.push(
        world
            .declare(
                Schema::new("Health").field("hp", Value::F32(3.0)).field("tag", Value::Str(String::new())),
            )
            .unwrap(),
    );
    parts.push(world.declare(Schema::new("Body").field("vx", Value::F32(0.0))).unwrap());
    let mut things = Vec::new();
    for at in 0..12 {
        let thing = world.spawn();
        things.push(thing);
        if let Some(name) = NAMES.get(at).filter(|_| rng.below(4) != 0) {
            world.name(thing, name).unwrap();
        }
        for &part in &parts {
            let name = world.schema(part).name().to_owned();
            let wanted = match name.as_str() {
                "Transform" => rng.below(6) != 0,
                "Parent" => kind != 0 && rng.below(3) != 0,
                "Mesh" => kind == 3 && rng.below(3) != 0,
                "Bone" => kind == 3 && rng.below(2) == 0,
                _ => rng.below(2) == 0,
            };
            if !wanted {
                continue;
            }
            world.insert(thing, part).unwrap();
            for field in world.schema(part).fields().to_vec() {
                let value = match (name.as_str(), &field.default) {
                    ("Parent", _) if field.name == "of" => Value::Str(pick(rng, &NAMES).to_owned()),
                    ("Parent", _) => {
                        Value::Str(if kind == 3 && rng.below(2) == 0 { "hand".into() } else { String::new() })
                    }
                    ("Mesh", _) => Value::Str("man".into()),
                    ("Bone", Value::Str(_)) if field.name == "of" => {
                        Value::Str(pick(rng, &NAMES[..4]).to_owned())
                    }
                    ("Bone", Value::Str(_)) => Value::Str(pick(rng, &["hand", "head"]).to_owned()),
                    ("Scale" | "Transform", Value::F32(_))
                        if field.name.starts_with('s') || name == "Scale" =>
                    {
                        Value::F32(pick(rng, &[1.0, -1.0, 2.0, 0.5]))
                    }
                    (_, Value::F32(_)) => Value::F32(number(rng)),
                    (_, other) => other.clone(),
                };
                world.set(thing, part, &field.name, value).unwrap();
            }
        }
    }
    Fixture { world, parts, things }
}

/// A thing as a change or a read might name it: one of the world's, one that is gone, or
/// one to come, perhaps one never made.
fn target(rng: &mut Rng, world: &World, things: &[Entity], coming: u32) -> Target {
    match rng.below(10) {
        0 => Target::Coming(rng.below(coming + 2)),
        _ => {
            let thing = pick(rng, things);
            match world.is_alive(thing) {
                true => Target::Real(thing),
                false => Target::Real(world.entity_at(thing.index()).unwrap_or(thing)),
            }
        }
    }
}

fn value(rng: &mut Rng, default: &Value) -> Value {
    match (rng.below(12), default) {
        (0, _) => Value::Bool(true),
        (_, Value::Str(_)) => Value::Str(pick(rng, &["a", "b", "c", "hand", "head", "", "zz"]).to_owned()),
        (_, Value::F32(_)) => Value::F32(number(rng)),
        (_, other) => other.clone(),
    }
}

fn change(rng: &mut Rng, fixture: &Fixture, coming: &mut u32) -> Change {
    let world = &fixture.world;
    let thing = target(rng, world, &fixture.things, *coming);
    // Mostly a component the thing has, as the calls that queue a write ask.
    let held: Vec<ComponentId> = match thing {
        Target::Real(e) if rng.below(10) != 0 => {
            fixture.parts.iter().copied().filter(|&c| world.has(e, c)).collect()
        }
        _ => Vec::new(),
    };
    let part = pick(rng, if held.is_empty() { &fixture.parts } else { &held });
    let fields = world.schema(part).fields().to_vec();
    let field = fields[rng.below(fields.len() as u32) as usize].clone();
    match rng.below(40) {
        0..=13 | 39 => Change::Set {
            thing,
            component: part,
            field: if rng.below(20) == 0 { "nope".to_owned() } else { field.name.clone() },
            value: value(rng, &field.default),
        },
        14..=21 => Change::SetKey {
            thing,
            key: world.field_key(part, &field.name).unwrap(),
            value: value(rng, &field.default),
        },
        22..=27 => {
            *coming += 1;
            let components = fixture.parts.iter().copied().filter(|_| rng.below(3) == 0).collect();
            let name = (rng.below(3) == 0).then(|| pick(rng, &NAMES).to_owned());
            Change::Spawn { components, name }
        }
        28 => Change::Despawn(thing),
        29..=31 => Change::Add { thing, component: part, field: pick(rng, &["x", "vx", "hp"]), by: 1.5 },
        32 | 33 => {
            Change::Send { event: "hit".into(), thing: (rng.below(2) == 0).then_some(thing), value: None }
        }
        34 => Change::Focus(thing),
        35..=37 => match rng.below(3) {
            0 => Change::Pause(true),
            1 => Change::Background(3.0),
            _ => Change::Capture(PlayerId(0), true),
        },
        _ => {
            *coming += 1;
            Change::Emit { thing, count: 2.0 }
        }
    }
}

/// What a read gave: its numbers to the bit, or why it failed.
fn read(
    calls: &Calls,
    world: &World,
    op: i32,
    given: &[f64; ROOM],
    joint: &str,
    copy: bool,
) -> Result<Vec<u64>, String> {
    let mut numbers = *given;
    let texts = [joint.to_owned()];
    match calls.spatial_read(world, op, &mut numbers, &texts, copy)? {
        Answer::Numbers => Ok(numbers.iter().map(|n| n.to_bits()).collect()),
        Answer::Text(text) => Err(format!("text {text}")),
    }
}

#[test]
fn a_read_that_passes_over_the_queue_answers_as_one_that_does_it_on_a_copy() {
    let (mut reads, mut quick, mut quick_answered) = (0, 0, 0);
    for kind in 0..4 {
        for seed in 0..150u64 {
            let mut rng = Rng::new(seed * 4 + u64::from(kind) + 1);
            let mut fixture = fixture(kind, &mut rng);
            let mut calls = Calls { size: (800.0, 600.0), ..Default::default() };
            let mut coming = 0;
            for _ in 0..300 {
                match rng.below(20) {
                    0..=8 => {
                        let made = change(&mut rng, &fixture, &mut coming);
                        // A thing made is often put somewhere at once.
                        let transform = fixture.parts[0];
                        let placed = matches!(&made, Change::Spawn { components, .. } if components.contains(&transform));
                        calls.change(made, 1);
                        if placed && rng.below(2) == 0 {
                            let (thing, component) = (Target::Coming(coming - 1), fixture.parts[0]);
                            let value = Value::F32(number(&mut rng));
                            calls.change(Change::Set { thing, component, field: "x".into(), value }, 1);
                        }
                    }
                    9 | 10 => {
                        // A span writes through to the column while the step runs.
                        let world = &mut fixture.world;
                        let thing = pick(&mut rng, &fixture.things);
                        let transform = fixture.parts[0];
                        if world.has(thing, transform) {
                            let field = pick(&mut rng, &["x", "y"]);
                            world.set(thing, transform, field, Value::F32(number(&mut rng))).unwrap();
                        }
                    }
                    11 | 12 => {
                        // The step returns: its changes are done and the next step begins.
                        let _ = apply(&mut fixture.world, &mut calls.changes, |_| None);
                        calls.changes.clear();
                        coming = 0;
                    }
                    _ => {
                        let world = &fixture.world;
                        let op = pick(&mut rng, &[26, 26, 58, 59, 60]);
                        let mut given = [0.0; ROOM];
                        // Often the thing last written, or one a `Bone` may be over.
                        let last = calls.changes.last().and_then(|(change, _, _)| match change {
                            Change::Set { thing, .. } | Change::SetKey { thing, .. } => Some(*thing),
                            _ => None,
                        });
                        let owner = world.named(pick(&mut rng, &NAMES[..4])).map(Target::Real);
                        let asked = match (rng.below(4), last, owner) {
                            (0, Some(last), _) => last,
                            (1, _, Some(owner)) => owner,
                            _ => target(&mut rng, world, &fixture.things, coming),
                        };
                        given[..2].copy_from_slice(&numbers_of(Some(asked)));
                        for n in &mut given[2..5] {
                            *n = f64::from(number(&mut rng));
                        }
                        let joint = pick(&mut rng, &["hand", "head", "nope"]);
                        let fast = read(&calls, world, op, &given, joint, false);
                        let slow = read(&calls, world, op, &given, joint, true);
                        assert_eq!(
                            fast, slow,
                            "fixture {kind} seed {seed} op {op} {asked:?} after {:?}",
                            calls.changes
                        );
                        reads += 1;
                        if let Target::Real(e) = asked {
                            if world.is_alive(e)
                                && !calls.changes.is_empty()
                                && calls.seen(world, e, op).is_some()
                            {
                                quick += 1;
                                quick_answered += usize::from(fast.is_ok());
                            }
                        }
                    }
                }
            }
        }
    }
    // The quick way is taken often enough, and often with an answer, for the test to hold it.
    assert!(
        quick * 6 > reads && quick_answered * 20 > reads,
        "{reads} reads, {quick} quick, {quick_answered} answered"
    );
}
