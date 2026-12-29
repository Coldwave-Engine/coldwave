//! `Parent`: what an entity is under, in 2D and 3D alike.
//!
//! `Parent = { of = "actors" }` puts an entity under the entity named `actors`. The scene
//! file stays flat: each child names its parent. It is one notion for two things:
//!
//! - **The Things tree.** An editor shows each entity under its parent, siblings in the
//!   order of their slots (the order the scene file wrote them, then the order they were
//!   made). A group is a named entity with no `Transform`.
//! - **Places.** Under a parent that has a `Transform`, an entity's `Transform` is local to
//!   it: its place, turn and scale are composed with the parent's, then the parent's
//!   parent's, up to one without a parent or without a `Transform` ([`World::place`]).
//!   Under a group, a `Transform` is in the world as if there were no parent, so grouping
//!   never moves a thing, a picture or a checksum.
//!
//! Despawning an entity despawns what is under it ([`World::despawn`]), and an author's
//! despawn of a UI node the nodes in it too (`Node.parent`, the interface's own tree:
//! [`World::despawn_with_nodes`]). A chain longer
//! than [`DEEPEST`] or that comes back on itself is the loader's to refuse; composing
//! stops there whatever a script wrote.

use crate::quat::{self, Quat};
use crate::{ComponentId, Entity, Schema, Value, World};

/// The component's name.
pub const PARENT: &str = "Parent";

/// The interface's component, whose `parent` names the node a node is in: `frost_ui`
/// declares it, and an author's despawn takes the nodes in a node with it.
pub(crate) const NODE: &str = "Node";

/// A value written to a field of a thing but not yet in its column: what the `_with` reads
/// ([`World::place_with`], [`World::joint_with`]) read in place of the column, the last of
/// a field winning. A step's queued writes, seen before they are done.
pub type Written = (Entity, crate::Handle, Value);

/// The most parents one entity may be under, its parent's parent and so on.
pub const DEEPEST: usize = 32;

/// The `Parent` component: declared in every game.
pub fn parent_schema() -> Schema {
    Schema::new(PARENT).entity("of", "").field("joint", Value::Str(String::new())).added("joint")
}

/// Where an entity is, how it is turned and how it is scaled, in 64 bits: a 2D one's
/// `Rotation` is a turn about z and its z stays 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// x, y, z.
    pub at: [f64; 3],
    /// The turn, a quaternion.
    pub turn: Quat,
    /// The scale along each own axis.
    pub scale: [f64; 3],
}

impl Place {
    /// No place: the origin, no turn, a scale of 1.
    pub const ORIGIN: Place = Place { at: [0.0; 3], turn: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] };

    /// `local`, which is under `self`, in the frame `self` is in. Under a parent mirrored
    /// by a negative scale, the child's turn is mirrored too ([`mirrored`]): a head that
    /// leans forward on a robot facing right leans forward on one flipped to face left.
    /// Exact when the parent's scale is the same size along its three axes, whatever their
    /// signs; under an uneven one a turned child would be sheared, which no `Transform`
    /// holds, and it keeps its own shape.
    pub fn compose(&self, local: &Place) -> Place {
        let scaled = [0, 1, 2].map(|axis| local.at[axis] * self.scale[axis]);
        let moved = quat::rotate(self.turn, scaled);
        Place {
            at: [0, 1, 2].map(|axis| self.at[axis] + moved[axis]),
            turn: quat::unit(quat::mul(self.turn, mirrored(local.turn, self.scale))),
            scale: [0, 1, 2].map(|axis| self.scale[axis] * local.scale[axis]),
        }
    }

    /// The place under `self` that [`Place::compose`] takes to `world`: what a thing keeps
    /// as its own to stay where it is when it is put under `self`. A scale of 0 is kept 0.
    pub fn local(&self, world: &Place) -> Place {
        let back = quat::unit([-self.turn[0], -self.turn[1], -self.turn[2], self.turn[3]]);
        let offset = quat::rotate(back, [0, 1, 2].map(|axis| world.at[axis] - self.at[axis]));
        let divide = |a: f64, b: f64| if b == 0.0 { 0.0 } else { a / b };
        Place {
            at: [0, 1, 2].map(|axis| divide(offset[axis], self.scale[axis])),
            turn: mirrored(quat::unit(quat::mul(back, world.turn)), self.scale),
            scale: [0, 1, 2].map(|axis| divide(world.scale[axis], self.scale[axis])),
        }
    }
}

/// `turn` as it is seen through a mirror that flips the axes whose `scale` is negative: a
/// scale then a turn is the same as the mirrored turn then the scale. Each part of the
/// quaternion's axis is multiplied by the signs of the other two axes' scales, so in 2D,
/// flipped along x or y but not both, the angle is negated. Its own inverse; a turn under
/// no flip, or a flip of all three or of none, comes back as it was given.
pub fn mirrored(turn: Quat, scale: [f64; 3]) -> Quat {
    let [sx, sy, sz] = scale.map(|side| if side < 0.0 { -1.0 } else { 1.0 });
    [turn[0] * sy * sz, turn[1] * sx * sz, turn[2] * sx * sy, turn[3]]
}

