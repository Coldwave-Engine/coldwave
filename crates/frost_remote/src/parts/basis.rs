//! KTX2 pictures: which of the device's blocks a model's picture is made into, and whether
//! the game has one, which is what `frost export` gives a player its reader for (and
//! whether it has a JPEG, for the same).

use frost_assets::ktx2::{self, Into};
use frost_gfx::Texels;

use super::meshes::Bytes;

/// What the cook's reader calls the blocks `texels`.
pub(super) fn into(texels: Texels) -> Into {
    match texels {
        Texels::Rgba8 => Into::Rgba8,
        Texels::Astc => Into::Astc,
        Texels::Bc7 => Into::Bc7,
        Texels::Etc2 => Into::Etc2,
    }
}

/// What the device calls them.
fn texels(into: Into) -> Texels {
    match into {
        Into::Rgba8 => Texels::Rgba8,
        Into::Astc => Texels::Astc,
        Into::Bc7 => Texels::Bc7,
        Into::Etc2 => Texels::Etc2,
    }
}

/// A picture's levels and what they are.
pub(super) struct Packed {
    pub(super) size: (u32, u32),
    pub(super) texels: Texels,
    pub(super) levels: Vec<Vec<u8>>,
}

/// The levels of a KTX2 picture inside a model or beside it, made into `wanted` (or into
/// RGBA where its size is no whole blocks); None for a picture of another kind.
pub(super) fn packed(bytes: &Bytes<'_>, wanted: Texels) -> Option<Result<Packed, String>> {
    let (file, skip): (&[u8], u32) = match bytes {
        Bytes::Inside(cooked) => frost_assets::Texture::ktx2_in(cooked)?,
        Bytes::Beside(_, Ok(file)) if ktx2::is(file) => (file, 0),
        Bytes::Beside(..) => return None,
    };
    Some(ktx2::made(file, skip, into(wanted)).map(|made| Packed {
        size: (made.width, made.height),
        texels: texels(made.texels),
        levels: made.levels,
    }))
}

/// One picture the game loaded, as the graphics device holds it: what `frost export` and
/// `assets.pictures` say of a game's graphics memory, from the files' own headers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// What the renderer knows it by: a sprite's picture or an atlas by its path, a model's
    /// picture beside it by its path, one inside it as `MODEL#PLACE`.
    pub name: String,
    /// Level 0's width in pixels.
    pub width: u32,
    /// Level 0's height in pixels.
    pub height: u32,
    /// How many levels the device holds of it.
    pub levels: u32,
    /// Whether its file is a KTX2 picture (for a sprite's, as the game ships it).
    pub ktx2: bool,
    /// Whether a model's part is painted with it; else a sprite shows it.
    pub model: bool,
    /// Whether a device with blocks holds it in them: a model's KTX2 picture of whole
    /// blocks, or a sprite's picture or atlas the game asks for in blocks
    /// (`sprites = "blocks"`) that the cook made into them.
    pub blocks: bool,
    /// Why a sprite's picture or atlas the game asks for in blocks is held as its pixels:
    /// "faithful" (blocks change it more than the game lets them, `frost_assets::blocks`),
    /// "normal" (a lit game draws it with its normal map, which pairs with pixels), "whole"
    /// (a light's cookie or a sky, read from edge to edge) or "repeat" (a scene's `Repeat`
    /// wraps it past a side that is no multiple of 4, which blocks run past: `E0557`); None
    /// for every other picture, and for one too small to be asked for (`Pictures::used`).
    pub kept: Option<&'static str>,
}

impl Picture {
    fn bytes(&self, texels: Into) -> u64 {
        let level = |at| frost_assets::level_size(self.width, self.height, at);
        (0..self.levels).map(level).map(|(w, h)| ktx2::bytes(texels, w, h)).sum()
    }

    /// The bytes it takes as RGBA, eight bits a channel, with its levels.
    pub fn rgba_bytes(&self) -> u64 {
        self.bytes(Into::Rgba8)
    }

    /// The bytes it would take in blocks (ASTC 4 by 4, BC7 and ETC2 with alpha are all 16
    /// bytes a block of 4 by 4 pixels), with its levels: None for a model's whose size is
    /// no whole blocks, which a device never holds so (a sprite's ends in blocks that run
    /// past it, `ktx2::padded`).
    pub fn block_bytes(&self) -> Option<u64> {
        let whole = self.width.is_multiple_of(4) && self.height.is_multiple_of(4);
        (whole || !self.model).then(|| self.bytes(Into::Bc7))
    }

    /// Whether a device with blocks holds it in them.
    pub fn in_blocks(&self) -> bool {
        self.blocks && self.block_bytes().is_some()
    }

    /// The bytes a device with blocks holds of it.
    pub fn gpu_bytes(&self) -> u64 {
        self.block_bytes().filter(|_| self.blocks).unwrap_or_else(|| self.rgba_bytes())
    }
}

