//! The bake: light bounced round a scene's still meshes, worked out once on the CPU into a
//! grid of probes ([`frost_gfx::Baked`]) that the lit pass reads in place of the light that
//! is everywhere (`[render.baked]`; docs/guide/guides/3d-rendering.md, Baked light).
//!
//! From each probe, rays go every way: one that leaves the scene brings the light that is
//! everywhere and the sky's, one that meets a surface brings what that surface gives back of
//! the sun and the lights that reach it there (shadow rays to each, by the engine's own
//! falloff and cone) and of the grid baked one pass before, and its own glow. Each pass is
//! one more bounce. What a probe gathers is kept as irradiance in first-order spherical
//! harmonics. A probe whose rays mostly meet the backs of faces is inside a wall: it is
//! marked closed and given the mean of its open neighbours.
//!
//! The same scene gives the same bytes on every machine and any number of threads: each
//! probe is worked out alone, its rays in one order; the directions are one fixed spiral
//! for every probe (its turns `frost_core::quat`'s, whose sines are `libm`'s), so what noise
//! the rays leave is the same at every probe and draws no blotches; only `f32` and `f64`
//! arithmetic follows, which Rust never fuses.

mod bvh;
mod card;
mod glow;
mod land;
mod live;
mod reflect;
mod round;
mod scene;
mod seen;
mod stands;
mod trace;

pub use card::Instance;
pub use land::Land;
pub use live::{Lighting, Live, Moved, Pace};
pub use round::{Round, Seen};
pub(crate) use scene::Light;
pub use scene::{plain_surface, stands_still, Part};
pub use stands::{Outdoors, Placed, Shape};
pub use trace::bake;

/// The code a bake is made by, its tests left out (`code`): in its cache key, so a bake made
/// by other code is not taken, and a change to a test bakes nothing again.
const CODE: [&str; 10] = [
    include_str!("mod.rs"),
    include_str!("bvh.rs"),
    include_str!("glow.rs"),
    include_str!("trace.rs"),
    include_str!("seen.rs"),
    include_str!("reflect.rs"),
    include_str!("scene.rs"),
    include_str!("../../../frost_gfx/src/baked.rs"),
    include_str!("../../../frost_gfx/src/reflection.rs"),
    include_str!("../../../frost_gfx/src/visibility.rs"),
];

/// The bake's code with each file's tests left out: what comes before its `#[cfg(test)]`.
pub fn code() -> String {
    CODE.iter().map(|file| without_tests(file)).collect()
}

/// A source file's text up to its tests: a line that is `#[cfg(test)]` alone.
pub fn without_tests(file: &str) -> &str {
    file.split("\n#[cfg(test)]\n").next().unwrap_or(file)
}

/// A surface of the scene: what it gives back and what it gives of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    /// Its colour in linear light: the part of the light that reaches it that it gives back.
    pub albedo: [f32; 3],
    /// Its own light, in linear light, as the lit pass adds it (`glow`).
    pub glow: [f32; 3],
    /// Lit on both sides: a ray at its back has not gone inside anything.
    pub double_sided: bool,
}

/// The scene a bake sees: the still meshes' triangles in the world, three corners each, with
/// the surface each is; and its light.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// Every triangle's corners, in the world.
    pub triangles: Vec<[[f32; 3]; 3]>,
    /// Each triangle's surface, by its place in `surfaces`.
    pub surface_of: Vec<u32>,
    /// Each triangle's corners' places in its pictures (0, 0 where its model has none): what
    /// its own colour and glow are read at, where a picture paints many things at once.
    pub uvs: Vec<[[f32; 2]; 3]>,
    /// The surfaces.
    pub surfaces: Vec<Surface>,
    /// The light that is everywhere (`View3::ambient`): what a ray that leaves the scene brings.
    pub ambient: [f32; 3],
    /// The way the sun shines and its colour times its energy; colour 0 for none.
    pub sun: ([f32; 3], [f32; 3]),
    /// Every point and spot light, as the lit pass has them.
    pub lights: Vec<frost_gfx::PointLight>,
    /// A physical or pictured sky, whose light a ray that leaves the scene brings too.
    pub sky: Option<std::sync::Arc<frost_gfx::SkyData>>,
    /// The ground and what its scatters place on it, beside the still meshes; None in a world
    /// with neither.
    pub outdoors: Option<std::sync::Arc<Outdoors>>,
}

