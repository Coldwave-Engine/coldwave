//! The project's frame graph as the painter keeps it: what `[render]` declares (or the
//! implicit graph: one pass of layers in 2D, meshes then layers in 3D, with the sky first
//! when a scene gives a thing a `Sky`), and whether the graphics device draws with it yet.

use std::path::{Path, PathBuf};

use frost_gfx::graph::Graph;
use frost_gfx::{Gfx, GfxError};
use toml::de::{DeTable, DeValue};

use crate::error::RemoteError;
use crate::project::Project;

/// What decides whether a step of a load goes on: see `Painter::load_models`.
type Keep<'a> = &'a mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>;

/// The painter's frame graph.
#[derive(Debug)]
pub(crate) struct Drawing {
    pub(crate) graph: Graph,
    /// The graph compiled, and whether the project declares it: for `render.passes` and
    /// what a pixel says of the passes.
    #[cfg(feature = "protocol")]
    pub(crate) compiled: frost_gfx::graph::Compiled,
    #[cfg(feature = "protocol")]
    pub(crate) declared: bool,
    /// Whether the device draws with it: false for a new device, until its first frame.
    pub(crate) ready: bool,
    /// Whether a scene of the game gives a thing a `Sky`: what the implicit 3D graph
    /// draws first, kept for a graph made again from a project file saved since.
    pub(crate) sky: bool,
    /// How large the scene is drawn, of the frame each way (`[render] scale`,
    /// `frame.scale`): under 1, the device draws through [`Graph::scaled`].
    pub(crate) scale: f32,
    /// The most of the window's frame each way its pixel budget lets a scene be drawn
    /// with ([`crate::Session::set_scene_pixels`]): 1 with no budget, or a window within it.
    /// The scene is drawn at the smaller of this and `scale`; the game reads only `scale`.
    pub(crate) fit: f32,
    /// Whether the game can outline a thing: then its graph reads how far ahead each
    /// surface is, which an outline's hull is drawn by ([`Graph::outlined`]).
    pub(crate) outlined: bool,
    /// Whether its lamps can light the fog ([`Graph::fog_lit`]).
    #[cfg(feature = "3d")]
    pub(crate) fog_lit: bool,
    /// Whether a frame can have more lamps than the strongest ([`Graph::many_lit`]).
    #[cfg(feature = "3d")]
    pub(crate) many_lit: bool,
    /// Whether a scatter of it grows kinds round the eye ([`Graph::grown`]).
    #[cfg(feature = "3d")]
    pub(crate) grown: bool,
    /// Whether its camera's lens can blur ([`Graph::lensed`]).
    #[cfg(feature = "3d")]
    pub(crate) lens: bool,
    /// The lowest layer a scene puts a `Backdrop` on: from there up boxes of glass show what
    /// is under it, blurred ([`Graph::glassed`]). None: no glass, the graph as it was.
    pub(crate) glass: Option<i32>,
    /// Whether a scene gives a thing a 2D `Light`: then the graph is lit (`lit2d.rs`).
    #[cfg(feature = "lights2d")]
    pub(crate) lit: bool,
}
impl Drawing {
    pub(crate) fn new(project: &Project, sky: bool) -> Self {
        let implicit = match (project.space, sky) {
            (frost_core::Space::Three, true) => Graph::implicit_sky,
            (frost_core::Space::Three, false) => Graph::implicit_3d,
            (frost_core::Space::Two, _) => Graph::implicit,
        };
        let mut graph = project.render.clone().unwrap_or_else(implicit);
        // A `[render]` of materials alone, or a bloom alone, draws with the implicit passes.
        if graph.passes.is_empty() {
            graph = Graph { materials: graph.materials, raster: graph.raster, ..implicit() };
            if let Some((threshold, strength)) = project.bloom {
                graph = graph.bloomed(threshold, strength, project.space == frost_core::Space::Two);
            }
        }
        // Ambient occlusion, before the passes that draw meshes, the engine's or the game's.
        if let Some((radius, strength)) = project.ao {
            graph = graph.occluded(radius, strength);
        }
        // A flat mirror, before them and after the occlusion, whose passes it leaves alone.
        #[cfg(feature = "mirror")]
        if let Some((y, materials, size)) = project.mirror.clone() {
            graph = graph.mirrored(y, materials, size);
        }
        // Temporal anti-aliasing after both, so it reads the occlusion's distance.
        if let Some(strength) = project.taa {
            graph = graph.steadied(strength);
        }
        #[cfg(feature = "pixel")]
        {
            graph.raster.pixel = project.pixel;
        }
        Self {
            // The project's graph was compiled when it was read, so this one compiles.
            #[cfg(feature = "protocol")]
            compiled: graph
                .compile()
                .unwrap_or_else(|_| Graph::implicit().compile().expect("the implicit graph compiles")),
            #[cfg(feature = "protocol")]
            declared: project.render.is_some(),
            graph,
            ready: false,
            sky,
            scale: 1.0,
            fit: 1.0,
            outlined: false,
            #[cfg(feature = "3d")]
            fog_lit: false,
            #[cfg(feature = "3d")]
            many_lit: false,
            #[cfg(feature = "3d")]
            grown: false,
            #[cfg(feature = "3d")]
            lens: false,
            glass: None,
            #[cfg(feature = "lights2d")]
            lit: false,
        }
    }
    /// What `project` draws the same game with: a sky, outlines, glass, lamps that light the
    /// fog and a lens as this has them, which the game's scenes and scripts asked for.
    pub(crate) fn again(&self, project: &Project) -> Self {
        let mut drawing = Self::new(project, self.sky);
        if self.outlined {
            drawing.outline();
        }
        #[cfg(feature = "3d")]
        if self.fog_lit {
            drawing.light_fog();
        }
        #[cfg(feature = "3d")]
        if self.many_lit {
            drawing.light_many();
        }
        #[cfg(feature = "3d")]
        if self.grown {
            drawing.grow();
        }
        #[cfg(feature = "3d")]
        if self.lens {
            drawing.focus();
        }
        if let Some(layer) = self.glass {
            drawing.glass(layer);
        }
        #[cfg(feature = "lights2d")]
        drawing.light(self.lit);
        drawing
    }
    /// Draws with the graph `made` makes of its own from the next picture on.
    pub(super) fn remake(&mut self, made: impl FnOnce(Graph) -> Graph) {
        self.graph = made(self.graph.clone());
        self.ready = false;
        #[cfg(feature = "protocol")]
        if let Ok(compiled) = self.drawn().compile() {
            self.compiled = compiled;
        }
    }
    /// Draws with a backdrop for glass on `layer` and above ([`Graph::glassed`]): as the
    /// game loads when its scenes give a thing a `Backdrop`.
    pub(crate) fn glass(&mut self, layer: i32) {
        self.glass = Some(layer);
        self.remake(|graph| graph.glassed(layer));
    }
    /// The lowest layer of the things the scenes `named` give a `Backdrop`: its `Rect`'s or
    /// its `Sprite`'s `layer`, a number or a name of `layers`; None when no thing has one.
    /// Scripts are not read to decide it, as for the sky.
    pub(crate) fn glass_layer(named: &[String], layers: &[(String, i32)]) -> Option<i32> {
        fn field<'a>(table: &DeTable<'a>, key: &str) -> Option<DeValue<'a>> {
            table.iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value.get_ref().clone())
        }
        let mut lowest = None::<i32>;
        for text in named.iter().filter(|text| crate::parts::has_key(text, "Backdrop")) {
            let Ok(scene) = DeTable::parse(text) else { continue };
            for (_, thing) in scene.get_ref().iter() {
                let DeValue::Table(thing) = thing.get_ref() else { continue };
                if field(thing, "Backdrop").is_none() {
                    continue;
                }
                let drawn = ["Rect", "Sprite"].iter().find_map(|part| match field(thing, part)? {
                    DeValue::Table(part) => field(&part, "layer"),
                    _ => None,
                });
                let layer = match drawn {
                    Some(DeValue::Integer(layer)) => layer.as_str().parse::<i32>().unwrap_or(0),
                    Some(DeValue::String(name)) => {
                        layers.iter().find(|(known, _)| *known == *name).map_or(0, |(_, at)| *at)
                    }
                    _ => 0,
                };
                lowest = Some(lowest.map_or(layer, |low| low.min(layer)));
            }
        }
        lowest
    }
    /// Draws with what an outline needs from the next picture on ([`Graph::outlined`]): as
    /// the game loads when its scenes or scripts name `Outline`, else the first picture that
    /// outlines a thing, which then makes the graph again, once.
    pub(crate) fn outline(&mut self) {
        if !std::mem::replace(&mut self.outlined, true) {
            self.remake(Graph::outlined);
        }
    }
    /// Draws the light lamps give the fog from the next picture on ([`Graph::fog_lit`]): as the
    /// game loads when its scenes or scripts give a `Light` its `fog`, else the first picture
    /// with such a light, which then makes the graph again, once.
    #[cfg(feature = "3d")]
    pub(crate) fn light_fog(&mut self) {
        if !std::mem::replace(&mut self.fog_lit, true) {
            self.remake(Graph::fog_lit);
        }
    }
    /// Draws the lamps past the strongest from the next picture on ([`Graph::many_lit`]): as the
    /// game loads when a scene of it has more or a script gives a thing a lamp (it may give a
    /// hundred), else the first picture of a world with more, which then makes the graph again,
    /// once. A game lit by no more than those ([`frost_gfx::Raster::lights`]) draws as it was.
    #[cfg(feature = "3d")]
    pub(crate) fn light_many(&mut self) {
        let most = self.graph.raster.lights as usize;
        if !std::mem::replace(&mut self.many_lit, true) && (most == 0 || most > frost_gfx::LIGHTS) {
            self.remake(Graph::many_lit);
        }
    }
    /// Draws what a scatter grows round the eye from the next picture on ([`Graph::grown`]): as
    /// the game loads with such a scatter, else a scene that brings one.
    #[cfg(feature = "3d")]
    pub(crate) fn grow(&mut self) {
        if !std::mem::replace(&mut self.grown, true) {
            self.remake(Graph::grown);
        }
    }
    /// Draws the camera's lens from the next picture on ([`Graph::lensed`]): as the game loads
    /// when its scenes or scripts give a `Camera` its `blur`, else the first picture with one.
    #[cfg(feature = "3d")]
    pub(crate) fn focus(&mut self) {
        if !std::mem::replace(&mut self.lens, true) {
            self.remake(Graph::lensed);
        }
    }
    /// The graph the device draws with: the game's, or, for a scene drawn smaller than
    /// the frame, the game's scaled. A graph with nothing to scale (every 2D game's own)
    /// is the game's at any scale.
    pub(crate) fn drawn(&self) -> std::borrow::Cow<'_, Graph> {
        let scaled = if self.drawn_scale() < 1.0 { self.graph.scaled() } else { None };
        scaled.map_or(std::borrow::Cow::Borrowed(&self.graph), std::borrow::Cow::Owned)
    }

    /// How large the scene is drawn, of the frame each way: the game's scale, or less in a
    /// window whose pixel budget it would pass.
    fn drawn_scale(&self) -> f32 {
        self.scale.min(self.fit)
    }

    /// Draws the scene at `scale` of the frame each way from the next picture on.
    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.rescale(|drawing| drawing.scale = scale);
    }

    /// Draws the scene at most `fit` of the frame each way from the next picture on.
    pub(crate) fn set_fit(&mut self, fit: f32) {
        if fit != self.fit {
            self.rescale(|drawing| drawing.fit = fit);
        }
    }

    /// Changes the scale the scene is drawn at by `change`.
    fn rescale(&mut self, change: impl FnOnce(&mut Self)) {
        let was = self.drawn_scale() < 1.0;
        change(self);
        // Only to or from the frame's own size is another graph: its pipelines are made
        // then, once, and no other change of scale compiles anything.
        if (self.drawn_scale() < 1.0) != was {
            self.ready = false;
        }
        #[cfg(feature = "protocol")]
        if let Ok(compiled) = self.drawn().compile() {
            self.compiled = compiled;
        }
    }

    /// Reads the WGSL file of each of the graph's materials and effects and compiles it with no
    /// device, so one that does not compile is refused at its file and line in naga's words
    /// (`E0456`) wherever the game is loaded natively: a check, a run, a served game taking in
    /// a save, an export for the browser. Not in a page, whose game an export or `frost dev`
    /// checked so: a second parse before the first picture. `project` is the project file, for
    /// the error. Each file read is put in `files`; each outcome goes through `keep`.
    pub(crate) fn read_stages(
        &mut self,
        project: &Path,
        read: (&crate::source::Source, &Path),
        passed: Option<&Graph>,
        files: &mut Vec<PathBuf>,
        keep: Keep<'_>,
    ) -> Result<(), RemoteError> {
        read_stages(&mut self.graph, project, read, passed, files, keep)?;
        self.ready = false;
        // A material that reads how far behind it the next whole surface is (`behind`, a
        // water's depth) is drawn with the pass that draws it, as an outline is.
        if reads_behind(&self.graph) {
            self.outline();
        }
        Ok(())
    }

    /// Makes the graph the one `gfx` draws with, once for each device: its pipelines are
    /// built before the first frame it draws.
    pub(crate) fn ready(&mut self, gfx: &mut Gfx) -> Result<(), GfxError> {
        if !self.ready {
            gfx.use_graph(&self.drawn())?;
            self.ready = true;
        }
        // A graph that is not scaled keeps its targets the frame's size.
        let scale = self.drawn_scale();
        let scaled = scale < 1.0 && self.graph.scaled().is_some();
        gfx.set_scale(if scaled { scale } else { 1.0 });
        Ok(())
    }
}

