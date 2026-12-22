//! What a script host is lent: the world's own lists of which entity is at which row,
//! and columns of whole numbers and of true-or-false to write.

use frost_core::{Schema, Value, World};

/// What `get`, `set` and `has` ask of the world, asked of the three lists alone.
fn row(world: &World, component: frost_core::ComponentId, slot: u32, uses: u32) -> Option<usize> {
    let rows = world.rows_by_slot(component);
    let known = world.uses().get(slot as usize) == Some(&uses);
    rows.get(slot as usize).copied().filter(|row| known && *row != u32::MAX).map(|row| row as usize)
}

#[test]
fn the_three_lists_answer_what_the_world_answers_through_spawns_and_removals() {
    let mut world = World::new();
    let body = world.declare(Schema::new("Body").field("x", Value::F32(0.0))).unwrap();
    let mote = world.declare(Schema::new("Mote").field("kind", Value::I32(0))).unwrap();
    let mut made = Vec::new();
    for at in 0..40u32 {
        let entity = world.spawn();
        world.insert(entity, body).unwrap();
        if at % 3 != 0 {
            world.insert(entity, mote).unwrap();
        }
        made.push(entity);
    }
    // Holes, a slot used again, and a component taken off: every way a row moves.
    world.despawn(made[4]);
    world.despawn(made[17]);
    world.remove(made[8], mote);
    let again = world.spawn();
    world.insert(again, mote).unwrap();
    made.push(again);

    for component in [body, mote] {
        let slots = world.slots(component);
        assert_eq!(slots.len(), world.len(component));
        for (at, entity) in world.entities(component).enumerate() {
            assert_eq!(slots[at], entity.index(), "the slot of row {at}");
            assert_eq!(world.uses()[entity.index() as usize], entity.generation());
        }
        for entity in &made {
            let asked = row(&world, component, entity.index(), entity.generation());
            assert_eq!(asked, world.row(*entity, component), "{entity:?}");
        }
        // A slot the component never saw, and one no entity ever had.
        assert_eq!(row(&world, component, 4000, 0), None);
    }
    // The handle from before the slot was used again names nothing, in any component.
    assert_eq!(again.index(), made[17].index());
    assert_eq!(row(&world, body, made[17].index(), made[17].generation()), None);
    assert_eq!(row(&world, mote, again.index(), again.generation()), world.row(again, mote));
}

#[test]
fn whole_numbers_and_truths_are_written_through_their_columns_and_count_as_written() {
    let mut world = World::new();
    let schema = Schema::new("Mote").field("kind", Value::I32(1)).field("lit", Value::Bool(false));
    let mote = world.declare(schema.field("x", Value::F32(0.0))).unwrap();
    let entities: Vec<_> = (0..3).map(|_| world.spawn()).collect();
    for entity in &entities {
        world.insert(*entity, mote).unwrap();
    }
    let (kind, lit, x) =
        (world.version(mote, "kind").unwrap(), world.version(mote, "lit").unwrap(), world.version(mote, "x"));
    let mark = world.mark();

    world.column_i32_mut(mote, "kind").unwrap().set(1, 7);
    assert_eq!(world.get(entities[1], mote, "kind"), Ok(Value::I32(7)));
    assert_ne!(world.version(mote, "kind").unwrap(), kind);
    assert_eq!(world.version(mote, "lit").unwrap(), lit, "the other column is as it was");
    assert_eq!(world.written_since(mote, mark).count(), 3, "every row counts as written");

    world.column_bool_mut(mote, "lit").unwrap().set(2, true);
    assert_eq!(world.get(entities[2], mote, "lit"), Ok(Value::Bool(true)));
    assert_ne!(world.version(mote, "lit").unwrap(), lit);
    assert_eq!(world.version(mote, "x"), x);

    // A column is lent as what it is, and a name the component has not is no column.
    assert!(world.column_i32_mut(mote, "lit").is_none());
    assert!(world.column_bool_mut(mote, "kind").is_none());
    assert!(world.column_i32_mut(mote, "missing").is_none());
    assert_eq!(world.column_i32(mote, "kind").unwrap().to_vec(), vec![1, 7, 1]);
    assert_eq!(world.column_bool(mote, "lit").unwrap().to_vec(), vec![false, false, true]);
}

