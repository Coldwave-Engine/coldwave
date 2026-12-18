//! Headless tests for the world.

use frost_core::{Role, Schema, Value, World, WorldError};

fn transform() -> Schema {
    Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))
}

#[test]
fn a_component_declared_at_run_time_stores_and_returns_values() {
    let mut world = World::new();
    let player = world
        .declare(
            Schema::new("Player")
                .field("speed", Value::F32(6.0))
                .field("jumps", Value::I32(2))
                .field("name", Value::Str("hero".into()))
                .field("grounded", Value::Bool(true)),
        )
        .unwrap();
    let e = world.spawn();
    world.insert(e, player).unwrap();

    assert_eq!(world.get(e, player, "speed"), Ok(Value::F32(6.0)));
    world.set(e, player, "jumps", Value::I32(1)).unwrap();
    world.set(e, player, "name", Value::Str("ada".into())).unwrap();
    assert_eq!(world.get(e, player, "jumps"), Ok(Value::I32(1)));
    assert_eq!(world.get(e, player, "name"), Ok(Value::Str("ada".into())));
    assert_eq!(world.get(e, player, "grounded"), Ok(Value::Bool(true)));
    assert_eq!(world.component("Player"), Some(player));
}

#[test]
fn errors_carry_stable_codes_and_a_suggestion() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let e = world.spawn();

    let dup = world.declare(transform()).unwrap_err();
    assert_eq!(dup.code(), "E0001");
    assert_eq!(world.get(e, t, "x").unwrap_err().code(), "E0003");
    world.insert(e, t).unwrap();
    assert_eq!(world.get(e, t, "z").unwrap_err().code(), "E0004");
    let mismatch = world.set(e, t, "x", Value::I32(1)).unwrap_err();
    assert_eq!(mismatch.code(), "E0005");
    assert!(mismatch.to_string().contains("Pass a F32 value"));
    world.despawn(e);
    assert_eq!(world.get(e, t, "x"), Err(WorldError::DeadEntity));
    assert_eq!(world.insert(e, t), Err(WorldError::DeadEntity));
}

#[test]
fn a_stale_handle_does_not_reach_the_entity_that_reused_its_slot() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let old = world.spawn();
    world.insert(old, t).unwrap();
    assert!(world.despawn(old));
    assert!(!world.despawn(old));

    let new = world.spawn();
    assert_eq!(new.index(), old.index());
    assert_ne!(new.generation(), old.generation());
    assert!(!world.is_alive(old));
    assert!(!world.has(new, t), "components do not survive a despawn");
    assert_eq!(world.entity_count(), 1);
}

#[test]
fn columns_stay_packed_and_aligned_after_removals() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let entities: Vec<_> = (0..5)
        .map(|i| {
            let e = world.spawn();
            world.insert(e, t).unwrap();
            world.set(e, t, "x", Value::F32(i as f32)).unwrap();
            e
        })
        .collect();

    world.despawn(entities[1]);
    assert!(world.remove(entities[3], t));
    assert!(!world.remove(entities[3], t));

    assert_eq!(world.len(t), 3);
    let xs = world.column_f32(t, "x").unwrap().to_vec();
    assert_eq!(xs.len(), 3);
    for (row, e) in world.entities(t).enumerate() {
        assert_eq!(world.get(e, t, "x"), Ok(Value::F32(xs[row])), "row {row} matches its entity");
    }
    let mut sorted = xs;
    sorted.sort_by(f32::total_cmp);
    assert_eq!(sorted, [0.0, 2.0, 4.0]);
}

#[test]
fn a_system_is_a_function_over_packed_columns() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    for _ in 0..1000 {
        let e = world.spawn();
        world.insert(e, t).unwrap();
    }
    for x in world.column_f32_mut(t, "x").unwrap() {
        *x += 1.5;
    }
    assert!(world.column_f32(t, "x").unwrap().iter().all(|&x| x == 1.5));
    assert!(world.column_f32(t, "missing").is_none());
}

