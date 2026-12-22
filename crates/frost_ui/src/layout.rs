//! Where every node is: boxes worked out from the top of each tree down, then written.

use frost_core::{ComponentId, Entity, Value, World};

use crate::error::UiError;
use crate::scroll;
use crate::{called, number, text, whole, Ids, Measure, DIRECTIONS};

/// A node and the box it has this step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub(crate) entity: Entity,
    /// The node it is in, by its place in the list.
    pub(crate) parent: Option<usize>,
    /// The centre of its box.
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    /// It and every node it is in are shown.
    pub(crate) shown: bool,
    /// The interface says where it is: its parent stacks it or puts it in a grid, or it
    /// has an `Anchor`. Otherwise it is wherever its `Transform` says.
    pub(crate) moved: bool,
    /// Which cell of a grid it is in, counted along the rows from the top left.
    pub(crate) cell: i32,
    /// What it takes from the nodes it is in: their `Opacity` multiplied together, and
    /// their `Scale`.
    pub(crate) fade: f32,
    pub(crate) grow: (f32, f32),
    /// How far it is drawn turned about its middle, in degrees anticlockwise: its own
    /// `Node.turn` and that of every node it is in. `x` and `y` are where its middle
    /// then stands.
    pub(crate) turn: f32,
    /// The rectangle it is seen and pressed in, left, bottom, right and top: the boxes of
    /// the views it is in, each the upright box round it when it is turned, overlapped.
    /// None outside every view.
    pub(crate) clip: Option<[f32; 4]>,
    /// The radius of the clip's corners: the `Corners.r` of the view whose box it is.
    round: f32,
    /// A view's: how far what is in it is moved, kept to how far that reaches past it.
    pub(crate) scroll: Option<(f32, f32)>,
    /// How far along its box, from the middle, a text that was measured is placed by:
    /// its `Text.align` less a half. 0 for any other node.
    lean: f32,
}

/// A box that nodes are placed in: a node's, the frame, or the point a thing is seen at.
#[derive(Clone, Copy)]
pub(crate) struct Area {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) shown: bool,
}

impl Area {
    fn left(&self) -> f32 {
        self.x - self.w / 2.0
    }

    fn bottom(&self) -> f32 {
        self.y - self.h / 2.0
    }
}

impl Placed {
    fn area(&self) -> Area {
        Area { x: self.x, y: self.y, w: self.w, h: self.h, shown: self.shown }
    }

    /// A point as the box sees it: from its middle, along its own sides, so a turned
    /// node is pressed where it is drawn.
    pub(crate) fn local(&self, (x, y): (f32, f32)) -> (f32, f32) {
        turned((x - self.x, y - self.y), -self.turn)
    }

    /// How far along the box a point is, from its left edge, along its own sides: what a
    /// slider is dragged by. Where nothing is turned it is counted as it always was.
    pub(crate) fn along(&self, point: (f32, f32)) -> f32 {
        match self.turn == 0.0 {
            true => point.0 - (self.x - self.w / 2.0),
            false => self.local(point).0 + self.w / 2.0,
        }
    }

    /// Whether a point is in the box, and in what the views it is in show.
    pub(crate) fn holds(&self, point: (f32, f32)) -> bool {
        if self.clip.is_some_and(|[left, bottom, right, top]| {
            !(left..=right).contains(&point.0) || !(bottom..=top).contains(&point.1)
        }) {
            return false;
        }
        let (x, y) = self.local(point);
        x.abs() <= self.w / 2.0 && y.abs() <= self.h / 2.0
    }
}

/// A step from a point, turned by `degrees` anticlockwise. No turn is the step itself,
/// to the bit, so an interface with none is laid out as it was before nodes turned.
pub(crate) fn turned((x, y): (f32, f32), degrees: f32) -> (f32, f32) {
    if degrees == 0.0 {
        return (x, y);
    }
    // `libm`'s, in `f64`: a node's place is the world's, the same bits on every machine.
    let (x, y, by) = (f64::from(x), f64::from(y), f64::from(degrees).to_radians());
    let (sin, cos) = (frost_core::math::sin(by), frost_core::math::cos(by));
    ((x * cos - y * sin) as f32, (x * sin + y * cos) as f32)
}

/// What the layout keeps between steps so that a step asks for no memory: the order
/// nodes are placed in, and how much of each container its children have taken.
#[derive(Default)]
pub(crate) struct Scratch {
    order: Vec<(usize, i32, usize)>,
    /// The tree `order` and each node's parent were worked out for: the versions of the
    /// nodes' rows, their `parent` and `order` fields and the world's names. While they
    /// are the same, so is the tree (equal versions are equal contents), and it is kept.
    tree: Option<([u64; 4], Vec<Option<usize>>)>,
    /// Each text's size as measured, kept while its `Text`, `Font` and `Wrap` are as they
    /// were at the mark after the last layout (in that world's line).
    measured: std::collections::HashMap<Entity, Option<(f32, f32)>>,
    measured_at: Option<(u64, u64)>,
    /// Every node as the last layout had it once sized, and once placed (before what it is
    /// in faded, grew or turned it), and the frame it was laid out in: what placing a few
    /// nodes again starts from.
    sized: Vec<Placed>,
    stepped: Vec<Placed>,
    snapped: Option<((f32, f32), [f32; 4])>,
    /// Which nodes had an `Opacity`, a `Scale` and `Corners` (`looks_of`).
    looks: Vec<u8>,
    taken: Vec<(f32, usize)>,
    /// Where each node was laid out, before the nodes it is in grew or shrank it away.
    laid: Vec<(f32, f32)>,
    /// What each stack and grid holds.
    fits: Vec<Fit>,
    /// The nodes the last `place_some` placed again, by row: what `apply` writes.
    pub(crate) again: Vec<usize>,
    /// What `place_some` works with, kept so that placing a few nodes again asks for no
    /// memory once these have grown.
    partial: Partial,
    /// Where the things nodes are anchored to are seen (`Anchor.to`).
    pub(crate) seen: crate::seen::Seen,
}

