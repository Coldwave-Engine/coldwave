//! The frame graph: the passes a frame is drawn in and the targets between them, declared
//! as data and compiled once, when the game loads. Nothing here touches a device; the
//! compiled graph is run by `run.rs` on either backend.
//!
//! A graph is a list of targets and a list of passes. `frame` is the one target that
//! always exists: 8-bit, what is presented and what a capture returns. A pass either
//! draws a kind of thing (today: the quads of a range of layers) or runs an effect over
//! targets it reads, and writes one target. A game that declares no graph has the
//! implicit one, [`Graph::implicit`]: one pass that draws every layer into `frame`, which
//! is today's renderer exactly.
//!
//! The first pass to write a target clears it (to the game's background when it draws
//! layers); later passes into it draw over what is there. The bars that keep the frame's
//! shape in a window of another shape are drawn last, by the last pass into `frame`, so
//! no effect ever reaches them.
//!
//! Compiling checks the graph, drops the passes whose work reaches nothing (walking back
//! from `frame`), keeps the written order (checked against what each pass reads, never
//! reordered, so the text is what runs), lets two targets of one format and size whose
//! lives do not overlap share a texture, and lists the pipelines the passes need, so that
//! every pipeline is built before the first frame and none while playing.

#[cfg(feature = "wgpu")]
pub use crate::checked::{check_effect, check_material};
pub use crate::stage::{
    EffectSpec, MaterialSpec, Stage, BUILT_IN, FUR, GAME_EFFECTS, GRASS, GROUND, GROUND_PLAIN, MATERIALS,
    OWNERS, PAINTED, PICTURES,
};

/// What a target holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// 8-bit colour, stored as the sRGB bytes it was given: `frame`'s format.
    Rgba8,
    /// 16-bit float colour, linear: for light and high dynamic range.
    Rgba16Float,
    /// 32-bit float depth.
    Depth,
    /// Depth with 8 bits of stencil: what a pass of layers that draws a `Mask` cuts (the
    /// `masks` feature's).
    #[cfg(feature = "masks")]
    Stencil,
}

/// How big a target is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    /// The frame's size.
    Frame,
    /// The frame's size divided by this, rounded up.
    Divided(u32),
    /// This many pixels each way.
    Pixels(u32),
}

/// A target a graph declares besides `frame`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetSpec {
    /// Its name, which passes use.
    pub name: String,
    /// What it holds.
    pub format: Format,
    /// How big it is.
    pub size: Size,
}

/// What a pass does.
#[derive(Clone, Debug, PartialEq)]
pub enum Work {
    /// Draws the quads of the layers from `from` to `to`, both included, in the order
    /// the batch gives them.
    Layers {
        /// The lowest layer.
        from: i32,
        /// The highest.
        to: i32,
    },
    /// Draws the meshes of the world, lit, tested against a depth target when the pass
    /// names one.
    Meshes,
    /// Draws the sky of a 3D world's `Sky` over the whole target, as the meshes' view
    /// sees it: nothing when the world has none.
    Sky,
    /// Draws how far ahead of the eye each mesh's nearest surface is, the four bytes of
    /// the number a pixel, for ambient occlusion to read ([`Graph::occluded`]).
    Distance,
    /// Draws the meshes of the world, lit, as a flat mirror in the plane at height `y`
    /// shows them ([`Graph::mirrored`]): from the eye mirrored in the plane, what is under
    /// it clipped away, with one sample and no ambient occlusion, into a target cleared to
    /// nothing (alpha 0) where nothing is mirrored. The parts painted with one of
    /// `materials` (a model's materials, by name) are the mirror: they are not drawn into
    /// it, and a pass of meshes that reads its target adds what it shows to their light.
    /// Only in a program with a flat mirror (the `mirror` feature).
    #[cfg(feature = "mirror")]
    Mirror {
        /// The plane's height, in metres.
        y: f32,
        /// The models' materials that are the mirror, by name.
        materials: Vec<String>,
    },
    /// Rings what the layers from `from` to `to` draw, over what its target holds: their
    /// alpha drawn into a target of its own, then the ring round it ([`Ring`]), so a pass
    /// that draws those layers next puts them over their ring. Its `strength`, 0 to 1, is
    /// how much of the ring is drawn: at 0 the pass draws nothing and costs nothing.
    Outline {
        /// The lowest layer ringed.
        from: i32,
        /// The highest.
        to: i32,
        /// How the ring looks.
        ring: Ring,
        /// Below this alpha, from 0 to under 0.9, a shape is too faint to be ringed.
        threshold: f32,
        /// How much of the ring is drawn, 0 to 1.
        strength: f32,
    },
    /// Runs a built-in effect (one of [`EFFECTS`]) over the whole target it writes,
    /// from the targets it reads.
    Effect {
        /// The effect's name.
        name: String,
        /// Above this brightness, from 0 to 1, a colour glows (`bright`).
        threshold: f32,
        /// How strongly the second target is added to the first (`add`).
        strength: f32,
    },
}

