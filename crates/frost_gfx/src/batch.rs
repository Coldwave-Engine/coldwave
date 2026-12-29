//! The plain data a draw takes: colours, quads and the camera, plus how they are packed
//! into bytes for the device. Nothing here touches the graphics backend.

pub(crate) use crate::view3::VIEW_BYTES;
pub use crate::view3::{
    Before, LightShadow, PointLight, Shadow, ShadowFace, SkyView, SpotShadow, View3, ATLAS_FACES, ATLAS_SIDE,
    CASCADES, LIGHTS, MORE_LIGHTS, MOST_LIGHTS, SHADOW_SIDE, SPOT_SHADOW_SIDE,
};

/// How an image is sampled when it is drawn larger or smaller than its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Filter {
    /// Each pixel on screen takes the colour of the nearest image pixel: hard edges, for
    /// pixel art.
    #[default]
    Nearest,
    /// Each pixel on screen blends the four nearest image pixels: soft edges.
    Linear,
}

/// An sRGB colour with straight (not premultiplied) alpha, one byte per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Opacity: 255 covers what is behind, 0 leaves it untouched.
    pub a: u8,
}

impl Color {
    /// An opaque colour from `0xRRGGBB`, the way colours are written in CSS.
    pub const fn rgb(hex: u32) -> Self {
        Self { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8, a: 255 }
    }
}

/// One rectangle: a flat colour, or a part of an image multiplied by that colour. Quads
/// are drawn in slice order, so a later quad covers an earlier one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    /// Centre, x, in camera units.
    pub x: f32,
    /// Centre, y, in camera units.
    pub y: f32,
    /// Width, in camera units.
    pub w: f32,
    /// Height, in camera units.
    pub h: f32,
    /// Turn around the centre, in radians, from the x axis towards the y axis.
    pub rotation: f32,
    /// Fill colour. With an image, every pixel of the image is multiplied by it, so
    /// white leaves the image as it is.
    pub color: Color,
    /// Which of the images given to the draw fills the quad, by position in that slice.
    /// `None`, or a position past its end, is a flat colour.
    pub image: Option<u32>,
    /// The part of the image that fills the quad, as fractions of its size: left, top,
    /// right, bottom, with 0, 0 the image's top-left corner. The top lands on the quad's
    /// +y edge, which is up for a camera whose `top` is greater than its `bottom`. Give
    /// left greater than right to mirror the image. Ignored without an image.
    pub uv: [f32; 4],
    /// How much the quad is added to what is behind it instead of covering it: 0 covers
    /// by its alpha, the usual way; 1 adds its light and hides nothing, for glows, fire
    /// and sparks. Between the two is a mix; outside them is the nearer end.
    pub add: f32,
    /// Whether the image repeats where `uv` runs past it, instead of its edge being
    /// stretched: a scrolling belt, a tiled floor.
    pub wrap: bool,
    /// Whether it is drawn as at the frame's own pixels (a pixel-perfect game's world,
    /// [`crate::Raster::pixel`]): each pixel of the target shows what the middle of the
    /// frame pixel it is in shows. A shape is drawn as ever. Only in a program with the
    /// `pixel` feature.
    #[cfg(feature = "pixel")]
    pub pixel: bool,
    /// On a lit layer: a bit for each light that reaches it (`lit.wgsl`). None: drawn as ever.
    #[cfg(feature = "lights2d")]
    pub lights: Option<u32>,
    /// A lit quad's normal map, its mirrors and its turn (`lit2d::normals::word`); 0: none.
    #[cfg(feature = "normals2d")]
    pub normal: u32,
    /// A shape drawn inside the rectangle in place of filling it: a ring, a disc or a
    /// line, its edges smoothed by the shader. `None` fills it. A shape has no image,
    /// but a [`ShapeKind::Field`], whose edge is in its image.
    pub shape: Option<Shape>,
    /// The material it is drawn through, in a graph that draws its materials on sprites
    /// ([`crate::graph::Graph::sprites`]): its place among the graph's materials plus one,
    /// and its numbers, by their place in [`Batch::numbers`]. 0: none, drawn as ever. A
    /// quad with one is drawn as a plain quad is placed, as no shape, unlit and pixel for
    /// pixel as at the target's (never the pixel-perfect pipeline's), in no mask.
    pub material: u8,
    /// Where its material's eight numbers are in [`Batch::numbers`].
    pub numbers: u32,
}
/// What a shape is: the ellipse the quad's rectangle holds, filled or as a band, a line
/// along the rectangle's width, a glyph's field, or a box with rounded corners and its shadows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    /// A band inside the ellipse's edge, `width` thick.
    Ring,
    /// The whole ellipse.
    Disc,
    /// A line from the rectangle's left edge to its right, through its middle, `width` thick.
    Line,
    /// The shape the quad's image holds as a distance field: its alpha is 0.5 on the
    /// shape's edge, more inside and less outside, reaching 0 and 1 `to` pixels of the
    /// image away. The edge is drawn `width` of those pixels further out and `from` of
    /// them soft (0: as sharp as the frame's pixels). A glyph kept so is sharp at any
    /// size, and is its own outline (a `width`) and its own glow (a `from`).
    Field,
    /// The rectangle with its corners rounded by [`Shape::corners`], filled with the quad's
    /// colour (times its image, when it has one) or a gradient, with a border `width`
    /// thick inside its edge in `paint[0]`. A gradient runs along the direction `from`,
    /// `to` (a unit vector in the quad's units, worked out once by the caller so that no
    /// device rounds a sine of its own) from the quad's colour to `paint[1]`, through
    /// `paint[2]` at its middle when `dash` is 3; `dash` 2 is two colours, 0 none.
    Box,
    /// The soft shadow of a box under it, or its glow: the quad's colour, as much as a
    /// box of [`Shape::corners`] would cover after a blur `width` across (a Gaussian's
    /// two sigmas, as CSS's `box-shadow` blur) and grown by `from` on every side. That box
    /// is the quad's rectangle less `to` on every side; it is [`Shape::offset`] from the
    /// box that casts it, and is not drawn where that box is.
    Shadow,
    /// The shadow a box's edge casts inside it: drawn over the box, inside it less a border
    /// `to` thick, where a box of its own size less `from` on every side, moved by
    /// [`Shape::offset`] and blurred by `width`, does not reach.
    Inset,
    /// A triangle of the quad's picture (a 2D skin's, bent by its bones): the quad's colour
    /// times its image, as a quad's, inside three corners of its own. Its corners and their
    /// places on the picture are two rows of [`Batch::numbers`] from [`Quad::numbers`]:
    /// each corner's x and y from the rectangle's middle as parts of its width and height
    /// (from -0.5 to 0.5), then each one's place on the picture as [`Quad::uv`] says it
    /// (`triangle.rs`). The quad's rectangle holds the three; its other fields are unused.
    Triangle,
}