impl World {
    /// `Parent`, in a world that has it.
    fn parent_component(&self) -> Option<ComponentId> {
        self.parents.component
    }

    /// The name an entity's `Parent` gives, or "" for none.
    pub fn parent_name(&self, entity: Entity) -> &str {
        let Some(parent) = self.parent_component() else { return "" };
        let row = self.row(entity, parent);
        self.column_str(parent, "of").zip(row).map_or("", |(names, row)| names[row].as_str())
    }

    /// The living entity an entity is under, if any.
    pub fn parent(&self, entity: Entity) -> Option<Entity> {
        if !self.is_alive(entity) {
            return None;
        }
        self.parents
            .slots
            .get(entity.index() as usize)
            .copied()
            .flatten()
            .filter(|&parent| self.is_alive(parent))
    }

    /// The bone `bone` of the 2D skeleton `from` is in, as a clip's key or a skin names it:
    /// the thing named `NAME/BONE`, `NAME` the name of `from` or else of the nearest thing it
    /// is under that has such a bone, or else the thing named `BONE`. So one clip or skin
    /// moves every skeleton built with the same bones (`hero/arm`, `goblin/arm`).
    pub fn bone(&self, from: Entity, bone: &str) -> Option<Entity> {
        let mut at = Some(from);
        for _ in 0..crate::DEEPEST {
            let Some(thing) = at else { break };
            let own = self.name_of(thing).and_then(|name| self.named(&format!("{name}/{bone}")));
            if own.is_some() {
                return own;
            }
            at = self.parent(thing);
        }
        self.named(bone)
    }

    /// The entities directly under `entity`, in the order of their slots.
    pub fn children(&self, entity: Entity) -> Vec<Entity> {
        let (Some(parent), Some(name)) = (self.parent_component(), self.name_of(entity)) else {
            return Vec::new();
        };
        if let Some(slots) = self.parents.under.of(name) {
            return slots.filter_map(|slot| self.entity_at(slot)).collect();
        }
        #[cfg(test)]
        self.parents.under.reading(self.len(parent));
        let mut under: Vec<Entity> =
            self.entities(parent).filter(|&child| self.parent_name(child) == name).collect();
        under.sort_unstable_by_key(|child| child.index());
        under
    }

    /// The entities `entity` is under, nearest first, stopping before a loop and at
    /// [`DEEPEST`]: the chain and whether it ended where it should (at an entity with no
    /// parent) and not at a loop or too deep.
    pub fn parents(&self, entity: Entity) -> (Vec<Entity>, bool) {
        let mut chain = Vec::new();
        let mut at = entity;
        while let Some(up) = self.parent(at) {
            if up == entity || chain.contains(&up) || chain.len() == DEEPEST {
                return (chain, false);
            }
            chain.push(up);
            at = up;
        }
        (chain, true)
    }

    /// Where an entity is in the world: its own place composed with each parent's that
    /// has a `Transform`, the nearest last. A group (a parent with no `Transform`) adds
    /// nothing. None for an entity with no `Transform`.
    pub fn place(&self, entity: Entity) -> Option<Place> {
        self.place_with(entity, &[])
    }

    /// [`World::place`] with values not yet in their columns ([`Written`]).
    pub fn place_with(&self, entity: Entity, written: &[Written]) -> Option<Place> {
        let joint = |up: Entity, joint: &str| self.joint_local_with(up, joint, written).ok();
        self.place_under(entity, None, written, joint).map(|(place, _)| place)
    }

    /// [`World::place_with`], each joint it hangs from read by `joint`, and stopped at
    /// `under` when it is under that: its place in that thing's own frame then, and true. What
    /// hangs from a joint that is not there hangs from the thing itself.
    pub fn place_under(
        &self,
        entity: Entity,
        under: Option<Entity>,
        written: &[Written],
        joint: impl Fn(Entity, &str) -> Option<Place>,
    ) -> Option<(Place, bool)> {
        let own = self.own_place_with(entity, written)?;
        let (chain, _) = self.parents(entity);
        let mut placed = own;
        let mut child = entity;
        for up in chain {
            let name = self.parent_joint(child);
            let held = if name.is_empty() { None } else { joint(up, name) };
            if let Some(held) = held {
                placed = held.compose(&placed);
            }
            if Some(up) == under {
                return Some((placed, true));
            }
            if let Some(above) = self.own_place_with(up, written) {
                placed = above.compose(&placed);
            }
            child = up;
        }
        Some((placed, false))
    }