/// A field's role is for tools: a field that names an entity is a text like any other
/// to the world and to its checksum.
#[test]
fn a_field_marked_as_the_name_of_an_entity_is_a_text_to_the_world() {
    let build = |schema: Schema| {
        let mut world = World::new();
        let seeker = world.declare(schema).unwrap();
        let e = world.spawn();
        world.insert(e, seeker).unwrap();
        assert_eq!(world.get(e, seeker, "target"), Ok(Value::Str("hero".into())), "its default");
        world.set(e, seeker, "target", Value::Str("door".into())).unwrap();
        let roles: Vec<Role> = world.schema(seeker).fields().iter().map(|field| field.role).collect();
        (world.checksum(), roles)
    };
    let plain =
        Schema::new("Seeker").field("speed", Value::F32(2.0)).field("target", Value::Str("hero".into()));
    let marked = Schema::new("Seeker").field("speed", Value::F32(2.0)).entity("target", "hero");
    let (plain, marked) = (build(plain), build(marked));
    assert_eq!(plain.0, marked.0, "the same sum");
    assert_eq!((plain.1, marked.1), (vec![Role::Plain, Role::Plain], vec![Role::Plain, Role::Entity]));
    // Declared again under the same name, the last one says what the field is.
    let again = Schema::new("Seeker").entity("target", "").field("target", Value::I32(0));
    assert_eq!(again.fields()[0].role, Role::Plain);
}

#[test]
fn inserting_twice_keeps_the_existing_values() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let e = world.spawn();
    world.insert(e, t).unwrap();
    world.set(e, t, "y", Value::F32(9.0)).unwrap();
    world.insert(e, t).unwrap();
    assert_eq!(world.get(e, t, "y"), Ok(Value::F32(9.0)));
    assert_eq!(world.len(t), 1);
    assert!(!world.is_empty(t));
}

#[test]
fn living_lists_every_entity_in_slot_order_with_or_without_components() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let (a, b, c) = (world.spawn(), world.spawn(), world.spawn());
    world.insert(c, t).unwrap();
    assert_eq!(world.living().collect::<Vec<_>>(), [a, b, c]);

    world.despawn(b);
    assert_eq!(world.living().collect::<Vec<_>>(), [a, c]);
    let reused = world.spawn();
    assert_eq!((reused.index(), reused.generation()), (b.index(), 1));
    assert_eq!(world.living().collect::<Vec<_>>(), [a, reused, c], "the new handle, not the stale one");
    assert_eq!(world.living().count(), world.entity_count());
}

#[test]
fn error_messages_name_no_rust_function() {
    let errors = [
        WorldError::DuplicateComponent("A".into()),
        WorldError::DeadEntity,
        WorldError::MissingComponent("A".into()),
    ];
    for error in errors {
        assert!(!error.to_string().contains("World::"), "{error}");
    }
}

#[test]
fn kept_state_and_the_random_source_are_in_the_snapshot_and_the_checksum() {
    use frost_core::{Data, DataKey};

    let mut world = World::new();
    let bare = world.checksum();
    // An empty state is no state.
    world.set_state("rules.luau", Data::empty());
    assert_eq!(world.checksum(), bare);

    let score = |points: f64| Data::Table(vec![(DataKey::Text("score".into()), Data::Number(points))]);
    world.set_state("rules.luau", score(1.0));
    let one = world.checksum();
    assert_ne!(one, bare);
    world.set_state("rules.luau", score(2.0));
    assert_ne!(world.checksum(), one, "a changed value changes the checksum");
    world.set_state("rules.luau", score(1.0));
    assert_eq!(world.checksum(), one);
    // The same state under another name is another world.
    let mut other = World::new();
    other.set_state("hud.luau", score(1.0));
    assert_ne!(other.checksum(), one);

    // A snapshot brings back the state and the random sequence.
    let snapshot = world.clone();
    let drawn = [world.rng().next_u64(), world.rng().next_u64()];
    assert_ne!(world.checksum(), one, "drawing a number moves the world on");
    world.set_state("rules.luau", score(9.0));
    world = snapshot;
    assert_eq!(world.checksum(), one);
    assert_eq!(world.state("rules.luau"), Some(&score(1.0)));
    assert_eq!([world.rng().next_u64(), world.rng().next_u64()], drawn);

    world.seed(7);
    let mut seven = World::new();
    seven.seed(7);
    assert_eq!(world.rng().next_u64(), seven.rng().next_u64());
    assert_eq!(world.states().map(|(name, _)| name).collect::<Vec<_>>(), ["rules.luau"]);
}

