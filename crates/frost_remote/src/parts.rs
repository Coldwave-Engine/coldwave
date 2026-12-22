//! The subsystems a game may be built without, each behind one small type, so the rest
//! of the crate is written once. A program built without the `script` feature carries no
//! script host and refuses a project that names scripts; one built without `render`
//! carries no renderer and shows the background only.

use std::path::Path;

use frost_core::{World, WorldError};
use frost_gfx::{Camera, Color, Gfx, GfxError, Presented, Surface, Target};

use crate::error::RemoteError;

/// One function on the way to a script's write, as blame names it.
#[cfg(all(feature = "protocol", feature = "script"))]
pub(crate) use frost_script::Written;

/// A game with no scripts has no script writes: this is never made.
#[cfg(all(feature = "protocol", not(feature = "script")))]
pub(crate) struct Written {
    pub(crate) chunk: String,
    pub(crate) line: u32,
    pub(crate) defined: u32,
    pub(crate) code: Option<std::rc::Rc<str>>,
}

#[cfg(all(feature = "protocol", not(feature = "script")))]
impl Written {
    pub(crate) fn text(&self) -> Option<String> {
        None
    }
}
use crate::project::Project;
pub(crate) use interface::Interface;

/// The physics' components.
const PHYSICS: [&str; 5] = ["Body", "Collider", "TileCollider", "Mover", "Joint"];

/// Whether a game has the physics: its project file has a `[physics]` table, or one of
/// its scenes gives an entity one of the physics' components. Scenes are data and
/// their keys say it exactly; what a script may do is not guessed at, so a game whose
/// scripts alone make colliders writes the table. Decided once, over every scene of
/// the project, before anything is declared, so the order of a world's components
/// never hangs on which scene is loaded first.
pub(crate) fn physical<'a>(project: &Project, mut scenes: impl Iterator<Item = &'a String>) -> bool {
    // A `Vehicle` is the physics' in a 3D game, unless the game declares one of its own
    // (which a game with physics then has to rename).
    let own = project.components.iter().any(|schema| schema.name() == "Vehicle");
    let car = project.space == frost_core::Space::Three && !own;
    let named = |scene: &String| {
        PHYSICS.iter().any(|word| has_key(scene, word)) || (car && has_key(scene, "Vehicle"))
    };
    project.physical || scenes.any(named)
}

/// Whether a game is drawn in 3D: its project file says `space = "3d"`, or its `[render]`
/// graph has a pass that draws meshes, how far ahead they are, or a sky (which a 2D game may
/// declare), or runs ambient occlusion (`ao`, `ao_blur`), which reads how far ahead they are, or it caps its lights (`[render] lights`). Read from the project file alone: a 2D world declares none of the components
/// 3D is drawn from (`Mesh`, `Light`, `Sky`, `Pose`...), so no scene or script of a game
/// this is false for can give a thing one. `frost export` gives the player of a game this
/// is true for the `3d` feature, and a player without it refuses the game (`E0605`).
#[cfg(any(feature = "protocol", not(feature = "3d")))]
pub(crate) fn three(project: &Project) -> bool {
    use frost_gfx::graph::Work;
    let drawn = |work: &Work| match work {
        Work::Meshes | Work::Distance | Work::Sky => true,
        Work::Effect { name, .. } => name == "ao" || name == "ao_blur" || name == "taa",
        _ => false,
    };
    // A game that caps its point and spot lights (`[render] lights`, a tier's): a key only
    // a program that draws 3D knows.
    #[cfg(feature = "3d")]
    if (0..=project.tiers.len() as u8)
        .any(|tier| project.tiered(tier).render.as_ref().is_some_and(|graph| graph.raster.lights != 0))
    {
        return true;
    }
    project.space == frost_core::Space::Three
        || project.render.as_ref().is_some_and(|graph| graph.passes.iter().any(|pass| drawn(&pass.work)))
}

#[cfg(feature = "protocol")]
impl crate::Session {
    /// Whether the game is drawn in 3D (`three`): `frost export` gives its player `3d`.
    pub fn three(&self) -> bool {
        self.game.three
    }
}

/// A scene that gives a thing a `Vehicle` in a 2D game, where nothing declares one, is
/// refused in words that say what a 2D game has instead (`E0459`): `error` is what the
/// scene loader said of `file`.
pub(crate) fn flat_vehicle(
    world: &World,
    file: &std::path::Path,
    error: &frost_scene::SceneError,
) -> Option<RemoteError> {
    let frost_scene::SceneError::UnknownComponent { entity, component, line, .. } = error else {
        return None;
    };
    let flat = world.component("Transform").and_then(|transform| world.field(transform, "z")).is_none();
    (component == "Vehicle" && flat).then(|| RemoteError::Vehicle {
        code: "E0459",
        at: Some((file.to_owned(), *line)),
        problem: format!(
            "`{entity}` has a `Vehicle`, which is a 3D game's part (`space = \"3d\"` in the project file). In a 2D game a car is a body and its wheels, each a round `Collider` with a `Body`, held to the car by a `Joint` of kind \"wheel\": the joint's `speed` and `power` drive it, and its `spring` is the suspension."
        ),
    })
}

