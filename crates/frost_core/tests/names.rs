//! Names: an entity can be found by one, and a name is world state.

use frost_core::{Entity, Schema, Value, World, WorldError};

#[test]
fn a_name_finds_one_living_entity_and_is_part_of_the_world() {
    let mut world = World::new();
    let (door, key) = (world.spawn(), world.spawn());
    let bare = world.checksum();
    world.name(door, "door").unwrap();
    assert_eq!(
        (world.named("door"), world.name_of(door), world.name_of(key)),
        (Some(door), Some("door"), None)
    );
    assert_ne!(world.checksum(), bare, "the checksum covers names");

    // One name, one entity; naming again is fine, and a second name renames.
    assert_eq!(world.name(key, "door"), Err(WorldError::DuplicateName("door".to_owned())));
    assert_eq!(world.name(door, "door"), Ok(()));
    world.name(door, "gate").unwrap();
    assert_eq!((world.named("door"), world.named("gate")), (None, Some(door)));
    world.name(key, "door").unwrap();
    let names: Vec<_> = world.names().collect();
    assert_eq!(names, [("door", key), ("gate", door)], "in name order");

    // A clone is a snapshot with its names, and restoring it brings them back.
    let snapshot = world.clone();
    assert!(world.despawn(door));
    assert_eq!(
        (world.named("gate"), world.name_of(door)),
        (None, None),
        "a despawned entity gives its name up"
    );
    let reused = world.spawn();
    assert_eq!(world.name_of(reused), None, "and the next entity in its slot does not inherit it");
    world.name(reused, "gate").unwrap();
    assert_eq!(world.name(door, "x"), Err(WorldError::DeadEntity));
    world = snapshot;
    assert_eq!((world.named("gate"), world.checksum()), (Some(door), world.clone().checksum()));
}

#[test]
fn the_error_says_what_to_do() {
    let error = WorldError::DuplicateName("door".to_owned());
    assert_eq!(error.code(), "E0006");
    assert!(error.to_string().starts_with("E0006: another entity is already named \"door\"."), "{error}");
}

/// A UI node goes with the node its `Node.parent` names, and what is in that; a
/// thing that only names it, with no `Node` of its own to be in it, stays.
#[test]
fn despawning_a_node_despawns_the_nodes_in_it() {
    let mut world = World::new();
    let node = world.declare(Schema::new("Node").field("parent", Value::Str(String::new()))).unwrap();
    let made: Vec<Entity> = ["card", "close", "label", "score", "plain"]
        .into_iter()
        .map(|name| {
            let entity = world.spawn();
            world.name(entity, name).unwrap();
            entity
        })
        .collect();
    for (at, parent) in [(0, ""), (1, "card"), (2, "close"), (3, "")] {
        world.insert(made[at], node).unwrap();
        world.set(made[at], node, "parent", Value::Str(parent.to_owned())).unwrap();
    }
    // A node named as a parent by nothing takes nothing; one with no `Node` neither.
    assert!(world.despawn(made[4]));
    assert_eq!(world.living().count(), 4);
    assert!(world.despawn_with_nodes(made[0]));
    let left: Vec<Entity> = world.living().collect();
    assert_eq!(left, [made[3]], "the card took its button and the button's label");
    assert!(!world.despawn(made[2]), "the label is gone already");

    // The engine's own despawn (every thing of a scene that leaves, in slot order) takes
    // what is under a thing and leaves nodes to their own turn.
    let (panel, word) = (world.spawn(), world.spawn());
    for (entity, name, parent) in [(panel, "panel", ""), (word, "word", "panel")] {
        world.name(entity, name).unwrap();
        world.insert(entity, node).unwrap();
        world.set(entity, node, "parent", Value::Str(parent.to_owned())).unwrap();
    }
    assert!(world.despawn(panel));
    assert!(world.is_alive(word));
}

/// A 2D skeleton's bone, as a clip's key or a skin names it: under the thing that names it,
/// or under a thing above that one, nearest first, or else by its own name.
#[test]
fn a_bone_is_found_under_the_thing_that_names_it_or_the_things_above() {
    let mut world = World::new();
    let parent = world.declare(frost_core::parent_schema()).unwrap();
    let named = |world: &mut World, name: &str| {
        let e = world.spawn();
        world.name(e, name).unwrap();
        e
    };
    let (hero, cape, arm, loose) = (
        named(&mut world, "hero"),
        named(&mut world, "hero/cape"),
        named(&mut world, "hero/arm"),
        named(&mut world, "leg"),
    );
    world.insert(cape, parent).unwrap();
    world.set(cape, parent, "of", Value::Str("hero".into())).unwrap();
    assert_eq!(world.bone(hero, "arm"), Some(arm));
    assert_eq!(world.bone(cape, "arm"), Some(arm), "found under the thing above");
    assert_eq!(world.bone(cape, "leg"), Some(loose), "or by its own name");
    assert_eq!(world.bone(cape, "tail"), None);
}
