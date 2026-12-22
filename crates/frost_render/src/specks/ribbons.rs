//! The ribbons of a 3D game (`frost_core::ribbons`), drawn with the specks: every ribbon of
//! one look (its picture, how much it adds, its glow and its depth fade) is one mesh, made
//! again each frame from the ends the world keeps and written over its own buffers, so a
//! frame of ribbons is a draw a look whatever their number.
//!
//! A strip runs through its ends by a curve (Catmull-Rom, up to [`PIECES`] pieces between
//! two ends where it bends, one where it is straight), so a fast swing is an arc and not a fan
//! of flats, and stops where its age is its life. Its u is its age over its life (0 at the thing), its v runs from the thing to its
//! `to`; its colour goes from `color` to `color_end` and it is less by `fade` at its tail,
//! which each corner carries as its second uv's first number (`speck_fragment`). A ribbon
//! with a `to` narrows toward that end by `taper`; one without is `width` wide across the
//! eye's line and narrows about its middle. While it is on, its newest end is drawn where
//! the thing is drawn, which between two steps is not where it stepped to.

use frost_core::{Entity, RibbonPoint, World, RIBBON};
use frost_gfx::{Color, MeshData, MeshDraw};

use crate::meshes::Look;
use crate::Renderer;

/// The most pieces a strip has between two ends, where it bends most.
const PIECES: usize = 6;

/// The ribbons of one look: their model, and where this frame's mesh is placed.
#[derive(Debug)]
pub(crate) struct Group {
    image: String,
    /// The bits of `add`, `glow` and `depth_fade`.
    look: [u32; 3],
    name: String,
    /// The first of its ribbons that has a strip this frame, and where the mesh's own
    /// middle is: none, and nothing is drawn.
    drawn: Option<(Entity, [f32; 3])>,
}

/// What a renderer keeps of the ribbons: the looks it made a model for, and room.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) groups: Vec<Group>,
    order: Vec<(u32, usize, usize)>,
    points: Vec<RibbonPoint>,
    sections: Vec<Section>,
}

/// One cut across a strip: its two ends and how old it is.
#[derive(Clone, Copy, Debug)]
struct Section {
    from: [f32; 3],
    to: [f32; 3],
    age: f32,
}

/// How one ribbon's strip is made, beside its ends.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    pub(crate) life: f32,
    pub(crate) width: f32,
    pub(crate) taper: f32,
    pub(crate) colors: [[u8; 3]; 2],
    pub(crate) fade: f32,
    pub(crate) soft: f32,
    /// Whether it spans two things; else it is `width` wide across the line to `eye`.
    pub(crate) spans: bool,
    pub(crate) eye: [f32; 3],
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The point `t` of the way from `b` to `c` on the curve through `a`, `b`, `c` and `d`.
fn curve(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], t: f32) -> [f32; 3] {
    let (t2, t3) = (t * t, t * t * t);
    [0, 1, 2].map(|k| {
        0.5 * (2.0 * b[k]
            + (c[k] - a[k]) * t
            + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t2
            + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t3)
    })
}