/// [`place_some`]'s lists, by node: placed again, taking a look again, pending, under one
/// placed again; the roots, each node's place in the order, the order placed and those
/// placed from their own box; and which looks each node has.
#[derive(Default)]
struct Partial {
    again: Vec<bool>,
    takes: Vec<bool>,
    pending: Vec<bool>,
    under: Vec<bool>,
    roots: Vec<usize>,
    place_of: Vec<usize>,
    order: Vec<(usize, i32, usize)>,
    placing: Vec<(usize, i32, usize)>,
    looks: Vec<u8>,
}

/// What the shown children of a stack or a grid come to.
#[derive(Clone, Copy, Default)]
struct Fit {
    /// Their sizes along a stack, added up, less those that share what is left.
    along: f32,
    /// The largest of them across a stack; in a grid, the widest.
    across: f32,
    count: usize,
    /// How many share what is left along a stack.
    sharing: usize,
}

/// A stack's padding at its left, right, top and bottom: `pad`, or a side's own where
/// it says one (0 or more).
fn pads(ids: &Ids, world: &World, stack: Entity) -> [f32; 4] {
    let of = |at: usize| ids.fields.stack[at].map_or(0.0, |field| read(world, stack, field));
    let pad = of(0);
    [1, 2, 3, 4].map(|side| {
        let own = of(side);
        if own >= 0.0 {
            own
        } else {
            pad
        }
    })
}

/// Whether a node is stretched each way: by its `Anchor`, when it has one.
fn stretched(ids: &Ids, world: &World, entity: Entity) -> (bool, bool) {
    (truth(world, entity, ids.fields.anchor[4]), truth(world, entity, ids.fields.anchor[5]))
}

/// The safe part of a frame `w` by `h`: in from its left, right, top and bottom by
/// `safe`, never less than nothing across or up.
fn safe_area((w, h): (f32, f32), [left, right, top, bottom]: [f32; 4]) -> Area {
    let (inner_w, inner_h) = ((w - left - right).max(0.0), (h - top - bottom).max(0.0));
    Area { x: left + inner_w / 2.0, y: bottom + inner_h / 2.0, w: inner_w, h: inner_h, shown: true }
}

/// Whether a stack runs down or up, and not across.
fn upright(ids: &Ids, world: &World, stack: Entity) -> bool {
    // Read in place, as each child of the stack asks it: `World::get` would copy the words.
    let dir = world.column_str(ids.stack, "dir").zip(world.row(stack, ids.stack));
    dir.is_some_and(|(dirs, at)| dirs[at] == "down" || dirs[at] == "up")
}

/// Works out every node's box into `placed`, which lists nodes as the world keeps them.
pub(crate) fn place(
    ids: &Ids,
    world: &World,
    (frame, safe): ((f32, f32), [f32; 4]),
    placed: &mut Vec<Placed>,
    scratch: &mut Scratch,
    measure: Measure,
) -> Result<(), UiError> {
    placed.clear();
    let transform = world.component("Transform");
    // A node's place where nothing else places it: its `Transform`'s, by handle.
    let place = ["x", "y"].map(|name| transform.and_then(|t| world.field(t, name)));
    let version = |field| world.version(ids.node, field).unwrap_or(0);
    let key = [world.rows_version(ids.node), version("parent"), version("order"), world.names_version()];
    let kept = scratch.tree.take().filter(|(was, _)| *was == key).map(|(_, parents)| parents);
    for (at, entity) in world.entities(ids.node).enumerate() {
        let known = kept.as_ref().and_then(|parents| parents.get(at).copied());
        let parent = match known {
            Some(parent) => parent,
            None => match text(world, entity, ids.node, "parent") {
                "" => None,
                name => {
                    let found = world.named(name);
                    let at = found.and_then(|parent| world.row(parent, ids.node));
                    Some(at.ok_or_else(|| UiError::NoParent {
                        node: called(world, entity),
                        parent: name.to_owned(),
                        found: found.is_some(),
                    })?)
                }
            },
        };
        let mut node = read_node(ids, world, entity, place);
        node.parent = parent;
        placed.push(node);
    }
    // Parents before children, and children by their `order`, then as the world keeps them.
    // The same tree as before is in that order already.
    if kept.is_none() {
        scratch.order.clear();
    }
    for at in (0..placed.len()).filter(|_| kept.is_none()) {
        let (mut depth, mut up) = (0, placed[at].parent);
        while let Some(parent) = up {
            depth += 1;
            if depth > placed.len() {
                return Err(UiError::Circle { node: called(world, placed[at].entity) });
            }
            up = placed[parent].parent;
        }
        scratch.order.push((depth, whole(world, placed[at].entity, ids.node, "order"), at));
    }
    if kept.is_none() {
        scratch.order.sort_unstable();
    }
    scratch.tree = Some((key, placed.iter().map(|node| node.parent).collect()));
    sizes(ids, world, placed, scratch, measure);
    scratch.taken.clear();
    scratch.taken.resize(placed.len(), (0.0, 0));
    scratch.sized.clone_from(placed);
    let order = std::mem::take(&mut scratch.order);
    let done = put(ids, world, (frame, safe), placed, scratch, &order);
    scratch.order = order;
    done?;
    scratch.laid.clear();
    scratch.laid.extend(placed.iter().map(|node| (node.x, node.y)));
    scroll::reach(ids, world, placed);
    scratch.stepped.clone_from(placed);
    let order = std::mem::take(&mut scratch.order);
    inherit(world, placed, &scratch.laid, &order);
    scratch.order = order;
    scratch.snapped = Some((frame, safe));
    looks_of(world, placed, &mut scratch.looks);
    Ok(())
}

