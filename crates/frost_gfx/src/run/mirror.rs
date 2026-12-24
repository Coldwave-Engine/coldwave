//! A flat mirror's pass as a frame runs it (`crate::mirror`): its own view, written as the
//! frame's is, and the meshes drawn through it but the mirror's own parts and the specks,
//! with no depth prepass of their own.

use super::draws::{draw_meshes, Drawn};
use super::{BufferUse, Command, Device, Meshes};
use crate::batch::{Batch, MESH_INSTANCE_BYTES, VIEW_BYTES};
use crate::graph::{Compiled, Work};

/// A mirror's view: its buffer (a frame's view is written while passes before it are still
/// to be sent, so it has its own), its plain group and the one bound with the frame's maps,
/// its matrix this frame, and the runs of meshes it draws, kept so a frame does not allocate.
#[derive(Debug)]
pub(crate) struct Glass {
    pub(crate) view: u32,
    pub(crate) group: u32,
    pub(crate) lit: Option<(u32, [Option<u32>; 5])>,
    clip: [f32; 16],
    runs: Vec<(usize, usize)>,
}

impl Glass {
    /// A mirror's view, when `graph` has a mirror; `joints` is the frame's joints picture.
    pub(super) fn of<D: Device + ?Sized>(device: &mut D, graph: &Compiled, joints: u32) -> Option<Self> {
        graph.steps.iter().any(|step| step.work.mirrors()).then(|| Self::new(device, joints, graph))
    }

    fn new<D: Device + ?Sized>(device: &mut D, joints: u32, graph: &Compiled) -> Self {
        let view = device.buffer(VIEW_BYTES + super::views::room(&graph.raster), BufferUse::Uniform);
        // A game with baked light binds its views in the baked layout, its mirror's too.
        #[cfg(feature = "baked")]
        let read = super::Read { bakes: graph.raster.baked, ..super::Read::default() };
        #[cfg(not(feature = "baked"))]
        let read = {
            let _ = graph;
            super::Read::default()
        };
        let group = device.view(view, None, None, None, [None; 2], joints, read);
        Self { view, group, lit: None, clip: [0.0; 16], runs: Vec::new() }
    }

    pub(super) fn free<D: Device + ?Sized>(self, device: &mut D) {
        if let Some((lit, _)) = self.lit {
            device.free_group(lit);
        }
        device.free_group(self.group);
        device.free_buffer(self.view);
    }
}

impl Meshes {
    /// Writes the mirror's view for this frame from the frame's own `view`, when the graph
    /// has a mirror.
    pub(super) fn mirror_view<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        graph: &Compiled,
        view: &mut crate::View3,
    ) {
        let Some(glass) = self.mirror.as_mut() else { return };
        let y = graph.steps.iter().find_map(|step| match step.work {
            Work::Mirror { y, .. } => Some(y),
            _ => None,
        });
        let seen = crate::mirror::view(view, y.unwrap_or_default());
        // The frame's passes read the mirror only where a part lies in its plane.
        view.mirror = y;
        glass.clip = seen.clip;
        device.write(glass.view, &seen.uniform());
        // Its own cells of the lamps, in a game whose modules read them.
        #[cfg(feature = "3d")]
        if crate::grid::tail_of(&seen, self.room, &mut self.tail) {
            device.write_at(glass.view, VIEW_BYTES, &self.tail);
        }
    }

    /// Adds to `commands` those that draw the meshes into the mirror (`with` its
    /// pipelines), the frame's shadow maps bound when it `cast`s them; returns the draws.
    /// What the mirror's matrix cannot see, under the plane among it, is culled.
    pub(super) fn mirror<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        (batch, meshes, images): (&Batch<'_>, &[D::Mesh], usize),
        cast: bool,
        with: &Drawn<'_>,
        commands: &mut Vec<Command>,
    ) -> u64 {
        let Some(clip) = self.mirror.as_ref().map(|glass| glass.clip) else { return 0 };
        self.select(device, batch, 16, clip, with.cull);
        let group = self.mirror_bound(device, cast);
        let Some(glass) = self.mirror.as_mut() else { return 0 };
        commands.push(Command::Cookie(
            batch.view.cookie.filter(|&at| (at as usize) < images).map_or(0, |at| at + 1),
        ));
        let draws = self.kept.draws(batch);
        let lit = draws.len() - (batch.specks as usize).min(draws.len());
        if lit == 0 {
            return 0;
        }
        commands.push(Command::MeshInstances(self.instances, lit as u64 * MESH_INSTANCE_BYTES as u64));
        // The mirror's own parts are not in it.
        let own = |first: usize| meshes.get(draws[first].mesh as usize).is_some_and(Part::mirror);
        glass.runs.clear();
        glass.runs.extend(self.kept.runs.ranges.iter().filter(|(first, _)| !own(*first)));
        let calls =
            draw_meshes::<D>(commands, (&draws[..lit], self.kept.opaque()), &glass.runs, with, group, meshes);
        // A second depth prepass would cost more than it saves at the mirror's size.
        for command in commands.iter_mut() {
            if let Command::Mesh { opaque, .. } = command {
                *opaque = false;
            }
        }
        calls
    }
}

