//! What draws, taken in place while the game runs: a material's or an effect's WGSL, the
//! frame graph of a project file saved since, a model and the files it names beside
//! itself. None of it is in the world, so the game goes on where it was and its checksum
//! does not move. A file that does not load leaves what was drawn as it was: the last good
//! shader, graph or model stays.

use std::path::{Path, PathBuf};

use frost_core::World;

use super::{graph, Painter};
use crate::error::RemoteError;
use crate::project::Project;
use crate::source::Source;

/// What taking a file in place came to: `None` when it is not one of the painter's to
/// take in place (the game is loaded again for it), else whether it was taken in.
pub(crate) type Swapped = Option<Result<(), RemoteError>>;

/// Runs a load of `graph`'s stages and answers its first error, going on past each so
/// every file is read and noted.
fn stages_of(
    graph: &mut frost_gfx::graph::Graph,
    project: &Path,
    read: (&Source, &Path),
    files: &mut Vec<PathBuf>,
) -> Result<(), RemoteError> {
    let mut first = None;
    let keep = &mut |step: Result<(), RemoteError>| {
        if let Err(error) = step {
            first.get_or_insert(error);
        }
        Ok(())
    };
    graph::read_stages(graph, project, read, None, files, keep)?;
    first.map_or(Ok(()), Err)
}

impl Painter {
    /// Takes in `file` when it is the WGSL of one of the graph's materials or effects:
    /// every stage read again and compiled with no device, and the graph drawn with them
    /// from the next frame only when each compiles (`E0456` at the file and line
    /// otherwise, and the last good shader stays).
    pub(crate) fn swap_stage(
        &mut self,
        file: &Path,
        (project, folder, source): (&Path, &Path, &Source),
    ) -> Swapped {
        let graph = &self.drawing.graph;
        let ours = |stage: &frost_gfx::graph::Stage| folder.join(&stage.file) == file;
        let named = graph.materials.iter().any(|m| m.stages().into_iter().flatten().any(ours))
            || graph.effects.iter().any(|effect| ours(&effect.stage));
        if !named {
            return None;
        }
        let mut graph = graph.clone();
        let read = stages_of(&mut graph, project, (source, folder), &mut Vec::new());
        Some(read.map(|()| {
            #[cfg(feature = "render")]
            self.renderer.set_materials(&graph.materials, &graph.effects);
            self.drawing.graph = graph;
            self.drawing.ready = false;
        }))
    }