/// A shape inside a quad's rectangle, in the quad's own units (after any scale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// What it is.
    pub kind: ShapeKind,
    /// How thick a ring's band, a line or a box's border is; a shadow's blur. A field's
    /// three numbers: [`ShapeKind::Field`].
    pub width: f32,
    /// The part of a ring or a disc drawn, as an angle from `from` to `to`, in radians,
    /// anticlockwise from the rectangle's +x: a whole turn or more is all of it. A disc
    /// cut so is a wedge, a ring an arc. A line ignores both. A box's and a shadow's:
    /// see their kinds.
    pub from: f32,
    /// See `from`.
    pub to: f32,
    /// Dashes of this length with gaps as long, along a line or round a ring; 0 is one
    /// unbroken stroke.
    pub dash: f32,
    /// A box's corners' radii, and a shadow's box's: top-left, top-right, bottom-right and
    /// bottom-left, the top being the quad's +y edge. Two that meet on a side should not
    /// reach past it.
    pub corners: [f32; 4],
    /// A box's border colour, its gradient's last colour and its middle one.
    pub paint: [Color; 3],
    /// How far a shadow is from the box that casts it: its middle less the box's.
    pub offset: [f32; 2],
    /// A box's gradient round a point in place of along a line: the point from the box's
    /// middle, x and y in the quad's units, and the radius at which it reaches its last
    /// colour. None: along `from`, `to`.
    pub radial: Option<[f32; 3]>,
    /// A box that shows what is behind it, blurred, under its fill (frosted glass: the
    /// backdrop of [`crate::graph::Graph::glassed`]), its colours this many times as
    /// saturated; 0: none. Where no backdrop is drawn it is its fill alone.
    pub glass: f32,
}

impl Shape {
    /// A shape of the four kinds that have no corners, paint or offset.
    pub const fn plain(kind: ShapeKind, width: f32, from: f32, to: f32, dash: f32) -> Self {
        let clear = Color { r: 0, g: 0, b: 0, a: 0 };
        let corners = [0.0; 4];
        Self {
            kind,
            width,
            from,
            to,
            dash,
            corners,
            paint: [clear; 3],
            offset: [0.0; 2],
            radial: None,
            glass: 0.0,
        }
    }
}

impl Quad {
    /// `uv` for the whole image.
    pub const WHOLE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

    /// An upright rectangle of one flat colour, centred on `x`, `y`.
    pub const fn flat(x: f32, y: f32, w: f32, h: f32, color: Color) -> Self {
        Self {
            x,
            y,
            w,
            h,
            rotation: 0.0,
            color,
            image: None,
            uv: Self::WHOLE,
            add: 0.0,
            wrap: false,
            #[cfg(feature = "pixel")]
            pixel: false,
            #[cfg(feature = "lights2d")]
            lights: None,
            #[cfg(feature = "normals2d")]
            normal: 0,
            shape: None,
            material: 0,
            numbers: 0,
        }
    }
}
/// An orthographic camera: the rectangle of the world that fills the target. The units
/// are whatever the quads use. A rectangle with no width or no height draws nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// The x that lands on the target's left edge.
    pub left: f32,
    /// The x that lands on the target's right edge.
    pub right: f32,
    /// The y that lands on the target's bottom edge.
    pub bottom: f32,
    /// The y that lands on the target's top edge.
    pub top: f32,
}
impl Camera {
    /// The whole pixels of a target `size` pixels that a rectangle of camera units (left,
    /// bottom, right, top) covers: x and y of its top-left corner, its width and its
    /// height, each edge on the pixel edge nearest it and kept inside the target.
    pub(crate) fn pixels_of(
        self,
        [left, bottom, right, top]: [f32; 4],
        (width, height): (u32, u32),
    ) -> [u32; 4] {
        let across = |x: f32, pixels: u32| {
            let at = ((x - self.left) / (self.right - self.left) * pixels as f32).round();
            at.clamp(0.0, pixels as f32) as u32
        };
        let down = |y: f32, pixels: u32| {
            let at = ((self.top - y) / (self.top - self.bottom) * pixels as f32).round();
            at.clamp(0.0, pixels as f32) as u32
        };
        let (x0, x1) = (across(left, width), across(right, width));
        let (y0, y1) = (down(top, height), down(bottom, height));
        let (x, y) = (x0.min(x1), y0.min(y1));
        [x, y, x0.max(x1) - x, y0.max(y1) - y]
    }

    /// Pixel units: the origin is the top-left corner and y grows downwards.
    pub const fn pixels(width: f32, height: f32) -> Self {
        Self { left: 0.0, right: width, bottom: height, top: 0.0 }
    }

    /// The scale and offset that take camera units to clip space, as the shader's
    /// uniform: `clip = position * scale + offset`.
    pub(crate) fn uniform(self) -> [u8; 16] {
        let (width, height) = (self.right - self.left, self.top - self.bottom);
        let values = [
            2.0 / width,
            2.0 / height,
            -(self.right + self.left) / width,
            -(self.top + self.bottom) / height,
        ];
        let mut bytes = [0; 16];
        for (chunk, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            *chunk = value.to_le_bytes();
        }
        bytes
    }
}

