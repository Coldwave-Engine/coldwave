//! Which lamps' light in the fog ([`crate::PointLight::fog`]) a pixel's ray can meet: after the
//! lights' tail of the view's block (`grid.rs`), in a frame where a lamp lights the fog.
//!
//! What costs a pixel is each lamp it asks, not each that answers. So the picture is cut finer
//! than [`crate::grid::Grid`], into [`ACROSS`] columns and [`DOWN`] rows, each with a mask of the
//! lamps whose glow it can show; and depth into [`SLICES`], each with a mask of those whose glow
//! begins before its end, since a ray goes through all depths up to the surface it meets. A
//! pixel asks the lamps in all its three. A spot is as large there as the ball round its cone. As the grid's, the masks only have to hold every
//! lamp that gives the ray any light, and are made with room to spare in `f64`: which cell a
//! card rounds a pixel into changes no picture, and the twin (`lit/fog_light.rs`) asks all.

use crate::grid::{depth_plane, MARGIN};
use crate::view3::{PointLight, View3, LIGHTS, MORE_LIGHTS};

/// Columns and rows of the picture, and slices of depth.
const ACROSS: usize = 32;
const DOWN: usize = 18;
const SLICES: usize = 16;
/// The masks: each column's, each row's, each slice's; the last has every lamp that lights
/// the fog.
const MASKS: usize = ACROSS + DOWN + SLICES;

/// Bytes they take (`fog_light.rs`'s `TAIL`): how much each lamp gives the fog, the strongest
/// first; where the slices start and how many a unit of depth is; two bytes a mask for the
/// strongest; and four words a mask for the lights past them.
pub(crate) const FOG_BYTES: u64 =
    ((LIGHTS + MORE_LIGHTS) as u64 + 4 + (MASKS as u64).div_ceil(8) * 4 + MASKS as u64 * 4) * 4;

/// A frame's masks: a lamp's bit is its place in the view's `lights`, or [`LIGHTS`] on, in its
/// `more`; and its slices' start and how many a unit of depth is.
pub(crate) struct Cells([u128; MASKS], [u16; MASKS], [f32; 2]);

impl Cells {
    /// The lamps of `view` that light the fog, by where its picture can show it.
    pub(crate) fn of(view: &View3) -> Self {
        let row = |r: usize| [0, 1, 2, 3].map(|c| f64::from(view.clip[c * 4 + r]));
        let (x, y, w) = (row(0), row(1), row(3));
        let (plane, flat) = depth_plane(&view.clip);
        let glows = || lamps(view).filter(|(_, light)| light.fog > 0.0).map(|(at, light)| (at, ball(light)));
        // How deep the nearest of a ball is.
        let long = (plane[0] * plane[0] + plane[1] * plane[1] + plane[2] * plane[2]).sqrt();
        let begins = |(middle, reach): ([f64; 3], f64)| {
            plane[0] * middle[0] + plane[1] * middle[1] + plane[2] * middle[2] + plane[3] - reach * long
        };
        let (first, last) = glows()
            .map(|(_, ball)| begins(ball))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)));
        let per = if last > first { SLICES as f64 / (last - first) } else { 0.0 };
        let mut cells =
            Self([0; MASKS], [0; MASKS], [if per > 0.0 { first as f32 } else { 0.0 }, per as f32]);
        let (start, per) = (f64::from(cells.2[0]), f64::from(cells.2[1]));
        for (lamp, (middle, reach)) in glows() {
            // How far `middle` is on the side of a plane where it is over 0.
            let off = |p: [f64; 4]| {
                let long = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-12);
                (p[0] * middle[0] + p[1] * middle[1] + p[2] * middle[2] + p[3]) / long
            };
            // All of it behind the eye: no ray of the picture goes there.
            let ahead = flat || off(w) >= -reach;
            // The `n` strips along `axis`, each between two planes through the eye; the first
            // and the last go on to the side, as the shader holds a pixel to them.
            let within = |axis: [f64; 4], n: usize, strip: usize| {
                let edge = |at: f64| {
                    let at = at / n as f64 * 2.0 - 1.0;
                    off([0, 1, 2, 3].map(|k| axis[k] - at * w[k]))
                };
                (strip == 0 || edge(strip as f64 - MARGIN) >= -reach)
                    && (strip + 1 == n || edge(strip as f64 + 1.0 + MARGIN) <= reach)
            };
            let columns = (0..ACROSS).filter(|&at| ahead && within(x, ACROSS, at));
            let rows = (0..DOWN).filter(|&at| ahead && within(y, DOWN, at)).map(|at| ACROSS + at);
            let slice = (begins((middle, reach)) - start) * per - MARGIN;
            let slices = (slice.max(0.0) as usize).min(SLICES - 1)..SLICES;
            for mask in columns.chain(rows).chain(slices.map(|at| ACROSS + DOWN + at)) {
                match lamp.checked_sub(LIGHTS) {
                    Some(more) => cells.0[mask] |= 1 << more,
                    None => cells.1[mask] |= 1 << lamp,
                }
            }
        }
        cells
    }

    /// Adds its bytes to `out`, with how much each lamp of `view` gives the fog before them.
    pub(crate) fn tail(&self, view: &View3, out: &mut Vec<u8>) {
        let mut amounts = [0.0f32; LIGHTS + MORE_LIGHTS];
        lamps(view).for_each(|(at, light)| amounts[at] = light.fog);
        let start = out.len();
        out.extend(amounts.iter().chain(&[self.2[0], self.2[1], 0.0, 0.0]).flat_map(|n| n.to_le_bytes()));
        out.extend(self.1.iter().flat_map(|mask| mask.to_le_bytes()));
        out.resize(start + FOG_BYTES as usize - MASKS * 16, 0);
        out.extend(self.0.iter().flat_map(|mask| mask.to_le_bytes()));
    }
}