impl Meshes {
    /// The mirror's view group for its pass: the plain one, or with the frame's shadow maps
    /// when it casts them, made again when they are others (as `Meshes::bound` for the
    /// frame's view). The plain group when there is no mirror.
    fn mirror_bound<D: Device + ?Sized>(&mut self, device: &mut D, cast: bool) -> u32 {
        let map = |at: usize| self.shadows[at].as_ref().map(|shadows| shadows.map).filter(|_| cast);
        let atlas = self.atlas.as_ref().map(|atlas| atlas.map).filter(|_| cast);
        let wanted = [map(0), map(1), atlas, None, None];
        let Some(mut glass) = self.mirror.take() else { return self.group };
        let group = match glass.lit {
            _ if wanted == [None; 5] => glass.group,
            Some((group, bound)) if bound == wanted => group,
            _ => {
                if let Some((old, _)) = glass.lit.take() {
                    device.free_group(old);
                }
                let [shadow, spot, atlas, ..] = wanted;
                let group =
                    device.view(glass.view, shadow, spot, atlas, [None; 2], self.joints.0, self.read());
                glass.lit = Some((group, wanted));
                group
            }
        };
        self.mirror = Some(glass);
        group
    }

    /// Binds the mirror's plain view group again, with the joints picture and the sky's
    /// data the frame's binds now, and lets go of its lit one, to be bound again when next
    /// asked: after the frame's were.
    pub(crate) fn rebind_mirror<D: Device + ?Sized>(&mut self, device: &mut D) {
        let Some(mut glass) = self.mirror.take() else { return };
        device.free_group(glass.group);
        glass.group = device.view(glass.view, None, None, None, [None; 2], self.joints.0, self.read());
        if let Some((lit, _)) = glass.lit.take() {
            device.free_group(lit);
        }
        self.mirror = Some(glass);
    }
}

/// A mesh on a device, which says whether it is a flat mirror's part: painted with one of
/// the mirror's materials (`Runner::mirrored`), so not drawn into the mirror.
pub(crate) trait Part {
    /// Whether it is a flat mirror's part.
    fn mirror(&self) -> bool;
}

/// Whether the target a lit pass reads by `name` is a flat mirror's: then it is not bound
/// in the view's group but as group 3 of each pipeline that reads it (`stage::Owned`), with
/// what `taa` kept when the pass traces reflections in it ([`reflections`]).
pub(super) fn is_mirror(name: &str) -> bool {
    name == crate::mirror::MIRROR
}

/// Names first in `commands` what a lit pass reflects, when it reads either: a flat
/// mirror's target, and `kept`, the picture `taa` kept, which a graph with `ssr` traces in.
pub(super) fn reflections(mirror: Option<u32>, kept: Option<u32>, commands: &mut Vec<Command>) {
    if mirror.is_some() || kept.is_some() {
        commands.push(Command::Reflections { mirror, kept });
    }
}
