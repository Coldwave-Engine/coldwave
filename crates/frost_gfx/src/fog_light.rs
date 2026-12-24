//! The light lamps give the fog ([`crate::PointLight::fog`]), added where a pixel's own fog is
//! worked out (`shaders/fog_light.wgsl` says how): so what is drawn see-through has the light
//! before it and what is behind it the rest, and a still, a film and a browser have the one
//! picture. No pass of its own reads the frame, and nothing is kept.
//!
//! Its text is in the modules of a game that asks for it alone
//! ([`crate::Raster::fog_lights`]), put there by the lines below; every other game's are the
//! text they were. A surface's fog, a speck's and an outline's end in it, the sky's pass adds
//! it over what is infinitely far, and a flat mirror's reader where the mirror shows nothing.

use crate::graph::{Graph, PassSpec, Work};
use crate::shipped::shipped;
use crate::stage::{once, FOG_LIGHT};

/// The two functions that work out a surface's fog (`shaders/fog.wgsl`), and the names they
/// keep behind the two of [`SURFACE`] that stand for them.
const FOGS: [(&str, &str); 2] = [("fn hazed(", "fn fog_hazed("), ("fn sky_fog(", "fn fog_aired(")];

/// A surface's fog with the lamps' light in it. Light that is added to what is behind it has
/// none of its own: it is before the same fog as that is.
const SURFACE: &str = shipped!(
    "
fn hazed(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let hazy = fog_hazed(colour, world);
    if added { return hazy; }
    return with_fog_light(hazy, lamps_in_fog(fog_ray(world), fog_cell(world)));
}
fn sky_fog(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let hazy = fog_aired(colour, world);
    if added { return hazy; }
    return hazy + lamps_in_fog(fog_ray(world), fog_cell(world));
}
"
);

/// The last field of the lights' tail (`shaders/lamps.wgsl`), and it with what follows it here
/// (`fog_cells.rs`): how much each lamp gives the fog, the strongest first, and the masks of
/// those a pixel asks.
const TAIL: (&str, &str) = (
    "slices: array<vec4<u32>, 32>,",
    "slices: array<vec4<u32>, 32>,\nfog: array<vec4<f32>, 36>,\nfog_depths: vec4<f32>,\nfog_strongest: array<vec4<u32>, 9>,\nfog_more: array<vec4<u32>, 66>,",
);

/// The sky's fragment (`sky.wgsl`), and the function it is behind [`SKY`], which stands for it.
const SKY_DRAWN: [(&str, &str); 2] = [
    ("@fragment\n", ""),
    ("fn sky_fragment(seen: Seen) -> @location(0) vec4<f32> {", "fn sky_drawn(seen: Seen) -> vec4<f32> {"),
];

/// The sky with the lamps' light over it, from fog that has no end; and with no sky, what the
/// frame is cleared to (`View3::background`).
const SKY: &str = shipped!(
    "
fn sky_ray(at: vec2<f32>) -> FogRay {
    // Two planes that hold all the ray: clip x and y less the pixel's own.
    let ahead = vec4<f32>(view.clip[0].w, view.clip[1].w, view.clip[2].w, view.clip[3].w);
    let across = vec4<f32>(view.clip[0].x, view.clip[1].x, view.clip[2].x, view.clip[3].x) - at.x * ahead;
    let up = vec4<f32>(view.clip[0].y, view.clip[1].y, view.clip[2].y, view.clip[3].y) - at.y * ahead;
    // Where the ray passes the eye: at it, or beside it with no perspective.
    let eye = vec4<f32>(view.eye.xyz, 1.0);
    let beside = across.xyz * (dot(across, eye) / dot(across.xyz, across.xyz)) + up.xyz * (dot(up, eye) / dot(up.xyz, up.xyz));
    var ray = fog_ray(eye.xyz - beside + normalize(cross(up.xyz, across.xyz)));
    ray.ends.y = FOG_NO_END;
    return ray;
}
@fragment
fn sky_fragment(seen: Seen) -> @location(0) vec4<f32> {
    let drawn = sky_drawn(seen).rgb;
    let cleared = select(view.sky[3].rgb, linear(view.sky[3].rgb), HDR);
    let ray = sky_ray(seen.at);
    let light = lamps_in_fog(ray, vec3<u32>(fog_cell(ray.start + ray.way).xy, FOG_ANYWHERE.z));
    return vec4<f32>(with_fog_light(select(cleared, drawn, view.sky[0].w > 0.5), light), 1.0);
}
"
);

/// Where a flat mirror's part reads it (`mirror.rs`), and with the lamps' light in what it shows.
#[cfg(feature = "mirror")]
const SHOWN: (&str, &str) = (
    "let shown = mirrored(world, n, rough);",
    "let shown = mirrored_in_fog(mirrored(world, n, rough), world);",
);

