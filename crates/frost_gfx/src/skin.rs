//! Skinning on the device (`shaders/skin.wgsl`): what a posed thing is bent by, kept as two
//! pictures of 32-bit floats read whole by the vertex stage, which every backend has (WebGL2
//! has no storage buffers). A skinned mesh's corners' joints and weights are its own
//! picture, made with it, two texels a corner (and two beside them in one twice as wide, for a
//! mesh whose corners have up to eight); the frame's joints are one picture the
//! frame graph keeps ([`crate::run`]), three texels a joint, written each frame from
//! [`crate::Batch::joints`] and made taller (by powers of two) when they outgrow it.
//! Both are rows of [`ROW`] texels. The frame's picture holds the physical sky's atlas in
//! its first rows ([`sky_rows`]), which the fragment stage reads, the joints under it, and
//! in its last rows what grows round the eye (`cover.rs`): one picture of the engine's own floats, so a lit pipeline binds one where it bound two
//! (`slots.rs`).

use crate::batch::MeshData;

/// Texels in a row of either picture: `SKIN_ROW` in `skin.wgsl`. Under WebGL2's least
/// largest picture, 2048.
pub(crate) const ROW: u32 = 1024;

/// The most rows either picture has: WebGL2's least largest picture.
pub(crate) const MOST_ROWS: u32 = 2048;

/// Bytes one texel takes: four 32-bit floats.
pub(crate) const TEXEL: usize = 16;

/// The rows the physical sky's atlas takes atop the frame's picture at most: its own and its
/// largest picture's. The joints have the rows under them whether a frame has a sky or not,
/// so a sky never takes joints from a frame.
const SKY_ROWS: u32 = crate::SKY_SIZE[1] + crate::SKY_PICTURE_MOST;
const _: () = assert!(crate::SKY_SIZE[0] <= ROW && crate::SKY_PICTURE_MOST <= ROW, "a sky's row fits a row");

/// The rows the joints have, under the largest sky.
const JOINT_ROWS: u32 = MOST_ROWS - SKY_ROWS;

/// The most joints a frame poses ([`crate::Batch::joints`], three texels each): 283,989.
/// A frame that poses more is refused (a panic), never cut short.
pub const MOST_JOINTS: usize = (JOINT_ROWS * ROW / 3) as usize;

/// The bits of an instance's word its first joint takes ([`MOST_JOINTS`] and one more):
/// `SKIN_BITS` in `skin.wgsl`. The rest say where it was (`run/moves.rs`).
pub(crate) const SKIN_BITS: u32 = 19;
const _: () = assert!(MOST_JOINTS < (1 << SKIN_BITS));

/// A skinned mesh's corners as its picture has them, in whole rows, and how wide and tall it
/// is: each corner's four joints (as floats, which hold them whole), then its four weights;
/// after them what its shapes do (`shapes.rs`). Where a corner has more joints the picture is
/// twice as wide and its right half has them, at the same place: its width says so.
/// None for a mesh no joint moves, or one with too many corners to be bent (more than the
/// picture's rows hold).
pub(crate) fn corner_texels(data: &MeshData) -> Option<(Vec<u8>, [u32; 2])> {
    let corners = data.positions.len();
    if data.joints.is_empty() || (corners as u32 * 2).div_ceil(ROW) > MOST_ROWS {
        return None;
    }
    let texels = |fours: &mut dyn Iterator<Item = ([u32; 4], [f32; 4])>| -> Vec<u8> {
        let floats =
            fours.flat_map(|(joints, weights)| joints.map(|joint| joint as f32).into_iter().chain(weights));
        floats.flat_map(f32::to_le_bytes).collect()
    };
    let mut out = texels(&mut data.joints.iter().copied().zip(data.weights.iter().copied()));
    let rows = crate::shapes::add(&mut out, corners, &data.shapes);
    if data.more.is_empty() {
        return Some((out, [ROW, rows]));
    }
    let mut right = texels(&mut data.more.iter().copied());
    right.resize(out.len(), 0);
    let row = ROW as usize * TEXEL;
    let halves = out.chunks_exact(row).zip(right.chunks_exact(row));
    Some((halves.flat_map(|(left, right)| [left, right].concat()).collect(), [2 * ROW, rows]))
}

