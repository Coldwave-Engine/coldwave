//! What the painter draws at a pixel of the frame and in a box of it, and which part
//! of the world the frame shows: the batch a frame is drawn from, asked. Built with the
//! protocol only.

use frost_core::World;

use super::Painter;

/// One entity drawn at a pixel of the frame, or in a box of it.
pub(crate) struct Drawn {
    pub(crate) entity: frost_core::Entity,
    /// The component it draws there with.
    pub(crate) kind: &'static str,
    pub(crate) layer: i32,
    /// How much it covers of what is behind it, 1 to 255.
    pub(crate) alpha: u8,
    /// Its picture's own alpha at the pixel; none when a box was asked.
    pub(crate) coverage: Option<u8>,
    /// Whether it is added to what is behind it.
    pub(crate) added: bool,
    /// A tile's column and row at the pixel.
    pub(crate) tile: Option<(u32, u32)>,
    /// The share of the frame the box around all it draws covers.
    pub(crate) fills: f32,
    /// That box in the frame's pixels, from its top-left corner: x, y, w, h.
    pub(crate) around: [f32; 4],
    /// For what is turned, the box along its own sides as it would stand unturned
    /// about its own middle, counted as `around` is, and the turn about that middle in
    /// degrees, anticlockwise as the picture shows it.
    pub(crate) turned: Option<([f32; 4], f32)>,
}

/// The longest side, in pixels, of a picture of a part of the world other than the
/// camera's (`view`): the pictures a graphics device takes all have room for it.
pub(crate) const VIEW_MOST: u32 = 4096;

/// A picture of the frame, or of a part of the world a client named instead: the
/// rectangle it shows in the frame's units, which grow upwards, and its size in pixels.
#[derive(Clone, Copy)]
pub(crate) struct Picture {
    pub(crate) shown: frost_gfx::Camera,
    pub(crate) size: (u32, u32),
    /// The world's rectangle a client named, when it named one.
    pub(crate) view: Option<[f32; 4]>,
}

impl Picture {
    /// Units of the frame to one pixel of the picture, across and up.
    fn per_pixel(&self) -> (f32, f32) {
        let (shown, size) = (self.shown, self.size);
        ((shown.right - shown.left) / size.0 as f32, (shown.top - shown.bottom) / size.1 as f32)
    }

    /// The middle of a pixel, counted from the picture's top-left corner, in the
    /// frame's units.
    #[cfg(feature = "render")]
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (across, up) = self.per_pixel();
        (self.shown.left + (x + 0.5) * across, self.shown.top - (y + 0.5) * up)
    }

    /// A box of the frame's units as pixels of the picture from its top-left corner:
    /// x, y, w, h.
    fn pixels(&self, [left, bottom, right, top]: [f32; 4]) -> [f32; 4] {
        let (across, up) = self.per_pixel();
        let x = (left - self.shown.left) / across;
        let y = (self.shown.top - top) / up;
        [x, y, (right - left) / across, (top - bottom) / up]
    }

    /// A box of the picture's pixels, x, y, w, h from its top-left corner, in the
    /// frame's units: left, bottom, right, top.
    #[cfg(feature = "render")]
    fn units(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let (across, up) = self.per_pixel();
        let (left, top) = (self.shown.left + x * across, self.shown.top - y * up);
        [left, top - h * up, left + w * across, top]
    }
}

#[cfg(feature = "render")]
impl Drawn {
    /// A hit as a client counts it: pixels of `picture` from its top-left corner.
    fn of(hit: frost_render::Hit, picture: &Picture) -> Self {
        let pixels = |bounds: [f32; 4]| picture.pixels(bounds);
        Self {
            around: pixels(hit.bounds),
            turned: hit.turned.map(|(own, angle)| (pixels(own), angle)),
            entity: hit.entity,
            kind: hit.drawn.component(),
            layer: hit.layer,
            alpha: hit.alpha,
            coverage: hit.picture,
            added: hit.added,
            tile: hit.cell,
            fills: hit.fills,
        }
    }
}

impl Painter {
    /// The frame graph the game is drawn through, as written (the implicit one for a
    /// project with no `[render]`), and as compiled.
    pub(crate) fn graph(&self) -> &frost_gfx::graph::Graph {
        &self.drawing.graph
    }

