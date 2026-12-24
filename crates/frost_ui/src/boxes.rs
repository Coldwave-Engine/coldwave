//! The boxes of an interface's nodes in one frame, kept between steps: worked out again
//! only when something a layout reads was written, and then only the nodes it reaches.

use frost_core::{ComponentId, Entity, World};

use crate::error::UiError;
use crate::layout::{self, Frame, Placed, Scratch};
use crate::{Ids, Measure};

/// Every node's box in one frame.
#[derive(Default)]
pub(crate) struct Boxes {
    // Kept between steps so that a step asks for no memory once they have grown.
    pub(crate) placed: Vec<Placed>,
    pub(crate) scratch: Scratch,
    /// When the boxes in `placed` were last worked out (the world's lineage, a mark, its
    /// names' version and the frame): a pass asked again with nothing written since that a
    /// layout reads keeps them, as working them out again would come to the same.
    pub(crate) at: Option<(u64, u64, u64, Frame)>,
    /// The rows of the nodes placed again since the boxes were last written, or all of
    /// them (`whole`): what `Ui::write` writes.
    pub(crate) again: Vec<usize>,
    pub(crate) whole: bool,
}

impl Boxes {
    /// Works the boxes out into `placed`, unless they were worked out in this world with
    /// nothing a layout reads written since (`left_since`, with `Corners`, which a view's
    /// clip is rounded by): the second pass of a step that changed nothing in between.
    /// Whether they were worked out again.
    pub(crate) fn work_out(
        &mut self,
        ids: &Ids,
        world: &World,
        frame: Frame,
        measure: Measure,
    ) -> Result<bool, UiError> {
        let now = (world.lineage(), world.names_version());
        if let Some((_, mark, ..)) = self.at.filter(|at| (at.0, at.2, at.3) == (now.0, now.1, frame)) {
            if self.scratch.seen.moved.is_empty() && left_since(ids, world, mark, true) {
                return Ok(false);
            }
            // Only some nodes changed: those and what they reach are placed again.
            if let Some(dirty) = self.dirty_since(ids, world, mark) {
                self.at = None;
                let (placed, scratch) = (&mut self.placed, &mut self.scratch);
                if layout::place_some(ids, world, frame, placed, scratch, &dirty, &mut *measure)? {
                    self.again.extend_from_slice(&self.scratch.again);
                    let count = dirty.written.len() + dirty.transformed.len() + dirty.faded.len();
                    frost_profile::count("ui.moved", count as u64);
                    self.at = Some((now.0, world.mark(), now.1, frame));
                    self.scratch.seen.moved.clear();
                    return Ok(true);
                }
            }
        }
        self.at = None;
        self.whole = true;
        frost_profile::count("ui.whole", 1);
        frost_profile::work("ui.relaid", world.len(ids.node) as u64);
        layout::place(ids, world, frame, &mut self.placed, &mut self.scratch, measure)?;
        self.at = Some((now.0, world.mark(), now.1, frame));
        self.scratch.seen.moved.clear();
        Ok(true)
    }

    /// What was written since `mark` that only some nodes' boxes depend on
    /// (`layout::Dirty`), when nothing was that a whole layout reads otherwise: the tree,
    /// a stack's, a grid's or a view's fields, a text style or its breaking, how an
    /// anchor stretches or bleeds, a component taken off a node, or the words of a node
    /// sized by them. None then: the whole interface is laid out.
    fn dirty_since(&self, ids: &Ids, world: &World, mark: u64) -> Option<layout::Dirty> {
        let unchanged =
            |component: ComponentId, field: &str| world.version(component, field).is_none_or(|v| v <= mark);
        let tree = world.rows_version(ids.node) <= mark
            && unchanged(ids.node, "parent")
            && unchanged(ids.node, "order");
        let anchor = world.rows_version(ids.anchor) <= mark
            && ["stretch_x", "stretch_y", "bleed"].iter().all(|field| unchanged(ids.anchor, field));
        let font = ["Font", "Wrap"].map(|name| world.component(name));
        let others = [Some(ids.stack), Some(ids.grid), font[0], font[1]];
        if !tree || !anchor || others.into_iter().flatten().any(|c| world.component_version(c) > mark) {
            return None;
        }
        // A view scrolled (its `x` or `y`, nothing else of its `Scroll`) is a written node:
        // read and sized again, and all it holds placed again by its new offset, none of it
        // measured or sized again.
        if world.rows_version(ids.scroll) > mark || !unchanged(ids.scroll, "axis") {
            return None;
        }
        let rows = |component: Option<ComponentId>| -> Vec<usize> {
            let Some(component) = component else { return Vec::new() };
            world.written_since(component, mark).filter_map(|entity| world.row(entity, ids.node)).collect()
        };
        // Taken off some thing: which, the layout finds by what it kept (`Dirty::lost`).
        let lost = |name: &str| world.component(name).is_some_and(|c| world.lost_since(c, mark));
        if lost("Text") {
            return None;
        }
        // A node's words reach only it: its size, when its words give it one.
        let mut written = rows(Some(ids.node));
        written.extend(rows(Some(ids.anchor)));
        written.extend(rows(world.component("Text")));
        written.extend(rows(Some(ids.scroll)));
        // A node whose thing is seen elsewhere (`Anchor.to`).
        written.extend_from_slice(&self.scratch.seen.moved);
        let transformed = rows(world.component("Transform"));
        let mut faded = Vec::new();
        for name in ["Opacity", "Scale", "Corners"] {
            faded.extend(rows(world.component(name)));
        }
        let lost = ["Transform", "Opacity", "Scale", "Corners"].iter().any(|name| lost(name));
        Some(layout::Dirty { written, transformed, faded, lost })
    }
}

/// Whether nothing a layout reads or writes was written since `mark`; with `corners`, a
/// `Corners` of a node's too.
pub(crate) fn left_since(ids: &Ids, world: &World, mark: u64, corners: bool) -> bool {
    let own = [
        Some(ids.node),
        Some(ids.anchor),
        Some(ids.stack),
        Some(ids.grid),
        Some(ids.button),
        Some(ids.slider),
        Some(ids.choice),
        Some(ids.toggle),
        Some(ids.bar),
        Some(ids.inherit),
        Some(ids.scroll),
    ];
    let shared =
        ["Transform", "Rect", "Sprite", "Opacity", "Scale", if corners { "Corners" } else { "Scale" }]
            .map(|name| world.component(name));
    let words = ["Text", "Font", "Wrap"].map(|name| world.component(name));
    // The names a choice or a slider gives its label: an entity the interface writes.
    let labelled = |entity| {
        world.name_of(entity).is_some_and(|name| {
            [ids.choice, ids.slider].into_iter().any(|widget| {
                world
                    .column_str(widget, "label")
                    .is_some_and(|labels| labels.iter().any(|label| label == name))
            })
        })
    };
    let left = |component: ComponentId, counts: &dyn Fn(Entity) -> bool| {
        world.component_version(component) <= mark
            || !(world.lost_since(component, mark) || world.written_since(component, mark).any(counts))
    };
    own.into_iter().flatten().all(|component| world.component_version(component) <= mark)
        && shared
            .into_iter()
            .flatten()
            .all(|component| left(component, &|entity| world.has(entity, ids.node)))
        && words
            .into_iter()
            .flatten()
            .all(|component| left(component, &|entity| world.has(entity, ids.node) || labelled(entity)))
}
