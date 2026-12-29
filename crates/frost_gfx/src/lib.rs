//! `frost_gfx` is layer 2 of Coldwave: the graphics device. It is the only crate that
//! depends on `wgpu`, and no `wgpu` type appears in its public API, so the backend can be
//! swapped without touching a caller. It has two backends, and a caller never names one.
//!
//! It draws a batch of quads, each a flat colour or a part of an image, and it draws
//! them the same way into either of two places: an off-screen [`Target`] whose pixels can be read back, which needs no window,
//! or a window's [`Surface`], presented with vsync. A frame is drawn through a frame
//! graph ([`graph`]): the passes and targets of a frame, declared as data and compiled
//! once ([`Gfx::use_graph`]). A game that declares none has the implicit graph, one pass
//! that draws every layer into the frame; a declared one draws ranges of layers into
//! targets of its own and runs built-in effects over them (`effect.wgsl`). The graph runs on a seam of a few device calls (make a buffer,
//! a bind group, a pipeline; write; draw a pass from a list of commands; submit) that each
//! backend implements; everything above it is written once.
//!
//! ```no_run
//! use frost_gfx::{Batch, Camera, Color, Gfx, Quad};
//!
//! let mut gfx = Gfx::headless()?;
//! let target = gfx.target(320, 180)?;
//! let quads = [Quad::flat(160.0, 90.0, 40.0, 40.0, Color::rgb(0xf2364b))];
//! let batch = Batch::new(Color::rgb(0x15171c), Camera::pixels(320.0, 180.0), &quads);
//! gfx.render(&target, &batch, &[], &[]);
//! let rgba = gfx.read(&target)?;
//! assert_eq!(rgba.len(), 320 * 180 * 4);
//! # Ok::<(), frost_gfx::GfxError>(())
//! ```
//!
//! Colours are sRGB bytes and reach the target unchanged: a quad drawn with `#f2364b`
//! reads back as exactly those bytes. Blending therefore happens on sRGB values.
//!
//! # Images
//!
//! [`Gfx::image`] puts RGBA bytes on the device and returns an [`Image`]; a draw takes a
//! slice of images, and a [`Quad`] names one by its position there, with the part of it
//! to show. An image's pixels are sRGB with straight alpha, like colours, and are
//! multiplied by the quad's colour. Each image is its own texture: quads that follow one
//! another with the same image are one draw call, and a change of image starts another.
//! There is no atlas yet, so a batch that alternates between images costs a call each
//! time. With [`Filter::Linear`] the colour of fully transparent pixels bleeds into the
//! edge of what is beside them, because alpha is not premultiplied; give transparent
//! pixels the colour of their neighbours, or use [`Filter::Nearest`].
//!
//! # Windows
//!
//! [`Gfx::windowed`] takes any value that implements the two `raw-window-handle` traits
//! ([`WindowSource`]). Those traits are the one thing this crate shares with the windowing
//! side, and they are deliberately all of it: `raw-window-handle` is the small crate that
//! `wgpu` and every windowing library already agree on, and it was in the dependency tree
//! before this crate named it. The alternatives are worse. Depending on `frost_platform` and
//! taking its window would make this crate reach through to `winit`; a handle type of our
//! own would have to carry the same operating-system pointers and rebuild what the traits
//! already say, with `unsafe` on both sides. As it is, this crate knows no windowing
//! library and `frost_platform` knows no graphics library.
//!
//! [`Gfx::present`] repairs what it can: a resized window is reconfigured, a surface the
//! system took away is made again, and a hidden or minimised window skips the frame.
//!
//! # Backends
//!
//! A Cargo feature picks the backend when the crate is built; the public API is the same.
//!
//! | Feature | Runs on | Draws through |
//! | --- | --- | --- |
//! | `wgpu` (default) | macOS, Windows, Linux | `wgpu` over Metal, Direct3D 12 or Vulkan |
//! | `wgpu` | a browser | `wgpu` over WebGL2 (its GLES backend) |
//! | `webgpu` alone | a browser with WebGPU | the browser's own WebGPU, with no `wgpu` linked |
//!
//! The `webgpu` backend exists for size. A browser with WebGPU already has a device and a
//! WGSL compiler, so shipping `wgpu` and its shader translator to it is a megabyte of
//! download that does what the browser does. Measured on the 2D fixture, compressed with
//! gzip: 0.45 MB with `webgpu`, 1.18 MB with `wgpu` over WebGL2.
//!
//! What the `webgpu` backend lacks, compared with `wgpu`:
//!
//! - **No off-screen targets to read.** [`Gfx::headless`] and [`Gfx::target`] return
//!   [`GfxError::Unsupported`] (`E0206`), so a [`Target`] never exists there and
//!   [`Gfx::render`] and [`Gfx::read`] cannot be reached. A frame graph's own targets
//!   are made, drawn into and read by effects there as on `wgpu`.
//! - **No readback.** The picture is read from the page instead (the canvas, as a PNG).
//! - **One device, one canvas.** It draws into the page's `#canvas` element; a second
//!   [`Gfx::windowed`] takes over the same canvas.
//! - **A lost device is not made again.** [`Gfx::present`] skips a frame the browser
//!   gives no canvas texture for, and that is all the repair there is; after a lost
//!   device the page has to be loaded again.
//!
//! The functions exist on both backends and report this at run time, so code written
//! against one compiles against the other. Both web backends ask the browser which
//! canvas format it prefers and use it. Both were compared with the native picture, pixel
//! for pixel, in headless Chrome (`crates/frost_cli/tests/web.rs`).
//!
//! ## Why the WebGPU calls are C
//!
//! The `webgpu` backend is `browser.c`, about three hundred lines against Emscripten's
//! `webgpu.h`, compiled by the `cc` build dependency: the seam's few device calls, plus
//! opening the canvas and putting pictures on it, which `browser.rs` calls. The
//! alternative was to declare `webgpu.h` in Rust. That header is not stable: its
//! structs gain and reorder fields between releases of the Emscripten port, and a descriptor declared by hand in Rust that no longer matches is not a compile
//! error, it is a wrong picture or a crash in the browser. In C the compiler lays the
//! structs out from the header that is actually installed, and a renamed field fails the
//! build. A generated binding would give the same guarantee at the price of a binding
//! generator in the build; `cc` was already in the tree, building Luau. The Rust side
//! passes plain bytes and numbers only, so no struct layout is shared across the boundary.
//!
//! The workspace forbids `unsafe`. Calling C needs it, so this crate carries the
//! workspace's lint table with `unsafe_code` lowered from `forbid` to `deny`, and one
//! file, `browser.rs`, allows it for those calls. One more file, `iosurface.rs`, allows
//! it for the pictures `frame.show` shares with an editor on macOS (built only with the
//! `shared` feature, which tools have and a player never does). A test in `frost_cli`
//! fails if any other file in the workspace contains `unsafe`.

