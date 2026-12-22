//! How a part of a mesh is painted: its five pictures and the numbers they are read by,
//! what `mesh.wgsl`'s lit body takes. The same on both backends.

use crate::Image;

/// A part's paint. A picture left out is drawn as none: white for the base colour, a flat
/// normal, plain metal-roughness (1 in every channel, so the factors stand alone), no
/// occlusion, and white for the glow, so a glow factor with no picture glows by itself, as
/// glTF's emissive does (no glow is the factor's 0).
#[derive(Clone, Copy, Debug)]
pub struct Paint<'a> {
    /// The base colour, sRGB.
    pub base: Option<&'a Image>,
    /// The normal, in the part's tangent space.
    pub normal: Option<&'a Image>,
    /// Roughness (green) and metal (blue).
    pub surface: Option<&'a Image>,
    /// Occlusion (red): the surface picture itself when the model packs the three in one.
    pub occlusion: Option<&'a Image>,
    /// The glow, sRGB.
    pub glow: Option<&'a Image>,
    /// Metal, roughness, the normal picture's strength, and the occlusion's.
    pub factors: [f32; 4],
    /// The glow's colour in linear light, and the alpha under which a pixel of the part
    /// is not drawn (0: every pixel is).
    pub glow_factor: [f32; 4],
    /// The texture transform every picture is read through: offset x and y, rotation in
    /// radians, scale x and y (`[0, 0, 0, 1, 1]`: none).
    pub uv: [f32; 5],
    /// Its back faces are lit as its front ones, their normals turned round.
    pub double_sided: bool,
    /// Base, normal, surface, glow and occlusion sampling, in that order.
    pub samplers: [crate::Sampler; 5],
    /// It is see-through by its alpha: drawn over what is behind it, after every part
    /// that is not, the farthest first.
    pub blend: bool,
    /// A tiled ground's: the distance between two corners along x and along z, and half
    /// its size along x and along z, which its corners' places are worked out from.
    pub grid: [f32; 4],
    /// A painted ground's layers' two atlases, colours then surfaces, and its grass's: bound
    /// with each of its draws as a material's own pictures are (`stage::PAINTED`), so every
    /// painted ground of a frame is drawn in its own layers.
    pub own: [Option<&'a Image>; 2],
    /// The name of the model's material it is painted with, if any: a flat mirror's
    /// materials are named so ([`crate::graph::Work::Mirror`]).
    #[cfg(feature = "mirror")]
    pub material: Option<&'a str>,
    /// Whether it is a flat mirror's part, which the device works out as it puts the part
    /// on it (by `material`); false as given.
    #[cfg(feature = "mirror")]
    pub mirror: bool,
}

impl Default for Paint<'_> {
    fn default() -> Self {
        Self {
            base: None,
            normal: None,
            surface: None,
            occlusion: None,
            glow: None,
            factors: [0.0, 1.0, 1.0, 0.0],
            glow_factor: [0.0; 4],
            uv: [0.0, 0.0, 0.0, 1.0, 1.0],
            double_sided: false,
            samplers: [crate::Sampler::default(); 5],
            blend: false,
            grid: [0.0; 4],
            own: [None; 2],
            #[cfg(feature = "mirror")]
            material: None,
            #[cfg(feature = "mirror")]
            mirror: false,
        }
    }
}

impl Paint<'_> {
    /// The factors as the shader's uniform block holds them: twenty numbers (in a program
    /// with a flat mirror, the sixteenth 1 for a mirror's part: `paint.look.w`, `mirror.wgsl`).
    pub(crate) fn numbers(&self) -> [f32; 20] {
        let ([m, r, n, o], [a, b, c, d]) = (self.factors, self.glow_factor);
        let [ox, oy, turn, sx, sy] = self.uv;
        let [x, z, w, h] = self.grid;
        let flag = |on: bool| if on { 1.0 } else { 0.0 };
        [
            m,
            r,
            n,
            o,
            a,
            b,
            c,
            d,
            sx,
            sy,
            ox,
            oy,
            turn,
            flag(self.double_sided),
            flag(self.blend),
            #[cfg(not(feature = "mirror"))]
            0.0,
            #[cfg(feature = "mirror")]
            flag(self.mirror),
            x,
            z,
            w,
            h,
        ]
    }
}