/// The cuts of one strip (`points`, ends with no start of a strip but the first), newest
/// first, up to the cut where its age is `life`.
fn sections(points: &[RibbonPoint], time: f32, life: f32, out: &mut Vec<Section>) {
    out.clear();
    let age = |point: &RibbonPoint| (time - point.born).max(0.0);
    let last = points.len() - 1;
    let push = |section: Section, out: &mut Vec<Section>| -> bool {
        match out.last() {
            Some(before) if section.age >= life => {
                // The strip ends between the two: at the cut whose age is its life.
                let t = ((life - before.age) / (section.age - before.age).max(1e-9)).clamp(0.0, 1.0);
                let end = Section {
                    from: mix(before.from, section.from, t),
                    to: mix(before.to, section.to, t),
                    age: life,
                };
                out.push(end);
                false
            }
            None if section.age >= life => false,
            _ => {
                out.push(section);
                true
            }
        }
    };
    for at in (0..=last).rev() {
        let here = &points[at];
        if !push(Section { from: here.from, to: here.to, age: age(here) }, out) || at == 0 {
            return;
        }
        // The ends either side of the two; past the strip's own, where it would go on to
        // bending as it does over its last three ends (straight on, of two).
        let older = &points[at - 1];
        let past = |end: &RibbonPoint, before: &RibbonPoint, third: &RibbonPoint| RibbonPoint {
            from: [0, 1, 2].map(|k| 3.0 * (end.from[k] - before.from[k]) + third.from[k]),
            to: [0, 1, 2].map(|k| 3.0 * (end.to[k] - before.to[k]) + third.to[k]),
            ..*end
        };
        let straight = |end: &RibbonPoint, before: &RibbonPoint| RibbonPoint {
            from: [0, 1, 2].map(|k| 2.0 * before.from[k] - end.from[k]),
            to: [0, 1, 2].map(|k| 2.0 * before.to[k] - end.to[k]),
            ..*end
        };
        let oldest = match at {
            1 if last >= 2 => past(older, here, &points[2]),
            1 => past(older, here, &straight(older, here)),
            _ => points[at - 2],
        };
        let newer = match at == last {
            true => past(here, older, if at >= 2 { &points[at - 2] } else { &oldest }),
            false => points[at + 1],
        };
        // As many pieces as keep each within a two hundredth of the piece's length of the
        // curve, by how far the curve half way is from the straight line's middle: one where
        // it is straight, as a bolt's tail is all along, up to [`PIECES`] round a fast swing.
        let bend = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| {
            let (curved, straight) = (curve(a, b, c, d, 0.5), mix(b, c, 0.5));
            let square = |v: [f32; 3]| v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
            let (off, long) = ([0, 1, 2].map(|k| curved[k] - straight[k]), [0, 1, 2].map(|k| c[k] - b[k]));
            square(off) / square(long).max(1e-12)
        };
        let bent = bend(newer.from, here.from, older.from, oldest.from)
            .max(bend(newer.to, here.to, older.to, oldest.to));
        let pieces = ((bent.sqrt() * 200.0).sqrt().ceil() as usize).clamp(1, PIECES);
        for piece in 1..pieces {
            let t = piece as f32 / pieces as f32;
            let section = Section {
                from: curve(newer.from, here.from, older.from, oldest.from, t),
                to: curve(newer.to, here.to, older.to, oldest.to, t),
                age: age(here) + (age(older) - age(here)) * t,
            };
            if !push(section, out) {
                return;
            }
        }
    }
}

/// Adds the strip through `cuts` (newest first) to `data`, its places from `middle`.
fn strip(cuts: &[Section], shape: &Shape, middle: [f32; 3], data: &mut MeshData) {
    if cuts.len() < 2 {
        return;
    }
    let soft = shape.soft.clamp(0.0, 1.0);
    // Across it: its two edges, and with `soft` two rows between that it fades out from.
    let rows: &[(f32, f32)] = match soft > 0.0 {
        true => &[(0.0, 0.0), (soft / 2.0, 1.0), (1.0 - soft / 2.0, 1.0), (1.0, 0.0)],
        false => &[(0.0, 1.0), (1.0, 1.0)],
    };
    let first = data.positions.len() as u32;
    let mut across = [0.0f32; 3];
    for (at, cut) in cuts.iter().enumerate() {
        let share = (cut.age / shape.life.max(1e-6)).clamp(0.0, 1.0);
        let wide = (1.0 - shape.taper.clamp(0.0, 1.0) * share).max(0.0);
        let (a, b) = if shape.spans {
            (mix(cut.to, cut.from, wide), cut.to)
        } else {
            let (newer, older) = (&cuts[at.saturating_sub(1)], &cuts[(at + 1).min(cuts.len() - 1)]);
            let along = [0, 1, 2].map(|k| older.from[k] - newer.from[k]);
            let seen = [0, 1, 2].map(|k| shape.eye[k] - cut.from[k]);
            let side = [
                along[1] * seen[2] - along[2] * seen[1],
                along[2] * seen[0] - along[0] * seen[2],
                along[0] * seen[1] - along[1] * seen[0],
            ];
            let long = (side[0] * side[0] + side[1] * side[1] + side[2] * side[2]).sqrt();
            // A cut seen end on keeps the way of the one before it.
            if long > 1e-9 {
                across = side.map(|n| n / long);
            }
            let half = shape.width * 0.5 * wide;
            (
                [0, 1, 2].map(|k| cut.from[k] - across[k] * half),
                [0, 1, 2].map(|k| cut.from[k] + across[k] * half),
            )
        };
        let [from, to] = shape.colors;
        let color = [0, 1, 2].map(|k| {
            (f32::from(from[k]) + (f32::from(to[k]) - f32::from(from[k])) * share).round().clamp(0.0, 255.0)
                as u8
        });
        let left = 1.0 - shape.fade.clamp(0.0, 1.0) * share;
        for &(v, shown) in rows {
            let place = mix(a, b, v);
            data.positions.push([0, 1, 2].map(|k| place[k] - middle[k]));
            data.normals.push([0.0, 1.0, 0.0]);
            data.colors.push([color[0], color[1], color[2], 255]);
            data.uvs.push([share, v]);
            data.uv2s.push([left * shown, 0.0]);
        }
    }
    let wide = rows.len() as u32;
    for cut in 0..cuts.len() as u32 - 1 {
        for row in 0..wide - 1 {
            let corner = first + cut * wide + row;
            data.indices.extend([
                corner,
                corner + wide,
                corner + 1,
                corner + 1,
                corner + wide,
                corner + wide + 1,
            ]);
        }
    }
}