mod batch;
pub mod bloom;
#[cfg(not(feature = "wgpu"))]
mod browser;
#[cfg(feature = "wgpu")]
mod checked;
mod cover;
mod error;
#[cfg(feature = "wgpu")]
mod gfx;
mod glass;
pub mod graph;
pub mod impostor;
#[cfg(feature = "shared")]
mod iosurface;
pub mod lit;
#[cfg(feature = "wgpu")]
mod mesh;
#[cfg(feature = "mirror")]
mod mirror;
pub mod occlusion;
mod own;
mod paint;
#[cfg(feature = "wgpu")]
pub mod probe;
mod run;
mod shapes;
#[cfg(feature = "shared")]
mod shared;
mod shelf;
mod shipped;
mod skin;
pub mod split;
#[cfg(feature = "mirror")]
mod ssr;
mod stage;
pub mod steady;
#[cfg(feature = "wgpu")]
mod strict;
#[cfg(feature = "wgpu")]
mod surface;
mod texels;
mod tiles;
mod triangle;
mod view3;
#[cfg(any(test, not(feature = "wgpu"), target_family = "wasm"))]
mod whose;
mod window;
mod words;

pub use batch::{
    Batch, Before, Camera, Color, Filter, LightShadow, MeshData, MeshDraw, PointLight, Quad, Shadow,
    ShadowFace, Shape, ShapeKind, SkyView, SpotShadow, View3, ATLAS_FACES, ATLAS_SIDE, CASCADES, LIGHTS,
    MORE_LIGHTS, MOST_LIGHTS, SHADOW_SIDE, SPOT_SHADOW_SIDE,
};
#[cfg(not(feature = "wgpu"))]
pub use browser::{Gfx, Image, Mesh, Pouring, Reading, Surface, Target};
pub use cover::{Cover, Growth, COVER_ROW, COVER_ROWS, GROWN, GROWTH, PAGE};
pub use error::GfxError;
#[cfg(feature = "wgpu")]
pub use gfx::{Gfx, Image, Pouring, Reading, Target};
pub use glass::GLASS_UP;
#[cfg(feature = "shared")]
pub use iosurface::pixels as shared_pixels;
#[cfg(feature = "wgpu")]
pub use mesh::Mesh;
pub use paint::Paint;
pub use run::{slots::MANY, Warm};
pub use shapes::{
    shape_texels, shapes_fit, shapes_shown, ShapeMoves, AT_ONCE as SHAPES_AT_ONCE, SHAPE_JOINTS,
};
#[cfg(feature = "shared")]
pub use shared::{Shared, Shown};
pub use shelf::Pixels;
pub use skin::{door_keeps, MOST_JOINTS};
#[cfg(feature = "wgpu")]
pub use surface::Surface;
pub use texels::Texels;
pub use tiles::{Tile, TileLevel};
pub use window::{Presented, WindowSource};

