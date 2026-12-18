//! A material's stage: a project's own WGSL function spliced into the lit meshes' shader.
//! A material names a vertex function, which moves a point already placed in the world
//! (a road that bends ahead), a fragment function, which gives a surface's colour before
//! it is lit (a sea in bands), a light function, which says what one light gives the
//! surface in place of the engine's own (a toon's bands, hard shadows), or any of them.
//! Each is fed its material's first eight numbers, which a script writes each step, reads
//! the next eight by `more()`, the drawn thing's own four as `thing` (a heat, a flash),
//! the pixel's second uv as `uv2`, the step's seconds by `clock()` (the step's, so a frame
//! put back is the same picture), and the material's own pictures (`picture_0` and
//! `picture_1`) when it names any.
//!
//! The project's text goes first in the module, so a line it is told about is the line of
//! its own file; the engine's declared shader modules follow. Every backend takes the module as
//! WGSL: the desktop's and WebGL2's through wgpu (naga turns it into what the device runs),
//! the browser's WebGPU as it is.

use crate::shipped::shipped;

/// How many materials a game may declare: their numbers are in the view's block.
pub const MATERIALS: usize = 8;

/// The material number of a ground drawn in its picture layers: its own fragment,
/// `ground_fragment` in `shaders/terrain.wgsl`, which reads a part's four pictures as four layers.
pub const GROUND: u32 = 255;

/// The material number of a ground drawn in its colour: the plain lit body, with a tile's
/// corners (`ground_vertex` in `shaders/ground.wgsl`).
pub const GROUND_PLAIN: u32 = 254;

/// The material number of the shadow pipeline that clears one square of a shadow map and
/// keeps the others (`kept.rs`): one triangle over the square at the far depth, which is
/// what a whole map is cleared to, `far_vertex` in `shaders/vertex.wgsl`.
pub(crate) const FAR: u32 = 253;

/// One function of a material: the file it was read from, and its text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stage {
    /// The file, as the project names it.
    pub file: String,
    /// The WGSL, read from the file when the game loads.
    pub wgsl: String,
}

/// A material a game declares.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialSpec {
    /// Its name, as `Mesh.material` and `Material.of` give it.
    pub name: String,
    /// `fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32>`.
    pub vertex: Option<Stage>,
    /// `fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>,
    /// p: array<vec4<f32>, 2>) -> vec4<f32>`: the surface's colour before it is lit, handed
    /// and returned in linear light.
    pub fragment: Option<Stage>,
    /// `fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>,
    /// reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32>`: what one light
    /// gives the surface, called for the sun, each light near and the moon in place of the
    /// engine's own (`shaders/brdf.wgsl`). `radiance` is what arrives with nothing in its
    /// way and `reach` how much of it gets past what casts shadows, 0 to 1; all linear.
    pub light: Option<Stage>,
    /// Its own pictures, at most [`PICTURES`], as the project names them: `picture_0` and
    /// `picture_1` in its functions, read through `picture_sampler` (which repeats). Empty:
    /// none, and its pipelines are as a material's with no pictures.
    pub pictures: Vec<String>,
}

/// How many pictures of its own a material may read: WebGL 2 promises sixteen picture
/// slots, wgpu gives every picture of a pipeline's groups one (those only its corners read
/// too), and the lit pass's groups hold fourteen.
pub const PICTURES: usize = 2;

/// The declarations of a material's own pictures, after its functions in its module: group
/// 3, two pictures (white past those it names) and their sampler.
const OWN_PICTURES: &str = "@group(3) @binding(0) var picture_0: texture_2d<f32>;\n@group(3) @binding(1) var picture_1: texture_2d<f32>;\n@group(3) @binding(2) var picture_sampler: sampler;\n";

/// The material number (one more than its place) of the meshes `kind` draws when that
/// material has pictures of its own: a pipeline of it binds them as group 3. In a program
/// with a flat mirror, also of a pipeline that reads one, which binds the mirror's target
/// there, in their layout (`Owned`; a material with pictures of its own reads none).
pub(crate) fn pictured(kind: &crate::graph::PipelineKind, materials: &[MaterialSpec]) -> Option<u32> {
    #[cfg(feature = "mirror")]
    if let crate::graph::PipelineKind::Meshes(_, _, material, lit) = kind {
        if lit.mirror {
            return Some(*material);
        }
    }
    let material = match kind {
        crate::graph::PipelineKind::Meshes(_, _, material, _)
        | crate::graph::PipelineKind::Distance(_, _, material) => *material,
        _ => return None,
    };
    let spec = material.checked_sub(1).and_then(|at| materials.get(at as usize))?;
    (!spec.pictures.is_empty()).then_some(material)
}