/// The rows the frame's picture needs for `joints` texels under the sky's: a power of two
/// of them, at least one, within the rows the joints have.
pub(crate) fn joint_rows(joints: usize) -> u32 {
    (joints as u32).div_ceil(ROW).max(1).next_power_of_two().min(JOINT_ROWS)
}

/// The rows the physical sky's atlas takes atop the frame's picture (`view.atlas.y`): its
/// height, none without one. It is never wider than a row ([`crate::SKY_PICTURE_MOST`]).
pub(crate) fn sky_rows(sky: Option<&crate::SkyData>) -> u32 {
    sky.map_or(0, |sky| sky.size()[1])
}

/// The runs of rows, each `wide` bytes, in which `new` differs from `old`: (first, count).
fn changed(old: &[u8], new: &[u8], wide: usize) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (at, (old, new)) in old.chunks(wide).zip(new.chunks(wide)).enumerate() {
        match runs.last_mut() {
            _ if old == new => {}
            Some((first, count)) if *first + *count == at => *count += 1,
            _ => runs.push((at, 1)),
        }
    }
    runs
}

/// The sky's atlas rows `first..first + count`, each widened to a whole row of the picture.
fn sky_bytes(sky: &crate::SkyData, (first, count): (usize, usize), out: &mut Vec<u8>) {
    let wide = sky.size()[0] as usize * TEXEL;
    out.clear();
    for row in sky.bytes()[first * wide..(first + count) * wide].chunks(wide) {
        out.extend_from_slice(row);
        out.resize(out.len() + ROW as usize * TEXEL - wide, 0);
    }
}

