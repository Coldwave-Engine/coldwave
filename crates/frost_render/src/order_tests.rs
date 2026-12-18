//! `Order` and groups in the batch (`order.rs`).

use super::*;
use frost_core::Value;

const VIEW: Camera = Camera { left: 0.0, right: 320.0, bottom: 0.0, top: 180.0 };

/// A square of colour `blue` in `layer`, named `name`, under `under` when that is not "".
fn part(world: &mut World, r: &Renderer, name: &str, under: &str, blue: i32, layer: i32) -> Entity {
    let e = world.spawn();
    world.name(e, name).unwrap();
    world.insert(e, r.transform).unwrap();
    world.insert(e, r.rect).unwrap();
    world.set(e, r.rect, "color", Value::I32(blue)).unwrap();
    world.set(e, r.rect, "layer", Value::I32(layer)).unwrap();
    if !under.is_empty() {
        let parent = world.component(frost_core::PARENT).unwrap();
        world.insert(e, parent).unwrap();
        world.set(e, parent, "of", Value::Str(under.into())).unwrap();
    }
    e
}

fn order(r: &mut Renderer, world: &World) -> Vec<u8> {
    r.batch(world, VIEW);
    r.quads.iter().map(|quad| quad.color.b).collect()
}

fn ordered(world: &mut World, r: &Renderer, e: Entity, at: i32, group: bool) {
    world.insert(e, r.ordered).unwrap();
    world.set(e, r.ordered, "at", Value::I32(at)).unwrap();
    world.set(e, r.ordered, "group", Value::Bool(group)).unwrap();
}

#[test]
fn order_places_a_thing_within_its_layer_before_height_and_slot() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    world.declare(frost_core::parent_schema()).unwrap();
    let a = part(&mut world, &r, "a", "", 1, 0);
    let b = part(&mut world, &r, "b", "", 2, 0);
    part(&mut world, &r, "c", "", 3, 0);
    let top = part(&mut world, &r, "top", "", 4, 1);
    assert_eq!(order(&mut r, &world), [1, 2, 3, 4], "slot order without Order");
    ordered(&mut world, &r, a, 1, false);
    ordered(&mut world, &r, top, -9, false);
    assert_eq!(order(&mut r, &world), [2, 3, 1, 4], "a last in its layer; the layer still first");
    ordered(&mut world, &r, b, -1, false);
    world.insert(b, r.y_sort).unwrap();
    assert_eq!(order(&mut r, &world), [2, 3, 1, 4], "before YSort's floor");
}

#[test]
fn a_group_sorts_its_parts_as_one_in_each_layer_and_groups_nest() {
    let mut world = World::new();
    let mut r = Renderer::new(&mut world).unwrap();
    world.declare(frost_core::parent_schema()).unwrap();
    // Two knights, each a body with an arm in front of it and a shield behind, made so
    // that slot order interleaves them.
    let one = part(&mut world, &r, "one", "", 10, 0);
    let two = part(&mut world, &r, "two", "", 20, 0);
    let arm1 = part(&mut world, &r, "arm1", "one", 11, 0);
    let arm2 = part(&mut world, &r, "arm2", "two", 21, 0);
    let shield1 = part(&mut world, &r, "shield1", "one", 12, 0);
    let shield2 = part(&mut world, &r, "shield2", "two", 22, 0);
    let _floor = part(&mut world, &r, "floor", "", 1, 0);
    part(&mut world, &r, "sky", "one", 13, 1);
    for arm in [arm1, arm2] {
        ordered(&mut world, &r, arm, 1, false);
    }
    for shield in [shield1, shield2] {
        ordered(&mut world, &r, shield, -1, false);
    }
    // Ungrouped, the parts sort as the world's own things: shields, bodies, floor, arms.
    assert_eq!(order(&mut r, &world), [12, 22, 10, 20, 1, 11, 21, 13]);
    ordered(&mut world, &r, one, 0, true);
    ordered(&mut world, &r, two, 0, true);
    assert_eq!(order(&mut r, &world), [12, 10, 11, 22, 20, 21, 1, 13], "whole knights; layer 1 apart");
    // The second knight in front: its group's own `at`.
    ordered(&mut world, &r, one, 1, true);
    assert_eq!(order(&mut r, &world), [22, 20, 21, 1, 12, 10, 11, 13]);
    // A group in a group: the arm gathers a sword, which sorts inside the arm's place.
    ordered(&mut world, &r, arm2, 1, true);
    let sword = part(&mut world, &r, "sword", "arm2", 23, 0);
    ordered(&mut world, &r, sword, -5, false);
    assert_eq!(order(&mut r, &world), [22, 20, 23, 21, 1, 12, 10, 11, 13]);
}