/// The game's pictures by kind: whether any is a KTX2 file, which the project asks for
/// where there are two of one, and each one loaded.
#[derive(Default)]
pub(crate) struct Kinds {
    /// Whether a picture the game named is a KTX2 file, or is made into one.
    pub(super) any: bool,
    /// Whether an export of the game ships a picture as the JPEG file it is.
    jpeg: bool,
    /// The project's `[pictures]`.
    pub(super) chosen: crate::project::Pictures,
    /// The pictures the scenes' worlds use so that they may need their pixels, as the load
    /// scans them (`Painter::scanned_images`): each with a `Repeat`'s part, or None for a
    /// light's cookie or a sky.
    pub(super) uses: Vec<(String, Option<[i32; 4]>)>,
    held: Vec<Picture>,
}

impl Kinds {
    /// Why the sprite's picture or atlas `name`, held as pixels, is not in blocks where the
    /// game asks for them ([`Picture::kept`]): the game's use of it, else blocks not
    /// faithful to it. None where it asks for none.
    pub(super) fn kept(&self, name: &str) -> Option<&'static str> {
        self.chosen.asked_for(name)?;
        match self.chosen.used_for(name) {
            // Left out of blocks by the default itself: not asked for them.
            Some("small") => None,
            Some(why) => Some(why),
            None => Some("faithful"),
        }
    }

    /// Notes a picture's file that is drawn as its pixels, which an export ships as it is.
    pub(super) fn read(&mut self, file: &[u8]) {
        self.jpeg |= frost_assets::image::is_jpeg(file);
    }

    /// Notes the model's picture `name` as the game `before` had it.
    pub(super) fn as_before(&mut self, name: &str, before: &Self) {
        if let Some(picture) = before.held.iter().find(|known| known.name == name) {
            self.note(picture.clone());
        }
    }

    fn note(&mut self, picture: Picture) {
        self.any |= picture.ktx2;
        match self.held.iter_mut().find(|known| known.name == picture.name) {
            // A sprite's picture a model is painted with too is read: it stays a sprite's.
            Some(known) => *known = Picture { model: known.model && picture.model, ..picture },
            None => self.held.push(picture),
        }
    }

    /// Notes a sprite's picture, or an atlas's page, `width` by `height`: whether it is a
    /// KTX2 file as the game ships it, whether a device with blocks holds it in them, and
    /// why not where the game asked for them (`kept`).
    pub(super) fn page(
        &mut self,
        name: &str,
        (width, height): (u32, u32),
        (ktx2, blocks): (bool, bool),
        kept: Option<&'static str>,
    ) {
        let (levels, model) = (1, false);
        self.note(Picture { name: name.to_owned(), width, height, levels, ktx2, model, blocks, kept });
    }

    /// Refuses the picture a sprite calls `name` when it is a KTX2 file (by its first
    /// bytes) and the game asks for a plain one (`E0539`).
    pub(super) fn sprite(&self, name: &str, file: &[u8]) -> Result<(), String> {
        if ktx2::is(file) && self.chosen.plain_for(name) {
            let plain = "name a PNG or a JPEG of it in its place (in the scene, or the project's `images`)";
            return Err(frost_assets::ktx2_only("it", plain, name));
        }
        Ok(())
    }

    /// Notes a model's picture inside it, cooked.
    pub(super) fn inside(&mut self, named: &str, cooked: &[u8]) {
        let Some((width, height)) = frost_assets::Texture::size_of(cooked) else { return };
        let levels =
            cooked.get(16..20).map_or(1, |word| u32::from_le_bytes([word[0], word[1], word[2], word[3]]));
        let ktx2 = frost_assets::Texture::ktx2_in(cooked).is_some();
        self.jpeg |= frost_assets::Texture::from_jpeg(cooked);
        let picture = Picture {
            name: named.to_owned(),
            width,
            height,
            levels,
            ktx2,
            model: true,
            blocks: ktx2,
            kept: None,
        };
        self.note(picture);
    }

    /// Notes the picture `uri` beside the model `model`, known to the renderer as `named`,
    /// by its first bytes `head`; or refuses a KTX2 file where the game asks for a plain
    /// one (`E0539`).
    pub(super) fn beside(
        &mut self,
        (model, uri, named): (&str, &str, &str),
        head: &[u8],
        (width, height): (u32, u32),
    ) -> Result<(), String> {
        let ktx2 = ktx2::is(head);
        if ktx2 && self.chosen.plain_for(model) {
            let picture = format!("its picture {uri}");
            return Err(frost_assets::ktx2_only(&picture, frost_assets::PLAIN_IN_MODEL, model));
        }
        self.read(head);
        // A KTX2 file says how many levels it has; any other beside a model is drawn as one.
        let levels = ktx2::levels_said(head).filter(|_| ktx2).unwrap_or(1);
        let picture = Picture {
            name: named.to_owned(),
            width,
            height,
            levels,
            ktx2,
            model: true,
            blocks: ktx2,
            kept: None,
        };
        self.note(picture);
        // A picture only models paint is a model's file, read beside it as it is: never cooked
        // into blocks as a sprite's picture, so an export ships it as the model reads it.
        let game_named = crate::source::inside(std::path::Path::new(""), std::path::Path::new(named));
        let models_only = self.held.iter().any(|known| known.name == named && known.model);
        if let Some(name) = game_named.filter(|name| models_only && self.chosen.used_for(name).is_none()) {
            self.chosen.used.push((name, "model"));
        }
        Ok(())
    }
}