/// What a frame draws: its quads, where each layer of them begins, and how they are
/// seen. The frame graph's passes each draw the quads of the layers they name.
#[derive(Clone, Debug)]
pub struct Batch<'a> {
    /// The colour the frame, and every target a pass draws layers into first, is
    /// cleared to.
    pub clear: Color,
    /// The rectangle of the world the frame shows.
    pub camera: Camera,
    /// Every quad, lowest layer first, in the order they are drawn.
    pub quads: &'a [Quad],
    /// Where each layer's quads begin, lowest layer first: the layer, and the position
    /// of its first quad. Empty: every quad is on layer 0.
    pub layers: &'a [(i32, u32)],
    /// Runs of quads drawn only inside a rectangle of the camera's units, in order and
    /// apart: the first quad, the quad past the last, the rectangle's left, bottom,
    /// right and top, and the radius of its corners. Quads in none are drawn whole. A
    /// scroll view's: each is drawn with a scissor of the target's whole pixels, the same
    /// on every device; with a radius above 0 its quads are drawn as shapes, each cut by
    /// the rounded corners as a [`ShapeKind::Box`]'s edge is drawn.
    pub clips: &'a [(u32, u32, [f32; 4], f32)],
    /// Runs of quads drawn only where masks cut ([`crate::Masks`]); none by default. Only
    /// in a program with the `masks` feature.
    #[cfg(feature = "masks")]
    pub masks: crate::Masks<'a>,
    /// The first of the quads drawn over everything, last, into the frame: the bars a
    /// frame has beside it in a target of another shape. `quads.len()` when there are
    /// none.
    pub over: u32,
    /// The meshes a pass that draws meshes draws, a run of one mesh after another.
    pub meshes: &'a [MeshDraw],
    /// How many of the last of `meshes` are a 3D game's specks: drawn after the others,
    /// their light added to what is behind them and that covered by their alpha (0 covers
    /// nothing), faded by their opacity (`look[3]`), tested against depth and not writing
    /// it, and left out of the sun's shadow map.
    pub specks: u32,
    /// Numbers a pass is drawn with this frame instead of its own: its name, threshold
    /// and strength, then the eight more an effect reads by `numbers()` (a `Pass`'s `p0..p7`).
    pub tuned: &'a [(&'a str, [f32; 10])],
    /// The passes that rest this frame, by name (a `Pass`'s `on`): of those that can
    /// ([`crate::graph::Work::rests`]), nothing is drawn and what they write first is cleared.
    pub resting: &'a [&'a str],
    /// How the meshes are seen and lit.
    pub view: View3,
    /// The joints skinned meshes are bent by this frame ([`MeshDraw::skin`]): three
    /// numbers of four a joint, the rows of the 3 by 4 matrix that takes a corner of the
    /// mesh to where the joint has it. At most [`crate::MOST_JOINTS`]: more are refused.
    pub joints: &'a [[f32; 4]],
    /// What the frame's grown draws are placed by ([`crate::Cover`]). Empty: none.
    pub cover: crate::Cover<'a>,
    /// Which faces of the shadow atlas each of `meshes` casts into, one bit a face (bit 0
    /// the first of [`View3::faces`]): a mesh is drawn into a face only where its bounds
    /// meet that face's view. Empty: every mesh into every face.
    pub atlas_casts: &'a [u16],
    /// Stable (thing, part) identities, independent of mesh, material and draw order.
    /// Empty: positional identities for callers without a persistent world.
    pub instance_ids: &'a [(u32, u32)],
    /// Conservative world-space balls (x, y, z, radius); negative radius means unknown.
    /// Empty: no frustum rejection. The device selects the GPU or CPU implementation.
    pub bounds: &'a [[f32; 4]],
    /// Per-instance visibility: atlas faces in bits 0..15, camera in bit 16, the sun's map
    /// (or its nearest cascade) in bit 17, the spot in bit 18 and the sun's cascades past
    /// the nearest in bits 19 to 21. Empty: all instances visible.
    pub visibility: &'a [u32],
    /// A view model's draws ([`View3::held`]): drawn last in each pass that draws meshes,
    /// with their own clip and instances, in no shadow map, prepass of the world's or
    /// ambient occlusion. Empty: none.
    pub held: &'a [MeshDraw],
    /// The frame's 2D lights, which a lit quad's [`Quad::lights`] names by place, and the
    /// shadowed ones' maps, a row each, which a light's [`Light2d::shadow`](crate::Light2d) names.
    #[cfg(feature = "lights2d")]
    pub lights: (&'a [crate::Light2d], &'a [crate::lit2d::shadows::Map]),
    /// The eight numbers of each quad's material ([`Quad::numbers`]), read with the clock
    /// (`View3::clock`) and the materials' own pictures (`View3::pictures`). Empty: none.
    pub numbers: &'a [[f32; 8]],
}
/// A mesh as it is put on the device: its corners, each with a normal and a colour, and
/// its triangles, three corners each, counted anticlockwise as they face the viewer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    /// Each corner's place.
    pub positions: Vec<[f32; 3]>,
    /// Each corner's normal, one long.
    pub normals: Vec<[f32; 3]>,
    /// Each corner's colour, as sRGB bytes.
    pub colors: Vec<[u8; 4]>,
    /// Each corner's place in its pictures: u right, v down. None: 0, 0.
    pub uvs: Vec<[f32; 2]>,
    /// Each corner's second place (a model's TEXCOORD_1), which a material reads as `uv2`:
    /// a picture laid once over a whole model whose first uvs tile. Empty: the first.
    pub uv2s: Vec<[f32; 2]>,
    /// Each corner's tangent (along u) and which way its bitangent goes (1 or -1); a `w`
    /// of 0, or none, is no tangent, and the normal picture is not read there.
    pub tangents: Vec<[f32; 4]>,
    /// Three corners a triangle.
    pub indices: Vec<u32>,
    /// Each corner's four joints, by their place among those a thing drawn with it is bent
    /// by ([`MeshDraw::skin`]), and how much each moves it; empty: none moves a corner.
    pub joints: Vec<[u32; 4]>,
    /// See `joints`.
    pub weights: Vec<[f32; 4]>,
    /// Four joints more and their weights, for a mesh with a corner more than four move: by
    /// corner, those past its end having none. Empty for every other mesh.
    pub more: Vec<([u32; 4], [f32; 4])>,
    /// How the shapes of a posed body move its corners, before its joints do (`shapes.rs`).
    pub shapes: Vec<crate::ShapeMoves>,
    /// Each corner whose smoothed normal is not its own, and that normal (one long): what
    /// an outline's hull is pushed out along (`outlines.rs`). Every other corner is pushed
    /// out along its own normal.
    pub seams: Vec<(u32, [f32; 3])>,
}
/// One mesh placed in the world: which of the meshes given to the draw, where (the first
/// three rows of the matrix that places it), and a colour its own is multiplied by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshDraw {
    /// Its place in the slice of meshes the frame is drawn with.
    pub mesh: u32,
    /// The rows of a 3 by 4 matrix from the mesh's own frame to the world.
    pub rows: [[f32; 4]; 3],
    /// What its colours are multiplied by.
    pub color: Color,
    /// Its material: 0 for none, else the graph's material at one less.
    pub material: u32,
    /// Its own four numbers, which its material's functions read as `thing`.
    pub own: [f32; 4],
    /// Its own look over its model's paint: roughness and metal (below 0: the model's),
    /// how it is blended (whole (-1), as the model says (0), [`MeshDraw::BLEND`],
    /// [`MeshDraw::ADD`] or [`MeshDraw::PREMULTIPLIED`], each plus
    /// [`MeshDraw::WRITES_DEPTH`] or not), and how much of it covers what
    /// is behind it (1 whole). [`MeshDraw::MODEL_S`]: all the model's.
    pub look: [f32; 4],
    /// Light of its own, added whatever lights it: red, green and blue in linear light
    /// (its `Emission`'s colour times its strength, and its parents'), then 0.
    pub emission: [f32; 4],
    /// For a tiled mesh, the one tile drawn and the passes that draw it; None: the whole mesh, in every pass.
    pub tile: Option<crate::Tile>,
    /// Bent by its corners' joints: the first of its joints among the frame's
    /// ([`Batch::joints`], three a joint) plus one; 0, where its mesh has its corners.
    pub skin: u32,
    /// Seen through a screen door (`shaders/screen.wgsl`), in the picture alone: 0 whole;
    /// above 0 the part of its pixels the door keeps, those of the pattern below it; below 0
    /// the others (a level of detail fading in as another fades out). Shadows and the
    /// distance pass draw it whole.
    pub dither: f32,
    /// Its outline (`outlines.rs`): how wide, in units of the frame, then its colour,
    /// sRGB from 0 to 1. A width of 0 ([`MeshDraw::NO_OUTLINE`]) is none. Drawn only where
    /// the thing is whole: not see-through, not faded, not masked. Fur has none: its first
    /// is how much of it a `distance` pass draws, from 0 (none) to 1. Nor has what is
    /// see-through ([`MeshDraw::BLEND`] and the two after it): its first two are the
    /// nearest and the farthest it is drawn at, in metres ahead of the eye (a farthest of
    /// 0: all of it), for a thing drawn in pieces before and after another.
    pub outline: [f32; 4],
    /// Added to each of its corners' uv before its pictures are read (`Mesh.u` and `Mesh.v`):
    /// a face moved to another cell of its sheet, a belt scrolled. 0, 0: as the model has them.
    pub uv: [f32; 2],
    /// Seen from outside alone, as a scatter's places are: its faces turned away from the
    /// eye are put a little farther (`mesh_vertex`), so where they meet those turned to it,
    /// at its outline, a pixel whose middle both cover shows the face turned to the eye on
    /// every backend. Without it the two depths there differ in their last bits, each
    /// backend rounding its own way, and the nearer is a toss.
    pub solid: bool,
    /// Its mesh's corners are far places, not points of a model ([`crate::impostor`],
    /// `shaders/impostor.wgsl`), drawn by pipelines of their own: each is a square with its
    /// model's pictures. Its `uv` and `emission` may have each place choose itself on the
    /// device, by its size in the picture ([`crate::impostor::Asked`]).
    pub impostors: bool,
}

