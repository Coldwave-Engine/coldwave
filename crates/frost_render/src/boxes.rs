//! What a box looks like beyond its fill: `Corners`, `Border`, `Halo`, `Gradient` and
//! `Backdrop` on a thing with a `Rect` (or a `Sprite`, but `Gradient`), drawn by the shapes'
//! pipeline as `ShapeKind::Box` with its halo before it (`Shadow`) or over it (`Inset`). A
//! `Backdrop` makes the box glass: what the frame graph blurred under its layer shows under
//! its fill (`frost_gfx`'s `glass.rs`). A thing with none of them draws the quad it always did.

use frost_core::{ComponentId, Entity, Range, Rows, Schema, Value, World, WorldError};
use frost_gfx::{Color, Quad, Shape, ShapeKind};

/// The four components, declared in every 2D and 3D game: each is optional, and a game
/// that names none draws and sums as before.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ids {
    corners: ComponentId,
    border: ComponentId,
    halo: ComponentId,
    gradient: ComponentId,
    backdrop: ComponentId,
}

impl Ids {
    pub(crate) fn declare(world: &mut World) -> Result<Self, WorldError> {
        let radius = |schema: Schema, field: &str| schema.field(field, Value::F32(-1.0));
        let corners = ["tl", "tr", "br", "bl"]
            .into_iter()
            .fold(Schema::new("Corners").field("r", Value::F32(4.0)), radius);
        let unit = Range { min: 0.0, max: 1.0, step: None };
        Ok(Self {
            corners: world.declare(corners)?,
            border: world.declare(
                Schema::new("Border")
                    .field("width", Value::F32(1.0))
                    .color("color", 0xffffff)
                    .field("alpha", Value::F32(1.0))
                    .range("alpha", unit)
                    // A line of light along the inside of its top edge, this strong: glass's.
                    .field("light", Value::F32(0.0))
                    .range("light", unit)
                    .added("light"),
            )?,
            halo: world.declare(
                Schema::new("Halo")
                    .color("color", 0x000000)
                    .field("alpha", Value::F32(0.5))
                    .range("alpha", unit)
                    .field("x", Value::F32(0.0))
                    .field("y", Value::F32(-2.0))
                    .field("blur", Value::F32(8.0))
                    .field("spread", Value::F32(0.0))
                    .field("inset", Value::Bool(false))
                    // A crisp band outside the box's edge, beside the shadow: a focus ring.
                    .field("ring_width", Value::F32(0.0))
                    .color("ring_color", 0xffffff)
                    .field("ring_alpha", Value::F32(1.0))
                    .range("ring_alpha", unit),
            )?,
            gradient: world.declare(
                Schema::new("Gradient")
                    .color("to", 0x000000)
                    .field("alpha", Value::F32(1.0))
                    .range("alpha", unit)
                    // A colour as `0xRRGGBB`, or -1 for none: a plain number, so none can be written.
                    .field("via", Value::I32(-1))
                    .field("angle", Value::F32(270.0))
                    // Round a point in place of along a line: the point, from the left and
                    // the bottom in parts of the box, and how far out it reaches its last
                    // colour, in parts of the way to the furthest corner.
                    .field("radial", Value::Bool(false))
                    .added("radial")
                    .field("x", Value::F32(0.5))
                    .added("x")
                    .field("y", Value::F32(0.5))
                    .added("y")
                    .field("r", Value::F32(1.0))
                    .added("r"),
            )?,
            backdrop: world.declare(
                Schema::new("Backdrop").field("blur", Value::F32(12.0)).field("saturate", Value::F32(1.4)),
            )?,
        })
    }
}