/// Puts each node of `order` (its index, after its depth and `order`) where its parent
/// says, in that order: a stack's or a grid's next place, or its `Anchor`'s.
fn put(
    ids: &Ids,
    world: &World,
    (frame, safe): ((f32, f32), [f32; 4]),
    placed: &mut [Placed],
    scratch: &mut Scratch,
    order: &[(usize, i32, usize)],
) -> Result<(), UiError> {
    let whole_frame = Area { x: frame.0 / 2.0, y: frame.1 / 2.0, w: frame.0, h: frame.1, shown: true };
    let safe_part = safe_area(frame, safe);
    for &(_, _, at) in order {
        let node = placed[at];
        let bleeds = truth(world, node.entity, ids.fields.anchor[6]);
        let frame_part = if bleeds { whole_frame } else { safe_part };
        let mut inside = node.parent.map_or(frame_part, |parent| placed[parent].area());
        let taken = node.parent.map(|parent| &mut scratch.taken[parent]);
        let fit = node.parent.map(|parent| scratch.fits[parent]).unwrap_or_default();
        let spot = match node.parent.map(|parent| placed[parent].entity) {
            Some(parent) if world.has(parent, ids.stack) => {
                Some(stacked(ids, world, parent, &inside, &node, (taken.expect("it has a parent"), fit))?)
            }
            Some(parent) if world.has(parent, ids.grid) => {
                let taken = taken.expect("it has a parent");
                placed[at].cell = taken.1 as i32;
                Some(celled(ids, world, parent, &inside, &node, taken))
            }
            _ if world.has(node.entity, ids.anchor) => {
                // Anchored to a thing of the world: to the point it is seen at, shown where
                // that is seen and what it is in is shown.
                if let Some(seen) = scratch.seen.area(at) {
                    inside = Area { shown: seen.shown && inside.shown, ..seen };
                }
                Some(anchored(&ids.fields, world, &inside, &node))
            }
            _ => None,
        };
        let least = |field| number(world, node.entity, ids.node, field);
        let node = &mut placed[at];
        node.shown &= inside.shown;
        if let Some((x, y, w, h)) = spot {
            (node.x, node.y, node.moved) = (x, y, true);
            (node.w, node.h) = (w.max(least("min_w")), h.max(least("min_h")));
        }
    }
    Ok(())
}

/// What a node is in fades, grows and turns it: a panel's `Opacity`, `Scale` and
/// `turn` are its children's too, and a child keeps its place in a panel that grows
/// or turns about its middle. For each node of `order`, after its parent.
fn inherit(world: &World, placed: &mut [Placed], laid: &[(f32, f32)], order: &[(usize, i32, usize)]) {
    let [opacity, scale, corners] = ["Opacity", "Scale", "Corners"].map(|name| world.component(name));
    for &(_, _, at) in order {
        let Some(parent) = placed[at].parent else { continue };
        let up = placed[parent];
        // A view moves what it places in it, and shows it only inside its box.
        let (was, clip) = scroll::seen(&up, laid[at], placed[at].moved);
        placed[at].clip = clip;
        // A view whose own box is the clip rounds it by its `Corners`, as it is drawn.
        let rounds = corners.filter(|corners| up.scroll.is_some() && world.has(up.entity, *corners));
        placed[at].round = match rounds {
            Some(corners) if clip != up.clip => {
                number(world, up.entity, corners, "r").max(0.0) * up.grow.0.abs().min(up.grow.1.abs())
            }
            _ => up.round,
        };
        let own = |component: Option<ComponentId>, field| {
            let has = component.filter(|component| world.has(up.entity, *component));
            has.map_or(1.0, |component| number(world, up.entity, component, field))
        };
        let grow = (up.grow.0 * own(scale, "x"), up.grow.1 * own(scale, "y"));
        let from = laid[parent];
        let node = &mut placed[at];
        node.fade = up.fade * own(opacity, "alpha").clamp(0.0, 1.0);
        node.grow = grow;
        node.turn += up.turn;
        if !node.moved {
            continue;
        }
        (node.x, node.y) = match (grow == (1.0, 1.0), up.turn == 0.0) {
            (true, true) => (was.0 + (up.x - from.0), was.1 + (up.y - from.1)),
            (_, flat) => {
                let step = ((was.0 - from.0) * grow.0, (was.1 - from.1) * grow.1);
                let step = if flat { step } else { turned(step, up.turn) };
                (up.x + step.0, up.y + step.1)
            }
        };
    }
}

