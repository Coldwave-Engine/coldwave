//! Views: a node with a `Scroll` moves the nodes it places, and shows them only inside
//! its box.

use frost_core::{Value, World};

use crate::layout::{turned, Placed};
use crate::{number, text, write, Ids};

/// The ways a view moves: up and down, across, or both.
pub(crate) const AXES: [&str; 3] = ["y", "x", "both"];

/// Each view's `x` and `y`, kept to how far the nodes it places reach past its box (less
/// its `Stack` or `Grid` pad) each way, and 0 along a way it does not move: before the
/// nodes are moved, so it is how far what is in it reaches as it was laid out.
pub(crate) fn reach(ids: &Ids, world: &World, placed: &mut [Placed]) {
    if world.is_empty(ids.scroll) {
        return;
    }
    for view in 0..placed.len() {
        if world.has(placed[view].entity, ids.scroll) {
            reach_view(ids, world, placed, view);
        }
    }
}

/// [`reach`] for one view: its `x` and `y` from where the nodes it places were laid out.
pub(crate) fn reach_view(ids: &Ids, world: &World, placed: &mut [Placed], view: usize) {
    let entity = placed[view].entity;
    let pad = [ids.stack, ids.grid].into_iter().find(|&c| world.has(entity, c));
    let pad = pad.map_or(0.0, |container| number(world, entity, container, "pad"));
    let it = placed[view];
    let (left, right) = (it.x - it.w / 2.0 + pad, it.x + it.w / 2.0 - pad);
    let (bottom, top) = (it.y - it.h / 2.0 + pad, it.y + it.h / 2.0 - pad);
    // How far what it places reaches past its left, bottom, right and top.
    let mut over = [0.0_f32; 4];
    for node in placed.iter().filter(|node| node.parent == Some(view) && node.moved && node.shown) {
        over[0] = over[0].max(left - (node.x - node.w / 2.0));
        over[1] = over[1].max(bottom - (node.y - node.h / 2.0));
        over[2] = over[2].max(node.x + node.w / 2.0 - right);
        over[3] = over[3].max(node.y + node.h / 2.0 - top);
    }
    let axis = text(world, entity, ids.scroll, "axis");
    let kept = |field, way: bool, (least, most): (f32, f32)| match way {
        true => number(world, entity, ids.scroll, field).clamp(least, most),
        false => 0.0,
    };
    let x = kept("x", axis != "y", (-over[0], over[2]));
    let y = kept("y", axis != "x", (-over[3], over[1]));
    placed[view].scroll = Some((x, y));
}

/// Where a node in `up` was laid out, moved by `up` when it is a view and places the
/// node (`moved`), and the rectangle the node is seen in: what `up` is seen in, and a
/// view's own box (upright round it when it is turned) overlapped with that.
pub(crate) fn seen(up: &Placed, was: (f32, f32), moved: bool) -> ((f32, f32), Option<[f32; 4]>) {
    let Some((x, y)) = up.scroll else { return (was, up.clip) };
    let was = if moved { (was.0 - x, was.1 + y) } else { was };
    let (w, h) = (up.w * up.grow.0.abs() / 2.0, up.h * up.grow.1.abs() / 2.0);
    let corners = [turned((w, h), up.turn), turned((w, -h), up.turn)];
    let (w, h) = corners.iter().fold((0.0_f32, 0.0_f32), |(w, h), (x, y)| (w.max(x.abs()), h.max(y.abs())));
    let own = [up.x - w, up.y - h, up.x + w, up.y + h];
    let [left, bottom, right, top] = match up.clip {
        None => own,
        Some(outer) => {
            [own[0].max(outer[0]), own[1].max(outer[1]), own[2].min(outer[2]), own[3].min(outer[3])]
        }
    };
    // Views that do not meet leave nothing: a rectangle of no size.
    (was, Some([left, bottom, right.max(left), top.max(bottom)]))
}

/// The clip a node's drawing is given: its own, or one of no size when its box (the
/// upright box round it, when it is turned) is wholly outside it, so that nothing of it
/// is drawn and its words are not laid out.
pub(crate) fn kept(node: &Placed, [left, bottom, right, top]: [f32; 4]) -> [f32; 4] {
    let (w, h) = match node.turn == 0.0 {
        true => (node.w * node.grow.0.abs() / 2.0, node.h * node.grow.1.abs() / 2.0),
        false => {
            let (w, h) = (node.w * node.grow.0, node.h * node.grow.1);
            let reach = (w * w + h * h).sqrt() / 2.0;
            (reach, reach)
        }
    };
    let meets = node.x + w > left && node.x - w < right && node.y + h > bottom && node.y - h < top;
    match meets {
        true => [left, bottom, right, top],
        false => [node.x, node.y, node.x, node.y],
    }
}

/// Moves each view the node at `at` is in, from the innermost out, by as little as shows
/// the node's box whole (its top, when it is taller than the view): what the focus does
/// when a direction or a script brings it to a node out of sight. The next layout keeps
/// each to how far it can go.
pub(crate) fn reveal(ids: &Ids, world: &mut World, placed: &[Placed], at: usize) {
    let mut node = placed[at];
    let mut up = node.parent;
    while let Some(view) = up {
        let it = placed[view];
        up = it.parent;
        let Some((x, y)) = it.scroll else { continue };
        let axis = text(world, it.entity, ids.scroll, "axis");
        // The node's middle as the view sees it, along its own sides.
        let (across, along) = it.local((node.x, node.y));
        let (w, h) = ((it.w - node.w) / 2.0, (it.h - node.h) / 2.0);
        // How far past the view's sides the node's box is: a node wider than the view
        // keeps its left side in, one taller its top.
        let past = |at: f32, half: f32, first: f32| match at {
            _ if half < 0.0 => at + first * half,
            at if at > half => at - half,
            at if at < -half => at + half,
            _ => 0.0,
        };
        // Past the right moves it left (x grows); past the bottom moves it up (y grows).
        let (dx, dy) = (past(across, w, 1.0), -past(along, h, -1.0));
        let (dx, dy) = (if axis == "y" { 0.0 } else { dx }, if axis == "x" { 0.0 } else { dy });
        if dx != 0.0 {
            write(world, it.entity, ids.scroll, "x", Value::F32(x + dx));
        }
        if dy != 0.0 {
            write(world, it.entity, ids.scroll, "y", Value::F32(y + dy));
        }
        (node.x, node.y) = (node.x - dx, node.y + dy);
    }
}
