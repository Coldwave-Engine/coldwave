//! A frame of another part of the world than the camera's: what an editor that sees more
//! than the game's camera draws (`frame.capture {view}`). The batch is made as ever, in
//! the frame's units, so what is on the screen stays on the camera's rectangle at its
//! scale; only the rectangle drawn, and the tiles made for it, follow the world's.

use frost_core::World;
use frost_gfx::{Batch, Camera, Color, Gfx, GfxError, Target};

use crate::{fit, Renderer};

impl Renderer {
    /// Draws `world` as [`Renderer::render`] does, but showing the world's rectangle
    /// `seen`, `[left, bottom, right, top]`, instead of what the world's `Camera` shows.
    /// What is on the screen stays on the camera's rectangle at its scale. A target of
    /// another shape than `seen` has bars, as one of another shape than the frame has.
    /// A rectangle with no width or no height is refused: nothing is drawn.
    pub fn render_seeing(
        &mut self,
        world: &World,
        gfx: &mut Gfx,
        target: &Target,
        clear: Color,
        camera: Camera,
        seen: [f32; 4],
    ) -> Result<(), GfxError> {
        let [left, bottom, right, top] = seen;
        if !(right > left && top > bottom) {
            // A rectangle with no room would be a camera of no size: nothing to draw.
            let side = |size: f32| if size > 0.0 { size as u32 } else { 0 };
            return Err(GfxError::BadSize { width: side(right - left), height: side(top - bottom), max: 0 });
        }
        self.batch_seeing(world, camera, Some(seen));
        self.upload(gfx)?;
        self.upload_meshes(world, gfx)?;
        let over = self.quads.len() as u32;
        let shown = self.shown_for(world, camera, seen);
        let pixel = self.pixel();
        let fitted = fit::fit(shown, (target.width(), target.height()), clear, &mut self.quads, pixel);
        let size = (target.width(), target.height());
        crate::font::on_whole_pixels(&mut self.quads[..over as usize], crate::FONT, fitted, size);
        self.target_tall = target.height();
        let view = self.solid(world, camera, fitted);
        self.hulls(gfx);
        let (quads, layers, meshes) = (&self.quads, &self.layers, &self.draws);
        let (tuned, resting, joints) = (&self.tuned(world), &self.resting(world), &self.posing.joints);
        let specks = self.specks;
        let growing = self.growing();
        let batch = Batch {
            clear,
            camera: fitted,
            quads,
            layers,
            clips: &self.clips,
            #[cfg(feature = "masks")]
            masks: self.masks(),
            #[cfg(feature = "lights2d")]
            lights: self.lit.lights(),
            over,
            meshes,
            specks,
            tuned,
            resting,
            view,
            joints,
            cover: growing.as_ref().map(|growing| growing.cover()).unwrap_or_default(),
            atlas_casts: &[],
            instance_ids: &self.casting.ids,
            visibility: &self.casting.visibility,
            bounds: &self.casting.bounds.packed,
            held: &self.view_model.draws,
            numbers: &self.sprites.numbers,
        };
        gfx.render(target, &batch, &self.uploaded, &self.on_device);
        Ok(())
    }
    /// Whether the world is drawn in 3D, through its `Camera`'s eye: there a rectangle
    /// of the world is not a view.
    pub fn in_3d(&self) -> bool {
        self.solid.is_some()
    }
    /// The world's rectangle `[left, bottom, right, top]` in the units of the frame
    /// `camera`, as the world's `Camera` places the world in it: the units the points
    /// [`Renderer::under_seeing`] takes are in.
    pub fn shown_for(&self, world: &World, camera: Camera, [left, bottom, right, top]: [f32; 4]) -> Camera {
        let (middle, eye, zoom) = self.eye(world, camera);
        let across = |x: f32| (x - eye.0) * zoom + middle.0;
        let up = |y: f32| (y - eye.1) * zoom + middle.1;
        Camera { left: across(left), right: across(right), bottom: up(bottom), top: up(top) }
    }
}

/// The middle of the world's rectangle `seen` and half its size each way: the window the
/// tiles of a map in the world are made for.
pub(crate) fn reach([left, bottom, right, top]: [f32; 4]) -> ((f32, f32), (f32, f32)) {
    (((left + right) / 2.0, (bottom + top) / 2.0), ((right - left).abs() / 2.0, (top - bottom).abs() / 2.0))
}
