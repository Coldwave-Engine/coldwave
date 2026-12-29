//! How a model's part is painted.

/// How a model's part is painted: its pictures, by the names they were given with
/// [`crate::Renderer::set_model_picture`], and the numbers they are read by.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The base colour picture.
    pub base: Option<String>,
    /// The normal picture.
    pub normal: Option<String>,
    /// Roughness (green) and metal (blue).
    pub surface: Option<String>,
    /// Occlusion (red): the surface picture again when a model packs the three in one.
    pub occlusion: Option<String>,
    /// The glow picture.
    pub glow: Option<String>,
    /// Metal, roughness, the normal picture's strength, and the occlusion's.
    pub factors: [f32; 4],
    /// The glow's colour in linear light, and the alpha under which nothing is drawn.
    pub glow_factor: [f32; 4],
    /// The texture transform every picture is read through: offset x and y, rotation in
    /// radians, scale x and y.
    pub uv: [f32; 5],
    /// Its back faces are lit as its front ones.
    pub double_sided: bool,
    /// Base, normal, surface, glow and occlusion sampling, in that order.
    pub samplers: [frost_gfx::Sampler; 5],
    /// See-through by its alpha: drawn after every part that is not, the farthest first.
    pub blend: bool,
    /// The model's material it is painted with: its place among the file's materials and
    /// its name, which `Tints.list` names it by. None for a part with none.
    pub material: Option<(u32, String)>,
}

impl Default for Look {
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
            samplers: [frost_gfx::Sampler::default(); 5],
            blend: false,
            material: None,
        }
    }
}
