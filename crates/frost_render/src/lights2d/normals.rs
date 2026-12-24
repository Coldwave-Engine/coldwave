//! 2D normal maps (the `normals2d` feature): a picture's normal map is the picture beside it
//! named `_n` (`art/brick.png`, `art/brick_n.png`), handed over in a lit game by whoever loads
//! it ([`Renderer::set_normal`]) and put on the device with its picture, on a shelf of pairs
//! (`frost_gfx::Gfx::paired`). Every quad drawn from the picture on a lit layer reads it: a
//! sprite whole or a part of it, mirrored, turned, sliced or repeated, a tilemap's tiles. Its
//! word (`frost_gfx::lit2d::normals::word`) says how the quad is mirrored, from its part and
//! its size, and turned, in 63rds by the portable sine. A normal map of another size than its
//! picture is not taken: the picture is lit flat (`frost check` says so, `W1217`).

use frost_gfx::lit2d::normals::word;
use frost_gfx::{Gfx, GfxError, Image, Pixels, Quad, Texels};

use crate::pictures::Picture;
use crate::Renderer;

/// The normal maps the renderer was handed, each by its picture's place among the pictures,
/// and those on the device, beside their pictures'.
#[derive(Debug, Default)]
pub(crate) struct Normals {
    /// Each picture's normal map: its size and RGBA bytes.
    held: Vec<Option<(u32, u32, Vec<u8>)>>,
    /// Each picture's normal map on the device, kept as long as its picture is there.
    images: Vec<Option<Image>>,
}

impl Normals {
    /// Whether any picture has a normal map.
    pub(crate) fn any(&self) -> bool {
        self.held.iter().any(Option::is_some)
    }

    /// The normal map of the picture at `at`, when it is the picture's size and the picture is
    /// RGBA bytes of one level, as a sprite's is.
    fn of(&self, at: u32, picture: &Picture) -> Option<&[u8]> {
        let plain = picture.texels == Texels::Rgba8 && picture.levels.is_empty() && !picture.model;
        let (width, height, pixels) = self.held.get(at as usize)?.as_ref()?;
        (plain && (*width, *height) == (picture.width, picture.height)).then_some(&pixels[..])
    }

    /// The normal word of a lit `quad` among `pictures` ([`Quad::normal`]): 0 when its picture
    /// has no normal map.
    pub(crate) fn word(&self, quad: &Quad, pictures: &[Picture]) -> u32 {
        let Some(at) = quad.image else { return 0 };
        if pictures.get(at as usize).and_then(|picture| self.of(at, picture)).is_none() {
            return 0;
        }
        let turn = f64::from(quad.rotation);
        let sixty_thirds = |v: f64| (v * 63.0).round() as i32;
        let turn = [frost_core::math::cos(turn), frost_core::math::sin(turn)].map(sixty_thirds);
        let [left, top, right, bottom] = quad.uv;
        word(turn, [(left > right) != (quad.w < 0.0), (top > bottom) != (quad.h < 0.0)])
    }

    /// Puts `pixels`, the pictures at `ats` among `pictures`, on the device: those with a
    /// normal map with it, on shelves of pairs, the others as ever. Their images, in order.
    pub(crate) fn put(
        &mut self,
        gfx: &Gfx,
        ats: &[u32],
        pixels: &[Pixels<'_>],
        pictures: &[Picture],
    ) -> Result<Vec<Image>, GfxError> {
        let normals: Vec<Option<[&[u8]; 1]>> =
            ats.iter().map(|at| self.of(*at, &pictures[*at as usize]).map(|normal| [normal])).collect();
        let plain: Vec<Pixels<'_>> = pixels
            .iter()
            .zip(&normals)
            .filter(|(_, normal)| normal.is_none())
            .map(|(pixels, _)| *pixels)
            .collect();
        let pairs: Vec<[Pixels<'_>; 2]> = (pixels.iter().zip(&normals))
            .filter_map(|(pixels, normal)| Some([*pixels, Pixels { levels: normal.as_ref()?, ..*pixels }]))
            .collect();
        let (mut plain, mut pairs) = (gfx.images(&plain)?.into_iter(), gfx.paired(&pairs)?.into_iter());
        let made: Vec<(Image, Option<Image>)> = (normals.iter())
            .filter_map(|normal| match normal {
                Some(_) => pairs.next().map(|[image, normal]| (image, Some(normal))),
                None => plain.next().map(|image| (image, None)),
            })
            .collect();
        let mut out = Vec::with_capacity(made.len());
        for (at, (image, beside)) in ats.iter().map(|at| *at as usize).zip(made) {
            if self.images.len() <= at {
                self.images.resize_with(at + 1, || None);
            }
            self.images[at] = beside;
            out.push(image);
        }
        Ok(out)
    }

    /// How many pictures have a normal map of their size.
    fn count(&self, pictures: &[Picture]) -> usize {
        (0..pictures.len() as u32).filter(|at| self.of(*at, &pictures[*at as usize]).is_some()).count()
    }
}

impl Renderer {
    /// Hands over the normal map of the picture `name` (2D normal maps, a lit game's): RGBA
    /// bytes as [`Self::set_image`] takes them, red right, green up and blue out of the screen,
    /// 128 flat. Taken when it is the picture's own size, and the picture is put on the device
    /// again with it; another size is let go, and the picture drawn flat. Whether it was taken.
    pub fn set_normal(&mut self, name: &str, width: u32, height: u32, pixels: Vec<u8>) -> bool {
        let Some(&at) = self.named.get(name) else { return false };
        let picture = &self.pictures[at as usize];
        let whole = u64::from(width) * u64::from(height) * 4 == pixels.len() as u64;
        let taken = whole && (width, height) == (picture.width, picture.height);
        let normals = &mut self.lit.normals;
        if normals.held.len() <= at as usize {
            normals.held.resize_with(at as usize + 1, || None);
        }
        normals.held[at as usize] = taken.then_some((width, height, pixels));
        if (at as usize) < self.uploaded.len() && !self.stale.contains(&at) {
            self.stale.push(at);
        }
        taken
    }

    /// How many of the pictures have a normal map taken ([`Self::set_normal`]).
    pub fn normal_maps(&self) -> usize {
        self.lit.normals.count(&self.pictures)
    }
}
