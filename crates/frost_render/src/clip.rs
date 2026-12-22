//! Scroll views' clips: the rectangle the interface's `Inherit` says a node is seen in,
//! the quads wholly outside it left out, and the runs of quads drawn inside each.

use frost_core::{ComponentId, Entity, Rows, World};

use crate::{Quad, INHERIT};

/// The `Inherit` columns that say each node's clip, by its middle and size (a width
/// below 0 is none), and the radius of its corners where the interface says one.
pub(crate) struct Columns<'a> {
    inherit: ComponentId,
    xs: Rows<'a, f32>,
    ys: Rows<'a, f32>,
    ws: Rows<'a, f32>,
    hs: Rows<'a, f32>,
    radii: Option<Rows<'a, f32>>,
}

impl<'a> Columns<'a> {
    /// The columns, when the world has an interface and some node in it is clipped.
    pub(crate) fn of(world: &'a World) -> Option<Self> {
        let inherit = world.component(INHERIT)?;
        let column = |field| world.column_f32(inherit, field);
        let ws = column("clip_w")?;
        if ws.iter().all(|w| w < 0.0) {
            return None;
        }
        let radii = column("clip_r");
        Some(Self { inherit, xs: column("clip_x")?, ys: column("clip_y")?, ws, hs: column("clip_h")?, radii })
    }

    /// The rectangle `entity` is seen in, left, bottom, right and top, in the units of
    /// its `Transform`; `row_of` finds its row of a component.
    pub(crate) fn rect(
        &self,
        entity: Entity,
        row_of: &impl Fn(Entity, ComponentId) -> Option<usize>,
    ) -> Option<[f32; 4]> {
        let at = row_of(entity, self.inherit)?;
        let (x, y, w, h) = (self.xs.at(at), self.ys.at(at), self.ws.at(at), self.hs.at(at).max(0.0));
        (w >= 0.0).then(|| [x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0])
    }

    /// The radius of the corners of the rectangle `entity` is seen in, in the units of its
    /// `Transform`: 0, square, for a view whose corners are not rounded.
    pub(crate) fn radius(
        &self,
        entity: Entity,
        row_of: &impl Fn(Entity, ComponentId) -> Option<usize>,
    ) -> f32 {
        let at = row_of(entity, self.inherit);
        self.radii.zip(at).map_or(0.0, |(radii, at)| radii.at(at).max(0.0))
    }
}

/// Whether any of a quad (the upright box round it, when it is turned) is inside an
/// upright rectangle, left, bottom, right and top.
pub(crate) fn meets(quad: &Quad, [left, bottom, right, top]: [f32; 4]) -> bool {
    let (w, h) = match quad.rotation == 0.0 {
        true => (quad.w.abs() / 2.0, quad.h.abs() / 2.0),
        false => {
            let reach = quad.w.hypot(quad.h) / 2.0;
            (reach, reach)
        }
    };
    !empty([left, bottom, right, top])
        && quad.x + w > left
        && quad.x - w < right
        && quad.y + h > bottom
        && quad.y - h < top
}

/// Whether a rectangle holds nothing: what the interface gives a node wholly out of
/// its view's sight.
pub(crate) fn empty([left, bottom, right, top]: [f32; 4]) -> bool {
    right <= left || top <= bottom
}

/// The runs of quads, in drawing order, that are clipped to one rectangle: from each
/// quad's clip (0 none, else one more than its place in `rects`), into `out`, each with
/// its corners' radius.
pub(crate) fn spans(
    clips: impl Iterator<Item = u32>,
    rects: &[([f32; 4], f32)],
    out: &mut Vec<(u32, u32, [f32; 4], f32)>,
) {
    out.clear();
    for (at, clip) in clips.enumerate().filter(|(_, clip)| *clip != 0) {
        let (at, (rect, radius)) = (at as u32, rects[clip as usize - 1]);
        match out.last_mut() {
            Some((_, end, last, round)) if *end == at && *last == rect && *round == radius => *end += 1,
            _ => out.push((at, at + 1, rect, radius)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frost_gfx::Color;

    #[test]
    fn a_quad_meets_a_rectangle_it_overlaps_and_not_one_it_only_touches() {
        let quad = Quad::flat(10.0, 10.0, 4.0, 4.0, Color::rgb(0));
        assert!(meets(&quad, [11.0, 11.0, 20.0, 20.0]));
        assert!(!meets(&quad, [12.0, 0.0, 20.0, 20.0]));
        assert!(!meets(&quad, [0.0, 0.0, 20.0, 0.0]), "a rectangle of no size holds nothing");
        let turned = Quad { rotation: 0.5, ..quad };
        assert!(meets(&turned, [12.5, 0.0, 20.0, 20.0]), "turned, by the box round it");
    }

    #[test]
    fn quads_that_follow_each_other_in_one_rectangle_are_one_run() {
        let (a, b) = ([0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 2.0, 2.0]);
        let mut out = Vec::new();
        spans([0, 1, 1, 0, 1, 2, 3].into_iter(), &[(a, 0.0), (b, 0.0), (a, 2.0)], &mut out);
        assert_eq!(out, [(1, 3, a, 0.0), (4, 5, a, 0.0), (5, 6, b, 0.0), (6, 7, a, 2.0)]);
    }
}