#[test]
fn a_world_summed_with_a_file_renamed_is_the_world_that_names_it_the_new_way() {
    use frost_core::{Data, DataKey};

    let naming = |image: &str, frame: &str| {
        let mut world = World::new();
        let sprite = world.declare(sprite(&["frame"])).unwrap();
        for value in [image, "other.png"] {
            let e = world.spawn();
            world.insert(e, sprite).unwrap();
            world.set(e, sprite, "image", Value::Str(value.into())).unwrap();
            world.set(e, sprite, "frame", Value::Str(frame.into())).unwrap();
        }
        let kept = Data::Table(vec![(DataKey::Text("look".into()), Data::Text(image.into()))]);
        world.set_state("main.luau", kept);
        world
    };
    let served = naming("walker.png", "");
    let texts = [("walker.png", "art/hero.png"), ("./walker.png", "./art/hero.png")];
    assert_eq!(served.checksum_retexted(&texts), naming("art/hero.png", "").checksum());
    assert_ne!(served.checksum_retexted(&texts), served.checksum());
    // A field added later and left at its default stays out, as in the whole checksum.
    assert_eq!(served.checksum_retexted(&[("nothing.png", "x.png")]), served.checksum());
    let framed = naming("walker.png", "run");
    assert_eq!(framed.checksum_retexted(&texts), naming("art/hero.png", "run").checksum());
}

#[test]
fn a_world_summed_with_a_script_renamed_is_the_world_that_keeps_its_state_under_the_new_name() {
    use frost_core::{Data, DataKey};

    let score = |points: f64| Data::Table(vec![(DataKey::Text("score".into()), Data::Number(points))]);
    let keeping = |names: [&str; 2]| {
        let mut world = World::new();
        world.set_state(names[0], score(1.0));
        world.set_state(names[1], score(2.0));
        world
    };
    let served = keeping(["main.luau", "hud.luau"]);
    // The name moves, and with it the state's place among the others: "a.luau" sorts first.
    for to in ["rules.luau", "a.luau", "lib/main.luau"] {
        assert_eq!(served.checksum_renamed("main.luau", to), keeping([to, "hud.luau"]).checksum(), "{to}");
        assert_ne!(served.checksum_renamed("main.luau", to), served.checksum(), "{to}");
    }
    // A name that keeps nothing, or keeps an empty state, changes nothing.
    assert_eq!(served.checksum_renamed("gone.luau", "rules.luau"), served.checksum());
    let mut empty = World::new();
    empty.set_state("main.luau", Data::empty());
    assert_eq!(empty.checksum_renamed("main.luau", "rules.luau"), empty.checksum());
}

/// What a script's static fields hold, kept as numbers, is to the byte the world that keeps
/// their text: the same checksum, a clone the same, and the same moment written, which reads
/// back as the text and is still the same world.
#[test]
fn numbers_kept_are_the_world_that_keeps_their_text() {
    use frost_core::bytes::{Reader, Writer};
    use frost_core::{numbers_text, Data, DataKey};

    let numbers = [3.0, -0.0, 0.25, f64::NAN, 1e300, -7.0];
    let held = |value: Data| {
        let mut world = World::new();
        world.set_state("main.cs", Data::Table(vec![(DataKey::Text("static fields".into()), value)]));
        world
    };
    let kept = held(Data::Numbers(numbers.as_slice().into()));
    let text = held(Data::Text(numbers_text(&numbers)));
    assert_eq!(kept.checksum(), text.checksum());
    assert_eq!(kept.clone().checksum(), kept.checksum());
    let written = |world: &World| {
        let mut bytes = Writer::new();
        world.write_into(&mut bytes);
        bytes.into_bytes()
    };
    assert_eq!(written(&kept), written(&text));
    let read = World::read_from(&mut Reader::new(&written(&kept)), &kept).unwrap();
    assert_eq!((read.checksum(), read.state("main.cs")), (kept.checksum(), kept.state("main.cs")));
    assert_eq!(read.state("main.cs"), text.state("main.cs"));
}

