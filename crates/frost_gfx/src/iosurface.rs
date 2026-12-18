//! The one place a frame is put where another program on this machine can show it with no
//! copy through memory: an IOSurface, a picture the system shares between programs and the
//! graphics card, with a Metal texture of the device on it (`frame.show`).
//!
//! Why `unsafe` and `target_os` are here. A picture another program can see is the
//! system's, not the graphics API's: wgpu has no shared texture, so the texture is made by
//! Metal on the IOSurface and handed to wgpu as one of its own (`create_texture_from_hal`),
//! which can only be done through `unsafe`; and an IOSurface exists on macOS alone, so the
//! code is for that system. The maintainers allowed this one file both on 7 Dec 2026.
//! Every other file of the engine stays without either: [`picture`] and [`pixels`] are the
//! whole of it, and elsewhere than macOS they refuse ([`GfxError::Shared`]).
//!
//! The surfaces are made global (`kIOSurfaceIsGlobal`, which Apple deprecates but honours):
//! another program of the same user finds one by its id with `IOSurfaceLookup`. The way that
//! is not deprecated hands a mach port over a channel the client opens, which the protocol
//! does not have yet; that is left to do.
//!
//! What it calls is the system's through the bindings wgpu's Metal backend is built on,
//! at their versions (`objc2-metal`, `objc2-io-surface`, `objc2-core-foundation`), so no
//! foreign function is declared here.
#![allow(unsafe_code)]

use crate::error::GfxError;

/// One picture shared with another program: what that program finds it by, the device's
/// texture on it, and the system's handle, which keeps it while the texture lives.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) struct Picture {
    pub(crate) id: u32,
    pub(crate) texture: wgpu::Texture,
    #[cfg(target_os = "macos")]
    _surface: objc2_core_foundation::CFRetained<objc2_io_surface::IOSurfaceRef>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picture").field("id", &self.id).finish_non_exhaustive()
    }
}

/// Makes one picture `width` by `height` of 8-bit RGBA that `device` can copy into and
/// another program can show. Refused where there are none: elsewhere than macOS, or on a
/// device that is not Metal's.
#[cfg(target_os = "macos")]
pub(crate) fn picture(device: &wgpu::Device, width: u32, height: u32) -> Result<Picture, GfxError> {
    use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFString, CFType};
    // `kIOSurfaceIsGlobal` is deprecated: see the top of this file.
    #[allow(deprecated)]
    use objc2_io_surface::{
        kIOSurfaceBytesPerElement, kIOSurfaceHeight, kIOSurfaceIsGlobal, kIOSurfacePixelFormat,
        kIOSurfaceWidth, IOSurfaceRef,
    };
    use objc2_metal::{MTLDevice, MTLPixelFormat, MTLTextureDescriptor, MTLTextureType, MTLTextureUsage};
    use wgpu::hal::api::Metal;

    let failed = |reason: &str| GfxError::Shared { reason: reason.into() };
    let number = |value: u32| CFNumber::new_i32(value as i32);
    let (wide, high, four, rgba) =
        (number(width), number(height), number(4), number(u32::from_be_bytes(*b"RGBA")));
    // SAFETY: the keys are the framework's constant strings, which live as long as the program.
    #[allow(deprecated)]
    let keys: [&CFString; 5] = unsafe {
        [
            kIOSurfaceWidth,
            kIOSurfaceHeight,
            kIOSurfaceBytesPerElement,
            kIOSurfacePixelFormat,
            kIOSurfaceIsGlobal,
        ]
    };
    let values: [&CFType; 5] = [&wide, &high, &four, &rgba, CFBoolean::new(true)];
    let properties = CFDictionary::<CFString, CFType>::from_slices(&keys, &values);
    // SAFETY: every key is one IOSurfaceCreate reads, each with a value of the type it reads.
    let surface = unsafe { IOSurfaceRef::new(properties.as_opaque()) }
        .ok_or_else(|| failed("the system made no shared picture"))?;

    // SAFETY: the device stays alive for the call, and the Metal device is only read.
    let hal_device =
        unsafe { device.as_hal::<Metal>() }.ok_or_else(|| failed("the graphics device is not Metal"))?;
    // SAFETY: a plain descriptor of a 2D texture of one level, of a size the device takes.
    let descriptor = unsafe {
        MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
            MTLPixelFormat::RGBA8Unorm,
            width as usize,
            height as usize,
            false,
        )
    };
    descriptor.setUsage(MTLTextureUsage::ShaderRead | MTLTextureUsage::RenderTarget);
    let raw = hal_device
        .raw_device()
        .newTextureWithDescriptor_iosurface_plane(&descriptor, &surface, 0)
        .ok_or_else(|| failed("the graphics device made no texture on the shared picture"))?;
    drop(hal_device);
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    // SAFETY: `raw` is a 2D RGBA8Unorm texture of one layer and one level, the size given,
    // made on this device just above; the IOSurface under it is kept in the picture with it.
    let texture = unsafe {
        let hal = wgpu::hal::metal::Device::texture_from_raw(
            raw,
            wgpu::TextureFormat::Rgba8Unorm,
            MTLTextureType::Type2D,
            1,
            1,
            wgpu::hal::CopyExtent { width, height, depth: 1 },
            None,
        );
        device.create_texture_from_hal::<Metal>(
            hal,
            &wgpu::TextureDescriptor {
                label: Some("shared picture"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            },
            wgpu::wgt::TextureUses::UNINITIALIZED,
        )
    };
    Ok(Picture { id: surface.id(), texture, _surface: surface })
}