#[cfg(feature = "protocol")]
impl Drawing {
    /// `W0470` for each function of a material or an effect that asks for what WebGL2 has not,
    /// with its line: a page is drawn with WebGL2 in a browser that has no WebGPU, and nothing
    /// else says it before a player's browser does.
    pub(crate) fn not_in_webgl2(&self) -> Vec<(&str, usize, String)> {
        let graph = &self.graph;
        let materials = graph.materials.iter().flat_map(|material| {
            let then = "what it is on is drawn with the plain material there";
            material
                .stages()
                .into_iter()
                .flatten()
                .map(move |stage| (stage, "material", &material.name, then))
        });
        let effects = graph
            .effects
            .iter()
            .map(|effect| (&effect.stage, "effect", &effect.name, "the picture is shown without it there"));
        materials
            .chain(effects)
            .filter_map(|(stage, kind, name, then)| {
                let (file, line, lacked) = stage.not_in_webgl2()?;
                Some((file, line, format!(
                    "W0470 {file} line {line}: {kind} `{name}` asks for `{lacked}`, which WebGL2 has not. A web page is drawn with WebGL2 in a browser that has no WebGPU, and {then}. Do without it (a picture's size is `textureDimensions`, a number the material can be given is in `p`), or leave it if the game is not for the web."
                )))
            })
            .collect()
    }
}