/// Every strip of the ends `points` (oldest first) of a ribbon whose clock is at `time`,
/// added to `data`. Says whether anything was.
fn strips(
    points: &[RibbonPoint],
    time: f32,
    shape: &Shape,
    middle: [f32; 3],
    (cuts, data): (&mut Vec<Section>, &mut MeshData),
) -> bool {
    let before = data.indices.len();
    let mut end = points.len();
    while end > 0 {
        let start = points[..end].iter().rposition(|point| point.first).unwrap_or(0);
        sections(&points[start..end], time, shape.life, cuts);
        strip(cuts, shape, middle, data);
        end = start;
    }
    data.indices.len() > before
}

/// A mesh of one triangle with no area: what a look's model is until its first strip.
fn nothing() -> MeshData {
    MeshData {
        positions: vec![[0.0; 3]; 3],
        normals: vec![[0.0, 1.0, 0.0]; 3],
        colors: vec![[255; 4]; 3],
        uvs: vec![[0.0; 2]; 3],
        uv2s: vec![[0.0; 2]; 3],
        indices: vec![0, 1, 2],
        ..MeshData::default()
    }
}

fn clear(data: &mut MeshData) {
    data.positions.clear();
    data.normals.clear();
    data.colors.clear();
    data.uvs.clear();
    data.uv2s.clear();
    data.indices.clear();
}

impl Renderer {
    /// Where the frame is looked at from: the eye looked from, else the lowest camera.
    fn eye_at(&self, world: &World) -> [f32; 3] {
        if let Some((eye, _)) = &self.looking {
            return eye.at.map(|n| n as f32);
        }
        let camera = world.component("Camera").into_iter().flat_map(|camera| world.entities(camera));
        let lowest =
            camera.filter_map(|entity| Some((entity.index(), world.place(entity)?))).min_by_key(|c| c.0);
        lowest.map_or([0.0; 3], |(_, place)| place.at.map(|n| n as f32))
    }

    /// Makes this frame's ribbons: a model for each look not seen before, and each look's
    /// mesh written over with the strips of its ribbons, in the order of their slots. Before
    /// the meshes go to the device. A world with no ribbon looks at nothing here.
    pub(crate) fn make_ribbons(&mut self, world: &World) {
        let Some(part) = world.component(RIBBON) else { return };
        let _span = frost_profile::span("render.ribbons");
        let mut kept = std::mem::take(&mut self.looks.ribbons);
        kept.groups.iter_mut().for_each(|group| group.drawn = None);
        if world.len(part) > 0 {
            self.fill_ribbons(world, part, &mut kept);
        }
        self.looks.ribbons = kept;
    }