impl MeshDraw {
    /// No outline.
    pub const NO_OUTLINE: [f32; 4] = [0.0; 4];
    /// A look that is all the model's own.
    pub const MODEL_S: [f32; 4] = [-1.0, -1.0, 0.0, 1.0];
    /// In `look[2]`: see-through by its alpha, over what is behind it.
    pub const BLEND: f32 = 1.0;
    /// In `look[2]`: its light, times its alpha, added to what is behind it, which stays
    /// whole: a beam, a flame. It casts no shadow and leaves no ambient occlusion.
    pub const ADD: f32 = 2.0;
    /// In `look[2]`: over what is behind it by its alpha, its colour taken as already
    /// multiplied by that alpha (an alpha of 0 adds its colour).
    pub const PREMULTIPLIED: f32 = 3.0;

    /// Added to a see-through `look[2]`: it writes depth as a whole thing does, so it hides
    /// what is behind it from see-through things drawn after it. Without it a see-through
    /// thing tests depth and writes none.
    pub const WRITES_DEPTH: f32 = 8.0;

    /// How it is blended, without whether it writes depth.
    fn how(&self) -> f32 {
        if self.look[2] > 7.5 {
            self.look[2] - Self::WRITES_DEPTH
        } else {
            self.look[2]
        }
    }

    /// Whether its light is added to what is behind it ([`MeshDraw::ADD`]).
    pub(crate) fn adds(&self) -> bool {
        self.how() > 1.5 && self.how() < 2.5
    }

    /// Whether it is see-through by its own say and writes no depth.
    pub fn over(&self) -> bool {
        self.look[2] > 0.5 && self.look[2] < 7.5
    }

    /// Whether it is fur a `distance` pass draws.
    pub(crate) fn ahead(&self) -> bool {
        crate::stage::fur(self.material) && self.outline[0] > 0.0
    }

    /// Whether it is drawn with an outline: one is asked for, and it is whole.
    pub(crate) fn outlined(&self) -> bool {
        self.outline[0] > 0.0 && self.look[2] <= 0.5 && self.look[3] >= 1.0 && self.tile.is_none()
    }
}

