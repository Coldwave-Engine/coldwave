//! Optional mesh raster settings. Legacy games keep one sample and their old paint.
use crate::graph::{Graph, GraphError, Work};

/// Game-wide mesh raster settings. All are opt-in until kept shots have been reviewed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Raster {
    /// Samples per pixel: 1 (default), or 4.
    pub samples: u32,
    /// Honour glTF single-sided materials.
    pub cull: bool,
    /// Honour each texture's sampler, with compatible anisotropy.
    pub samplers: bool,
    /// Texels a side a pictured sky is seen at (`[render.sky] size`); 0: the default.
    pub sky: u32,
    /// Whether a light that says `shadows` casts them (`[render] shadows`).
    pub shadows: bool,
    /// The most cascades a sun's map is split into, whatever its light asks
    /// (`[render] cascades`, 1 to 4); 0: as the light asks.
    pub cascades: u32,
    /// How many point and spot lights a frame is lit by at most, the strongest first
    /// (`[render] lights`, 1 to [`crate::MOST_LIGHTS`]); 0: as many as it holds. Only in a
    /// program that draws 3D: a 2D game has no such lights.
    #[cfg(feature = "3d")]
    pub lights: u32,
    /// Whether a lamp of the game lights the fog ([`crate::PointLight::fog`]): what works out
    /// a pixel's fog then adds that light (`fog_light.rs`). Only in a program that draws 3D.
    #[cfg(feature = "3d")]
    pub fog_lights: bool,
    /// Whether a frame of the game can be lit by more than the strongest [`crate::LIGHTS`]
    /// ([`crate::View3::more`]): its lit pipelines then add those a pixel's cell has
    /// (`shaders/many.wgsl`), and a game that says no draws none past the strongest. Only in
    /// a program that draws 3D.
    #[cfg(feature = "3d")]
    pub many_lights: bool,
    /// Whether the game grows cover round the eye ([`crate::Cover`]): the skinned variants
    /// of its lit pipelines then place it (`grown.wgsl`). Only in a program that
    /// draws 3D.
    #[cfg(feature = "3d")]
    pub grown: bool,
    /// Pixel-perfect 2D (`[window] pixel`): the world's quads are drawn as at the frame's
    /// own pixels, each pixel of the target showing what the middle of its frame pixel
    /// shows (`pixel.wgsl`, the `pixel` feature's).
    #[cfg(feature = "pixel")]
    pub pixel: bool,
    /// 2D lights: a lit layer's quads are drawn by the lit quads' pipeline (`lit.wgsl`).
    #[cfg(feature = "lights2d")]
    pub lit: bool,
    /// Whether the game has baked light (`[render.baked]`): its lit pipelines read the grid
    /// (`const BAKED`, `shaders/baked.wgsl`) in place of the light that is everywhere.
    /// Only in a program with baked light.
    #[cfg(feature = "baked")]
    pub baked: bool,
    /// Screen-space reflections (`[render] ssr`, `ssr.rs`): the lit meshes trace what they
    /// reflect in the picture `taa` kept, which the graph must have. Only in a program with
    /// reflections (the `mirror` feature).
    #[cfg(feature = "mirror")]
    pub ssr: bool,
}
impl Default for Raster {
    fn default() -> Self {
        Self {
            samples: 1,
            cull: false,
            samplers: false,
            sky: 0,
            shadows: true,
            cascades: 0,
            #[cfg(feature = "3d")]
            lights: 0,
            #[cfg(feature = "3d")]
            fog_lights: false,
            #[cfg(feature = "3d")]
            many_lights: false,
            #[cfg(feature = "3d")]
            grown: false,
            #[cfg(feature = "pixel")]
            pixel: false,
            #[cfg(feature = "lights2d")]
            lit: false,
            #[cfg(feature = "baked")]
            baked: false,
            #[cfg(feature = "mirror")]
            ssr: false,
        }
    }
}
/// One warmed pipeline's raster state; faces 0: both, 1: CCW front, 2: CW front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Mode {
    pub samples: u32,
    pub faces: u32,
    pub coverage: bool,
    /// Cut a masked part by its cutoff (`const MASK`): the one lit module that can discard.
    pub mask: bool,
    /// Preserve linear light until explicit ACES presentation.
    pub hdr: bool,
    /// Bend corners by their joints (`skin.rs`): a posed mesh's pipeline.
    pub skin: bool,
    /// The twin of a lit pipeline for what fades ([`Self::blends`]): it keeps only the pixels a
    /// screen door keeps (`shaders/screen.wgsl`: a level of detail or a far thing fading), and
    /// blends (a thing faded by its opacity, one see-through that writes depth).
    pub dither: bool,
    /// Draw a scatter's far places (`impostor.rs`): its corners are places, not a model's.
    pub impostors: bool,
    /// Lit by a physical sky (`PHYSICAL` in the module, `physical.rs`): its terms are not in
    /// the module of a frame without one, so such a frame draws as it did before the sky.
    pub physical: bool,
    /// Lit by the lights past the strongest too (`MANY` in `stage::specialize`): the game's,
    /// every lit pipeline alike ([`Raster::many_lights`]), so none is made when a frame first
    /// has more. Only in a program that draws 3D.
    #[cfg(feature = "3d")]
    pub many: bool,
    /// Its fog, or the sky's, has the light lamps give it (`fog_light.rs`): the game's, every
    /// lit pipeline and the sky's alike ([`Raster::fog_lights`]).
    #[cfg(feature = "3d")]
    pub fog_lights: bool,
    /// Its skinned variant places what grows too ([`Raster::grown`]): the game's, every
    /// pipeline of meshes alike.
    #[cfg(feature = "3d")]
    pub grown: bool,
    /// Test depth and write none (`over.rs`): a see-through thing's pipeline.
    pub over: bool,
    /// And can draw one piece of it, between two distances ahead (`CUT` in `stage.rs`): every
    /// see-through twin of a game with fur, so a game with none pays nothing for it.
    #[cfg(feature = "fur")]
    pub pieces: bool,
    /// Which side of a see-through thing is drawn, where both are and it is drawn in two
    /// passes (`over.rs`): 1 the faces turned away, 2 the faces turned to the eye; 0 both.
    pub side: u32,
    /// The hull of an outline (`outlines.rs`): the faces turned away from the eye, pushed
    /// out, in one colour. `faces` 2 for a mirrored thing's, whose faces wind the other way.
    pub outline: bool,
    /// The hull drawn again after its thing (`AFTER` in `outline.wgsl`): it writes the depth
    /// where the line is, and its colour only where its own surface is not hidden.
    pub after: bool,
    /// A distance pass's for `taa` (`steady.rs`): it writes each surface's motion as a
    /// second target too (`shaders/motion.wgsl`).
    pub motion: bool,
    /// A distance pass's that fills the depth its meshes then test (`Graph::shared_depth`): drawn
    /// a little farther, so that each surface it leaves passes their strict test, and a masked
    /// part cut a little inside its cutoff (`FILLS` in `occlusion.wgsl`).
    pub fills: bool,
    /// A distance pass's whose material throws no pixel away itself: it draws whole things alone,
    /// and its door twin what may show something behind it ([`Self::bare`]).
    pub whole: bool,
    /// And its material's functions read the clock: each corner is placed again at the kept
    /// frame's (`CLOCKED`), whether its thing moved or not.
    pub clocked: bool,
    /// A meshes pass's whose picture `taa` steadies: its see-through twins (`over`) and its
    /// specks take what they cover from the target's alpha, the mask by which `taa` gives
    /// the new frame more of a pixel (`steady.rs`). Its other pipelines are as they were.
    pub marks: bool,
    /// The depth reset before a view model (`run/views.rs`, `shaders/reset.wgsl`): one
    /// triangle over the target at the far depth, compared with nothing, writing no
    /// colour; of a lit meshes pipeline's format and samples.
    pub reset: bool,
    /// Lit by baked light (`BAKED` in the module, `baked.wgsl`): the game's, every one of its
    /// lit pipelines alike, so a game with none has modules with the line as it was.
    #[cfg(feature = "baked")]
    pub baked: bool,
}
impl Mode {
    /// Whether a lit pipeline of it blends what it draws over what is behind: one that draws
    /// whole things alone does not. A card that finds what is hidden before it lights (Apple's)
    /// cannot under a pipeline that blends, or whose shader can throw a pixel away.
    #[cfg(any(feature = "wgpu", feature = "3d"))]
    pub(crate) fn blends(self) -> bool {
        self.dither || self.over || self.outline
    }