/// The columns of the four, read once a frame.
pub(crate) struct Columns<'a> {
    ids: Ids,
    corners: [Rows<'a, f32>; 5],
    border: (Rows<'a, f32>, Rows<'a, i32>, Rows<'a, f32>, Rows<'a, f32>),
    halo: (Rows<'a, i32>, [Rows<'a, f32>; 5], Rows<'a, bool>),
    ring: (Rows<'a, f32>, Rows<'a, i32>, Rows<'a, f32>),
    gradient: (Rows<'a, i32>, Rows<'a, f32>, Rows<'a, i32>, Rows<'a, f32>),
    radial: (Rows<'a, bool>, [Rows<'a, f32>; 3]),
    backdrop: [Rows<'a, f32>; 2],
}

/// How one box looks, in its own units before any scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Look {
    corners: [f32; 4],
    border: Option<(f32, Color)>,
    /// Colour, then x, y, blur, spread; and whether it is inside.
    halo: Option<(Color, [f32; 4], bool)>,
    /// A ring's width and colour.
    ring: Option<(f32, Color)>,
    /// The last colour, the middle one, and the angle in degrees; or round a point (its x
    /// and y in parts of the box, and its reach in parts of the way to the furthest corner).
    gradient: Option<(Color, Option<Color>, f32)>,
    radial: Option<[f32; 3]>,
    /// The strength of a line of light along the inside of its top edge.
    light: f32,
    /// Glass: its blur, in its own units, and how saturated what it shows is.
    pub(crate) glass: Option<(f32, f32)>,
}

const DECLARED: &str = "boxes::Ids::declare declared this field with this type";

/// A colour from `0xRRGGBB` and an alpha from 0 to 1.
fn color(hex: i32, alpha: f32) -> Color {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color { a, ..Color::rgb(hex as u32 & 0x00ff_ffff) }
}

impl<'a> Columns<'a> {
    pub(crate) fn of(world: &'a World, ids: Ids) -> Self {
        let number = |c, f| world.column_f32(c, f).expect(DECLARED);
        let whole = |c, f| world.column_i32(c, f).expect(DECLARED);
        let halo = ["alpha", "x", "y", "blur", "spread"].map(|f| number(ids.halo, f));
        Self {
            ids,
            corners: ["r", "tl", "tr", "br", "bl"].map(|f| number(ids.corners, f)),
            border: (
                number(ids.border, "width"),
                whole(ids.border, "color"),
                number(ids.border, "alpha"),
                number(ids.border, "light"),
            ),
            halo: (whole(ids.halo, "color"), halo, world.column_bool(ids.halo, "inset").expect(DECLARED)),
            ring: (
                number(ids.halo, "ring_width"),
                whole(ids.halo, "ring_color"),
                number(ids.halo, "ring_alpha"),
            ),
            gradient: (
                whole(ids.gradient, "to"),
                number(ids.gradient, "alpha"),
                whole(ids.gradient, "via"),
                number(ids.gradient, "angle"),
            ),
            radial: (
                world.column_bool(ids.gradient, "radial").expect(DECLARED),
                ["x", "y", "r"].map(|f| number(ids.gradient, f)),
            ),
            backdrop: ["blur", "saturate"].map(|f| number(ids.backdrop, f)),
        }
    }

