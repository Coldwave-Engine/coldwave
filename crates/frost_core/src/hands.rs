//! Hands that hold on: `Hand = { of = "cook", joint = "hand_l", to = "tray" }`, one thing a
//! hand (or a paw, a snout, any end of a limb of two bones), says where a joint of the thing
//! named `of` is held: on a point of the thing named `to`, on one of that thing's joints, or
//! in the world. `frost_remote`'s `bones::fit` bends the two joints above it there by the
//! same two-bone reach that puts a `Foot` on the ground.
//!
//! Nothing of where a hand is put is kept. It is worked out whenever the pose is, from where
//! the thing it holds is then: placed late in a script, moved by a clip or hung from the
//! body's other hand, what is held has the hand on it in the same step, in `bone`, in what
//! hangs from the hand and in the picture. The one thing [`hands`] writes each step is how
//! far a hand has closed (`held`), which goes to `weight` in `ease` seconds, so taking hold
//! and letting go do not jump.

use crate::{ComponentId, Entity, Schema, Value, World};

/// The component's name.
pub const HAND: &str = "Hand";

/// The `Hand` component, declared in a 3D game whose texts name it.
pub fn hand_schema() -> Schema {
    let schema = Schema::new(HAND)
        .entity("of", "")
        .field("joint", Value::Str(String::new()))
        .field("mark", Value::Str(String::new()))
        .entity("to", "")
        .field("on", Value::Str(String::new()));
    // Where on it, and how the hand is turned there: all 0, as the pose holds the wrist.
    ["x", "y", "z", "qx", "qy", "qz", "qw"]
        .into_iter()
        .fold(schema, |schema, name| schema.field(name, Value::F32(0.0)))
        .field("weight", Value::F32(1.0))
        .field("ease", Value::F32(0.15))
        .field("elbow", Value::F32(0.0))
        .field("stretch", Value::F32(1.0))
        // Written by the engine: how much of `weight` it has closed to.
        .field("held", Value::F32(0.0))
}

/// The engine's `Hand` of a 3D game, as [`crate::foot`] is its `Foot`.
pub fn hand(world: &World) -> Option<ComponentId> {
    crate::feet::spatial(world, HAND)
}

/// Closes or opens every `Hand` by this step's share of its `ease`; all the way for 0
/// seconds, as a scene starts.
pub fn hands(world: &mut World, seconds: f32) {
    let Some(hand) = hand(world).filter(|hand| world.len(*hand) > 0) else { return };
    let all: Vec<Entity> = world.entities(hand).collect();
    for entity in all {
        let [weight, ease, held] =
            ["weight", "ease", "held"].map(|field| match world.get(entity, hand, field) {
                Ok(Value::F32(n)) => n,
                _ => 0.0,
            });
        let wanted = weight.clamp(0.0, 1.0);
        let most = if seconds > 0.0 && ease > 0.0 { seconds / ease } else { 1.0 };
        let now = held + (wanted - held).clamp(-most, most);
        if now != held {
            let _ = world.set(entity, hand, "held", Value::F32(now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hand_closes_and_opens_in_its_ease_and_at_once_as_a_scene_starts() {
        let mut world = World::new();
        world.declare(crate::Space::Three.transform()).unwrap();
        let hand = world.declare(hand_schema()).unwrap();
        let e = world.spawn();
        world.insert(e, hand).unwrap();
        let held = |world: &World| match world.get(e, hand, "held").unwrap() {
            Value::F32(n) => n,
            _ => panic!(),
        };
        let steps = |world: &mut World| -> Vec<f32> {
            (0..4)
                .map(|_| {
                    hands(world, 0.05);
                    held(world)
                })
                .collect()
        };
        let near = |a: Vec<f32>, b: [f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
        assert!(near(steps(&mut world), [1.0 / 3.0, 2.0 / 3.0, 1.0, 1.0]));
        world.set(e, hand, "weight", Value::F32(0.0)).unwrap();
        assert!(near(steps(&mut world), [2.0 / 3.0, 1.0 / 3.0, 0.0, 0.0]));
        world.set(e, hand, "weight", Value::F32(0.7)).unwrap();
        hands(&mut world, 0.0);
        assert_eq!(held(&world), 0.7);
        // Held still, nothing is written: what reads the world by its versions rests.
        let version = world.component_version(hand);
        hands(&mut world, 0.05);
        assert_eq!(world.component_version(hand), version);
    }

    /// A flat game's own `Hand` (of cards, say) is the game's.
    #[test]
    fn a_2d_game_s_own_hand_is_its_own() {
        let mut world = World::new();
        world.declare(crate::Space::Two.transform()).unwrap();
        let cards = world.declare(Schema::new(HAND).field("cards", Value::I32(5))).unwrap();
        let e = world.spawn();
        world.insert(e, cards).unwrap();
        assert!(hand(&world).is_none());
        hands(&mut world, 0.05);
    }
}