    pub(crate) fn compiled(&self) -> &frost_gfx::graph::Compiled {
        &self.drawing.compiled
    }

    /// Whether the project declares its graph.
    pub(crate) fn declared(&self) -> bool {
        self.drawing.declared
    }

    /// The pass that draws a layer: the first that runs whose range has it.
    pub(crate) fn pass_of(&self, layer: i32) -> Option<&str> {
        let draws = |step: &&frost_gfx::graph::Step| matches!(step.work, frost_gfx::graph::Work::Layers { from, to } if (from..=to).contains(&layer));
        self.drawing.compiled.steps.iter().find(draws).map(|step| step.name.as_str())
    }

    /// Every entity that draws at a pixel of the frame, counted from the frame's
    /// top-left corner as in a picture of it, the one in front first. Nothing in a
    /// program that draws nothing.
    pub(crate) fn under(&mut self, world: &World, pixel: (u32, u32), picture: Picture) -> Vec<Drawn> {
        #[cfg(feature = "render")]
        {
            let at = picture.at((pixel.0 as f32, pixel.1 as f32));
            let hits = self.renderer.under_seeing(world, self.camera, at, picture.view);
            hits.into_iter().map(|hit| Drawn::of(hit, &picture)).collect()
        }
        #[cfg(not(feature = "render"))]
        {
            let _ = (world, pixel, picture);
            Vec::new()
        }
    }

    /// The picture of the frame as the game's camera looks, or of the world's rectangle
    /// `view` (`[left, bottom, right, top]`): what it shows in the frame's units, and its
    /// size, at the frame's own pixels to a unit and the longer side at most
    /// [`VIEW_MOST`].
    pub(crate) fn picture(&self, world: &World, view: Option<[f32; 4]>) -> Picture {
        let frame = Picture { shown: self.camera, size: self.frame(), view: None };
        let Some(view) = view else { return frame };
        #[cfg(feature = "render")]
        let shown = self.renderer.shown_for(world, self.camera, view);
        #[cfg(not(feature = "render"))]
        let shown = {
            let _ = world;
            let [left, bottom, right, top] = view;
            frost_gfx::Camera { left, bottom, right, top }
        };
        let (wide, tall) = ((shown.right - shown.left).abs(), (shown.top - shown.bottom).abs());
        let fit = (VIEW_MOST as f32 / wide.max(tall)).min(1.0);
        let side = |units: f32| ((units * fit).round() as u32).clamp(1, VIEW_MOST);
        Picture { shown, size: (side(wide), side(tall)), view: Some(view) }
    }

    /// Whether the game is drawn in 2D, where a rectangle of the world is a view.
    pub(crate) fn flat(&self) -> bool {
        #[cfg(feature = "render")]
        return !self.renderer.in_3d();
        #[cfg(not(feature = "render"))]
        true
    }

    /// Draws `picture` of the world into `target`, which is the picture's size.
    pub(crate) fn render_picture(
        &mut self,
        world: &World,
        gfx: &mut frost_gfx::Gfx,
        target: &frost_gfx::Target,
        picture: Picture,
    ) -> Result<(), frost_gfx::GfxError> {
        #[cfg(feature = "render")]
        if let Some(view) = picture.view {
            self.drawing.ready(gfx)?;
            self.renderer.settle_sky(world, self.camera);
            return self.renderer.render_seeing(world, gfx, target, self.clear(world), self.camera, view);
        }
        #[cfg(not(feature = "render"))]
        let _ = picture;
        self.settle_sky(world);
        self.render(world, gfx, target)
    }