    fn fill_ribbons(&mut self, world: &World, part: frost_core::ComponentId, kept: &mut Kept) {
        let float = |field: &str| world.column_f32(part, field).unwrap_or_default();
        let [lives, widths, tapers, fades, adds, glows, softs, depths, times] =
            ["life", "width", "taper", "fade", "add", "glow", "soft", "depth_fade", "time"].map(float);
        let colour = |field: &str| world.column_i32(part, field).unwrap_or_default();
        let (colors, color_ends) = (colour("color"), colour("color_end"));
        let words = |field: &str| world.column_str(part, field).unwrap_or(&[]);
        let (images, tos, points) = (words("image"), words("to"), words("points"));
        let ons = world.column_bool(part, "on").unwrap_or_default();
        // Each ribbon with ends, in the order of the slots, with its look's group.
        kept.order.clear();
        for (row, entity) in world.entities(part).enumerate() {
            if points[row].is_empty() {
                continue;
            }
            let look = [adds.at(row), glows.at(row), depths.at(row)].map(f32::to_bits);
            let found = kept.groups.iter().position(|group| group.image == images[row] && group.look == look);
            let group = found.unwrap_or_else(|| {
                let image = images[row].clone();
                let name = format!("ribbon {image} {:08x} {:08x} {:08x}", look[0], look[1], look[2]);
                let base = self.named.contains_key(&image).then(|| image.clone());
                let paint =
                    Look { base, double_sided: true, glow_factor: [0.0, 0.0, 0.0, -1.0], ..Look::default() };
                self.set_model(&name, vec![(nothing(), paint)]);
                kept.groups.push(Group { image, look, name, drawn: None });
                kept.groups.len() - 1
            });
            kept.order.push((entity.index(), row, group));
        }
        kept.order.sort_unstable();
        let eye = self.eye_at(world);
        let entities: Vec<Entity> = world.entities(part).collect();
        let Kept { groups, order, points: ends, sections: cuts } = kept;
        for (at, group) in groups.iter_mut().enumerate() {
            if !order.iter().any(|(_, _, of)| *of == at) {
                continue;
            }
            let mut drawn = None;
            self.rewrite_model(&group.name, true, |data, _| {
                clear(data);
                for &(_, row, _) in order.iter().filter(|(_, _, of)| *of == at) {
                    let entity = entities[row];
                    frost_core::ribbon_points(&points[row], ends);
                    let to = (!tos[row].is_empty()).then(|| world.named(&tos[row])).flatten();
                    // Its newest end is where the thing is drawn now.
                    if let (true, Some(newest), Some(place)) =
                        (ons.at(row), ends.last_mut(), world.place(entity))
                    {
                        newest.from = place.at.map(|n| n as f32);
                        newest.to = to
                            .and_then(|to| world.place(to))
                            .map_or(newest.from, |to| to.at.map(|n| n as f32));
                    }
                    let Some(newest) = ends.last() else { continue };
                    let middle = drawn.map_or(newest.from, |(_, middle)| middle);
                    let rgb = |hex: i32| [16, 8, 0].map(|shift| (hex as u32 >> shift & 0xff) as u8);
                    let shape = Shape {
                        life: lives.at(row),
                        width: widths.at(row),
                        taper: tapers.at(row),
                        colors: [rgb(colors.at(row)), rgb(color_ends.at(row))],
                        fade: fades.at(row),
                        soft: softs.at(row),
                        spans: to.is_some(),
                        eye,
                    };
                    if strips(ends, times.at(row), &shape, middle, (cuts, data)) && drawn.is_none() {
                        drawn = Some((entity, middle));
                    }
                }
                // A mesh is never empty on the device.
                if data.indices.is_empty() {
                    *data = nothing();
                }
            });
            group.drawn = drawn;
        }
    }
}

