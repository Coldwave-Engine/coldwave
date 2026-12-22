//! A material's stage: a project's own WGSL function spliced into the lit meshes' shader.
//! A material names a vertex function, which moves a point already placed in the world
//! (a road that bends ahead), a fragment function, which gives a surface's colour before
//! it is lit (a sea in bands), a light function, which says what one light gives the
//! surface in place of the engine's own (a toon's bands, hard shadows), or any of them.
//! Each is fed its material's first eight numbers, which a script writes each step, reads
//! the next eight by `more()`, the drawn thing's own four as `thing` (a heat, a flash),
//! the pixel's second uv as `uv2`, the step's seconds by `clock()` (the step's, so a frame
//! put back is the same picture), and the material's own pictures (`picture_0` and
//! `picture_1`) when it names any. What else its functions read and may write is declared
//! in `shaders/surface.wgsl`: where the drawn thing stands (`origin`) and four numbers that
//! belong to a place (`chance`, twin of [`crate::lit::chance`]), the corner's uv and
//! colour, the surface's own normal, what the light is to read (`lit_normal`, `lit_rough`,
//! `lit_metal`), and how far behind a see-through surface the whole one is (`behind`,
//! `shaders/occlusion.wgsl`). The part's own five pictures are in the module already, so a
//! function reads them at any uv: no slot is added (`gfx/slots.rs` counts WebGL2's 16).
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

/// The material number of a painted ground (`frost_assets::ground::painted`): drawn by
/// `painted_fragment` (`shaders/painted.wgsl`), its layers' two atlases bound as a
/// material's own pictures are (group 3, each mesh its own: [`crate::Paint::own`]). Its pipelines are the
/// twins of a ground's lit ones (`painted.rs`), made only for a game that has one; its
/// shadow and distance are a ground's.
pub const PAINTED: u32 = 252;

/// The painted ground's fragment, in its pipelines' modules alone.
const PAINTED_READER: &str = shipped!(include_str!("shaders/painted.wgsl"));

/// The material number of a painted ground's grass (`frost_render`'s `grass.rs`): a patch
/// of blades, a mesh's corners placed by `grass_vertex` on the ground's field and drawn by
/// `grass_fragment` (`shaders/grass.wgsl`), both faces, after the painted ground's reader
/// (whose atlases it reads its colour from). Its pipelines are twins of a ground's lit ones
/// (`painted.rs`), made only for a game with grass; it casts no shadow and is in no pass
/// of how far ahead.
pub const GRASS: u32 = 251;

/// The grass's vertex and fragment, in its pipelines' modules alone.
const GRASS_READER: &str = shipped!(include_str!("shaders/grass.wgsl"));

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
    /// How far its `vertex` moves a point at most, in the world's units: what it is drawn
    /// on is then left out of a view its ball, grown by this, is out of. 0: not said, and
    /// what a `vertex` is drawn on is in every view.
    pub reach: f32,
}

/// How many pictures of its own a material may read: what the lit pass's groups leave of
/// WebGL2's sixteen slots with baked light (`gfx/slots.rs`).
pub const PICTURES: usize = 2;

/// The group a material binds its own pictures as: after a mesh's view, paint and cookie,
/// and after the quads' camera, backdrop and shelves.
pub(crate) const MATERIAL_GROUP: u32 = 3;

/// The frame's table of own pictures, as the frame's pictures' numbers (`View3::pictures`).
pub(crate) type OwnPictures = [[u32; PICTURES]; OWNERS];

/// The row a painted ground and its grass read their pictures from: past the table, their
/// own mesh's two atlases (`Paint::own`), bound with each draw as a material's own pictures
/// are with its pipeline.
const PAINTED_ROW: usize = OWNERS;

/// The group an effect binds its own pictures as: right after its targets and numbers
/// (group 0), so its layout leaves no group empty, which every backend takes.
pub(crate) const EFFECT_GROUP: u32 = 1;

/// How many rows the frame's table of own pictures has: one for each material, then one
/// for each of the game's own effects (`View3::pictures`).
pub const OWNERS: usize = MATERIALS + GAME_EFFECTS;

/// The declarations of a material's or an effect's own pictures, after its functions in
/// its module: two pictures (white past those it names) and their sampler, as `group`.
fn own_pictures(group: u32) -> String {
    let picture = |at| format!("@group({group}) @binding({at}) var picture_{at}: texture_2d<f32>;\n");
    picture(0) + &picture(1) + &format!("@group({group}) @binding(2) var picture_sampler: sampler;\n")
}