impl MaterialSpec {
    /// Its functions, in the order they stand in its module: those it names and those it
    /// leaves to the engine.
    pub fn stages(&self) -> [&Option<Stage>; 3] {
        [&self.vertex, &self.fragment, &self.light]
    }

    /// [`MaterialSpec::stages`], to read each one's file into.
    pub fn stages_mut(&mut self) -> [&mut Option<Stage>; 3] {
        [&mut self.vertex, &mut self.fragment, &mut self.light]
    }
}

/// Which pipelines draw a material with pictures of its own, and which of the frame's
/// pictures those are this frame: what a device binds as group 3 after such a pipeline.
/// And which read a flat mirror, whose target they bind there instead, in the same layout
/// (`shaders/mirror.wgsl`): a material with pictures of its own reads none.
#[derive(Debug, Default)]
pub(crate) struct Owned {
    pipelines: std::collections::HashMap<u32, u32>,
    pictures: [[u32; PICTURES]; MATERIALS],
    #[cfg(feature = "mirror")]
    mirrors: Vec<u32>,
}

impl Owned {
    /// Notes the pipeline `made` for `kind`, when its material has pictures or it reads a
    /// flat mirror.
    pub(crate) fn made(&mut self, made: u32, kind: &crate::graph::PipelineKind, materials: &[MaterialSpec]) {
        #[cfg(feature = "mirror")]
        if matches!(kind, crate::graph::PipelineKind::Meshes(.., lit) if lit.mirror) {
            self.mirrors.push(made);
            return;
        }
        if let Some(material) = pictured(kind, materials) {
            self.pipelines.insert(made, material);
        }
    }

    /// Whether `pipeline` reads a flat mirror: it binds the pass's mirror as group 3.
    #[cfg(feature = "mirror")]
    pub(crate) fn mirror(&self, pipeline: u32) -> bool {
        self.mirrors.contains(&pipeline)
    }

    /// This frame's pictures of each material (`View3::pictures`).
    pub(crate) fn set(&mut self, pictures: &[[u32; PICTURES]; MATERIALS]) {
        self.pictures = *pictures;
    }

    /// The pictures (the frame's picture numbers, 0 for white) the material of `pipeline`
    /// reads, when it reads any.
    pub(crate) fn of(&self, pipeline: u32) -> Option<[u32; PICTURES]> {
        let material = *self.pipelines.get(&pipeline)?;
        self.pictures.get(material as usize - 1).copied()
    }
}

const NO_VERTEX: &str =
    "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world;\n}\n";
const NO_FRAGMENT: &str = "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return color;\n}\n";
/// Never called: a material with no `light` is lit by the engine's own (`const LIGHT`).
const NO_LIGHT: &str = "fn light(n: vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return radiance;\n}\n";
/// The reader of a flat mirror's target, in the modules of a pass that reads one
/// (`mirror::composed`).
#[cfg(feature = "mirror")]
pub(crate) const MIRROR_READER: &str = shipped!(include_str!("shaders/mirror.wgsl"));
/// What stands for each function a material leaves out, in the module's order.
const NONE: [&str; 3] = [NO_VERTEX, NO_FRAGMENT, NO_LIGHT];

/// The lit meshes' module for material `number` (0: none, else the material at
/// `number - 1`), as WGSL; with `shaded`, one that reads ambient occlusion (in a program with
/// a flat mirror, `lit` says that and whether it reads the mirror).
pub(crate) fn module(
    materials: &[MaterialSpec],
    number: u32,
    hdr: bool,
    #[cfg(not(feature = "mirror"))] shaded: bool,
    #[cfg(feature = "mirror")] lit: crate::graph::Lit,
) -> String {
    // None in a program without 3D, which refuses a graph that draws meshes as the game
    // loads: its shaders' text is then no part of the program ([`crate::Three`]).
    if crate::Three::new().is_none() {
        return String::new();
    }
    // A ground's is the plain module, with its own fragment.
    let number = if number == GROUND || number == GROUND_PLAIN || number == FAR { 0 } else { number };
    let material = number.checked_sub(1).and_then(|at| materials.get(at as usize));
    let stages = material.map_or([&None; 3], MaterialSpec::stages);
    let mut wgsl = String::new();
    for (stage, none) in stages.into_iter().zip(NONE) {
        match stage {
            Some(stage) => wgsl += &format!("{}\n", stage.wgsl.trim_end()),
            None => wgsl += none,
        }
    }
    if material.is_some_and(|material| !material.pictures.is_empty()) {
        wgsl += OWN_PICTURES;
    }
    wgsl += &format!("const MATERIAL: u32 = {}u;\n", number.saturating_sub(1));
    wgsl += &format!("const LIGHT: bool = {};\n", stages[2].is_some());
    #[cfg(feature = "mirror")]
    let shaded = lit.occlusion;
    wgsl += &format!("const HDR: bool = {hdr};\nconst AO: bool = {shaded};\n");
    for (_, source) in MESH_MODULES {
        wgsl += source;
    }
    // A flat mirror's text only in the modules of its passes (`mirror::composed`): every
    // other module is the text it was before there was a mirror.
    #[cfg(feature = "mirror")]
    let wgsl = crate::mirror::composed(wgsl, lit);
    wgsl
}