/// What was written since the boxes were worked out that a few nodes' boxes depend on,
/// by the nodes' rows: nodes written (their `Node` or `Anchor`), nodes whose `Transform`
/// was written, and nodes whose `Opacity`, `Scale` or `Corners` was (what they hold
/// takes those).
pub(crate) struct Dirty {
    pub(crate) written: Vec<usize>,
    pub(crate) transformed: Vec<usize>,
    pub(crate) faded: Vec<usize>,
    /// Some thing lost its `Transform`, `Opacity`, `Scale` or `Corners`: which nodes
    /// did is found against what the last layout kept of them.
    pub(crate) lost: bool,
}

/// Works the boxes out again for only the nodes `dirty` reaches, by the same code as a
/// whole layout and from what it kept of the last one (each node as sized, and as
/// placed before what it is in faded, grew or turned it), so every box is what a whole
/// layout would make. What each reaches:
/// - a written node (its `Node`, `Anchor` or words), or one whose `Transform` places it
///   (nothing else places it): it is read and sized again, a stack or a grid it is in
///   counts it again and is placed again, up to a node placed by nothing of the kind, a
///   view it is in is placed again whole, and everything in what is placed again is too;
/// - a node whose `Opacity`, `Scale` or `Corners` was written, or taken off: what is in it
///   takes that again (its fade, growth, turn and clip), placed where it was.
///
/// False, changing nothing, when nothing is kept of a layout of this frame.
pub(crate) fn place_some(
    ids: &Ids,
    world: &World,
    (frame, safe): ((f32, f32), [f32; 4]),
    placed: &mut [Placed],
    scratch: &mut Scratch,
    dirty: &Dirty,
    measure: Measure,
) -> Result<bool, UiError> {
    let n = placed.len();
    if scratch.snapped != Some((frame, safe)) || scratch.sized.len() != n || scratch.stepped.len() != n {
        return Ok(false);
    }
    let view = |at: usize| world.has(placed[at].entity, ids.scroll);
    let place = ["x", "y"].map(|name| world.component("Transform").and_then(|t| world.field(t, name)));
    let mut kept = std::mem::take(&mut scratch.partial);
    let Partial { again, takes, pending, under, roots, place_of, order, placing, looks } = &mut kept;
    for marks in [&mut *again, &mut *takes, &mut *pending, &mut *under] {
        marks.clear();
        marks.resize(n, false);
    }
    looks_of(world, placed, looks);
    forget_written(world, scratch);
    // The nodes placed again from the top, and those whose parent's look changed.
    roots.clear();
    roots.extend_from_slice(&dirty.written);
    roots.extend(dirty.transformed.iter().copied().filter(|&at| at < n && !scratch.stepped[at].moved));
    if dirty.lost {
        // Whatever lost its `Transform`: a node placed by it reads it no longer.
        for (at, node) in placed.iter().enumerate() {
            let now = read_node(ids, world, node.entity, place);
            if !scratch.stepped[at].moved && (now.x, now.y) != (scratch.sized[at].x, scratch.sized[at].y) {
                roots.push(at);
            }
        }
        // And what lost an `Opacity`, a `Scale` or `Corners`: what it holds takes that.
        if scratch.looks.len() != n {
            return Ok(false);
        }
        for (at, (now, was)) in looks.iter().zip(&scratch.looks).enumerate() {
            if now != was {
                takes[at] = true;
            }
        }
    }
    // Each written node read again as a layout reads it, then sized again from the
    // deepest up: one sized by its words or by what it holds as `sizes` sizes it, and a
    // stack or a grid that holds one counts what it holds again and is sized and placed
    // again itself, up to a node placed by nothing of the kind.
    place_of.clear();
    place_of.resize(n, 0);
    for (i, &(_, _, at)) in scratch.order.iter().enumerate() {
        place_of[at] = i;
    }
    for &at in roots.iter() {
        if at >= n {
            return Ok(false);
        }
        pending[at] = true;
    }
    let mut sized = std::mem::take(&mut scratch.sized);
    for i in (0..n).rev() {
        let at = scratch.order[i].2;
        if !pending[at] {
            continue;
        }
        again[at] = true;
        let mut fresh = read_node(ids, world, sized[at].entity, place);
        fresh.parent = sized[at].parent;
        sized[at] = fresh;
        size_one(ids, world, &mut sized, scratch, &mut *measure, at);
        if let Some(parent) = sized[at].parent {
            let holder = sized[parent].entity;
            // A view keeps how far what it places reaches: it is placed again, whole.
            if view(parent) && !(world.has(holder, ids.stack) || world.has(holder, ids.grid)) {
                pending[parent] = true;
            }
            if world.has(holder, ids.stack) || world.has(holder, ids.grid) {
                // What it holds counted again, in the order `sizes` counts it.
                scratch.fits[parent] = Fit::default();
                for j in (0..n).rev() {
                    let child = scratch.order[j].2;
                    if sized[child].parent == Some(parent) {
                        count_one(ids, world, &sized, scratch, child);
                    }
                }
                debug_assert!(place_of[parent] < i);
                pending[parent] = true;
            }
        }
    }
    scratch.sized = sized;
    for &at in &dirty.faded {
        if at < n {
            takes[at] = true;
        }
    }
    std::mem::swap(&mut scratch.looks, looks);
    // Everything under them, in the order a layout places it; none a view.
    order.clear();
    for &(depth, written, at) in &scratch.order {
        let parent = placed[at].parent;
        again[at] |= parent.is_some_and(|p| again[p]);
        under[at] = again[at] || parent.is_some_and(|p| under[p] || takes[p]);
        if under[at] {
            order.push((depth, written, at));
        }
    }
    frost_profile::work("ui.relaid", order.len() as u64);
    scratch.again.clear();
    scratch.again.extend(order.iter().map(|&(_, _, at)| at));
    placing.clear();
    placing.extend(order.iter().copied().filter(|&(_, _, at)| again[at]));
    let mut stepped = std::mem::take(&mut scratch.stepped);
    for &(_, _, at) in placing.iter() {
        stepped[at] = scratch.sized[at];
        scratch.taken[at] = (0.0, 0);
    }
    let done = put(ids, world, (frame, safe), &mut stepped, scratch, placing);
    for &(_, _, at) in placing.iter() {
        scratch.laid[at] = (stepped[at].x, stepped[at].y);
    }
    // A view placed again keeps how far what it places reaches, as `place` works it out.
    for &(_, _, at) in placing.iter() {
        if view(at) {
            stepped[at].scroll = None;
            scroll::reach_view(ids, world, &mut stepped, at);
        }
    }
    for &(_, _, at) in order.iter() {
        placed[at] = stepped[at];
    }
    scratch.stepped = stepped;
    done?;
    inherit(world, placed, &scratch.laid, order);
    scratch.partial = kept;
    Ok(true)
}