    /// What is directly under `entity`, which [`World::despawn`] despawns after it: none in
    /// a world where nothing has a parent, at the cost of one look.
    pub(crate) fn under(&self, entity: Entity) -> Vec<Entity> {
        match self.parent_component().is_some_and(|parent| self.len(parent) > 0) {
            true => self.children(entity),
            false => Vec::new(),
        }
    }

    /// The interface's nodes in `entity`, a node itself: those whose `Node.parent` gives its
    /// name, in slot order. A node left when what it is in goes stops the next layout
    /// (`E1301`), so [`World::despawn_with_nodes`] takes them with it. Read only when
    /// a named node is despawned, which a game does a few times a second at most.
    pub(crate) fn nodes_in(&self, entity: Entity) -> Vec<Entity> {
        let Some(node) = self.component(NODE).filter(|&node| self.has(entity, node)) else {
            return Vec::new();
        };
        let (Some(name), Some(parents)) = (self.name_of(entity), self.column_str(node, "parent")) else {
            return Vec::new();
        };
        let mut inside: Vec<Entity> = self
            .entities(node)
            .filter(|&child| self.row(child, node).is_some_and(|row| parents[row] == name))
            .collect();
        inside.sort_unstable_by_key(|child| child.index());
        inside
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9)
    }

    /// Where a point of an entity's own frame is in its parent's frame, worked as the
    /// matrices of the place: scale, then turn, then move.
    fn apply(place: &Place, point: [f64; 3]) -> [f64; 3] {
        let turned = quat::rotate(place.turn, [0, 1, 2].map(|axis| point[axis] * place.scale[axis]));
        [0, 1, 2].map(|axis| place.at[axis] + turned[axis])
    }

    /// A 2D port's robot facing left: a root flipped along x, a body under it leaning
    /// forward 20 degrees on its hips, a head on the body's neck. Each point of the head
    /// is where the root's place applied to the body's, applied to the head's, takes it,
    /// and the head leans the other way in the world.
    #[test]
    fn a_child_under_a_mirrored_parent_is_mirrored_with_it() {
        let root = Place { at: [100.0, 40.0, 0.0], turn: quat::turn(0.0, 0.0, 0.0), scale: [-1.0, 1.0, 1.0] };
        let body = Place { at: [0.0, 12.0, 0.0], turn: quat::turn(0.0, 0.0, 20.0), scale: [1.0; 3] };
        let head = Place { at: [2.0, 9.0, 0.0], turn: quat::turn(0.0, 0.0, -5.0), scale: [0.8, 0.8, 1.0] };
        let world = root.compose(&body.compose(&head));
        for point in [[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [0.0, 4.0, 0.0], [-2.0, 5.0, 0.0]] {
            let by_hand = apply(&root, apply(&body, apply(&head, point)));
            assert!(near(apply(&world, point), by_hand), "{point:?}: {:?} {by_hand:?}", apply(&world, point));
        }
        // Facing right the body turns 20 degrees; facing left, -20.
        let flipped = root.compose(&body);
        let angle = 2.0 * flipped.turn[2].atan2(flipped.turn[3]).to_degrees();
        assert!((angle + 20.0).abs() < 1e-9, "{angle}");
        // In 3D, scaled the same along each axis and mirrored along y, with turns about
        // every axis, and back again.
        let root = Place { at: [1.0, 2.0, 3.0], turn: quat::turn(30.0, 10.0, 0.0), scale: [2.0, -2.0, 2.0] };
        let arm = Place { at: [0.5, 1.0, -1.0], turn: quat::turn(40.0, -25.0, 60.0), scale: [1.0, 1.0, 3.0] };
        let world = root.compose(&arm);
        for point in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, -2.0, 0.5]] {
            assert!(near(apply(&world, point), apply(&root, apply(&arm, point))), "{point:?}");
        }
        let back = root.local(&world);
        assert!(near(back.at, arm.at) && near(back.scale, arm.scale));
        assert!(back.turn.iter().zip(arm.turn).all(|(a, b)| (a - b).abs() < 1e-9), "{:?}", back.turn);
    }

    #[test]
    fn a_place_under_a_parent_composes_and_local_undoes_it() {
        let parent = Place { at: [1.0, 2.0, 3.0], turn: quat::turn(90.0, 0.0, 0.0), scale: [2.0, 2.0, 2.0] };
        let local = Place { at: [0.0, 0.0, 1.0], turn: quat::turn(0.0, 0.0, 30.0), scale: [1.0, 0.5, 1.0] };
        let world = parent.compose(&local);
        // One along the parent's z is two along the world's x (a quarter turn and a scale of 2).
        assert!(near(world.at, [3.0, 2.0, 3.0]), "{:?}", world.at);
        let back = parent.local(&world);
        assert!(near(back.at, local.at) && near(back.scale, local.scale));
        assert!(back.turn.iter().zip(local.turn).all(|(a, b)| (a - b).abs() < 1e-9));
    }
}
