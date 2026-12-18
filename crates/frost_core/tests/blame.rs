//! Who wrote what, on a bare world.

use frost_core::{Schema, Value, World, Writer, WriterKind, HISTORY};

fn world() -> (World, frost_core::ComponentId) {
    let mut world = World::new();
    let at = world
        .declare(Schema::new("At").field("x", Value::F32(0.0)).field("name", Value::Str(String::new())))
        .unwrap();
    (world, at)
}

fn script(line: u32) -> Writer {
    Writer { kind: WriterKind::Script, a: 0, b: line }
}

#[test]
fn a_world_keeps_runs_of_writes_only_while_it_is_asked_to() {
    let (mut world, at) = world();
    let dot = world.spawn();
    world.insert(dot, at).unwrap();
    // Not tracking: nothing is kept, and saying who writes is nothing.
    assert_eq!(world.writing(script(1)), Writer::default());
    world.set(dot, at, "x", Value::F32(1.0)).unwrap();
    assert!(!world.tracking() && world.blame(dot, at, "x").unwrap().is_empty());
    assert_eq!((world.maker(dot), world.tracked()), (None, (0, 0)));

    world.track(true);
    assert_eq!(world.writing(script(7)), Writer::default());
    world.writing_step(3);
    world.set(dot, at, "x", Value::F32(2.0)).unwrap();
    world.writing_step(4);
    world.set(dot, at, "x", Value::F32(3.0)).unwrap();
    // The same writer again is the same run: its first and last step, and how many.
    let runs = world.blame(dot, at, "x").unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].writer, runs[0].first, runs[0].last, runs[0].writes), (script(7), 3, 4, 2));
    assert_eq!((&runs[0].old, &runs[0].new), (&Value::F32(1.0), &Value::F32(3.0)));
    // Another writer starts another run; a field nobody wrote has none.
    assert_eq!(world.writing(script(9)), script(7));
    world.set(dot, at, "x", Value::F32(3.0)).unwrap();
    let runs = world.blame(dot, at, "x").unwrap();
    assert_eq!(
        (runs.len(), runs[1].writer, &runs[1].old, runs[1].writes),
        (2, script(9), &Value::F32(3.0), 1)
    );
    assert!(world.blame(dot, at, "name").unwrap().is_empty());
    assert_eq!(world.tracked(), (1, 2));
    assert!(world.blame(dot, at, "nope").is_err());

    // Who made an entity, and when; text is kept like any value.
    world.writing_step(5);
    let made = world.spawn();
    world.insert(made, at).unwrap();
    world.set(made, at, "name", Value::Str("b".to_owned())).unwrap();
    assert_eq!(world.maker(made), Some((5, script(9))));
    assert_eq!(world.maker(dot), None, "it was made before the world kept anything");
    assert_eq!(world.blame(made, at, "name").unwrap()[0].new, Value::Str("b".to_owned()));

    // Only the latest runs are kept.
    for line in 0..20 {
        world.writing(script(100 + line));
        world.set(made, at, "x", Value::F32(line as f32)).unwrap();
    }
    let runs = world.blame(made, at, "x").unwrap();
    assert_eq!((runs.len(), runs[0].writer, runs[HISTORY - 1].writer), (HISTORY, script(112), script(119)));

    // A component taken off and an entity despawned take their histories with them,
    // and the entity that gets the slot next starts with none.
    world.remove(dot, at);
    world.insert(dot, at).unwrap();
    assert!(world.blame(dot, at, "x").unwrap().is_empty());
    world.despawn(made);
    let next = world.spawn();
    world.insert(next, at).unwrap();
    assert_eq!(next.index(), made.index());
    assert!(world.blame(next, at, "x").unwrap().is_empty());
    assert_eq!(world.tracked(), (0, 0));

    // A clone carries what is kept; stopping forgets it.
    world.set(next, at, "x", Value::F32(9.0)).unwrap();
    let copy = world.clone();
    world.track(false);
    assert_eq!((world.tracked(), copy.tracked()), ((0, 0), (1, 1)));
    assert!(world.blame(next, at, "x").unwrap().is_empty());
}

#[test]
fn tracking_is_no_part_of_the_world_s_checksum() {
    let play = |track: bool| {
        let (mut world, at) = world();
        world.track(track);
        for step in 0..50_u32 {
            world.writing_step(step);
            world.writing(script(step % 3));
            let dot = world.spawn();
            world.insert(dot, at).unwrap();
            world.set(dot, at, "x", Value::F32(step as f32)).unwrap();
            if step % 7 == 0 {
                world.despawn(dot);
            }
        }
        world.checksum()
    };
    assert_eq!(play(true), play(false));
}