/// The fog a flat mirror shows where it shows no surface: along the ray on from the mirror.
#[cfg(feature = "mirror")]
const MIRRORED: &str = shipped!(
    "
fn mirrored_in_fog(shown: vec4<f32>, world: vec3<f32>) -> vec4<f32> {
    if shown.a < 0.0 || shown.a >= 1.0 { return shown; }
    let seen = fog_ray(world);
    let way = vec3<f32>(seen.way.x, -seen.way.y, seen.way.z);
    let ray = FogRay(world - way * seen.ends.y, way, vec2<f32>(max(seen.ends.x, seen.ends.y), FOG_NO_END));
    let light = lamps_in_fog(ray, FOG_ANYWHERE);
    // No more than an 8-bit mirror's own picture holds.
    return vec4<f32>(shown.rgb + select(min(light, vec3<f32>(1.0)), light, HDR) * (1.0 - shown.a), shown.a);
}
"
);

/// The lit module `wgsl`, as written or as carried, of a game whose lamps light its fog;
/// `many`: with the lights' tail in it already.
pub(crate) fn lit(wgsl: String, many: bool) -> String {
    let mut wgsl = FOGS.iter().fold(wgsl, |wgsl, (fog, kept)| once(&wgsl, fog, kept));
    if !many {
        wgsl = crate::stage::tailed(wgsl);
    }
    wgsl = once(&wgsl, TAIL.0, TAIL.1);
    #[cfg(feature = "mirror")]
    if wgsl.contains(SHOWN.0) {
        wgsl = once(&wgsl, SHOWN.0, SHOWN.1) + MIRRORED;
    }
    wgsl + FOG_LIGHT + SURFACE
}

/// The sky's module `wgsl` of such a game. Every module there has the lights' tail, which the
/// view's buffer has room for from the start.
pub(crate) fn sky(wgsl: String) -> String {
    let wgsl = SKY_DRAWN.iter().fold(wgsl, |wgsl, (drawn, kept)| once(&wgsl, drawn, kept));
    once(&crate::stage::tailed(wgsl), TAIL.0, TAIL.1) + FOG_LIGHT + SKY
}

impl Graph {
    /// This graph for a game whose lamps can light the fog ([`crate::PointLight::fog`]): its
    /// lit modules and its sky's have that light in them, and a graph with no pass that draws
    /// a sky has one, `fog_sky`, before the first that draws meshes: over what the frame is
    /// cleared to, the fog that lamps light, and nothing while none does. Where something is
    /// drawn under the meshes it is left as it is, and that light shows before surfaces
    /// alone. A graph that draws no meshes is as it was.
    pub fn fog_lit(mut self) -> Self {
        let Some(first) = self.passes.iter().position(|pass| pass.work == Work::Meshes) else {
            return self;
        };
        self.raster.fog_lights = true;
        let into = self.passes[first].into.clone();
        let under = self.passes[..first].iter().any(|pass| pass.into == into);
        if !under && self.passes.iter().all(|pass| pass.work != Work::Sky) {
            let name = "fog_sky".to_owned();
            self.passes
                .insert(first, PassSpec { name, work: Work::Sky, into, read: Vec::new(), depth: None });
        }
        self
    }
}

#[cfg(all(test, feature = "wgpu"))]
mod tests {
    use super::*;
    use crate::fog_cells::FOG_BYTES;
    use crate::grid::TAIL_BYTES;
    use crate::raster::Mode;
    use crate::stage::{self, meshes};
    use crate::view3::VIEW_BYTES;
    use crate::{Color, PointLight, View3};

