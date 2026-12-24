//! Drawing into a window: the surface, its configuration, and presenting with vsync.

use std::sync::Arc;

use crate::batch::Batch;
use crate::error::GfxError;
use crate::gfx::{block_on, Gfx, Image};
use crate::mesh::Mesh;
use crate::window::{Presented, WindowSource};

/// The drawable area of a window.
pub struct Surface {
    instance: wgpu::Instance,
    window: Arc<dyn WindowSource>,
    /// `None` while the window has none to draw into: a phone's app in the background
    /// ([`Surface::let_go`]). Made again from the window at the next frame.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    /// The longest side the device allows.
    max: u32,
    /// The size asked for differs from the size configured.
    stale: bool,
    /// The ways of presenting the adapter offers this window.
    modes: Vec<wgpu::PresentMode>,
}

impl Surface {
    /// Width in pixels.
    pub fn width(&self) -> u32 {
        self.config.width
    }

    /// Height in pixels.
    pub fn height(&self) -> u32 {
        self.config.height
    }

    /// Tells the surface the window's size in pixels. Call it whenever the size may have
    /// changed; the same size again costs nothing. A side of 0 (a minimised window) means
    /// frames are skipped until the window has a size again.
    pub fn resize(&mut self, width: u32, height: u32) {
        let (width, height) = (width.min(self.max), height.min(self.max));
        if (width, height) != (self.config.width, self.config.height) {
            self.config.width = width;
            self.config.height = height;
            self.stale = true;
        }
    }

    /// Lets go of what the system gave to draw into, because it is taking it back: an
    /// Android app sent to the background loses its window's surface, and one kept past
    /// that is drawn into nowhere. Frames are skipped until the next present, which makes
    /// it again from the window, as the system has given it back by then.
    pub fn let_go(&mut self) {
        self.surface = None;
    }

    /// The window is another: the system took the one there was and gave this one (an
    /// Android app brought back). What was drawn into is let go of, and the next present
    /// makes the surface from the new window.
    pub fn moved_to(&mut self, window: impl WindowSource) {
        self.surface = None;
        self.window = Arc::new(window);
    }

    /// Presents with vsync (`on`: each frame waits its turn for the display, the default)
    /// or without: a frame is shown as soon as it is drawn, as many a second as the game
    /// can draw, which is how a frame's cost is measured in a window. Taken at the next
    /// present. False when the adapter cannot present this window without vsync.
    pub fn set_vsync(&mut self, on: bool) -> bool {
        use wgpu::PresentMode::{Fifo, Immediate, Mailbox};
        let mode = match on {
            true => Fifo,
            false => match [Immediate, Mailbox].into_iter().find(|mode| self.modes.contains(mode)) {
                Some(mode) => mode,
                None => return false,
            },
        };
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            self.stale = true;
        }
        true
    }

    /// Whether frames wait their turn for the display ([`Surface::set_vsync`]).
    pub fn vsync(&self) -> bool {
        self.config.present_mode == wgpu::PresentMode::Fifo
    }

    fn configure(&mut self, device: &wgpu::Device) {
        if let Some(surface) = &self.surface {
            surface.configure(device, &self.config);
        }
        self.stale = false;
    }

    /// Makes the surface again from the window.
    fn remake(&mut self, device: &wgpu::Device) -> Result<(), GfxError> {
        let made = self.instance.create_surface(Arc::clone(&self.window));
        self.surface = Some(made.map_err(|error| GfxError::Surface { reason: error.to_string() })?);
        self.configure(device);
        Ok(())
    }
}

/// How the instance behind a window is opened. With `done_when_submitted`, what was
/// submitted counts as done once it is submitted, which is so where every call runs as
/// it is made (WebGL2): there the device's sync objects never signal before the page's
/// script returns to the browser, so wgpu would otherwise keep its own copy of every
/// picture and buffer written in a frame until the next one. A game's pictures all go up
/// in its first frame: a large 3D game's 1.4 GB of them filled the 2 GiB heap. With it
/// [`Gfx::settle`] lets each copy go.
fn instance_descriptor(done_when_submitted: bool) -> wgpu::InstanceDescriptor {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    if done_when_submitted {
        descriptor.backend_options.gl.fence_behavior = wgpu::GlFenceBehavior::AutoFinish;
    }
    descriptor
}

