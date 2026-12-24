//! Twin of shaders/fog_light.wgsl: the light lamps give the fog before a point, by the same
//! closed form (which that file explains).
use super::{dot, View3, LIGHTS};
use crate::PointLight;

/// How large a lamp is, a share of its range (`FOG_LAMP_SIZE`).
const LAMP_SIZE: f32 = 0.015625;

/// The light one lamp gives the fog between the eye and a point ([`fog_lights`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogLit {
    /// Which lamp: its place among [`super::Terms::lights`].
    pub lamp: usize,
    /// The light, linear, as the pass adds it to the pixel.
    pub light: [f32; 3],
    /// How far along the ray it has its middle.
    pub away: f32,
}

/// What each of the view's lamps that gives any ([`PointLight::fog`]) gives the fog between the
/// eye and `world`: the strongest in their order, then those past them.
pub fn fog_lights(view: &View3, world: [f32; 3]) -> Vec<FogLit> {
    let ray = Ray::to(view, world);
    let strongest = view.lights.iter().take(view.count.min(LIGHTS as u32) as usize).enumerate();
    #[cfg(feature = "3d")]
    let more = view.more.iter().take(crate::MORE_LIGHTS).enumerate().map(|(j, (_, lamp))| (LIGHTS + j, lamp));
    #[cfg(not(feature = "3d"))]
    let more = std::iter::empty();
    let mut lit: Vec<FogLit> =
        strongest.chain(more).filter_map(|(at, lamp)| ray.lamp(view, at, lamp)).collect();
    // A physical sky's air, taken once: where all their light has its middle.
    let whole: f32 = lit.iter().map(|lit| bright(lit.light)).sum();
    if let Some(data) = view.atmosphere.as_ref().filter(|_| whole > 0.0) {
        let middle = lit.iter().map(|lit| bright(lit.light) * lit.away).sum::<f32>() / whole;
        let through = data.transmission(ray.way.map(|n| n * middle));
        for lit in &mut lit {
            (0..3).for_each(|c| lit.light[c] *= through[c]);
        }
    }
    lit
}

fn bright(light: [f32; 3]) -> f32 {
    dot(light, [0.2126, 0.7152, 0.0722])
}

/// A ray through the fog: where it starts, the way it goes, and from how far along it to how
/// far.
struct Ray {
    start: [f32; 3],
    way: [f32; 3],
    ends: [f32; 2],
}

impl Ray {
    /// `fog_ray`: the view's to `world`.
    fn to(view: &View3, world: [f32; 3]) -> Self {
        let row = |r: usize| [0, 1, 2, 3].map(|c| view.clip[c * 4 + r]);
        let (w, z) = (row(3), row(2));
        let past = [0, 1, 2].map(|k| w[k] - z[k]);
        let flat = w[..3] == [0.0; 3];
        let off = [0, 1, 2].map(|k| world[k] - view.eye[k]);
        let ahead = if flat { past } else { off };
        let long = dot(ahead, ahead).sqrt().max(0.000001);
        let way = ahead.map(|n| n / long);
        let far = dot(off, way);
        let start = [0, 1, 2].map(|k| world[k] - way[k] * far);
        let near = -(dot(past, start) + w[3] - z[3]) / dot(past, way).max(0.000001);
        let fog = view.ground_fog.filter(|_| view.sky.is_some()).map_or(0.0, |[_, _, start]| start);
        Self { start, way, ends: [near.max(fog), far] }
    }

    /// `fog_sends`: what the fog `s` along the ray sends on, and lets through to its beginning.
    fn sends(&self, view: &View3, s: f32) -> f32 {
        let begin = self.ends[0];
        if let Some(fog) = view.fog.filter(|fog| view.sky.is_none() && fog[3].is_finite() && fog[3] > 0.0) {
            let thick = fog[3] * fog[3];
            return 0.5 * thick * s * (thick * (begin * begin - s * s)).exp();
        }
        let Some([thick, height, _]) = view.ground_fog.filter(|_| view.sky.is_some()) else { return 0.0 };
        let height = height.max(0.01);
        let at = |s: f32| thick * (-(self.start[1] + self.way[1] * s) / height).min(80.0).exp();
        let (first, here) = (at(begin), at(s));
        let rise = self.way[1] / height;
        let depth =
            if (rise * (s - begin)).abs() > 0.0001 { (first - here) / rise } else { first * (s - begin) };
        let mut sent = 0.25 * here * (-depth.min(80.0)).exp();
        if let Some([start, end]) = view.haze.filter(|_| view.atmosphere.is_none()) {
            let t = ((s - start) / (end - start).max(0.0001)).clamp(0.0, 1.0);
            sent *= 1.0 - t * t * (3.0 - 2.0 * t);
        }
        sent
    }