    /// Draws with the frame graph `new` declares (its `[render]`, `bloom` and `ao`) in
    /// place of the one the game was loaded with: its stages read and compiled, and the
    /// materials, passes and sky the world names checked against it. Refused with the
    /// graph drawn as it was when any of that fails. Each file it reads is put in `files`.
    pub(crate) fn swap_graph(
        &mut self,
        world: &World,
        new: &Project,
        (project, folder, source): (&Path, &Path, &Source),
        files: &mut Vec<PathBuf>,
    ) -> Result<(), RemoteError> {
        let mut drawing = self.drawing.again(new);
        stages_of(&mut drawing.graph, project, (source, folder), files)?;
        if graph::reads_behind(&drawing.graph) {
            drawing.outline();
        }
        #[cfg(feature = "render")]
        {
            let refused =
                |code| move |reason| RemoteError::Material { code, path: project.to_owned(), reason };
            let set = |renderer: &mut frost_render::Renderer, graph: &frost_gfx::graph::Graph| {
                renderer.set_materials(&graph.materials, &graph.effects);
                renderer.set_passes(&graph.passes);
                renderer.set_sky_size(graph.raster.sky);
                renderer.set_lighting(&graph.raster);
            };
            set(&mut self.renderer, &drawing.graph);
            let checked = self
                .renderer
                .check_materials(world)
                .map_err(refused("E0437"))
                .and_then(|()| self.renderer.check_passes(world).map_err(refused("E0449")))
                .and_then(|()| self.renderer.check_sky(world).map_err(refused("E0449")))
                .and_then(|()| self.renderer.check_view_models(world).map_err(refused("E0449")));
            if let Err(error) = checked {
                set(&mut self.renderer, &self.drawing.graph);
                return Err(error);
            }
        }
        #[cfg(not(feature = "render"))]
        let _ = world;
        // The scale in force is the game's, whichever graph it draws through.
        drawing.set_scale(self.drawing.scale);
        drawing.set_fit(self.drawing.fit);
        self.drawing = drawing;
        Ok(())
    }
    /// Draws the game as `tiered`, its project in one of its tiers (`Project::tiered`),
    /// from the next picture on: the graph that tier's `msaa`, `bloom`, `ao` and `shadows`
    /// make, its pipelines made once then, as a change of scale to or from 1 makes its own.
    /// A tier names no file and no material, so the stages read when the game loaded are
    /// the ones drawn with and nothing the world names can be missing.
    pub(crate) fn draw_as(&mut self, tiered: &Project) {
        let mut drawing = self.drawing.again(tiered);
        let (now, read) = (&mut drawing.graph, &self.drawing.graph);
        for material in &mut now.materials {
            if let Some(same) = read.materials.iter().find(|same| same.name == material.name) {
                *material = same.clone();
            }
        }
        for effect in &mut now.effects {
            if let Some(same) = read.effects.iter().find(|same| same.name == effect.name) {
                *effect = same.clone();
            }
        }
        #[cfg(feature = "render")]
        {
            self.renderer.set_passes(&now.passes);
            self.renderer.set_lighting(&now.raster);
        }
        drawing.set_scale(self.drawing.scale);
        drawing.set_fit(self.drawing.fit);
        self.drawing = drawing;
    }
    /// Draws `background` (0xRRGGBB) behind everything from the next frame.
    pub(crate) fn paint_behind(&mut self, background: u32) {
        self.background = frost_gfx::Color::rgb(background);
    }
    /// Takes in `file` when it is a model of the game, or a file a model names beside
    /// itself (its buffers, its pictures): each such model read again with its far
    /// pictures, its pictures read again at the next frame. A model with a rig, or one that gains one, is not taken in
    /// place (its bones are the world's), nor is a ground or a model the physics was given (it reads them).
    pub(crate) fn swap_model(&mut self, file: &Path, folder: &Path, source: &Source) -> Swapped {
        #[cfg(feature = "render")]
        {
            // Models are a 3D game's: a program without 3D has none ([`frost_gfx::Three`]).
            frost_gfx::Three::new()?;
            let grounds: Vec<String> = self.grounds.0.borrow().iter().map(|(name, _)| name.clone()).collect();
            let names: Vec<String> = self
                .renderer
                .model_names()
                .into_iter()
                .filter(|name| {
                    super::shapes::shape(name).is_none()
                        && !grounds.contains(name)
                        && !self.held.contains(name)
                })
                .filter(|name| {
                    let model = folder.join(name);
                    model == file || folder.join(format!("{name}.vmsh")) == file || names_beside(&model, file)
                })
                .collect();
            let rigged =
                |painter: &Self, name: &String| painter.rigged.iter().any(|rigged| rigged.name == *name);
            if names.is_empty() || names.iter().any(|name| rigged(self, name)) {
                return None;
            }
            for name in &names {
                let (_, _, loaded) = self.mesh_from(name, folder, source);
                if let Err(error) = loaded {
                    return Some(Err(error));
                }
                if rigged(self, name) {
                    return None;
                }
            }
            Some(self.far_again(&names, (source, folder)))
        }
        #[cfg(not(feature = "render"))]
        {
            let _ = (file, folder, source);
            None
        }
    }
}

#[cfg(all(feature = "render", feature = "protocol"))]
impl Painter {
    /// Loads each model `world` draws that the game was not loaded with, as its load would, and
    /// puts what it reads among `files`: whether that is all they need. A model with bones needs
    /// more (the world has its skeleton), and one that cannot be read is for the load to say.
    pub(crate) fn more_models(
        &mut self,
        world: &frost_core::World,
        (project, folder, source): (&Path, &Path, &Source),
        files: &mut Vec<std::path::PathBuf>,
    ) -> bool {
        let file = |name: &&str| frost_core::mesh_name_refused(name).is_some();
        let known = self.renderer.model_names();
        let names = self.renderer.mesh_names(world).into_iter().filter(file).map(str::to_owned);
        let names: Vec<String> = names.filter(|name| !known.contains(name)).collect();
        names.iter().all(|name| {
            let (read, beside, loaded) = self.mesh_from(name, folder, source);
            let levels = self.load_levels(name, (folder, source, project), None, files, &mut |step| step);
            for path in std::iter::once(read).chain(beside) {
                if super::shapes::shape(name).is_none() && !files.contains(&path) {
                    files.push(path);
                }
            }
            loaded.and(levels).is_ok() && !self.rigged.iter().any(|rigged| rigged.name == *name)
        })
    }
}

/// Whether the model in the text file `model` (a `.gltf`) names `file` beside itself, by
/// its path from the model's folder in quotes, as a `uri` is written.
#[cfg(feature = "render")]
fn names_beside(model: &Path, file: &Path) -> bool {
    let (Some(near), Some(true)) = (model.parent(), model.extension().map(|end| end == "gltf")) else {
        return false;
    };
    let Ok(from_near) = file.strip_prefix(near) else { return false };
    let named = format!("\"{}\"", frost_platform::slashed(from_near));
    std::fs::read_to_string(model).is_ok_and(|text| text.contains(&named))
}
