//! Persistent instance storage and a pass's compact draw list. CPU uploads touch only
//! changed slots. Compute selects stable runs; WebGL2 selects them on the CPU.
use super::Device;

#[path = "kept.rs"]
pub(super) mod kept;
use crate::batch::{pack_mesh, pack_meshes, MeshDraw, MESH_INSTANCE_BYTES};

/// More runs of slots than this are packed here for a device that would copy each: a
/// WebGL2 copy is four calls, and a city's view was 13,497 of them a frame.
const MOST_COPIES: usize = 64;

/// A frame of this many draws or fewer is selected on the CPU even where the device could
/// cull: the device is then never asked for a draw the view leaves out, where its own
/// culling issues every run and empties those out of view. Testing a few thousand balls
/// a view costs less than the draws it saves (Bistro's interior: 12 point-light faces).
pub(super) const FEW: usize = 4_096;

/// The most specks one run holds where the device culls (more than [`FEW`] draws), in the
/// colour pass's draws and in its culling, which scans a run in one workgroup 64 at a time:
/// ten thousand specks of one picture were one run, and its scan alone took 2.5 ms of the
/// card. A longer run of one mesh is cut into runs this long, in order, so the picture is
/// the same. Selected on the CPU, a run is as long as it is ([`Instances::speck_run`]).
const SPECK_RUN: usize = 1_024;

#[derive(Debug, Default)]
pub(super) struct Instances {
    pub(super) slots: super::slots::Slots,
    pub(super) draws: Vec<MeshDraw>,
    whole: bool,
    pub(super) runs: super::draws::Runs,
    selected: Vec<usize>,
    bounds: Vec<[f32; 4]>,
    cull_runs: Vec<(usize, usize)>,
    pub(super) survey: super::survey::Survey,
    plan: crate::cull::Plan,
    /// The selected slots as the device reads them, for one that gathers by copies.
    packed: Vec<u8>,
    /// What each shadow map's squares hold, and what moved since they were drawn.
    pub(super) squares: kept::Kept,
    /// Whether the last view was selected by the device's culling.
    culled: bool,
}

// Float equality treats -0 as +0. The GPU witness instead preserves their bytes too.
pub(super) fn same(a: &MeshDraw, b: &MeshDraw) -> bool {
    let same = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| a.to_bits() == b.to_bits());
    a.color == b.color
        && a.skin == b.skin
        && a.solid == b.solid
        && a.rows.iter().zip(&b.rows).all(|(a, b)| same(a, b))
        && same(&a.own, &b.own)
        && same(&a.look, &b.look)
        && same(&a.emission[..3], &b.emission[..3])
        && a.dither.to_bits() == b.dither.to_bits()
        && same(&a.tile.map_or(a.outline, |t| t.place), &b.tile.map_or(b.outline, |t| t.place))
        && same(&a.uv, &b.uv)
}

/// The camera's pass among a draw's ([`passes`]); every other is a shadow map's.
pub(super) const CAMERA: u32 = 1 << 16;

/// The passes the draw at `at` is in, a bit each: 0 to 15 an atlas face, 16 the camera, 17 the
/// sun, 18 the spot, 19 to 21 the sun's cascades past the nearest. Its masks' own, but in no
/// shadow map for light that is added to what is behind it and for a ground's tile that no
/// light's view holds, and not in the camera's for a tile that it does not see.
pub(super) fn passes(batch: &crate::Batch<'_>, at: usize) -> u32 {
    let draw = &batch.meshes[at];
    let mut passes = batch.visibility.get(at).copied().unwrap_or(u32::MAX);
    if let Some(&faces) = batch.atlas_casts.get(at) {
        passes &= !0xffff | u32::from(faces);
    }
    if draw.adds() || draw.tile.is_some_and(|tile| !tile.casts) {
        passes &= CAMERA;
    }
    if draw.tile.is_some_and(|tile| !tile.seen) {
        passes &= !CAMERA;
    }
    passes
}

