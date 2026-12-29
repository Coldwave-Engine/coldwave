//! The pictures a renderer draws with, and how they reach the graphics device: handed
//! over by name, put on the device the first time they are drawn and again when one is
//! handed over anew, and a model's with every level, its pixels let go once there.

use std::sync::Arc;

use frost_core::World;
use frost_gfx::{Filter, Gfx, GfxError, Image, Pixels, Texels};

use crate::Renderer;

/// A decoded picture: its size and RGBA bytes, top row first.
#[derive(Clone, Debug)]
pub(crate) struct Picture {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) pixels: Vec<u8>,
    pub(crate) filter: Filter,
    /// The filter is the picture's own, not the game's: the built-in font and the pages
    /// of glyphs.
    pub(crate) fixed: bool,
    /// Its smaller levels, each half the one before: a model's picture's.
    pub(crate) levels: Vec<Vec<u8>>,
    /// A model's picture: its pixels are let go once it is on the device, and handed over
    /// again when the device is new ([`Renderer::model_pictures_lost`]).
    pub(crate) model: bool,
    /// What its pixels and levels are: RGBA bytes, or blocks (a model's picture, or a
    /// sprite's a game cooked into blocks).
    pub(crate) texels: Texels,
    /// A sprite's picture in blocks: its alpha, a byte a pixel, for what is under a point
    /// (`hit.rs`); empty where nothing asks (a player), which counts it as solid.
    pub(crate) alpha: Vec<u8>,
    /// A sprite's picture the cook made into blocks, whatever this device holds it as: its
    /// last blocks run past a side that is no whole number of 4 pixels, so a `Repeat`
    /// cannot run past that side ([`Renderer::repeated_past`]). In a 3D game it is the
    /// KTX2 file, for what reads the picture's pixels itself where a script names it, which
    /// no load foresees (a coat's comb, a sky's light): the device's blocks are none. Empty
    /// in a 2D game.
    pub(crate) cooked: Option<Arc<[u8]>>,
}

impl Picture {
    /// Its size on the device, which a part of it is a share of: its own, or in blocks
    /// the whole blocks that hold it.
    pub(crate) fn spread(&self) -> (u32, u32) {
        match self.texels {
            Texels::Rgba8 => (self.width, self.height),
            _ => (self.width.next_multiple_of(4), self.height.next_multiple_of(4)),
        }
    }
}

impl Renderer {
    /// Keeps a picture a model's part is painted with, by `name`: `levels[0]` the whole
    /// picture as [`Self::set_image`] takes it, each after it half the one before. It is
    /// sampled smoothly, between levels too, as a surface is, and the meshes are painted
    /// again with it. Its pixels are let go once it is on the device: when the device is
    /// new, [`Self::model_pictures_lost`] says so and it is handed over again.
    pub fn set_model_picture(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        mut levels: Vec<Vec<u8>>,
    ) -> Result<(), GfxError> {
        if levels.is_empty() {
            return Err(GfxError::PixelCount { width, height, bytes: 0 });
        }
        // The same file may also be a sprite or sky: those CPU readers still need
        // its pixels after upload. A picture already used only by models stays so.
        let cpu = self.named.get(name).is_some_and(|at| !self.pictures[*at as usize].model);
        if let Some(smallest) = levels.last() {
            self.keep_average(name, smallest);
        }
        let whole = levels.remove(0);
        self.set_image(name, width, height, whole)?;
        if let Some(&at) = self.named.get(name) {
            let picture = &mut self.pictures[at as usize];
            (picture.filter, picture.levels, picture.model) = (frost_gfx::Filter::Linear, levels, !cpu);
        }
        self.paint_anew(name);
        Ok(())
    }

    /// Keeps the name and size of a model's picture with no pixels (`wants.rs`).
    pub(crate) fn keep_streamed(&mut self, name: &str, width: u32, height: u32) {
        let (pixels, levels, alpha) = (Vec::new(), Vec::new(), Vec::new());
        let (filter, fixed, model, texels, cooked) = (Filter::Linear, false, true, Texels::Rgba8, None);
        self.keep(
            name,
            Picture { width, height, pixels, filter, fixed, levels, model, texels, alpha, cooked },
        );
    }

    /// Whether something other than a model's parts reads the pixels of the picture `name`
    /// (a sprite under the pointer, a sky's light): one that must be RGBA bytes.
    pub fn reads_pixels(&self, name: &str) -> bool {
        self.named.get(name).is_some_and(|at| !self.pictures[*at as usize].model)
    }