/// Whether a scene's text has the component `word` as a key: given a value
/// (`Collider = {`) or as the last part of a table's name (`[level.Tilemap]`).
pub(crate) fn has_key(text: &str, word: &str) -> bool {
    lines_with(text, word).any(|line| {
        let line = line.trim();
        let given = line.strip_prefix(word).is_some_and(|rest| rest.trim_start().starts_with('='));
        let table = line.strip_prefix('[').and_then(|rest| rest.split(']').next());
        given || table.is_some_and(|name| name.trim().rsplit('.').next().map(str::trim) == Some(word))
    })
}

/// Whether a scene's text gives an entity a `Node`: a line that starts with the word.
pub(crate) fn has_node(text: &str) -> bool {
    let rest =
        |line: &str| line.trim_start().strip_prefix("Node").map(|rest| rest.trim_start().starts_with('='));
    lines_with(text, "Node").any(|line| rest(line) == Some(true))
}

/// The lines of `text` that hold `word`, each as `str::lines` gives it but for a `\r`
/// before its end, which every test of a line here trims: only such a line can pass one,
/// so a search for the word stands for a walk over every line of a scene of a million things.
fn lines_with<'t>(text: &'t str, word: &'t str) -> impl Iterator<Item = &'t str> {
    text.match_indices(word).map(move |(at, _)| {
        let start = text[..at].rfind('\n').map_or(0, |end| end + 1);
        let end = text[at..].find('\n').map_or(text.len(), |end| at + end);
        &text[start..end]
    })
}

mod animation;
pub(crate) use animation::Animation;
mod interface;
mod physics;
mod sounds;
#[cfg(all(feature = "protocol", feature = "terrain"))]
mod terrains;
#[cfg(feature = "net")]
pub(crate) use physics::KeptPhysics;
pub(crate) use physics::Physics;
pub(crate) use sounds::Sounds;

mod atlases;
#[cfg(all(feature = "render", feature = "basis"))]
pub(crate) mod basis;
#[cfg(all(feature = "protocol", feature = "render"))]
pub(crate) use atlases::head as picture_head;
#[cfg(feature = "aseprite")]
pub(crate) use atlases::is_atlas;
#[cfg(feature = "protocol")]
pub(crate) use atlases::tag_clip_name;
#[cfg(all(feature = "render", feature = "baked"))]
pub(crate) mod baking;
#[cfg(feature = "protocol")]
mod drawn;
mod graph;
pub use graph::{scene_scale, SCENE_SCALES};
mod grounds;
mod included;
#[cfg(test)]
mod keys_tests;
pub(crate) mod load;
#[cfg(all(feature = "render", feature = "protocol"))]
mod painted;
#[cfg(feature = "render")]
mod scatters;
mod swap;
#[cfg(test)]
pub(crate) use load::LOADED;
#[cfg(feature = "render")]
mod arriving;
#[cfg(feature = "render")]
mod levels;
#[cfg(feature = "render")]
pub(crate) mod meshes;
#[cfg(feature = "render")]
mod posing;
#[cfg(feature = "render")]
pub(crate) mod shapes;
#[cfg(feature = "render")]
mod skins;
#[cfg(feature = "protocol")]
pub(crate) use drawn::{Drawn, VIEW_MOST};

mod scripts;
pub(crate) use scripts::Scripts;

/// Reads a file a model names beside it, by that name: whole, or its first bytes.
#[cfg(feature = "render")]
type Reader<'a> = &'a dyn Fn(&str) -> Result<Vec<u8>, String>;

