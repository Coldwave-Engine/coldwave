//! The interface on a screen that shows more than the frame. Players of one world, over a
//! network, have windows of other shapes, and the world's nodes stand in one frame, the
//! same for all. So that thumbs and numbers are at a screen's own edges, each program lays
//! the nodes out a second time, in its own screen, and draws them there
//! (`frost_core::World::drawn_elsewhere`); what its player points at is taken back into the
//! frame before it becomes input. The world, a step and a checksum know nothing of it.

use frost_core::{Elsewhere, Entity, PlayerId, World};

use crate::boxes::Boxes;
use crate::drawn::Drawn;
use crate::error::UiError;
use crate::layout::{turned, Frame, Placed};
use crate::{number, text, Measure, Ui};

/// How far a screen reaches past the frame's left, right, top and bottom, in the
/// interface's units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beyond {
    /// To where its safe part ends, clear of a notch and a home bar: what an `Anchor` is
    /// placed by.
    pub safe: [f32; 4],
    /// To its own edges: what one that bleeds is.
    pub whole: [f32; 4],
}

/// Every node's box on such a screen.
#[derive(Default)]
pub(crate) struct Wide {
    beyond: Beyond,
    boxes: Boxes,
    /// The boxes in the frame these were last worked out beside.
    beside: Option<(u64, u64, u64, Frame)>,
    elsewhere: Elsewhere,
}

impl Ui {
    /// Says how far this program's screen reaches past the frame, or that it does not:
    /// what [`Ui::widen`] lays the interface out in.
    pub fn set_beyond(&mut self, beyond: Option<Beyond>) {
        match (beyond, &mut self.wide) {
            (None, wide) => *wide = None,
            (Some(beyond), Some(wide)) if wide.beyond == beyond => {}
            (Some(beyond), Some(wide)) => (wide.beyond, wide.beside) = (beyond, None),
            (Some(beyond), wide) => *wide = Some(Box::new(Wide { beyond, ..Wide::default() })),
        }
    }

    /// Lays the interface out in the screen, after a step has in the frame, when it is not
    /// so already: where the nodes are drawn, and what [`Ui::taken_back`] asks. Nothing on a
    /// screen of the frame's shape.
    pub fn widen(&mut self, world: &World, measure: Measure) -> Result<(), UiError> {
        let Some(wide) = &mut self.wide else { return Ok(()) };
        let (ids, framed) = (&self.ids, &self.boxes);
        let seen = &mut wide.boxes.scratch.seen;
        seen.world = framed.scratch.seen.world;
        seen.look(ids, world, self.frame);
        if framed.at.is_some() && framed.at == wide.beside && seen.moved.is_empty() {
            return Ok(());
        }
        let scratch = &mut wide.boxes.scratch;
        scratch.framed.clone_from(&framed.placed);
        scratch.fills.clear();
        for filled in [ids.slider, ids.bar] {
            for entity in world.entities(filled) {
                let fill = world.named(text(world, entity, filled, "fill"));
                let rows = (fill.and_then(|fill| world.row(fill, ids.node)), world.row(entity, ids.node));
                if let (Some(fill), (Some(at), Some(of))) = (fill, rows) {
                    scratch.fills.push((at, of, number(world, fill, ids.anchor, "dx")));
                }
            }
        }
        if framed.placed.len() == world.len(ids.node) {
            let [safe, whole] = [wide.beyond.safe, wide.beyond.whole].map(|sides| sides.map(|side| -side));
            wide.boxes.work_out(ids, world, Frame { size: self.frame, safe, whole }, measure)?;
            let drawn = Drawn::of(ids, world);
            let screen = world.component("Screen");
            for (was, now) in framed.placed.iter().zip(&wide.boxes.placed) {
                if was != now && screen.is_some_and(|screen| world.has(was.entity, screen)) {
                    shift(&mut wide.elsewhere, &drawn, was, now);
                }
            }
        }
        wide.elsewhere.done();
        wide.beside = framed.at;
        Ok(())
    }

    /// How the nodes are drawn on the screen, as [`Ui::widen`] last laid them out.
    pub fn elsewhere(&mut self) -> Option<&mut Elsewhere> {
        self.wide.as_mut().map(|wide| &mut wide.elsewhere)
    }