/// The lit meshes' module `wgsl` with `mode`'s constants set: a masked part drawn by its
/// coverage, corners bent by their joints (`skin.wgsl`), and the light of a physical sky
/// (`lights.wgsl`); an outline's hull has `outline.wgsl` after it, and the many-lights
/// twin `many.wgsl` with its tail last in the view and its loop after the strongest's.
/// Every other module is the text as it was, so an unposed mesh under no physical sky
/// with no more than the strongest lights is the same compiled code it was before any.
pub(crate) fn specialize(mut wgsl: String, mode: crate::raster::Mode) -> String {
    if mode.outline {
        wgsl += OUTLINE;
    }
    #[cfg(feature = "baked")]
    if mode.baked {
        wgsl = baked(wgsl);
    }
    #[cfg(feature = "3d")]
    if mode.many {
        wgsl = many(wgsl);
    }
    let set = |wgsl: String, name: &str, on: bool| match on {
        true => {
            wgsl.replacen(&format!("const {name}: bool = false;"), &format!("const {name}: bool = true;"), 1)
        }
        false => wgsl,
    };
    let set3 = set(set(set(wgsl, "COVERAGE", mode.coverage), "SKIN", mode.skin), "DITHER", mode.dither);
    let set6 = set(set(set(set3, "PHYSICAL", mode.physical), "MASK", mode.mask), "AFTER", mode.after);
    #[cfg(feature = "baked")]
    let set6 = set(set6, "BAKED", mode.baked);
    set6
}

/// An outline's hull (`outlines.rs`): in its own pipelines' modules alone.
const OUTLINE: &str = shipped!(include_str!("shaders/outline.wgsl"));

/// The lights past the strongest (`grid.rs`): in the many-lights twin's modules alone.
#[cfg(feature = "3d")]
pub(crate) const MANY: &str = shipped!(include_str!("shaders/many.wgsl"));

/// The baked light's reader (`baked.wgsl`), in the modules of a game with baked light alone.
#[cfg(feature = "baked")]
pub(crate) const BAKED_READER: &str = shipped!(include_str!("shaders/baked.wgsl"));

/// The share of the light that is everywhere and of the sky's a point sees, `open_sky`
/// (`lights.wgsl`), which takes the sky's light and its reflections down alike: 1 unless
/// baked light or a flat mirror says less. Hooked into `wgsl`, as written or as carried,
/// once, at lines each there once (`tests::every_hook_is_in_the_lit_module_once`); a
/// module of a game with neither has the text it had before there was either.
#[cfg(any(feature = "baked", feature = "mirror"))]
pub(crate) const OPEN_SKY: [(&str, &str); 4] = [
    (
        "var sum = view.ambient.rgb * base * shade;\n",
        "var sum = view.ambient.rgb * base * shade;\nvar open_sky = 1.0;\n",
    ),
    (
        "sum += sky_ambient(n) * base * shade * (1.0-metal);",
        "sum += sky_ambient(n) * open_sky * base * shade * (1.0-metal);",
    ),
    (
        "env_brdf(base,metal,rough,dot(n,seen)) * shade;",
        "env_brdf(base,metal,rough,dot(n,seen)) * shade * open_sky;",
    ),
    ("sum += mirrored * base * metal * shade;", "sum += mirrored * base * metal * shade * open_sky;"),
];

/// `wgsl` with `open_sky` hooked in ([`OPEN_SKY`]), once whoever asks.
#[cfg(any(feature = "baked", feature = "mirror"))]
pub(crate) fn open_sky(mut wgsl: String) -> String {
    if !wgsl.contains("var open_sky = 1.0;") {
        for (line, hooked) in OPEN_SKY {
            wgsl = wgsl.replacen(line, hooked, 1);
        }
    }
    wgsl
}

/// The line of the lit module, as written or as carried, where the sun's light is taken
/// (there once): what reads the light that is everywhere is hooked in before it.
#[cfg(any(feature = "baked", feature = "mirror"))]
pub(crate) const SUN: &str = "var sun = view.sun_color.rgb;";

