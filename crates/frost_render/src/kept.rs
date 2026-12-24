//! A batch kept from one frame to the next: a frame whose inputs are all as they were
//! builds nothing, and draws the batch built last ([`Renderer::batch_seeing`]). An
//! interface that stands still, or a list of ten thousand rows nobody scrolls, costs no
//! walk of its rows.
//!
//! What a batch is built from: the world (every component's rows and fields, the parents,
//! the names, the meshes: their versions, which every write moves), the frame it is seen
//! in, and what the renderer holds beside the world (the pictures and atlases by name, the
//! text styles and the glyphs' places: `Faces::era`, which a picture handed over moves
//! too, so a renderer without `fonts` keeps none; the flipbooks and skins, and the clock when a map
//! plays one; the player it is shown to; the frame rate and the error a text may show; how many
//! pixels a unit is). A 3D world's batch is never kept: its meshes are drawn from more
//! than this, and its world moves every frame anyway. Nor is one through another eye.

use frost_core::{PlayerId, World};
use frost_gfx::Camera;

use crate::Renderer;

/// What a batch was built from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Inputs {
    world: [u64; 4],
    player: PlayerId,
    view: Camera,
    seen: Option<[f32; 4]>,
    held: [usize; 5],
    /// The step's clock, when a map plays a clip (`Tilemap.clips`): 0 when none does.
    clock: u32,
    era: u32,
    rate: u32,
    error: String,
    pixels: f32,
    fit: u32,
}

impl Renderer {
    /// What a batch of `world` seen in `view` (through `seen`) would be built from; `None`
    /// for one that is never kept.
    pub(crate) fn inputs(&self, world: &World, view: Camera, seen: Option<[f32; 4]>) -> Option<Inputs> {
        // Without `fonts` nothing counts the pictures handed over: never kept.
        if self.solid.is_some() || self.looking.is_some() || cfg!(not(feature = "fonts")) {
            return None;
        }
        let written = world.components().map(|component| world.component_version(component)).max();
        Some(Inputs {
            world: [written.unwrap_or(0), world.lineage(), world.names_version(), world.meshes_written()],
            player: self.player,
            view,
            seen,
            held: [
                self.pictures.len(),
                self.named.len(),
                self.flipbooks.len(),
                self.frames.count,
                self.skins.len(),
            ],
            clock: self.tiles_clock(world),
            #[cfg(feature = "fonts")]
            era: self.faces.borrow().era(),
            #[cfg(not(feature = "fonts"))]
            era: 0,
            rate: self.rate,
            error: self.error.clone(),
            pixels: self.pixels,
            fit: self.ui_fit,
        })
    }

    /// [`Renderer::batch`] for a frame of the world's rectangle `seen` instead of the
    /// camera's (`seeing.rs`): the tiles are made for that rectangle.
    pub(crate) fn batch_seeing(&mut self, world: &World, view: Camera, seen: Option<[f32; 4]>) {
        let _span = frost_profile::span("render.build");
        let inputs = self.inputs(world, view, seen);
        if inputs.is_some() && self.built.0 == inputs {
            // Everything a batch is built from is as it was: it is the batch built last,
            // whose own quads `present` then added to.
            self.quads.clone_from(&self.built.1);
            return;
        }
        self.build(world, view, seen);
        self.built.0 = inputs;
        self.built.1.clone_from(&self.quads);
    }

    /// The batch to ask (`hit.rs`): [`Renderer::batch_seeing`], but a kept batch is asked
    /// as it stands, since asking reads the quads in their order made (`sorted`), never
    /// the batch's own copy that a frame draws.
    #[cfg(feature = "asks")]
    pub(crate) fn batch_to_ask(&mut self, world: &World, view: Camera, seen: Option<[f32; 4]>) {
        let inputs = self.inputs(world, view, seen);
        if inputs.is_none() || self.built.0 != inputs {
            self.batch_seeing(world, view, seen);
        }
    }
}