/// Where the pipeline `kind` finds pictures of its own, when it reads any: its row of the
/// frame's table (a material's at its place, a game's effect's past the materials') and
/// the group it binds them as. A material's meshes and sprites bind them as group 3; an
/// effect as group 1. In a program with reflections, also a pipeline that reads them,
/// which binds a flat mirror's target and `taa`'s kept picture as group 3, in their layout
/// (`Owned`; a material with pictures of its own reads none).
pub(crate) fn pictured(
    kind: &crate::graph::PipelineKind,
    materials: &[MaterialSpec],
    effects: &[EffectSpec],
) -> Option<(usize, u32)> {
    use crate::graph::PipelineKind;
    #[cfg(feature = "mirror")]
    if let PipelineKind::Meshes(_, _, material, lit) = kind {
        if lit.reflects() {
            return Some((material.saturating_sub(1) as usize, MATERIAL_GROUP));
        }
    }
    let material = match kind {
        PipelineKind::Meshes(_, _, material, _)
        | PipelineKind::Distance(_, _, material)
        | PipelineKind::Sprite(_, material) => *material,
        PipelineKind::Effect(name, ..) => {
            let at = effects.iter().position(|effect| effect.name == *name)?;
            return (!effects[at].pictures.is_empty()).then_some((MATERIALS + at, EFFECT_GROUP));
        }
        _ => return None,
    };
    own_row(material, materials).map(|row| (row, MATERIAL_GROUP))
}