    /// Whether a distance pipeline of it writes how far ahead each surface is and asks nothing
    /// else: no picture, no material, no pixel thrown away.
    pub(crate) fn bare(self) -> bool {
        self.whole && !self.dither
    }
}
impl Default for Mode {
    fn default() -> Self {
        Self {
            samples: 1,
            faces: 0,
            coverage: false,
            mask: false,
            hdr: false,
            skin: false,
            dither: false,
            impostors: false,
            physical: false,
            #[cfg(feature = "3d")]
            many: false,
            #[cfg(feature = "3d")]
            fog_lights: false,
            #[cfg(feature = "3d")]
            grown: false,
            over: false,
            #[cfg(feature = "fur")]
            pieces: false,
            side: 0,
            outline: false,
            after: false,
            motion: false,
            fills: false,
            whole: false,
            clocked: false,
            marks: false,
            reset: false,
            #[cfg(feature = "baked")]
            baked: false,
        }
    }
}
/// A negative placement reverses winding. Runs with different winding cannot instance.
pub(crate) fn mirrored(draw: &crate::MeshDraw) -> bool {
    let [a, b, c] = draw.rows;
    a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
        + a[2] * (b[0] * c[1] - b[1] * c[0])
        < 0.0
}
pub(crate) fn check(graph: &Graph) -> Result<(), GraphError> {
    let bad = |pass: &str, what: &str| GraphError::NotDrawn { pass: pass.to_owned(), what: what.to_owned() };
    if ![1, 4].contains(&graph.raster.samples) {
        return Err(bad("render.msaa", "must be 1 or 4"));
    }
    #[cfg(feature = "mirror")]
    if graph.raster.ssr && !graph.passes.iter().any(|pass| crate::steady::steadies(&pass.work)) {
        return Err(bad("render.ssr", "traces reflections in what `taa` kept; add `[render] taa = {}`"));
    }
    if graph.raster.samples == 1 {
        return Ok(());
    }
    for (at, pass) in graph.passes.iter().enumerate() {
        if !matches!(pass.work, Work::Meshes | Work::Sky) {
            continue;
        }
        // Multisampled colour survives sky and mesh passes; a later one-sample writer cannot load it.
        if graph.passes[..at]
            .iter()
            .any(|p| p.into == pass.into && !matches!(p.work, Work::Meshes | Work::Sky))
        {
            return Err(bad(&pass.name, "with MSAA, draw sky and meshes before effects or layers into the same target; use a separate target for the 3D passes"));
        }
        if let Some(depth) = &pass.depth {
            let size = |name: &str| {
                graph.targets.iter().find(|t| t.name == name).map_or(crate::graph::Size::Frame, |t| t.size)
            };
            if size(depth) != size(&pass.into) {
                return Err(bad(&pass.name, "needs depth and colour targets of the same size for MSAA"));
            }
        }
    }
    Ok(())
}

