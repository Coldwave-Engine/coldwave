//! Readback used by the CPU shadow witness, never by the drawing pass.
#[cfg(feature = "wgpu")]
impl crate::Gfx {
    /// The sun's shadow map as the last frame drew it, each texel's depth row by row
    /// ([`crate::SHADOW_SIDE`] a row); [`super::block_of`] reads it as [`super::sunlit`] does. None when no frame
    /// has cast shadows. A depth map is copied out whole (a device copies no part of one):
    /// 16 MB.
    pub fn shadow_map(&self) -> Result<Option<Vec<f32>>, crate::GfxError> {
        let Some(map) = self.runner.shadow_map() else { return Ok(None) };
        let Some((texture, _)) = self.wgpu.targets.get(map as usize).and_then(Option::as_ref) else {
            return Ok(None);
        };
        let bytes = self.wgpu.read_depth(texture)?;
        Ok(Some(bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()))
    }
}

#[cfg(feature = "wgpu")]
impl crate::gfx::Wgpu {
    /// Copies a depth texture's depths out, four bytes a texel, rows tightly packed, top
    /// first. Waits for the device to finish drawing.
    fn read_depth(&self, texture: &wgpu::Texture) -> Result<Vec<u8>, crate::GfxError> {
        use crate::GfxError;
        let (width, height, bytes) = (texture.width(), texture.height(), 4);
        let row_bytes = width * bytes;
        let padded = crate::batch::padded_row_bytes(row_bytes, wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frost depth"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::DepthOnly,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| GfxError::Readback { reason: error.to_string() })?;
        receiver
            .recv()
            .map_err(|error| GfxError::Readback { reason: error.to_string() })?
            .map_err(|error| GfxError::Readback { reason: error.to_string() })?;
        let mapped =
            buffer.get_mapped_range(..).map_err(|error| GfxError::Readback { reason: error.to_string() })?;
        Ok(crate::batch::unpad_rows(&mapped, padded as usize, row_bytes as usize, height as usize))
    }
}