    /// Where in the frame `player` points who points at `at` on the screen, both as the
    /// pointer's two axes say it (-1 to 1 across and up the frame, `at` further beside it),
    /// and the node they are on as it is drawn: the same share of the node's box in the frame
    /// (seven tenths along a slider is seven tenths along it), and on no node there what is
    /// on none here. While a press is held, `held` is the node it began on, or none, and
    /// stays it.
    pub fn taken_back(
        &self,
        world: &World,
        player: PlayerId,
        at: (f32, f32),
        held: Option<Option<Entity>>,
    ) -> ((f32, f32), Option<Entity>) {
        let framed = &self.boxes.placed;
        let kept = (at.0.clamp(-1.0, 1.0), at.1.clamp(-1.0, 1.0));
        let Some(wide) = self.wide.as_ref().filter(|wide| wide.boxes.placed.len() == framed.len()) else {
            return (kept, None);
        };
        let units = |(x, y): (f32, f32)| ((x + 1.0) / 2.0 * self.frame.0, (y + 1.0) / 2.0 * self.frame.1);
        let on = match held {
            Some(node) => node.and_then(|node| world.row(node, self.ids.node)),
            None => self.front(world, &wide.boxes.placed, player, units(at)),
        };
        let on = on.filter(|&row| row < framed.len());
        let entity = on.map(|row| framed[row].entity);
        let inside = |(x, y): (f32, f32)| (x.clamp(0.0, self.frame.0), y.clamp(0.0, self.frame.1));
        let first = on.map(|row| inside(share(&wide.boxes.placed[row], &framed[row], units(at))));
        let mut to = first.unwrap_or(units(kept));
        // What stands there in the frame and not on the screen is stepped aside of, by as
        // little as leaves it, and what was stepped aside of before it.
        let mut left: Vec<usize> = Vec::new();
        let other = |to| self.front(world, framed, player, to).filter(|other| Some(*other) != on);
        while let Some(other) = other(to).filter(|_| held.is_none()) {
            left.push(other);
            let aside = beside(&framed[other], to).into_iter().filter(|&spot| {
                spot == inside(spot)
                    && on.is_none_or(|row| framed[row].holds(spot))
                    && !left.iter().any(|&row| framed[row].holds(spot))
            });
            let far = |spot: &(f32, f32)| (spot.0 - to.0).abs() + (spot.1 - to.1).abs();
            match aside.min_by(|a, b| far(a).total_cmp(&far(b))) {
                Some(spot) => to = spot,
                None => break,
            }
        }
        if on.is_none() && left.is_empty() {
            return (kept, None);
        }
        ((to.0 / self.frame.0 * 2.0 - 1.0, to.1 / self.frame.1 * 2.0 - 1.0), entity)
    }
}

/// The point of a node's box in the frame that `at` is of its box on the screen.
fn share(wide: &Placed, framed: &Placed, at: (f32, f32)) -> (f32, f32) {
    let (x, y) = wide.local(at);
    let along = |step: f32, from: f32, to: f32| if from > 0.0 { step / from * to } else { step };
    let step = turned((along(x, wide.w, framed.w), along(y, wide.h, framed.h)), framed.turn);
    (framed.x + step.0, framed.y + step.1)
}

/// The nearest points past a box's four sides, the upright box round it when it is turned.
fn beside(node: &Placed, (x, y): (f32, f32)) -> [(f32, f32); 4] {
    let corners = [turned((node.w, node.h), node.turn), turned((node.w, -node.h), node.turn)];
    let (w, h) = corners.iter().fold((0.0_f32, 0.0_f32), |(w, h), (x, y)| (w.max(x.abs()), h.max(y.abs())));
    let (w, h) = (w / 2.0 + 0.5, h / 2.0 + 0.5);
    [(node.x - w, y), (node.x + w, y), (x, node.y - h), (x, node.y + h)]
}

/// Draws a node as `now`, its box on the screen, has it, and not as `was`, the frame's.
fn shift(elsewhere: &mut Elsewhere, fields: &Drawn, was: &Placed, now: &Placed) {
    let mut by = |field: Option<frost_core::Handle>, was_at: f32, now_at: f32| {
        if let Some(field) = field.filter(|_| was_at != now_at) {
            elsewhere.shift(was.entity, field, now_at - was_at);
        }
    };
    if was.moved {
        for (field, (was, now)) in fields.places.into_iter().zip(was.place().into_iter().zip(now.place())) {
            by(field, was, now);
        }
    }
    if [was.w, was.h, now.w, now.h].iter().all(|side| *side > 0.0) {
        for [w, h] in fields.sizes {
            by(w, was.w, now.w);
            by(h, was.h, now.h);
        }
    }
    for (field, (was, now)) in fields.takes.into_iter().zip(was.takes().into_iter().zip(now.takes())) {
        by(field, was, now);
    }
}
