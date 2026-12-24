//! The view's bind groups: with the shadow maps and ambient occlusion a pass reads, the
//! frame's picture of the physical sky's data and the joints (`skin.rs`), and the baked
//! light the frame has.
//!
//! A view model's draws ([`crate::Batch::held`]): what a first-person game holds, drawn
//! last in each pass that draws meshes (and in a graph with `taa` in its distance pass, so
//! `taa` has its distance and its motion), through a view of its own ([`crate::View3::held`]:
//! its own lens, no haze or fog) over instances of its own, written whole each frame (a rig
//! is a few draws). In a pass with depth, the depth is first taken back to the farthest
//! (`shaders/reset.wgsl`: one triangle, no colour, no new pass), so the world is before none
//! of it and its parts are tested against one another alone, with the whole range of depth.
//! Its group binds the frame's shadow maps and no ambient occlusion. A frame with none
//! writes and binds nothing here.
use super::{BufferUse, Command, Device, Meshes};
use crate::batch::{pack_meshes, MESH_INSTANCE_BYTES};
use crate::view3::VIEW_BYTES;

/// Bytes the view's buffer has past its block from the start: room for the lights' tail in a
/// game whose modules read it, one that can have more lights than the strongest
/// ([`crate::Raster::many_lights`]) or whose lamps light its fog (`fog_light.rs`), and none in
/// any other.
pub(super) fn room(raster: &crate::Raster) -> u64 {
    #[cfg(feature = "3d")]
    if raster.fog_lights {
        return crate::grid::TAIL_BYTES + crate::fog_cells::FOG_BYTES;
    }
    #[cfg(feature = "3d")]
    if raster.many_lights {
        return crate::grid::TAIL_BYTES;
    }
    let _ = raster;
    0
}

/// Whether a pass of the sky draws anything: a sky, or with none the light lamps give the fog
/// of a game that is drawn with it (`fog_light.rs`), over what the frame is cleared to.
pub(super) fn shows_sky(raster: &crate::Raster, view: &crate::View3) -> bool {
    #[cfg(feature = "3d")]
    if raster.fog_lights && view.lights_fog() {
        return true;
    }
    let _ = raster;
    view.sky.is_some()
}

/// What the lit meshes of `step` read, by the devices' numbers: its ambient occlusion and
/// how far ahead each surface is, bound in its view group; and, in a program with
/// reflections, a flat mirror's target and, with `ssr`, what `taa` kept, which are named
/// first in `commands` and bound apart (`mirror::reflections`).
pub(super) fn lit_reads(
    step: &crate::graph::Step,
    made: &super::Made,
    ssr: bool,
    commands: &mut Vec<Command>,
) -> [Option<u32>; 2] {
    let mut read = [None; 2];
    #[cfg(feature = "mirror")]
    let mut mirrored = None;
    for (slot, name) in step.read.iter().zip(&step.names.1) {
        #[cfg(feature = "mirror")]
        if super::mirror::is_mirror(name) {
            mirrored = Some(made.slots[*slot]);
            continue;
        }
        read[usize::from(name != crate::graph::OCCLUSION)] = Some(made.slots[*slot]);
    }
    #[cfg(feature = "mirror")]
    {
        let kept = made.steady.as_ref().filter(|_| ssr).map(super::steady::Kept::kept);
        super::mirror::reflections(mirrored, kept, commands);
    }
    #[cfg(not(feature = "mirror"))]
    let _ = (ssr, commands);
    read
}