impl Instances {
    /// Of each draw selected, whether nothing shows through it, when that is known.
    pub(super) fn opaque(&self) -> Option<&[bool]> {
        self.whole.then_some(&self.survey.opaque[..])
    }

    /// The most specks a run of one mesh holds in the view last selected ([`SPECK_RUN`]).
    pub(super) fn speck_run(&self) -> usize {
        if self.culled {
            SPECK_RUN
        } else {
            usize::MAX
        }
    }

    pub(super) fn draws<'a>(&'a self, batch: &'a crate::Batch<'_>) -> &'a [MeshDraw] {
        if self.whole {
            batch.meshes
        } else {
            &self.draws
        }
    }
}

impl super::Meshes {
    pub(super) fn upload_instances<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        graph: &crate::graph::Compiled,
        scratch: &mut Vec<u8>,
    ) {
        let _span = frost_profile::span("render.instances");
        let (cull, materials) = (graph.raster.cull, &graph.materials[..]);
        self.kept.survey.keep(batch.meshes, batch.specks as usize, cull);
        let slots = &mut self.kept.slots;
        slots.keep(batch.meshes, batch.instance_ids);
        self.kept.squares.follow(batch, &self.kept.slots, materials);
        let slots = &mut self.kept.slots;
        slots.moves.record(&slots.draws, &slots.order, &mut slots.dirty);
        let (moved, count) = (&slots.moves.words, slots.draws.len().max(batch.meshes.len()) as u64);
        let replaced = count > self.capacity;
        if replaced {
            self.capacity = count.next_power_of_two();
            device.free_buffer(self.instances);
            device.free_buffer(self.source);
            self.instances =
                device.buffer(self.capacity * MESH_INSTANCE_BYTES as u64, super::BufferUse::MeshInstances);
            self.source =
                device.buffer(self.capacity * MESH_INSTANCE_BYTES as u64, super::BufferUse::MeshInstances);
        }
        let ranges = slots
            .dirty
            .iter()
            .enumerate()
            .filter(|&(at, dirty)| *dirty && (at == 0 || !slots.dirty[at - 1]))
            .count();
        if !replaced
            && ranges > 16
            && device.patch_instances(self.source, (&slots.draws, moved), &slots.dirty)
        {
            return;
        }
        let mut bytes = 0;
        let mut writes = 0;
        let mut at = 0;
        while at < slots.draws.len() {
            if !replaced && !slots.dirty[at] {
                at += 1;
                continue;
            }
            let first = at;
            at += 1;
            while at < slots.draws.len() && (replaced || slots.dirty[at]) {
                at += 1;
            }
            pack_meshes(&slots.draws[first..at], moved.get(first..at).unwrap_or_default(), scratch);
            device.write_at(self.source, (first * MESH_INSTANCE_BYTES) as u64, scratch);
            bytes += scratch.len() as u64;
            writes += 1;
        }
        frost_profile::count("mesh_instance_bytes", bytes);
        frost_profile::count("mesh_instance_writes", writes);
    }

    /// Selects one view without changing persistent slots: the draws in pass `bit`
    /// ([`passes`]) whose bounds meet the volume `clip` sees. The following pass consumes its
    /// compact runs before another view writes them, on either selection backend.
    pub(super) fn select<D: Device + ?Sized>(
        &mut self,
        device: &mut D,
        batch: &crate::Batch<'_>,
        bit: u32,
        clip: [f32; 16],
        cull: bool,
    ) {
        let _span = frost_profile::span("render.culling");
        let planes = crate::cull::planes(&clip);
        let mut gpu = device.compute_culling() && batch.meshes.len() > FEW;
        let kept = &mut self.kept;
        loop {
            kept.draws.clear();
            kept.selected.clear();
            kept.bounds.clear();
            // The camera's list whole while the camera sees every draw: a mask that only
            // leaves draws out of shadow maps (`Mesh.cast = false`) keeps it so.
            let seen = |mask: &u32| mask & (1 << 16) != 0;
            kept.whole = gpu && bit == 16 && batch.visibility.iter().all(seen) && !kept.survey.any.hidden;
            let end = batch.meshes.len() - (batch.specks as usize).min(batch.meshes.len());
            if kept.whole {
                // Every draw, where it is: its bounds as given, and none for a speck.
                kept.bounds.extend_from_slice(&batch.bounds[..end.min(batch.bounds.len())]);
                kept.bounds.resize(batch.meshes.len(), [0.0, 0.0, 0.0, -1.0]);
            }
            let each = if kept.whole { &[][..] } else { batch.meshes };
            for (at, draw) in each.iter().enumerate() {
                if at >= end && bit != 16 {
                    continue;
                }
                let ball = if at >= end {
                    [0.0, 0.0, 0.0, -1.0]
                } else {
                    batch.bounds.get(at).copied().unwrap_or([0.0, 0.0, 0.0, -1.0])
                };
                if passes(batch, at) & (1 << bit) != 0 && (gpu || crate::cull::visible(ball, &planes)) {
                    kept.draws.push(*draw);
                    kept.selected.push(kept.slots.order[at]);
                    kept.bounds.push(ball);
                }
            }
            let draws = if kept.whole { batch.meshes } else { &kept.draws };
            let specks = if bit == 16 { batch.specks as usize } else { 0 };
            let end = draws.len() - specks.min(draws.len());
            let selected = if kept.whole { &kept.slots.order } else { &kept.selected };
            // (The faces rule is the graph's, for the survey and the camera's passes alike.)
            match kept.whole {
                true => kept.runs.take(&kept.survey.keys, end, cull),
                false => kept.runs.keep(&draws[..end], &[], cull),
            }
            // Unknown bounds always survive. With none to test there is no culling
            // work: copy the selected slots, clearing the previous view's counts.
            if gpu && kept.bounds.iter().any(|b| b[3] >= 0.0 && b.iter().all(|v| v.is_finite())) {
                kept.cull_runs.clear();
                if bit == 16 {
                    kept.cull_runs.extend_from_slice(&kept.runs.ranges);
                } else {
                    let mut first = 0;
                    while first < end {
                        let key = super::draws::shadow_key(&draws[first]);
                        let count = draws[first..end]
                            .iter()
                            .take_while(|d| super::draws::shadow_key(d) == key)
                            .count();
                        kept.cull_runs.push((first, count));
                        first += count;
                    }
                }
                // Specks are grouped by mesh alone in the colour pass.
                let mut first = end;
                while first < draws.len() {
                    let mesh = draws[first].mesh;
                    let count = draws[first..].iter().take(SPECK_RUN).take_while(|d| d.mesh == mesh).count();
                    kept.cull_runs.push((first, count));
                    first += count;
                }
                kept.plan.keep(&planes, &kept.cull_runs, selected, &kept.bounds);
                if device.cull(self.source, self.instances, &kept.plan) {
                    kept.culled = true;
                    break;
                }
                // Device binding/dispatch limits can force the same CPU fallback as GL.
                gpu = false;
                continue;
            }
            let runs = 1 + selected.windows(2).filter(|pair| pair[0].checked_add(1) != Some(pair[1])).count();
            if device.gathers_by_copies() && runs > MOST_COPIES {
                // What each slot holds, which is what a copy of it would carry.
                device.compact(self.source, self.instances, &[]);
                kept.packed.clear();
                kept.packed.reserve(selected.len() * MESH_INSTANCE_BYTES);
                let moved = &kept.slots.moves.words;
                for &slot in selected {
                    let moved = moved.get(slot).copied().unwrap_or(0);
                    kept.packed.extend_from_slice(&pack_mesh(&kept.slots.draws[slot], moved));
                }
                device.copy_packed(self.instances, &kept.packed);
                frost_profile::count("mesh_instance_packed_runs", runs as u64);
            } else {
                device.compact(self.source, self.instances, selected);
            }
            frost_profile::count("mesh_instance_copy_bytes", (selected.len() * MESH_INSTANCE_BYTES) as u64);
            if bit == 16 {
                frost_profile::count("mesh_visible", draws.len() as u64);
                frost_profile::count("mesh_culled", (batch.meshes.len() - draws.len()) as u64);
            }
            kept.culled = false;
            break;
        }
    }
}