    fn parsed(wgsl: &str) -> naga::Module {
        let module =
            naga::front::wgsl::parse_str(wgsl).unwrap_or_else(|e| panic!("{}", e.emit_to_string(wgsl)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::default(),
        )
        .validate(&module)
        .expect("a module that lights fog is valid");
        module
    }

    /// Where the field `name` of the module's struct `of` starts, and how long that struct is.
    fn field(module: &naga::Module, of: &str, name: &str) -> (usize, u64) {
        let (_, found) = module.types.iter().find(|(_, ty)| ty.name.as_deref() == Some(of)).expect(of);
        let naga::TypeInner::Struct { members, span } = &found.inner else { panic!("{of}") };
        let at = members.iter().find(|member| member.name.as_deref() == Some(name)).expect(name);
        (at.offset as usize, u64::from(*span))
    }

    #[test]
    fn every_module_of_a_game_that_asks_is_valid_and_no_other_has_any_of_it() {
        for number in [0, stage::GROUND, stage::GROUND_PLAIN, stage::PAINTED, stage::GRASS] {
            for bits in 0..32 {
                let on = |bit: u32| bits & (1 << bit) != 0;
                #[cfg(not(feature = "mirror"))]
                let lit = on(4);
                // What a painted ground reads stands where a mirror's picture is bound.
                #[cfg(feature = "mirror")]
                let lit = crate::graph::Lit {
                    mirror: on(4) && number != stage::PAINTED && number != stage::GRASS,
                    ..Default::default()
                };
                let mode = Mode {
                    many: on(1),
                    physical: on(2),
                    outline: on(3),
                    #[cfg(feature = "baked")]
                    baked: on(3),
                    ..Mode::default()
                };
                let plain = meshes(&[], number, (on(0), lit), mode);
                assert!(!plain.contains("fog_ray") && !plain.contains("in_fog"), "{number} {mode:?}");
                let asked = meshes(&[], number, (on(0), lit), Mode { fog_lights: true, ..mode });
                for (_, kept) in FOGS {
                    assert_eq!(asked.matches(kept).count(), 1, "{kept}");
                }
                parsed(&asked);
            }
        }
        for hdr in [false, true] {
            let mode = Mode { hdr, ..Mode::default() };
            assert!(!stage::sky(mode).contains("fog_ray"));
            let asked = stage::sky(Mode { fog_lights: true, ..mode });
            assert_eq!(asked.matches("@fragment").count(), 1, "the one that lights the fog");
            parsed(&asked);
        }
    }

    #[test]
    fn a_graph_that_lights_its_fog_draws_a_sky_where_nothing_is_under_its_meshes() {
        let skies = |graph: &Graph| graph.passes.iter().filter(|pass| pass.work == Work::Sky).count();
        for graph in [Graph::implicit_3d(), Graph::implicit_3d().outlined().steadied(1.0)] {
            let lit = graph.fog_lit();
            assert!(lit.raster.fog_lights);
            let at = lit.passes.iter().position(|pass| pass.name == "fog_sky").unwrap();
            assert_eq!(lit.passes[at + 1].work, Work::Meshes);
            assert_eq!(lit.passes[at].into, lit.passes[at + 1].into);
            lit.compile().unwrap();
            assert_eq!(lit.clone().fog_lit(), lit, "lit again, it is as it was");
        }
        assert_eq!(skies(&Graph::implicit_sky().fog_lit()), 1, "its own");
        // Something drawn under the meshes stays: a sky after it would cover it.
        let mut under = Graph::implicit_3d();
        let layers = under.passes.remove(1);
        under.passes.insert(0, layers);
        assert_eq!(skies(&under.fog_lit()), 0);
        assert_eq!(Graph::implicit().fog_lit(), Graph::implicit(), "a graph of quads alone");
    }

    #[test]
    fn the_view_s_block_says_which_lamps_light_the_fog_where_the_modules_read_it() {
        let asks = Mode { fog_lights: true, ..Mode::default() };
        let many = meshes(&[], 0, (false, Default::default()), Mode { many: true, ..asks });
        let plain = meshes(&[], 0, (false, Default::default()), asks);
        for wgsl in [plain, many, stage::sky(asks)] {
            let module = parsed(&wgsl);
            assert_eq!(
                field(&module, "View", "lamps"),
                (VIEW_BYTES as usize, VIEW_BYTES + TAIL_BYTES + FOG_BYTES)
            );
            assert_eq!(field(&module, "Lamps", "fog"), (TAIL_BYTES as usize, TAIL_BYTES + FOG_BYTES));
        }
        let module = parsed(&stage::sky(asks));
        let numbers = |view: &View3, name: &str, at: usize| -> [f32; 4] {
            let bytes = view.uniform();
            let from = field(&module, "View", name).0 + at * 16;
            std::array::from_fn(|k| f32::from_le_bytes(bytes[from + k * 4..][..4].try_into().unwrap()))
        };
        let lamp = |fog| PointLight { range: 4.0, color: [1.0; 3], fog, ..PointLight::default() };
        let mut view = View3 { count: 3, fog: Some([0.1, 0.2, 0.3, 0.05]), ..View3::default() };
        (view.lights[0], view.lights[1], view.lights[2]) = (lamp(0.0), lamp(2.5), lamp(0.0));
        view = view.over(Color::rgb(0x336699));
        assert_eq!(numbers(&view, "atlas", 0), [0.0, 0.0, 1.0, 0.0], "the second");
        assert_eq!(numbers(&view, "sky", 3)[..3], [0.2, 0.4, 0.6], "over what the frame is cleared to");
        assert!(view.lights_fog());
        view.more = vec![(9, lamp(0.0)), (10, lamp(1.5))];
        let mut tail = Vec::new();
        assert!(crate::grid::tail_of(&view, TAIL_BYTES + FOG_BYTES, &mut tail));
        assert_eq!(tail.len() as u64, TAIL_BYTES + FOG_BYTES);
        // Each amount and each mask where the modules read it: the view's `lights` first.
        let read = |name: &str, at: usize| -> [u8; 4] {
            tail[field(&module, "Lamps", name).0 + at * 4..][..4].try_into().unwrap()
        };
        assert_eq!([1, 17].map(|at| f32::from_le_bytes(read("fog", at))), [2.5, 1.5]);
        assert_eq!(u32::from_le_bytes(read("fog_strongest", 32)) >> 16, 0b10, "the last, every lamp's");
        assert_eq!(u32::from_le_bytes(read("fog_more", 65 * 4)), 0b10);
        // A view model is in no fog.
        let held = view.held_uniform(view.clip);
        let from = field(&module, "View", "atlas").0;
        assert_eq!(held[from + 8..][..8], [0; 8]);
        // With none that asks the block is the one it was, and nothing is drawn without a sky.
        view.more.clear();
        view.lights[1].fog = 0.0;
        assert!(!view.lights_fog());
        assert_eq!(view.uniform(), View3 { background: [0.0; 3], ..view.clone() }.uniform());
    }
}