impl crate::session::Session {
    /// Each picture the game loaded (its sprites', its atlases' pages, its models'), in the
    /// order they were read, as a graphics device holds it.
    pub fn pictures(&self) -> &[Picture] {
        &self.game.painter.kinds.held
    }

    /// Which pictures the project asks for where there are two of one (`[pictures]`).
    pub fn pictures_chosen(&self) -> &crate::project::Pictures {
        &self.game.painter.kinds.chosen
    }
}

impl crate::session::Session {
    /// Whether any picture the game loaded, inside a model, beside one or a sprite's, is a
    /// KTX2 file: a player for a game with none is built without their reader.
    pub fn basis(&self) -> bool {
        self.game.painter.kinds.any
    }

    /// Whether an export of the game ships a picture as the JPEG file it is, a sprite's or a
    /// model's: a player for a game with none is built without their reader.
    pub fn jpeg(&self) -> bool {
        self.game.painter.kinds.jpeg
    }
}

impl super::Painter {
    /// Keeps the KTX2 `file` as the picture sprites call `name`, to be made into the
    /// device's blocks before anything is drawn ([`Self::blocks_due`]); it is known by its
    /// size until then.
    pub(super) fn in_blocks(&mut self, name: &str, file: Vec<u8>) -> Result<(), String> {
        let head = ktx2::head(&file)?;
        let size = (head.width, head.height);
        // A device holds it in blocks but for one of several levels whose sides are not whole
        // blocks, which is made into RGBA (`ktx2::padded`), and says so.
        let whole = head.width.is_multiple_of(4) && head.height.is_multiple_of(4);
        self.kinds.page(name, size, (true, whole || head.levels == 1), None);
        self.renderer.set_waiting_image(name, size, &file).map_err(|error| error.to_string())?;
        self.blocks_due.retain(|(known, _)| known != name);
        self.blocks_due.push((name.to_owned(), file));
        Ok(())
    }

    /// Makes every sprite's picture and atlas's page waiting in blocks into the device's
    /// best blocks (into RGBA where it has none) and hands it to the renderer. A tool keeps
    /// each one's alpha too, for what is under a point (`frame.at`), and so does a lit game,
    /// whose occluders cast their outlines; another player keeps none.
    pub(super) fn blocks_due(&mut self, gfx: &frost_gfx::Gfx) -> Result<(), crate::RemoteError> {
        // BC7 first where a device has it: its decode is fixed to the bit, so a browser's
        // WebGL2 draws a 2D picture as the native device does. ASTC's is too, but WebGL2
        // reads it through half floats and rounds a level apart (4,256 of fixtures/blocks'
        // 57,600 pixels in Chrome on an Apple M4 Max). A phone has ASTC alone.
        let has: Vec<Texels> = gfx.blocks().collect();
        let best = [Texels::Bc7, Texels::Astc, Texels::Etc2]
            .into_iter()
            .find(|texels| has.contains(texels))
            .unwrap_or(Texels::Rgba8);
        // A lit game traces its occluders' outlines from their pictures' alpha
        // (`frost_render`'s `shadows.rs`), in a player as in a tool.
        #[cfg(feature = "shadows2d")]
        let shadows = self.drawing.lit;
        #[cfg(not(feature = "shadows2d"))]
        let shadows = false;
        while let Some((name, file)) = self.blocks_due.first() {
            let bad = |reason: String| crate::RemoteError::Image { path: name.into(), reason };
            let mut made = ktx2::padded(file, into(best)).map_err(bad)?;
            let texels = texels(made.texels);
            let alpha = match (cfg!(feature = "protocol") || shadows) && texels != Texels::Rgba8 {
                true => ktx2::decode(file)
                    .map_err(bad)?
                    .2
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|pixel| pixel[3])
                    .collect(),
                false => Vec::new(),
            };
            let level = made.levels.swap_remove(0);
            self.renderer
                .set_packed_image(name, (made.width, made.height), level, texels, alpha)
                .map_err(|error| bad(error.to_string()))?;
            self.blocks_due.remove(0);
        }
        Ok(())
    }
}