/// What the world kept of each field before a write cost it no search (a map by entity
/// and by field, every write changing its run): the answers it gives are the ones to keep.
#[derive(Default)]
struct Model {
    fields: std::collections::BTreeMap<(frost_core::Entity, u32, &'static str), Vec<frost_core::Change>>,
    writer: Writer,
    step: u32,
}

impl Model {
    fn wrote(&mut self, key: (frost_core::Entity, u32, &'static str), old: Value, new: &Value) {
        let runs = self.fields.entry(key).or_default();
        match runs.last_mut() {
            Some(run) if run.writer == self.writer && run.writer.kind != WriterKind::Client => {
                (run.last, run.writes, run.new) = (self.step, run.writes + 1, new.clone());
            }
            _ => {
                if runs.len() == HISTORY {
                    runs.remove(0);
                }
                let (writer, step) = (self.writer, self.step);
                runs.push(frost_core::Change {
                    writer,
                    first: step,
                    last: step,
                    writes: 1,
                    old,
                    new: new.clone(),
                });
            }
        }
    }
}

#[test]
fn every_answer_is_the_one_a_map_of_every_write_gives() {
    let mut world = World::new();
    let parts = [
        Schema::new("At").field("x", Value::F32(0.0)).field("name", Value::Str(String::new())),
        Schema::new("Is")
            .field("n", Value::I32(0))
            .field("u", Value::U32(0))
            .field("d", Value::F64(0.0))
            .field("on", Value::Bool(false)),
    ];
    let parts: Vec<_> = parts.into_iter().map(|part| world.declare(part).unwrap()).collect();
    let fields: [(u32, &str); 6] = [(0, "x"), (0, "name"), (1, "n"), (1, "u"), (1, "d"), (1, "on")];
    world.track(true);
    let mut model = Model::default();
    let mut things: Vec<frost_core::Entity> = Vec::new();
    // The same numbers every run: a multiply and an add, the high bits taken.
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut draw = |below: u32| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((seed >> 33) as u32) % below
    };
    for turn in 0..20_000u32 {
        if turn % 50 == 0 {
            model.step += 1;
            world.writing_step(model.step);
        }
        match draw(100) {
            // Another writer: a script's line, a system, a client (whose writes never join).
            0..=14 => {
                let kind = [WriterKind::Script, WriterKind::System, WriterKind::Client][draw(3) as usize];
                model.writer = Writer { kind, a: draw(2), b: draw(3) };
                world.writing(model.writer);
            }
            15..=19 if things.len() < 40 => {
                let thing = world.spawn();
                for part in &parts {
                    world.insert(thing, *part).unwrap();
                }
                things.push(thing);
            }
            // A thing goes, and its slot is another's after: nothing of it is the next one's.
            20..=22 if !things.is_empty() => {
                let gone = things.swap_remove(draw(things.len() as u32) as usize);
                assert!(world.despawn(gone));
                model.fields.retain(|(thing, _, _), _| *thing != gone);
            }
            // A part goes and comes back: its fields' runs are forgotten, the other part's kept.
            23..=24 if !things.is_empty() => {
                let (thing, part) = (things[draw(things.len() as u32) as usize], draw(2));
                assert!(world.remove(thing, parts[part as usize]));
                world.insert(thing, parts[part as usize]).unwrap();
                model.fields.retain(|(of, in_part, _), _| (*of, *in_part) != (thing, part));
            }
            _ if !things.is_empty() => {
                let thing = things[draw(things.len() as u32) as usize];
                let (part, field) = fields[draw(6) as usize];
                let new = match field {
                    "x" => Value::F32(draw(5) as f32 * 0.5 - 1.0),
                    "name" => Value::Str(format!("n{}", draw(4))),
                    "n" => Value::I32(draw(7) as i32 - 3),
                    "u" => Value::U32(u32::MAX - draw(3)),
                    "d" => Value::F64(f64::from(draw(9)) * -0.25),
                    _ => Value::Bool(draw(2) == 1),
                };
                let old = world.get(thing, parts[part as usize], field).unwrap();
                model.wrote((thing, part, field), old, &new);
                // Half by name, half by a handle, as a script's write comes.
                match draw(2) {
                    0 => world.set(thing, parts[part as usize], field, new).unwrap(),
                    _ => {
                        let handle = world.field(parts[part as usize], field).unwrap();
                        assert!(world.put(thing, handle, &new));
                    }
                }
            }
            _ => {}
        }
        // Every field of every thing answers as the map does, and so do the counts; a
        // copy of the world answers the same.
        if turn % 97 == 0 || turn == 19_999 {
            let copy = world.clone();
            for thing in &things {
                for (part, field) in fields {
                    let kept = model.fields.get(&(*thing, part, field)).cloned().unwrap_or_default();
                    assert_eq!(
                        world.blame(*thing, parts[part as usize], field).unwrap(),
                        kept,
                        "turn {turn}"
                    );
                    assert_eq!(copy.blame(*thing, parts[part as usize], field).unwrap(), kept, "turn {turn}");
                }
            }
            let runs: usize = model.fields.values().map(Vec::len).sum();
            assert_eq!(world.tracked(), (model.fields.len(), runs), "turn {turn}");
        }
    }
    assert!(model.fields.values().any(|runs| runs.len() == HISTORY), "some field filled its history");
}