/// How an outline pass's ring looks: an ink line round each shape and a rim round the ink,
/// each reaching its width out from the shape, in points: the frame's pixels in an
/// off-screen picture, the window's pixels to a point times that in a window, at any zoom.
/// Each pixel takes the most alpha its width away in twelve directions, eased from the
/// pass's threshold to 0.9; counted in whole levels, so every device draws one picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// The ink's colour, `0xRRGGBB`.
    pub ink: u32,
    /// The rim's colour, `0xRRGGBB`.
    pub rim: u32,
    /// How far out the ink and the rim reach, in points: more than 0, at most [`RING_WIDEST`].
    pub widths: [f32; 2],
}

impl Default for Ring {
    /// A 2.5-point ink line, nearly black, inside a white rim of 4.
    fn default() -> Self {
        Ring { ink: 0x14151c, rim: 0xffffff, widths: [2.5, 4.0] }
    }
}

/// The widest a ring's ink or rim may reach, in points.
pub const RING_WIDEST: f32 = 16.0;

/// The built-in effects, each with how many targets it reads: `copy` writes what it
/// reads; `bright` keeps what is brighter than its threshold, averaged down to the
/// size it writes; `blur` softens what it reads; `add` adds its second target, spread
/// smoothly, to its first (those three count in whole levels between 8-bit targets, the
/// same bytes on every device: [`crate::bloom`]); `panini` bends a wide 3D view by the Panini projection of
/// distance `strength`, the middle as it was and the edges pulled in, to fill. `aces`
/// presents linear light with exposure `strength` through the ACES fitted curve as sRGB.
/// `ao` and `ao_blur` are ambient occlusion's two ([`Graph::occluded`]): how open each
/// pixel of a `Distance` pass's target is within `threshold` metres, darkened `strength`
/// times, and that softened where the distance (its second target) is alike. `resample`
/// writes what it reads at another size, read smoothly between its pixels: what brings a
/// scene drawn smaller than the frame to the frame ([`Graph::scaled`]). `glass_down` and
/// `glass_up` blur a backdrop in whole levels ([`Graph::glassed`]). `taa` steadies what
/// it reads first by what it kept of the frames before, finding where each pixel was by
/// its second, a `distance` pass's target, at `strength` 0 to 1 ([`Graph::steadied`]).
pub const EFFECTS: [(&str, usize); 12] = [
    ("copy", 1),
    ("bright", 1),
    ("blur", 1),
    ("add", 2),
    ("panini", 1),
    ("aces", 1),
    ("ao", 1),
    ("ao_blur", 2),
    ("resample", 1),
    ("glass_down", 1),
    ("glass_up", 2),
    ("taa", 2),
];

/// The target the meshes' ambient occlusion is read from ([`Graph::occluded`]).
pub(crate) const OCCLUSION: &str = "ao";

/// One pass of a graph.
#[derive(Clone, Debug, PartialEq)]
pub struct PassSpec {
    /// Its name, unique in the graph.
    pub name: String,
    /// What it does.
    pub work: Work,
    /// The target it writes.
    pub into: String,
    /// The targets it reads, each written by an earlier pass. A pass that draws meshes
    /// reads at most two: the ambient occlusion its light that is everywhere is shaded by,
    /// and how far ahead each surface is, which that occlusion is brought to its pixels by
    /// ([`Graph::occluded`]) and an outline's hull is drawn by ([`Graph::outlined`]).
    pub read: Vec<String>,
    /// The depth target a pass that draws meshes tests and writes, if any.
    pub depth: Option<String>,
}

/// A frame graph as a game declares it.
#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    /// The targets besides `frame`.
    pub targets: Vec<TargetSpec>,
    /// The passes, in the order they run.
    pub passes: Vec<PassSpec>,
    /// The materials its meshes may be drawn with, each a pipeline of every pass that
    /// draws meshes; in a graph that draws none, its sprites ([`Graph::sprites`]).
    pub materials: Vec<MaterialSpec>,
    /// The game's own effects, which its passes run as they run the engine's.
    pub effects: Vec<EffectSpec>,
    /// Mesh samples and material fidelity settings.
    pub raster: crate::Raster,
}

/// The one target every graph has.
pub const FRAME: &str = "frame";