#[test]
fn plain_data_compares_by_value_and_a_nan_equals_itself() {
    use frost_core::{Data, DataKey};
    use std::cmp::Ordering;

    assert_eq!(Data::Number(f64::NAN), Data::Number(f64::NAN));
    assert_ne!(Data::Number(0.0), Data::Number(-0.0));
    assert_ne!(Data::Number(1.0), Data::Text("1".into()));
    assert_ne!(Data::Bool(true), Data::Number(1.0));
    assert!(Data::empty().is_empty() && !Data::Bool(false).is_empty());
    let keys =
        [DataKey::Number(-1.0), DataKey::Number(2.0), DataKey::Text("a".into()), DataKey::Text("b".into())];
    for pair in keys.windows(2) {
        assert_eq!(pair[0].order(&pair[1]), Ordering::Less);
    }
}

/// A version moves with every write of its field and with who has the component, never
/// otherwise, and a world put back from a copy cannot be mistaken for another future
/// of the same copy.
#[test]
fn a_field_s_version_moves_when_its_contents_may_have_and_never_repeats_across_copies() {
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let other = world.declare(Schema::new("Other").field("n", Value::I32(0))).unwrap();
    let e = world.spawn();
    world.insert(e, t).unwrap();
    let versions = |world: &World| (world.version(t, "x").unwrap(), world.version(t, "y").unwrap());
    assert_eq!(world.version(t, "z"), None);

    // Reading, another field, another component, the clock and the events move nothing.
    let (x, y) = versions(&world);
    let _ = (world.get(e, t, "x"), world.checksum(), world.entities(t).count());
    world.insert(e, other).unwrap();
    world.set(e, other, "n", Value::I32(4)).unwrap();
    world.advance_change_tick();
    assert_eq!(versions(&world), (x, y));
    world.set(e, t, "y", Value::F32(2.0)).unwrap();
    assert!(world.version(t, "x") == Some(x) && world.version(t, "y").unwrap() > y);
    assert!(world.component_version(t) > x && world.rows_version(t) <= x);

    // A write moves its field, the value written or not; a column taken to write moves it.
    world.set(e, t, "x", Value::F32(0.0)).unwrap();
    let x = versions(&world).0;
    world.column_f32_mut(t, "x").unwrap();
    assert!(versions(&world).0 > x);

    // An entity that gains or loses the component moves every field of it.
    let (x, y) = versions(&world);
    let second = world.spawn();
    assert_eq!(versions(&world), (x, y), "an entity without the component");
    world.insert(second, t).unwrap();
    let grown = versions(&world);
    assert!(grown.0 > x && grown.1 > y && world.rows_version(t) == grown.0);
    world.despawn(second);
    assert!(versions(&world).0 > grown.0);
    world.despawn(second);
    world.remove(e, other);
    let settled = versions(&world);

    // Two futures of one copy: each has a version the other never has, and the copy
    // itself, put back, has the versions it was taken with.
    let copy = world.clone();
    world.set(e, t, "x", Value::F32(1.0)).unwrap();
    let first = versions(&world).0;
    world = copy.clone();
    assert_eq!(versions(&world), settled);
    world.set(e, t, "x", Value::F32(2.0)).unwrap();
    assert!(versions(&world).0 != first && versions(&world).0 > settled.0);
    assert_eq!(world.checksum(), {
        let mut same = copy.clone();
        same.set(e, t, "x", Value::F32(2.0)).unwrap();
        same.checksum()
    });

    // A copy is another world: it has its own lineage, and the one it was taken of
    // keeps its own, also when it is moved. Rows written after a mark are found by it.
    let (line, moved) = (world.lineage(), copy.lineage());
    assert!(line != moved && copy.clone().lineage() != moved);
    let held = std::mem::take(&mut world);
    world = held;
    assert_eq!(world.lineage(), line);
    let third = world.spawn();
    world.insert(third, t).unwrap();
    let mark = world.mark();
    assert_eq!(world.written_since(t, mark).count(), 0);
    world.set(third, t, "y", Value::F32(5.0)).unwrap();
    assert_eq!(world.written_since(t, mark).collect::<Vec<_>>(), [third]);
    let fourth = world.spawn();
    world.insert(fourth, t).unwrap();
    assert!(!world.lost_since(t, mark));
    world.despawn(third);
    assert!(world.lost_since(t, mark) && !world.lost_since(t, world.mark()));
    assert_eq!(world.written_since(t, mark).collect::<Vec<_>>(), [fourth]);
    assert_eq!(world.written_since(t, 0).count(), 2, "every row, since the beginning");
    world.despawn(fourth);
}

