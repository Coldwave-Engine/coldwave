//! The view's bind groups: with the shadow maps and ambient occlusion a pass reads, and
//! with the physical sky's data and the baked light the frame has.
//!
//! A view model's draws ([`crate::Batch::held`]): what a first-person game holds, drawn
//! last in each pass that draws meshes, through a view of its own ([`crate::View3::held`]:
//! its own lens, no haze or fog) over instances of its own, written whole each frame (a rig
//! is a few draws). In a pass with depth, the depth is first taken back to the farthest
//! (`shaders/reset.wgsl`: one triangle, no colour, no new pass), so the world is before none
//! of it and its parts are tested against one another alone, with the whole range of depth.
//! Its group binds the frame's shadow maps and no ambient occlusion. A frame with none
//! writes and binds nothing here.
use super::{BufferUse, Command, Device, Meshes};
use crate::batch::{pack_meshes, MESH_INSTANCE_BYTES};
#[cfg(feature = "3d")]
use crate::grid::TAIL_BYTES;
use crate::view3::VIEW_BYTES;

impl Meshes {
    /// Makes the tail of the lights past the strongest of `view` (`grid.rs`), when it has
    /// them: the first time, the view's buffer is made again long enough for it, with its
    /// groups. Whether it has them; a frame with none writes and grows nothing.
    #[cfg(feature = "3d")]
    pub(super) fn tail_of<D: Device + ?Sized>(&mut self, device: &mut D, view: &crate::View3) -> bool {
        if !crate::grid::tail_of(view, &mut self.tail) {
            return false;
        }
        if !std::mem::replace(&mut self.grown, true) {
            device.free_buffer(self.view);
            self.view = device.buffer(VIEW_BYTES + TAIL_BYTES, BufferUse::Uniform);
            device.free_group(self.group);
            self.group = device.view(self.view, None, None, None, [None; 2], self.joints.0, self.read());
            if let Some((lit, _)) = self.lit.take() {
                device.free_group(lit);
            }
            // The view model's view too, made again with room when next written.
            self.free_held(device);
        }
        true
    }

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

    /// Follows the frame's physical sky and baked light (`view`'s): when either is another
    /// than the view groups were bound with, the plain group is bound again with them, and
    /// the lit one when next asked for.
    pub(super) fn follow_sky<D: Device + ?Sized>(&mut self, device: &mut D, view: &crate::View3) {
        let atmosphere = &view.atmosphere;
        let same = match (&self.sky, atmosphere) {
            (Some(a), Some(b)) => a.same_texture(b),
            (None, None) => true,
            _ => false,
        };
        #[cfg(feature = "baked")]
        let same = same
            && match (&self.baked, &view.baked) {
                (Some(a), Some(b)) => a.same_texture(b),
                (None, None) => true,
                _ => false,
            };
        if !same {
            self.sky = atmosphere.clone();
            #[cfg(feature = "baked")]
            {
                self.baked = view.baked.clone();
            }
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
    /// through its own clip, with no haze or fog) and its instances.
    pub(super) fn write_held<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        view: &crate::View3,
        scratch: &mut Vec<u8>,
    ) {
        let Some(clip) = batch.view.held.filter(|_| !batch.held.is_empty()) else { return };
        // With room for the tail of the lights past the strongest once the frame's has it.
        #[cfg(feature = "3d")]
        let bytes = VIEW_BYTES + if self.grown { TAIL_BYTES } else { 0 };
        #[cfg(not(feature = "3d"))]
        let bytes = VIEW_BYTES;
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
        if !view.more.is_empty() {
            device.write_at(made.view, VIEW_BYTES, &self.tail);
        }
        pack_meshes(batch.held, scratch);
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
        let sky = self.sky.clone();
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
                        sky: sky.as_deref(),
                        #[cfg(feature = "baked")]
                        baked: baked.as_deref(),
                        #[cfg(feature = "baked")]
                        bakes,
                    },
                );
                made.group = Some((group, wanted));
                Some((made.instances, group))
            }
        }
    }

    /// Adds to `commands` the frame's view model's draws, last in a pass of meshes, when it has one, with `with`'s
    /// pipelines over its own instances and view; returns how many. In a pass with depth
    /// (`reset`: its lit pipeline's kind and samples) the depth reset is drawn first, made
    /// the first time it is asked for: a game with no view model makes none.
    pub(super) fn hold<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        (cast, reset): (bool, Option<(&crate::graph::PipelineKind, u32)>),
        (commands, with, meshes): (&mut Vec<Command>, &super::draws::Drawn<'_>, &[D::Mesh]),
    ) -> u64 {
        let Some((instances, group)) = self.held_bound(device, batch, cast) else { return 0 };
        let mut calls = 0;
        if let Some((kind, samples)) = reset {
            let known = self.held.resets.iter().find(|(lit, _)| *lit == with.pipeline).map(|(_, made)| *made);
            let mode = crate::raster::Mode { samples, reset: true, ..crate::raster::Mode::default() };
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

    /// Lets go of the view's group, to be bound again when next asked: after the joints
    /// picture or the sky's data it binds was made anew.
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

/// What a view group reads besides the frame's targets: the physical sky's data and the
/// baked light, each a texel of nothing when the frame has none.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Read<'a> {
    pub(crate) sky: Option<&'a crate::SkyData>,
    #[cfg(feature = "baked")]
    pub(crate) baked: Option<&'a crate::Baked>,
    /// Whether the game has baked light: its view groups have the grid's bindings (a texel
    /// of nothing until its grid is there), a game with none's have not.
    #[cfg(feature = "baked")]
    pub(crate) bakes: bool,
}

impl Meshes {
    /// What the frame's view groups read now.
    pub(crate) fn read(&self) -> Read<'_> {
        Read {
            sky: self.sky.as_deref(),
            #[cfg(feature = "baked")]
            baked: self.baked.as_deref(),
            #[cfg(feature = "baked")]
            bakes: self.bakes,
        }
    }
}