/// The fields of the interface's own components the layout reads of every node, found
/// once by name when they are declared: the layout then looks up no name for a node.
#[derive(Clone, Copy, Default)]
pub(crate) struct Fields {
    /// `Anchor`'s x, y, dx, dy, stretch_x, stretch_y and bleed.
    anchor: [Option<frost_core::Handle>; 7],
    /// `Stack`'s pad, pad_left, pad_right, pad_top, pad_bottom and stretch.
    stack: [Option<frost_core::Handle>; 6],
    /// `Node`'s w, min_w, h, min_h, shown and turn.
    node: [Option<frost_core::Handle>; 6],
}

impl Fields {
    pub(crate) fn of(world: &World, ids: &Ids) -> Self {
        Self {
            anchor: ["x", "y", "dx", "dy", "stretch_x", "stretch_y", "bleed"]
                .map(|f| world.field(ids.anchor, f)),
            stack: ["pad", "pad_left", "pad_right", "pad_top", "pad_bottom", "stretch"]
                .map(|f| world.field(ids.stack, f)),
            node: ["w", "min_w", "h", "min_h", "shown", "turn"].map(|f| world.field(ids.node, f)),
        }
    }
}

/// Lets go of the measured sizes of texts written since they were measured: all of them
/// in another world's line, or once some thing lost a text, a style or a breaking.
fn forget_written(world: &World, scratch: &mut Scratch) {
    // The sizes kept are of texts no one wrote since: those that were written are measured
    // again, and all of them in another world's line or after one lost its text.
    let words_of = ["Text", "Font", "Wrap"].map(|name| world.component(name));
    match scratch.measured_at.filter(|(line, _)| *line == world.lineage()) {
        Some((_, mark)) if words_of.iter().flatten().all(|c| !world.lost_since(*c, mark)) => {
            for component in words_of.into_iter().flatten() {
                for entity in world.written_since(component, mark) {
                    scratch.measured.remove(&entity);
                }
            }
        }
        _ => scratch.measured.clear(),
    }
    scratch.measured_at = Some((world.lineage(), world.mark()));
}

/// Which of `Opacity`, `Scale` and `Corners` each node has, a bit each: what a node
/// that lost one is found by.
fn looks_of(world: &World, placed: &[Placed], looks: &mut Vec<u8>) {
    let parts = ["Opacity", "Scale", "Corners"].map(|name| world.component(name));
    looks.clear();
    looks.extend(placed.iter().map(|node| {
        parts.iter().enumerate().fold(0u8, |bits, (at, part)| {
            bits | (u8::from(part.is_some_and(|part| world.has(node.entity, part))) << at)
        })
    }));
}