#[test]
fn the_checksum_of_a_part_is_blind_to_the_rest_and_the_whole_is_the_checksum() {
    use frost_core::{Data, DataKey, Part};
    let mut world = World::new();
    let t = world.declare(transform()).unwrap();
    let tag = world.declare(Schema::new("Hero")).unwrap();
    let e = world.spawn();
    world.insert(e, t).unwrap();
    world.insert(e, tag).unwrap();
    world.name(e, "hero").unwrap();
    let state = |steps: f64, room: f64| {
        Data::Table(vec![
            (DataKey::Number(1.0), Data::Bool(true)),
            (DataKey::Text("room".into()), Data::Number(room)),
            (DataKey::Text("steps".into()), Data::Number(steps)),
        ])
    };
    world.set_state("main.luau", state(10.0, 1.0));
    assert_eq!(world.checksum_of(|_| true), world.checksum(), "every part: the checksum itself");

    let no_steps = |part: Part| part != Part::State { script: "main.luau", key: "steps" };
    let no_x = |part: Part| part != Part::Field { component: "Transform", field: "x" };
    let (whole, timeless, without_x) =
        (world.checksum(), world.checksum_of(no_steps), world.checksum_of(no_x));
    assert!(whole != timeless && whole != without_x && timeless != without_x);

    // What was left out may change; what was kept may not.
    world.set_state("main.luau", state(99.0, 1.0));
    assert_eq!(world.checksum_of(no_steps), timeless);
    assert_ne!(world.checksum_of(no_x), without_x);
    world.set_state("main.luau", state(99.0, 2.0));
    assert_ne!(world.checksum_of(no_steps), timeless);
    world.set_state("main.luau", state(10.0, 1.0));
    world.set(e, t, "x", Value::F32(5.0)).unwrap();
    assert_eq!(world.checksum_of(no_x), without_x);
    world.set(e, t, "y", Value::F32(5.0)).unwrap();
    assert_ne!(world.checksum_of(no_x), without_x);

    // A number key is named as a script would print it; a tag component is a part too.
    let no_one = |part: Part| part != Part::State { script: "main.luau", key: "1" };
    assert_ne!(world.checksum_of(no_one), world.checksum());
    let before = world.checksum_of(|part| matches!(part, Part::Field { component: "Hero", .. }));
    assert!(world.remove(e, tag));
    assert_ne!(world.checksum_of(|part| matches!(part, Part::Field { component: "Hero", .. })), before);
    let only_random = |part: Part| part == Part::Random;
    let stood = world.checksum_of(only_random);
    world.rng().next_u64();
    assert_ne!(world.checksum_of(only_random), stood);
    assert_eq!(world.checksum_of(|_| false), World::new().checksum_of(|_| false), "no part: no world");
}

/// A world of three things with a `Sprite`, `write` setting each named field of each to
/// its value: its checksum, and that of every part.
fn sprites(schema: Schema, write: &[(&str, &str)]) -> (u64, u64) {
    let mut world = World::new();
    let sprite = world.declare(schema).unwrap();
    for _ in 0..3 {
        let e = world.spawn();
        world.insert(e, sprite).unwrap();
        for (field, value) in write {
            world.set(e, sprite, field, Value::Str((*value).into())).unwrap();
        }
    }
    (world.checksum(), world.checksum_of(|_| true))
}