/// Bytes one corner of a mesh takes: place, normal, colour, its two uvs, tangent.
pub(crate) const CORNER_BYTES: u64 = 60;
/// Bytes one placed mesh takes in the instance buffer: three rows, a colour, its own four
/// numbers, its own look, its emission, a tile's place (for a mesh that is not a tile, its
/// outline), its skin and what its uv is moved by.
pub(crate) const MESH_INSTANCE_BYTES: usize = 128;

impl MeshData {
    /// The corners packed as the mesh pipeline reads them.
    pub(crate) fn corners(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.corners_into(&mut out);
        out
    }

    /// [`MeshData::corners`] into `out`, in place of what it held: what a rewrite packs into
    /// the same list each time.
    pub(crate) fn corners_into(&self, out: &mut Vec<u8>) {
        const WIDE: usize = CORNER_BYTES as usize;
        out.clear();
        out.resize(self.positions.len() * WIDE, 0);
        for (at, (p, corner)) in self.positions.iter().zip(out.as_chunks_mut::<WIDE>().0).enumerate() {
            let n = self.normals.get(at).copied().unwrap_or([0.0, 1.0, 0.0]);
            let uv = self.uvs.get(at).copied().unwrap_or([0.0; 2]);
            let uv2 = self.uv2s.get(at).copied().unwrap_or(uv);
            let tangent = self.tangents.get(at).copied().unwrap_or([0.0; 4]);
            let (before, after) = corner.split_at_mut(24);
            for (bytes, value) in before.as_chunks_mut::<4>().0.iter_mut().zip(p.iter().chain(&n)) {
                *bytes = value.to_le_bytes();
            }
            let (color, after) = after.split_at_mut(4);
            color.copy_from_slice(&self.colors.get(at).copied().unwrap_or([255; 4]));
            for (bytes, value) in
                after.as_chunks_mut::<4>().0.iter_mut().zip(uv.iter().chain(&uv2).chain(&tangent))
            {
                *bytes = value.to_le_bytes();
            }
        }
    }

    /// Its triangles' corners as the device reads them, into `out` in place of what it held.
    pub(crate) fn indices_into(&self, out: &mut Vec<u8>) {
        out.clear();
        out.extend(self.indices.iter().flat_map(|index| index.to_le_bytes()));
    }

    /// Each corner's smoothed normal packed into `out` as an outline's hull reads it: its
    /// own normal, or its seam's.
    pub(crate) fn smoothed_into(&self, out: &mut Vec<u8>) {
        out.clear();
        for at in 0..self.positions.len() {
            let n = self.normals.get(at).copied().unwrap_or([0.0, 1.0, 0.0]);
            out.extend(n.iter().flat_map(|value| value.to_le_bytes()));
        }
        for (at, normal) in &self.seams {
            let at = *at as usize * 12;
            if let Some(corner) = out.get_mut(at..at + 12) {
                for (bytes, value) in corner.as_chunks_mut::<4>().0.iter_mut().zip(normal) {
                    *bytes = value.to_le_bytes();
                }
            }
        }
    }
}

/// Checks a mesh before it is put on a device: triangles whole, every corner they name
/// one it has.
pub(crate) fn check_mesh(data: &MeshData) -> Result<(), crate::GfxError> {
    let corners = data.positions.len();
    let refused = |reason: String| Err(crate::GfxError::Graph { reason });
    if data.indices.is_empty() || !data.indices.len().is_multiple_of(3) {
        let named = data.indices.len();
        return refused(format!(
            "a mesh's triangles name {named} corners, which is not a whole number of triangles"
        ));
    }
    match data.indices.iter().find(|index| **index as usize >= corners) {
        Some(index) => refused(format!("a mesh's triangle names corner {index}, and it has {corners}")),
        None => Ok(()),
    }
}

/// Checks a rewrite of a mesh of `levels` levels whose first level's tiles are `tile`
/// bytes (0: a plain mesh) with `data`: a plain mesh's, whole, with no joints.
pub(crate) fn check_rewrite(data: &MeshData, levels: usize, tile: u64) -> Result<(), crate::GfxError> {
    check_mesh(data)?;
    if levels != 1 || tile != 0 || !data.joints.is_empty() {
        return Err(crate::GfxError::Graph {
            reason: "only a plain mesh, with no tiles and no joints, is rewritten in place".to_owned(),
        });
    }
    Ok(())
}