/// Columns taken together leave the world as taking each in turn leaves it, to the byte of
/// what a snapshot keeps, with the same rows written and changed, and those not taken as
/// they were.
#[test]
fn columns_taken_together_are_marked_as_columns_taken_one_by_one() {
    let made = || {
        let mut world = World::new();
        let schema = Schema::new("Mote").field("kind", Value::I32(1)).field("lit", Value::Bool(false));
        let schema = schema.field("x", Value::F32(0.0)).field("name", Value::Str(String::new()));
        let mote = world.declare(schema.field("y", Value::F64(0.0))).unwrap();
        let entities: Vec<_> = (0..5).map(|_| world.spawn()).collect();
        for entity in &entities {
            world.insert(*entity, mote).unwrap();
        }
        world.advance_change_tick();
        world.set(entities[3], mote, "y", Value::F64(2.0)).unwrap();
        world.advance_change_tick();
        (world, mote)
    };
    let bytes = |world: &World| {
        let mut writer = frost_core::bytes::Writer::new();
        world.write_into(&mut writer);
        writer.into_bytes()
    };
    let (mut one, mote) = made();
    let (mut all, _) = made();
    let (y, mark, tick) =
        ([one.version(mote, "y"), all.version(mote, "y")], all.mark(), all.change_tick() - 1);
    one.column_i32_mut(mote, "kind").unwrap().set(1, 7);
    one.column_bool_mut(mote, "lit").unwrap().set(2, true);
    one.column_f32_mut(mote, "x").unwrap().set(4, 0.5);
    let mut taken = all.take_columns(mote, ["kind", "lit", "x", "missing"]);
    taken.i32("kind").unwrap().set(1, 7);
    taken.bool("lit").unwrap().set(2, true);
    taken.f32("x").unwrap().set(4, 0.5);
    // Only what was taken, and only as what it is.
    assert!(taken.f64("y").is_none() && taken.i32("lit").is_none() && taken.f32("missing").is_none());
    assert_eq!(bytes(&all), bytes(&one));
    for (world, y) in [&one, &all].into_iter().zip(y) {
        assert_eq!(world.version(mote, "y"), y, "a column not taken keeps its version");
        assert_eq!(world.written_since(mote, mark).count(), 5);
        assert_eq!(world.changed_since(mote, tick).count(), 5);
    }
    for field in ["kind", "lit", "x"] {
        assert!(all.version(mote, field).unwrap() > mark, "{field} has a new version");
    }
}

/// Every version a component's set of rows had in a test, each with the rows it had then.
struct Seen(Vec<(u64, Vec<u32>)>);

impl Seen {
    /// Holds that the version is one the component never had, and keeps it.
    fn moved(&mut self, world: &World, component: frost_core::ComponentId, what: &str) {
        let now = world.rows_version(component);
        assert!(self.0.iter().all(|(version, _)| *version != now), "{what}: a version it had before");
        self.0.push((now, world.slots(component).to_vec()));
    }

    /// Holds that the version is the last one kept, and the rows are what they were then.
    fn still(&self, world: &World, component: frost_core::ComponentId, what: &str) {
        let (version, rows) = self.0.last().unwrap();
        assert_eq!(world.rows_version(component), *version, "{what}");
        assert_eq!(world.slots(component), rows.as_slice(), "{what}");
    }
}