/// What a pass needs a pipeline for: its kind of work and the format it writes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PipelineKind {
    /// Instanced quads with the built-in sprite material.
    Quads(Format),
    /// Quads drawn through a material's `fragment` ([`Graph::sprites`]): the graph's
    /// material at one less, beside each pipeline of quads.
    Sprite(Format, u32),
    /// An effect over the whole target, and whether that target and every one the pass
    /// reads hold 8-bit colour: the bloom's effects then count in whole levels (`bloom`).
    Effect(String, Format, bool),
    /// Shapes (rings, discs, lines) drawn in a pass of quads, for its format: every
    /// pipeline of quads has its shapes' pipeline beside it.
    Shapes(Format),
    /// Quads of a run that mixes shelves (`shelf::MIXED`): every pipeline of quads has it beside.
    Mixed(Format),
    /// Lit meshes, whether they are tested against depth, and their material (0: none,
    /// [`GROUND`]: a ground in its layers, [`GROUND_PLAIN`]: one in its colour, else the
    /// graph's material at one less), and whether they read ambient occlusion.
    #[cfg(not(feature = "mirror"))]
    Meshes(Format, bool, u32, bool),
    /// Lit meshes, whether they are tested against depth, their material, and what they
    /// read and are drawn for ([`Lit`]: ambient occlusion, and a flat mirror). The flag it
    /// is without the `mirror` feature is written `bool` there: even an alias of it in the
    /// variant made every player's code another.
    #[cfg(feature = "mirror")]
    Meshes(Format, bool, u32, Lit),
    /// The meshes' distance ahead of the eye, whether tested against depth, and their
    /// material (0: none, [`GROUND`]: a ground's tiles, else the graph's at one less).
    Distance(Format, bool, u32),
    /// The sky, for its format, and whether it is tested against depth: in the pass of meshes
    /// it is [`Step::within`].
    Sky(Format, bool),
    /// A 3D game's specks: meshes with no material, their light added to what is behind
    /// them and that covered by their alpha, tested against depth (when the pass has it)
    /// and not writing it.
    Specks(Format, bool),
    /// An outline pass's ring, laid over its target from the alpha of its layers.
    Ring(Format),
    /// The world's quads of a pixel-perfect game (`Raster::pixel`), for a format: every
    /// pipeline of quads then has one beside it (the `pixel` feature's).
    #[cfg(feature = "pixel")]
    Pixel(Format),
    /// A pipeline of quads (`which` 0), shapes (1) or the pixel one (2) tested against
    /// the stencil a mask cut, or the one that cuts it (3) or takes the cut away (4), or
    /// those two as at the frame's pixels (5, 6), or the quads' twin that mixes shelves (7):
    /// made the first time a frame has a `Mask` ([`crate::Masks`]; the `masks` feature's).
    #[cfg(feature = "masks")]
    Masked(Format, u32),
    /// The lit quads (`lit.wgsl`) of a format, and whether as at the frame's pixels (`Raster::lit`).
    #[cfg(feature = "lights2d")]
    Lit(Format, bool),
}
/// A pass as it runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// The pass's name.
    pub name: String,
    /// What it does.
    pub work: Work,
    /// Where it writes: `None` for `frame`, or the texture slot a declared target was
    /// given (two targets that share a texture share a slot).
    pub into: Option<usize>,
    /// The slots it reads.
    pub read: Vec<usize>,
    /// The slot of its depth target, and whether it is the first pass to use it, which clears it.
    pub depth: Option<(usize, bool)>,
    /// The target it writes and those it reads, by name.
    pub names: (String, Vec<String>),
    /// Whether it clears first: it is the first pass to write its target.
    pub clear: bool,
    /// Whether it draws the bars: it is the last pass into `frame`.
    pub bars: bool,
    /// Its pipeline, by position in [`Compiled::pipelines`].
    pub pipeline: usize,
    /// For a sky, the later pass of meshes that draws it, by position in [`Compiled::steps`]:
    /// the next to touch its target, where it tests depth. That pass draws it behind what it
    /// draws, so what is hidden of it costs nothing, and this one runs nothing itself.
    pub within: Option<usize>,
}
/// A graph compiled: what runs each frame, in order, and what had to be made for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Compiled {
    /// The passes that run.
    pub steps: Vec<Step>,
    /// The passes dropped because nothing they write reaches `frame`.
    pub culled: Vec<String>,
    /// The textures the declared targets kept need: one each, but where two share.
    pub slots: Vec<(Format, Size)>,
    /// Each kept target's slot, by name.
    pub targets: Vec<(String, usize)>,
    /// Every pipeline the passes use, made before the first frame. The quads into
    /// `frame` are always among them: the bars are drawn with it.
    pub pipelines: Vec<PipelineKind>,
    /// The graph's materials, whose functions the mesh pipelines are made with.
    pub materials: Vec<MaterialSpec>,
    /// The game's own effects, whose functions their pipelines are made with.
    pub effects: Vec<EffectSpec>,
    /// Mesh samples and material fidelity settings.
    pub raster: crate::Raster,
}

#[path = "graph_lit.rs"]
mod lit;
pub use lit::Lit;