impl Meshes {
    /// The view's bind group for a pass of lit meshes: the plain one, or with the shadow
    /// maps when the frame casts shadows and the targets `read`: its ambient occlusion and
    /// how far ahead each surface is (`outlines.rs`).
    pub(super) fn bound<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        cast: bool,
        read: [Option<u32>; 2],
    ) -> u32 {
        let map = |at: usize| self.shadows[at].as_ref().map(|shadows| shadows.map).filter(|_| cast);
        let atlas = self.atlas.as_ref().map(|atlas| atlas.map).filter(|_| cast);
        let wanted = [map(0), map(1), atlas, read[0], read[1]];
        match self.lit {
            _ if wanted == [None; 5] => self.group,
            Some((group, bound)) if bound == wanted => group,
            _ => {
                if let Some((old, _)) = self.lit.take() {
                    device.free_group(old);
                }
                let group = device.view(
                    self.view,
                    wanted[0],
                    wanted[1],
                    wanted[2],
                    [wanted[3], wanted[4]],
                    self.joints.0,
                    self.read(),
                );
                self.lit = Some((group, wanted));
                group
            }
        }
    }

    /// Follows the frame's physical sky and baked light (`view`'s): the sky is written into
    /// the frame's picture (`skin.rs`); when the baked light is another than the view groups
    /// were bound with, the plain group is bound again with it, and the lit one when next
    /// asked for.
    pub(super) fn follow_sky<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        view: &crate::View3,
        scratch: &mut Vec<u8>,
    ) {
        self.sky_for(device, view.atmosphere.as_ref(), scratch);
        #[cfg(feature = "baked")]
        let same = match (&self.baked, &view.baked) {
            (Some(a), Some(b)) => a.same_texture(b),
            (None, None) => true,
            _ => false,
        };
        // The same size of texture with other texels (live light): written in place, and
        // every group bound to it reads the new.
        #[cfg(feature = "baked")]
        if let (false, Some(a), Some(b)) = (same, &self.baked, &view.baked) {
            if a.size() == b.size() {
                device.relight(b);
                self.baked = view.baked.clone();
                return;
            }
        }
        #[cfg(feature = "baked")]
        if !same {
            self.baked = view.baked.clone();
            device.free_group(self.group);
            self.group = device.view(self.view, None, None, None, [None; 2], self.joints.0, self.read());
            if let Some((lit, _)) = self.lit.take() {
                device.free_group(lit);
            }
            self.unbind_held(device);
            // A flat mirror's view groups too (`run/mirror.rs`).
            #[cfg(feature = "mirror")]
            self.rebind_mirror(device);
        }
    }
}

/// What a view model keeps on the device, made when a frame first has one.
#[derive(Debug, Default)]
pub(crate) struct Held {
    made: Option<Made>,
    /// Its draws' runs, one instanced draw each.
    pub(super) runs: super::draws::Runs,
    /// What says where each of them was in the frame `taa` kept (`run/moves.rs`).
    moved: Vec<u32>,
    /// The depth reset of each pass's lit pipeline it was asked for in, by that pipeline.
    resets: Vec<(u32, u32)>,
}

#[derive(Debug)]
struct Made {
    view: u32,
    instances: u32,
    capacity: u64,
    /// Its view bound with the maps it was bound with: the sun's, the spot's, the atlas.
    group: Option<(u32, [Option<u32>; 3])>,
}

