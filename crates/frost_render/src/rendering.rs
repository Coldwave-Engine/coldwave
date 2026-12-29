//! Drawing a world into an off-screen target: what a capture, a shot and a test take.
use super::*;

impl Renderer {
    /// Clears `target` to `clear` and draws `world` into the frame `camera` describes;
    /// which part of the world is in that frame is the world's own `Camera`. A target
    /// that is not the frame's shape shows the frame at its own shape, as large as fits,
    /// in the middle, with `clear` beside it. `world` must be
    /// the one given to [`Renderer::new`], or a clone of it. Fails only when a picture
    /// cannot be put on the graphics device. It draws as a window does, the physical sky
    /// as it stands: a picture to be read back calls [`Renderer::settle_sky`] first.
    pub fn render(
        &mut self,
        world: &World,
        gfx: &mut Gfx,
        target: &Target,
        clear: Color,
        camera: Camera,
    ) -> Result<(), GfxError> {
        let _frame = frost_profile::span("render.frame");
        let prepare = frost_profile::span("render.prepare");
        self.pixels = fit::pixels(camera, (target.width(), target.height()), self.pixel());
        self.batch(world, camera);
        self.upload(gfx)?;
        self.upload_meshes(world, gfx)?;
        let over = self.quads.len() as u32;
        let fitted = self.fitted(camera, (target.width(), target.height()), [0; 4], clear);
        self.target_tall = target.height();
        drop(prepare);
        let view = self.solid_on(gfx, world, camera, fitted);
        self.hulls(gfx);
        let _finish = frost_profile::span("render.finish");
        self.drawn_clip = self.solid.is_some().then_some(view.clip);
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
    /// Draws a target of another shape than the frame with no bars beside the frame (`on`),
    /// or with them again: the frame in the middle, as large as fits and at its own shape,
    /// its layers as ever, and beside it what the same camera sees on (in 3D, the meshes
    /// with the camera's field of view held within the frame).
    pub fn fill_target(&mut self, on: bool) {
        self.filling = on;
    }

    /// What a target `size` pixels across and down shows of the world with `frame` fitted
    /// inside its `insets`, the batch's text put on whole pixels: bars of `clear` beside the
    /// frame, or none for a picture that is filled ([`Renderer::fill_target`]), where what
    /// the camera sees beside the frame is drawn.
    pub(crate) fn fitted(
        &mut self,
        frame: Camera,
        size: (u32, u32),
        insets: [u32; 4],
        clear: Color,
    ) -> Camera {
        let (over, pixel) = (self.quads.len(), self.pixel());
        let fitted = fit::fit_within(frame, size, insets, clear, &mut self.quads, pixel);
        if self.filling {
            self.quads.truncate(over);
        }
        font::on_whole_pixels(&mut self.quads[..over], FONT, fitted, size);
        fitted
    }
    /// In a 3D game, the matrix a picture `target` pixels across and down that the frame
    /// `camera` fills draws its meshes of `world` with now, drawing nothing: what
    /// [`Renderer::view_projection`] answers after such a picture. None in a 2D game.
    pub fn filled_view_projection(
        &mut self,
        world: &World,
        camera: Camera,
        target: (u32, u32),
    ) -> Option<[f32; 16]> {
        self.solid.as_ref()?;
        self.batch(world, camera);
        let fitted = fit::fit(camera, target, Color::rgb(0), &mut Vec::new(), self.pixel());
        Some(self.solid(world, camera, fitted).clip)
    }

    /// The next picture drawn is a still (`Gfx::still`): the world's alone, whatever was drawn before
    /// it. Each thing is whole at the level its size asks for (`lods/pace.rs`), and live light
    /// starts again from its bake and settles for the world as it is.
    pub fn still(&mut self) {
        self.lods.pace.still();
        #[cfg(feature = "baked")]
        self.light_anew();
    }

    /// The next picture drawn is the last one again, as it was (`Gfx::draw_again`).
    pub fn again(&mut self) {
        self.lods.pace.again();
    }

    /// [`Renderer::solid`] on `gfx`, with live light's steps traced on the card when it
    /// traces them (`bake/scene.rs`), before the frame that draws with them.
    pub(crate) fn solid_on(
        &mut self,
        gfx: &mut Gfx,
        world: &World,
        frame: Camera,
        fitted: Camera,
    ) -> frost_gfx::View3 {
        #[cfg(feature = "baked")]
        self.relights_on_card(gfx.relights());
        self.lods.pace.draws();
        let view = self.solid(world, frame, fitted);
        self.want(&view, false);
        #[cfg(feature = "baked")]
        if let Some(job) = self.take_relit() {
            gfx.relight(&job);
        }
        #[cfg(not(feature = "baked"))]
        let _ = gfx;
        view
    }
}