mod sampler;
pub use sampler::{Sampler, Wrap};

/// What only a program that draws 3D holds (the `3d` feature): the state 3D is drawn from
/// (a 3D world's components, the device's meshes, a 3D game's painter) keeps one. In a
/// program without 3D it is a type with no value, so that state cannot be made, and the
/// compiler leaves out everything that is reached only through it: its code and the shaders
/// it would compile. A 2D game's player is built so (`frost export`).
#[cfg(feature = "3d")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Three(());

/// See the `3d` build's: with no value here.
#[cfg(not(feature = "3d"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Three {}

impl Three {
    /// The one value, in a program that draws 3D; `None` in one that does not.
    #[must_use]
    pub const fn new() -> Option<Self> {
        #[cfg(feature = "3d")]
        return Some(Self(()));
        #[cfg(not(feature = "3d"))]
        None
    }
}

mod raster;
mod scaled;
pub use scaled::SCALE_LEAST;

// The light lamps give the fog and the lights past the strongest: only in a program that draws 3D.
mod focused;
#[cfg(feature = "3d")]
mod fog_cells;
#[cfg(feature = "3d")]
mod fog_light;
#[cfg(feature = "3d")]
mod grid;
mod measured;
mod outlines;
mod over;
mod painted;
mod physical;
pub use raster::Raster;

#[cfg(feature = "baked")]
mod baked;
#[path = "lit/clouds.rs"]
mod clouds;
#[cfg(feature = "baked")]
mod reflection;
#[cfg(feature = "baked")]
pub mod relight;
#[cfg(feature = "baked")]
pub use baked::{Baked, Grid, Probe, BAKED_BOXES, BAKED_SIDE};
#[cfg(feature = "baked")]
pub use reflection::{
    fold, level_side, texel_way, unfold, Reflection, REFLECTIONS, REFLECTION_LEVELS, REFLECTION_SIDE,
};
#[cfg(feature = "baked")]
pub use relight::Relit;
#[cfg(feature = "baked")]
mod visibility;
#[cfg(feature = "baked")]
pub use visibility::{Faces, SEEN_SIDE};
mod sky_data;
pub use sky_data::{sky_basis, sky_uv, SkyData, SKY_PICTURE_MOST, SKY_RECTS, SKY_SIZE};