/// Whether a material of `graph` calls `behind` (`shaders/occlusion.wgsl`), once its stages
/// are read.
pub(crate) fn reads_behind(graph: &Graph) -> bool {
    let mut stages = graph.materials.iter().flat_map(frost_gfx::graph::MaterialSpec::stages).flatten();
    stages.any(|stage| stage.wgsl.contains("behind("))
}

/// What a check says of each material of `graph` but those that `passed` has word for word: each
/// on a thread of its own, for one takes some ten milliseconds and a load waits for them all.
#[cfg(all(feature = "wgpu", not(target_family = "wasm")))]
fn check_materials(graph: &Graph, passed: Option<&Graph>) -> Vec<Result<(), String>> {
    let (materials, sprites) = (&graph.materials, graph.sprites());
    let passed = passed.filter(|passed| passed.sprites() == sprites).map(|passed| &passed.materials);
    std::thread::scope(|threads| {
        let mut checks = Vec::new();
        for (at, material) in materials.iter().enumerate() {
            if passed.and_then(|passed| passed.get(at)) != Some(material) {
                let check = move || frost_gfx::graph::check_material(materials, &material.name, sprites);
                checks.push(threads.spawn(check));
            }
        }
        checks.into_iter().map(|check| check.join().expect("a check ends")).collect()
    })
}