/// What draws the world.
pub(crate) struct Painter {
    #[cfg(feature = "render")]
    pub(crate) renderer: frost_render::Renderer,
    /// The names of the project's text styles.
    styles: Vec<String>,
    /// The versions of the world's picture and style names ([`World::version`]) at which
    /// [`Painter::check_images`] last found every one of them loaded. Pictures and
    /// styles are only ever added, so until a name is written the answer stands.
    #[cfg(feature = "render")]
    checked: std::cell::Cell<Option<[u64; 11]>>,
    /// The pictures on their way ([`Painter::on_its_way`]), each with whether the world has
    /// named it yet, which is said once.
    #[cfg(feature = "render")]
    on_its_way: std::cell::RefCell<Vec<(String, bool)>>,
    /// When every `Mesh` was last found to name a model handed over.
    #[cfg(feature = "render")]
    models_known: std::cell::Cell<Option<frost_render::ModelsKnown>>,
    /// The colour behind everything.
    background: Color,
    /// The view every picture is drawn with: the whole frame, one unit to a pixel, the
    /// origin at the bottom-left.
    camera: Camera,
    /// The frame's own view, kept while an eye's picture of another size is asked.
    own: Option<Camera>,
    /// The picture's size while frame.capture's `fill` is asked: the frame fills it, no bars.
    fill: Option<(u32, u32)>,
    pub(crate) drawing: graph::Drawing,
    /// The grounds the world's `Ground` parts name, by name, as cooked (`grounds.rs`).
    pub(crate) grounds: grounds::Kept,
    /// The tags of each Aseprite file loaded as an atlas, by its name, as the cook made
    /// them clips: the game's clips `STEM/TAG` (`atlases.rs`).
    #[cfg(all(feature = "protocol", feature = "render"))]
    pub(crate) tags: Vec<(String, Vec<frost_assets::aseprite::TagClip>)>,
    /// The models the physics was given for a 3D `Collider` of shape "mesh" or "hull"
    /// (`load.rs`), which a save does not take in place: the physics reads them.
    #[cfg(feature = "render")]
    pub(crate) held: Vec<String>,
    /// The view ring's pictures: every model picture named, what of each is on the device
    /// and what is on its way (`arriving.rs`). None is read before something is drawn.
    #[cfg(feature = "render")]
    pub(crate) arriving: arriving::Levels,
    /// Every model picture named, by name, where its bytes are (in place in its model's
    /// blob, or its file beside it), kept when it is handed to the renderer: what the bake
    /// reads a surface's colour and glow from, whatever was drawn before it
    /// (`parts/baking.rs`). A tool's alone: a player bakes nothing.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pictures: Vec<(String, meshes::Due)>,
    /// Sprites' pictures and atlases' pages in blocks, as KTX2 files, each made into the
    /// device's blocks when something is first drawn (`Painter::pictures_turn`).
    #[cfg(all(feature = "render", feature = "basis"))]
    blocks_due: Vec<(String, Vec<u8>)>,
    /// The game's pictures by kind, and whether any is a KTX2 file (`basis.rs`).
    #[cfg(all(feature = "render", feature = "basis"))]
    pub(crate) kinds: basis::Kinds,
    /// What each model's parts are called in its file, by the model's name.
    #[cfg(feature = "render")]
    named: Vec<(String, Vec<meshes::Named>)>,
    /// The files the cook read for the models' rigs (a rig file, the library its clips are
    /// from, each of the library's own with the library): `frost export` ships none of them,
    /// their clips being in the cooked models.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub(crate) rig_files: Vec<(std::path::PathBuf, Option<std::path::PathBuf>)>,
    /// Each model with a rig, kept to pose from (`posing.rs`).
    #[cfg(feature = "render")]
    rigged: Vec<posing::Rigged>,
    /// The project's blends, which a pose may name: shared with the world's skeletons.
    #[cfg(feature = "render")]
    pub(crate) blends: std::sync::Arc<[frost_core::Blend]>,
    /// What the game's scenes and scripts say it can draw ([`graph::drawn_with`]): with its models,
    /// the list of variants the device makes as it loads (`Painter::warm_variants`).
    #[cfg(feature = "render")]
    pub(crate) can_draw: frost_gfx::Warm,
    /// The pool of posed models, and the one each posed thing, by slot, was drawn as last.
    #[cfg(feature = "render")]
    slots: Vec<posing::Slot>,
    #[cfg(feature = "render")]
    drawn_as: Vec<(u32, usize)>,
    /// A pose asked for the pictures of one answer (`frame.capture {pose}`): a thing's slot,
    /// the clip and the time it is drawn at in place of its `Pose`.
    #[cfg(feature = "render")]
    pose_asked: Option<(u32, String, f32)>,
    /// How a game with baked light lights each scene as it starts (`[render.baked]`).
    #[cfg(all(feature = "render", feature = "baked"))]
    pub(crate) light: Option<baking::Lighting>,
}

impl Painter {
    /// Draws boxes of glass on `layer` and above over what is under it, blurred
    /// ([`graph::Drawing::glass`]).
    pub(crate) fn glass(&mut self, layer: i32) {
        self.drawing.glass(layer);
        #[cfg(feature = "render")]
        self.renderer.set_passes(self.drawing.graph.passes.iter().map(|pass| pass.name.clone()).collect());
    }