    /// [`Self::set_model_picture`] with the levels in blocks the device has
    /// ([`Gfx::blocks`]), for a picture nothing else reads ([`Self::reads_pixels`]).
    #[cfg(feature = "basis")]
    pub fn set_packed_model_picture(
        &mut self,
        name: &str,
        (width, height): (u32, u32),
        mut levels: Vec<Vec<u8>>,
        texels: Texels,
    ) -> Result<(), GfxError> {
        if texels == Texels::Rgba8 {
            return self.set_model_picture(name, width, height, levels);
        }
        if levels.is_empty() || self.reads_pixels(name) {
            return Err(GfxError::PixelCount { width, height, bytes: 0 });
        }
        let pixels = levels.remove(0);
        if texels.bytes(width, height) != pixels.len() as u64 {
            return Err(GfxError::PixelCount { width, height, bytes: pixels.len() });
        }
        let (filter, fixed, model, alpha, cooked) = (Filter::Linear, false, true, Vec::new(), None);
        self.keep(
            name,
            Picture { width, height, pixels, filter, fixed, levels, model, texels, alpha, cooked },
        );
        self.paint_anew(name);
        Ok(())
    }

    /// Chooses how pictures are sampled when drawn at another size than their own. It
    /// holds for every picture, those already handed over too. The font is always
    /// sampled by the nearest pixel.
    pub fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        for picture in self.pictures.iter_mut().filter(|picture| !picture.fixed) {
            picture.filter = filter;
        }
        self.uploaded.clear();
    }

    /// Draws the world pixel-perfect (`[window] pixel`), or not: a frame fitted by a whole
    /// number of pixels to one of its own, the camera and every quad of the world on whole
    /// frame units, each drawn as at the frame's own pixels (`frost_gfx`'s `Quad::pixel`).
    /// What has `Screen`, and a 3D game, are drawn as ever.
    #[cfg(feature = "pixel")]
    pub fn set_pixel(&mut self, on: bool) {
        self.pixel = on;
    }

    /// Whether the quad at `at` of the last batch shows where its masks have a quad that
    /// `cuts` (`masked.rs`): always without the `masks` feature, which draws no mask.
    #[cfg(feature = "asks")]
    pub(crate) fn unmasked(&self, at: usize, cuts: impl Fn(&frost_gfx::Quad) -> bool) -> bool {
        #[cfg(feature = "masks")]
        return self.masked.shows(at, cuts);
        #[cfg(not(feature = "masks"))]
        {
            let _ = (at, cuts);
            true
        }
    }

    /// The last batch's masks (`masked.rs`).
    #[cfg(feature = "masks")]
    pub(crate) fn masks(&self) -> frost_gfx::Masks<'_> {
        self.masked.masks()
    }

    /// Whether the world is drawn pixel-perfect: never in a program without the `pixel`
    /// feature, whose code for it is then left out.
    pub(crate) fn pixel(&self) -> bool {
        #[cfg(feature = "pixel")]
        return self.pixel;
        #[cfg(not(feature = "pixel"))]
        false
    }

    /// Hands over a picture under the name sprites use for it in `Sprite.image`:
    /// `width` by `height` pixels as RGBA bytes, top row first, sRGB with straight
    /// alpha. A name that is already known gets the new picture, which is how a changed
    /// file is shown.
    ///
    /// Fails with [`GfxError::PixelCount`] when `pixels` is not `width * height * 4`
    /// bytes, and with [`GfxError::BadSize`] for a side of zero. A picture too large for
    /// the graphics device is refused when it is first drawn.
    pub fn set_image(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    ) -> Result<(), GfxError> {
        if width == 0 || height == 0 {
            return Err(GfxError::BadSize { width, height, max: u32::MAX });
        }
        if u64::from(width) * u64::from(height) * 4 != pixels.len() as u64 {
            return Err(GfxError::PixelCount { width, height, bytes: pixels.len() });
        }
        let picture = Picture {
            width,
            height,
            pixels,
            filter: self.filter,
            fixed: false,
            levels: Vec::new(),
            model: false,
            texels: Texels::Rgba8,
            alpha: Vec::new(),
            cooked: None,
        };
        self.keep(name, picture);
        Ok(())
    }

    /// Keeps the name and size of a sprite's picture that is in blocks before the device
    /// is known: what it is made into waits for the device ([`Self::set_packed_image`]),
    /// which is handed it before anything is drawn. Until then it is known, measured and
    /// framed, and nothing is under a point of it. `file` is the KTX2 file, which a
    /// coat combed by it or a sky's light is read from.
    pub fn set_waiting_image(
        &mut self,
        name: &str,
        (width, height): (u32, u32),
        file: &[u8],
    ) -> Result<(), GfxError> {
        if width == 0 || height == 0 {
            return Err(GfxError::BadSize { width, height, max: u32::MAX });
        }
        let (pixels, levels, alpha) = (Vec::new(), Vec::new(), Vec::new());
        let (filter, fixed, model, texels) = (self.filter, false, false, Texels::Rgba8);
        let cooked = Some(if self.solid.is_some() { file.into() } else { Arc::default() });
        self.keep(
            name,
            Picture { width, height, pixels, filter, fixed, levels, model, texels, alpha, cooked },
        );
        Ok(())
    }

    /// Hands over a sprite's picture (or an atlas's page) in blocks the device has
    /// ([`Gfx::blocks`]): `blocks` its one level, `alpha` its alpha a byte a pixel for what is
    /// under a point, or empty; RGBA ([`Texels::Rgba8`]) where the device has no blocks.
    /// `width` and `height` are the picture's own: where one is no whole number of 4 its
    /// last blocks run past it, and a sprite reads no further than the picture
    /// (`Picture::spread`). It is sampled as the game's other pictures are, and its
    /// blocks stay to be put on a device again.
    pub fn set_packed_image(
        &mut self,
        name: &str,
        (width, height): (u32, u32),
        blocks: Vec<u8>,
        texels: Texels,
        alpha: Vec<u8>,
    ) -> Result<(), GfxError> {
        let whole = alpha.is_empty() || alpha.len() as u64 == u64::from(width) * u64::from(height);
        if width == 0 || height == 0 || texels.bytes(width, height) != blocks.len() as u64 || !whole {
            return Err(GfxError::PixelCount { width, height, bytes: blocks.len() });
        }
        let (filter, fixed, model, levels) = (self.filter, false, false, Vec::new());
        let cooked = self.named.get(name).and_then(|at| self.pictures[*at as usize].cooked.clone());
        let cooked = Some(cooked.unwrap_or_default());
        self.keep(
            name,
            Picture { width, height, pixels: blocks, filter, fixed, levels, model, texels, alpha, cooked },
        );
        Ok(())
    }

    /// Keeps `picture` under `name`, in place of the one it was.
    pub(crate) fn keep(&mut self, name: &str, picture: Picture) {
        self.atmosphere.invalidate();
        // A text's icon may show it.
        #[cfg(feature = "fonts")]
        self.faces.borrow_mut().icon(name.to_owned(), picture.width as f32, picture.height as f32);
        // A new picture goes on the device by itself, and one handed over again replaces its
        // own: the others stay where they are.
        match self.named.get(name) {
            Some(&at) => {
                #[cfg(feature = "fur")]
                if let Some(solid) = &mut self.solid {
                    let had = &self.pictures[at as usize];
                    let other = match (&had.cooked, &picture.cooked) {
                        (None, None) => !had.pixels.is_empty() && had.pixels != picture.pixels,
                        (had, now) => had != now,
                    };
                    if other {
                        solid.coats.comb_anew(name);
                    }
                }
                self.pictures[at as usize] = picture;
                self.wants.renewed(at);
                self.gone.retain(|gone| *gone != at);
                // One on the device already is put there again, once; one not there yet
                // goes up as new.
                if (at as usize) < self.uploaded.len() && !self.stale.contains(&at) {
                    self.stale.push(at);
                }
            }
            None => {
                self.named.insert(name.to_owned(), self.pictures.len() as u32);
                self.pictures.push(picture);
            }
        }
    }

    /// Has the picture `name` as its pixels from now on, here and on the device, where it is
    /// in blocks: a sky's, whose light is read from them again and again.
    #[cfg(feature = "basis")]
    pub(crate) fn out_of_blocks(&mut self, name: &str) {
        let Some(&at) = self.named.get(name) else { return };
        let picture = &mut self.pictures[at as usize];
        let there = picture.texels == Texels::Rgba8 && !picture.pixels.is_empty();
        let Some(file) = picture.cooked.as_ref().filter(|file| !there && !file.is_empty()) else { return };
        let Ok((_, _, pixels)) = frost_assets::ktx2::decode(file) else { return };
        (picture.pixels, picture.texels, picture.alpha) = (pixels, Texels::Rgba8, Vec::new());
        if (at as usize) < self.uploaded.len() && !self.stale.contains(&at) {
            self.stale.push(at);
        }
    }

    /// Gives back the pixels of every sprite's picture and atlas's page on the device, for
    /// a system short of memory: the device draws from its own copy, so the next picture
    /// is the same picture. [`Self::gone`] says which were given back, for their files to
    /// be read again when the device is new. Kept: a picture `world`'s sky reads its light
    /// from, one a coat of fur is grown by ahead, one a model's part is painted with too (its smaller levels), and the glyph
    /// pages, which the faces look after. With `alpha`, a picture keeps its alpha, a byte a
    /// pixel, for what is under a point (a tool asks it; a player does not). The answer is
    /// the bytes given back.
    pub fn let_go_of_pictures(&mut self, world: &World, alpha: bool) -> usize {
        let sky = self.solid.as_ref().and_then(|solid| world.column_str(solid.sky, "picture"));
        let skies: Vec<u32> =
            sky.into_iter().flatten().filter_map(|name| self.named.get(name.as_str()).copied()).collect();
        #[cfg(feature = "fur")]
        let skies: Vec<u32> = {
            let combs = self
                .named
                .iter()
                .filter(|(name, _)| self.solid.as_ref().is_some_and(|solid| solid.coats.needs(name)));
            combs.map(|(_, at)| *at).chain(skies).collect()
        };
        let mut freed = 0;
        for (at, picture) in self.pictures.iter_mut().enumerate().take(self.uploaded.len()) {
            let at = at as u32;
            let kept = picture.fixed || !picture.levels.is_empty() || skies.contains(&at);
            if kept || picture.pixels.is_empty() || self.stale.contains(&at) {
                continue;
            }
            freed += picture.pixels.capacity();
            if alpha && picture.texels == Texels::Rgba8 && picture.alpha.is_empty() {
                picture.alpha = picture.pixels.iter().skip(3).step_by(4).copied().collect();
                freed -= picture.alpha.capacity();
            }
            picture.pixels = Vec::new();
            self.gone.push(at);
        }
        freed
    }

    /// Whether the picture `name` gave its pixels back ([`Self::let_go_of_pictures`]) and was
    /// not handed over since: once the device is new, it must be, before the next draw.
    pub fn gone(&self, name: &str) -> bool {
        self.named.get(name).is_some_and(|at| self.gone.contains(at))
    }

    /// Call when the graphics device this renderer drew with was replaced by another:
    /// the pictures are put on the new one at the next draw.
    pub fn device_changed(&mut self) {
        self.on_device.clear();
        self.uploaded.clear();
        self.wants.device_changed();
        // The engine's effect sheet is read from no file: it is made again here, as a host
        // reads a game's model pictures again.
        #[cfg(feature = "specks")]
        self.remake_effects();
    }

    /// Puts the pictures on the device if they are not there, and again those that
    /// changed: a page that got a glyph in this frame's batch. Hosts may call this
    /// between decoding batches to bound CPU memory. Model pixels and mipmaps are
    /// released; sprite/atlas pixels stay for CPU picking (`hit.rs`), sky pictures
    /// for atmosphere lighting, and font pages for glyph updates and picking.
    pub fn upload(&mut self, gfx: &Gfx) -> Result<(), GfxError> {
        if self.uploaded.len() > self.pictures.len() {
            self.uploaded.clear();
        }
        if self.uploaded.len() == self.pictures.len() && self.stale.is_empty() {
            return Ok(());
        }
        let _span = frost_profile::span("render.upload");
        // The pictures not on the device yet, then those handed over again, together: those
        // of a class share a shelf made with room for them all (`frost_gfx::Gfx::images`).
        let new = self.uploaded.len() as u32..self.pictures.len() as u32;
        let stale = std::mem::take(&mut self.stale);
        let mut wanted: Vec<u32> =
            new.clone().chain(stale.iter().copied().filter(|at| !new.contains(at))).collect();
        wanted.retain(|at| (*at as usize) < self.pictures.len());
        // A sprite's picture goes on a shelf, with the others of this call; a model's alone
        // on a texture of its own, after them.
        let levels: Vec<Vec<&[u8]>> =
            wanted.iter().map(|at| levels_of(&self.pictures[*at as usize])).collect();
        let pixels: Vec<Pixels<'_>> = (wanted.iter().zip(&levels))
            .filter(|(at, _)| !self.pictures[**at as usize].model && !self.wants.waits(**at))
            .map(|(at, levels)| {
                let picture = &self.pictures[*at as usize];
                let (width, height) = picture.spread();
                Pixels { width, height, levels, texels: picture.texels, filter: picture.filter }
            })
            .collect();
        #[cfg(not(feature = "normals2d"))]
        let mut shelved = gfx.images(&pixels)?.into_iter();
        // Those with a normal map (`lights2d/normals.rs`) with it, on shelves of pairs.
        #[cfg(feature = "normals2d")]
        let mut shelved = {
            let ats = wanted.iter().copied();
            let ats: Vec<u32> =
                ats.filter(|at| !self.pictures[*at as usize].model && !self.wants.waits(*at)).collect();
            self.lit.normals.put(gfx, &ats, &pixels, &self.pictures)?.into_iter()
        };
        drop(pixels);
        drop(levels);
        // Each kept as it is made, in `wanted`'s order (the new ones first, in theirs), so a
        // model's pixels are let go only once its picture is kept.
        for at in wanted {
            let picture = &mut self.pictures[at as usize];
            frost_profile::work("picture_uploads", 1);
            let bytes = picture.levels.iter().fold(picture.pixels.len(), |bytes, level| bytes + level.len());
            frost_profile::work("picture_bytes", bytes as u64);
            let image = match picture.model {
                // One that comes by level: what arrived of it, or white until some has. One the
                // game before had whole on the device is as it was (`again.rs`).
                true => match self.wants.arrived(at) {
                    Some(image) => image,
                    None if self.wants.arrived_later(at).is_some() => {
                        gfx.packed(1, 1, &[&[255; 4]], Texels::Rgba8, picture.filter)?
                    }
                    None => put_model(gfx, picture)?,
                },
                false => match self.wants.arrived(at).or_else(|| shelved.next()) {
                    Some(image) => image,
                    None => continue,
                },
            };
            if picture.model {
                (picture.pixels, picture.levels) = (Vec::new(), Vec::new());
            }
            match self.uploaded.get_mut(at as usize) {
                Some(slot) => *slot = image,
                None => self.uploaded.push(image),
            }
        }
        Ok(())
    }
}

