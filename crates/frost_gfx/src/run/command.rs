//! What a pass is drawn by: its commands, and where it draws.

#[allow(unused_imports)]
use super::Device;

/// One command of a pass, as the device runs it. Buffers, bind groups and pipelines are
/// the numbers the device gave when it made them; an image is its place in the frame's
/// slice of images, 0 being the white pixel a quad with none samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Pipeline(u32),
    /// Bind group 0 of the quads: the camera's uniforms made over a buffer.
    Uniforms(u32),
    /// Bind group 1 of the quads: an image and its sampler.
    Image(u32),
    /// Bind group 1 of the quads: a target as a picture ([`Device::picture`]), a glass
    /// box's backdrop.
    Picture(u32),
    /// The selected spot's picture as group 2; 0 is the existing white pixel.
    Cookie(u32),
    /// What the pass's lit pipelines reflect, by the devices' numbers: a flat mirror's
    /// target and the picture `taa` kept (`ssr.rs`), each None where it reads none. Each
    /// pipeline that reads them binds both as group 3 (`stage::Owned::mirror`).
    #[cfg(feature = "mirror")]
    Reflections {
        mirror: Option<u32>,
        kept: Option<u32>,
    },
    /// Bind group 0 of an effect: the targets it reads and its uniforms.
    Effect(u32),
    /// The instance buffer, and how many bytes of it this pass uses.
    Instances(u32, u64),
    /// The shapes' buffer (one entry a quad, beside its instance), and how many bytes.
    Shapes(u32, u64),
    /// `vertices` corners for each of `count` instances from `first`.
    Draw {
        vertices: u32,
        first: u32,
        count: u32,
    },
    /// The sky in a pass of meshes, by its pipeline (`run/sky.rs`): where no depth is written
    /// yet, or with `everywhere` over every pixel.
    Sky {
        pipeline: u32,
        everywhere: bool,
    },
    /// Bind group 0 of the meshes: how they are seen and lit.
    View(u32),
    /// The placed meshes' instance buffer, and how many bytes of it this pass uses.
    MeshInstances(u32, u64),
    /// Every triangle of a mesh, by its place in the frame's slice of meshes, for each of
    /// `count` instances from `first` of the instance buffer; of a tiled mesh, those of one
    /// tile, by its level and its place in the level. With `outline`, the hull of their
    /// outlines (`outlines.rs`), read with the mesh's smoothed normals.
    Mesh {
        mesh: u32,
        first: u32,
        count: u32,
        tile: Option<(u32, u32)>,
        opaque: bool,
        outline: bool,
    },
    /// What follows draws into a square of the target: its corner, x then y from the top,
    /// and its side, in pixels (a face of the shadow atlas).
    /// What follows draws only into a rectangle of the target: its corner, x then y from
    /// the top, and its width and height, in pixels.
    Scissor([u32; 4]),
    /// What the stencil is tested against, and written as: how many masks deep.
    #[cfg(feature = "masks")]
    Stencil(u32),
    Viewport {
        at: [u32; 2],
        side: u32,
    },
}

/// Where a pass draws: what the frame is drawn into (a target or a window), or one of
/// the graph's targets by the number the device gave it.
pub(crate) enum Dest<'a, V: ?Sized> {
    Frame(&'a V),
    Target(u32),
    /// A target, and a second its pipelines write beside it, cleared to zeros first: a
    /// distance pass's and each surface's motion (half floats), in a graph with `taa`
    /// (`steady.rs`).
    Beside(u32, u32),
    /// No colour: a pass into its depth target alone (the sun's shadow map).
    Nothing,
}

/// Counts what a pass asks of the device, for the profiler: the pass, each pipeline set
/// that is not the one set before it, and each bind group set (`pipeline_binds`,
/// `group_binds`). A device calls it once a pass it draws.
pub(crate) fn tally(commands: &[Command]) {
    if !frost_profile::WORK {
        return;
    }
    let (mut pipelines, mut groups, mut last) = (0, 0, None);
    for command in commands {
        match *command {
            Command::Pipeline(pipeline) if last != Some(pipeline) => {
                pipelines += 1;
                last = Some(pipeline);
            }
            Command::Uniforms(_)
            | Command::Image(_)
            | Command::Picture(_)
            | Command::Cookie(_)
            | Command::Effect(_)
            | Command::View(_) => groups += 1,
            _ => {}
        }
    }
    frost_profile::work("passes", 1);
    frost_profile::work("pipeline_binds", pipelines);
    frost_profile::work("group_binds", groups);
}

/// What a pass's commands name: the frame's pictures, its meshes, and the sets of shelves its
/// quads bind (`shelf::Seen::sets`, by `Command::Image`).
pub(crate) type Things<'a, D> =
    (&'a [<D as Device>::Image], &'a [<D as Device>::Mesh], &'a [[u32; crate::shelf::SLOTS]]);
