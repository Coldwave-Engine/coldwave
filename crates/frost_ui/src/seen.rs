//! Nodes placed on a thing of the world (`Anchor.to`): where the thing is seen on the
//! frame, as the game's camera shows it (`frost_core::seen`), looked at again each step.
//! A thing that moves, or a camera that does, writes nothing of the interface; what moves
//! such a node is that its thing is seen somewhere else, and only those nodes are placed
//! again.
//!
//! Where a node is is the world's, one place on every machine: a node that is for one
//! player (`For`) is where that player's camera sees the thing, and one that several are
//! shown is where player 0's does.

use frost_core::{Entity, PlayerId, World};

use crate::Ids;

/// Where the things the nodes are anchored to are seen.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// The size of the world's frame in world units (the window's): what a thing is seen
    /// on, before it is made the interface's units.
    pub(crate) world: Option<(f32, f32)>,
    /// Each node anchored to a thing, by its row of `Node`, in rows' order, and the point
    /// of the frame its thing is seen at: None where it is not seen (behind a 3D camera,
    /// or gone).
    points: Vec<(usize, Option<(f32, f32)>)>,
    /// Those as last looked at, and the rows whose point is another since the last layout.
    looked: Vec<(usize, Option<(f32, f32)>)>,
    pub(crate) moved: Vec<usize>,
    /// The camera each player looks through, of those a node was placed for: found once a
    /// look.
    cameras: Vec<(PlayerId, Option<Entity>)>,
}

impl Seen {
    /// Looks at every thing a node is anchored to again, on a frame `frame` of the
    /// interface's units: the nodes whose thing is seen elsewhere since the last layout
    /// are added to `moved`. Asks for no memory once it has grown, and reads nothing of a
    /// world with no anchor to a thing.
    pub(crate) fn look(&mut self, ids: &Ids, world: &World, frame: (f32, f32)) {
        std::mem::swap(&mut self.points, &mut self.looked);
        self.points.clear();
        let Some(to) = world.column_str(ids.anchor, "to") else { return };
        let world_frame = self.world.unwrap_or(frame);
        let scale = (frame.0 / world_frame.0, frame.1 / world_frame.1);
        let eyes = world.eyes(PlayerId(0));
        self.cameras.clear();
        for (entity, name) in world.entities(ids.anchor).zip(to).filter(|(_, name)| !name.is_empty()) {
            let Some(row) = world.row(entity, ids.node) else { continue };
            let player = eyes.owner(entity).unwrap_or(eyes.player());
            let found = self.cameras.iter().find(|(whose, _)| *whose == player);
            let camera = found.map(|(_, camera)| *camera).unwrap_or_else(|| {
                let camera = world.eyes(player).camera();
                self.cameras.push((player, camera));
                camera
            });
            let thing = world.named(name);
            let point = thing.and_then(|thing| frost_core::seen(world, camera, thing, world_frame));
            let point = point.map(|[x, y, _]| (x as f32 * scale.0, y as f32 * scale.1));
            self.points.push((row, point));
        }
        self.points.sort_unstable_by_key(|(row, _)| *row);
        if self.points.len() != self.looked.len() {
            self.moved.extend(self.points.iter().map(|(row, _)| *row));
            self.moved.extend(self.looked.iter().map(|(row, _)| *row));
        } else {
            let moved = self.points.iter().zip(&self.looked).filter(|(now, was)| now != was);
            self.moved.extend(moved.flat_map(|(now, was)| [now.0, was.0]));
        }
        self.moved.sort_unstable();
        self.moved.dedup();
    }

    /// Where the thing the node in row `row` is anchored to is seen, when it is anchored
    /// to one: a box of no size there, not shown where the thing is not seen.
    pub(crate) fn area(&self, row: usize) -> Option<crate::layout::Area> {
        let at = self.points.binary_search_by_key(&row, |(row, _)| *row).ok()?;
        let point = self.points[at].1;
        let (x, y) = point.unwrap_or((0.0, 0.0));
        Some(crate::layout::Area { x, y, w: 0.0, h: 0.0, shown: point.is_some() })
    }
}
