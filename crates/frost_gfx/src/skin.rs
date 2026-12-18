//! Skinning on the device (`shaders/skin.wgsl`): what a posed thing is bent by, kept as two
//! pictures of 32-bit floats read whole by the vertex stage, which every backend has (WebGL2
//! has no storage buffers). A skinned mesh's corners' joints and weights are its own
//! picture, made with it, two texels a corner; the frame's joints are one picture the
//! frame graph keeps ([`crate::run`]), three texels a joint, written each frame from
//! [`crate::Batch::joints`] and made taller (by powers of two) when they outgrow it.
//! Both are rows of [`ROW`] texels.

use crate::batch::MeshData;

/// Texels in a row of either picture: `SKIN_ROW` in `skin.wgsl`. Under WebGL2's least
/// largest picture, 2048.
pub(crate) const ROW: u32 = 1024;

/// The most rows either picture has: WebGL2's least largest picture.
pub(crate) const MOST_ROWS: u32 = 2048;

/// Bytes one texel takes: four 32-bit floats.
pub(crate) const TEXEL: usize = 16;

/// A skinned mesh's corners as its picture has them, in whole rows, and how many rows:
/// each corner's four joints (as floats, which hold them whole), then its four weights.
/// None for a mesh no joint moves, or one with too many corners to be bent (more than the
/// picture's rows hold).
pub(crate) fn corner_texels(data: &MeshData) -> Option<(Vec<u8>, u32)> {
    if data.joints.is_empty() {
        return None;
    }
    let texels = data.positions.len() as u32 * 2;
    let rows = texels.div_ceil(ROW).max(1);
    if rows > MOST_ROWS {
        return None;
    }
    let mut out = Vec::with_capacity((rows * ROW) as usize * TEXEL);
    for at in 0..data.positions.len() {
        let joints = data.joints.get(at).copied().unwrap_or([0; 4]);
        let weights = data.weights.get(at).copied().unwrap_or([0.0; 4]);
        for value in joints.map(|joint| joint as f32).into_iter().chain(weights) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.resize((rows * ROW) as usize * TEXEL, 0);
    Some((out, rows))
}

/// The rows the frame's joints picture needs for `joints` texels: a power of two, at least one.
pub(crate) fn joint_rows(joints: usize) -> u32 {
    (joints as u32).div_ceil(ROW).max(1).next_power_of_two().min(MOST_ROWS)
}

/// The frame's joints as the picture's whole rows hold them, at most `rows`.
pub(crate) fn joint_bytes(joints: &[[f32; 4]], rows: u32, out: &mut Vec<u8>) {
    out.clear();
    let most = (rows * ROW) as usize;
    for texel in &joints[..joints.len().min(most)] {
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
    /// Writes the frame's `joints` into the joints picture, made taller first when they
    /// outgrow it (and the view's groups bound to it again).
    pub(crate) fn joints_for<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        joints: &[[f32; 4]],
        scratch: &mut Vec<u8>,
    ) {
        let rows = crate::skin::joint_rows(joints.len());
        if rows > self.joints.1 {
            device.free_target(self.joints.0);
            self.joints = (device.joints(rows), rows);
            device.free_group(self.group);
            self.group = device.view(self.view, None, None, None, [None; 2], self.joints.0, self.read());
            // Made again with the new picture when next bound.
            if let Some((lit, _)) = self.lit.take() {
                device.free_group(lit);
            }
            self.unbind_held(device);
            #[cfg(feature = "mirror")]
            self.rebind_mirror(device);
            for shadows in self.shadows.iter_mut().flatten() {
                device.free_group(shadows.cast);
                shadows.cast = device.shadow_group(shadows.buffer.unwrap_or(self.view), self.joints.0);
            }
        }
        if !joints.is_empty() {
            crate::skin::joint_bytes(joints, self.joints.1, scratch);
            device.write_joints(self.joints.0, scratch);
        }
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
    /// Each lit pipeline's variant through a screen door (`Mode::dither`, `const DITHER`;
    /// plain and skinned), by its own number: made as a game with levels or a far cut
    /// loads, or the first time a frame draws a thing fading.
    doors: Vec<(u32, u32)>,
    doors_tried: bool,
}

impl Skinned {
    /// Keeps a pipeline the graph made, when it draws meshes, to make its skinned variant.
    pub(crate) fn note(&mut self, kind: &crate::graph::PipelineKind, id: u32, mode: crate::raster::Mode) {
        use crate::graph::PipelineKind;
        if matches!(kind, PipelineKind::Meshes(..) | PipelineKind::Distance(..)) {
            self.made.push((id, kind.clone(), mode));
        }
    }

    /// Makes every skinned variant, once, when `posed` is wanted, and every variant through
    /// a door when `doors` is (`run/warm.rs`); one the device refuses is left out (its
    /// meshes are drawn by the plain one, unbent).
    pub(crate) fn ready<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        (posed, doors): (bool, bool),
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if !self.tried && posed {
            self.warm(device, materials, effects);
        }
        if !self.doors_tried && doors {
            self.warm_doors(device, materials, effects);
        }
    }

    /// Makes every lit pipeline's variant through a screen door now, once: of each plain one
    /// and of each skinned one made so far (the skinned ones first, when a game poses too).
    fn warm_doors<D: crate::run::Device + ?Sized>(
        &mut self,
        device: &mut D,
        materials: &[crate::graph::MaterialSpec],
        effects: &[crate::graph::EffectSpec],
    ) {
        if std::mem::replace(&mut self.doors_tried, true) {
            return;
        }
        use crate::graph::PipelineKind;
        let lit = self.made.iter().filter(|(_, kind, _)| matches!(kind, PipelineKind::Meshes(..)));
        let mut made = Vec::new();
        for (id, kind, mode) in lit {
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
        self.doors = made;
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
    /// or it where it has none (a distance pass's pipeline: drawn whole).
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
                if self.doors_tried && matches!(kind, crate::graph::PipelineKind::Meshes(..)) {
                    let door = crate::raster::Mode { dither: true, ..skin };
                    if let Ok(through) = device.pipeline(kind, materials, effects, door) {
                        self.doors.push((bent, through));
                    }
                }
            }
        }
        let shadows =
            (0..=materials.len() as u32).map(|material| device.shadow_pipeline(materials, material, true));
        self.shadow = shadows.collect::<Result<_, _>>().unwrap_or_default();
    }

    /// Every lit meshes pipeline made so far, plain and skinned and through a screen door,
    /// with its kind and mode: what a physical sky makes again (`physical.rs`).
    pub(crate) fn lit(&self) -> Vec<(u32, &crate::graph::PipelineKind, crate::raster::Mode)> {
        use crate::graph::PipelineKind;
        let mut out = Vec::new();
        for (id, kind, mode) in
            self.made.iter().filter(|(_, kind, _)| matches!(kind, PipelineKind::Meshes(..)))
        {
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

    /// How many pipelines are known here, plain, skinned and through a screen door: it grows
    /// as variants are made, so another's twins (`physical.rs`) know when to look again.
    pub(crate) fn made_count(&self) -> usize {
        self.made.len() + self.lit.len() + self.doors.len()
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
        /// A picture of `rows` rows of 32-bit float texels the vertex stage reads, filled
        /// with `bytes` (whole rows) when they are given.
        pub(crate) fn float_picture(&self, rows: u32, bytes: Option<&[u8]>) -> wgpu::Texture {
            let size = wgpu::Extent3d { width: ROW, height: rows, depth_or_array_layers: 1 };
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
                self.write_rows(&texture, bytes);
            }
            texture
        }

        /// Writes `bytes`, whole rows, from the top of a float picture.
        pub(crate) fn write_rows(&self, texture: &wgpu::Texture, bytes: &[u8]) {
            let row = ROW * TEXEL as u32;
            let rows = (bytes.len() as u32 / row).min(texture.height());
            if rows == 0 {
                return;
            }
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes[..(rows * row) as usize],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(rows),
                },
                wgpu::Extent3d { width: ROW, height: rows, depth_or_array_layers: 1 },
            );
        }

        /// The frame graph's joints picture of `rows` rows, kept among the targets.
        pub(crate) fn joints_picture(&mut self, rows: u32) -> u32 {
            let texture = self.float_picture(rows, None);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            crate::gfx::Held::Target.add(crate::gfx::texture_bytes(&texture));
            crate::gfx::put(&mut self.targets, (texture, view))
        }

        /// Writes the frame's joints into the picture `joints` made.
        pub(crate) fn write_joints_picture(&mut self, joints: u32, bytes: &[u8]) {
            if let Some(Some((texture, _))) = self.targets.get(joints as usize) {
                self.write_rows(texture, bytes);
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
    fn a_skinned_mesh_s_corners_are_two_texels_each_in_whole_rows() {
        let data = MeshData {
            positions: vec![[0.0; 3]; 3],
            joints: vec![[0, 1, 2, 3], [4, 0, 0, 0], [65, 64, 0, 1]],
            weights: vec![[0.25, 0.25, 0.25, 0.25], [1.0, 0.0, 0.0, 0.0], [0.5, 0.5, 0.0, 0.0]],
            ..MeshData::default()
        };
        let (bytes, rows) = corner_texels(&data).expect("skinned");
        assert_eq!((rows, bytes.len()), (1, ROW as usize * TEXEL));
        let float = |at: usize| f32::from_le_bytes(bytes[at * 4..at * 4 + 4].try_into().unwrap());
        assert_eq!((0..8).map(float).collect::<Vec<_>>(), [0.0, 1.0, 2.0, 3.0, 0.25, 0.25, 0.25, 0.25]);
        assert_eq!((16..24).map(float).collect::<Vec<_>>(), [65.0, 64.0, 0.0, 1.0, 0.5, 0.5, 0.0, 0.0]);
        assert_eq!(corner_texels(&MeshData { positions: vec![[0.0; 3]], ..MeshData::default() }), None);
    }

    #[test]
    fn the_joints_picture_grows_by_powers_of_two_and_is_written_in_whole_rows() {
        assert_eq!([0, 1, 1024, 1025, 5000].map(joint_rows), [1, 1, 1, 2, 8]);
        let mut out = Vec::new();
        joint_bytes(&[[1.0, 2.0, 3.0, 4.0]; 3], 1, &mut out);
        assert_eq!(out.len(), ROW as usize * TEXEL);
        assert_eq!(f32::from_le_bytes(out[44..48].try_into().unwrap()), 4.0);
        assert!(out[48..].iter().all(|byte| *byte == 0));
    }
}