/// Direct transfer fallback for a device without compute (including WebGL2).
pub(crate) fn copy_slots<D: Device + ?Sized>(device: &mut D, from: u32, to: u32, slots: &[usize]) {
    let mut first = 0;
    while first < slots.len() {
        let slot = slots[first];
        let mut count = 1;
        while first + count < slots.len() && slots[first + count] == slot + count {
            count += 1;
        }
        device.copy_buffer(
            from,
            to,
            (slot * MESH_INSTANCE_BYTES) as u64,
            (first * MESH_INSTANCE_BYTES) as u64,
            (count * MESH_INSTANCE_BYTES) as u64,
        );
        first += count;
    }
}

impl super::Runner {
    /// Forgets what the shadow maps hold ([`kept`]), so the next frame draws every square it
    /// asks for: a mesh was made or written over, or a frame drew with a pipeline not built.
    pub(crate) fn forget_shadows(&mut self) {
        if let Some(meshes) = &mut self.meshes {
            meshes.kept.squares.forget();
        }
    }

    /// The last frame is drawn again: what `taa` kept in its first drawing does not count.
    pub(crate) fn again(&mut self) {
        if let Some(kept) = self.made.steady.as_mut() {
            kept.again();
        }
    }

    /// The next frame begins a still: `taa` keeps nothing of the frames before (`run/steady.rs`).
    pub(crate) fn still(&mut self) {
        if let Some(kept) = self.made.steady.as_mut() {
            kept.forget();
        }
    }