/// How far short of `lamp` a ray towards it stops: where the lamp's drawn shadow begins, so
/// what is drawn round a lamp shuts in no more of the light it bounces than of the light it
/// gives in the picture (the card's tracer is handed the number, `card.rs`).
fn short_of(lamp: &frost_gfx::PointLight) -> f32 {
    (frost_gfx::PointLight::shadow_from(lamp.range) as f32).max(trace::LIFT * 2.0)
}

/// How a bake is made (`[render.baked]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Metres between probes.
    pub spacing: f32,
    /// Rays from each probe.
    pub rays: u32,
    /// Points drawn on the glowing surfaces from each probe, each probe its own (a
    /// scramble of one sequence by the probe's place in the list of probes).
    pub glows: u32,
    /// How many times light bounces: one pass a bounce.
    pub bounces: u32,
    /// The box the grid fills, low and high corners; None: round the still meshes.
    pub bounds: Option<([f32; 3], [f32; 3])>,
    /// Denser grids in boxes inside it, where the camera goes: low and high corners and
    /// spacing each, at most [`frost_gfx::BAKED_BOXES`].
    pub boxes: Vec<([f32; 3], [f32; 3], f32)>,
    /// Its reflection probes (`[render.baked] reflections`).
    pub reflections: Reflections,
    /// Each probe keeps what it sees, so light does not leak through thin walls
    /// (`[render.baked] visibility`; `frost_gfx`'s `visibility.rs`).
    pub visibility: bool,
}

/// Where a bake's reflection probes are (`reflect.rs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Reflections {
    /// None.
    #[default]
    None,
    /// One in each denser box and a few across the grid's box (`reflect::auto`).
    Auto,
    /// Each where it gathers its light and the box it answers for, low and high corners.
    Placed(Vec<Place>),
}

/// Where a reflection probe gathers its light, and its box's low and high corners.
pub type Place = ([f32; 3], [f32; 3], [f32; 3]);

impl Default for Settings {
    fn default() -> Self {
        Self {
            spacing: 1.0,
            rays: 256,
            glows: 256,
            bounces: 3,
            bounds: None,
            boxes: Vec::new(),
            reflections: Reflections::None,
            visibility: false,
        }
    }
}

impl Settings {
    /// The text a bake's cache key is made from: every setting, one a line.
    pub fn key_text(&self) -> String {
        let bounds = self.bounds.map_or("auto".to_owned(), |(l, h)| format!("{l:?} {h:?}"));
        let boxes: String = self.boxes.iter().map(|(l, h, s)| format!("box {l:?} {h:?} {s}\n")).collect();
        // A bake with no reflection probe has the key it had before there were any.
        let reflections = match &self.reflections {
            Reflections::None => String::new(),
            other => format!("reflections {other:?}\n"),
        };
        let visibility = if self.visibility { "visibility\n" } else { "" };
        format!(
            "bake {}\ncode {}\nspacing {}\nrays {}\nglows {}\nbounces {}\nbounds {bounds}\n{boxes}{reflections}{visibility}",
            trace::VERSION,
            frost_assets::sha256::sha256(code().as_bytes()),
            self.spacing,
            self.rays,
            self.glows,
            self.bounces
        )
    }
}

impl Scene {
    /// The bytes a bake's cache key hashes besides the settings: everything a bake reads.
    pub fn key_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.triangles.len() * 40 + 64);
        let mut put = |values: &[f32]| values.iter().for_each(|v| out.extend(v.to_bits().to_le_bytes()));
        self.triangles.iter().flatten().for_each(|corner| put(corner));
        self.surface_of.iter().for_each(|s| put(&[f32::from_bits(*s)]));
        self.uvs.iter().flatten().for_each(|uv| put(uv));
        for surface in &self.surfaces {
            put(&surface.albedo);
            put(&surface.glow);
            put(&[if surface.double_sided { 1.0 } else { 0.0 }]);
        }
        put(&self.ambient);
        put(&self.sun.0);
        put(&self.sun.1);
        for light in &self.lights {
            put(&light.at);
            put(&[light.range]);
            put(&light.color);
            if let Some((aim, inner, outer)) = light.cone {
                put(&aim);
                put(&[inner, outer]);
            }
        }
        if let Some(sky) = &self.sky {
            sky.texels.iter().for_each(|texel| put(texel));
        }
        // What bakes a ground or a scatter is in the key only of a scene with one.
        if let Some(outdoors) = &self.outdoors {
            outdoors.words().iter().for_each(|word| put(&[f32::from_bits(*word)]));
            out.extend(
                [include_str!("land.rs"), include_str!("stands.rs")].map(without_tests).concat().bytes(),
            );
        }
        out
    }
}
