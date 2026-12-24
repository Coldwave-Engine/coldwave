//! Where a thing is drawn: its own `Transform`, or for a thing under a parent that has
//! one, that composed with each parent's ([`frost_core::World::place`]). The renderer's one
//! way of reading a place: worked out after writes for the things under a placed parent
//! and read by the whole batch. A game where nothing is under a placed parent pays one
//! look and keeps its columns.

use frost_core::{ComponentId, Entity, Eyes, Place, PlayerId, Rows, World, PARENT};
use frost_gfx::split;

/// One of `Transform.x` and `Transform.y` by row, as the batch reads it: the world's own
/// column, or a frame's composed one where a thing is under a placed parent.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Coords<'a> {
    Own(Rows<'a, f32>),
    Composed(&'a [f32]),
}

impl Coords<'_> {
    /// The value at a row. Panics past the last row, as a slice does.
    #[inline]
    pub(crate) fn at(self, row: usize) -> f32 {
        match self {
            Self::Own(rows) => rows.at(row),
            Self::Composed(rows) => rows[row],
        }
    }
}

/// The composed places of one frame.
#[derive(Debug)]
pub(crate) struct Placed {
    /// `Transform.x` of every row, the composed one for a thing under a placed parent.
    pub(crate) xs: Vec<f32>,
    /// `Transform.y` the same.
    pub(crate) ys: Vec<f32>,
    /// By slot: the whole composed place, for those things.
    places: Vec<Option<Place>>,
}

impl Placed {
    /// The places of the things under a parent with a `Transform`, or None when no thing is.
    pub(crate) fn of(world: &World, transform: ComponentId) -> Option<Self> {
        let parent = world.component(PARENT).filter(|parent| world.len(*parent) > 0)?;
        let mut under = Vec::new();
        for entity in world.entities(parent) {
            let Some(row) = world.row(entity, transform) else { continue };
            let (chain, _) = world.parents(entity);
            if chain.iter().any(|up| world.row(*up, transform).is_some()) {
                under.extend(world.place(entity).map(|place| (entity, row, place)));
            }
        }
        if under.is_empty() {
            return None;
        }
        let column = |field| world.column_f32(transform, field).map(Rows::to_vec).unwrap_or_default();
        let mut placed = Self { xs: column("x"), ys: column("y"), places: Vec::new() };
        for (entity, row, place) in under {
            placed.xs[row] = place.at[0] as f32;
            placed.ys[row] = place.at[1] as f32;
            let slot = entity.index() as usize;
            if placed.places.len() <= slot {
                placed.places.resize(slot + 1, None);
            }
            placed.places[slot] = Some(place);
        }
        Some(placed)
    }

    /// The composed place of a thing under a placed parent; None for any other thing,
    /// whose own fields are its place.
    pub(crate) fn place(&self, entity: Entity) -> Option<Place> {
        self.places.get(entity.index() as usize).copied().flatten()
    }

    /// The composed turn about z in degrees and the scale across and up of a thing under
    /// a placed parent: what a 2D picture of it is drawn with.
    pub(crate) fn turn(&self, entity: Entity) -> Option<(f32, f32, f32)> {
        let place = self.place(entity)?;
        let angle = 2.0 * frost_core::quat::angle(place.turn[2], place.turn[3]).to_degrees();
        Some((angle as f32, place.scale[0] as f32, place.scale[1] as f32))
    }
}

/// Persistent composed places, invalidated by the ECS and parent dependencies.
#[derive(Debug, Default)]
pub(crate) struct Cache {
    changes: crate::changes::Changes,
    rows: u64,
    placed: Option<Placed>,
    own: Vec<Option<Place>>,
    /// What the parts work out of the moved things, in their order, reused.
    worked: Vec<Option<Place>>,
}

/// Fewer moved things than this a part are not worth a thread to place.
const LEAST: usize = 4_096;

impl Cache {
    pub(crate) fn as_ref(&self) -> Option<&Placed> {
        self.placed.as_ref()
    }