/// One draw for each look whose ribbons have a strip this frame, handed to `push` with the
/// first of them: the look's mesh where its middle is, unlit, its colours its corners' own,
/// its alpha how much it covers (1 less `add`), its light times `glow`, fading before a
/// surface over `depth_fade`, and marked as a ribbon (where a mesh's screen door is, which
/// no speck has: the shader's `emission.w`), whose corners say how much of it is left.
pub(crate) fn draws(
    groups: &[Group],
    mesh_of: &dyn Fn(&str) -> Option<(u32, u32)>,
    mut push: impl FnMut(Entity, MeshDraw),
) {
    for group in groups {
        let (Some((entity, middle)), Some((mesh, _))) = (group.drawn, mesh_of(&group.name)) else { continue };
        let [add, glow, depth] = group.look.map(f32::from_bits);
        let cover = ((1.0 - add.clamp(0.0, 1.0)) * 255.0).round() as u8;
        let rows = [0, 1, 2].map(|r| {
            let mut row = [0.0; 4];
            (row[r], row[3]) = (1.0, middle[r]);
            row
        });
        let draw = MeshDraw {
            mesh,
            rows,
            color: Color { r: 255, g: 255, b: 255, a: cover },
            material: 0,
            own: [0.0, 0.0, 0.0, depth.max(0.0)],
            look: [-1.0, -1.0, 0.0, 1.0],
            emission: [glow.max(0.0), 0.0, 0.0, 0.0],
            tile: None,
            skin: 0,
            dither: 1.0,
            outline: MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
        };
        push(entity, draw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f32, born: f32) -> RibbonPoint {
        RibbonPoint { from: [x, 0.0, 0.0], to: [x, 1.0, 0.0], born, first: born == 0.0 }
    }

    fn shape() -> Shape {
        Shape {
            life: 0.25,
            width: 0.5,
            taper: 1.0,
            colors: [[255, 0, 0], [0, 0, 255]],
            fade: 1.0,
            soft: 0.0,
            spans: true,
            eye: [0.0, 0.0, 10.0],
        }
    }

    #[test]
    fn a_strip_runs_from_the_thing_to_where_its_age_is_its_life() {
        // Five ends a tenth of a second apart, the newest at x 4: a life of a quarter of a
        // second ends half way between the third and the fourth from the newest.
        let points: Vec<_> = (0..5).map(|n| point(n as f32, n as f32 * 0.1)).collect();
        let (mut cuts, mut data) = (Vec::new(), MeshData::default());
        assert!(strips(&points, 0.4, &shape(), [0.0; 3], (&mut cuts, &mut data)));
        assert_eq!(cuts.len(), 4, "the thing, two ends and its tail, straight between: {cuts:?}");
        assert_eq!(data.positions[1], [4.0, 1.0, 0.0], "its newest cut is where the thing is");
        let tail = data.positions.len() - 2;
        assert!((data.positions[tail][0] - 1.5).abs() < 1e-3 && (data.uvs[tail][0] - 1.0).abs() < 1e-6);
        // At its tail it is its end colour, nothing of it is left, and it has narrowed to
        // its `to` end.
        assert_eq!((data.colors[tail], data.uv2s[tail]), ([0, 0, 255, 255], [0.0, 0.0]));
        assert_eq!(data.positions[tail], data.positions[tail + 1]);
        assert_eq!((data.colors[0], data.uv2s[0], data.uvs[1]), ([255, 0, 0, 255], [1.0, 0.0], [0.0, 1.0]));
        assert_eq!(data.indices.len(), (cuts.len() - 1) * 6);
    }

    #[test]
    fn a_ribbon_of_one_thing_is_as_wide_as_its_width_across_the_eye_s_line_and_softens_at_its_edges() {
        let points: Vec<_> = (0..3).map(|n| point(n as f32, n as f32 * 0.1)).collect();
        let look = Shape { spans: false, soft: 1.0, taper: 0.0, ..shape() };
        let (mut cuts, mut data) = (Vec::new(), MeshData::default());
        assert!(strips(&points, 0.2, &look, [0.0; 3], (&mut cuts, &mut data)));
        // Going along x seen from +z, it is wide along y; four rows, the outer two faded.
        let ys: Vec<f32> = data.positions[..4].iter().map(|at| at[1]).collect();
        assert_eq!(ys.iter().map(|y| y.abs()).fold(0.0, f32::max), 0.25, "{ys:?}");
        assert_eq!([data.uv2s[0][0], data.uv2s[1][0], data.uv2s[3][0]], [0.0, 1.0, 0.0]);
    }

    #[test]
    fn a_strip_that_bends_is_a_curve_through_its_ends() {
        // A quarter turn in three steps about the origin, one from it: the cuts between two
        // ends stay near the circle, where straight pieces would cut 4 hundredths inside.
        let turn = |n: f32| (n * std::f32::consts::FRAC_PI_2 / 3.0).sin_cos();
        let points: Vec<_> = (0..4)
            .map(|n| {
                let (s, c) = turn(n as f32);
                RibbonPoint { from: [0.0; 3], to: [c, s, 0.0], born: n as f32 * 0.1, first: n == 0 }
            })
            .collect();
        let mut cuts = Vec::new();
        sections(&points, 0.3, 1.0, &mut cuts);
        assert_eq!(cuts.len(), 3 * 4 + 1, "four pieces between two ends a twelfth of a turn apart");
        let off = |cut: &Section| ((cut.to[0] * cut.to[0] + cut.to[1] * cut.to[1]).sqrt() - 1.0).abs();
        assert!(cuts.iter().map(off).fold(0.0, f32::max) < 0.012, "{cuts:?}");
    }

    #[test]
    fn two_strips_of_one_ribbon_are_not_joined() {
        let mut points: Vec<_> = (0..4).map(|n| point(n as f32, n as f32 * 0.01)).collect();
        points[2].first = true;
        let (mut cuts, mut data) = (Vec::new(), MeshData::default());
        assert!(strips(&points, 0.03, &shape(), [0.0; 3], (&mut cuts, &mut data)));
        assert_eq!(data.indices.len(), 2 * 6, "a strip between each two, none across");
    }
}