/// A picture's levels, the whole first.
fn levels_of(picture: &Picture) -> Vec<&[u8]> {
    std::iter::once(&picture.pixels[..]).chain(picture.levels.iter().map(Vec::as_slice)).collect()
}

/// Puts a model's `picture` on the device as a texture of its own, with its levels.
fn put_model(gfx: &Gfx, picture: &Picture) -> Result<Image, GfxError> {
    let levels = levels_of(picture);
    let (wide, high) = picture.spread();
    let image = gfx.packed(wide, high, &levels, picture.texels, picture.filter)?;
    // Its copy on the way to the device is let go before the next picture's is made.
    gfx.settle();
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_using_a_sprite_or_sky_picture_does_not_take_its_cpu_pixels() {
        let mut world = frost_core::World::new();
        let mut renderer = Renderer::new(&mut world).unwrap();
        renderer.set_image("shared", 1, 1, vec![255; 4]).unwrap();
        renderer.set_model_picture("shared", 1, 1, vec![vec![255; 4]]).unwrap();
        assert!(!renderer.pictures[renderer.named["shared"] as usize].model);
        renderer.set_model_picture("only-model", 1, 1, vec![vec![255; 4]]).unwrap();
        renderer.set_model_picture("only-model", 1, 1, vec![vec![127; 4]]).unwrap();
        assert!(renderer.pictures[renderer.named["only-model"] as usize].model);
    }

    #[test]
    fn uploaded_models_release_pixels_but_cpu_readers_keep_theirs_and_reload_replaces_them() {
        let gfx = match Gfx::headless() {
            Ok(gfx) => gfx,
            Err(error @ GfxError::NoAdapter { .. }) => {
                eprintln!("SKIPPED upload ownership test: {error}");
                return;
            }
            Err(error) => panic!("{error}"),
        };
        let mut world = frost_core::World::new();
        let mut renderer = Renderer::new(&mut world).unwrap();
        renderer.set_image("sprite", 2, 2, vec![127; 16]).unwrap();
        renderer.set_model_picture("model", 2, 2, vec![vec![255; 16], vec![255; 4]]).unwrap();
        renderer.upload(&gfx).unwrap();
        let model = renderer.named["model"] as usize;
        let sprite = renderer.named["sprite"] as usize;
        assert_eq!(renderer.pictures[model].pixels.capacity(), 0);
        assert_eq!(renderer.pictures[model].levels.capacity(), 0);
        assert_eq!(renderer.pictures[sprite].pixels, [127; 16]);
        renderer.set_model_picture("model", 2, 2, vec![vec![63; 16]]).unwrap();
        renderer.upload(&gfx).unwrap();
        assert_eq!(renderer.pictures[model].pixels.capacity(), 0);
        renderer.device_changed();
        assert!(renderer.model_pictures_lost());
        renderer.set_model_picture("model", 2, 2, vec![vec![63; 16]]).unwrap();
        renderer.upload(&gfx).unwrap();
        assert!(!renderer.model_pictures_lost());
    }
}