/// [`Drawing::read_stages`] of a graph that is not drawn yet: one a served game is about
/// to take in place of its own, kept only when every stage compiles. What stands word for word
/// in `passed`, a graph that compiled, is not compiled again.
pub(crate) fn read_stages(
    graph: &mut Graph,
    project: &Path,
    (source, folder): (&crate::source::Source, &Path),
    passed: Option<&Graph>,
    files: &mut Vec<PathBuf>,
    keep: Keep<'_>,
) -> Result<(), RemoteError> {
    let materials = &mut graph.materials;
    for stage in materials.iter_mut().flat_map(frost_gfx::graph::MaterialSpec::stages_mut) {
        let Some(stage) = stage else { continue };
        let file = folder.join(&stage.file);
        if let Some(wgsl) = super::load::keep_read(keep, source.read(&file))? {
            stage.wgsl = wgsl;
        }
        if !files.contains(&file) {
            files.push(file);
        }
    }
    let refused = |reason| RemoteError::Material { code: "E0456", path: project.to_owned(), reason };
    #[cfg(all(feature = "wgpu", not(target_family = "wasm")))]
    for checked in check_materials(graph, passed) {
        keep(checked.map_err(refused))?;
    }
    for at in 0..graph.effects.len() {
        let file = folder.join(&graph.effects[at].stage.file);
        if let Some(wgsl) = super::load::keep_read(keep, source.read(&file))? {
            graph.effects[at].stage.wgsl = wgsl;
            #[cfg(all(feature = "wgpu", not(target_family = "wasm")))]
            if passed.is_none_or(|passed| passed.effects.get(at) != graph.effects.get(at)) {
                let effects = &graph.effects;
                keep(frost_gfx::graph::check_effect(effects, &effects[at].name).map_err(refused))?;
            }
        }
        if !files.contains(&file) {
            files.push(file);
        }
    }
    #[cfg(any(not(feature = "wgpu"), target_family = "wasm"))]
    let _ = (refused, passed);
    Ok(())
}