    /// Declares in `world` the components that are drawn, for a frame of the project's
    /// size and background colour, with pictures sampled the way the project says; `sky`
    /// when a scene of a 3D game gives a thing a `Sky`.
    pub(crate) fn new(
        world: &mut World,
        project: &Project,
        fonts: bool,
        sky: bool,
    ) -> Result<Self, WorldError> {
        #[cfg(not(feature = "render"))]
        let _ = (world, fonts);
        #[cfg(feature = "render")]
        let renderer = {
            let mut renderer = frost_render::Renderer::in_space(world, fonts, project.space)?;
            renderer.set_filter(project.filter);
            #[cfg(feature = "pixel")]
            renderer.set_pixel(project.pixel);
            renderer.set_ui_fit(project.ui.as_ref().map_or(0, |ui| ui.fit));
            renderer.set_sky_size(project.render.as_ref().map_or(0, |graph| graph.raster.sky));
            renderer.set_lighting(
                project.render.as_ref().map_or(&frost_gfx::Raster::default(), |graph| &graph.raster),
            );
            let graph = project.render.as_ref();
            let effects = graph.map_or(&[][..], |graph| &graph.effects);
            renderer.set_materials(graph.map_or(&[][..], |graph| &graph.materials), effects);
            renderer.set_lods(project.lods.0, project.lods.1, project.lods.2);
            renderer.set_shadow_levels(project.lods.3);
            for skin in &project.skins {
                let points = skin.points.iter();
                let points =
                    points.map(|(at, bones)| frost_render::SkinPoint { at: *at, bones: bones.clone() });
                let made = frost_render::Skin {
                    image: skin.image.clone(),
                    points: points.collect(),
                    triangles: skin.triangles.clone(),
                };
                renderer.set_skin(&skin.name, made);
            }
            renderer.set_phone(frost_platform::PHONE);
            #[cfg(feature = "terrain")]
            renderer.set_terrains(
                project.terrains.iter().map(|spec| (spec.image.clone(), spec.set.clone())).collect(),
            );
            renderer
        };
        let drawing = graph::Drawing::new(project, sky);
        #[cfg(feature = "render")]
        let mut renderer = renderer;
        #[cfg(feature = "render")]
        renderer.set_passes(drawing.graph.passes.iter().map(|pass| pass.name.clone()).collect());
        // A 2D game's materials are drawn on its things, each with a `Material` of eight
        // numbers: declared only in a game whose graph has some, so every other game's parts
        // keep their ids (a 3D game's meshes declared its own).
        #[cfg(feature = "render")]
        if drawing.graph.sprites() && world.component("Material").is_none() {
            world.declare(frost_render::material_schema(8))?;
        }
        let (width, height) = project.size;
        Ok(Self {
            #[cfg(feature = "render")]
            renderer,
            #[cfg(feature = "render")]
            checked: std::cell::Cell::new(None),
            #[cfg(feature = "render")]
            on_its_way: Default::default(),
            #[cfg(feature = "render")]
            models_known: std::cell::Cell::new(None),
            styles: project.fonts.iter().map(|font| font.name.clone()).collect(),
            background: Color::rgb(project.background),
            camera: Camera { left: 0.0, right: width as f32, bottom: 0.0, top: height as f32 },
            own: None,
            fill: None,
            drawing,
            grounds: grounds::Kept::default(),
            #[cfg(all(feature = "protocol", feature = "render"))]
            tags: Vec::new(),
            #[cfg(feature = "render")]
            held: Vec::new(),
            #[cfg(feature = "render")]
            arriving: arriving::Levels::new(project.view),
            #[cfg(all(feature = "render", feature = "protocol"))]
            pictures: Vec::new(),
            #[cfg(all(feature = "render", feature = "basis"))]
            blocks_due: Vec::new(),
            #[cfg(all(feature = "render", feature = "basis"))]
            kinds: basis::Kinds::default(),
            #[cfg(feature = "render")]
            named: Vec::new(),
            #[cfg(all(feature = "render", feature = "protocol"))]
            rig_files: Vec::new(),
            #[cfg(feature = "render")]
            rigged: Vec::new(),
            #[cfg(feature = "render")]
            blends: std::sync::Arc::from(Vec::new()),
            #[cfg(feature = "render")]
            can_draw: frost_gfx::Warm::default(),
            #[cfg(feature = "render")]
            slots: Vec::new(),
            #[cfg(feature = "render")]
            drawn_as: Vec::new(),
            #[cfg(feature = "render")]
            pose_asked: None,
            #[cfg(all(feature = "render", feature = "baked"))]
            light: None,
        })
    }

    /// The pictures the models loaded read, by their names from the project's folder:
    /// each read when the model loads, so never one a web page fetches later (`later.rs`).
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub(crate) fn model_pictures(&self) -> impl Iterator<Item = &str> {
        self.pictures.iter().map(|(name, _)| name.as_str())
    }

    /// [`Self::image_names`] of a world a load scans, noting those its use may need as
    /// pixels (a `Repeat`'s part, a light's cookie, a sky: `Kinds::uses`), so a load that
    /// scans every scene's world holds them so whichever scene shows them.
    pub(crate) fn scanned_images(&mut self, world: &World) -> Vec<String> {
        #[cfg(all(feature = "render", feature = "basis"))]
        {
            let repeated =
                self.renderer.repeated_parts(world).into_iter().map(|(name, part)| (name, Some(part)));
            let whole = self.renderer.whole_images(world).into_iter().map(|name| (name, None));
            for (name, part) in repeated.chain(whole) {
                if !self.kinds.uses.iter().any(|(known, had)| known == name && *had == part) {
                    self.kinds.uses.push((name.to_owned(), part));
                }
            }
        }
        self.image_names(world)
    }

