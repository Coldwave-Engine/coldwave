//! The pictures a mesh pipeline binds, held to the sixteen slots WebGL2 has. wgpu's GLES
//! backend gives every picture of a pipeline's groups a slot of its own, numbered in order
//! whichever stage reads it (`create_pipeline_layout` in wgpu-hal's `gles/device.rs`), and its
//! tables have sixteen (`MAX_TEXTURE_SLOTS`): a seventeenth stops the page as the pipeline is
//! made or its group bound, with no word of which. So every mesh pipeline's layout is made
//! here, counted, and one over is refused on every device as it is made.
//!
//! What the lit meshes' groups bind (the browser's WebGPU, `browser_paint.h`, binds the same):
//!
//! | Group | Pictures | |
//! | --- | --- | --- |
//! | 0, the view | the sun's map, the spot's map, the atlas, ambient occlusion, the distance, the frame's floats (the physical sky's data and the joints, `skin.rs`); and the baked grid in a game with baked light | 6, 7 |
//! | 1, a part's paint | base, normal, surface, glow, occlusion, its corners' joints (`skin.rs`) | 6 |
//! | 2 | a spot's cookie | 1 |
//! | 3 | a material's two pictures, or a flat mirror's and what `taa` kept (`stage::pictured`) | 2 |
//!
//! 15 in all, 16 with baked light.

/// The pictures a pipeline may bind: WebGL2's slots as wgpu's GLES backend has them.
pub(crate) const SLOTS: usize = 16;

/// How many pictures `entries` bind, each one a slot.
fn pictures(entries: &[wgpu::BindGroupLayoutEntry]) -> usize {
    let one = |entry: &wgpu::BindGroupLayoutEntry| entry.count.map_or(1, |count| count.get() as usize);
    entries.iter().filter(|entry| matches!(entry.ty, wgpu::BindingType::Texture { .. })).map(one).sum()
}

/// A group's layout made from `entries`, which it keeps to be counted.
#[derive(Clone, Debug)]
pub(crate) struct Group {
    pub(crate) layout: wgpu::BindGroupLayout,
    pictures: usize,
}

impl Group {
    pub(crate) fn new(device: &wgpu::Device, label: &str, entries: &[wgpu::BindGroupLayoutEntry]) -> Self {
        let layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries });
        Self { layout, pictures: pictures(entries) }
    }

    /// A layout made elsewhere from `entries`.
    pub(crate) fn of(layout: wgpu::BindGroupLayout, entries: &[wgpu::BindGroupLayoutEntry]) -> Self {
        Self { layout, pictures: pictures(entries) }
    }
}

/// A pipeline's layout over `groups`, in order. Panics when they bind more than [`SLOTS`]
/// pictures: the engine's own fault, which a test of every layout finds.
pub(crate) fn layout(device: &wgpu::Device, label: &str, groups: &[&Group]) -> wgpu::PipelineLayout {
    let bound: usize = groups.iter().map(|group| group.pictures).sum();
    assert!(bound <= SLOTS, "{label} binds {bound} pictures, and WebGL2 has {SLOTS} slots (gfx/slots.rs)");
    let layouts: Vec<_> = groups.iter().map(|group| Some(&group.layout)).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every mesh pipeline's layout is made as the meshes open, the baked light's too: none
    /// binds more pictures than WebGL2 has slots. The most, a material's own pictures (or a
    /// flat mirror and `taa`'s kept picture) over a view with baked light, binds all sixteen.
    #[test]
    fn no_mesh_pipeline_binds_more_pictures_than_webgl2_has_slots() {
        let Ok(mut gfx) = crate::Gfx::headless() else {
            println!("SKIPPED: no graphics adapter");
            return;
        };
        let image = Group::of(gfx.wgpu.image_layout.clone(), &crate::gfx::image_entries());
        let parts = gfx.wgpu.mesh_parts();
        let (paint, image, own) = (&parts.paint, &image, &parts.material);
        assert_eq!(parts.view.pictures + paint.pictures + image.pictures + own.pictures, SLOTS - 1);
        #[cfg(feature = "baked")]
        assert_eq!(parts.baked.view.pictures + paint.pictures + image.pictures + own.pictures, SLOTS);
    }

    #[test]
    #[should_panic(expected = "binds 17 pictures, and WebGL2 has 16 slots")]
    fn a_layout_over_sixteen_pictures_is_refused() {
        let Ok(gfx) = crate::Gfx::headless() else { panic!("binds 17 pictures, and WebGL2 has 16 slots") };
        let picture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let device = &gfx.wgpu.device;
        let eight = Group::new(device, "eight", &(0..8).map(picture).collect::<Vec<_>>());
        let nine = Group::new(device, "nine", &(0..9).map(picture).collect::<Vec<_>>());
        layout(device, "seventeen", &[&eight, &nine]);
    }
}