/// The scales a window's scene is drawn at under a pixel budget, largest first: exact
/// ratios, so the scene's pixels land on the window's evenly when it is brought up (at
/// 0.5 each is two by two of the window's), where a scale such as 0.54 lays them unevenly
/// and a small bright highlight shimmers as things move. The last is the renderer's
/// least ([`frost_core::SCALE_LEAST`]): no budget draws fewer.
pub const SCENE_SCALES: [f32; 3] = [1.0, 0.75, frost_core::SCALE_LEAST];

/// The scale a window of `window` pixels draws its scene at within `budget` of them (0:
/// all of them): the largest of [`SCENE_SCALES`] that fits, else the least.
pub fn scene_scale(window: u64, budget: u64) -> f32 {
    let fits = |scale: &&f32| budget == 0 || (window as f64 * f64::from(**scale).powi(2)) <= budget as f64;
    SCENE_SCALES.iter().find(fits).copied().unwrap_or(frost_core::SCALE_LEAST)
}

impl super::Painter {
    /// Draws the game's scene at `scale` of the frame each way from the next picture on
    /// (`[render] scale`, `frame.scale`): nothing of the world, and no pick, follows it.
    pub(crate) fn set_scale(&mut self, scale: f32) {
        self.drawing.set_scale(scale);
    }

    /// The game's step clock, which a material reads as `clock()`: the seconds of the step
    /// it is at, so a frame put back draws the same.
    pub(crate) fn set_clock(&mut self, time: &frost_core::FixedTime) {
        self.set_clock_back(time, 0.0);
    }