/// Elsewhere than macOS there is no picture to share.
#[cfg(not(target_os = "macos"))]
pub(crate) fn picture(_device: &wgpu::Device, _width: u32, _height: u32) -> Result<Picture, GfxError> {
    Err(GfxError::Shared { reason: "frames are shared with another program on macOS only".into() })
}

/// What another program sees of a shared picture: found by its id as that program finds
/// it, and its pixels read, `(width, height, rgba)` with rows from the top and no padding.
/// For tests and tools that check what [`crate::Gfx::show_shared`] handed over.
#[cfg(target_os = "macos")]
pub fn pixels(id: u32) -> Result<(u32, u32, Vec<u8>), GfxError> {
    use objc2_io_surface::{IOSurfaceLockOptions, IOSurfaceRef};

    let surface = IOSurfaceRef::lookup(id)
        .ok_or_else(|| GfxError::Shared { reason: format!("no shared picture has the id {id}") })?;
    let (width, height, row) = (surface.width(), surface.height(), surface.bytes_per_row());
    if surface.bytes_per_element() != 4 || row < width * 4 {
        return Err(GfxError::Shared { reason: format!("the picture {id} is not 8-bit RGBA") });
    }
    // SAFETY: locked for reading while its bytes are read, so the card's writes are seen
    // whole; the null seed is allowed.
    let rgba = unsafe {
        surface.lock(IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut());
        // SAFETY: the surface is `row` bytes a row for `height` rows from its base, and
        // stays alive and locked while it is read.
        let all = std::slice::from_raw_parts(surface.base_address().as_ptr().cast::<u8>(), row * height);
        let rgba: Vec<u8> = all.chunks(row).flat_map(|line| &line[..width * 4]).copied().collect();
        surface.unlock(IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut());
        rgba
    };
    Ok((width as u32, height as u32, rgba))
}

/// Elsewhere than macOS there is no shared picture to read.
#[cfg(not(target_os = "macos"))]
pub fn pixels(id: u32) -> Result<(u32, u32, Vec<u8>), GfxError> {
    Err(GfxError::Shared {
        reason: format!("no shared picture has the id {id}: frames are shared on macOS only"),
    })
}