    /// Whether a frame into the window was `shown`: one drawn with a pipeline not built yet
    /// is not, and what it left out of a shadow map is not there, so the maps are forgotten;
    /// nor of what `taa` kept, which its `taa_keep` may not have written (`run/steady.rs`).
    #[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
    pub(crate) fn shown(&mut self, shown: bool) -> bool {
        if !shown {
            self.forget_shadows();
            if let Some(kept) = self.made.steady.as_mut() {
                kept.forget();
            }
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;
    fn draw() -> MeshDraw {
        MeshDraw {
            mesh: 0,
            rows: [[0.0; 4]; 3],
            color: Color::rgb(0xffffff),
            material: 0,
            own: [0.0; 4],
            look: MeshDraw::MODEL_S,
            emission: [0.0; 4],
            tile: None,
            skin: 0,
            dither: 0.0,
            outline: crate::MeshDraw::NO_OUTLINE,
            uv: [0.0; 2],
            solid: false,
            impostors: false,
        }
    }

    #[test]
    fn runs_share_instance_fades_and_addition_but_keep_alpha_order() {
        let mut runs = super::super::draws::Runs::default();
        let mut draws = vec![draw(); 1000];
        for (at, draw) in draws.iter_mut().enumerate() {
            draw.look[2] = MeshDraw::ADD;
            draw.dither = if at % 2 == 0 { 0.0 } else { 0.4 };
        }
        runs.keep(&draws, &[], false);
        assert_eq!(runs.ranges, [(0, 1000)]);
        let before = draws.clone();
        draws[9].dither = -0.5;
        draws[50].rows[0][3] = 4.0;
        runs.keep(&draws, &before, false);
        assert_eq!(runs.ranges, [(0, 1000)]);
        draws[500].material = 1;
        runs.keep(&draws, &[], false);
        assert_eq!(runs.ranges, [(0, 500), (500, 1), (501, 499)]);
        for draw in &mut draws {
            draw.look[2] = MeshDraw::BLEND;
        }
        runs.keep(&draws, &[], false);
        assert_eq!(runs.ranges.len(), 1000);
    }
}