    /// The same `back` of a step before it: a picture drawn between two steps
    /// (`session/screen/between.rs`) reads the clock of its moment.
    pub(crate) fn set_clock_back(&mut self, time: &frost_core::FixedTime, back: f32) {
        #[cfg(feature = "render")]
        self.renderer
            .set_clock(((time.steps() as f64 - f64::from(back)) * f64::from(time.step_seconds())) as f32);
        #[cfg(feature = "render")]
        self.swing_clock(time.steps(), back);
        #[cfg(all(feature = "render", feature = "baked"))]
        self.renderer.set_steps(time.steps());
        #[cfg(not(feature = "render"))]
        let _ = (time, back);
    }

    /// The next picture is a still (`Session::still`): of the world alone (`Renderer::still`), and
    /// from the settled set of the game's pictures (`arriving.rs`).
    pub(crate) fn still(&mut self) {
        #[cfg(feature = "render")]
        {
            self.arriving.still = true;
            self.renderer.still();
        }
    }

    /// The next picture is the last one drawn again (`Gfx::draw_again`).
    pub(crate) fn again(&mut self) {
        #[cfg(feature = "render")]
        self.renderer.again();
    }

    /// Draws the scene of a window `width` by `height` pixels with at most `budget` of
    /// them from the next picture on, as a smaller scale would (0: with all of them). Only
    /// the picture changes: the game's `frame.scale` reads what it asked.
    pub(crate) fn fit_window(&mut self, (width, height): (u32, u32), budget: u64) {
        self.drawing.set_fit(scene_scale(u64::from(width) * u64::from(height), budget));
    }

    /// The pictures a second the game asks for (0: as many as the display shows), which a
    /// `Text` whose `source` is `"fps"` shows where none is measured: in a picture taken
    /// off-screen, the same on every machine. For 0, the steps' 60.
    pub(crate) fn set_rate(&mut self, fps: u16) {
        #[cfg(feature = "render")]
        self.renderer.set_rate(if fps > 0 { u32::from(fps) } else { crate::game::STEP_HZ });
        #[cfg(not(feature = "render"))]
        let _ = fps;
    }

    /// The line a `Text` whose `source` is `"error"` shows (`fatal`).
    pub(crate) fn set_error(&mut self, line: &str) {
        #[cfg(feature = "render")]
        self.renderer.set_error(line);
        #[cfg(not(feature = "render"))]
        let _ = line;
    }

    /// Has `gfx` begin every pipeline the game is drawn with, and draws nothing: they are
    /// built beside the caller, so one who asks before the first picture is asked for
    /// (`frost serve`) has them ready, or nearly, when it is.
    pub(crate) fn warm(&mut self, gfx: &mut Gfx) -> Result<(), GfxError> {
        self.drawing.ready(gfx)?;
        #[cfg(feature = "render")]
        self.warm_variants(gfx);
        Ok(())
    }

    /// Makes the game's graph what its scenes and scripts say it can draw asks of it: how far
    /// ahead each surface is, for an outline or a speck that fades before one, the light
    /// lamps give the fog, and the camera's lens.
    #[cfg(feature = "render")]
    pub(crate) fn as_it_can_draw(&mut self) {
        if self.can_draw.ahead() {
            self.drawing.outline();
        }
        #[cfg(feature = "3d")]
        if self.can_draw.fog_lights {
            self.drawing.light_fog();
        }
        #[cfg(feature = "3d")]
        if self.can_draw.many {
            self.drawing.light_many();
        }
        #[cfg(feature = "3d")]
        if self.can_draw.lens {
            self.drawing.focus();
        }
    }

    /// Works a physical sky out whole for this moment, as a picture read back must have it;
    /// a frame drawn as a window draws it builds the sky again only when it changed.
    pub(crate) fn settle_sky(&mut self, world: &frost_core::World) {
        #[cfg(feature = "render")]
        self.renderer.settle_sky(world, self.camera);
        #[cfg(not(feature = "render"))]
        let _ = world;
    }
}