/// A node as a layout first reads it: where its `Transform` puts it, its own size, shown
/// and turn, and nothing yet of what it is in. Its parent is the caller's.
fn read_node(ids: &Ids, world: &World, entity: Entity, place: [Option<frost_core::Handle>; 2]) -> Placed {
    let at = |field: Option<frost_core::Handle>| field.map_or(0.0, |field| read(world, entity, field));
    let own = |at: usize| ids.fields.node[at].map_or(0.0, |field| read(world, entity, field));
    Placed {
        entity,
        parent: None,
        x: at(place[0]),
        y: at(place[1]),
        w: own(0).max(own(1)),
        h: own(2).max(own(3)),
        shown: ids.fields.node[4].and_then(|field| world.value(entity, field)) == Some(Value::Bool(true)),
        moved: false,
        cell: 0,
        fade: 1.0,
        grow: (1.0, 1.0),
        turn: own(5),
        clip: None,
        round: 0.0,
        scroll: None,
        lean: 0.0,
    }
}

/// A truth field by its handle: false when the entity has not the component.
fn truth(world: &World, entity: Entity, field: Option<frost_core::Handle>) -> bool {
    field.and_then(|field| world.value(entity, field)) == Some(Value::Bool(true))
}

/// A number field by its handle, as [`number`] reads it by name: 0 when the entity
/// has not the component or the field holds no 32-bit number.
fn read(world: &World, entity: Entity, field: frost_core::Handle) -> f32 {
    match world.value(entity, field) {
        Some(Value::F32(number)) => number,
        _ => 0.0,
    }
}

/// The size of every node whose `w` or `h` is left at 0 and that has something to
/// take one from: a `Text` is as big as its words are drawn, a stack is as big as what
/// is in it, a grid as its rows. From the innermost out, so a stack of stacks fits.
fn sizes(ids: &Ids, world: &World, placed: &mut [Placed], scratch: &mut Scratch, measure: Measure) {
    forget_written(world, scratch);
    scratch.fits.clear();
    scratch.fits.resize(placed.len(), Fit::default());
    let order = std::mem::take(&mut scratch.order);
    for &(_, _, at) in order.iter().rev() {
        size_one(ids, world, placed, scratch, &mut *measure, at);
        count_one(ids, world, placed, scratch, at);
    }
    scratch.order = order;
}

/// A node's size as it is read, or as what it holds or its words make it when its `w` or
/// `h` is 0: what `sizes` gives each node, after the nodes in it.
fn size_one(
    ids: &Ids,
    world: &World,
    placed: &mut [Placed],
    scratch: &mut Scratch,
    measure: Measure,
    at: usize,
) {
    let words = world.component("Text");
    let sized = [ids.fields.node[0], ids.fields.node[2]];
    let (entity, fit) = (placed[at].entity, scratch.fits[at]);
    let own = |field| number(world, entity, ids.node, field);
    let size = |field: Option<frost_core::Handle>| field.map_or(0.0, |field| read(world, entity, field));
    let open = (size(sized[0]) == 0.0, size(sized[1]) == 0.0);
    let between = |count: usize, gap: f32| count.saturating_sub(1) as f32 * gap;
    let natural = match () {
        () if !(open.0 || open.1) => None,
        () if words.is_some_and(|words| world.has(entity, words)) => {
            let size = match scratch.measured.get(&entity) {
                Some(size) => *size,
                None => {
                    let size = measure(world, entity);
                    scratch.measured.insert(entity, size);
                    size
                }
            };
            if size.is_some() && open.0 {
                placed[at].lean = words.map_or(0.0, |words| number(world, entity, words, "align") - 0.5);
            }
            size
        }
        () if world.has(entity, ids.stack) => {
            let of = |field| number(world, entity, ids.stack, field);
            let [left, right, top, bottom] = pads(ids, world, entity);
            let (sides, ends) = if upright(ids, world, entity) {
                (left + right, top + bottom)
            } else {
                (top + bottom, left + right)
            };
            let along = fit.along + between(fit.count, of("gap")) + ends;
            let across = fit.across + sides;
            Some(if upright(ids, world, entity) { (across, along) } else { (along, across) })
        }
        () if world.has(entity, ids.grid) => {
            let of = |field| number(world, entity, ids.grid, field);
            let columns = whole(world, entity, ids.grid, "columns").max(1) as usize;
            let rows = fit.count.div_ceil(columns);
            Some((
                columns as f32 * fit.across + between(columns, of("gap")) + 2.0 * of("pad"),
                rows as f32 * of("row") + between(rows, of("gap")) + 2.0 * of("pad"),
            ))
        }
        () => None,
    };
    let node = &mut placed[at];
    if let Some((w, h)) = natural {
        if open.0 {
            node.w = w.max(own("min_w"));
        }
        if open.1 {
            node.h = h.max(own("min_h"));
        }
    }
}

/// What a node adds to what it is in holds (its stack's or grid's `Fit`), if it is shown.
fn count_one(ids: &Ids, world: &World, placed: &[Placed], scratch: &mut Scratch, at: usize) {
    let entity = placed[at].entity;
    // What it is in counts it, if it is shown.
    let (node, Some(parent)) = (placed[at], placed[at].parent) else { return };
    if !node.shown {
        return;
    }
    let (holder, stretch) = (placed[parent].entity, stretched(ids, world, entity));
    let fit = &mut scratch.fits[parent];
    if world.has(holder, ids.stack) {
        let upright = upright(ids, world, holder);
        let (along, across) = if upright { (node.h, node.w) } else { (node.w, node.h) };
        let (shares, fills) = if upright { (stretch.1, stretch.0) } else { stretch };
        match shares {
            true => fit.sharing += 1,
            false => fit.along += along,
        }
        if !fills {
            fit.across = fit.across.max(across);
        }
        fit.count += 1;
    } else if world.has(holder, ids.grid) {
        if !stretch.0 {
            fit.across = fit.across.max(node.w);
        }
        fit.count += 1;
    }
}