/// Why a graph does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    /// A target or pass name that is used twice, or a target named `frame`.
    Twice(String),
    /// A pass names a target the graph does not declare.
    NoTarget {
        /// The pass.
        pass: String,
        /// The name it gives.
        target: String,
    },
    /// A pass reads what it writes.
    ReadsItself {
        /// The pass.
        pass: String,
        /// The target.
        target: String,
    },
    /// A pass reads a target no earlier pass writes.
    ReadBeforeWritten {
        /// The pass.
        pass: String,
        /// The target.
        target: String,
    },
    /// A pass writes depth, or reads `frame`: neither is drawn yet.
    NotDrawn {
        /// The pass.
        pass: String,
        /// What it asks for.
        what: String,
    },
    /// A pass names an effect there is not, or reads the wrong number of targets for it.
    Effect {
        /// The pass.
        pass: String,
        /// What is wrong.
        problem: String,
    },
    /// No pass writes `frame`, so nothing would be seen.
    NoFrame,
    /// More materials than the view's block holds.
    Materials(usize),
    /// A game's own effect is one of more than a game may have, has the name of one of the
    /// engine's, or reads neither 1 nor 2 targets.
    GameEffect {
        /// The effect.
        effect: String,
        /// What is wrong.
        problem: String,
    },
}

impl std::fmt::Display for GraphError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GraphError::Twice(name) => {
                write!(f, "`{name}` is named twice, or a target is named `frame`")
            }
            GraphError::NoTarget { pass, target } => {
                write!(f, "pass `{pass}` names `{target}`, which no target is")
            }
            GraphError::ReadsItself { pass, target } => {
                write!(f, "pass `{pass}` reads `{target}`, which it writes")
            }
            GraphError::ReadBeforeWritten { pass, target } => {
                write!(f, "pass `{pass}` reads `{target}`, which no pass before it writes")
            }
            GraphError::NotDrawn { pass, what } => {
                write!(f, "pass `{pass}` {what}, which is not drawn yet")
            }
            GraphError::Effect { pass, problem } => write!(f, "pass `{pass}` {problem}"),
            GraphError::NoFrame => write!(f, "no pass writes `frame`, so nothing would be seen"),
            GraphError::Materials(count) => {
                write!(f, "{count} materials are declared, and a game has at most {MATERIALS}")
            }
            GraphError::GameEffect { effect, problem } => write!(f, "effect `{effect}` {problem}"),
        }
    }
}

impl Graph {
    /// The graph of a game that declares none: one pass that clears `frame` to the
    /// background and draws every layer into it. Today's renderer exactly.
    pub fn implicit() -> Self {
        Graph {
            targets: Vec::new(),
            passes: vec![PassSpec {
                name: "layers".to_owned(),
                work: Work::Layers { from: i32::MIN, to: i32::MAX },
                into: FRAME.to_owned(),
                read: Vec::new(),
                depth: None,
            }],
            materials: Vec::new(),
            effects: Vec::new(),
            raster: Default::default(),
        }
    }

    /// The graph of a 3D game that declares none: its meshes, lit and tested against a
    /// depth target, into the frame, then every layer over them.
    pub fn implicit_3d() -> Self {
        let pass = |name: &str, work, depth: Option<&str>| PassSpec {
            name: name.to_owned(),
            work,
            into: FRAME.to_owned(),
            read: Vec::new(),
            depth: depth.map(str::to_owned),
        };
        Graph {
            targets: vec![TargetSpec { name: "depth".to_owned(), format: Format::Depth, size: Size::Frame }],
            passes: vec![
                pass("meshes", Work::Meshes, Some("depth")),
                pass("layers", Work::Layers { from: i32::MIN, to: i32::MAX }, None),
            ],
            materials: Vec::new(),
            effects: Vec::new(),
            raster: Default::default(),
        }
    }

    /// The graph of a 3D game that declares none and whose scenes give a thing a `Sky`:
    /// the sky, then [`Graph::implicit_3d`]'s passes.
    pub fn implicit_sky() -> Self {
        let mut graph = Self::implicit_3d();
        let sky = PassSpec {
            name: "sky".to_owned(),
            work: Work::Sky,
            into: FRAME.to_owned(),
            read: Vec::new(),
            depth: None,
        };
        graph.passes.insert(0, sky);
        graph
    }

    /// This graph with a bloom (`[render] bloom`): what draws the world goes into a target
    /// of its own, `scene`; `bright` keeps of it what is above `threshold`, at a quarter of
    /// the frame (`glow`); `blur` softens that (`soft`); and `add` puts it back over the
    /// scene `strength` times into the frame. In 2D every pass blooms; in 3D every pass but
    /// the last, the layers drawn over the meshes, which stay as they are. The three passes
    /// are named `bright`, `soften` and `bloom`, which a `Pass` part sets each frame. Run by
    /// the effects every backend has, between 8-bit targets, where they count in whole
    /// levels: the same bytes on wgpu and in a browser, on any GPU ([`crate::bloom`]).
    pub fn bloomed(mut self, threshold: f32, strength: f32, layers_too: bool) -> Self {
        let kept = if layers_too { 0 } else { 1.min(self.passes.len()) };
        let after = self.passes.split_off(self.passes.len() - kept);
        for pass in &mut self.passes {
            if pass.into == FRAME {
                pass.into = "scene".to_owned();
            }
        }
        for (name, size) in [("scene", Size::Frame), ("glow", Size::Divided(4)), ("soft", Size::Divided(4))] {
            self.targets.push(TargetSpec { name: name.to_owned(), format: Format::Rgba8, size });
        }
        let effect = |pass: &str, name: &str, read: &[&str], into: &str| PassSpec {
            name: pass.to_owned(),
            work: Work::Effect { name: name.to_owned(), threshold, strength },
            into: into.to_owned(),
            read: read.iter().map(|target| (*target).to_owned()).collect(),
            depth: None,
        };
        self.passes.push(effect("bright", "bright", &["scene"], "glow"));
        self.passes.push(effect("soften", "blur", &["glow"], "soft"));
        self.passes.push(effect("bloom", "add", &["scene", "soft"], FRAME));
        self.passes.extend(after);
        self
    }