impl Meshes {
    /// Writes the frame's view model, when it has one: its view (the frame's `view` seen
    /// through its own clip, as `view` has it: drawn aside with the world under `taa`, with
    /// no haze or fog) and its instances.
    pub(super) fn write_held<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        view: &crate::View3,
        scratch: &mut Vec<u8>,
    ) {
        let Some(clip) = view.held.filter(|_| !batch.held.is_empty()) else { return };
        // With room for the tail of the lights past the strongest, as the frame's has.
        let bytes = VIEW_BYTES + self.room;
        let made = self.held.made.get_or_insert_with(|| Made {
            view: device.buffer(bytes, BufferUse::Uniform),
            instances: device.buffer(16 * MESH_INSTANCE_BYTES as u64, BufferUse::MeshInstances),
            capacity: 16,
            group: None,
        });
        let count = batch.held.len() as u64;
        if count > made.capacity {
            made.capacity = count.next_power_of_two();
            device.free_buffer(made.instances);
            made.instances =
                device.buffer(made.capacity * MESH_INSTANCE_BYTES as u64, BufferUse::MeshInstances);
        }
        device.write(made.view, &view.held_uniform(clip));
        // The lights past the strongest, as the frame's view has them (its own clip in the tail).
        #[cfg(feature = "3d")]
        if self.room > 0 && !view.more.is_empty() {
            device.write_at(made.view, VIEW_BYTES, &self.tail);
        }
        let mut moved = std::mem::take(&mut self.held.moved);
        self.kept.slots.moves.hold(batch.held, &mut moved);
        pack_meshes(batch.held, &moved, scratch);
        self.held.moved = moved;
        device.write(made.instances, scratch);
    }

    /// The view model's instance buffer and its view's group, bound with the frame's maps
    /// when it casts shadows; None when the frame has no view model. It reads no ambient
    /// occlusion (its view says so: [`crate::View3::held_uniform`]).
    fn held_bound<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        cast: bool,
    ) -> Option<(u32, u32)> {
        batch.view.held.filter(|_| !batch.held.is_empty())?;
        let map = |at: usize| self.shadows[at].as_ref().map(|shadows| shadows.map).filter(|_| cast);
        let atlas = self.atlas.as_ref().map(|atlas| atlas.map).filter(|_| cast);
        let wanted = [map(0), map(1), atlas];
        let joints = self.joints.0;
        #[cfg(feature = "baked")]
        let (baked, bakes) = (self.baked.clone(), self.bakes);
        let made = self.held.made.as_mut()?;
        match made.group {
            Some((group, bound)) if bound == wanted => Some((made.instances, group)),
            _ => {
                if let Some((old, _)) = made.group.take() {
                    device.free_group(old);
                }
                let group = device.view(
                    made.view,
                    wanted[0],
                    wanted[1],
                    wanted[2],
                    [None; 2],
                    joints,
                    super::Read {
                        #[cfg(feature = "baked")]
                        baked: baked.as_deref(),
                        #[cfg(feature = "baked")]
                        bakes,
                        #[cfg(not(feature = "baked"))]
                        none: std::marker::PhantomData,
                    },
                );
                made.group = Some((group, wanted));
                Some((made.instances, group))
            }
        }
    }

    /// Adds to `commands` the frame's view model's draws, last in a pass of meshes or of
    /// their distance, when it has one, with `with`'s pipelines over its own instances and
    /// view; returns how many. In a pass with depth (`reset`: its pipeline's kind, and the
    /// samples and motion of its mode) the depth reset is drawn first, made the first time
    /// it is asked for: a game with no view model makes none.
    pub(super) fn hold<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        (cast, reset): (bool, Option<(&crate::graph::PipelineKind, crate::raster::Mode)>),
        (commands, with, meshes): (&mut Vec<Command>, &super::draws::Drawn<'_>, &[D::Mesh]),
    ) -> u64 {
        let Some((instances, group)) = self.held_bound(device, batch, cast) else { return 0 };
        let mut calls = 0;
        if let Some((kind, mode)) = reset {
            let known = self.held.resets.iter().find(|(lit, _)| *lit == with.pipeline).map(|(_, made)| *made);
            let mode = crate::raster::Mode { reset: true, ..mode };
            let made = known.or_else(|| device.pipeline(kind, &[], &[], mode).ok());
            if let Some(made) = made {
                if known.is_none() {
                    self.held.resets.push((with.pipeline, made));
                }
                commands.push(Command::Pipeline(made));
                commands.push(Command::Draw { vertices: 3, first: 0, count: 1 });
                calls += 1;
            }
        }
        let bytes = batch.held.len() as u64 * MESH_INSTANCE_BYTES as u64;
        commands.push(Command::MeshInstances(instances, bytes));
        self.held.runs.keep(batch.held, &[], with.cull);
        calls
            + super::draws::draw_meshes::<D>(
                commands,
                (batch.held, None),
                &self.held.runs.ranges,
                with,
                group,
                meshes,
            )
    }

    /// Lets go of the view's group, to be bound again when next asked: after the frame's
    /// picture or the baked light it binds was made anew.
    pub(crate) fn unbind_held<D: Device + ?Sized>(&mut self, device: &mut D) {
        if let Some((group, _)) = self.held.made.as_mut().and_then(|made| made.group.take()) {
            device.free_group(group);
        }
    }

    /// Lets go of the views bound with the targets, to be bound again when next asked:
    /// after the targets were made anew, whose numbers are given out again.
    pub(super) fn unbind<D: Device + ?Sized>(&mut self, device: &mut D) {
        if let Some((lit, _)) = self.lit.take() {
            device.free_group(lit);
        }
        #[cfg(feature = "mirror")]
        if let Some((lit, _)) = self.mirror.as_mut().and_then(|glass| glass.lit.take()) {
            device.free_group(lit);
        }
        self.unbind_held(device);
    }

    /// Lets go of everything the view model has on the device.
    pub(super) fn free_held<D: Device + ?Sized>(&mut self, device: &mut D) {
        self.unbind_held(device);
        if let Some(made) = self.held.made.take() {
            device.free_buffer(made.view);
            device.free_buffer(made.instances);
        }
    }
}

/// What a view group reads besides the frame's targets and picture: the baked light, a
/// texel of nothing when the frame has none.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Read<'a> {
    #[cfg(feature = "baked")]
    pub(crate) baked: Option<&'a crate::Baked>,
    /// Whether the game has baked light: its view groups have the grid's bindings (a texel
    /// of nothing until its grid is there), a game with none's have not.
    #[cfg(feature = "baked")]
    pub(crate) bakes: bool,
    #[cfg(not(feature = "baked"))]
    pub(crate) none: std::marker::PhantomData<&'a ()>,
}

impl Meshes {
    /// What the frame's view groups read now.
    pub(crate) fn read(&self) -> Read<'_> {
        Read {
            #[cfg(feature = "baked")]
            baked: self.baked.as_deref(),
            #[cfg(feature = "baked")]
            bakes: self.bakes,
            #[cfg(not(feature = "baked"))]
            none: std::marker::PhantomData,
        }
    }
}