fn sprite(added: &[&str]) -> Schema {
    let mut schema = Schema::new("Sprite").field("image", Value::Str(String::new()));
    for name in added {
        schema = schema.field(*name, Value::Str(String::new())).added(name);
    }
    schema.field("w", Value::F32(0.0))
}

#[test]
fn a_field_added_later_is_out_of_the_checksum_until_a_row_writes_it() {
    let (old, _) = sprites(sprite(&[]), &[]);
    assert_eq!(
        sprites(sprite(&["frame"]), &[]),
        (old, old),
        "left at its default: the old checksum, byte for byte"
    );
    let (written, part) = sprites(sprite(&["frame"]), &[("frame", "run_0")]);
    assert_ne!(written, old, "a game that writes it is told apart by it");
    assert_eq!(written, part, "and the whole is still the checksum of every part");
    assert_eq!(
        sprites(sprite(&["frame"]), &[("frame", "run_0"), ("frame", "")]),
        (old, old),
        "set, then put back to the default: as if never set"
    );
    let plain = Schema::new("Sprite")
        .field("image", Value::Str(String::new()))
        .field("frame", Value::Str(String::new()))
        .field("w", Value::F32(0.0));
    assert_ne!(sprites(plain, &[]).0, old, "a field not marked is in the checksum from the start");
}

#[test]
fn two_added_fields_set_to_the_same_value_do_not_hash_alike() {
    // Without a tag, a world with only `frame` set and one with only `skin` set would feed
    // the same column bytes.
    let one = sprites(sprite(&["frame", "skin"]), &[("frame", "x")]).0;
    let other = sprites(sprite(&["frame", "skin"]), &[("skin", "x")]).0;
    assert_ne!(one, other);
}

/// Not-a-number has many bit patterns, and machines disagree on which one an operation
/// makes: `0/0` is positive on Arm, negative on x86, either in WebAssembly; `-(0/0)` flips
/// it anywhere. The world reads every one as the same value, so the checksum, the test
/// of whether a column is one value, and the equality of kept data agree on every machine.
#[test]
fn every_not_a_number_is_the_same_value_to_the_checksum_and_to_kept_data() {
    use frost_core::{Data, DataKey};
    let patterns = [f32::NAN, -f32::NAN, f32::from_bits(0x7fc0_0001), f32::from_bits(0xffa0_0000)];
    let sums: Vec<u64> = patterns
        .iter()
        .map(|nan| {
            let mut world = World::new();
            let id = world.declare(transform()).unwrap();
            let e = world.spawn();
            world.insert(e, id).unwrap();
            world.set(e, id, "x", Value::F32(*nan)).unwrap();
            world.checksum()
        })
        .collect();
    assert!(sums.windows(2).all(|pair| pair[0] == pair[1]), "a column: {sums:x?}");

    let kept = |nan: f64| Data::Table(vec![(DataKey::Text("hp".into()), Data::Number(nan))]);
    let (plus, minus) = (kept(f64::NAN), kept(-f64::NAN));
    assert_eq!(plus, minus, "kept data with not-a-number in it equals itself whatever its bits");
    let sum = |data: Data| {
        let mut world = World::new();
        world.set_state("rules.luau", data);
        world.checksum()
    };
    assert_eq!(sum(plus), sum(minus), "kept data");
}