    pub(crate) fn keep(&mut self, world: &World, transform: ComponentId) -> &Option<Placed> {
        let _span = frost_profile::span("render.parents");
        self.changes.read(world, &["Transform", "Rotation", "Scale"]);
        let rows = world.rows_version(transform);
        if !self.changes.any() && self.rows == rows {
            return &self.placed;
        }
        if self.changes.all || self.rows != rows {
            self.placed = Placed::of(world, transform);
            self.own.clear();
            if self.placed.is_some() {
                self.own.resize(world.uses().len(), None);
                for entity in world.entities(transform) {
                    self.own[entity.index() as usize] = world.own_place(entity);
                }
            }
            self.rows = rows;
        } else if let Some(placed) = &mut self.placed {
            self.own.resize(world.uses().len(), None);
            let dirty = &self.changes.dirty;
            let size = split::size(dirty.len(), split::parts(dirty.len(), LEAST));
            // Every moved thing's own place, then each composed with its parents': worked out
            // in parts and written in their order.
            self.worked.resize(dirty.len(), None);
            split::each(dirty.chunks(size).zip(self.worked.chunks_mut(size)), |(dirty, worked)| {
                for (&slot, worked) in dirty.iter().zip(worked) {
                    *worked = world.entity_at(slot).and_then(|entity| world.own_place(entity));
                }
            });
            for (&slot, place) in dirty.iter().zip(&self.worked) {
                if world.entity_at(slot).is_some() {
                    self.own[slot as usize] = *place;
                }
            }
            let (own, places) = (&self.own, &placed.places);
            split::each(dirty.chunks(size).zip(self.worked.chunks_mut(size)), |(dirty, worked)| {
                for (&slot, worked) in dirty.iter().zip(worked) {
                    let under = places.get(slot as usize).is_some_and(Option::is_some);
                    let entity = world.entity_at(slot).filter(|_| under);
                    *worked = entity.and_then(|entity| composed(world, entity, own));
                }
            });
            let xs = world.column_f32(transform, "x").unwrap_or_default();
            let ys = world.column_f32(transform, "y").unwrap_or_default();
            for (&slot, worked) in dirty.iter().zip(&self.worked) {
                let Some(entity) = world.entity_at(slot) else { continue };
                let Some(row) = world.row(entity, transform) else { continue };
                let slot = slot as usize;
                let place = placed.places.get_mut(slot).filter(|place| place.is_some());
                let world_place = place.and_then(|place| {
                    *place = *worked;
                    *place
                });
                placed.xs[row] = world_place.map_or(xs.at(row), |place| place.at[0] as f32);
                placed.ys[row] = world_place.map_or(ys.at(row), |place| place.at[1] as f32);
            }
        }
        &self.placed
    }
}

/// Where a thing of a 3D game is drawn, `places` being the composed ones: nowhere when
/// `eyes` are not shown it (`For`), so nothing is drawn, lit or looked through there.
pub(crate) fn shown(places: Option<&Placed>, eyes: &Eyes, entity: Entity) -> Option<Place> {
    let placed = || places.and_then(|p| p.place(entity)).or_else(|| eyes.world().own_place(entity));
    eyes.see(entity).then(placed).flatten()
}

/// Compose nearest parent first, exactly as World::place does. Associating the
/// products through cached world transforms instead would change rounded bits.
fn composed(world: &World, entity: Entity, own: &[Option<Place>]) -> Option<Place> {
    let mut placed = own[entity.index() as usize]?;
    let mut chain = [entity; frost_core::DEEPEST];
    let mut len = 0;
    let mut child = entity;
    while let Some(up) = world.parent(child) {
        if up == entity || chain[..len].contains(&up) || len == chain.len() {
            break;
        }
        if !world.parent_joint(child).is_empty() {
            return world.place(entity);
        }
        chain[len] = up;
        len += 1;
        if let Some(above) = own.get(up.index() as usize).copied().flatten() {
            placed = above.compose(&placed);
        }
        child = up;
    }
    Some(placed)
}

impl crate::Renderer {
    /// Shows the world as `player` sees it, in every picture and every question from now on:
    /// through their camera, without the things that are `For` others. Player 0 until set.
    pub fn show(&mut self, player: PlayerId) {
        self.player = player;
    }

    /// The middle of the frame `view`, and the player's camera: the point of the world
    /// that is drawn there, and the zoom.
    pub(crate) fn eye(&self, world: &World, view: frost_gfx::Camera) -> ((f32, f32), (f32, f32), f32) {
        const DECLARED: &str = "Renderer::new declared this field with this type";
        let number = |component, field| world.column_f32(component, field).expect(DECLARED);
        let (xs, ys) = (number(self.transform, "x"), number(self.transform, "y"));
        let middle = ((view.left + view.right) / 2.0, (view.bottom + view.top) / 2.0);
        let zooms = number(self.camera, "zoom");
        let camera = world.eyes(self.player).camera();
        let row = |entity, component| world.row(entity, component);
        let seen = |entity| Some((entity, row(entity, self.transform)?, zooms.at(row(entity, self.camera)?)));
        match camera.and_then(seen) {
            // A camera under a placed parent looks from where the parents put it.
            Some((entity, at, zoom)) => {
                let eye = match world.parent(entity) {
                    Some(_) => world
                        .place(entity)
                        .map_or((xs.at(at), ys.at(at)), |p| (p.at[0] as f32, p.at[1] as f32)),
                    None => (xs.at(at), ys.at(at)),
                };
                // A `Shake` moves the picture, not the camera.
                let shaken = world.component(frost_core::SHAKE).filter(|shake| world.has(entity, *shake));
                let eye = shaken.map_or(eye, |shake| {
                    let off = |field| match world.get(entity, shake, field) {
                        Ok(frost_core::Value::F32(n)) => n,
                        _ => 0.0,
                    };
                    (eye.0 + off("x"), eye.1 + off("y"))
                });
                (middle, eye, if zoom > 0.0 { zoom } else { 1.0 })
            }
            None => (middle, middle, 1.0),
        }
    }
}

#[cfg(test)]
#[path = "show_tests.rs"]
mod show_tests;
