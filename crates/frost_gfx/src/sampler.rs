//! Material sampling, independent of the graphics backend.
use crate::Filter;

/// Texture coordinates outside 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Wrap {
    /// Repeat the picture.
    #[default]
    Repeat,
    /// Repeat, reversing every second tile.
    Mirror,
    /// Hold the edge pixel.
    Clamp,
}

/// One texture slot's sampling. Anisotropy is 8 only for fully linear mipmapped
/// sampling; nearest filters and explicitly unmipped textures keep their meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sampler {
    /// Horizontal and vertical wrapping.
    pub wrap: [Wrap; 2],
    /// Magnification.
    pub mag: Filter,
    /// Minification within a level.
    pub min: Filter,
    /// Filtering between levels; None fixes the level at zero.
    pub mip: Option<Filter>,
}
impl Default for Sampler {
    fn default() -> Self {
        Self { wrap: [Wrap::Repeat; 2], mag: Filter::Linear, min: Filter::Linear, mip: Some(Filter::Linear) }
    }
}
impl Sampler {
    /// Anisotropy that preserves these filters.
    pub fn anisotropy(self) -> u16 {
        if self.mag == Filter::Linear && self.min == Filter::Linear && self.mip == Some(Filter::Linear) {
            8
        } else {
            1
        }
    }
    /// Plain numbers shared with the browser backend: wraps, mag, min, mip, anisotropy.
    pub(crate) fn numbers(self) -> [u32; 6] {
        let wrap = |w| match w {
            Wrap::Repeat => 0,
            Wrap::Mirror => 1,
            Wrap::Clamp => 2,
        };
        [
            wrap(self.wrap[0]),
            wrap(self.wrap[1]),
            u32::from(self.mag == Filter::Linear),
            u32::from(self.min == Filter::Linear),
            match self.mip {
                None => 0,
                Some(Filter::Nearest) => 1,
                Some(Filter::Linear) => 2,
            },
            u32::from(self.anisotropy()),
        ]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anisotropy_does_not_override_a_files_nearest_or_unmipped_filter() {
        assert_eq!(Sampler::default().anisotropy(), 8);
        for sampler in [
            Sampler { mag: Filter::Nearest, ..Sampler::default() },
            Sampler { min: Filter::Nearest, ..Sampler::default() },
            Sampler { mip: None, ..Sampler::default() },
            Sampler { mip: Some(Filter::Nearest), ..Sampler::default() },
        ] {
            assert_eq!(sampler.anisotropy(), 1);
        }
        assert_eq!(
            Sampler { wrap: [Wrap::Clamp, Wrap::Mirror], mip: None, ..Sampler::default() }.numbers(),
            [2, 1, 1, 1, 0, 1]
        );
    }
}