#[test]
fn the_shape_version_moves_with_things_parts_and_names_and_not_with_values() {
    let mut world = World::new();
    let place = world.declare(transform()).unwrap();
    let mut seen = vec![world.shape_version()];
    let mut moved = |world: &World, what: &str| {
        let now = world.shape_version();
        assert!(!seen.contains(&now), "{what}: a version never comes again");
        seen.push(now);
    };
    let thing = world.spawn();
    moved(&world, "spawn");
    world.insert(thing, place).unwrap();
    moved(&world, "insert");
    world.name(thing, "box").unwrap();
    moved(&world, "name");
    // A value written, a part it has already, a name it has already: the same.
    let before = world.shape_version();
    world.set(thing, place, "x", Value::F32(3.0)).unwrap();
    world.insert(thing, place).unwrap();
    world.name(thing, "box").unwrap();
    assert_eq!(world.shape_version(), before);
    // A copy has its world's; put back, the world is that moment's again.
    let copy = world.clone();
    assert_eq!(copy.shape_version(), before);
    assert!(world.remove(thing, place));
    moved(&world, "remove");
    assert!(world.despawn(thing));
    moved(&world, "despawn");
    world = copy;
    assert_eq!(world.shape_version(), before);
}

#[test]
fn put_changed_writes_only_a_value_that_is_another() {
    let mut world = World::new();
    let position = world.declare(Schema::new("Position").field("x", Value::F32(0.0))).unwrap();
    let x = world.field(position, "x").unwrap();
    let entity = world.spawn();
    world.insert(entity, position).unwrap();
    assert!(world.put_changed(entity, x, &Value::F32(2.0)));
    let version = world.version(position, "x");
    // The value it holds: nothing written, so nothing a reader keeps is made again.
    assert!(!world.put_changed(entity, x, &Value::F32(2.0)));
    assert_eq!(world.version(position, "x"), version);
    // Every not-a-number is one value, as the checksum reads them.
    assert!(world.put_changed(entity, x, &Value::F32(f32::NAN)));
    assert!(!world.put_changed(entity, x, &Value::F32(-f32::NAN)));
    // Refused as `put` refuses: another type, a part it has not, a thing that is gone.
    assert!(!world.put_changed(entity, x, &Value::I32(3)));
    world.despawn(entity);
    assert!(!world.put_changed(entity, x, &Value::F32(3.0)));
}

#[test]
fn insert_holding_comes_to_an_insert_and_a_put_of_each_value() {
    let schema = || {
        Schema::new("Tween")
            .field("slot", Value::I32(0))
            .field("field", Value::Str(String::new()))
            .field("time", Value::F32(0.0))
            .field("ease", Value::Str("linear".into()))
    };
    let (mut one, mut other) = (World::new(), World::new());
    for (world, at_once) in [(&mut one, true), (&mut other, false)] {
        let tween = world.declare(schema()).unwrap();
        let [slot, field, time] = ["slot", "field", "time"].map(|name| world.field(tween, name).unwrap());
        // A value of another type is left out; of two for one field the last stays.
        let values = [
            (slot, Value::I32(7)),
            (field, Value::Str("x".into())),
            (time, Value::I32(3)),
            (slot, Value::I32(9)),
            (slot, Value::F32(1.0)),
        ];
        let entity = world.spawn();
        let mark = world.mark();
        if at_once {
            world.insert_holding(entity, tween, values).unwrap();
        } else {
            world.insert(entity, tween).unwrap();
            for (field, value) in &values {
                world.put(entity, *field, value);
            }
        }
        assert_eq!(world.get(entity, tween, "slot"), Ok(Value::I32(9)));
        assert_eq!(world.get(entity, tween, "field"), Ok(Value::Str("x".into())));
        assert_eq!(world.get(entity, tween, "time"), Ok(Value::F32(0.0)));
        assert_eq!(world.get(entity, tween, "ease"), Ok(Value::Str("linear".into())));
        assert_eq!(world.written_since(tween, mark).collect::<Vec<_>>(), [entity]);
        assert!(world.version(tween, "slot").unwrap() > mark);
        // On a thing that has the part, each value is put; on one that is gone, refused.
        world.insert_holding(entity, tween, [(slot, Value::I32(2))]).unwrap();
        assert_eq!(world.get(entity, tween, "slot"), Ok(Value::I32(2)));
        world.despawn(entity);
        assert_eq!(world.insert_holding(entity, tween, [(slot, Value::I32(2))]), Err(WorldError::DeadEntity));
    }
    assert_eq!(one.checksum(), other.checksum());
}