#[path = "lit/celestial.rs"]
mod celestial;

mod cull;
mod prepass;

/// The quads' shader: with the `pixel` feature, the pixel-perfect world's pipeline's two
/// functions too (`pixel.wgsl`), and with `masks` a mask's cut (`mask.wgsl`), which only a
/// game with `[window] pixel` or a `Mask` ships; with both, a mask's cut at the frame's
/// pixels (`pixel_mask.wgsl`).
#[cfg(not(any(feature = "pixel", feature = "masks")))]
pub(crate) const QUADS: &str = shipped::shipped!(include_str!("quad.wgsl"));
#[cfg(all(feature = "pixel", not(feature = "masks")))]
pub(crate) const QUADS: &str =
    shipped::shipped!(concat!(include_str!("quad.wgsl"), include_str!("pixel.wgsl")));
#[cfg(all(feature = "masks", not(feature = "pixel")))]
pub(crate) const QUADS: &str =
    shipped::shipped!(concat!(include_str!("quad.wgsl"), include_str!("mask.wgsl")));
#[cfg(all(feature = "pixel", feature = "masks"))]
pub(crate) const QUADS: &str = shipped::shipped!(concat!(
    include_str!("quad.wgsl"),
    include_str!("pixel.wgsl"),
    include_str!("mask.wgsl"),
    include_str!("pixel_mask.wgsl")
));

mod masks;
pub use masks::Masks;

// Last, so a player that never asks keeps every line above where it was.
#[cfg(all(feature = "timings", not(feature = "wgpu")))]
mod webgpu_named;

/// 2D lights (`lit2d.rs`, the `lights2d` feature): what the lit quads read and the CPU's
/// twin of their arithmetic. A game with no `Light` is built without it.
#[cfg(feature = "lights2d")]
pub mod lit2d;
#[cfg(feature = "lights2d")]
pub use lit2d::Light2d;

#[cfg(feature = "shadows2d")]
macro_rules! shadows_wgsl {
    () => {
        include_str!("shadows2d.wgsl")
    };
}
#[cfg(all(feature = "lights2d", not(feature = "shadows2d")))]
macro_rules! shadows_wgsl {
    () => {
        include_str!("unshadowed.wgsl")
    };
}

#[cfg(feature = "normals2d")]
macro_rules! normals_wgsl {
    () => {
        include_str!("normals2d.wgsl")
    };
    (pixel) => {
        include_str!("normals2d_pixel.wgsl")
    };
}
#[cfg(all(feature = "lights2d", not(feature = "normals2d")))]
macro_rules! normals_wgsl {
    () => {
        ""
    };
    (pixel) => {
        ""
    };
}

/// What the lit quads add to the quads' shader (`lit2d::module`): `lit.wgsl`, what reads
/// the shadowed lights' maps in a program with `shadows2d` (`shadows2d.wgsl`, else
/// `unshadowed.wgsl`), what reads a normal map in a program with `normals2d`
/// (`normals2d.wgsl`, nothing without), and in a program with `pixel` the pixel-perfect
/// world's lit twin (`lit_pixel.wgsl`, and `normals2d_pixel.wgsl` with normal maps).
#[cfg(all(feature = "lights2d", not(feature = "pixel")))]
pub(crate) const LIT_WGSL: &str =
    shipped::shipped!(concat!(include_str!("lit.wgsl"), shadows_wgsl!(), normals_wgsl!()));
#[cfg(all(feature = "lights2d", feature = "pixel"))]
pub(crate) const LIT_WGSL: &str = shipped::shipped!(concat!(
    include_str!("lit.wgsl"),
    shadows_wgsl!(),
    normals_wgsl!(),
    include_str!("lit_pixel.wgsl"),
    normals_wgsl!(pixel)
));

#[cfg(feature = "lights2d")]
mod lights;
#[cfg(feature = "lights2d")]
pub(crate) use lights::LIT;
