//! Reflection probes: what a point of the scene sees every way, kept for a box round it, so a
//! glossy surface in the box reflects the room it stands in rather than the open sky
//! (`[render.baked] reflections`; `shaders/baked.wgsl`'s `baked_reflected`). This file owns a
//! probe, the octahedral map its light is kept in, where its texels stand in the baked
//! light's texture, and the CPU twin of the shader's reader.
//!
//! A probe's light is kept at four levels of blur, one for each third of roughness: the
//! sharpest [`REFLECTION_SIDE`] texels a side, each next level half as many, all four side by
//! side in one slice of the baked light's 3D texture (after the grids, one slice a probe), so
//! the lit pass binds nothing new: WebGL2's sixteen slots are already full
//! (`gfx/slots.rs`). Each level is an octahedral map: the sphere folded onto a square, every
//! texel about the same solid angle, read by the card's own filter between its texels.
//!
//! A surface reads the probes whose boxes it stands in, the smallest box first, each over
//! what the ones before it left (`box_fade` in from each box's edge): so a probe in a room
//! answers there and the one for the street round it outside, mixed across the doorway by
//! how far in each point is. The way the surface reflects is followed to the probe's box
//! (box projection: Lagarde and Zanuttini, "Local Image-based Lighting With
//! Parallax-corrected Cubemap", SIGGRAPH 2012), so a reflection lies where the wall it shows
//! stands, not at infinity. Where no box holds a point the sky's reflection stays.

/// The most reflection probes one scene has.
pub const REFLECTIONS: usize = 8;
/// Texels a side of a probe's sharpest level.
pub const REFLECTION_SIDE: usize = 64;
/// Levels of blur a probe keeps: roughness 0, 1/3, 2/3 and 1.
pub const REFLECTION_LEVELS: usize = 4;
/// Where each level stands across its slice, in texels: side by side.
pub(crate) const LEVEL_AT: [usize; REFLECTION_LEVELS] = [0, 64, 96, 112];
/// The texels a probe's slice is wide: its four levels side by side.
pub(crate) const REFLECTION_WIDE: usize = 120;

/// The side of level `level`, in texels.
pub const fn level_side(level: usize) -> usize {
    REFLECTION_SIDE >> level
}

/// The way a texel of an octahedral map of side `side` stands for: its middle, unfolded.
pub fn texel_way(side: usize, x: usize, y: usize) -> [f32; 3] {
    let u = [x, y].map(|v| (v as f32 + 0.5) / side as f32);
    unfold(u)
}

/// The way `u` (0 to 1 each way) stands for on the octahedral map: the square unfolded onto
/// the octahedron, then made a unit vector.
pub fn unfold(u: [f32; 2]) -> [f32; 3] {
    let (x, z) = (u[0] * 2.0 - 1.0, u[1] * 2.0 - 1.0);
    let y = 1.0 - x.abs() - z.abs();
    let (x, z) = if y < 0.0 { ((1.0 - z.abs()) * x.signum(), (1.0 - x.abs()) * z.signum()) } else { (x, z) };
    let long = (x * x + y * y + z * z).sqrt();
    [x / long, y / long, z / long]
}

