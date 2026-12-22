//! Reflection probes (`[render.baked] reflections`, `frost_gfx`'s `reflection.rs`): what each
//! probe's point sees every way, traced through the same scene as the grid and lit by it.
//!
//! Each texel of a probe's sharpest level is one ray along the way it stands for: the sky
//! where it leaves the scene, else what the surface it meets gives back of the sun, the lights
//! and the grid's light there, and its glow (`Tracer::radiance`). The blurrier levels are
//! made from it: the second by averaging two by two, which is about the blur of roughness a
//! third; the last two by weighing every texel of a 16 a side copy by the GGX lobe of
//! roughness two thirds and one round each texel's way (the split sum's prefiltered
//! environment, with the surface seen head on: Karis, "Real Shading in Unreal Engine 4",
//! SIGGRAPH 2013).

use frost_gfx::{level_side, texel_way, Baked, Reflection, REFLECTIONS, REFLECTION_LEVELS};

use super::bvh::dot;
use super::trace::Tracer;
use super::{Place, Reflections};

/// The side of the copy the two blurriest levels are made from.
const SOURCE: usize = 16;
/// The most a cell of the automatic probes spans along x and z, in metres.
const CELL: f32 = 8.0;
/// How far above the grid's floor an automatic probe gathers its light, at most: about
/// where an eye is.
const EYE: f32 = 1.6;

/// Where the probes of `reflections` are for a grid of box `low` to `high` with denser boxes
/// `boxes`: those placed, or one in the middle of each denser box (its box) and the rest
/// on cells of at most [`CELL`] across the whole box (larger where so many would pass
/// [`REFLECTIONS`]), each grown by its fade so neighbours overlap and mix; [`REFLECTIONS`]
/// at most.
pub(super) fn places(
    reflections: &Reflections,
    (low, high): ([f32; 3], [f32; 3]),
    boxes: &[([f32; 3], [f32; 3], f32)],
) -> Vec<Place> {
    let mut out = Vec::new();
    match reflections {
        Reflections::None => {}
        Reflections::Placed(placed) => out.extend(placed.iter().take(REFLECTIONS).copied()),
        Reflections::Auto => {
            let middle = |l: [f32; 3], h: [f32; 3]| {
                let mut at = [0, 1, 2].map(|k| (l[k] + h[k]) / 2.0);
                at[1] = l[1] + ((h[1] - l[1]) / 2.0).min(EYE);
                at
            };
            out.extend(boxes.iter().map(|(l, h, _)| (middle(*l, *h), *l, *h)));
            let room = REFLECTIONS - out.len();
            let count = |k: usize| ((high[k] - low[k]) / CELL).ceil().max(1.0) as usize;
            let (mut nx, mut nz) = (count(0), count(2));
            while nx * nz > room {
                if nx >= nz {
                    nx -= 1
                } else {
                    nz -= 1
                }
            }
            for z in 0..nz {
                for x in 0..nx {
                    let span = |k: usize, i: usize, n: usize| {
                        let step = (high[k] - low[k]) / n as f32;
                        (low[k] + step * i as f32, low[k] + step * (i + 1) as f32)
                    };
                    let ((x0, x1), (z0, z1)) = (span(0, x, nx), span(2, z, nz));
                    let (l, h) = ([x0, low[1], z0], [x1, high[1], z1]);
                    let at = middle(l, h);
                    let grow = (0..3).map(|k| h[k] - l[k]).fold(f32::MAX, f32::min) * 0.2;
                    let grow = grow.min(1.0);
                    let wide = |k: usize, v: f32, out: f32| if k == 1 { v } else { v + out };
                    let l = [0, 1, 2].map(|k| wide(k, l[k], -grow));
                    let h = [0, 1, 2].map(|k| wide(k, h[k], grow));
                    out.push((at, l, h));
                }
            }
        }
    }
    out
}

/// The sharpest level of the probe at `at`: a ray a texel, lit by `grid`.
pub(super) fn sharpest(
    tracer: &Tracer<'_>,
    at: [f32; 3],
    grid: &Baked,
    rows: std::ops::Range<usize>,
) -> Vec<[f32; 3]> {
    let side = level_side(0);
    rows.flat_map(|y| (0..side).map(move |x| (x, y)))
        .map(|(x, y)| tracer.radiance(at, texel_way(side, x, y), grid))
        .collect()
}

/// A probe's four levels from its sharpest.
pub(super) fn levels(sharpest: Vec<[f32; 3]>) -> Vec<Vec<[f32; 3]>> {
    let second = halved(&sharpest, level_side(0));
    let mut source = second.clone();
    let mut side = level_side(1);
    while side > SOURCE {
        source = halved(&source, side);
        side /= 2;
    }
    let mut out = vec![sharpest, second];
    for level in 2..REFLECTION_LEVELS {
        let alpha = {
            let rough = level as f32 / 3.0;
            rough * rough
        };
        out.push(blurred(&source, level_side(level), alpha));
    }
    out
}

