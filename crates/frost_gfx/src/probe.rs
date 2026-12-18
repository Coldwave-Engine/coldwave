//! What the machine's graphics adapter is and offers, asked without opening a device:
//! what `frost doctor` says of the GPU. The rules for floats and 4 samples are the ones a
//! device opened on the adapter (`gfx.rs`) uses, so the answer here is what a game gets.

use crate::gfx::block_on;
use crate::GfxError;

/// The default adapter, as a game's device would be opened on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    /// Its name, as the driver gives it ("Apple M2 Pro").
    pub name: String,
    /// The graphics API under it: "Metal", "Vulkan", "Dx12" or "Gl".
    pub backend: String,
    /// "integrated", "discrete", "virtual", "cpu" (drawn in software) or "other".
    pub kind: String,
    /// The driver and its version, when the backend says.
    pub driver: String,
    /// Timestamp queries: what the profiler's GPU time per pass is measured with.
    pub timestamps: bool,
    /// Half-float targets that can be drawn into, read, filtered and blended: what an HDR
    /// frame graph (bloom, tone mapping) draws into.
    pub floats: bool,
    /// 4 samples a pixel on the colour, half-float and depth targets: `render.msaa = 4`.
    pub msaa4: bool,
}

/// Asks the default adapter with no window, as [`crate::Gfx::headless`] does, and opens no
/// device on it.
pub fn adapter() -> Result<Adapter, GfxError> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .map_err(|error| GfxError::NoAdapter { reason: error.to_string() })?;
    let info = adapter.get_info();
    let kind = match info.device_type {
        wgpu::DeviceType::IntegratedGpu => "integrated",
        wgpu::DeviceType::DiscreteGpu => "discrete",
        wgpu::DeviceType::VirtualGpu => "virtual",
        wgpu::DeviceType::Cpu => "cpu",
        wgpu::DeviceType::Other => "other",
    };
    let driver = [info.driver.trim(), info.driver_info.trim()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Ok(Adapter {
        name: info.name.clone(),
        backend: format!("{:?}", info.backend),
        kind: kind.to_owned(),
        driver,
        timestamps: adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY),
        floats: floats(&adapter),
        msaa4: msaa4(&adapter).iter().all(|four| *four),
    })
}

/// Whether the adapter draws into, reads, filters and blends half-float targets.
pub(crate) fn floats(adapter: &wgpu::Adapter) -> bool {
    let float = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
    float
        .allowed_usages
        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
        && float.flags.contains(
            wgpu::TextureFormatFeatureFlags::FILTERABLE | wgpu::TextureFormatFeatureFlags::BLENDABLE,
        )
}

/// Whether the adapter draws 4 samples a pixel into the colour target, a half-float one
/// and the depth target, in that order.
pub(crate) fn msaa4(adapter: &wgpu::Adapter) -> [bool; 3] {
    [crate::gfx::FORMAT, wgpu::TextureFormat::Rgba16Float, wgpu::TextureFormat::Depth32Float].map(|format| {
        adapter
            .get_texture_format_features(format)
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4)
    })
}