    /// How `entity`'s box looks, when it has any of the four; `row_of` finds its row of
    /// a component (and does not look in one no entity has).
    pub(crate) fn look(
        &self,
        entity: Entity,
        row_of: &impl Fn(Entity, ComponentId) -> Option<usize>,
    ) -> Option<Look> {
        let ids = self.ids;
        let rows = [ids.corners, ids.border, ids.halo, ids.gradient, ids.backdrop].map(|c| row_of(entity, c));
        if rows.iter().all(Option::is_none) {
            return None;
        }
        let corners = rows[0].map_or([0.0; 4], |at| {
            let r = self.corners[0].at(at).max(0.0);
            [1, 2, 3, 4].map(|side| match self.corners[side].at(at) {
                own if own >= 0.0 => own,
                _ => r,
            })
        });
        let border = rows[1].map(|at| {
            let (widths, colors, alphas, _) = self.border;
            (widths.at(at).max(0.0), color(colors.at(at), alphas.at(at)))
        });
        let light = rows[1].map_or(0.0, |at| self.border.3.at(at).clamp(0.0, 1.0));
        let halo = rows[2].map(|at| {
            let (colors, [alphas, xs, ys, blurs, spreads], insets) = self.halo;
            (
                color(colors.at(at), alphas.at(at)),
                [xs.at(at), ys.at(at), blurs.at(at).max(0.0), spreads.at(at)],
                insets.at(at),
            )
        });
        let ring = rows[2].map(|at| (self.ring.0.at(at), color(self.ring.1.at(at), self.ring.2.at(at))));
        let ring = ring.filter(|(width, color)| *width > 0.0 && color.a > 0);
        let gradient = rows[3].map(|at| {
            let (tos, alphas, vias, angles) = self.gradient;
            let via = (vias.at(at) >= 0).then(|| color(vias.at(at), 1.0));
            (color(tos.at(at), alphas.at(at)), via, angles.at(at))
        });
        let radial =
            rows[3].filter(|at| self.radial.0.at(*at)).map(|at| self.radial.1.map(|column| column.at(at)));
        let glass = rows[4].map(|at| (self.backdrop[0].at(at).max(0.0), self.backdrop[1].at(at).max(0.0)));
        Some(Look { corners, border, halo, ring, gradient, radial, light, glass })
    }
}

/// The corners' radii made to fit a box `w` by `h`: where two on a side would pass each
/// other, all are made smaller by one factor, as CSS does.
fn fitted([tl, tr, br, bl]: [f32; 4], w: f32, h: f32) -> [f32; 4] {
    let fit = |sum: f32, side: f32| if sum > side { side / sum } else { 1.0 };
    let by = fit(tl + tr, w).min(fit(bl + br, w)).min(fit(tl + bl, h)).min(fit(tr + br, h));
    [tl, tr, br, bl].map(|r| r * by)
}

/// A gradient's direction for an angle in degrees anticlockwise from +x, worked out once
/// on the CPU in the same bits everywhere (`frost_core::math`); a quarter turn exactly.
fn direction(degrees: f32) -> (f32, f32) {
    let turned = f64::from(degrees).rem_euclid(360.0);
    match turned {
        0.0 => (1.0, 0.0),
        90.0 => (0.0, 1.0),
        180.0 => (-1.0, 0.0),
        270.0 => (0.0, -1.0),
        _ => {
            let radians = turned.to_radians();
            (frost_core::math::cos(radians) as f32, frost_core::math::sin(radians) as f32)
        }
    }
}