/// `wgsl`, as written or as carried, lit by baked light: where the light that is everywhere
/// is first summed, what the grid says takes its place (`baked_light`: what the scene gives
/// back and glows, and the share of the everywhere light and the sky's the point sees; its
/// diffuse part less what the surface reflects, and its glossy part the way it reflects,
/// blurred towards the way it faces by its roughness, times the sky's environment fit), and
/// the reader after it all.
#[cfg(feature = "baked")]
fn baked(wgsl: String) -> String {
    let mut wgsl = open_sky(baked_field(wgsl));
    // Where a flat mirror's reader is in the module, it keeps as diffuse only what the surface
    // does not reflect: the bake's diffuse, which says so itself, is added after it, once.
    #[cfg(feature = "mirror")]
    let (open, close) = crate::mirror::baked_hooks(&wgsl);
    #[cfg(not(feature = "mirror"))]
    let (open, close) = (BAKED_OPEN, "sum += baked_shine;\n");
    let at = wgsl.find("var open_sky = 1.0;\n").expect("open_sky is hooked") + "var open_sky = 1.0;\n".len();
    wgsl.insert_str(at, open);
    // Its glossy part, added before the sun's light: after a flat mirror's reader, which
    // stands in for it where the mirror shows anything.
    let at = wgsl.find(SUN).expect("lights.wgsl takes the sun's light");
    wgsl.insert_str(at, close);
    wgsl + BAKED_READER
}

/// What baked light puts where the light that is everywhere is first summed: the grid's
/// light in its place, its diffuse part less what the surface reflects and its glossy part
/// (`baked_shine`, added before the sun's light).
#[cfg(feature = "baked")]
pub(crate) const BAKED_OPEN: &str = "var baked_shine = vec3<f32>(0.0);\nif baked_ready() {\nlet read = baked_light(world, n, reflect(-seen, n));\nlet baked = read[0];\nopen_sky = baked.w;\nlet shine = env_brdf(base, metal, rough, dot(n, seen));\nbaked_shine = mix(read[1].rgb, baked.rgb, rough * rough) * shine * shade;\nsum = (baked.rgb * (1.0 - metal) * (1.0 - shine) + view.ambient.rgb * open_sky) * base * shade;\n}\n";

/// `wgsl`, as written or as carried, made the many-lights twin: the view's tail last in
/// `View`, `more_lights` added to the sum after the strongest's loop and before the moon's
/// light (where the physical sky's block that adds it begins), and `MANY` after it all.
#[cfg(feature = "3d")]
fn many(wgsl: String) -> String {
    // In a program with baked light every view's block has room for its grids before the
    // tail (`View3::block`).
    #[cfg(feature = "baked")]
    let wgsl = baked_field(wgsl);
    let last_field = LAST_FIELD;
    let moon =
        wgsl.find("view.moon_color.rgb, 1.0, base, numbers()").expect("lights.wgsl adds the moon's light");
    let block =
        wgsl[..moon].rfind("if PHYSICAL && view.atmosphere.x > 0.5 {").expect("in a physical sky's block");
    let call = "more_lights(&sum, world, n, seen, base, metal, rough);\n";
    let mut out = String::with_capacity(wgsl.len() + MANY.len() + 64);
    out += &wgsl[..block];
    out += call;
    out += &wgsl[block..];
    let tail = out.replacen(last_field, LAMPS, 1);
    tail + MANY
}

/// The last field of `View` before the many lights' tail, and it with the tail after.
#[cfg(all(feature = "3d", not(feature = "baked")))]
const LAST_FIELD: &str = "clock: vec4<f32>,";
#[cfg(all(feature = "3d", not(feature = "baked")))]
const LAMPS: &str = "clock: vec4<f32>,\nlamps: Lamps,";
#[cfg(feature = "baked")]
const LAST_FIELD: &str = "baked: array<vec4<f32>, 8>,";
#[cfg(feature = "baked")]
const LAMPS: &str = "baked: array<vec4<f32>, 8>,\nlamps: Lamps,";

/// `wgsl` with the baked light's grids last in `View` (once), as the block of a program
/// with baked light has them (`View3::block`).
#[cfg(feature = "baked")]
fn baked_field(wgsl: String) -> String {
    if wgsl.contains(LAST_FIELD) {
        return wgsl;
    }
    wgsl.replacen("clock: vec4<f32>,", "clock: vec4<f32>,\nbaked: array<vec4<f32>, 8>,", 1)
}