/// What a 3D game's scene (`scene`) or script `text` says it can draw that is drawn with
/// variants of the lit pipelines, which the device makes as the game loads
/// ([`frost_gfx::Warm`]; `Painter::warm_variants`): an outline, a physical sky, a thing
/// blended, one faded by its `Opacity` or see-through and writing depth; and what the game's graph is made for: a speck that fades before a surface or a
/// decal, which read how far ahead each is, a lamp that lights the fog, more lamps than the
/// strongest, and the camera's lens. A scene says it exactly, by its keys; a script by naming
/// the component or the value, which it must do to give a thing one, and one that gives a lamp
/// may give any number of them. A script that builds such a name from parts is not seen: its first frame
/// that draws it makes them then, which a profile names (`pipeline.late`).
#[cfg(feature = "render")]
pub(crate) fn drawn_with(text: &str, scene: bool) -> frost_gfx::Warm {
    let blended = ["blend", "add", "premultiplied"].iter().any(|word| text.contains(&format!("\"{word}\"")));
    let physical = text.contains("\"physical\"") || text.contains("look") || text.contains("picture");
    let names = |part: &str| if scene { super::has_key(text, part) } else { text.contains(part) };
    frost_gfx::Warm {
        outline: names("Outline"),
        sky: names("Sky") && (physical || !scene),
        doors: names("Opacity") || (blended && text.contains("\"write\"")),
        over: blended,
        #[cfg(feature = "3d")]
        fades: text.contains("depth_fade") || text.contains(frost_core::DECAL),
        #[cfg(feature = "3d")]
        fog_lights: super::said::gives(text, "Light", "fog"),
        #[cfg(feature = "3d")]
        many: if scene {
            super::said::lamps(text).count() > frost_gfx::LIGHTS
        } else {
            super::said::spawns_lamps(text)
        },
        #[cfg(feature = "3d")]
        lens: super::said::gives(text, "Camera", "blur"),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_fades_by_its_opacity_or_writes_depth_see_through_has_its_pipelines_made_at_load() {
        let fades = |text: &str, scene: bool| drawn_with(text, scene).doors;
        assert!(fades("[ghost]\nOpacity = { alpha = 0.5 }\n", true));
        assert!(fades("[ghost.Opacity]\nalpha = 0.5\n", true));
        assert!(fades("set(ghost, \"Opacity.alpha\", 0.5)", false));
        assert!(fades("[pane]\nMesh = { file = \"box\", blend = \"blend\", depth = \"write\" }\n", true));
        assert!(!fades("# Opacity\n[beam]\nMesh = { file = \"box\", blend = \"add\" }\n", true));
    }

    #[test]
    fn a_window_past_its_pixel_budget_draws_its_scene_smaller_and_the_game_s_scale_stays() {
        let project = Project { space: frost_core::Space::Three, ..Project::default() };
        let mut drawing = Drawing::new(&project, false);
        drawing.set_scale(0.8);
        drawing.ready = true;
        // 4800 by 2600 within 2560 by 1440: 0.5 each way (0.54 fits, but is no even
        // ratio), under the game's 0.8.
        drawing.set_fit(scene_scale(4800 * 2600, 2560 * 1440));
        assert_eq!(drawing.drawn_scale(), 0.5);
        assert_eq!(drawing.scale, 0.8, "the game reads what it asked");
        assert!(drawing.ready, "from one scale under 1 to another compiles nothing");
        // A window within its budget is drawn at the game's own scale.
        drawing.set_fit(1.0);
        assert_eq!(drawing.drawn_scale(), 0.8);
        // At the game's 1, a budget is what makes the scaled graph, once.
        drawing.set_scale(1.0);
        assert!(!drawing.ready);
        assert!(drawing.drawn().passes.iter().all(|pass| pass.name != "frame.scale"));
        drawing.set_fit(0.6);
        assert!(drawing.drawn().passes.iter().any(|pass| pass.name == "frame.scale"));
    }

    #[test]
    fn a_budget_draws_a_scene_at_an_even_ratio_and_never_under_the_least() {
        let window = 4800 * 2600;
        assert_eq!(scene_scale(window, 0), 1.0, "no budget");
        assert_eq!(scene_scale(window, window), 1.0);
        assert_eq!(scene_scale(window, window * 9 / 16), 0.75);
        assert_eq!(scene_scale(window, window * 9 / 16 - 1), 0.5);
        assert_eq!(scene_scale(window, 1280 * 720), 0.5, "the renderer draws no fewer");
    }
}