    /// The pictures its materials and its own effects read of their own, by name: what a
    /// game loads with what draws them, never later.
    pub fn own_pictures(&self) -> impl Iterator<Item = &String> {
        let materials = self.materials.iter().map(|material| &material.pictures);
        materials.chain(self.effects.iter().map(|effect| &effect.pictures)).flatten()
    }

    /// Whether its materials are drawn on sprites: a graph with no pass that draws meshes
    /// (a 2D game's) gives a thing with a `Sprite`, a `Rect` or any other quad its
    /// material's `fragment` (`sprite.wgsl`); one that draws meshes gives it its meshes.
    pub fn sprites(&self) -> bool {
        !self.materials.is_empty()
            && !self.passes.iter().any(|pass| matches!(pass.work, Work::Meshes | Work::Distance))
    }

    /// Checks the graph and compiles it: see the top of this file.
    pub fn compile(&self) -> Result<Compiled, GraphError> {
        // With how far ahead the meshes are, where an effect reads that (`measured.rs`).
        if let Some(graph) = self.measured()? {
            return graph.compile();
        }
        // And that drawn into the meshes' own depth, where it can (`occlusion.rs`).
        if let Some(graph) = self.shared_depth() {
            return graph.compile();
        }
        crate::raster::check(self)?;
        if self.materials.len() > MATERIALS {
            return Err(GraphError::Materials(self.materials.len()));
        }
        for (at, material) in self.materials.iter().enumerate() {
            if self.materials[..at].iter().any(|before| before.name == material.name) {
                return Err(GraphError::Twice(material.name.clone()));
            }
        }
        for (at, effect) in self.effects.iter().enumerate() {
            let problem = if at >= GAME_EFFECTS {
                format!(
                    "is one of {} effects, and a game has at most {GAME_EFFECTS} of its own",
                    self.effects.len()
                )
            } else if EFFECTS.iter().any(|(known, _)| *known == effect.name)
                || effect.name == crate::steady::KEEP
                || crate::focused::text(&effect.name).is_some()
            {
                "has the name of one of the engine's effects: name it another way".to_owned()
            } else if !(1..=2).contains(&effect.reads) {
                format!("reads {} targets: an effect reads 1 or 2", effect.reads)
            } else if self.effects[..at].iter().any(|before| before.name == effect.name) {
                return Err(GraphError::Twice(effect.name.clone()));
            } else {
                continue;
            };
            return Err(GraphError::GameEffect { effect: effect.name.clone(), problem });
        }
        // One `taa` at most: the runner keeps one picture, for the first (`run/steady.rs`).
        if let Some(second) = self.passes.iter().filter(|pass| crate::steady::steadies(&pass.work)).nth(1) {
            let problem = "runs `taa` a second time: a graph steadies its meshes once".to_owned();
            return Err(GraphError::Effect { pass: second.name.clone(), problem });
        }
        // Beside `taa` every distance pass writes each surface's motion beside its target
        // (`run/steady.rs`), and the frame has no room beside it.
        let steadied = self.passes.iter().any(|pass| crate::steady::steadies(&pass.work));
        let shown = self.passes.iter().find(|pass| pass.work == Work::Distance && pass.into == FRAME);
        if let Some(pass) = shown.filter(|_| steadied) {
            let problem = "draws distance into `frame`, and beside `taa` a distance pass writes each surface's motion beside its target: write a target".to_owned();
            return Err(GraphError::Effect { pass: pass.name.clone(), problem });
        }
        // Names: every target and pass once, and no target called `frame`.
        let mut seen: Vec<&str> = vec![FRAME];
        for name in
            self.targets.iter().map(|t| t.name.as_str()).chain(self.passes.iter().map(|p| p.name.as_str()))
        {
            if seen.contains(&name) {
                return Err(GraphError::Twice(name.to_owned()));
            }
            seen.push(name);
        }
        let format = |name: &str| match name {
            FRAME => Some(Format::Rgba8),
            name => self.targets.iter().find(|target| target.name == name).map(|target| target.format),
        };
        let size = |name: &str| match name {
            FRAME => Size::Frame,
            name => self.targets.iter().find(|target| target.name == name).expect("checked target").size,
        };
        // Each pass's targets exist, it reads nothing it writes, and what it reads an
        // earlier pass wrote.
        for (at, pass) in self.passes.iter().enumerate() {
            let missing =
                |target: &String| GraphError::NoTarget { pass: pass.name.clone(), target: target.clone() };
            let written = format(&pass.into).ok_or_else(|| missing(&pass.into))?;
            if written == Format::Depth {
                return Err(GraphError::NotDrawn {
                    pass: pass.name.clone(),
                    what: "writes colour into a depth target".to_owned(),
                });
            }
            if let Some(depth) = &pass.depth {
                // A mirror tests depth as a pass of meshes does.
                #[cfg(feature = "mirror")]
                let work = if pass.work.mirrors() { &Work::Meshes } else { &pass.work };
                #[cfg(not(feature = "mirror"))]
                let work = &pass.work;
                let what = match (work, format(depth)) {
                    (_, None) => return Err(missing(depth)),
                    (Work::Meshes | Work::Distance, Some(Format::Depth)) if size(depth) != size(&pass.into) => {
                        Some(format!(
                            "needs colour and depth targets of the same size; give `{depth}` the size of `{}`",
                            pass.into
                        ))
                    }
                    (Work::Meshes | Work::Distance, Some(Format::Depth)) => None,
                    (Work::Meshes | Work::Distance, Some(_)) => {
                        Some(format!("tests depth against `{depth}`, which is not a depth target"))
                    }
                    _ => Some("names a depth target, which only a pass that draws meshes tests".to_owned()),
                };
                if let Some(what) = what {
                    return Err(GraphError::NotDrawn { pass: pass.name.clone(), what });
                }
            }
            // But for the meshes reading ambient occlusion, which `ao_blur` softened into
            // `ao` ([`Graph::occluded`]), and how far ahead each surface is, which a
            // `distance` pass drew ([`Graph::outlined`]).
            let occlusion = |read: &String| {
                read == OCCLUSION
                    && self.passes.iter().any(|other| {
                        other.into == OCCLUSION
                            && matches!(&other.work, Work::Effect { name, .. } if name == "ao_blur")
                    })
            };
            let ahead = |read: &String| {
                self.passes[..at].iter().any(|other| other.into == *read && other.work == Work::Distance)
            };
            // And what a mirror before it drew ([`Graph::mirrored`]), one at most.
            #[cfg(feature = "mirror")]
            let mirror = |read: &String| {
                self.passes[..at].iter().any(|other| other.into == *read && other.work.mirrors())
            };
            #[cfg(feature = "mirror")]
            let meshes_read = pass.work == Work::Meshes
                && pass.read.len() <= 3
                && pass.read.iter().filter(|read| mirror(read)).count() <= 1
                && pass.read.iter().all(|read| occlusion(read) || ahead(read) || mirror(read));
            #[cfg(not(feature = "mirror"))]
            let meshes_read = pass.work == Work::Meshes
                && pass.read.len() <= 2
                && pass.read.iter().all(|read| occlusion(read) || ahead(read));
            // A pass of layers may read one target: its backdrop, which glass shows (`glass.rs`).
            let layers_read =
                matches!(pass.work, Work::Layers { .. }) && pass.read == [crate::glass::BACKDROP];
            #[cfg(feature = "mirror")]
            if let Work::Mirror { y, .. } = &pass.work {
                if !y.is_finite() {
                    let problem = "mirrors in a plane whose height is not a finite number".to_owned();
                    return Err(GraphError::Effect { pass: pass.name.clone(), problem });
                }
            }
            if !matches!(pass.work, Work::Effect { .. })
                && !pass.read.is_empty()
                && !meshes_read
                && !layers_read
            {
                return Err(GraphError::NotDrawn {
                    pass: pass.name.clone(),
                    what: "reads targets, which only an effect can do; remove `read`".to_owned(),
                });
            }
            if let Work::Outline { from, to, ring, threshold, strength } = &pass.work {
                if let Some(problem) = ring_problem(*from, *to, ring, *threshold, *strength) {
                    return Err(GraphError::Effect { pass: pass.name.clone(), problem });
                }
            }
            if let Work::Effect { name, threshold, strength } = &pass.work {
                let effect = |problem: String| GraphError::Effect { pass: pass.name.clone(), problem };
                if !threshold.is_finite() || !strength.is_finite() {
                    return Err(effect("needs finite threshold and strength numbers".to_owned()));
                }
                if name == "bright" && (*threshold < 0.0 || (written == Format::Rgba8 && *threshold >= 1.0)) {
                    return Err(effect("needs a threshold at least 0, and below 1 for an 8-bit target; use rgba16f for radiance at or above 1".to_owned()));
                }
                let game = self.effects.iter().map(|effect| (effect.name.as_str(), effect.reads));
                let lens = crate::focused::EFFECTS.iter().map(|(known, reads, _)| (*known, *reads));
                let mut every = EFFECTS.iter().copied().chain(game).chain(lens);
                let Some((_, reads)) = every.find(|(known, _)| known == name) else {
                    let game = self.effects.iter().map(|effect| effect.name.as_str());
                    let known: Vec<&str> = EFFECTS.iter().map(|(known, _)| *known).chain(game).collect();
                    return Err(effect(format!(
                        "runs `{name}`, which is not an effect: {}",
                        known.join(", ")
                    )));
                };
                if pass.read.len() != reads {
                    let problem = format!("reads {} targets, and `{name}` reads {reads}", pass.read.len());
                    return Err(effect(problem));
                }
                // What `taa` writes is read again to be kept, and the frame cannot be.
                if name == crate::steady::TAA && pass.into == FRAME {
                    return Err(effect(
                        "runs `taa` into `frame`: write a target and `copy` it to `frame`".to_owned(),
                    ));
                }
            }
            for read in &pass.read {
                format(read).ok_or_else(|| missing(read))?;
                if *read == pass.into {
                    return Err(GraphError::ReadsItself { pass: pass.name.clone(), target: read.clone() });
                }
                if read == FRAME {
                    return Err(GraphError::NotDrawn {
                        pass: pass.name.clone(),
                        what: "reads `frame`".to_owned(),
                    });
                }
                if !self.passes[..at].iter().any(|before| before.into == *read) {
                    let target = read.clone();
                    return Err(GraphError::ReadBeforeWritten { pass: pass.name.clone(), target });
                }
            }
        }
        // Cull: walk back from `frame`, keeping a pass that writes what a kept pass, or
        // the frame, needs.
        let mut needed = vec![FRAME.to_owned()];
        let mut kept = vec![false; self.passes.len()];
        for (at, pass) in self.passes.iter().enumerate().rev() {
            if needed.contains(&pass.into) {
                kept[at] = true;
                needed.extend(pass.read.iter().chain(&pass.depth).cloned());
            }
        }
        let culled =
            self.passes.iter().zip(&kept).filter(|(_, kept)| !**kept).map(|(pass, _)| pass.name.clone());
        let culled = culled.collect();
        let passes: Vec<&PassSpec> =
            self.passes.iter().zip(&kept).filter(|(_, kept)| **kept).map(|(p, _)| p).collect();
        let Some(last_into_frame) = passes.iter().rposition(|pass| pass.into == FRAME) else {
            return Err(GraphError::NoFrame);
        };

        // Each kept target lives from the pass that first writes it to the last that
        // reads it; two of one format and size whose lives do not overlap share a slot.
        let life = |name: &str| {
            let touches = |pass: &&PassSpec| {
                pass.into == name
                    || pass.read.iter().any(|read| read == name)
                    || pass.depth.as_deref() == Some(name)
            };
            let first = passes.iter().position(touches)?;
            let last = passes.iter().rposition(touches)?;
            Some((first, last))
        };
        let mut slots: Vec<((Format, Size), usize)> = Vec::new();
        let mut targets = Vec::new();
        for target in &self.targets {
            let Some((first, last)) = life(&target.name) else {
                continue;
            };
            let shape = (target.format, target.size);
            let free = slots.iter().position(|(kind, until)| *kind == shape && *until < first);
            let slot = match free {
                Some(slot) => {
                    slots[slot].1 = last;
                    slot
                }
                None => {
                    slots.push((shape, last));
                    slots.len() - 1
                }
            };
            targets.push((target.name.clone(), slot));
        }
        let slot_of = |name: &str| targets.iter().find(|(target, _)| target == name).map(|(_, slot)| *slot);

        let mut pipelines: Vec<PipelineKind> = Vec::new();
        let mut pipeline_of = |kind: PipelineKind| {
            pipelines.iter().position(|known| *known == kind).unwrap_or_else(|| {
                pipelines.push(kind);
                pipelines.len() - 1
            })
        };
        // The pass of meshes that draws each sky for it, if one does (`Step::within`).
        let within = |at: usize| {
            let into = &passes.get(at).filter(|pass| pass.work == Work::Sky)?.into;
            let next =
                passes[at + 1..].iter().position(|pass| pass.into == *into || pass.read.contains(into));
            let next = at + 1 + next?;
            (passes[next].work == Work::Meshes && passes[next].depth.is_some()).then_some(next)
        };
        let mut steps = Vec::new();
        for (at, pass) in passes.iter().enumerate() {
            let written = format(&pass.into).expect("checked above");
            let kind = match &pass.work {
                Work::Layers { .. } => PipelineKind::Quads(written),
                Work::Outline { .. } => PipelineKind::Ring(written),
                Work::Effect { name, .. } => {
                    // What `taa` wrote is kept for the next frame by `taa_keep` (`run/steady.rs`).
                    if name == crate::steady::TAA {
                        pipeline_of(PipelineKind::Effect(
                            crate::steady::KEEP.to_owned(),
                            Format::Rgba16Float,
                            false,
                        ));
                    }
                    let whole = written == Format::Rgba8
                        && pass.read.iter().all(|read| format(read) == Some(Format::Rgba8));
                    PipelineKind::Effect(name.clone(), written, whole)
                }
                Work::Sky => PipelineKind::Sky(written, within(at).is_some()),
                #[cfg(feature = "mirror")]
                Work::Meshes | Work::Mirror { .. } => {
                    self.lit_mesh_pipelines(pass, &passes, written, &mut pipeline_of)
                }
                #[cfg(not(feature = "mirror"))]
                Work::Meshes => {
                    let (depth, shaded) =
                        (pass.depth.is_some(), pass.read.iter().any(|read| read == OCCLUSION));
                    // Each material's pipeline beside the plain one.
                    for material in 1..=self.materials.len() as u32 {
                        pipeline_of(PipelineKind::Meshes(written, depth, material, shaded));
                    }
                    // And a ground's, in its picture layers, and one in its colour.
                    pipeline_of(PipelineKind::Meshes(written, depth, GROUND, shaded));
                    pipeline_of(PipelineKind::Meshes(written, depth, GROUND_PLAIN, shaded));
                    // And the specks', in a program that draws them.
                    #[cfg(feature = "specks")]
                    pipeline_of(PipelineKind::Specks(written, depth));
                    PipelineKind::Meshes(written, depth, 0, shaded)
                }
                Work::Distance => {
                    // Each material's beside the plain one, and a ground's tiles'.
                    for material in (1..=self.materials.len() as u32).chain([GROUND]) {
                        pipeline_of(PipelineKind::Distance(written, pass.depth.is_some(), material));
                    }
                    PipelineKind::Distance(written, pass.depth.is_some(), 0)
                }
            };
            let depth = pass.depth.as_ref().and_then(|depth| {
                let first = !passes[..at].iter().any(|before| before.depth == pass.depth);
                Some((slot_of(depth)?, first))
            });
            steps.push(Step {
                name: pass.name.clone(),
                work: pass.work.clone(),
                into: slot_of(&pass.into),
                read: pass.read.iter().filter_map(|read| slot_of(read)).collect(),
                depth,
                names: (pass.into.clone(), pass.read.clone()),
                clear: within(at).is_none()
                    && !(0..at).any(|before| passes[before].into == pass.into && within(before).is_none()),
                bars: at == last_into_frame,
                pipeline: pipeline_of(kind),
                within: within(at),
            });
        }
        pipeline_of(PipelineKind::Quads(Format::Rgba8));
        let quads: Vec<Format> = pipelines
            .iter()
            .filter_map(|kind| if let PipelineKind::Quads(format) = kind { Some(*format) } else { None })
            .collect();
        // A pixel-perfect game's world beside each, after them.
        #[cfg(feature = "pixel")]
        let pixel: Vec<PipelineKind> =
            quads.iter().filter(|_| self.raster.pixel).map(|format| PipelineKind::Pixel(*format)).collect();
        // Beside each, the shapes' and the twin that draws a run mixing shelves (`shelf::mix`).
        pipelines.extend(quads.iter().flat_map(|at| [PipelineKind::Shapes(*at), PipelineKind::Mixed(*at)]));
        #[cfg(feature = "pixel")]
        pipelines.extend(pixel);
        #[cfg(feature = "lights2d")]
        pipelines.extend(self.lit_pipelines(&quads));
        // Each material's sprites beside each, last: a graph without is the one it was.
        if self.sprites() {
            let materials = 1..=self.materials.len() as u32;
            pipelines
                .extend(quads.iter().flat_map(|at| materials.clone().map(|m| PipelineKind::Sprite(*at, m))));
        }
        Ok(Compiled {
            steps,
            culled,
            slots: slots.into_iter().map(|(shape, _)| shape).collect(),
            targets,
            pipelines,
            materials: self.materials.clone(),
            effects: self.effects.clone(),
            raster: self.raster,
        })
    }
}
/// What is wrong with an outline pass's numbers, if anything.
fn ring_problem(from: i32, to: i32, ring: &Ring, threshold: f32, strength: f32) -> Option<String> {
    let reach = |width: f32| width > 0.0 && width <= RING_WIDEST;
    if from > to {
        Some(format!("rings the layers from {from} to {to}, which are none"))
    } else if !ring.widths.iter().all(|width| reach(*width)) {
        Some(format!(
            "reaches {:?} points out, and a ring's ink and rim reach more than 0 and at most {RING_WIDEST}",
            ring.widths
        ))
    } else if ring.ink > 0xff_ffff || ring.rim > 0xff_ffff {
        Some("has a colour that is not 0xRRGGBB".to_owned())
    } else if !(0.0..0.9).contains(&threshold) || !(0.0..=1.0).contains(&strength) {
        Some("needs a threshold from 0 to under 0.9 and a strength from 0 to 1".to_owned())
    } else {
        None
    }
}

#[cfg(test)]
#[path = "graph_tests.rs"]
mod tests;