pub(crate) const MESH_MODULES: &[(&str, &str)] = &[
    ("clouds", shipped!(include_str!("shaders/clouds.wgsl"))),
    ("celestial", shipped!(include_str!("shaders/celestial.wgsl"))),
    ("sky_data", shipped!(include_str!("shaders/sky_data.wgsl"))),
    ("view", shipped!(include_str!("shaders/view.wgsl"))),
    ("surface", shipped!(include_str!("shaders/surface.wgsl"))),
    ("ambient", shipped!(include_str!("shaders/ambient.wgsl"))),
    ("color", shipped!(include_str!("shaders/color.wgsl"))),
    ("vertex", shipped!(include_str!("shaders/vertex.wgsl"))),
    ("ground", shipped!(include_str!("shaders/ground.wgsl"))),
    ("shadow", shipped!(include_str!("shaders/shadow.wgsl"))),
    ("brdf", shipped!(include_str!("shaders/brdf.wgsl"))),
    ("cookie", shipped!(include_str!("shaders/cookie.wgsl"))),
    ("fog", shipped!(include_str!("shaders/fog.wgsl"))),
    ("main", shipped!(include_str!("shaders/main.wgsl"))),
    // The specks' fragment, only where a program draws specks (the `specks` feature).
    #[cfg(feature = "specks")]
    ("specks", shipped!(include_str!("shaders/specks.wgsl"))),
    ("occlusion", shipped!(include_str!("shaders/occlusion.wgsl"))),
    ("lights", shipped!(include_str!("shaders/lights.wgsl"))),
    ("terrain", shipped!(include_str!("shaders/terrain.wgsl"))),
    ("skin", shipped!(include_str!("shaders/skin.wgsl"))),
    ("screen", shipped!(include_str!("shaders/screen.wgsl"))),
];

/// The depth reset before a view model (`run/views.rs`): its pipeline's whole module. A
/// view model is a 3D game's: none in a program without 3D ([`three`]).
pub(crate) const RESET: &str = three(shipped!(include_str!("shaders/reset.wgsl")));

/// The sky shader specialized before the first frame.
pub(crate) fn sky(hdr: bool) -> String {
    // As `module`: none in a program without 3D.
    if crate::Three::new().is_none() {
        return String::new();
    }
    format!(
        "const HDR: bool = {hdr};\n{}\n{}\n{}\n{}",
        shipped!(include_str!("shaders/view.wgsl")),
        shipped!(include_str!("shaders/sky_data.wgsl")),
        shipped!(include_str!("shaders/color.wgsl")),
        shipped!(concat!(
            include_str!("shaders/clouds.wgsl"),
            "\n",
            include_str!("shaders/celestial.wgsl"),
            "\n",
            include_str!("sky.wgsl")
        ))
    )
}

/// Why the module of material `number` was refused, said of the project's own file and
/// line when the device's message points into one.
pub(crate) fn refused(materials: &[MaterialSpec], number: u32, message: &str) -> String {
    let Some(material) = number.checked_sub(1).and_then(|at| materials.get(at as usize)) else {
        return format!("the lit meshes' shader was refused: {message}");
    };
    let first_line = message.lines().find(|line| !line.trim().is_empty()).unwrap_or(message).trim();
    // The function the line is in, by how many lines each takes in the module, and the
    // line counted from that function's first.
    let mut line = line_of(message);
    let mut whose = None;
    for (stage, none) in material.stages().into_iter().zip(NONE) {
        let lines =
            stage.as_ref().map_or(none.lines().count(), |stage| stage.wgsl.trim_end().lines().count());
        match line {
            Some(at) if at <= lines => {
                whose = stage.as_ref().map(|stage| (stage.file.as_str(), at));
                break;
            }
            _ => line = line.map(|at| at - lines),
        }
    }
    match whose {
        Some((file, line)) => {
            format!("material `{}`: {file} line {line}: {first_line}", material.name)
        }
        None => format!("material `{}`: its shader was refused: {first_line}", material.name),
    }
}

/// How many effects of its own a game may declare.
pub const GAME_EFFECTS: usize = 8;

/// An effect a game declares: a WGSL file holding `fn effect(at: vec2<f32>, size:
/// vec2<f32>, threshold: f32, strength: f32) -> vec4<f32>`, run as the engine's are (see
/// `effect.wgsl`, which follows it in its module).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EffectSpec {
    /// Its name, as a pass's `effect` gives it.
    pub name: String,
    /// How many targets it reads: 1 or 2.
    pub reads: usize,
    /// Its file and text.
    pub stage: Stage,
}

