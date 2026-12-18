//! Float sky upload for wgpu (native and WebGL2). No filtering extension is required:
//! all reads are explicit texel loads. One texture is kept while the atlas keeps its size,
//! and only the rows that changed are written to it: a live sky changes a few rows a
//! frame, and the writes are ordered before the frame that reads them is submitted.
use crate::gfx::Wgpu;
use std::sync::Arc;

/// The sky's texture on the device, and the bytes it holds.
#[derive(Debug)]
pub(crate) struct Sky {
    texture: wgpu::Texture,
    bytes: Arc<Vec<u8>>,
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

impl Wgpu {
    fn sky_room(&self, [width, height]: [u32; 2]) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frost sky data"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn sky_rows(&self, texture: &wgpu::Texture, bytes: &[u8], (first, count): (usize, usize)) {
        let wide = texture.width() as usize * 16;
        let mut to = texture.as_image_copy();
        to.origin.y = first as u32;
        self.queue.write_texture(
            to,
            &bytes[first * wide..(first + count) * wide],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide as u32), rows_per_image: None },
            wgpu::Extent3d { width: texture.width(), height: count as u32, depth_or_array_layers: 1 },
        );
    }

    pub(crate) fn sky_texture(&mut self, sky: Option<&crate::SkyData>) -> wgpu::TextureView {
        let Some(sky) = sky else {
            let texture = self.sky_room([1, 1]);
            self.sky_rows(&texture, &[0; 16], (0, 1));
            return texture.create_view(&wgpu::TextureViewDescriptor::default());
        };
        let ([width, height], bytes) = (sky.size(), sky.shared());
        let kept =
            self.sky.take().filter(|kept| [kept.texture.width(), kept.texture.height()] == [width, height]);
        let kept = match kept {
            Some(kept) => {
                if !Arc::ptr_eq(&kept.bytes, &bytes) {
                    for rows in changed(&kept.bytes, &bytes, width as usize * 16) {
                        self.sky_rows(&kept.texture, &bytes, rows);
                    }
                }
                Sky { bytes, ..kept }
            }
            None => {
                let texture = self.sky_room([width, height]);
                self.sky_rows(&texture, &bytes, (0, height as usize));
                Sky { texture, bytes }
            }
        };
        let view = kept.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.sky = Some(kept);
        view
    }
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn only_rows_that_differ_are_written_and_neighbours_go_together() {
        let old = vec![0u8; 80];
        let mut new = old.clone();
        assert!(changed(&old, &new, 16).is_empty());
        (new[17], new[40], new[79]) = (1, 1, 1);
        assert_eq!(changed(&old, &new, 16), [(1, 2), (4, 1)]);
    }
}