    /// `lamp_in_fog`, before a physical sky's air: what `lamp`, the view's `at`th, gives the
    /// fog along the ray; None for nothing.
    fn lamp(&self, view: &View3, at: usize, lamp: &PointLight) -> Option<FogLit> {
        let range = lamp.range;
        let to = [0, 1, 2].map(|k| lamp.at[k] - self.start[k]);
        let along = dot(to, self.way);
        let off = [0, 1, 2].map(|k| self.way[k] * along - to[k]);
        let h2 = dot(off, off).max(range * range * 0.000001);
        let near2 = h2 + range * range * LAMP_SIZE * LAMP_SIZE;
        let short = range * range - near2;
        if lamp.fog <= 0.0 || short <= 0.0 {
            return None;
        }
        let half = short.sqrt();
        let mut part = [(self.ends[0] - along).max(-half), (self.ends[1] - along).min(half)];
        let given = match lamp.cone {
            None => (part[0] < part[1]).then(|| lamp_sum(part, near2, range))?,
            Some((aim, inner, outer)) => {
                let (ahead, turn) = (dot(off, aim), dot(self.way, aim));
                if outer > 0.0 {
                    part = in_cone(part, h2, ahead, turn, outer);
                }
                (part[0] < part[1]).then(|| {
                    cone_sum(part, near2, range, |s| {
                        let facing = (ahead + turn * s) / (h2 + s * s).sqrt();
                        let t = ((facing - outer) / (inner - outer)).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    })
                })?
            }
        };
        if given[0] <= 0.0 {
            return None;
        }
        let away = along + (given[1] / given[0]).clamp(part[0], part[1]);
        let sent = self.sends(view, away) * given[0] * 0.1 * range * range * lamp.fog;
        Some(FogLit { lamp: at, light: lamp.color.map(|c| c * sent), away })
    }
}

/// `fog_lamp_sum`: the sum of (1 - distance / range)^2 / distance^2 along the ray, and its
/// moment.
fn lamp_sum([a, b]: [f32; 2], near2: f32, range: f32) -> [f32; 2] {
    let (near, da, db) = (near2.sqrt(), (near2 + a * a).sqrt(), (near2 + b * b).sqrt());
    let whole = |s: f32, d: f32| if s > 0.0 { s + d } else { near2 / (d - s) };
    let bent = 2.0 * (whole(b, db) / whole(a, da)).ln() - (b - a) / range;
    let sum = (near * (b - a)).atan2(near2 + a * b) / near - bent / range;
    let moment = (db / da).ln() - (db - da) * (2.0 - 0.5 * (da + db) / range) / range;
    [sum, moment]
}

/// The same within a spot's cone, `cone` saying how much of it is at `s` along the ray: the six
/// places `lamp_in_fog` takes.
fn cone_sum([a, b]: [f32; 2], near2: f32, range: f32, cone: impl Fn(f32) -> f32) -> [f32; 2] {
    let near = near2.sqrt();
    let (first, last) = ((a / near).atan(), (b / near).atan());
    let reach = 0.5 * (last - first);
    let mut given = [0.0; 2];
    for (place, counts) in [(0.2386192, 0.4679139), (0.6612094, 0.3607616), (0.9324695, 0.1713245)] {
        for reach_to in [-reach, reach] {
            let s = near * (0.5 * (first + last) + reach_to * place).tan();
            let fade = (1.0 - (near2 + s * s).sqrt() / range).max(0.0);
            let arrives = fade * fade * cone(s) * counts * reach / near;
            given = [given[0] + arrives, given[1] + arrives * s];
        }
    }
    given
}