/// A child of a stack: after those before it, along the stack's direction. Stretched
/// across the stack it fills it, and stretched along it, it has an equal share of what
/// the others leave. The answer is its middle and its size.
fn stacked(
    ids: &Ids,
    world: &World,
    parent: Entity,
    inside: &Area,
    node: &Placed,
    (taken, fit): (&mut (f32, usize), Fit),
) -> Result<(f32, f32, f32, f32), UiError> {
    let dir = text(world, parent, ids.stack, "dir");
    let of = |field| number(world, parent, ids.stack, field);
    let (gap, align) = (of("gap"), of("align"));
    let [pad_left, pad_right, pad_top, pad_bottom] = pads(ids, world, parent);
    // A child that is not shown takes no room: the rest close up.
    if !node.shown {
        return Ok((inside.x, inside.y, node.w, node.h));
    }
    let upright = dir == "down" || dir == "up";
    let room = (inside.w - pad_left - pad_right, inside.h - pad_top - pad_bottom);
    let spare = if upright { room.1 } else { room.0 } - fit.along - gap * fit.count.saturating_sub(1) as f32;
    let share = (spare / fit.sharing.max(1) as f32).max(0.0);
    let mut stretch = stretched(ids, world, node.entity);
    // A stack that stretches its children (CSS's `align-items: stretch`) stretches each
    // across it that does not say its own size that way.
    if truth(world, parent, ids.fields.stack[5]) {
        let own = |field| number(world, node.entity, ids.node, field) == 0.0;
        if upright {
            stretch.0 |= own("w");
        } else {
            stretch.1 |= own("h");
        }
    }
    let w = if stretch.0 {
        if upright {
            room.0
        } else {
            share
        }
    } else {
        node.w
    };
    let h = if stretch.1 {
        if upright {
            share
        } else {
            room.1
        }
    } else {
        node.h
    };
    let along = taken.0;
    let across = |pad: f32, room: f32, size: f32| pad + (room - size) * align + size / 2.0;
    let (left, bottom) = (inside.left(), inside.bottom());
    let spot = match dir {
        "down" => (left + across(pad_left, room.0, w), bottom + inside.h - pad_top - along - h / 2.0),
        "up" => (left + across(pad_left, room.0, w), bottom + pad_bottom + along + h / 2.0),
        "right" => (left + pad_left + along + w / 2.0, bottom + across(pad_bottom, room.1, h)),
        "left" => (left + inside.w - pad_right - along - w / 2.0, bottom + across(pad_bottom, room.1, h)),
        _ => return Err(UiError::NoDirection { node: called(world, parent), dir: dir.to_owned() }),
    };
    debug_assert!(DIRECTIONS.contains(&dir));
    taken.0 += gap + if upright { h } else { w };
    Ok((spot.0, spot.1, w, h))
}

/// A child of a grid: in the middle of the next cell, rows from the top, left to right;
/// stretched, as wide or as high as the cell.
fn celled(
    ids: &Ids,
    world: &World,
    parent: Entity,
    inside: &Area,
    node: &Placed,
    taken: &mut (f32, usize),
) -> (f32, f32, f32, f32) {
    if !node.shown {
        return (inside.x, inside.y, node.w, node.h);
    }
    let of = |field| number(world, parent, ids.grid, field);
    let (gap, pad, row) = (of("gap"), of("pad"), of("row"));
    let columns = whole(world, parent, ids.grid, "columns").max(1) as usize;
    let cell = (inside.w - 2.0 * pad - gap * (columns - 1) as f32) / columns as f32;
    let (across, down) = ((taken.1 % columns) as f32, (taken.1 / columns) as f32);
    taken.1 += 1;
    let stretch = stretched(ids, world, node.entity);
    (
        inside.left() + pad + across * (cell + gap) + cell / 2.0,
        inside.bottom() + inside.h - pad - down * (row + gap) - row / 2.0,
        if stretch.0 { cell } else { node.w },
        if stretch.1 { row } else { node.h },
    )
}

/// A node with an `Anchor`: a point of it on the same point of what it is in, or, where
/// it is stretched, edge to edge of what it is in with `dx` or `dy` kept clear at each
/// end. The answer is its middle and its size.
fn anchored(fields: &Fields, world: &World, inside: &Area, node: &Placed) -> (f32, f32, f32, f32) {
    let of = |at: usize| fields.anchor[at].map_or(0.0, |field| read(world, node.entity, field));
    let stretched = |at: usize| truth(world, node.entity, fields.anchor[at]);
    let (x, w) = match stretched(4) {
        true => (inside.x, (inside.w - 2.0 * of(2)).max(0.0)),
        false => (inside.left() + inside.w * of(0) + of(2) + node.w * (0.5 - of(0)), node.w),
    };
    let (y, h) = match stretched(5) {
        true => (inside.y, (inside.h - 2.0 * of(3)).max(0.0)),
        false => (inside.bottom() + inside.h * of(1) + of(3) + node.h * (0.5 - of(1)), node.h),
    };
    (x, y, w, h)
}