/// A level of `side` texels a side made half as many each way by averaging two by two.
fn halved(texels: &[[f32; 3]], side: usize) -> Vec<[f32; 3]> {
    let half = side / 2;
    (0..half * half)
        .map(|i| {
            let (x, y) = (2 * (i % half), 2 * (i / half));
            let at = |dx: usize, dy: usize| texels[x + dx + side * (y + dy)];
            [0, 1, 2].map(|c| (at(0, 0)[c] + at(1, 0)[c] + at(0, 1)[c] + at(1, 1)[c]) * 0.25)
        })
        .collect()
}

/// A level of `side` texels a side, each the light of `source` (`SOURCE` a side) weighed by
/// the GGX lobe of `alpha` round the texel's way, times the cosine.
fn blurred(source: &[[f32; 3]], side: usize, alpha: f32) -> Vec<[f32; 3]> {
    let ways: Vec<[f32; 3]> =
        (0..SOURCE * SOURCE).map(|i| texel_way(SOURCE, i % SOURCE, i / SOURCE)).collect();
    let a2 = alpha * alpha;
    (0..side * side)
        .map(|i| {
            let n = texel_way(side, i % side, i / side);
            let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
            for (way, light) in ways.iter().zip(source) {
                let c = dot(n, *way);
                if c <= 0.0 {
                    continue;
                }
                let d = c * c * (a2 - 1.0) + 1.0;
                let w = a2 / (d * d) * c;
                (0..3).for_each(|k| sum[k] += light[k] * w);
                weight += w;
            }
            sum.map(|v| v / weight.max(1e-12))
        })
        .collect()
}

/// The probes at `places`, traced through `tracer`'s scene and lit by `grid`, on `threads`
/// threads: each probe's rows of its sharpest level shared out among them, so the probes
/// are the same bytes on any number.
pub(super) fn capture(
    tracer: &Tracer<'_>,
    grid: &Baked,
    places: &[Place],
    threads: usize,
) -> Vec<Reflection> {
    let side = level_side(0);
    places
        .iter()
        .map(|&(at, from, to)| {
            let threads = threads.clamp(1, side);
            let per = side.div_ceil(threads);
            let mut texels = Vec::with_capacity(side * side);
            std::thread::scope(|scope| {
                let parts: Vec<_> = (0..threads)
                    .map(|t| {
                        let rows = (t * per).min(side)..((t + 1) * per).min(side);
                        scope.spawn(move || sharpest(tracer, at, grid, rows))
                    })
                    .collect();
                for part in parts {
                    texels.extend(part.join().unwrap_or_default());
                }
            });
            Reflection { at, from, to, levels: levels(texels) }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The blurriest levels of a probe lit the same every way are that light, and the
    /// sharper keep a bright spot where the blurrier spread it.
    #[test]
    fn a_probe_s_levels_blur_what_it_sees_and_keep_its_light() {
        let side = level_side(0);
        let even = levels(vec![[0.5, 0.25, 1.0]; side * side]);
        assert_eq!(even.len(), REFLECTION_LEVELS);
        for level in &even {
            assert!(
                level.iter().all(|t| (t[0] - 0.5).abs() < 1e-4 && (t[2] - 1.0).abs() < 1e-4),
                "{:?}",
                level[0]
            );
        }
        let spot: Vec<[f32; 3]> = (0..side * side)
            .map(|i| if texel_way(side, i % side, i / side)[1] > 0.95 { [10.0; 3] } else { [0.0; 3] })
            .collect();
        let blurred = levels(spot);
        let up = |level: usize| {
            let s = level_side(level);
            let p = frost_gfx::fold([0.0, 1.0, 0.0]).map(|v| ((v * s as f32) as usize).min(s - 1));
            blurred[level][p[0] + s * p[1]][0]
        };
        assert!(up(1) > up(2) && up(2) > up(3) && up(3) > 0.0, "{} {} {}", up(1), up(2), up(3));
    }

    /// Automatic probes: one in each denser box, and cells of the rest overlapping by their
    /// fade, eight at most.
    #[test]
    fn automatic_probes_take_the_boxes_then_cells_of_the_grid() {
        let boxes = [([0.0; 3], [4.0, 3.0, 4.0], 0.5)];
        let placed = places(&Reflections::Auto, ([-20.0, 0.0, -10.0], [20.0, 6.0, 10.0]), &boxes);
        // A box, then 40 by 20 metres in cells of 8 thinned to the seven left: 2 by 3.
        assert_eq!(placed.len(), 7);
        assert_eq!(placed[0], ([2.0, 1.5, 2.0], [0.0; 3], [4.0, 3.0, 4.0]));
        let (_, l, h) = placed[1];
        assert!(l[0] < -20.0 && h[1] == 6.0, "{l:?} {h:?}");
        assert!(places(&Reflections::None, ([0.0; 3], [1.0; 3]), &[]).is_empty());
    }
}