/// The frame's joints, and what lies under them, as the picture's whole rows hold them.
pub(crate) fn joint_bytes(joints: [&[[f32; 4]]; 3], out: &mut Vec<u8>) {
    out.clear();
    for texel in joints.into_iter().flatten() {
        for value in texel {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    let whole = out.len().div_ceil(ROW as usize * TEXEL).max(1) * ROW as usize * TEXEL;
    out.resize(whole, 0);
}

/// Whether the screen door of `door` keeps the pixel `at` (from the target's top left), as
/// `shaders/screen.wgsl` keeps it: a 4 by 4 ordered pattern, (n + 0.5) / 16 a pixel.
pub fn door_keeps(at: (u32, u32), door: f32) -> bool {
    const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let threshold = (f32::from(BAYER[(at.1 % 4) as usize][(at.0 % 4) as usize]) + 0.5) / 16.0;
    match door > 0.0 {
        true => threshold < door,
        false => threshold >= -door || door == 0.0,
    }
}

impl crate::run::Meshes {
    /// Writes the frame's `joints` into its picture under the sky's rows, and what moved
    /// since the frame `taa` kept under them (`run/moves.rs`), the picture made taller first
    /// when they outgrow it. More than [`MOST_JOINTS`] are refused.
    pub(crate) fn joints_for<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        joints: &[[f32; 4]],
        cover: &crate::Cover<'_>,
        scratch: &mut Vec<u8>,
    ) {
        let posed = joints.len().div_ceil(3);
        // The cover's rows are the last of those the joints may have (`cover.rs`).
        let grown = crate::cover::rows(cover);
        let most = MOST_JOINTS - (grown * ROW).div_ceil(3) as usize;
        assert!(posed <= most, "a frame poses {posed} joints, and {most} at most");
        let sky = sky_rows(self.sky.as_deref());
        let under = self.under();
        let texels = joints.len() + under[0].len() + under[1].len();
        let rows = sky + joint_rows(texels).min(JOINT_ROWS - grown) + grown;
        if rows > self.joints.1 {
            self.floats_of(device, rows, scratch);
        }
        if texels > 0 {
            let [before, records] = self.under();
            joint_bytes([joints, before, records], scratch);
            device.write_joints(self.joints.0, sky, scratch);
        }
        crate::cover::write(device, self.joints, cover, &mut self.covered, scratch);
    }

    /// Writes the sky the frame has into the first rows of its picture, only the rows that
    /// changed since the last written there; the picture made again first when the sky
    /// takes other rows than it had (each rebuilt slice of a live sky writes a few rows).
    pub(crate) fn sky_for<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        sky: Option<&std::sync::Arc<crate::SkyData>>,
        scratch: &mut Vec<u8>,
    ) {
        let (was, now) = (sky_rows(self.sky.as_deref()), sky_rows(sky.map(|sky| &**sky)));
        let same = match (&self.sky, sky) {
            (Some(a), Some(b)) => a.same_texture(b),
            (None, None) => true,
            _ => false,
        };
        let old = std::mem::replace(&mut self.sky, sky.cloned());
        if now != was {
            // The joints move with the sky's rows: written again by the frame's `joints_for`.
            let rows = now + self.joints.1.saturating_sub(was).max(1);
            self.floats_of(device, rows, scratch);
        } else if !same {
            let (Some(old), Some(sky)) = (old, sky) else { return };
            let wide = sky.size()[0] as usize * TEXEL;
            for rows in changed(old.bytes(), sky.bytes(), wide) {
                sky_bytes(sky, rows, scratch);
                device.write_joints(self.joints.0, rows.0 as u32, scratch);
            }
        }
    }

    /// Makes the frame's picture again with `rows` rows, with the sky's in its first ones,
    /// and binds the view's groups and the shadows' to it again.
    fn floats_of<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        rows: u32,
        scratch: &mut Vec<u8>,
    ) {
        device.free_target(self.joints.0);
        self.joints = (device.joints(rows), rows);
        self.covered.clear();
        if let Some(sky) = self.sky.clone() {
            sky_bytes(&sky, (0, sky.size()[1] as usize), scratch);
            device.write_joints(self.joints.0, 0, scratch);
        }
        device.free_group(self.group);
        self.group = device.view(self.view, None, None, None, [None; 2], self.joints.0, self.read());
        // Made again with the new picture when next bound.
        if let Some((lit, _)) = self.lit.take() {
            device.free_group(lit);
        }
        self.unbind_held(device);
        #[cfg(feature = "mirror")]
        self.rebind_mirror(device);
        self.rebind_casts(device);
    }
}

/// The skinned variant (`Mode::skin`, `const SKIN` in the module) of every mesh pipeline a
/// graph made, and of each material's shadow pipeline: made as a game with a rigged model
/// loads (its warm list, `run/warm.rs`), so a game that poses nothing builds none and every
/// unposed mesh keeps the module it had, the same compiled code bit for bit.
#[derive(Debug, Default)]
pub(crate) struct Skinned {
    /// Every mesh pipeline the graph made: its number, its kind and its mode.
    made: Vec<(u32, crate::graph::PipelineKind, crate::raster::Mode)>,
    /// Each one's skinned variant, by the plain one's number, once made.
    lit: Vec<(u32, u32)>,
    /// Each material's skinned shadow pipeline (0: none), once made.
    shadow: Vec<u32>,
    tried: bool,
    /// Each lit pipeline's variant for what fades (`Mode::dither`: through a screen door,
    /// `const DITHER`, and blended; plain and skinned), by its own number: made as a game with
    /// levels, a far cut or an opacity loads, or the first time a frame draws a thing fading.
    /// And each distance pipeline's, for all that is not whole (`Mode::whole`): made too for a
    /// game with a masked part or a see-through thing.
    doors: Vec<(u32, u32)>,
    doors_tried: bool,
    cuts_tried: bool,
    /// Each pass's twin for a scatter's far places (`impostor.rs`), and their cards' pipeline.
    pub(crate) far: crate::impostor::Twins,
    /// Each lit ground pipeline's painted twin (`painted.rs`), kept beside the pipelines it
    /// is made from, so every pass that draws meshes finds it.
    pub(crate) painted: crate::painted::Painted,
}