/// The engine's effects, each the WGSL of its `effect` function: written as a game writes
/// one, so a game can begin from any of them.
pub const BUILT_IN: [(&str, &str); 11] = [
    ("copy", shipped!(include_str!("effects/copy.wgsl"))),
    ("bright", shipped!(include_str!("effects/bright.wgsl"))),
    ("blur", shipped!(include_str!("effects/blur.wgsl"))),
    ("add", shipped!(include_str!("effects/add.wgsl"))),
    ("panini", shipped!(include_str!("effects/panini.wgsl"))),
    ("aces", shipped!(include_str!("effects/aces.wgsl"))),
    ("ao", three(shipped!(include_str!("effects/ao.wgsl")))),
    ("ao_blur", three(shipped!(include_str!("effects/ao_blur.wgsl")))),
    ("resample", shipped!(include_str!("effects/resample.wgsl"))),
    ("glass_down", shipped!(include_str!("effects/glass_down.wgsl"))),
    ("glass_up", shipped!(include_str!("effects/glass_up.wgsl"))),
];

/// An effect's text that only a 3D game runs (ambient occlusion reads how far ahead its
/// meshes are), and none in a program without 3D, which refuses a graph that names it as the
/// game loads ([`crate::Three`]).
const fn three(text: &'static str) -> &'static str {
    match crate::Three::new() {
        Some(_) => text,
        None => "",
    }
}

/// The module of an outline pass's ring (`Work::Outline`): written as an effect is, run
/// with what every effect is, and blended over its target, which no effect is.
pub(crate) fn ring_module(float: bool) -> String {
    let ring = shipped!(include_str!("effects/outline.wgsl")).trim_end();
    format!("{ring}\nconst BRIGHT_FLOAT: bool = {float};\nconst WHOLE_LEVELS: bool = true;\n")
        + shipped!(include_str!("effect.wgsl"))
}

/// The module of effect `name`, the engine's or one of `effects`, as WGSL: its function
/// first, so a line it is told about is the line of its own file, then what every effect
/// is run with. None for a name that is neither.
///
/// `float` says the target written is a float one and `whole` that it and every target
/// read hold 8-bit colour, as two constants the module may read: between 8-bit targets
/// the bloom's three effects count in whole levels (`bloom.rs`).
pub(crate) fn effect_module(effects: &[EffectSpec], name: &str, float: bool, whole: bool) -> Option<String> {
    let text = match BUILT_IN.iter().find(|(known, _)| *known == name) {
        Some((_, text)) => *text,
        None => effects.iter().find(|effect| effect.name == name)?.stage.wgsl.as_str(),
    };
    let text = format!("{text}\nconst BRIGHT_FLOAT: bool = {float};\nconst WHOLE_LEVELS: bool = {whole};\n");
    Some(
        format!(
            "{}
",
            text.trim_end()
        ) + shipped!(include_str!("effect.wgsl")),
    )
}

/// Why the module of effect `name` was refused, said of the game's own file and line when
/// the device's message points into it.
pub(crate) fn effect_refused(effects: &[EffectSpec], name: &str, message: &str) -> String {
    let first_line = message.lines().find(|line| !line.trim().is_empty()).unwrap_or(message).trim();
    let Some(effect) = effects.iter().find(|effect| effect.name == name) else {
        return format!("effect `{name}`: its shader was refused: {first_line}");
    };
    let lines = effect.stage.wgsl.trim_end().lines().count();
    match line_of(message) {
        Some(line) if line <= lines => {
            format!("effect `{name}`: {} line {line}: {first_line}", effect.stage.file)
        }
        _ => format!("effect `{name}`: {}: its shader was refused: {first_line}", effect.stage.file),
    }
}

/// Why effect `name`'s module does not compile, said of the game's own file and line, with
/// no device: a check, and a game made for the browser, which says nothing of a line, are
/// refused here first. Ok for the engine's effects and a name there is not.
#[cfg(feature = "wgpu")]
pub fn check_effect(effects: &[EffectSpec], name: &str) -> Result<(), String> {
    let Some(wgsl) = effects
        .iter()
        .any(|effect| effect.name == name)
        .then(|| effect_module(effects, name, false, true))
        .flatten()
    else {
        return Ok(());
    };
    naga_says(&wgsl).map_err(|message| effect_refused(effects, name, &message))
}

/// Why material `name`'s module does not compile, said of its own file and line with
/// naga's own words, with no device: what loading a game refuses, so a material that
/// does not compile is never found first by the frame that draws it. Ok for a name that
/// is none of `materials`.
#[cfg(feature = "wgpu")]
pub fn check_material(materials: &[MaterialSpec], name: &str) -> Result<(), String> {
    let Some(at) = materials.iter().position(|material| material.name == name) else { return Ok(()) };
    let number = at as u32 + 1;
    naga_says(&module(materials, number, false, crate::graph::Lit::default()))
        .map_err(|message| refused(materials, number, &message))
}

/// What naga says of a module that does not parse or validate: its message and where
/// (`wgsl:LINE:COLUMN`), which [`line_of`] reads.
#[cfg(feature = "wgpu")]
fn naga_says(wgsl: &str) -> Result<(), String> {
    let (message, at) = match naga::front::wgsl::parse_str(wgsl) {
        Err(error) => (error.message().to_owned(), error.location(wgsl)),
        Ok(module) => {
            let flags = naga::valid::ValidationFlags::all();
            match naga::valid::Validator::new(flags, naga::valid::Capabilities::default()).validate(&module) {
                Ok(_) => return Ok(()),
                Err(error) => (error.as_inner().to_string(), error.location(wgsl)),
            }
        }
    };
    let at = at.map_or_else(String::new, |at| format!("\nwgsl:{}:{}", at.line_number, at.line_position));
    Err(format!("{message}{at}"))
}

/// The line naga's message points at (`wgsl:LINE:COLUMN`), if it points at one.
fn line_of(message: &str) -> Option<usize> {
    message
        .split("wgsl:")
        .nth(1)
        .and_then(|rest| rest.split(':').next())
        .and_then(|line| line.trim().parse::<usize>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Lit;

    #[cfg(feature = "wgpu")]
    #[test]
    fn every_builtin_can_be_copied_to_a_project_effect() {
        for (name, source) in BUILT_IN {
            let effects = [EffectSpec {
                name: "mine".into(),
                reads: 1,
                stage: Stage { file: format!("{name}.wgsl"), wgsl: (*source).into() },
            }];
            check_effect(&effects, "mine").unwrap();
        }
    }

    #[cfg(feature = "wgpu")]
    #[test]
    fn a_material_that_does_not_compile_is_refused_at_its_own_file_and_line_in_naga_s_words() {
        let mut road = road();
        assert_eq!(check_material(&[road.clone()], "road"), Ok(()));
        assert_eq!(check_material(&[road.clone()], "none"), Ok(()), "no such material");
        road.vertex.as_mut().unwrap().wgsl =
            "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    let a = ;\n    return world;\n}\n".to_owned();
        let said = check_material(&[road.clone()], "road").unwrap_err();
        assert!(said.starts_with("material `road`: shaders/road.wgsl line 2: "), "{said}");
        assert!(!said.contains("Validation Error"), "naga's own words: {said}");
        // A fragment's line is its own file's, past the vertex function before it.
        road.vertex = None;
        road.fragment = Some(Stage {
            file: "sea.wgsl".to_owned(),
            wgsl: "fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {\n    return colour;\n}\n".to_owned(),
        });
        let said = check_material(&[road.clone()], "road").unwrap_err();
        assert!(said.starts_with("material `road`: sea.wgsl line 2: "), "{said}");
        // And a light's, past both.
        road.fragment = None;
        road.light = Some(Stage {
            file: "toon.wgsl".to_owned(),
            wgsl: format!(
                "// Bands.\n{} {{\n    return base * radiance * rich;\n}}\n",
                NO_LIGHT.split(" {").next().unwrap()
            ),
        });
        let said = check_material(&[road.clone()], "road").unwrap_err();
        assert!(said.starts_with("material `road`: toon.wgsl line 3: "), "{said}");
        road.light.as_mut().unwrap().wgsl =
            NO_LIGHT.replace("return radiance;", "return base * radiance * step(0.5, reach);");
        assert_eq!(check_material(&[road], "road"), Ok(()));
    }

    fn road() -> MaterialSpec {
        MaterialSpec {
            name: "road".to_owned(),
            vertex: Some(Stage {
                file: "shaders/road.wgsl".to_owned(),
                wgsl: "fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + p[0].xyz;\n}\n".to_owned(),
            }),
            fragment: None,
            ..MaterialSpec::default()
        }
    }

    #[test]
    fn a_material_s_function_comes_first_then_what_it_left_out_then_the_engine_s() {
        let wgsl = module(&[road()], 1, false, Lit::default());
        assert!(wgsl.starts_with("fn vertex(world: vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32> {\n    return world + p[0].xyz;"));
        assert!(wgsl.contains("return color;"), "the fragment it left out is the plain one");
        assert!(wgsl.contains("const MATERIAL: u32 = 0u;"));
        assert!(wgsl.contains("const LIGHT: bool = false;"), "and the engine's own light");
        assert!(
            module(&[road()], 0, false, Lit::default()).starts_with(NO_VERTEX),
            "no material: the plain functions"
        );
        let shaded = lit(true, false);
        assert!(module(&[], 0, false, shaded).contains("const AO: bool = true;"));
        #[cfg(feature = "mirror")]
        assert!(module(&[], 0, false, lit(false, true)).contains("var mirror_map"));
        assert!(
            !module(&[], 0, false, shaded).contains("mirror_map"),
            "a game with no mirror has none of it"
        );
    }

    /// What a lit pass reads: ambient occlusion, and in a program with a flat mirror, one.
    fn lit(occlusion: bool, mirror: bool) -> Lit {
        #[cfg(feature = "mirror")]
        return Lit { occlusion, mirror, mirrored: false };
        #[cfg(not(feature = "mirror"))]
        {
            let _ = mirror;
            occlusion
        }
    }

    /// Check every entry point, including tiled ground and shadows, even on a machine
    /// with no graphics adapter (where the drawing tests cannot compile the shader).
    #[cfg(feature = "wgpu")]
    #[test]
    fn material_and_ground_modules_validate_without_a_device() {
        for (number, hdr, coverage) in [0, 1, GROUND, GROUND_PLAIN]
            .into_iter()
            .flat_map(|n| [(n, false, false), (n, false, true), (n, true, false), (n, true, true)])
        {
            for (shaded, physical) in [(false, false), (true, false), (false, true), (true, true)] {
                // A mirror read with and without a physical sky.
                let lit = lit(shaded, physical);
                let mode = crate::raster::Mode { coverage, physical, ..crate::raster::Mode::default() };
                let wgsl = specialize(module(&[road()], number, hdr, lit), mode);
                assert!(wgsl.contains(&format!("const PHYSICAL: bool = {physical};")));
                let shader = naga::front::wgsl::parse_str(&wgsl).expect("the joined mesh shader parses");
                naga::valid::Validator::new(
                    naga::valid::ValidationFlags::all(),
                    naga::valid::Capabilities::default(),
                )
                .validate(&shader)
                .expect("every mesh, ground and shadow entry point validates");
            }
        }
    }

    #[cfg(feature = "wgpu")]
    #[test]
    fn presentation_and_both_skies_validate_without_a_device() {
        let effects = ["aces", "ao", "ao_blur"].map(|name| effect_module(&[], name, false, false).unwrap());
        for wgsl in effects.into_iter().chain([sky(false), sky(true)]) {
            let shader = naga::front::wgsl::parse_str(&wgsl).expect("shader parses");
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            )
            .validate(&shader)
            .expect("shader validates");
        }
    }

    #[test]
    fn a_refusal_is_told_at_the_line_of_the_project_s_own_file() {
        let message = "Shader 'frost mesh' parsing error: expected expression\n  ┌─ wgsl:2:18\n";
        assert_eq!(
            refused(&[road()], 1, message),
            "material `road`: shaders/road.wgsl line 2: Shader 'frost mesh' parsing error: expected expression"
        );
        let past = "bad\n  ┌─ wgsl:40:1\n";
        assert_eq!(refused(&[road()], 1, past), "material `road`: its shader was refused: bad");
    }

    #[test]
    fn a_material_with_pictures_declares_them_and_its_pipelines_bind_them_and_no_other_does() {
        use crate::graph::{Format, PipelineKind};
        let sea = MaterialSpec { name: "sea".to_owned(), pictures: vec!["foam.png".to_owned()], ..road() };
        let materials = [road(), sea];
        assert!(
            !module(&materials, 1, false, Lit::default()).contains("@group(3)"),
            "a material with none declares none"
        );
        let owned = module(&materials, 2, false, Lit::default());
        for name in ["picture_0", "picture_1", "picture_sampler"] {
            assert!(owned.contains(&format!("var {name}")), "{name}");
        }
        assert!(!module(&materials, 0, false, Lit::default()).contains("@group(3)"), "nor the plain module");
        let lit =
            |material| PipelineKind::Meshes(Format::Rgba8, true, material, crate::graph::Lit::default());
        assert_eq!(pictured(&lit(2), &materials), Some(2));
        assert_eq!(pictured(&PipelineKind::Distance(Format::Rgba8, true, 2), &materials), Some(2));
        for none in [lit(0), lit(1), lit(GROUND), lit(GROUND_PLAIN), PipelineKind::Quads(Format::Rgba8)] {
            assert_eq!(pictured(&none, &materials), None, "{none:?}");
        }
        // A device notes which pipelines those are, and binds this frame's pictures after them.
        let mut kept = Owned::default();
        kept.made(7, &lit(2), &materials);
        kept.made(8, &lit(1), &materials);
        let mut frame = [[0; PICTURES]; MATERIALS];
        frame[1] = [3, 0];
        kept.set(&frame);
        assert_eq!(kept.of(7), Some([3, 0]));
        assert_eq!(kept.of(8), None);
    }
}