impl Look {
    /// The quads `quad` is drawn as, in order, each given to `push`: its outer halo, the
    /// box, and its inner halo. `by` takes the look's units to the quad's (its scale and
    /// the camera's zoom). A box the quad's picture fills keeps its picture.
    pub(crate) fn emit(&self, quad: Quad, by: f32, mut push: impl FnMut(Quad)) {
        let (w, h) = (quad.w.abs(), quad.h.abs());
        let corners = fitted(self.corners.map(|r| r * by), w, h);
        let clear = Color { a: 0, ..quad.color };
        let (border, paint) = self.border.map_or((0.0, clear), |(width, color)| (width * by, color));
        let border = border.min(w.min(h) / 2.0);
        // The shadow, then the ring, then the box: one run of the shapes' pipeline.
        let outside = self.halo.filter(|(color, _, inset)| !inset && color.a > 0);
        let ring = self.ring.map(|(width, color)| (color, [0.0, 0.0, 0.0, width], false));
        for (color, [x, y, blur, spread], _) in outside.into_iter().chain(ring) {
            let (blur, spread) = (blur * by, spread * by);
            let (sin, cos) = quad.rotation.sin_cos();
            let (x, y) = (x * by, y * by);
            // Three sigmas past the shadow's own box reach nothing a byte can hold.
            let margin = blur * 1.5;
            let grow = 2.0 * (spread + margin);
            let shadow = Shape {
                corners,
                offset: [x, y],
                ..Shape::plain(ShapeKind::Shadow, blur, spread, margin, 0.0)
            };
            push(Quad {
                x: quad.x + x * cos - y * sin,
                y: quad.y + x * sin + y * cos,
                w: quad.w + grow.copysign(quad.w),
                h: quad.h + grow.copysign(quad.h),
                color,
                image: None,
                wrap: false,
                shape: Some(shadow),
                ..quad
            });
        }
        let (along, stops, [last, middle]) = match self.gradient {
            None => ((0.0, 0.0), 0.0, [clear; 2]),
            Some((last, middle, angle)) => {
                let stops = if middle.is_some() { 3.0 } else { 2.0 };
                (direction(angle), stops, [last, middle.unwrap_or(clear)])
            }
        };
        // Round a point: its place from the box's middle, and the furthest corner's way off.
        let radial = self.radial.filter(|_| stops > 0.0).map(|[x, y, r]| {
            let (cx, cy) = ((x - 0.5) * w, (y - 0.5) * h);
            let far = (cx.abs() + w / 2.0).hypot(cy.abs() + h / 2.0);
            [cx, cy, (r * far).max(1e-3)]
        });
        // Glass at least a little saturated: 0 is the box with no glass.
        let glass = self.glass.map_or(0.0, |(_, saturate)| saturate.max(1e-3));
        let shape = Shape {
            corners,
            paint: [paint, last, middle],
            radial,
            glass,
            ..Shape::plain(ShapeKind::Box, border, along.0, along.1, stops)
        };
        push(Quad { shape: Some(shape), ..quad });
        // A line of light inside the top edge: white, one unit thick, a crisp inset shadow
        // of a box moved down by its thickness, over the box and under its own halo.
        if self.light > 0.0 {
            let thick = by.max(0.0);
            let white = Color { a: (self.light * 255.0).round() as u8, ..Color::rgb(0xffffff) };
            let line = Shape {
                corners,
                offset: [0.0, -thick],
                ..Shape::plain(ShapeKind::Inset, 0.0, 0.0, border, 0.0)
            };
            push(Quad { color: white, image: None, wrap: false, shape: Some(line), ..quad });
        }
        if let Some((color, [x, y, blur, spread], true)) = self.halo.filter(|(color, ..)| color.a > 0) {
            let inset = Shape {
                corners,
                offset: [x * by, y * by],
                ..Shape::plain(ShapeKind::Inset, blur * by, spread * by, border, 0.0)
            };
            push(Quad { color, image: None, wrap: false, shape: Some(inset), ..quad });
        }
    }
}

/// A shape's lengths times `by`, as the interface scales a quad: what is a length in each
/// kind, never a box's direction or a ring's angles.
pub(crate) fn scale(shape: &mut Shape, by: f32) {
    shape.width *= by;
    match shape.kind {
        ShapeKind::Box => {}
        ShapeKind::Shadow | ShapeKind::Inset => {
            shape.from *= by;
            shape.to *= by;
            shape.offset = shape.offset.map(|o| o * by);
        }
        _ => shape.dash *= by,
    }
    shape.corners = shape.corners.map(|r| r * by);
    shape.radial = shape.radial.map(|radial| radial.map(|length| length * by));
}