/// `fog_in_cone`: the part of `ends` inside a spot's cone.
fn in_cone(ends: [f32; 2], h2: f32, off: f32, turn: f32, outer: f32) -> [f32; 2] {
    const NONE: [f32; 2] = [1.0, 0.0];
    let slant = turn * turn - outer * outer;
    let steep = if slant.abs() < 0.000001 { 0.000001 } else { slant };
    let inside = off * off + h2 * steep;
    if inside <= 0.0 {
        return NONE;
    }
    let root = outer * inside.sqrt();
    let sum = -off * turn - if off * turn >= 0.0 { root } else { -root };
    let (one, two) = (sum / steep, (off * off - outer * outer * h2) / sum);
    let (low, high) = (one.min(two), one.max(two));
    if steep < 0.0 {
        let ahead = off + turn * 0.5 * (low + high) > 0.0;
        return if ahead { [ends[0].max(low), ends[1].min(high)] } else { NONE };
    }
    if turn > 0.0 {
        [ends[0].max(high), ends[1]]
    } else {
        [ends[0], ends[1].min(low)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SkyView;

    const NEAR: f32 = 0.1;

    /// An eye at `eye` looking along -z, 90 degrees, depth reversed from `NEAR` with no end.
    fn view(eye: [f32; 3], lamp: PointLight) -> View3 {
        let [x, y, z] = eye;
        let clip = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 0., -1., -x, -y, NEAR, z];
        let mut view = View3 { clip, eye, count: 1, ..View3::default() };
        view.lights[0] = lamp;
        view
    }

    /// Under a sky whose ground fog is `thick`, thinning by e each `height`, from `start` on.
    fn misty(view: View3, thick: f32, height: f32, start: f32) -> View3 {
        View3 { sky: Some(SkyView::default()), ground_fog: Some([thick, height, start]), ..view }
    }

    /// The light the view's one lamp gives the fog before `world`, summed the slow way: a step
    /// at a time from `begin` along the ray, finer the nearer the lamp, each place's light by
    /// how thick the fog is there (`thick`) and by all the fog before it.
    fn slow(view: &View3, world: [f32; 3], begin: f64, thick: impl Fn([f64; 3], f64) -> f64) -> f64 {
        const STEPS: usize = 40_000;
        let lamp = view.lights[0];
        let (eye, world) = (view.eye.map(f64::from), world.map(f64::from));
        let off = [0, 1, 2].map(|k| world[k] - eye[k]);
        let far = off.iter().map(|n| n * n).sum::<f64>().sqrt();
        if far <= begin {
            return 0.0;
        }
        let (range, size) = (f64::from(lamp.range), f64::from(lamp.range * LAMP_SIZE));
        let along = (0..3).map(|k| (f64::from(lamp.at[k]) - eye[k]) * off[k] / far).sum::<f64>();
        // The steps are even in this, which changes the most where the light does.
        let place = |t: f64| along + size * t.sinh();
        let ends = [begin, far].map(|s| ((s - along) / size).asinh());
        let (mut sum, mut depth, mut last) = (0.0, 0.0, begin);
        for i in 0..STEPS {
            let at = |part: f64| place(ends[0] + (ends[1] - ends[0]) * (i as f64 + part) / STEPS as f64);
            let (s, step) = (at(0.5), at(1.0) - last);
            last += step;
            let p = [0, 1, 2].map(|k| eye[k] + off[k] * s / far);
            let from = [0, 1, 2].map(|k| p[k] - f64::from(lamp.at[k]));
            let distance = from.iter().map(|n| n * n).sum::<f64>().sqrt();
            let large = distance.hypot(size);
            let gives = 0.1 * range * range * ((1.0 - large / range).max(0.0) / large).powi(2);
            let cone = lamp.cone.map_or(1.0, |(aim, inner, outer)| {
                let facing = (0..3).map(|k| from[k] * f64::from(aim[k])).sum::<f64>() / distance;
                let t = (facing - f64::from(outer)) / f64::from(inner - outer);
                let t = t.clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            });
            let here = thick(p, s) * step;
            sum += gives * cone * here / 4.0 * (-(depth + here / 2.0)).exp();
            depth += here;
        }
        sum * f64::from(lamp.color[0] * lamp.fog)
    }

    fn quick(view: &View3, world: [f32; 3]) -> f64 {
        fog_lights(view, world).iter().map(|lit| f64::from(lit.light[0])).sum()
    }

    /// Numbers from 0 to 1, the same every run.
    fn draws() -> impl FnMut(f32, f32) -> f32 {
        let mut state = 7u64;
        move |low, high| {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            low + (high - low) * (state >> 40) as f32 / (1u64 << 24) as f32
        }
    }

    /// Two hundred lamps before an eye at (0, 2, 0) and a point past, beside or before each.
    fn scenes(cone: bool) -> Vec<(PointLight, [f32; 3])> {
        let mut draw = draws();
        (0..200)
            .map(|_| {
                let at = [draw(-6.0, 6.0), draw(0.5, 6.0), draw(-25.0, -4.0)];
                let range = draw(3.0, 10.0);
                let aim = [draw(-1.0, 1.0), draw(-1.0, 1.0), draw(-1.0, 1.0)];
                let long = dot(aim, aim).sqrt().max(0.1);
                let outer = draw(8.0, 70.0).to_radians();
                let cone =
                    cone.then_some((aim.map(|n| n / long), (outer * draw(0.2, 0.9)).cos(), outer.cos()));
                let lamp = PointLight { at, range, color: [2.0; 3], cone, fog: 1.5 };
                // Towards a place within its reach, and on to some way past or short of it.
                let through = at.map(|n| n + draw(-0.8, 0.8) * range);
                let on = draw(0.7, 2.0);
                let eye = [0.0, 2.0, 0.0];
                (lamp, [0, 1, 2].map(|k| eye[k] + (through[k] - eye[k]) * on))
            })
            .filter(|(_, world)| world[2] < -1.0)
            .collect()
    }

    /// The farthest the closed form is off its slow sum over `scenes`, each as a share of its
    /// own light, those left out that give less than a five hundredth of the brightest.
    fn worst(
        cone: bool,
        fogged: impl Fn(View3) -> View3,
        begin: f64,
        thick: impl Fn([f64; 3], f64) -> f64,
    ) -> f64 {
        let mut sums = Vec::new();
        for (lamp, world) in scenes(cone) {
            let view = fogged(view([0.0, 2.0, 0.0], lamp));
            // From the near plane, along this ray.
            let ray = Ray::to(&view, world);
            let begin = begin.max(f64::from(NEAR / -ray.way[2]));
            assert!((f64::from(ray.ends[0]) - begin).abs() < 1e-3, "{:?} against {begin}", ray.ends);
            sums.push((slow(&view, world, begin, &thick), quick(&view, world)));
        }
        let brightest = sums.iter().map(|(sum, _)| *sum).fold(0.0, f64::max);
        sums.retain(|(sum, _)| *sum > brightest / 500.0);
        assert!(sums.len() > 20, "{} give any light to speak of", sums.len());
        sums.iter().map(|(sum, found)| (found / sum - 1.0).abs()).fold(0.0, f64::max)
    }

    #[test]
    fn a_lamps_light_in_the_fog_is_its_slow_sum_along_the_ray() {
        // Even fog; fog that thins by e each 12 up; the same met from 8 on.
        let even = worst(false, |view| misty(view, 0.02, 1e6, 0.0), 0.0, |_, _| 0.02);
        assert!(even < 0.003, "{even}");
        let thinning = |p: [f64; 3], _: f64| 0.05 * (-p[1] / 12.0).exp();
        let high = worst(false, |view| misty(view, 0.05, 12.0, 0.0), 0.0, thinning);
        assert!(high < 0.03, "{high}");
        let later = worst(false, |view| misty(view, 0.05, 12.0, 8.0), 8.0, thinning);
        assert!(later < 0.015, "{later}");
        // The `Fog` part's: exp(-(0.04 * distance)^2), so 2 * 0.04^2 * distance thick.
        let part = |view: View3| View3 { fog: Some([0.1, 0.2, 0.3, 0.04]), ..view };
        let deeper = worst(false, part, 0.0, |_, s| 2.0 * 0.04 * 0.04 * s);
        assert!(deeper < 0.04, "{deeper}");
    }

    #[test]
    fn a_spots_light_in_the_fog_is_its_slow_sum_within_its_cone() {
        let even = worst(true, |view| misty(view, 0.02, 1e6, 0.0), 0.0, |_, _| 0.02);
        assert!(even < 0.025, "{even}");
        let thinning = |p: [f64; 3], _: f64| 0.05 * (-p[1] / 12.0).exp();
        let high = worst(true, |view| misty(view, 0.05, 12.0, 0.0), 0.0, thinning);
        assert!(high < 0.025, "{high}");
    }

    #[test]
    fn a_lamp_gives_the_fog_nothing_it_does_not_ask_for_or_reach() {
        let lamp = PointLight { at: [0.0, 2.0, -10.0], range: 4.0, color: [1.0; 3], cone: None, fog: 1.0 };
        let lit = |lamp, world| quick(&misty(view([0.0, 2.0, 0.0], lamp), 0.05, 20.0, 0.0), world);
        let behind = [0.0, 2.0, -20.0];
        assert!(lit(lamp, behind) > 0.0);
        assert_eq!(lit(PointLight { fog: 0.0, ..lamp }, behind), 0.0, "it does not ask");
        assert_eq!(lit(lamp, [0.0, 2.0, -5.0]), 0.0, "a surface before its reach");
        assert_eq!(lit(lamp, [15.0, 2.0, -20.0]), 0.0, "beside it");
        assert_eq!(quick(&view([0.0, 2.0, 0.0], lamp), behind), 0.0, "no fog to light");
        // Twice what it asks is twice the light, and half as much comes from half its reach.
        let (once, twice) = (lit(lamp, behind), lit(PointLight { fog: 2.0, ..lamp }, behind));
        assert!((twice / once - 2.0).abs() < 1e-5);
        let half = lit(lamp, [0.0, 2.0, -10.0]) / once;
        assert!((0.45..0.6).contains(&half), "{half}");
    }

    /// In a flat mirror's view the ray begins at the mirror: the fog before it is the eye's own
    /// ray's, which the part the mirror is on has already.
    #[cfg(feature = "mirror")]
    #[test]
    fn a_mirrors_ray_is_lit_from_the_mirror_on() {
        let lamp = PointLight { at: [0.0, 1.0, -6.0], range: 8.0, color: [1.0; 3], cone: None, fog: 1.0 };
        let mut seen = view([0.0, 2.0, 0.0], lamp);
        // Looking down a little, or the eye sees no mirror: its y row and w row tipped.
        seen.clip = [1., 0., 0., 0., 0., 0.9, 0., -0.3, 0., -0.3, 0., -0.9, 0., -1.8, NEAR, 0.6];
        let mirrored = crate::mirror::view(&misty(seen, 0.03, 1e6, 0.0), 0.0);
        assert_eq!(mirrored.eye, [0.0, -2.0, 0.0]);
        let world = [0.5, 2.0, -8.0];
        let ray = Ray::to(&mirrored, world);
        let begin = f64::from(ray.ends[0]);
        assert!((begin - f64::from(ray.ends[1]) / 2.0).abs() < 1e-3, "half way: the plane at 0 {begin}");
        let sum = slow(&mirrored, world, begin, |_, _| 0.03);
        assert!((quick(&mirrored, world) / sum - 1.0).abs() < 0.005);
    }

    /// With no perspective every ray goes the way the eye looks, from beside it.
    #[test]
    fn a_ray_with_no_perspective_starts_beside_the_eye() {
        let lamp = PointLight { at: [3.0, 2.0, -6.0], range: 4.0, color: [1.0; 3], cone: None, fog: 1.0 };
        let mut flat = misty(view([0.0, 2.0, 0.0], lamp), 0.02, 1e6, 0.0);
        // Ten units across and down, depth from 0.1 to 50 reversed.
        let deep = 1.0 / 49.9;
        flat.clip = [0.2, 0., 0., 0., 0., 0.2, 0., 0., 0., 0., deep, 0., 0., -0.4, 50.0 * deep, 1.];
        let ray = Ray::to(&flat, [3.0, 2.5, -9.0]);
        assert_eq!((ray.way, ray.ends[1]), ([0.0, 0.0, -1.0], 9.0));
        assert_eq!(ray.start, [3.0, 2.5, 0.0]);
        assert!((ray.ends[0] - NEAR).abs() < 1e-4, "{:?}", ray.ends);
        // As an eye standing there would see it.
        let straight = misty(view([3.0, 2.5, 0.0], lamp), 0.02, 1e6, 0.0);
        let (found, other) = (quick(&flat, [3.0, 2.5, -9.0]), quick(&straight, [3.0, 2.5, -9.0]));
        assert!((found / other - 1.0).abs() < 1e-3, "{found} against {other}");
    }
}