/// Where the way `d` (any length) lies on the octahedral map, 0 to 1 each way:
/// `baked.wgsl`'s `octahedral`.
pub fn fold(d: [f32; 3]) -> [f32; 2] {
    let sum = d[0].abs() + d[1].abs() + d[2].abs();
    let (mut x, mut z) = (d[0] / sum, d[2] / sum);
    if d[1] < 0.0 {
        let (ox, oz) = (x, z);
        x = (1.0 - oz.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        z = (1.0 - ox.abs()) * if oz >= 0.0 { 1.0 } else { -1.0 };
    }
    [x * 0.5 + 0.5, z * 0.5 + 0.5]
}

/// One reflection probe: where it sees from, the box it answers for, and the light it sees.
#[derive(Clone, Debug, PartialEq)]
pub struct Reflection {
    /// Where its light was gathered.
    pub at: [f32; 3],
    /// The box it answers for, low and high corners: what its reflections are followed to,
    /// and where a surface reads it.
    pub from: [f32; 3],
    /// See `from`.
    pub to: [f32; 3],
    /// Each level's texels, x fastest: the light that comes to `at` along each texel's way,
    /// linear, blurred as a surface of roughness `level / 3` sees it. Level `l` has
    /// `level_side(l)` squared.
    pub levels: Vec<Vec<[f32; 3]>>,
}

impl Reflection {
    /// Whether it has its four levels at their sizes and a box with room in it.
    pub(crate) fn sound(&self) -> bool {
        self.levels.len() == REFLECTION_LEVELS
            && self.levels.iter().enumerate().all(|(l, texels)| texels.len() == level_side(l) * level_side(l))
            && (0..3).all(|k| self.from[k] < self.to[k])
    }

    /// How far in from its box's edge a mix with what lies outside it reaches: a fifth of the
    /// box's shortest side, at most a metre.
    pub fn fade(&self) -> f32 {
        let short = (0..3).map(|k| self.to[k] - self.from[k]).fold(f32::MAX, f32::min);
        (short * 0.2).min(1.0)
    }

    /// The box's volume: the smaller answers first.
    pub(crate) fn volume(&self) -> f32 {
        (0..3).map(|k| self.to[k] - self.from[k]).product()
    }

    /// How much this probe counts at `world`: 1 a fade in from its box's edge, 0 outside.
    fn weight(&self, world: [f32; 3]) -> f32 {
        let fade = self.fade();
        (0..3)
            .map(|k| (world[k] - self.from[k]).min(self.to[k] - world[k]) / fade)
            .fold(1.0f32, f32::min)
            .clamp(0.0, 1.0)
    }

    /// The way a surface at `world` reflecting along `r` reads this probe: `r` followed to
    /// the box's wall, seen from `at`, turned back towards `r` as the surface is rougher.
    fn way(&self, world: [f32; 3], r: [f32; 3], rough: f32) -> [f32; 3] {
        let leave = (0..3)
            .map(|k| {
                let d = match r[k].abs() < 1e-6 {
                    true if r[k] >= 0.0 => 1e-6,
                    true => -1e-6,
                    false => r[k],
                };
                ((self.to[k] - world[k]) / d).max((self.from[k] - world[k]) / d)
            })
            .fold(f32::MAX, f32::min)
            .max(0.0);
        let hit = [0, 1, 2].map(|k| world[k] + r[k] * leave - self.at[k]);
        let long = (hit[0] * hit[0] + hit[1] * hit[1] + hit[2] * hit[2]).sqrt().max(1e-6);
        let blur = rough * rough;
        [0, 1, 2].map(|k| hit[k] / long + (r[k] - hit[k] / long) * blur)
    }

    /// Level `level` read along `d` as the card reads it: between its four nearest texels,
    /// held a half texel in from the level's edge.
    fn sample(&self, level: usize, d: [f32; 3]) -> [f32; 3] {
        let side = level_side(level);
        let u = fold(d);
        let p = u.map(|v| (v * side as f32 - 0.5).clamp(0.0, side as f32 - 1.0));
        let (x0, y0) = (p[0].floor() as usize, p[1].floor() as usize);
        let (fx, fy) = (p[0] - x0 as f32, p[1] - y0 as f32);
        let (x1, y1) = ((x0 + 1).min(side - 1), (y0 + 1).min(side - 1));
        let texels = &self.levels[level];
        let at = |x: usize, y: usize| texels[x + side * y];
        [0, 1, 2].map(|c| {
            let top = at(x0, y0)[c] + (at(x1, y0)[c] - at(x0, y0)[c]) * fx;
            let bottom = at(x0, y1)[c] + (at(x1, y1)[c] - at(x0, y1)[c]) * fx;
            top + (bottom - top) * fy
        })
    }

    /// The light this probe shows a surface of roughness `rough` reflecting along `r` at
    /// `world`: its two levels round `rough * 3`, mixed.
    fn shown(&self, world: [f32; 3], r: [f32; 3], rough: f32) -> [f32; 3] {
        let d = self.way(world, r, rough);
        let level = (rough.clamp(0.0, 1.0) * 3.0).min(3.0);
        let low = level.floor() as usize;
        let high = (low + 1).min(REFLECTION_LEVELS - 1);
        let (a, b) = (self.sample(low, d), self.sample(high, d));
        let f = level - low as f32;
        [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * f)
    }
}

/// What the probes show a surface at `world` of roughness `rough` reflecting along `r`
/// (`baked.wgsl`'s `baked_reflected`): the light (rgb) and how much of the reflection the
/// probes stand for (0 to 1). Each probe in turn, smallest box first, over what those before
/// it left.
pub fn reflected(probes: &[Reflection], world: [f32; 3], r: [f32; 3], rough: f32) -> ([f32; 3], f32) {
    let (mut sum, mut left) = ([0.0f32; 3], 1.0f32);
    for probe in probes {
        let w = probe.weight(world) * left;
        if w > 0.0 {
            let light = probe.shown(world, r, rough);
            (0..3).for_each(|c| sum[c] += light[c] * w);
            left -= w;
        }
    }
    (sum, 1.0 - left)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(at: [f32; 3], from: [f32; 3], to: [f32; 3], light: impl Fn([f32; 3]) -> [f32; 3]) -> Reflection {
        let levels = (0..REFLECTION_LEVELS)
            .map(|l| {
                let side = level_side(l);
                (0..side * side).map(|i| light(texel_way(side, i % side, i / side))).collect()
            })
            .collect();
        Reflection { at, from, to, levels }
    }

    #[test]
    fn a_way_folds_onto_the_map_and_back() {
        for d in
            [[0.0f32, 1.0, 0.0], [0.0, -1.0, 0.0], [0.6, 0.0, 0.8], [-0.3, -0.5, 0.81], [0.2, 0.9, -0.38]]
        {
            let long = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let d = d.map(|v| v / long);
            let back = unfold(fold(d));
            assert!((0..3).all(|k| (back[k] - d[k]).abs() < 1e-5), "{d:?} {back:?}");
        }
    }

    /// A probe lit red from +x and blue elsewhere: a mirror facing +x reads red, a rough one
    /// its blurred level, and a point outside the box reads nothing.
    #[test]
    fn a_surface_reads_the_probe_its_box_holds_along_its_reflection() {
        let red = |d: [f32; 3]| if d[0] > 0.5 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
        let p = probe([0.0; 3], [-4.0; 3], [4.0; 3], red);
        let (light, shown) = reflected(std::slice::from_ref(&p), [0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0);
        assert_eq!(shown, 1.0);
        assert!(light[0] > 0.99 && light[2] < 0.01, "{light:?}");
        let (_, outside) = reflected(std::slice::from_ref(&p), [5.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0);
        assert_eq!(outside, 0.0);
        // Four tenths of its fade (a metre) in from the edge: four tenths.
        let (_, edge) = reflected(std::slice::from_ref(&p), [3.6, 0.0, 0.0], [1.0, 0.0, 0.0], 0.0);
        assert!((edge - 0.4).abs() < 1e-4, "{edge}");
    }

    /// Box projection: from a point beside the probe, the way to a wall's spot is the way to
    /// it from the probe, not the way the surface reflects.
    #[test]
    fn a_reflection_is_followed_to_the_wall_of_the_box() {
        let p = probe([0.0; 3], [-2.0; 3], [2.0; 3], |d| [d[0].max(0.0), d[2].max(0.0), 0.0]);
        let d = p.way([1.0, 0.0, -1.0], [0.0, 0.0, 1.0], 0.0);
        // The ray meets the wall z = 2 at (1, 0, 2), seen from the probe.
        let want = [1.0 / 5f32.sqrt(), 0.0, 2.0 / 5f32.sqrt()];
        assert!((0..3).all(|k| (d[k] - want[k]).abs() < 1e-5), "{d:?}");
    }

    /// Smallest box first: inside both boxes the small one answers whole.
    #[test]
    fn the_smaller_box_answers_first() {
        let small = probe([0.0; 3], [-1.0; 3], [1.0; 3], |_| [1.0, 0.0, 0.0]);
        let large = probe([0.0; 3], [-8.0; 3], [8.0; 3], |_| [0.0, 1.0, 0.0]);
        let (light, shown) = reflected(&[small, large], [0.0; 3], [0.0, 1.0, 0.0], 0.5);
        assert_eq!(shown, 1.0);
        assert!(light[0] > 0.99 && light[1] < 0.01, "{light:?}");
    }

    /// The probes' reader is in the lit modules of a game with them alone, after a mirror's
    /// and the screen's readers, and each such module is valid.
    #[cfg(all(feature = "wgpu", feature = "mirror"))]
    #[test]
    fn a_lit_module_reads_the_probes_after_the_other_readers() {
        use crate::graph::Lit;
        use crate::raster::Mode;
        let valid = |wgsl: &str| {
            let module =
                naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{}", e.emit_to_string(wgsl)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            )
            .validate(&module)
            .expect("valid");
        };
        let baked = Mode { baked: true, ..Mode::default() };
        let module = |lit| crate::stage::specialize(crate::stage::module(&[], 0, true, lit), baked);
        for lit in [
            Lit::default(),
            Lit { ssr: true, ..Lit::default() },
            Lit { ssr: true, mirror: true, ..Lit::default() },
        ] {
            let wgsl = module(lit);
            assert_eq!(wgsl.matches(crate::stage::PROBES_READ).count(), 1);
            assert_eq!(wgsl.matches("var reflection_shown").count(), 1);
            let (probes, sun) = (wgsl.find(crate::stage::PROBES_READ), wgsl.find(crate::stage::SUN));
            assert!(probes.zip(sun).is_some_and(|(p, s)| p < s));
            if lit.ssr {
                assert!(wgsl.find(crate::ssr::READ) < probes, "the screen's reader first");
            }
            valid(&wgsl);
        }
    }
}