impl Skinned {
    /// Keeps a pipeline the graph made, when it draws meshes, to make its skinned variant.
    pub(crate) fn note(&mut self, kind: &crate::graph::PipelineKind, id: u32, mode: crate::raster::Mode) {
        use crate::graph::PipelineKind;
        if matches!(kind, PipelineKind::Meshes(..) | PipelineKind::Distance(..)) {
            self.made.push((id, kind.clone(), mode));
        }
    }

    /// Makes every skinned variant, once, when `posed` is wanted, every variant through a
    /// door when `doors` is, those of the distance pipelines alone when `cuts` is, and the twins
    /// that draw a scatter's far places when `far` is (`run/warm.rs`); one the device refuses is
    /// left out (its meshes are drawn by the plain one, unbent).
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        (posed, doors, cuts, far): (bool, bool, bool, bool),
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if !self.tried && posed {
            self.warm(device, materials, effects);
        }
        if (doors && !self.doors_tried) || (cuts && !self.cuts_tried) {
            self.warm_doors(device, doors, materials, effects);
        }
        self.far.ready(device, far, &self.made, (materials, effects));
    }

    /// Makes every variant through a screen door now that is not made: of each plain pipeline
    /// and of each skinned one made so far (the skinned ones first, when a game poses too), the
    /// lit ones when `lit`, and always a distance pass's: it may fill the meshes' own depth
    /// (`Graph::shared_depth`), where a pixel its door leaves out would hide what is behind it.
    fn warm_doors<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        lit: bool,
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        use crate::graph::PipelineKind;
        (self.doors_tried, self.cuts_tried) = (self.doors_tried || lit, true);
        let mut made = Vec::new();
        for (id, kind, mode) in &self.made {
            if self.door(*id) != *id || (!lit && !matches!(kind, PipelineKind::Distance(..))) {
                continue;
            }
            let bent = self.lit.iter().find(|(plain, _)| plain == id).map(|(_, bent)| *bent);
            let plain = std::iter::once((*id, *mode));
            for (from, mode) in
                plain.chain(bent.map(|bent| (bent, crate::raster::Mode { skin: true, ..*mode })))
            {
                let door = crate::raster::Mode { dither: true, ..mode };
                if let Ok(through) = device.pipeline(kind, materials, effects, door) {
                    made.push((from, through));
                }
            }
        }
        self.doors.extend(made);
    }

    /// Makes, of every lit pipeline the graph made, the variant that cuts a masked part by
    /// its cutoff (`Mode::mask`), with its skinned and screen-door variants where those
    /// were made already (made later, they are made of it as of any other): each plain
    /// one's number with its variant's. One the device refuses is left out.
    pub(crate) fn masks<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) -> Vec<(u32, u32)> {
        use crate::graph::PipelineKind;
        use crate::stage::{GROUND, GROUND_PLAIN};
        // A ground has no mask, and one drawn by coverage is not cut.
        let plain = self.made.iter().filter(|(_, kind, mode)| {
            matches!(kind, PipelineKind::Meshes(_, _, material, _) if ![GROUND, GROUND_PLAIN].contains(material))
                && !mode.coverage
        });
        let mut out = Vec::new();
        for (id, kind, mode) in plain.cloned().collect::<Vec<_>>() {
            let cut = crate::raster::Mode { mask: true, ..mode };
            let mut made = |mode| device.pipeline(&kind, materials, effects, mode).ok();
            let Some(masked) = made(cut) else { continue };
            let bent = self.tried.then(|| made(crate::raster::Mode { skin: true, ..cut })).flatten();
            self.lit.extend(bent.map(|bent| (masked, bent)));
            if self.doors_tried {
                for (from, mode) in [(Some(masked), cut), (bent, crate::raster::Mode { skin: true, ..cut })] {
                    let through = from.and_then(|_| made(crate::raster::Mode { dither: true, ..mode }));
                    self.doors.extend(from.zip(through));
                }
            }
            self.made.push((masked, kind, cut));
            out.push((id, masked));
        }
        out
    }

    /// The variant through a screen door of the lit pipeline `pipeline` (plain or skinned),
    /// or it where it has none.
    pub(crate) fn door(&self, pipeline: u32) -> u32 {
        self.doors.iter().find(|(known, _)| *known == pipeline).map_or(pipeline, |(_, through)| *through)
    }

    /// Makes every skinned variant now, once, whatever is drawn: a game that can pose a mesh
    /// asks it as it loads, so no pipeline is made while it plays.
    fn warm<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if std::mem::replace(&mut self.tried, true) {
            return;
        }
        for (id, kind, mode) in &self.made {
            let skin = crate::raster::Mode { skin: true, ..*mode };
            if let Ok(bent) = device.pipeline(kind, materials, effects, skin) {
                self.lit.push((*id, bent));
                // Doors already made: the skinned one's too, so a posed thing fades as well.
                let distance = matches!(kind, crate::graph::PipelineKind::Distance(..));
                if self.doors_tried || (self.cuts_tried && distance) {
                    let door = crate::raster::Mode { dither: true, ..skin };
                    if let Ok(through) = device.pipeline(kind, materials, effects, door) {
                        self.doors.push((bent, through));
                    }
                }
            }
        }
        let bent = crate::raster::Mode {
            skin: true,
            #[cfg(feature = "3d")]
            grown: self.made.iter().any(|(_, _, mode)| mode.grown),
            ..Default::default()
        };
        let shadows =
            (0..=materials.len() as u32).map(|material| device.shadow_pipeline(materials, material, bent));
        self.shadow = shadows.collect::<Result<_, _>>().unwrap_or_default();
    }

    /// Every lit meshes pipeline made so far, plain and skinned and through a screen door,
    /// and a scatter's far places', with its kind and mode: what a physical sky makes again
    /// (`physical.rs`).
    pub(crate) fn lit(&self) -> Vec<(u32, &crate::graph::PipelineKind, crate::raster::Mode)> {
        let mut out = self.every();
        out.retain(|(_, kind, _)| matches!(kind, crate::graph::PipelineKind::Meshes(..)));
        out
    }

    /// The same, and those of a pass of how far ahead: what fur has twins of (`painted.rs`).
    pub(crate) fn every(&self) -> Vec<(u32, &crate::graph::PipelineKind, crate::raster::Mode)> {
        let mut out = Vec::new();
        for (id, kind, mode) in &self.made {
            let far = self.far.of(*id).zip(crate::impostor::twin(kind, *mode));
            out.extend(far.map(|(twin, mode)| (twin, kind, mode)));
            let bent = self.lit.iter().find(|(plain, _)| plain == id).map(|(_, bent)| *bent);
            let plain = std::iter::once((*id, *mode));
            for (from, mode) in
                plain.chain(bent.map(|bent| (bent, crate::raster::Mode { skin: true, ..*mode })))
            {
                out.push((from, kind, mode));
                if let Some((_, through)) = self.doors.iter().find(|(known, _)| *known == from) {
                    out.push((*through, kind, crate::raster::Mode { dither: true, ..mode }));
                }
            }
        }
        out
    }

    /// How many pipelines are known here, plain, skinned, through a screen door and for far
    /// places: it grows as variants are made, so another's twins (`physical.rs`) know when
    /// to look again.
    pub(crate) fn made_count(&self) -> usize {
        self.made.len() + self.lit.len() + self.doors.len() + self.far.count()
    }

    /// The skinned variant of the pipeline `plain`, or it where there is none.
    pub(crate) fn of(&self, plain: u32) -> u32 {
        self.lit.iter().find(|(known, _)| *known == plain).map_or(plain, |(_, bent)| *bent)
    }

    /// The skinned shadow pipeline of `material` for a posed mesh (`skin`); None otherwise.
    pub(crate) fn shadow(&self, material: u32, skin: bool) -> Option<u32> {
        skin.then(|| self.shadow.get(material as usize).or(self.shadow.first()).copied()).flatten()
    }
}