    /// The pictures the world's sprites name, each once, in the order first met.
    pub(crate) fn image_names(&self, world: &World) -> Vec<String> {
        #[cfg(feature = "render")]
        {
            let mut names: Vec<String> = Vec::new();
            for name in self.renderer.image_names(world) {
                if !names.iter().any(|known| known == name) {
                    names.push(name.to_owned());
                }
            }
            names
        }
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            Vec::new()
        }
    }

    /// What a 3D game draws its meshes with, read when it loads: its materials' and
    /// effects' WGSL files, each compiled with no device ([`graph::Drawing::read_stages`]),
    /// the materials checked against what the world names (`project` is the project file, for
    /// the error), then the models the project `listed` and its `Mesh` parts name, and the
    /// files beside each. When `checking`, the scripts already in `files` are read for
    /// a model they name that is not loaded. Each file read is put in `files`; each
    /// step's outcome goes through `keep`, which may keep a failure and go on (a check)
    /// or stop at it.
    pub(crate) fn load_models(
        &mut self,
        world: &World,
        (project, checking): (&Path, bool),
        (source, folder, listed): (&crate::source::Source, &Path, &[String]),
        files: &mut Vec<std::path::PathBuf>,
        keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        self.drawing.read_stages(project, (source, folder), files, keep)?;
        // A 2D game's things drawn with its materials (`frost_render`'s `sprites.rs`).
        #[cfg(feature = "render")]
        if self.drawing.graph.sprites() {
            let checked = self.renderer.check_materials(world);
            keep(checked.map_err(|reason| RemoteError::Material {
                code: "E0437",
                path: project.to_owned(),
                reason,
            }))?;
        }
        // A 2D skin a thing draws, and its bones (`frost_render`'s `skin2d.rs`).
        #[cfg(feature = "render")]
        keep(self.renderer.check_skins(world).map_err(|reason| RemoteError::Material {
            code: "E0608",
            path: project.to_owned(),
            reason,
        }))?;
        // A game with grounds or models is drawn in 3D (`three`): a program without 3D has
        // none of what reads them ([`frost_gfx::Three`]).
        if frost_gfx::Three::new().is_none() {
            return Ok(());
        }
        self.load_grounds(world, (source, folder), files, keep)?;
        #[cfg(not(feature = "render"))]
        let _ = listed;
        #[cfg(feature = "render")]
        {
            // Before the models: a scatter names its kinds' models among the game's.
            self.load_scatters(world, (source, folder), files, keep)?;
            let checked = self.renderer.check_materials(world);
            let refused =
                |code| move |reason| RemoteError::Material { code, path: project.to_owned(), reason };
            keep(checked.map_err(refused("E0437")))?;
            keep(self.renderer.check_passes(world).map_err(refused("E0449")))?;
            keep(self.renderer.check_sky(world).map_err(refused("E0449")))?;
            keep(self.renderer.check_view_models(world).map_err(refused("E0449")))?;
            let mut names: Vec<String> = listed.to_vec();
            // A name with no model file's extension that is no shape is a mesh a script
            // builds (`mesh.make`): the world's, not a file of the game.
            let built = |name: &str| frost_core::mesh_name_refused(name).is_none();
            for name in self.renderer.mesh_names(world).into_iter().filter(|name| !built(name)) {
                if !names.iter().any(|known| known == name) {
                    names.push(name.to_owned());
                }
            }
            shapes::with_speck(world, &mut names);
            let total = names.len();
            for (at, name) in names.into_iter().enumerate() {
                let (file, beside, loaded) = self.mesh_from(&name, folder, source);
                keep(loaded)?;
                self.load_levels(&name, (folder, source, project), files, keep)?;
                crate::progress::tell("models", at + 1, total, &name);
                // A shape the engine makes (`box`) is no file of the game.
                if shapes::shape(&name).is_none() {
                    files.push(file);
                }
                // What the model names beside itself (its buffers, its pictures) is the game's too.
                for other in beside {
                    if !files.contains(&other) {
                        files.push(other);
                    }
                }
            }
        }
        #[cfg(feature = "luau")]
        if checking {
            let luau: Vec<_> =
                files.iter().filter(|file| file.extension().is_some_and(|e| e == "luau")).cloned().collect();
            for file in luau {
                if let Ok(text) = source.read(&file) {
                    keep(self.check_model_names(&file, &text))?;
                }
            }
        }
        #[cfg(not(feature = "render"))]
        let _ = (world, project);
        let _ = checking;
        Ok(())
    }

    /// Refuses a script whose text names a model (a `.glb`, `.gltf` or `.shape.toml` string) that the
    /// game does not load: one the project's `models` and the scenes' meshes leave out,
    /// which a Mesh it spawns would name for nothing. For `frost check`.
    #[cfg(feature = "luau")]
    pub(crate) fn check_model_names(&self, script: &Path, text: &str) -> Result<(), RemoteError> {
        #[cfg(feature = "render")]
        {
            let loaded = self.game_models();
            let (literals, ..) = frost_script::syntax::lexed(text);
            // A whole file name: something before the extension and not a folder, so a piece
            // of one (`name .. ".glb"`, `"kit/" .. name`) is not taken for a model.
            let named = |literal: &&String| {
                [".glb", ".gltf", frost_assets::SHAPE_END].iter().any(|end| {
                    literal.strip_suffix(end).is_some_and(|stem| !stem.is_empty() && !stem.ends_with('/'))
                })
            };
            if let Some(model) = literals.iter().filter(named).find(|model| !loaded.contains(model)) {
                return Err(RemoteError::UnlistedModel {
                    script: script.to_owned(),
                    model: model.clone(),
                    loaded,
                });
            }
        }
        let _ = (script, text);
        Ok(())
    }

    /// Cooks a glTF model, or takes it from the cook's cache, and keeps it as the mesh
    /// `Mesh` parts call `name`. `beside` reads a file the model names beside it, and
    /// `head` the first bytes of one (a picture, checked now and read when drawn). A player
    /// has no cook: it draws the model `frost export` cooked for it ([`Self::mesh_from`]).
    #[cfg(feature = "render")]
    fn load_mesh(
        &mut self,
        name: &str,
        file: &Path,
        bytes: &[u8],
        (beside, head): (Reader<'_>, Reader<'_>),
    ) -> Result<(), RemoteError> {
        #[cfg(all(feature = "render", feature = "protocol"))]
        {
            let named = |reason: String| reason.replace(frost_assets::THIS_MODEL, name);
            let bad = |reason| RemoteError::Model { path: file.to_owned(), reason: named(reason) };
            let chosen = &self.kinds.chosen;
            let asked = (chosen.plain_for(name), chosen.model_blocks_for(name));
            let model = crate::cooking::cooked_model_as(file, bytes, beside, asked).map_err(bad)?;
            self.keep_model(name, file, &model, head)?;
        }
        #[cfg(not(all(feature = "render", feature = "protocol")))]
        {
            let _ = (name, bytes, beside, head);
            #[cfg(feature = "render")]
            {
                let reason = format!(
                    "it is a model this program cannot cook; an exported game draws the cooked `{}.vmsh` that `frost export` writes beside it, and that file is not there. Export the game again",
                    file.file_name().unwrap_or_default().to_string_lossy()
                );
                return Err(RemoteError::Model { path: file.to_owned(), reason });
            }
        }
        #[allow(unreachable_code)]
        Ok(())
    }

    /// Loads the model `Mesh` parts call `name`, a path from `folder`, and says which file
    /// it was read from. A program with the cook reads the model itself (and the files
    /// beside it that it names); one without (a player) reads the model cooked already,
    /// `NAME.vmsh` beside it, which `frost export` writes, and so does any program given an
    /// exported game, which carries no model file.
    #[cfg(feature = "render")]
    pub(crate) fn mesh_from(
        &mut self,
        name: &str,
        folder: &Path,
        source: &crate::source::Source,
    ) -> (std::path::PathBuf, Vec<std::path::PathBuf>, Result<(), RemoteError>) {
        let file = folder.join(name);
        // One of the engine's own shapes, made here in every program: no file is read.
        #[cfg(feature = "render")]
        if let Some(model) = shapes::shape(name) {
            let none = |other: &str| Err(format!("a shape names no picture ({other})"));
            return (file, Vec::new(), self.keep_model(name, Path::new(name), &model, &none));
        }
        let cooked = folder.join(format!("{name}.vmsh"));
        let near = file.parent().unwrap_or(folder).to_owned();
        // The files the model names beside itself, as they are read: the game's files too.
        let read = std::cell::RefCell::new(Vec::new());
        let beside = |other: &str| {
            let path = near.join(other);
            let bytes =
                source.read_bytes(&path).map(|bytes| bytes.into_owned()).map_err(|error| error.to_string());
            // A model's rig file is looked for and need not be there: no file of the game then.
            if bytes.is_ok() || !other.ends_with(frost_assets::rig::RIG_FILE) {
                read.borrow_mut().push(path);
            }
            bytes
        };
        // A picture beside the model is read as far as its header now, and whole when it
        // is first drawn.
        let head = |other: &str| {
            let path = near.join(other);
            #[cfg(feature = "protocol")]
            let bytes = atlases::head(source, &path);
            #[cfg(not(feature = "protocol"))]
            let bytes = source.head(&path, 64).map_err(|error| error.to_string());
            read.borrow_mut().push(path);
            bytes
        };
        if !(cfg!(feature = "protocol") && source.raw(&file).is_ok()) {
            if let Ok(blob) = source.read_shared(&cooked) {
                let loaded = self.load_cooked_mesh(name, &cooked, blob, &head);
                return (cooked, read.into_inner(), loaded);
            }
        }
        let loaded =
            source.read_bytes(&file).and_then(|bytes| self.load_mesh(name, &file, &bytes, (&beside, &head)));
        // What the cook read for its rig is the game's to watch and no player's to read.
        #[cfg(all(feature = "render", feature = "protocol"))]
        {
            let others = frost_assets::rig::rig_files(name, &beside).unwrap_or_default();
            // The library, and after it its buffers: the game's own where it draws that model.
            let library = others.iter().position(|other| frost_assets::Importer::of(other).is_some());
            for (at, other) in others.iter().enumerate() {
                let of =
                    library.filter(|library| at >= *library && !other.ends_with(frost_assets::rig::RIG_FILE));
                let entry = (near.join(other), of.map(|library| near.join(&others[library])));
                if !self.rig_files.contains(&entry) {
                    self.rig_files.push(entry);
                }
            }
        }
        (file, read.into_inner(), loaded)
    }

    /// Keeps a model cooked already (`<file>.vmsh`, which `frost export` writes beside the
    /// model it was cooked from) as the mesh `Mesh` parts call `name`: how a player, which
    /// has no cook, draws one.
    #[cfg(feature = "render")]
    pub(crate) fn load_cooked_mesh(
        &mut self,
        name: &str,
        file: &Path,
        blob: std::sync::Arc<Vec<u8>>,
        head: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "render")]
        {
            let bad = |reason: String| RemoteError::Model { path: file.to_owned(), reason };
            let model = frost_assets::Model::from_shared(blob).map_err(bad)?;
            self.keep_model(name, file, &model, head)?;
        }
        #[cfg(not(feature = "render"))]
        let _ = (name, file, blob, head);
        Ok(())
    }

    /// Gives the renderer one of the project's text styles: how it is made, and its font
    /// files' bytes, in the style's order. `project` is the project file, for an error.
    pub(crate) fn load_font(
        &mut self,
        font: &crate::project::FontSpec,
        files: Vec<Vec<u8>>,
        project: &Path,
    ) -> Result<(), RemoteError> {
        #[cfg(feature = "fonts")]
        {
            let failed = |error| RemoteError::Font { path: project.to_owned(), error };
            let crate::project::FontSpec { size, field, slant, spacing, line, .. } = *font;
            let made = frost_render::TextStyle { size, field, slant, spacing, line };
            self.renderer.set_font(&font.name, made, files).map_err(failed)
        }
        #[cfg(not(feature = "fonts"))]
        {
            let _ = (font, files);
            Err(RemoteError::NoFonts { path: project.to_owned() })
        }
    }

    /// Refuses a world in which a `Font` asks for a text style the project does not
    /// declare. A check asks this of each scene as written, before any font file is
    /// read: a style whose file is wrong is said once, as that.
    pub(crate) fn check_styles(&self, world: &World) -> Result<(), RemoteError> {
        let Some(font) = world.component("Font") else { return Ok(()) };
        let styles = world.column_str(font, "style").unwrap_or_default();
        let mut asked = world.entities(font).zip(styles).filter(|(_, style)| !style.is_empty());
        match asked.find(|(_, style)| !self.styles.contains(style)) {
            None => Ok(()),
            Some((entity, style)) => Err(RemoteError::NoStyle {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                style: style.clone(),
                styles: self.styles.clone(),
            }),
        }
    }

    /// Refuses a world in which a sprite names a picture that was not loaded, or a
    /// `Font` a text style the project does not have. `loaded` is every picture that
    /// was, for the message.
    pub(crate) fn check_images(&self, world: &World, loaded: &[String]) -> Result<(), RemoteError> {
        // Every step ends here. A step that wrote no picture or style name, and made or
        // removed nothing that has one, has nothing new to find.
        #[cfg(feature = "render")]
        let versions = self.renderer.named_versions(world);
        #[cfg(feature = "render")]
        if self.checked.get() == Some(versions) {
            return Ok(());
        }
        #[cfg(feature = "render")]
        self.tell_on_its_way(world);
        #[cfg(feature = "render")]
        if let Some((entity, style)) = self.renderer.missing_font(world) {
            return Err(RemoteError::NoStyle {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                style: style.to_owned(),
                styles: self.styles.clone(),
            });
        }
        #[cfg(feature = "render")]
        if let Some((entity, name, what)) = self.renderer.missing_image(world) {
            return Err(RemoteError::NoImage {
                what,
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                image: name.to_owned(),
                loaded: loaded.to_vec(),
            });
        }
        #[cfg(feature = "render")]
        if !self.models_known.get().is_some_and(|then| self.renderer.still_known(world, then)) {
            if let Some((entity, file)) = self.renderer.missing_model(world) {
                return Err(RemoteError::NoModel {
                    entity: format!("e{}.{}", entity.index(), entity.generation()),
                    model: file.to_owned(),
                    loaded: self.game_models(),
                });
            }
        }
        #[cfg(feature = "render")]
        self.models_known.set(Some(self.renderer.models_known(world)));
        #[cfg(feature = "render")]
        if let Some((entity, tints, why)) = self.renderer.wrong_tints(world) {
            return Err(RemoteError::BadTints {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                tints: tints.to_owned(),
                why,
            });
        }
        #[cfg(feature = "render")]
        if let Some(missing) = self.missing_frame(world) {
            return Err(missing);
        }
        #[cfg(feature = "render")]
        if let Some((entity, entry, named)) = self.renderer.missing_tile_clip(world) {
            return Err(RemoteError::TileClip {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                entry: entry.to_owned(),
                named,
                known: self.renderer.flipbook_names().into_iter().map(str::to_owned).collect(),
            });
        }
        #[cfg(feature = "render")]
        if let Some((entity, clip, frame)) = self.renderer.unwhole_tile_clip(world) {
            return Err(RemoteError::TileFrame {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                clip: clip.to_owned(),
                frame: frame.to_owned(),
            });
        }
        #[cfg(feature = "render")]
        self.checked.set(Some(versions));
        let _ = (world, loaded);
        Ok(())
    }

    /// Gives back what is drawn from and can be made again, for a system short of memory:
    /// the renderer's glyph pages, the pool of poses, and the pixels of the pictures on the
    /// device (read again from their files if the device is ever new), each in bytes. The
    /// next picture is the same picture. A tool keeps each picture's alpha, for what is
    /// under a point (`frame.at`); a player keeps none.
    pub(crate) fn let_go(&mut self, world: &World) -> (usize, usize, usize) {
        #[cfg(feature = "render")]
        return (
            self.renderer.let_go(),
            self.forget_poses(),
            self.renderer.let_go_of_pictures(world, cfg!(feature = "protocol")),
        );
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            (0, 0, 0)
        }
    }

    /// How wide and how high an entity's text is drawn: what the interface gives it for
    /// a box. `None` for an entity with no text, and in a program that draws none.
    #[cfg_attr(not(feature = "ui"), allow(dead_code))]
    pub(crate) fn measure(&mut self, world: &World, entity: frost_core::Entity) -> Option<(f32, f32)> {
        #[cfg(feature = "render")]
        return self.renderer.measure(world, entity);
        #[cfg(not(feature = "render"))]
        {
            let _ = (world, entity);
            None
        }
    }

    /// Where every shown thing on the screen is drawn, in the frame's units, `[left, bottom,
    /// right, top]` each (`Renderer::screen_boxes`); none in a program that draws nothing.
    pub(crate) fn screen_boxes(&mut self, world: &World) -> Vec<[f32; 4]> {
        #[cfg(feature = "render")]
        return self.renderer.screen_boxes(world);
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            Vec::new()
        }
    }

    /// The graphics device was replaced: pictures go to the new one at the next draw.
    /// `source` and `folder` are the game's, `images` its pictures' names: a model's
    /// pictures let their pixels go once they were on the old device, and each model is
    /// read again from its file, as at load, so nothing is kept in memory for this; so is
    /// each picture whose pixels a system short of memory took (`Self::let_go`). One that
    /// fails now failed at load too.
    pub(crate) fn device_changed(
        &mut self,
        source: &crate::source::Source,
        folder: &Path,
        images: &[String],
    ) {
        #[cfg(feature = "render")]
        {
            self.renderer.device_changed();
            self.arriving.lost();
            for name in images {
                if self.renderer.gone(name) {
                    let _ = self.picture_from(name, folder, source, &mut Default::default());
                }
            }
            // A model is a 3D game's ([`frost_gfx::Three`]).
            if frost_gfx::Three::new().is_some() && self.renderer.model_pictures_lost() {
                let grounds: Vec<String> =
                    self.grounds.0.borrow().iter().map(|(name, _)| name.clone()).collect();
                // A model's levels are kept again with it; a ground is made again below.
                let again = |name: &String| !grounds.contains(name) && !name.starts_with(levels::WITHIN);
                for name in self.renderer.model_names().into_iter().filter(again) {
                    let _ = self.mesh_from(&name, folder, source);
                }
                self.grounds_again();
            }
        }
        #[cfg(not(feature = "render"))]
        let _ = (source, folder, images);
        self.drawing.ready = false;
    }

    /// Draws the world into a window and hands the frame to the display, with what the
    /// window shows beside it (`Session::present` makes it).
    pub(crate) fn present(
        &mut self,
        world: &World,
        gfx: &mut Gfx,
        surface: &mut Surface,
        #[cfg(feature = "render")] shown: frost_render::Shown<'_>,
    ) -> Result<Presented, GfxError> {
        let ready = frost_profile::span("render.ready");
        self.drawing.ready(gfx)?;
        drop(ready);
        #[cfg(feature = "render")]
        self.pose_things(world, gfx);
        #[cfg(feature = "render")]
        return self.renderer.present(world, gfx, surface, self.clear(world), self.camera, shown);
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            gfx.present(surface, &frost_gfx::Batch::new(self.clear(world), self.camera, &[]), &[], &[])
        }
    }

    /// The colour behind everything: what a script last set (`frame.background`, kept in
    /// the world), else the project's `[window] background`.
    pub(crate) fn clear(&self, world: &World) -> Color {
        match world.state(frost_core::FRAME_BACKGROUND) {
            Some(frost_core::Data::Number(colour)) => Color::rgb(*colour as u32 & 0xff_ffff),
            _ => self.background,
        }
    }

    /// The frame's size in pixels.
    #[cfg(feature = "protocol")]
    pub(crate) fn frame(&self) -> (u32, u32) {
        (self.camera.right as u32, self.camera.top as u32)
    }

    /// The size of an eye's or a filled picture while one of another size is asked.
    pub(crate) fn eye_frame(&self) -> Option<(u32, u32)> {
        self.own.map(|_| (self.camera.right as u32, self.camera.top as u32)).or(self.fill)
    }

    /// In a 3D game, the world to clip space the last picture's meshes were drawn with:
    /// frame.capture's `view_projection`, and the line a held player prints, so it is here and
    /// not with what only the protocol reads. None in 2D, or before a picture.
    pub(crate) fn drawn_view_projection(&self) -> Option<[f32; 16]> {
        #[cfg(feature = "render")]
        return self.renderer.view_projection();
        #[cfg(not(feature = "render"))]
        None
    }

    /// [`Painter::render`] with the touch controls of `shown` drawn over it, as a phone
    /// shows them: `frost run --touch`.
    #[cfg(feature = "render")]
    pub(crate) fn render_shown(
        &mut self,
        world: &World,
        gfx: &mut Gfx,
        target: &Target,
        shown: frost_render::Shown<'_>,
    ) -> Result<(), GfxError> {
        let ready = frost_profile::span("render.ready");
        self.drawing.ready(gfx)?;
        drop(ready);
        self.pose_things(world, gfx);
        self.renderer.render_shown(world, gfx, target, self.clear(world), self.camera, shown)
    }

    /// Draws the world into an off-screen target: a client's picture, and a shipped
    /// player's own (`frost_player --picture-at`).
    pub(crate) fn render(&mut self, world: &World, gfx: &mut Gfx, target: &Target) -> Result<(), GfxError> {
        let ready = frost_profile::span("render.ready");
        self.drawing.ready(gfx)?;
        drop(ready);
        #[cfg(feature = "render")]
        self.pose_things(world, gfx);
        #[cfg(feature = "render")]
        return self.renderer.render(world, gfx, target, self.clear(world), self.camera);
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            gfx.render(target, &frost_gfx::Batch::new(self.clear(world), self.camera, &[]), &[], &[]);
            Ok(())
        }
    }
}

#[cfg(all(test, not(feature = "audio")))]
mod silent;

// Last, so a player without 2D lights keeps every line above where it was.
#[cfg(feature = "lights2d")]
pub(crate) mod lit2d;
