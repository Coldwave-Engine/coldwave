//! How a picture's pixels are held on the device: as RGBA bytes, or in blocks of 4 by 4 that
//! take a quarter of the memory, of a kind the device reads.

/// What a picture's levels are made of. Every kind is sampled as the sRGB bytes it stands
/// for, with no conversion, as RGBA bytes are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Texels {
    // In this order in `browser.c` too, which is handed their numbers.
    /// RGBA, eight bits a channel: 4 bytes a pixel. Every device has it.
    Rgba8,
    /// ASTC blocks of 4 by 4: 1 byte a pixel. Phones, and Apple's own chips.
    Astc,
    /// BC7 blocks: 1 byte a pixel. Desktops.
    Bc7,
    /// ETC2 blocks with EAC alpha: 1 byte a pixel. Older phones.
    Etc2,
}

impl Texels {
    /// The kinds of blocks, the one to take first when a device has several first.
    pub const BLOCKS: [Self; 3] = [Self::Astc, Self::Bc7, Self::Etc2];

    /// Whether a picture `width` by `height` can be held so: a picture in blocks is a whole
    /// number of them each way (its smaller levels need not be).
    pub fn holds(self, width: u32, height: u32) -> bool {
        self == Self::Rgba8 || (width.is_multiple_of(4) && height.is_multiple_of(4))
    }

    #[cfg(any(feature = "wgpu", test))]
    /// A level `width` by `height` as it is written: the bytes of a row of pixels or of
    /// blocks, and the size rounded up to whole blocks.
    pub(crate) fn written(self, width: u32, height: u32) -> (u32, [u32; 2]) {
        match self {
            Self::Rgba8 => (width * 4, [width, height]),
            _ => {
                let size = [width, height].map(|side| side.next_multiple_of(4));
                (size[0] * 4, size)
            }
        }
    }

    /// The bytes of a level `width` by `height`.
    pub fn bytes(self, width: u32, height: u32) -> u64 {
        match self {
            Self::Rgba8 => u64::from(width) * u64::from(height) * 4,
            _ => u64::from(width.div_ceil(4)) * u64::from(height.div_ceil(4)) * 16,
        }
    }
}

/// Checks a picture's levels: at least one, each as many bytes as its size takes, where
/// each side is half the level before's (at least 1), and no more levels than halving
/// reaches 1 by.
pub(crate) fn levels_fit(
    width: u32,
    height: u32,
    levels: &[&[u8]],
    texels: Texels,
) -> Result<(), crate::GfxError> {
    let most = 32 - width.max(height).leading_zeros();
    if levels.is_empty() || levels.len() as u32 > most {
        return Err(crate::GfxError::Graph {
            reason: format!(
                "a {width} by {height} picture has 1 to {most} levels, and was given {}",
                levels.len()
            ),
        });
    }
    if !texels.holds(width, height) {
        return Err(crate::GfxError::Graph {
            reason: format!("a {width} by {height} picture is no whole number of 4 by 4 blocks"),
        });
    }
    for (at, level) in levels.iter().enumerate() {
        let (w, h) = ((width >> at).max(1), (height >> at).max(1));
        if texels.bytes(w, h) != level.len() as u64 {
            return Err(crate::GfxError::PixelCount { width: w, height: h, bytes: level.len() });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_in_blocks_is_whole_blocks_and_a_quarter_of_its_bytes() {
        assert_eq!((Texels::Rgba8.bytes(8, 4), Texels::Bc7.bytes(8, 4)), (128, 32));
        assert_eq!((Texels::Astc.bytes(2, 1), Texels::Astc.written(2, 1)), (16, (16, [4, 4])));
        assert_eq!(Texels::Rgba8.written(2, 1), (8, [2, 1]));
        assert_eq!(Texels::Etc2.written(8, 4), (32, [8, 4]));
        let level = |bytes| vec![0u8; bytes];
        let (whole, half, one) = (level(32), level(16), level(16));
        assert!(levels_fit(8, 4, &[&whole, &half, &one], Texels::Bc7).is_ok());
        assert!(levels_fit(8, 4, &[&half], Texels::Bc7).is_err(), "too few bytes");
        assert!(levels_fit(6, 4, &[&whole], Texels::Bc7).is_err(), "no whole number of blocks");
    }
}