impl crate::graph::PipelineKind {
    /// The format of the target it draws into.
    pub fn format(&self) -> crate::graph::Format {
        match *self {
            crate::graph::PipelineKind::Quads(format)
            | crate::graph::PipelineKind::Effect(_, format, _)
            | crate::graph::PipelineKind::Shapes(format)
            | crate::graph::PipelineKind::Mixed(format)
            | crate::graph::PipelineKind::Sky(format, _)
            | crate::graph::PipelineKind::Ring(format)
            | crate::graph::PipelineKind::Sprite(format, _) => format,
            #[cfg(feature = "pixel")]
            crate::graph::PipelineKind::Pixel(format) => format,
            #[cfg(feature = "masks")]
            crate::graph::PipelineKind::Masked(format, _) => format,
            #[cfg(feature = "lights2d")]
            crate::graph::PipelineKind::Lit(format, _) => format,
            crate::graph::PipelineKind::Meshes(format, ..)
            | crate::graph::PipelineKind::Specks(format, _)
            | crate::graph::PipelineKind::Distance(format, ..) => format,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn msaa_refuses_a_single_sample_writer_before_meshes_and_invalid_counts() {
        let mut graph = Graph::implicit_3d();
        graph.raster.samples = 2;
        assert!(graph.compile().unwrap_err().to_string().contains("1 or 4"));
        graph.raster.samples = 4;
        graph.passes.swap(0, 1);
        assert!(graph.compile().unwrap_err().to_string().contains("before effects or layers"));
        graph.raster.samples = 1;
        graph.compile().unwrap();
    }
}