/// Every lamp of `view` the card has, by the bit it has.
fn lamps(view: &View3) -> impl Iterator<Item = (usize, &PointLight)> {
    let strongest = view.lights.iter().take(view.count.min(LIGHTS as u32) as usize).enumerate();
    let more = view.more.iter().take(MORE_LIGHTS).enumerate();
    strongest.chain(more.map(|(at, (_, light))| (LIGHTS + at, light)))
}

/// A ball round all the air `light` lights, a little larger: its reach, or for a spot the least
/// round its cone, whose edge is `outer` of the way to its end from the middle of it.
fn ball(light: &PointLight) -> ([f64; 3], f64) {
    let (at, range) = (light.at.map(f64::from), f64::from(light.range));
    let (way, outer) = light.cone.map_or(([0.0; 3], 0.0), |(way, _, outer)| (way, f64::from(outer).max(0.0)));
    // Under 45 degrees the lamp and the far rim are on it; over that the rim is its widest.
    let (ahead, reach) = if outer > std::f64::consts::FRAC_1_SQRT_2 {
        (range / (2.0 * outer), range / (2.0 * outer))
    } else {
        (range * outer, range * (1.0 - outer * outer).sqrt())
    };
    ([0, 1, 2].map(|k| at[k] + f64::from(way[k]) * ahead), reach * 1.001 + 1e-4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::tests::{flat, lens, seen, Draw};

    /// The columns, rows and slices a card may round the pixel that shows `world` into.
    fn cells(view: &View3, [start, per]: [f32; 2], world: [f32; 3]) -> [[usize; 3]; 3] {
        let c = &view.clip;
        let at: [f32; 4] =
            std::array::from_fn(|r| c[r] * world[0] + c[4 + r] * world[1] + c[8 + r] * world[2] + c[12 + r]);
        let cell = |v: f32, n: usize, nudge: f32| {
            ((v / at[3] * 0.5 + 0.5) * n as f32 + nudge).floor().clamp(0.0, n as f32 - 1.0) as usize
        };
        let nudges = [0.0, MARGIN as f32 / 2.0, -MARGIN as f32 / 2.0];
        let plane = depth_plane(c).0.map(|n| n as f32);
        let depth = (0..3).map(|k| plane[k] * world[k]).sum::<f32>() + plane[3];
        nudges.map(|nudge| {
            let slice = ((depth - start) * per + nudge).clamp(0.0, SLICES as f32 - 1.0) as usize;
            [cell(at[0], ACROSS, nudge), ACROSS + cell(at[1], DOWN, nudge), ACROSS + DOWN + slice]
        })
    }

    fn lamp(draw: &mut Draw) -> PointLight {
        let way = [0; 3].map(|_| draw.within(-1.0, 1.0));
        let long = way.iter().map(|n| n * n).sum::<f32>().sqrt().max(0.01);
        // Every way, and cones from a needle's to over half of all ways.
        let outer = draw.within(-0.3, 0.999);
        let cone = (draw.next() > 0.3).then_some((way.map(|n| n / long), outer.max(0.9995), outer));
        let at = [draw.within(-25.0, 25.0), draw.within(-3.0, 9.0), draw.within(-25.0, 25.0)];
        PointLight { at, range: draw.within(0.5, 9.0), color: [1.0; 3], cone, fog: 1.0 }
    }

    #[test]
    fn every_lamp_that_lights_a_rays_fog_is_in_its_cell_however_a_card_rounds_it() {
        let mut draw = Draw(11);
        let lenses = [lens(65.0, 16.0 / 9.0, 0.1), lens(100.0, 1.0, 0.05), lens(30.0, 2.0, 1.0), flat()];
        let (mut lit, mut asked) = (0, 0);
        for (round, lens) in lenses.iter().cycle().take(12).enumerate() {
            let eye = [draw.within(-5.0, 5.0), 2.0, draw.within(-5.0, 5.0)];
            let turned = (draw.within(-180.0, 180.0).into(), draw.within(-30.0, 30.0).into());
            let mut view = View3 {
                clip: seen(eye.map(f64::from), turned.0, turned.1, *lens),
                eye,
                count: LIGHTS as u32,
                more: (0..MORE_LIGHTS as u32).map(|slot| (slot, lamp(&mut draw))).collect(),
                fog: Some([0.5, 0.5, 0.5, 0.02]),
                ..View3::default()
            };
            view.lights = std::array::from_fn(|_| lamp(&mut draw));
            let made = Cells::of(&view);
            for _ in 0..1500 {
                // A place near a lamp, so that the ray to it meets some.
                let near = lamps(&view).nth((draw.next() * 143.0) as usize).unwrap().1.at;
                let world = near.map(|n| n + draw.within(-4.0, 4.0));
                let ahead: f32 = (0..3).map(|k| view.clip[k * 4 + 3] * world[k]).sum::<f32>() + view.clip[15];
                if ahead <= 0.2 {
                    continue;
                }
                let gives = crate::lit::fog_lights(&view, world);
                for at in cells(&view, made.2, world) {
                    let strongest = at.iter().fold(u16::MAX, |mask, &at| mask & made.1[at]);
                    let mask =
                        (at.iter().fold(u128::MAX, |mask, &at| mask & made.0[at]), u128::from(strongest));
                    asked += mask.0.count_ones() + mask.1.count_ones();
                    for one in &gives {
                        let has = match one.lamp.checked_sub(LIGHTS) {
                            Some(more) => mask.0 >> more & 1,
                            None => mask.1 >> one.lamp & 1,
                        };
                        assert_eq!(has, 1, "round {round}: lamp {} lights the ray to {world:?}", one.lamp);
                        lit += 1;
                    }
                }
            }
        }
        assert!(lit > 50_000, "{lit}");
        assert!(asked < lit * 4, "{asked} asked for {lit} that answer");
    }

    #[test]
    fn a_spot_is_no_larger_than_the_ball_round_its_cone() {
        let spot = |outer: f32| {
            ball(&PointLight { range: 4.0, cone: Some(([0.0, -1.0, 0.0], 1.0, outer)), ..Default::default() })
        };
        for (outer, down, reach) in [(0.8, 2.5, 2.5), (0.5, 2.0, 12f64.sqrt()), (-0.5, 0.0, 4.0)] {
            let (middle, found) = spot(outer);
            assert!(
                (middle[1] + down).abs() < 1e-6 && (found - reach * 1.001 - 1e-4).abs() < 1e-6,
                "{outer}"
            );
        }
    }

    #[test]
    fn the_whole_block_fits_the_16_kib_webgl2_promises() {
        let whole = crate::view3::VIEW_BYTES + crate::grid::TAIL_BYTES + FOG_BYTES;
        assert!(whole <= 16_384, "{whole}");
        assert_eq!(whole % 16, 0);
    }
}