/// The row of the frame's table of own pictures material `number` reads, when it reads any:
/// a material's that names pictures at its place, a painted ground's and its grass's past
/// the table. Its pipelines bind them as group 3, where a pass binds what it reflects, so
/// they read none of that (`graph::Lit::of`).
pub(crate) fn own_row(number: u32, materials: &[MaterialSpec]) -> Option<usize> {
    if number == PAINTED || number == GRASS {
        return Some(PAINTED_ROW);
    }
    let at = number.checked_sub(1)? as usize;
    (!materials.get(at)?.pictures.is_empty()).then_some(at)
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

/// Which pipelines read pictures of their own (a material's meshes and sprites, a game's
/// effect), which of the frame's pictures those are this frame, and the group each binds
/// them as after its pipeline. And which read reflections, a flat mirror's target and
/// `taa`'s kept picture, which they bind as group 3 instead, in the same layout
/// (`shaders/mirror.wgsl`, `shaders/ssr.wgsl`): a material with pictures of its own reads
/// none.
#[derive(Debug, Default)]
pub(crate) struct Owned {
    /// Each such pipeline's row of `pictures` and its group.
    pipelines: std::collections::HashMap<u32, (usize, u32)>,
    pictures: [[u32; PICTURES]; OWNERS],
    #[cfg(feature = "mirror")]
    mirrors: Vec<u32>,
}

impl Owned {
    /// Notes the pipeline `made` for `kind`, when it reads pictures of its own or
    /// reflections.
    pub(crate) fn made(
        &mut self,
        made: u32,
        kind: &crate::graph::PipelineKind,
        materials: &[MaterialSpec],
        effects: &[EffectSpec],
    ) {
        #[cfg(feature = "mirror")]
        if matches!(kind, crate::graph::PipelineKind::Meshes(.., lit) if lit.reflects()) {
            self.mirrors.push(made);
            return;
        }
        if let Some(own) = pictured(kind, materials, effects) {
            self.pipelines.insert(made, own);
        }
    }

    /// Whether `pipeline` reads reflections: it binds the pass's (`Command::Reflections`)
    /// as group 3.
    #[cfg(feature = "mirror")]
    pub(crate) fn mirror(&self, pipeline: u32) -> bool {
        self.mirrors.contains(&pipeline)
    }

    /// This frame's own pictures of each material and effect (`View3::pictures`).
    pub(crate) fn set(&mut self, pictures: &OwnPictures) {
        self.pictures = *pictures;
    }

    /// The group `pipeline` binds each mesh's own atlases as (`Paint::own`), when it is a
    /// painted ground's or its grass's.
    pub(crate) fn by_mesh(&self, pipeline: u32) -> Option<u32> {
        self.pipelines.get(&pipeline).filter(|(row, _)| *row == PAINTED_ROW).map(|(_, group)| *group)
    }

    /// The group `pipeline` binds its own pictures as, and those pictures (the frame's
    /// picture numbers, 0 for white), when it reads any.
    pub(crate) fn of(&self, pipeline: u32) -> Option<(u32, [u32; PICTURES])> {
        let (row, group) = *self.pipelines.get(&pipeline)?;
        // White until a mesh binds its own (`Self::by_mesh`).
        if row == PAINTED_ROW {
            return Some((group, [0; PICTURES]));
        }
        Some((group, *self.pictures.get(row)?))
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
/// The tracer of screen-space reflections, in the modules of a pass that traces them
/// (`mirror::composed`, `ssr.rs`).
#[cfg(feature = "mirror")]
pub(crate) const SSR_READER: &str = shipped!(include_str!("shaders/ssr.wgsl"));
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
    // A ground's is the plain module, with its own fragment; a painted one's has its own
    // after, and its grass's its own after that.
    let grass = number == GRASS;
    let painted = number == PAINTED || grass;
    let number = if [GROUND, GROUND_PLAIN, FAR, PAINTED, GRASS].contains(&number) { 0 } else { number };
    let material = number.checked_sub(1).and_then(|at| materials.get(at as usize));
    let stages = material.map_or([&None; 3], MaterialSpec::stages);
    let mut wgsl = String::new();
    for (stage, none) in stages.into_iter().zip(NONE) {
        match stage {
            Some(stage) => wgsl += &format!("{}\n", stage.wgsl.trim_end()),
            None => wgsl += none,
        }
    }
    if painted || material.is_some_and(|material| !material.pictures.is_empty()) {
        wgsl += &own_pictures(MATERIAL_GROUP);
    }
    wgsl += &format!("const MATERIAL: u32 = {}u;\n", number.saturating_sub(1));
    wgsl += &format!("const LIGHT: bool = {};\n", stages[2].is_some());
    #[cfg(feature = "mirror")]
    let shaded = lit.occlusion;
    wgsl += &format!("const HDR: bool = {hdr};\nconst AO: bool = {shaded};\n");
    for (_, source) in MESH_MODULES {
        wgsl += source;
    }
    if painted {
        wgsl += PAINTED_READER;
    }
    if grass {
        wgsl += GRASS_READER;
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
    if mode.motion {
        wgsl += MOTION;
    }
    #[cfg(feature = "baked")]
    if mode.baked {
        wgsl = baked(probed(wgsl));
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
    let set6 = set(set6, "MOTION", mode.clocked);
    #[cfg(feature = "baked")]
    let set6 = set(set6, "BAKED", mode.baked);
    set6
}

/// An outline's hull (`outlines.rs`): in its own pipelines' modules alone.
const OUTLINE: &str = shipped!(include_str!("shaders/outline.wgsl"));

/// Each surface's motion (`steady.rs`): in the modules of a distance pass for `taa` alone.
const MOTION: &str = shipped!(include_str!("shaders/motion.wgsl"));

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
    // Where a reader of reflections is in the module, it keeps as diffuse only what the
    // surface does not reflect: the bake's diffuse, which says so itself, is added after it, once.
    let (open, close) = baked_hooks(&wgsl);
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

/// Baked light's two hooks (`stage::baked`): where the light that is everywhere is first
/// summed, and before the sun's light. In a module that reads reflections (a flat mirror's,
/// the screen's or the reflection probes'), the bake's diffuse part (which already keeps only
/// what the surface does not reflect) waits in `baked_diffuse` and is added after those
/// readers, which scale the sum before it by the share they show, so it is scaled once; and
/// its glossy part is taken down by what they show (`reflection_shown`), which stands in for it.
#[cfg(feature = "baked")]
fn baked_hooks(wgsl: &str) -> (&'static str, &'static str) {
    if wgsl.contains(REFLECTED) {
        (BAKED_OPEN_MIRRORED, "sum += baked_diffuse + baked_shine * (1.0 - reflection_shown);\n")
    } else {
        (BAKED_OPEN, "sum += baked_shine;\n")
    }
}

/// [`BAKED_OPEN`] in a module that reads reflections: the bake's diffuse part kept apart in
/// `baked_diffuse`.
#[cfg(feature = "baked")]
const BAKED_OPEN_MIRRORED: &str = "var baked_shine = vec3<f32>(0.0);\nvar baked_diffuse = vec3<f32>(0.0);\nif baked_ready() {\nlet read = baked_light(world, n, reflect(-seen, n));\nlet baked = read[0];\nopen_sky = baked.w;\nlet shine = env_brdf(base, metal, rough, dot(n, seen));\nbaked_shine = mix(read[1].rgb, baked.rgb, rough * rough) * shine * shade;\nbaked_diffuse = baked.rgb * (1.0 - metal) * (1.0 - shine) * base * shade;\nsum = view.ambient.rgb * open_sky * base * shade;\n}\n";

/// How much of the light the surface reflects a reflection read stood in for, 0 to 1: the
/// share of the sky's reflection and baked light's glossy part it took the place of.
#[cfg(any(feature = "baked", feature = "mirror"))]
pub(crate) const REFLECTED: &str = "var reflection_shown = 0.0;\n";

/// What a surface reads of the reflection probes (`reflection.rs`, `baked.wgsl`'s
/// `baked_reflected`), hooked into its light after a flat mirror's reader and the screen's
/// (`ssr::READ`): the light they show along its reflection, weighed by the environment fit at
/// the angle it is seen at, in the share of its reflection neither showed. So the screen
/// answers where it can, the probes where it cannot, and the sky (taken down by the same
/// share, `open_sky`) only outside every probe's box.
#[cfg(feature = "baked")]
pub(crate) const PROBES_READ: &str = "{\nlet probed = baked_reflected(world, reflect(-seen, n), rough);\nlet shown = probed.a * (1.0 - reflection_shown);\nif shown > 0.0 {\nlet shine = env_brdf(base, metal, rough, dot(n, seen));\nsum = sum * (1.0 - shine * shown) + probed.rgb * shine * shown * shade;\nopen_sky *= 1.0 - probed.a;\nreflection_shown += shown;\n}\n}\n";

/// `wgsl`, as written or as carried, reading the reflection probes ([`PROBES_READ`]) before
/// the sun's light, after any other reader of reflections; its reader is `baked.wgsl`'s,
/// which [`baked`] adds after.
#[cfg(feature = "baked")]
fn probed(wgsl: String) -> String {
    let mut wgsl = open_sky(wgsl);
    let at = wgsl.find(SUN).expect("lights.wgsl takes the sun's light");
    let reflected = if wgsl.contains(REFLECTED) { "" } else { REFLECTED };
    wgsl.insert_str(at, &[reflected, PROBES_READ].concat());
    wgsl
}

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
const LAST_FIELD: &str = "baked: array<vec4<f32>, 33>,";
#[cfg(feature = "baked")]
const LAMPS: &str = "baked: array<vec4<f32>, 33>,\nlamps: Lamps,";
// The field's length is the block's (`baked::HEAD`).
#[cfg(feature = "baked")]
const _: () = assert!(crate::baked::HEAD == 33);

/// `wgsl` with the baked light's grids last in `View` (once), as the block of a program
/// with baked light has them (`View3::block`).
#[cfg(feature = "baked")]
fn baked_field(wgsl: String) -> String {
    if wgsl.contains(LAST_FIELD) {
        return wgsl;
    }
    wgsl.replacen("clock: vec4<f32>,", &format!("clock: vec4<f32>,\n{LAST_FIELD}"), 1)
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

/// What a material drawn on sprites is run with (`sprite.wgsl`): its `fragment` goes first.
const SPRITE: &str = shipped!(include_str!("sprite.wgsl"));

/// The module of material `number` (the graph's at one less) drawn on sprites
/// ([`crate::graph::Graph::sprites`]): its `fragment` first, so a line it is told about is
/// the line of its own file, its own pictures, then what it is run with. None for a number
/// that is no material's or one with no `fragment`.
pub(crate) fn sprite_module(materials: &[MaterialSpec], number: u32) -> Option<String> {
    let material = number.checked_sub(1).and_then(|at| materials.get(at as usize))?;
    let mut wgsl = format!("{}\n", material.fragment.as_ref()?.wgsl.trim_end());
    if !material.pictures.is_empty() {
        wgsl += &own_pictures(MATERIAL_GROUP);
    }
    Some(wgsl + SPRITE)
}

/// Why material `number`'s sprite module was refused, said of its own file and line when
/// the device's message points into it.
pub(crate) fn sprite_refused(materials: &[MaterialSpec], number: u32, message: &str) -> String {
    let first_line = message.lines().find(|line| !line.trim().is_empty()).unwrap_or(message).trim();
    let Some(material) = number.checked_sub(1).and_then(|at| materials.get(at as usize)) else {
        return format!("the sprites' shader was refused: {first_line}");
    };
    match (&material.fragment, line_of(message)) {
        (Some(stage), Some(line)) if line <= stage.wgsl.trim_end().lines().count() => {
            format!("material `{}`: {} line {line}: {first_line}", material.name, stage.file)
        }
        _ => format!("material `{}`: its shader was refused: {first_line}", material.name),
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
    /// Its own pictures, at most [`PICTURES`], as the project names them: read as
    /// `picture_0` and `picture_1` through `picture_sampler`, as a material reads its own.
    pub pictures: Vec<String>,
}

/// The engine's effects, each the WGSL of its `effect` function: written as a game writes
/// one, so a game can begin from any of them.
pub const BUILT_IN: [(&str, &str); 12] = [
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
    ("taa", three(shipped!(include_str!("effects/taa.wgsl")))),
];

/// `taa_keep`, which keeps what `taa` wrote for the next frame (`run/steady.rs`): the
/// engine's own, named by no graph.
pub(crate) const KEEP: (&str, &str) =
    (crate::steady::KEEP, three(shipped!(include_str!("effects/taa_keep.wgsl"))));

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
    let (text, pictured) = match BUILT_IN.iter().chain([&KEEP]).find(|(known, _)| *known == name) {
        Some((_, text)) => (*text, false),
        None => {
            let effect = effects.iter().find(|effect| effect.name == name)?;
            (effect.stage.wgsl.as_str(), !effect.pictures.is_empty())
        }
    };
    let pictures = if pictured { own_pictures(EFFECT_GROUP) } else { String::new() };
    let text = format!(
        "{text}\n{pictures}const BRIGHT_FLOAT: bool = {float};\nconst WHOLE_LEVELS: bool = {whole};\n"
    );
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

/// The module of a pipeline that runs one function over a target (an effect, the engine's
/// or the game's, and an outline's ring) or on a material's quads (`sprite.wgsl`), for its
/// format: what a device compiles as it is, or why there is none. None for any other kind.
pub(crate) fn one_function(
    kind: &crate::graph::PipelineKind,
    materials: &[MaterialSpec],
    effects: &[EffectSpec],
) -> Option<Result<String, String>> {
    use crate::graph::{Format, PipelineKind};
    let float = kind.format() == Format::Rgba16Float;
    Some(match kind {
        PipelineKind::Effect(name, _, whole) => {
            effect_module(effects, name, float, *whole).ok_or_else(|| format!("there is no effect `{name}`"))
        }
        PipelineKind::Ring(_) => Ok(ring_module(float)),
        PipelineKind::Sprite(_, material) => sprite_module(materials, *material)
            .ok_or_else(|| format!("material {material} has no `fragment` to draw sprites with")),
        _ => return None,
    })
}

/// Why [`one_function`]'s module was refused, said of the game's own file and line when
/// `message` points into it.
pub(crate) fn one_refused(
    kind: &crate::graph::PipelineKind,
    materials: &[MaterialSpec],
    effects: &[EffectSpec],
    message: &str,
) -> String {
    match kind {
        crate::graph::PipelineKind::Sprite(_, material) => sprite_refused(materials, *material, message),
        crate::graph::PipelineKind::Effect(name, ..) => effect_refused(effects, name, message),
        _ => effect_refused(effects, "outline", message),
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
///
/// With `sprites` the material is drawn on sprites ([`crate::graph::Graph::sprites`]),
/// which run its `fragment` alone: one with none, or with a `vertex` or a `light`, is refused.
#[cfg(feature = "wgpu")]
pub fn check_material(materials: &[MaterialSpec], name: &str, sprites: bool) -> Result<(), String> {
    let Some(at) = materials.iter().position(|material| material.name == name) else { return Ok(()) };
    let number = at as u32 + 1;
    if !sprites {
        return naga_says(&module(materials, number, false, crate::graph::Lit::default()))
            .map_err(|message| refused(materials, number, &message));
    }
    let material = &materials[at];
    if material.fragment.is_none() || material.vertex.is_some() || material.light.is_some() {
        return Err(format!("material `{name}` is drawn on sprites, in a game whose frame graph draws no meshes, and a sprite runs a material's `fragment` alone: name its file as `fragment`, and no `vertex` or `light`"));
    }
    let wgsl = sprite_module(materials, number).unwrap_or_default();
    naga_says(&wgsl).map_err(|message| sprite_refused(materials, number, &message))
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
#[path = "stage_tests.rs"]
mod tests;