#[cfg(feature = "wgpu")]
mod device {
    use super::{ROW, TEXEL};
    use crate::gfx::Wgpu;

    impl Wgpu {
        /// A picture of 32-bit float texels the shaders read whole, as wide and tall as said,
        /// filled with `bytes` (whole rows) when they are given.
        pub(crate) fn float_picture(&self, [width, height]: [u32; 2], bytes: Option<&[u8]>) -> wgpu::Texture {
            let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("frost skin"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            if let Some(bytes) = bytes {
                self.write_rows(&texture, 0, bytes);
            }
            texture
        }

        /// Writes `bytes`, whole rows, into a float picture from row `first`.
        pub(crate) fn write_rows(&self, texture: &wgpu::Texture, first: u32, bytes: &[u8]) {
            let (width, row) = (texture.width(), texture.width() * TEXEL as u32);
            let rows = (bytes.len() as u32 / row).min(texture.height().saturating_sub(first));
            if rows == 0 {
                return;
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: first, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes[..(rows * row) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(rows),
                },
                wgpu::Extent3d { width, height: rows, depth_or_array_layers: 1 },
            );
        }

        /// The frame graph's joints picture of `rows` rows, kept among the targets.
        pub(crate) fn joints_picture(&mut self, rows: u32) -> u32 {
            let texture = self.float_picture([ROW, rows], None);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            crate::gfx::Held::Target.add(crate::gfx::texture_bytes(&texture));
            crate::gfx::put(&mut self.targets, (texture, view))
        }

        /// Writes whole rows into the frame's picture `joints` made, from row `first`.
        pub(crate) fn write_joints_picture(&mut self, joints: u32, first: u32, bytes: &[u8]) {
            if let Some(Some((texture, _))) = self.targets.get(joints as usize) {
                self.write_rows(texture, first, bytes);
            }
        }

        /// The view of the picture `joints`, or of none (one texel, never read).
        pub(crate) fn joints_view(&mut self, joints: u32) -> wgpu::TextureView {
            match self.targets.get(joints as usize) {
                Some(Some((_, view))) => view.clone(),
                _ => self.mesh_parts().no_skin.clone(),
            }
        }

        /// Binds the view's uniform buffer and the frame's `joints` as group 0 of the
        /// shadow pass.
        pub(crate) fn shadow_view_group(&mut self, buffer: u32, joints: u32) -> u32 {
            let buffer = self.buffers[buffer as usize].as_ref().expect("a buffer this device made").clone();
            let joints = self.joints_view(joints);
            let layout = self.mesh_parts().shadow_layout.clone();
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frost shadow"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::TextureView(&joints),
                    },
                ],
            });
            crate::gfx::put(&mut self.groups, group)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rows_that_differ_are_written_and_neighbours_go_together() {
        let old = vec![0u8; 80];
        let mut new = old.clone();
        assert!(changed(&old, &new, 16).is_empty());
        (new[17], new[40], new[79]) = (1, 1, 1);
        assert_eq!(changed(&old, &new, 16), [(1, 2), (4, 1)]);
    }

    #[test]
    fn a_skinned_mesh_s_corners_are_two_texels_each_in_whole_rows() {
        let data = MeshData {
            positions: vec![[0.0; 3]; 3],
            joints: vec![[0, 1, 2, 3], [4, 0, 0, 0], [65, 64, 0, 1]],
            weights: vec![[0.25, 0.25, 0.25, 0.25], [1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]],
            ..MeshData::default()
        };
        let (bytes, size) = corner_texels(&data).expect("skinned");
        assert_eq!((size, bytes.len()), ([ROW, 1], ROW as usize * TEXEL));
        let float = |at: usize| f32::from_le_bytes(bytes[at * 4..at * 4 + 4].try_into().unwrap());
        assert_eq!((0..8).map(float).collect::<Vec<_>>(), [0.0, 1.0, 2.0, 3.0, 0.25, 0.25, 0.25, 0.25]);
        assert_eq!((16..24).map(float).collect::<Vec<_>>(), [65.0, 64.0, 0.0, 1.0, 0.5, 0.5, 0.0, 0.0]);
        assert_eq!(corner_texels(&MeshData { positions: vec![[0.0; 3]], ..MeshData::default() }), None);
        // One corner with six has them right of its four; the others' are as they were.
        let more = vec![([0; 4], [0.0; 4]), ([7, 8, 0, 0], [0.1, 0.05, 0.0, 0.0])];
        let (wide, size) = corner_texels(&MeshData { more, ..data }).expect("skinned");
        let half = ROW as usize * TEXEL;
        assert_eq!((size, &wide[..half]), ([2 * ROW, 1], &bytes[..]));
        let float = |at: usize| f32::from_le_bytes(wide[half + at * 4..][..4].try_into().unwrap());
        assert_eq!((8..16).map(float).collect::<Vec<_>>(), [7.0, 8.0, 0.0, 0.0, 0.1, 0.05, 0.0, 0.0]);
        assert!((0..8).chain(16..24).all(|at| float(at) == 0.0));
    }

    #[test]
    fn the_joints_picture_grows_by_powers_of_two_and_is_written_in_whole_rows() {
        assert_eq!([0, 1, 1024, 1025, 5000].map(joint_rows), [1, 1, 1, 2, 8]);
        // Under the largest sky's rows, within the most a picture has.
        assert_eq!(joint_rows(MOST_JOINTS * 3), MOST_ROWS - SKY_ROWS);
        let mut out = Vec::new();
        joint_bytes([&[[1.0, 2.0, 3.0, 4.0]; 3], &[], &[]], &mut out);
        assert_eq!(out.len(), ROW as usize * TEXEL);
        assert_eq!(f32::from_le_bytes(out[44..48].try_into().unwrap()), 4.0);
        assert!(out[48..].iter().all(|byte| *byte == 0));
    }

    /// A pictured sky's square is never wider than a row of the frame's floats, which hold
    /// it: a wider one is refused as it is asked for, not cut to a row as it is written.
    #[test]
    #[should_panic(expected = "texels a side at most")]
    fn a_sky_picture_wider_than_a_row_is_refused() {
        crate::SkyData::default().set_picture(ROW + 32);
    }

    #[test]
    fn the_sky_atop_the_frames_picture_is_its_rows_each_widened_to_a_whole_row() {
        let mut sky = crate::SkyData::default();
        for (at, texel) in sky.texels_mut().iter_mut().enumerate() {
            *texel = [at as f32; 4];
        }
        sky.prepare_upload();
        let [wide, tall] = sky.size();
        assert_eq!(sky_rows(Some(&sky)), tall);
        assert_eq!(sky_rows(None), 0);
        assert!(wide <= ROW, "a sky's atlas fits a row of the picture");
        let mut out = Vec::new();
        sky_bytes(&sky, (1, 2), &mut out);
        assert_eq!(out.len(), 2 * ROW as usize * TEXEL);
        let row = wide as usize * TEXEL;
        assert_eq!(out[..row], sky.bytes()[row..2 * row]);
        assert!(out[row..ROW as usize * TEXEL].iter().all(|byte| *byte == 0));
        assert_eq!(out[ROW as usize * TEXEL..][..row], sky.bytes()[2 * row..3 * row]);
    }
}