    /// The world's left, bottom, right and top at the frame's edges: the part of the
    /// world the frame shows. A program that draws nothing has no camera: the frame.
    pub(crate) fn seen(&self, world: &World) -> [f32; 4] {
        #[cfg(feature = "render")]
        return self.renderer.seen(world, self.camera);
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            [self.camera.left, self.camera.bottom, self.camera.right, self.camera.top]
        }
    }

    /// In a 3D game, the world to clip space a picture of the frame would draw its meshes
    /// with now, drawing nothing: frame.view's `view_projection`. None in 2D.
    pub(crate) fn view_projection_now(&mut self, world: &World) -> Option<[f32; 16]> {
        #[cfg(feature = "render")]
        return self.renderer.frame_view_projection(world, self.camera);
        #[cfg(not(feature = "render"))]
        {
            let _ = world;
            None
        }
    }

    /// Looks at a 3D game from `eye` in place of its camera until it is given None: see
    /// [`frost_render::Renderer::look_from`]. With a size, the frame is that many pixels
    /// while it does: the eye's picture, its matrix and its pixels are that shape.
    #[cfg(feature = "render")]
    pub(crate) fn look_from(&mut self, eye: Option<(frost_render::Eye, (u32, u32))>) {
        self.renderer.look_from(eye.map(|(eye, _)| eye));
        if let Some(own) = self.own.take() {
            self.camera = own;
        }
        if let Some((_, (width, height))) = eye.filter(|(_, size)| *size != self.frame()) {
            self.own = Some(self.camera);
            self.camera =
                frost_gfx::Camera { left: 0.0, right: width as f32, bottom: 0.0, top: height as f32 };
        }
    }

    /// Fills a picture of `size` with the frame until it is given None: the frame in the
    /// middle, as large as fits, and no bars ([`frost_render::Renderer::fill_target`]).
    #[cfg(feature = "render")]
    pub(crate) fn fill_to(&mut self, size: Option<(u32, u32)>) {
        self.renderer.fill_target(size.is_some() || self.round);
        self.fill = size;
    }

    /// In a 3D game, the matrix a filled picture of `size` draws its meshes with now,
    /// drawing nothing. None in 2D.
    #[cfg(feature = "render")]
    pub(crate) fn filled_view_projection(&mut self, world: &World, size: (u32, u32)) -> Option<[f32; 16]> {
        self.renderer.filled_view_projection(world, self.camera, size)
    }

    /// The model drawn at `pixel` of the thing `entity` in the last picture, and its level
    /// of detail, where it has levels (`frost_render::Renderer::level_at`).
    #[cfg(feature = "render")]
    pub(crate) fn level_at(&self, entity: frost_core::Entity, pixel: (u32, u32)) -> Option<(usize, u8)> {
        self.renderer.level_at(entity, pixel)
    }

    /// In a 3D game, the matrix [`Self::view_projection_now`] answers and where every
    /// thing with a `Mesh` stands now, drawing nothing: what a pick in a 3D picture asks.
    /// The poses of the last picture have their shapes worked out on the CPU first.
    #[cfg(feature = "render")]
    pub(crate) fn solids(&mut self, world: &World) -> Option<frost_render::Solids> {
        self.shape_poses(world);
        self.renderer.solids(world, self.camera)
    }

    /// The hairs of the things `of` (every one's with none) a picture of the frame at its own
    /// size draws in a box of it (left, top, right and bottom, 0 to 1), drawing nothing.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub(crate) fn hairs(
        &mut self,
        world: &World,
        area: [f32; 4],
        of: Option<&[frost_core::Entity]>,
    ) -> Vec<frost_render::Hair> {
        self.pose_joints(world, false);
        self.renderer.hairs(world, self.camera, area, of)
    }

    /// How many tufts of hair a picture of the frame draws of each thing, the most first,
    /// drawing nothing.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub(crate) fn tufts(&mut self, world: &World) -> Vec<(frost_core::Entity, u32)> {
        self.renderer.tufts(world, self.camera)
    }

    /// Every entity that draws something whose box touches a box of the frame's pixels,
    /// `[x, y, w, h]` from its top-left corner, the one in front first; of the things `of`
    /// alone when it names them, at the cost of their own quads.
    pub(crate) fn inside(
        &mut self,
        world: &World,
        area: [u32; 4],
        picture: Picture,
        of: Option<&[frost_core::Entity]>,
    ) -> Vec<Drawn> {
        #[cfg(feature = "render")]
        {
            let area = picture.units(area.map(|side| side as f32));
            let hits = match of {
                None => self.renderer.within_seeing(world, self.camera, area, picture.view),
                Some(of) => self.renderer.within_of(world, self.camera, area, picture.view, of),
            };
            hits.into_iter().map(|hit| Drawn::of(hit, &picture)).collect()
        }
        #[cfg(not(feature = "render"))]
        {
            let _ = (world, area, picture, of);
            Vec::new()
        }
    }
}