/// Packs placed meshes as instance data, replacing what was in `out`; `moved` is each one's
/// word of where it was (`run/moves.rs`; none past its end).
pub(crate) fn pack_meshes(draws: &[MeshDraw], moved: &[u32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(draws.len() * MESH_INSTANCE_BYTES);
    for (at, draw) in draws.iter().enumerate() {
        out.extend_from_slice(&pack_mesh(draw, moved.get(at).copied().unwrap_or(0)));
    }
}

/// One placed mesh as the device reads it: what [`pack_meshes`] writes for each.
pub(crate) fn pack_mesh(draw: &MeshDraw, moved: u32) -> [u8; MESH_INSTANCE_BYTES] {
    let mut words = [0u32; MESH_INSTANCE_BYTES / 4];
    let [a, b, c] = &draw.rows;
    let tile = draw.tile.map_or(draw.outline, |tile| tile.place);
    let color = draw.color;
    words[..4].copy_from_slice(&a.map(f32::to_bits));
    words[4..8].copy_from_slice(&b.map(f32::to_bits));
    words[8..12].copy_from_slice(&c.map(f32::to_bits));
    words[12] = u32::from_le_bytes([color.r, color.g, color.b, color.a]);
    words[13..17].copy_from_slice(&draw.own.map(f32::to_bits));
    words[17..21].copy_from_slice(&draw.look.map(f32::to_bits));
    words[21..24].copy_from_slice(&[0, 1, 2].map(|at| draw.emission[at].to_bits()));
    words[24] = draw.dither.to_bits();
    words[25..29].copy_from_slice(&tile.map(f32::to_bits));
    // Its joints in the low bits ([`crate::skin::SKIN_BITS`]), what says where it was over
    // them (`run/moves.rs`; of a part with no joints, in all of them), and solid in the top one.
    words[29] = draw.skin | moved | u32::from(draw.solid) << 31;
    words[30..32].copy_from_slice(&draw.uv.map(f32::to_bits));
    let mut bytes = [0; MESH_INSTANCE_BYTES];
    for (bytes, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    bytes
}

impl<'a> Batch<'a> {
    /// Quads on one layer and no bars: what a caller that does not sort by layer draws.
    pub fn new(clear: Color, camera: Camera, quads: &'a [Quad]) -> Self {
        Self {
            clear,
            camera,
            quads,
            layers: &[],
            clips: &[],
            #[cfg(feature = "masks")]
            masks: Default::default(),
            over: quads.len() as u32,
            meshes: &[],
            specks: 0,
            tuned: &[],
            resting: &[],
            view: View3::default(),
            joints: &[],
            cover: crate::Cover::default(),
            atlas_casts: &[],
            instance_ids: &[],
            visibility: &[],
            held: &[],
            #[cfg(feature = "lights2d")]
            lights: (&[], &[]),
            bounds: &[],
            numbers: &[],
        }
    }
    /// The quads of the layers from `from` to `to`, both included: where they start and
    /// where they end, before the bars.
    pub(crate) fn layers_of(&self, from: i32, to: i32) -> (usize, usize) {
        let over = (self.over as usize).min(self.quads.len());
        if self.layers.is_empty() {
            return if (from..=to).contains(&0) { (0, over) } else { (over, over) };
        }
        let at = |past: &dyn Fn(i32) -> bool| {
            let found = self.layers.iter().find(|(layer, _)| past(*layer));
            found.map_or(over, |(_, first)| (*first as usize).min(over))
        };
        let start = at(&|layer| layer >= from);
        (start, at(&|layer| layer > to).max(start))
    }
}
/// A pass's own numbers as [`Batch::tuned`] gives them: its threshold and strength, and the
/// eight more at 0.
pub(crate) const fn own(threshold: f32, strength: f32) -> [f32; 10] {
    [threshold, strength, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
}

/// Bytes one quad takes in the instance buffer. Matches the layout in `gfx.rs` and in
/// `browser.c`: the last four are its picture's place on its shelf (`shelf::word`).
pub(crate) const INSTANCE_BYTES: usize = 48;

/// How much a quad is grown on every side, in its units, when it is drawn: a box and a
/// shadow by `margin` (a pixel of the frame), so that the half pixel of their smoothed
/// edge that lies outside them is drawn too. The shader takes it off again.
fn grown(quad: &Quad, margin: f32) -> f32 {
    match quad.shape.map(|shape| shape.kind) {
        Some(ShapeKind::Box | ShapeKind::Shadow) => margin,
        _ => 0.0,
    }
}

/// Packs quads into `out` as instance data, replacing what was there; `margin` is a pixel
/// of the frame in the quads' units ([`grown`]), `words` each picture's place on its shelf.
pub(crate) fn pack(quads: &[Quad], margin: f32, words: &[u32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(quads.len() * INSTANCE_BYTES);
    for quad in quads {
        packed(quad, margin, words, out);
    }
}

/// One quad of [`pack`], appended to `out`. Inlined into `pack`'s loop: out of line, the
/// call a quad cost a still frame of 20,000 sprites 215 instructions a sprite where 203
/// inlined (`demos/sprites`, its `still` variant).
#[inline]
pub(crate) fn packed(quad: &Quad, margin: f32, words: &[u32], out: &mut Vec<u8>) {
    let grow = grown(quad, margin);
    let (w, h) = (quad.w + (2.0 * grow).copysign(quad.w), quad.h + (2.0 * grow).copysign(quad.h));
    // Its picture keeps its place: the part shown reaches as far past it.
    let [left, top, right, bottom] = quad.uv;
    let (u, v) =
        ((right - left) * grow / quad.w.abs().max(1e-6), (bottom - top) * grow / quad.h.abs().max(1e-6));
    let uv = if grow > 0.0 { [left - u, top - v, right + u, bottom + v] } else { quad.uv };
    // Made whole and then put on the end at once: one copy for each quad, not eleven.
    let color = [quad.color.r, quad.color.g, quad.color.b, quad.color.a];
    let (place, words) = (words, [quad.x, quad.y, w, h, quad.rotation].map(f32::to_bits).into_iter());
    let word = quad.image.and_then(|at| place.get(at as usize)).copied().unwrap_or(0);
    let words = words
        .chain([u32::from_le_bytes(color)])
        .chain(uv.map(f32::to_bits))
        .chain([quad.add.to_bits(), word]);
    let mut instance = [0u8; INSTANCE_BYTES];
    for (bytes, word) in instance.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *bytes = word.to_le_bytes();
    }
    #[cfg(feature = "lights2d")]
    crate::lights::word(quad, &mut instance);
    #[cfg(feature = "normals2d")]
    crate::lit2d::normals::instance(quad, &mut instance);
    out.extend_from_slice(&instance);
}
/// Set in a run's image number when the image repeats ([`Quad::wrap`]).
pub(crate) const WRAPPED: u32 = 1 << 31;

/// Where a run's image number holds the material its quads are drawn through
/// ([`Quad::material`]): 0 for none, else the material's place plus one.
pub(crate) const MATERIAL_SHIFT: u32 = 22;
/// The bits of [`MATERIAL_SHIFT`]'s number: up to fifteen, past the [`crate::graph::MATERIALS`] a graph has.
pub(crate) const MATERIAL_BITS: u32 = 15 << MATERIAL_SHIFT;

/// The run of quads that are shapes: they are drawn with the shapes' pipeline.
pub(crate) const SHAPES: u32 = u32::MAX;

/// Set in a run's image number when its quads are [`ShapeKind::Field`]s of that image:
/// the shapes' pipeline, with the image bound.
pub(crate) const FIELD: u32 = 1 << 30;

/// Whether a kind of pipeline draws quads: the quads', the shapes', and their pixel and masked twins.
#[cfg(feature = "wgpu")]
pub(crate) fn of_quads(kind: &crate::graph::PipelineKind) -> bool {
    use crate::graph::PipelineKind;
    match kind {
        PipelineKind::Quads(_) | PipelineKind::Shapes(_) | PipelineKind::Mixed(_) => true,
        #[cfg(feature = "pixel")]
        PipelineKind::Pixel(_) => true,
        #[cfg(feature = "masks")]
        PipelineKind::Masked(..) => true,
        #[cfg(feature = "lights2d")]
        PipelineKind::Lit(..) => true,
        _ => false,
    }
}
/// Which of the quads' pipelines a kind of [`of_quads`] is: 0 the quads', 1 the shapes', 2
/// the pixel one (the `pixel` feature's), 3 the quads' twin that mixes shelves; and above 16,
/// how it meets a mask's stencil (`browser_mask.h`, the `masks` feature's): 1 tested, 2
/// cutting, 3 taking the cut away.
pub(crate) fn quads_kind(kind: &crate::graph::PipelineKind) -> u32 {
    use crate::graph::PipelineKind;
    match kind {
        PipelineKind::Shapes(_) => 1,
        PipelineKind::Mixed(_) => 3,
        #[cfg(feature = "masks")]
        PipelineKind::Masked(_, 7) => 3 | 1 << 4,
        #[cfg(feature = "pixel")]
        PipelineKind::Pixel(_) => 2,
        #[cfg(feature = "masks")]
        PipelineKind::Masked(_, which @ 0..=2) => which | 1 << 4,
        #[cfg(feature = "masks")]
        PipelineKind::Masked(_, cut @ 3..=4) => (cut - 1) << 4,
        #[cfg(feature = "masks")]
        PipelineKind::Masked(_, cut) => 2 | (cut - 3) << 4,
        #[cfg(feature = "lights2d")]
        PipelineKind::Lit(_, pixel) => 4 + u32::from(*pixel),
        _ => 0,
    }
}
/// Set in a run's image number when its quads are a pixel-perfect game's world
/// ([`Quad::pixel`]): the pixel pipeline, with the image bound.
pub(crate) const PIXEL: u32 = 1 << 28;

/// Bytes one quad's shape takes in the shapes' buffer: kind, width, from, to; dash, two
/// more numbers and a clip's radius; four corners; three colours; the clip's rectangle;
/// a box's fill beyond its colours (a radial gradient's middle and radius, or its glass).
/// Matches the layout in `gfx.rs` and in `browser.c`.
pub(crate) const SHAPE_BYTES: usize = 92;

/// The number the shader knows a shape's kind by.
fn kind_number(kind: ShapeKind) -> f32 {
    match kind {
        ShapeKind::Ring => 1.0,
        ShapeKind::Disc => 2.0,
        ShapeKind::Line => 3.0,
        ShapeKind::Field => 4.0,
        ShapeKind::Box => 5.0,
        ShapeKind::Shadow => 6.0,
        ShapeKind::Inset => 7.0,
        ShapeKind::Triangle => 8.0,
    }
}
/// Whether a quad is a box of glass ([`Shape::glass`]).
pub(crate) fn glassy(quad: &Quad) -> bool {
    quad.shape.is_some_and(|shape| shape.kind == ShapeKind::Box && shape.glass > 0.0)
}
/// The first picture of the shelf a quad's picture is on ([`crate::shelf::Seen`]): none
/// for a flat colour, a picture the draw was not given or one on no shelf.
fn shelved(quad: &Quad, firsts: &[u32]) -> Option<u32> {
    quad.image.and_then(|at| firsts.get(at as usize)).copied().filter(|at| *at != crate::shelf::NONE)
}

/// Packs every quad's shape into `out`, one for each quad whether it has one or not, so
/// a quad's place is the same in both buffers. A quad in one of `clips` whose corners are
/// rounded is a shape: a [`ShapeKind::Box`] when it has none of its own, and each carries
/// its clip. A box with glass is glass only among the quads `glassed`, those drawn over a
/// backdrop. Returns whether any quad is a shape: when none is, nothing need be written.
///
/// A quad with a material ([`Quad::material`]) has its eight numbers there instead, from
/// `numbers`, and then `clock`, the seconds of the step drawn (`sprite.wgsl`); a
/// [`ShapeKind::Triangle`] its corners, from `numbers` too (`triangle.rs`).
pub(crate) fn pack_shapes(
    quads: &[Quad],
    clips: &[(u32, u32, [f32; 4], f32)],
    (images, margin, glassed): (&[u32], f32, std::ops::Range<usize>),
    (numbers, clock): (&[[f32; 8]], f32),
    out: &mut Vec<u8>,
) -> bool {
    out.clear();
    let rounded = |(_, _, _, radius): &&(u32, u32, [f32; 4], f32)| *radius > 0.0;
    if quads.iter().all(|quad| quad.shape.is_none() && quad.material == 0)
        && !clips.iter().any(|clip| rounded(&clip))
    {
        return false;
    }
    out.reserve(quads.len() * SHAPE_BYTES);
    let mut clip = clips.iter().filter(rounded).peekable();
    for (at, quad) in quads.iter().enumerate() {
        let at = at as u32;
        while clip.next_if(|(_, past, _, _)| *past <= at).is_some() {}
        let held = clip.peek().filter(|(from, ..)| *from <= at).map(|(_, _, rect, radius)| (*rect, *radius));
        if quad.shape.is_some_and(|shape| shape.kind == ShapeKind::Triangle) {
            crate::triangle::pack(numbers, quad.numbers, held, out);
            continue;
        }
        if quad.material != 0 {
            let own = numbers.get(quad.numbers as usize).copied().unwrap_or_default();
            for value in own.into_iter().chain([clock]) {
                out.extend_from_slice(&value.to_le_bytes());
            }
            out.extend_from_slice(&[0; SHAPE_BYTES - 36]);
            continue;
        }
        let shape = match (quad.shape, held) {
            (Some(shape), _) => Some(shape),
            (None, Some(_)) => Some(Shape::plain(ShapeKind::Box, 0.0, 0.0, 0.0, 0.0)),
            (None, None) => None,
        };
        let Some(shape) = shape else {
            // A plain quad: kind 0, which `runs` may draw by the shapes' pipeline when flat.
            out.extend_from_slice(&[0; SHAPE_BYTES]);
            continue;
        };
        // The quad grown by `margin` ([`grown`]) is a box's or a shadow's less it; a plain
        // quad a clip makes a box is not grown.
        let grow = grown(quad, margin);
        let (to, more) = match shape.kind {
            ShapeKind::Box => (shape.to, [f32::from(u8::from(shelved(quad, images).is_some())), grow]),
            ShapeKind::Shadow => (shape.to + grow, shape.offset),
            ShapeKind::Inset => (shape.to, shape.offset),
            _ => (shape.to, [0.0; 2]),
        };
        let (rect, radius) = held.unwrap_or(([0.0; 4], 0.0));
        let numbers = [kind_number(shape.kind), shape.width, shape.from, to, shape.dash, more[0], more[1]];
        for value in numbers.into_iter().chain([radius]).chain(shape.corners) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for color in shape.paint {
            out.extend_from_slice(&[color.r, color.g, color.b, color.a]);
        }
        let fill = match (shape.kind, shape.radial) {
            (ShapeKind::Box, _) if shape.glass > 0.0 && glassed.contains(&(at as usize)) => {
                [0.0, 0.0, shape.glass, 2.0]
            }
            (ShapeKind::Box, Some([x, y, radius])) => [x, y, radius, 1.0],
            _ => [0.0; 4],
        };
        for value in rect.into_iter().chain(fill) {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    true
}

/// The run of a glass box's quads: the shapes' pipeline with the backdrop bound in place of
/// a picture ([`Shape::glass`]).
pub(crate) const GLASS: u32 = FIELD | 1 << 29;

/// Splits quads into runs that share a shelf, in order, replacing what was in `out`:
/// each run is the number of the first picture on the shelf plus one (0 for a flat colour, [`SHAPES`] for shapes;
/// with [`WRAPPED`] set when it repeats, [`FIELD`] when shapes read it: a field, a box
/// filled with a picture) and how many quads it has. One run is one draw call, so a
/// shape that reads no image joins a run of shapes that reads one. With `rounded` every
/// quad is a shape (a rounded clip's). `images` is each picture's first on its shelf.
///
/// With `shaped` (the shapes' pipeline and buffer are there), a flat quad after a shape,
/// or with `shaping` the shapes' pipeline already bound, is drawn by the shapes' pipeline
/// too, as kind 0 (`quad.wgsl`: the quads' own formula, the same bytes), and joins the
/// run it follows, whatever that reads: the pipeline is not changed back and forth. A quad
/// with a picture is not: its picture is read where the quads' vertex stage puts it, which
/// the shapes' works out in another program, and a device may round that apart (a sprite
/// drawn twice its size was a level apart at 6 of 3,686,400 pixels). Flat quads before
/// the first shape keep the quads' lighter pipeline.
pub(crate) fn runs(quads: &[Quad], images: &[u32], flags: (bool, bool, bool), out: &mut Vec<[u32; 2]>) {
    let (rounded, mut shaping, shaped) = flags;
    shaping |= rounded;
    out.clear();
    for quad in quads {
        let at = shelved(quad, images);
        let wrapped = |at: u32| if quad.wrap { (at + 1) | WRAPPED } else { at + 1 };
        // A material's quads are a run of their own, by material and shelf, with no say in
        // the way the quads around them go.
        if quad.material != 0 {
            let image = at.map_or(0, wrapped) | u32::from(quad.material.min(15)) << MATERIAL_SHIFT;
            match out.last_mut() {
                Some([last, count]) if *last == image => *count += 1,
                _ => out.push([image, 1]),
            }
            continue;
        }
        // Drawn by the pixel pipeline: only in a program with it.
        #[cfg(feature = "pixel")]
        let pixel = if quad.pixel { PIXEL } else { 0 };
        #[cfg(not(feature = "pixel"))]
        let pixel = 0;
        #[cfg(feature = "lights2d")]
        let pixel = pixel | crate::lights::lit(quad);
        let image = match (quad.shape.map(|shape| shape.kind), at) {
            _ if glassy(quad) => GLASS,
            (Some(ShapeKind::Field), Some(at)) => (at + 1) | FIELD,
            (Some(ShapeKind::Box | ShapeKind::Triangle), Some(at)) => wrapped(at) | FIELD,
            (None, Some(at)) if rounded => wrapped(at) | FIELD,
            (Some(_), _) => SHAPES,
            (None, None) if shaping && pixel == 0 => SHAPES,
            (None, Some(at)) => wrapped(at) | pixel,
            (None, None) => pixel,
        };
        // A flat quad goes the way of the run before it; any other sets the way.
        if quad.shape.is_some() || at.is_some() {
            shaping = rounded || (shaped && image & FIELD != 0);
        }
        match out.last_mut() {
            Some([last, count]) if *last == image => *count += 1,
            Some([last, count]) if image == SHAPES && *last != SHAPES && *last & FIELD != 0 => *count += 1,
            Some([last, count]) if *last == SHAPES && image != SHAPES && image & FIELD != 0 => {
                *last = image;
                *count += 1;
            }
            _ => out.push([image, 1]),
        }
    }
}
#[cfg(feature = "wgpu")]
/// Removes the padding the device adds to each row of a read-back: tightly packed rows of `row_bytes`.
pub(crate) fn unpad_rows(padded: &[u8], padded_row_bytes: usize, row_bytes: usize, rows: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(row_bytes * rows);
    for row in padded.chunks(padded_row_bytes).take(rows) {
        out.extend_from_slice(&row[..row_bytes]);
    }
    out
}

#[cfg(feature = "wgpu")]
/// Rounds a row length up to the multiple the device requires for copies.
pub(crate) fn padded_row_bytes(row_bytes: u32, align: u32) -> u32 {
    row_bytes.div_ceil(align) * align
}

#[cfg(test)]
#[path = "batch_tests.rs"]
mod tests;