/// Refuses a tween of the `Transform` of a node the interface places: it would be
/// written over every step, and the person who wrote it would see nothing happen.
pub(crate) fn steady(world: &World, placed: &[Placed]) -> Result<(), UiError> {
    let Some(tween) = world.component("Tween").filter(|tween| !world.is_empty(*tween)) else {
        return Ok(());
    };
    let whole = |field| world.column_i32(tween, field).unwrap_or_default();
    let words = |field| world.column_str(tween, field).unwrap_or_default();
    let (slots, generations, components, fields) =
        (whole("slot"), whole("generation"), words("component"), words("field"));
    for (row, _) in components.iter().enumerate().filter(|(_, name)| *name == "Transform") {
        let target = world.entity_at(slots.at(row) as u32);
        let target = target.filter(|target| target.generation() == generations.at(row) as u32);
        if let Some(node) = placed.iter().find(|node| Some(node.entity) == target && node.moved) {
            return Err(UiError::Tweened { node: called(world, node.entity), field: fields[row].clone() });
        }
    }
    Ok(())
}

/// Writes what the boxes say into what the renderer reads, by name: a node's place into
/// its `Transform`, its size into its `Rect` and `Sprite`, and what it takes from the
/// nodes it is in (nothing at all of a hidden one) and how far it is turned into its
/// `Inherit`, which a node is given when it first needs one. A node's own `Opacity`
/// and `Scale` are never written.
///
/// `only`, the rows of the nodes to write, in rising order: those whose boxes changed or
/// whose written fields somebody else wrote since the last `apply` (every other node's
/// fields hold what its box says already, so writing it would change nothing). None: all.
pub(crate) fn apply(ids: &Ids, world: &mut World, placed: &[Placed], only: Option<&[usize]>) {
    let [transform, rect, sprite] = ["Transform", "Rect", "Sprite"].map(|name| world.component(name));
    let inherit = ids.inherit;
    // Every field written, by handle, found once: a write compares and writes in one look.
    let handle = |component: Option<ComponentId>, field| component.and_then(|c| world.field(c, field));
    let places = [handle(transform, "x"), handle(transform, "y")];
    let sizes = [rect, sprite].map(|c| [handle(c, "w"), handle(c, "h")]);
    let scrolls = [handle(Some(ids.scroll), "x"), handle(Some(ids.scroll), "y")];
    let fields = ["alpha", "x", "y", "turn", "clip_x", "clip_y", "clip_w", "clip_h", "clip_r"];
    let takes_fields = fields.map(|field| handle(Some(inherit), field));
    let put = |world: &mut World, entity, field: Option<frost_core::Handle>, value: f32| {
        if let Some(field) = field {
            world.put_changed(entity, field, &Value::F32(value));
        }
    };
    let all = 0..placed.len() * usize::from(only.is_none());
    let rows = only.unwrap_or_default().iter().copied().chain(all);
    frost_profile::work("ui.written", rows.clone().count() as u64);
    for node in rows.filter_map(|at| placed.get(at)) {
        let has = |world: &World, component: Option<ComponentId>| {
            component.filter(|component| world.has(node.entity, *component))
        };
        if has(world, transform).is_some() && node.moved {
            // A text that was measured is placed by the point its `align` says.
            let lean = turned((node.lean * node.w * node.grow.0, 0.0), node.turn);
            let y = if node.turn == 0.0 { node.y } else { node.y + lean.1 };
            put(world, node.entity, places[0], node.x + lean.0);
            put(world, node.entity, places[1], y);
        }
        for (sized, [w, h]) in [rect, sprite].into_iter().zip(sizes) {
            if has(world, sized).is_some() && node.w > 0.0 && node.h > 0.0 {
                put(world, node.entity, w, node.w);
                put(world, node.entity, h, node.h);
            }
        }
        if let Some((x, y)) = node.scroll {
            put(world, node.entity, scrolls[0], x);
            put(world, node.entity, scrolls[1], y);
        }
        let [x, y, w, h] = node.clip.map(|clip| scroll::kept(node, clip)).map_or(
            [0.0, 0.0, -1.0, -1.0],
            |[left, bottom, right, top]| {
                [(left + right) / 2.0, (bottom + top) / 2.0, right - left, top - bottom]
            },
        );
        let shown = if node.shown { node.fade } else { 0.0 };
        let round = if node.clip.is_some() { node.round } else { 0.0 };
        let takes = [shown, node.grow.0, node.grow.1, node.turn, x, y, w, h, round];
        if !world.has(node.entity, inherit) {
            if takes == [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0] {
                continue;
            }
            // The node is alive and the component declared: `place` found it this step.
            let _ = world.insert(node.entity, inherit);
        }
        for (field, value) in takes_fields.into_iter().zip(takes) {
            put(world, node.entity, field, value);
        }
    }
}