/// A host that found two components' rows to be the same entities in the same order
/// keeps the two versions beside the answer, and looks again only when one is another.
/// That holds only if the version moves with every change of who has the component, the
/// order of its rows included, and it is worth something only if nothing else moves it.
#[test]
fn the_version_of_who_has_a_component_moves_with_every_change_of_who_and_with_nothing_else() {
    let mut world = World::new();
    let mote = world.declare(Schema::new("Mote").field("kind", Value::I32(0))).unwrap();
    let body = world.declare(Schema::new("Body").field("x", Value::F32(0.0))).unwrap();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let mut seen = Seen(vec![(world.rows_version(mote), Vec::new())]);

    // An entity with no component changes no component; one that gains it does.
    let [a, b, c] = [world.spawn(), world.spawn(), world.spawn()];
    seen.still(&world, mote, "three entities without it");
    for entity in [a, b, c] {
        world.insert(entity, mote).unwrap();
        seen.moved(&world, mote, "an entity gained it");
    }
    let (first, in_order) = (seen.0.len() - 1, [a.index(), b.index(), c.index()]);
    assert_eq!(world.slots(mote), in_order);

    // What its fields hold, and what happens to another component or to an entity that
    // has not this one, is not who has it.
    world.insert(a, mote).unwrap();
    world.set(a, mote, "kind", Value::I32(3)).unwrap();
    world.column_i32_mut(mote, "kind").unwrap().set(1, 7);
    world.insert(a, body).unwrap();
    world.remove(a, body);
    let passer = world.spawn();
    world.insert(passer, body).unwrap();
    world.despawn(passer);
    assert!(!world.remove(passer, mote), "an entity that is gone has nothing to lose");
    world.name(b, "lead").unwrap();
    world.advance_change_tick();
    let _ = world.checksum();
    seen.still(&world, mote, "fields, another component, an entity without it");

    // One that loses it moves the version, and the last row takes the place of the one
    // that went. Losing it twice is losing it once.
    assert!(world.remove(a, mote));
    seen.moved(&world, mote, "an entity lost it");
    assert_eq!(world.slots(mote), [c.index(), b.index()]);
    assert!(!world.remove(a, mote));
    seen.still(&world, mote, "it had lost it already");
    // The same three entities as at first, at other rows: another version, because the
    // order of the rows is part of what a version stands for.
    world.insert(a, mote).unwrap();
    seen.moved(&world, mote, "it gained it again");
    assert_eq!(world.slots(mote), [c.index(), b.index(), a.index()]);
    assert_eq!(seen.0[first].1, in_order);

    // A despawn takes what is under the entity in the same call, and what is under that:
    // however many rows go, the version after the call is a new one.
    let wing = world.spawn();
    let tip = world.spawn();
    for (entity, of) in [(wing, "lead"), (tip, "wing")] {
        world.insert(entity, mote).unwrap();
        seen.moved(&world, mote, "an entity under another gained it");
        world.insert(entity, parent).unwrap();
        world.set(entity, parent, "of", Value::Str(of.to_owned())).unwrap();
        world.name(entity, if of == "lead" { "wing" } else { "tip" }).unwrap();
    }
    seen.still(&world, mote, "who is under whom is not who has it");
    assert!(world.despawn(b));
    assert!(!world.is_alive(wing) && !world.is_alive(tip), "what was under it went with it");
    seen.moved(&world, mote, "a despawn that took three rows");
    assert_eq!(world.slots(mote), [c.index(), a.index()]);

    // A copy has the rows and says so. Two futures of one copy never share a version, and
    // the copy put back has the version it was taken with: equal versions, equal rows.
    let copy = world.clone();
    seen.still(&copy, mote, "a copy");
    world.despawn(c);
    seen.moved(&world, mote, "one future");
    world = copy.clone();
    let taken = seen.0.iter().rev().nth(1).unwrap();
    assert_eq!((world.rows_version(mote), world.slots(mote)), (taken.0, taken.1.as_slice()), "put back");
    world.despawn(a);
    seen.moved(&world, mote, "the other future");
    assert_eq!(world.slots(mote), [c.index()]);
}