impl Gfx {
    /// Opens a graphics adapter that can draw into `window`, and the window's surface,
    /// `width` by `height` pixels. Frames are presented with vsync. Both quad pipelines
    /// are built here, so nothing compiles during a draw.
    ///
    /// On macOS this must be called on the program's first thread.
    ///
    /// `done_when_submitted`: the host says its device runs each call as it is made and
    /// reports nothing done until the program yields (a browser's WebGL2), so work counts
    /// as done once submitted. Elsewhere false.
    pub fn windowed(
        window: impl WindowSource,
        width: u32,
        height: u32,
        done_when_submitted: bool,
    ) -> Result<(Self, Surface), GfxError> {
        let failed = |reason: String| GfxError::Surface { reason };
        let window: Arc<dyn WindowSource> = Arc::new(window);
        let instance = wgpu::Instance::new(instance_descriptor(done_when_submitted));
        let surface =
            instance.create_surface(Arc::clone(&window)).map_err(|error| failed(error.to_string()))?;
        let options =
            wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() };
        let adapter = block_on(instance.request_adapter(&options))
            .map_err(|error| GfxError::NoAdapter { reason: error.to_string() })?;

        let capabilities = surface.get_capabilities(&adapter);
        // Colours are sRGB bytes that must reach the screen unchanged, as they reach an
        // off-screen target, so a format that converts on write is the last choice.
        let format =
            capabilities.formats.iter().find(|format| !format.is_srgb()).or(capabilities.formats.first());
        let format = *format.ok_or_else(|| failed("the adapter offers no format for this window".into()))?;
        let gfx = Self::open(&adapter, Some(format))?;
        let max = gfx.wgpu.device.limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > max || height > max {
            return Err(GfxError::BadSize { width, height, max });
        }
        let config = wgpu::SurfaceConfiguration {
            format,
            present_mode: wgpu::PresentMode::Fifo,
            ..surface
                .get_default_config(&adapter, width, height)
                .ok_or_else(|| failed("no configuration".into()))?
        };
        let modes = capabilities.present_modes.clone();
        let mut surface =
            Surface { instance, window, surface: Some(surface), config, max, stale: false, modes };
        surface.configure(&gfx.wgpu.device);
        Ok((gfx, surface))
    }

    /// Draws the batch through the frame graph as [`Gfx::render`] does, and hands the
    /// frame to the display. With vsync this waits for the display when the
    /// frames before are still queued.
    ///
    /// A window that was resized is reconfigured here, and a surface the system took away
    /// is made again. Only a surface that stays unusable is an error.
    pub fn present(
        &mut self,
        surface: &mut Surface,
        batch: &Batch<'_>,
        images: &[Image],
        meshes: &[Mesh],
    ) -> Result<Presented, GfxError> {
        if surface.config.width == 0 || surface.config.height == 0 {
            return Ok(Presented::Skipped);
        }
        if surface.surface.is_none() {
            surface.remake(&self.wgpu.device)?;
        }
        if surface.stale {
            surface.configure(&self.wgpu.device);
        }
        let frame = {
            let _span = frost_profile::span("gpu.acquire");
            self.acquire(surface)?
        };
        let Some(frame) = frame else {
            return Ok(Presented::Skipped);
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = (surface.config.width, surface.config.height);
        #[cfg(target_family = "wasm")]
        let began = self.wgpu.begin_frame();
        self.frame_into_window(view, size, batch, images, meshes);
        // A frame on the web that drew with a pipeline not built yet is not presented: the
        // canvas keeps the last picture (`gfx/later.rs`).
        #[cfg(target_family = "wasm")]
        if !self.runner.shown(self.wgpu.end_frame()) {
            return Ok(Presented::Skipped);
        }
        let _span = frost_profile::span("gpu.present");
        self.wgpu.queue.present(frame);
        frost_profile::presented();
        #[cfg(target_family = "wasm")]
        self.wgpu.module_ahead(began);
        Ok(Presented::Shown)
    }

    /// The next frame to draw into, or `None` when this frame should be skipped.
    fn acquire(&mut self, surface: &mut Surface) -> Result<Option<wgpu::SurfaceTexture>, GfxError> {
        use wgpu::CurrentSurfaceTexture as Current;
        // One repair, then one more try: reconfigure when outdated, remake when lost.
        for repaired in [false, true] {
            let Some(made) = &surface.surface else { return Ok(None) };
            match made.get_current_texture() {
                Current::Success(frame) => return Ok(Some(frame)),
                Current::Suboptimal(frame) => {
                    // Usable now; match the window again before the next frame.
                    surface.stale = true;
                    return Ok(Some(frame));
                }
                Current::Timeout | Current::Occluded => return Ok(None),
                Current::Outdated if !repaired => surface.configure(&self.wgpu.device),
                Current::Lost if !repaired => surface.remake(&self.wgpu.device)?,
                Current::Outdated => return Ok(None),
                Current::Lost => {
                    return Err(GfxError::Surface { reason: "the surface was lost twice in a row".into() })
                }
                Current::Validation => {
                    return Err(GfxError::Surface { reason: "the device rejected the surface".into() });
                }
            }
        }
        Ok(None)
    }
}
