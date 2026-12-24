//! The seam between the graph and a backend ([`Device`]): a handful of calls that make
//! things on the device and draw a pass from a list of commands, which each backend
//! implements once.

use super::{instances, BufferUse, Command, Dest, Things};
use crate::error::GfxError;
use crate::graph::{EffectSpec, Format, MaterialSpec, PipelineKind};
use crate::raster::Mode;

/// The seam between the graph and a backend: the calls everything above is built on.
pub(crate) trait Device {
    /// Where a frame is drawn: a target, or the window's frame.
    type View: ?Sized;
    /// The pictures a frame's quads name.
    type Image;
    /// A picture's layer on its shelf, its shelf's number (0: none), and whether the shelf
    /// has levels (`shelf::Seen`).
    fn placed(image: &Self::Image) -> (u32, u32, bool);
    /// The meshes a frame's meshes pass names.
    #[cfg(not(feature = "mirror"))]
    type Mesh;
    /// The meshes a frame's meshes pass names, each saying whether it is a flat mirror's
    /// part, which is not drawn into the mirror (`run/mirror.rs`).
    #[cfg(feature = "mirror")]
    type Mesh: super::mirror::Part;
    /// Whether this view uses the window's colour format.
    fn window(view: &Self::View) -> bool;
    /// Whether a mesh draws both faces and whether it is alpha masked.
    fn paint(mesh: &Self::Mesh) -> (bool, bool);
    /// Whether a mesh's paint is see-through (blended): one loaded has the see-through
    /// pipelines made (`over.rs`) before any is drawn.
    fn blends(_mesh: &Self::Mesh) -> bool {
        false
    }
    /// Set file sampler policy before meshes are uploaded.
    fn samplers(&mut self, enabled: bool);
    /// This frame's own pictures of each material and effect (`View3::pictures`), which a
    /// device binds after the pipelines that read them (`stage::Owned`).
    fn own_pictures(&mut self, pictures: &crate::stage::OwnPictures) {
        let _ = pictures;
    }
    /// Makes a buffer of `bytes`; returns its number.
    fn buffer(&mut self, bytes: u64, usage: BufferUse) -> u32;
    /// Writes `bytes` at the start of a buffer.
    fn write(&mut self, buffer: u32, bytes: &[u8]) {
        self.write_at(buffer, 0, bytes);
    }
    /// Writes a changed range of a persistent buffer, at a byte offset.
    fn write_at(&mut self, buffer: u32, offset: u64, bytes: &[u8]);
    /// Applies scattered changed instances in one upload when compute is available.
    /// False leaves the caller's coalesced range writes in charge.
    fn patch_instances(
        &mut self,
        _buffer: u32,
        _draws: (&[crate::MeshDraw], &[u32]),
        _dirty: &[bool],
    ) -> bool {
        false
    }
    /// Lets go of a buffer.
    fn free_buffer(&mut self, buffer: u32);
    /// Copies instance ranges on the device, ordered between the passes using them.
    fn copy_buffer(&mut self, from: u32, to: u32, read: u64, write: u64, bytes: u64);
    /// Gather visible slots. A compute backend can do this in one dispatch.
    fn compact(&mut self, from: u32, to: u32, slots: &[usize]) {
        instances::copy_slots(self, from, to, slots);
    }
    /// Whether scattered slots are gathered a copy a run here, with no compute to do it
    /// in one (WebGL2): the caller then packs many runs for [`Device::copy_packed`].
    fn gathers_by_copies(&self) -> bool {
        false
    }
    /// Puts packed instances at the start of `to`, between the passes as a copy lies.
    fn copy_packed(&mut self, _to: u32, _bytes: &[u8]) {}
    /// Whether this backend can compact frustum survivors and write indirect counts.
    fn compute_culling(&self) -> bool {
        false
    }
    /// Culls stable runs into the destination. False leaves selection to the CPU.
    fn cull(&mut self, _from: u32, _to: u32, _plan: &crate::cull::Plan) -> bool {
        false
    }
    /// Binds a uniform buffer as group 0 of the quads; returns the bind group's number.
    fn uniforms(&mut self, buffer: u32) -> u32;
    /// Writes the frame's 2D lights' block (`lit2d::block`), which the lit quads read beside
    /// group 0's camera.
    #[cfg(feature = "lights2d")]
    fn lights2d(&mut self, bytes: &[u8]);
    /// Makes a target `width` by `height` that passes draw into and effects read;
    /// returns its number.
    fn target(&mut self, format: Format, width: u32, height: u32, samples: u32, window: bool) -> u32;
    /// Lets go of a target.
    fn free_target(&mut self, target: u32);
    /// Binds the view's uniform buffer as group 0 of the meshes, with the depth target
    /// `shadow` and `spot` as the two maps (a pixel never read with None), the targets
    /// `read` as the ambient occlusion (a white pixel with None) and how far ahead each
    /// surface is, which an outline's hull reads (`outlines.rs`; a white pixel with None),
    /// the frame's picture `joints` (the physical sky's data atop the joints skinned meshes
    /// are bent by, `skin.rs`), and `data` the baked light (a texel of nothing with None).
    #[allow(clippy::too_many_arguments)]
    fn view(
        &mut self,
        buffer: u32,
        shadow: Option<u32>,
        spot: Option<u32>,
        atlas: Option<u32>,
        read: [Option<u32>; 2],
        joints: u32,
        data: super::Read<'_>,
    ) -> u32;
    /// Binds the view's uniform buffer and the joints picture as group 0 of the shadow
    /// pass; returns its number.
    fn shadow_group(&mut self, buffer: u32, joints: u32) -> u32;
    /// Makes the frame's picture of the sky's data and the joints (`skin.rs`): `rows` rows
    /// of 32-bit float texels the shaders read whole; returns its number, freed as a target is.
    fn joints(&mut self, rows: u32) -> u32;
    /// Writes whole rows of texels into the frame's picture `joints`, from row `first`.
    fn write_joints(&mut self, joints: u32, first: u32, bytes: &[u8]);
    /// Builds the shadow pass's pipeline for material `material` (0: none; [`GROUND`]: a
    /// ground's tiles): its corners placed as the lit pipeline of `mode` places them, into
    /// depth alone. Made the first time a frame casts shadows.
    ///
    /// [`GROUND`]: crate::stage::GROUND
    fn shadow_pipeline(
        &mut self,
        materials: &[MaterialSpec],
        material: u32,
        mode: Mode,
    ) -> Result<u32, GfxError>;
    /// Binds three targets and a uniform buffer as group 0 of an effect (the third is what
    /// `taa` kept, the first again for any other); returns the bind group's number.
    fn effect(&mut self, reads: [u32; 3], uniforms: u32) -> u32;
    /// Binds a target as group 1 of the quads, as a picture is: what glass shows.
    fn picture(&mut self, target: u32) -> u32;
    /// Lets go of a bind group.
    fn free_group(&mut self, group: u32);
    /// Writes `baked`'s texels into the texture the view groups bind, which is the same size:
    /// light that changes as the game plays (`Baked::set_probes`), with nothing bound again.
    #[cfg(feature = "baked")]
    fn relight(&mut self, baked: &crate::Baked) {
        let _ = baked;
    }
    /// Builds a pipeline; returns its number. Only ever when a graph is made ready. A
    /// pipeline of meshes takes its material's functions from `materials`, one of a game's
    /// effect its function from `effects`.
    fn pipeline(
        &mut self,
        kind: &PipelineKind,
        materials: &[MaterialSpec],
        effects: &[EffectSpec],
        mode: Mode,
    ) -> Result<u32, GfxError>;
    /// Draws one pass into `into`, cleared to `clear` first when it is given, by running
    /// `commands` in order; tested against the target `depth` names, cleared first when it
    /// says so.
    ///
    /// `name` is what the pass is called where the device times passes (`gfx/timing.rs`).
    /// `multisample` is the target it draws its samples into, resolved into `into`, and
    /// whether a later pass of the frame draws into them again: when none does, they are
    /// not written out (a tiled card keeps them in its own memory), only the resolve.
    #[allow(clippy::too_many_arguments)]
    fn pass(
        &mut self,
        name: &str,
        into: Dest<'_, Self::View>,
        depth: Option<(u32, bool)>,
        clear: Option<[f64; 4]>,
        commands: &[Command],
        things: Things<'_, Self>,
        multisample: Option<(u32, bool)>,
    );
    /// Sends what the passes since the last call recorded to the device.
    fn submit(&mut self);
}