/// Each pass that brings a backdrop's blur up and how much of the deeper level it takes,
/// for the strongest blur of a frame's glass, `pixels` pixels of the target: the blur
/// reaches about 1.5 pixels times two to the power of how many levels it goes down (one to
/// six), and a blur between two of those mixes the last level in part.
pub(crate) fn glass_strengths(pixels: f32) -> [(&'static str, [f32; 10]); 5] {
    let depth = (pixels.max(1.5) / 1.5).log2().clamp(1.0, 6.0);
    // From the deepest pass up: the pass into a 2^(level - 1)th takes level `level`.
    let mut out = [("", [0.0; 10]); 5];
    for (at, pass) in frost_gfx::GLASS_UP.into_iter().enumerate() {
        let from = (5 - at) as f32;
        let mut numbers = [0.0; 10];
        numbers[1] = (depth - from).clamp(0.0, 1.0);
        out[at] = (pass, numbers);
    }
    out
}

/// A box's colours under the alpha and the tint its quad's colour was given.
pub(crate) fn dim(shape: &mut Shape, alpha: f32, tint: [f32; 3]) {
    if shape.kind != ShapeKind::Box {
        return;
    }
    let times = |channel: u8, by: f32| (f32::from(channel) * by).round() as u8;
    for paint in &mut shape.paint {
        *paint = Color {
            r: times(paint.r, tint[0]),
            g: times(paint.g, tint[1]),
            b: times(paint.b, tint[2]),
            a: (f32::from(paint.a) * alpha.min(1.0)).round() as u8,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_that_would_pass_each_other_are_made_smaller_together() {
        assert_eq!(fitted([4.0, 4.0, 4.0, 4.0], 20.0, 10.0), [4.0; 4]);
        assert_eq!(fitted([10.0, 10.0, 0.0, 0.0], 10.0, 40.0), [5.0, 5.0, 0.0, 0.0]);
        assert_eq!(fitted([30.0; 4], 20.0, 10.0), [5.0; 4], "a pill");
    }

    #[test]
    fn a_quarter_turn_is_exact_and_others_are_the_same_bits_everywhere() {
        assert_eq!(
            [0.0, 90.0, 180.0, 270.0, -90.0, 450.0].map(direction),
            [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.0, -1.0), (0.0, 1.0)]
        );
        let (x, y) = direction(45.0);
        assert!((x - y).abs() < 1e-7 && (x * x + y * y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_box_is_drawn_after_its_shadow_and_before_its_inset_shadow() {
        let quad = Quad::flat(50.0, 40.0, 30.0, 20.0, Color::rgb(0x2c313c));
        let mut look = Look { corners: [6.0; 4], ..Look::default() };
        look.halo = Some((Color::rgb(0), [2.0, -4.0, 8.0, 1.0], false));
        let mut out = Vec::new();
        look.emit(quad, 2.0, |quad| out.push(quad));
        let kinds: Vec<_> = out.iter().map(|q| q.shape.map(|s| s.kind)).collect();
        assert_eq!(kinds, [Some(ShapeKind::Shadow), Some(ShapeKind::Box)]);
        let shadow = out[0];
        assert_eq!((shadow.x, shadow.y), (54.0, 32.0), "moved by the halo's x and y, times two");
        assert_eq!(shadow.w, 30.0 + 2.0 * (2.0 + 24.0), "grown by the spread and three sigmas");
        assert_eq!(out[1].shape.unwrap().corners, [10.0; 4], "twelve each, fitted to its height of 20");
        look.halo = Some((Color::rgb(0), [0.0, -1.0, 4.0, 0.0], true));
        out.clear();
        look.emit(quad, 1.0, |quad| out.push(quad));
        let kinds: Vec<_> = out.iter().map(|q| q.shape.map(|s| s.kind)).collect();
        assert_eq!(kinds, [Some(ShapeKind::Box), Some(ShapeKind::Inset)]);
        // A ring beside a drop shadow: a crisp band, blur 0, spread its width, under the box.
        look.halo = Some((Color::rgb(0), [0.0, -2.0, 6.0, 0.0], false));
        look.ring = Some((2.0, Color::rgb(0xf2a53b)));
        out.clear();
        look.emit(quad, 1.0, |quad| out.push(quad));
        let kinds: Vec<_> = out.iter().map(|q| q.shape.map(|s| s.kind)).collect();
        assert_eq!(kinds, [Some(ShapeKind::Shadow), Some(ShapeKind::Shadow), Some(ShapeKind::Box)]);
        let ring = out[1].shape.unwrap();
        assert_eq!((ring.width, ring.from, out[1].color), (0.0, 2.0, Color::rgb(0xf2a53b)));
    }
}
