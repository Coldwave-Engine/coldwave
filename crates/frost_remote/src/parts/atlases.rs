//! A game's pictures as the loader reads them: a PNG file (in a tool a JPEG too), or an atlas (`.atlas.toml`),
//! many pictures on one page with a name for each, which a sprite's `frame` names. A
//! program with the cook makes the atlas from its file; a player reads the one `frost
//! export` cooked for it, `NAME.vatl`.

use std::path::{Path, PathBuf};

use super::Painter;
use crate::error::{AtlasError, RemoteError};
use crate::source::Source;

/// A picture file's width, height and RGBA bytes (`decoded`), and its width and height
/// from its headers (`size`). A program with the cook (a tool) reads a PNG or a JPEG,
/// told by its first bytes; a player reads a PNG, which is what every picture of an
/// exported game is (`frost export` writes a JPEG as the PNG of its pixels), and is built
/// exactly as it was before a tool read JPEG.
#[cfg(all(feature = "render", not(feature = "protocol"), not(feature = "basis")))]
pub(crate) use frost_assets::image::{decode as decoded, size};
#[cfg(all(feature = "render", feature = "protocol"))]
pub(crate) use frost_assets::picture::{decode as decoded, size};

/// The same in a player whose game has a KTX2 picture: a PNG or a KTX2 file.
#[cfg(all(feature = "render", not(feature = "protocol"), feature = "basis"))]
pub(crate) fn decoded(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    match frost_assets::ktx2::is(file) {
        true => frost_assets::ktx2::decode(file),
        false => frost_assets::image::decode(file),
    }
}

/// See [`decoded`].
#[cfg(all(feature = "render", not(feature = "protocol"), feature = "basis"))]
pub(crate) fn size(file: &[u8]) -> Result<(u32, u32), String> {
    match frost_assets::ktx2::is(file) {
        true => frost_assets::ktx2::size(file),
        false => frost_assets::image::size(file),
    }
}

/// As much of the picture at `path` as says its size ([`size`]), read when a model that
/// names it loads: a PNG's first 64 bytes, and the whole of a JPEG, whose frame header
/// can be anywhere before its pixels. A tool's: a player reads the 64 bytes itself.
#[cfg(all(feature = "render", feature = "protocol"))]
pub(crate) fn head(source: &Source, path: &Path) -> Result<Vec<u8>, String> {
    let bytes = source.head(path, 64).map_err(|error| error.to_string())?;
    if frost_assets::jpeg::is(&bytes) {
        return source.read_bytes(path).map(|bytes| bytes.into_owned()).map_err(|error| error.to_string());
    }
    Ok(bytes)
}

/// Whether a picture's name is an atlas's: a `.atlas.toml` file, or, in a program with the
/// `aseprite` feature, an Aseprite file (`.aseprite`, `.ase`), which the cook makes into
/// one. The one place that says so: a source format the cook makes atlases of is named here.
pub(crate) fn is_atlas(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    #[cfg(feature = "aseprite")]
    if is_aseprite(&lower) {
        return true;
    }
    lower.ends_with(".atlas.toml")
}

/// Whether a picture's name, in lower case, is an Aseprite file's.
#[cfg(feature = "aseprite")]
pub(crate) fn is_aseprite(lower: &str) -> bool {
    [".aseprite", ".ase"].iter().any(|end| lower.len() > end.len() && lower.ends_with(end))
}

/// The lone pictures a load cooked ahead, by name: each one's file and what the cook made
/// of it. Empty in a program with no cook.
#[cfg(all(feature = "render", feature = "protocol"))]
pub(crate) type Ahead = std::collections::HashMap<String, (Vec<u8>, crate::cooking::Picked)>;
/// See the tools' [`Ahead`]: a player cooks nothing.
#[cfg(not(all(feature = "render", feature = "protocol")))]
pub(crate) type Ahead = ();

impl Painter {
    /// Decodes a PNG file (in a tool, a JPEG too), or takes its texture from the cook's
    /// cache when the program named one (`cooking.rs`), and keeps it as the picture sprites
    /// call `name`. `file` is where it was read from, for the error. A KTX2 file (one the
    /// game gives, or one the cook made of a picture the game asks for in blocks,
    /// `[pictures] sprites`) waits for the device to be made into its blocks
    /// ([`Self::pictures_turn`]), never into pixels; one the cook keeps as pixels is drawn so.
    pub(crate) fn load_image(&mut self, name: &str, file: &Path, png: &[u8]) -> Result<(), RemoteError> {
        #[cfg(feature = "render")]
        {
            #[cfg(feature = "protocol")]
            {
                let cooked = crate::cooking::picture(file, png, self.asked(name, png));
                self.keep_image(name, file, png, cooked)
            }
            #[cfg(not(feature = "protocol"))]
            self.keep_pixels(name, file, png, None)
        }
        #[cfg(not(feature = "render"))]
        {
            let _ = (name, file, png);
            Ok(())
        }
    }

    /// The blocks the cook is asked to make the picture `name` into, read from `png`: as the
    /// game asks for it and uses it (`Pictures::blocks_for`), and none of a KTX2
    /// file, which is kept as it is.
    #[cfg(all(feature = "render", feature = "protocol"))]
    fn asked(&self, name: &str, png: &[u8]) -> Option<frost_assets::Faithful> {
        #[cfg(feature = "basis")]
        return self.kinds.chosen.blocks_for(name).filter(|_| !frost_assets::ktx2::is(png));
        #[cfg(not(feature = "basis"))]
        {
            let _ = (name, png);
            None
        }
    }

    /// Keeps what the cook made of the picture `name` ([`Self::asked`] of it; None where
    /// the cook has nothing to say of it, and it is decoded here).
    #[cfg(all(feature = "render", feature = "protocol"))]
    fn keep_image(
        &mut self,
        name: &str,
        file: &Path,
        png: &[u8],
        cooked: crate::cooking::Picked,
    ) -> Result<(), RemoteError> {
        use crate::cooking::Cooked2d;
        let bad = |reason: String| RemoteError::Image { path: file.to_owned(), reason };
        let pixels = match cooked {
            #[cfg(feature = "basis")]
            Some(Ok(Cooked2d::Blocks(made))) => {
                self.kinds.sprite(name, png).map_err(bad)?;
                return self.in_blocks(name, made).map_err(bad);
            }
            #[cfg(not(feature = "basis"))]
            Some(Ok(Cooked2d::Blocks(_))) => None,
            None => None,
            Some(Ok(Cooked2d::Pixels(texture))) => Some((texture.width, texture.height, texture.rgba)),
            Some(Err(reason)) => return Err(bad(reason)),
        };
        self.keep_pixels(name, file, png, pixels)
    }

    /// Keeps the picture `name` read from `png`: a KTX2 file as its blocks, else as
    /// `pixels`, decoded here when there are none.
    #[cfg(feature = "render")]
    fn keep_pixels(
        &mut self,
        name: &str,
        file: &Path,
        png: &[u8],
        pixels: Option<(u32, u32, Vec<u8>)>,
    ) -> Result<(), RemoteError> {
        let bad = |reason: String| RemoteError::Image { path: file.to_owned(), reason };
        #[cfg(feature = "basis")]
        {
            self.kinds.sprite(name, png).map_err(bad)?;
            // As its blocks, but where the game's use needs its pixels (a sky's light).
            if frost_assets::ktx2::is(png) && self.kinds.chosen.used_for(name).is_none() {
                return self.in_blocks(name, png.to_vec()).map_err(bad);
            }
        }
        let (width, height, pixels) = match pixels {
            Some(pixels) => pixels,
            None => decoded(png).map_err(bad)?,
        };
        #[cfg(feature = "basis")]
        self.kinds.page(name, (width, height), (frost_assets::ktx2::is(png), false), self.kinds.kept(name));
        self.renderer.set_image(name, width, height, pixels).map_err(|error| bad(error.to_string()))
    }

    /// Keeps the picture `name`, whose file is on its way (`later.rs`), as a clear picture
    /// of its `size`: known, measured and framed as it will be, drawn as nothing, until
    /// its file is read in its place ([`Self::picture_from`], as a saved picture is).
    pub(crate) fn on_its_way(&mut self, name: &str, (width, height): (u32, u32)) -> Result<(), RemoteError> {
        #[cfg(feature = "render")]
        {
            let clear = vec![0; width as usize * height as usize * 4];
            let refused = |error: frost_gfx::GfxError| RemoteError::Image {
                path: std::path::PathBuf::from(name),
                reason: error.to_string(),
            };
            self.renderer.set_image(name, width, height, clear).map_err(refused)?;
            self.on_its_way.borrow_mut().push((name.to_owned(), false));
        }
        #[cfg(not(feature = "render"))]
        let _ = (name, width, height);
        Ok(())
    }

    /// Says once, for each picture on its way that `world` names, that it is drawn as
    /// nothing until it arrives. Says; changes nothing.
    #[cfg(feature = "render")]
    pub(super) fn tell_on_its_way(&self, world: &frost_core::World) {
        let mut waiting = self.on_its_way.borrow_mut();
        if waiting.iter().all(|(_, told)| *told) {
            return;
        }
        for name in self.renderer.image_names(world) {
            if let Some((_, told)) = waiting.iter_mut().find(|(waiting, told)| waiting == name && !told) {
                *told = true;
                println!("{name} has not arrived yet: it is drawn as nothing until it does");
            }
        }
    }

    /// Notes which of the pictures `names` (`folder` the game's), and the files beside them,
    /// are held as pixels whatever `[pictures]` asks but for a picture `ktx2` names
    /// (`Pictures::used`): one under `SMALL` pixels where the project leaves `sprites` out
    /// ("small"; never a KTX2 file, which is blocks already); one a lit game draws with its
    /// normal map, and that normal map, which pair as pixels alone ("normal", `lit2d.rs`);
    /// and what a scene of the game uses so (`Kinds::uses`, every scene's world scanned):
    /// a light's cookie or a sky, read from edge to edge ("whole"), and a picture a sprite
    /// repeats past a side of it that is no whole number of 4 pixels, which blocks cannot
    /// wrap ("repeat", `frost_render::wraps_past`; a `Repeat` a script adds later is
    /// `E0557`). Before the pictures are cooked: an export cooks by the session's
    /// `[pictures]`, so it ships what this load draws.
    #[cfg(all(feature = "render", feature = "protocol"))]
    fn hold_as_pixels(&mut self, names: &[String], (folder, source): (&Path, &Source)) {
        let size_of = |name: &str| head(source, &folder.join(name)).and_then(|head| size(&head)).ok();
        let mut used: Vec<(String, &'static str)> = Vec::new();
        let mut hold = |name: &str, why| {
            if !used.iter().any(|(known, _)| known == name) {
                used.push((name.to_owned(), why));
            }
        };
        if self.kinds.chosen.sprites_in_blocks.is_none() {
            let small =
                |(width, height): (u32, u32)| u64::from(width) * u64::from(height) < crate::project::SMALL;
            let lone = |name: &&String| !is_atlas(name) && !name.to_ascii_lowercase().ends_with(".ktx2");
            for name in names.iter().filter(lone) {
                if size_of(name).is_some_and(small) {
                    hold(name, "small");
                }
            }
        }
        #[cfg(feature = "normals2d")]
        if self.drawing.lit {
            for name in names {
                let Some(normal) = super::lit2d::normal_name(name) else { continue };
                if source.head(&folder.join(&normal), 1).is_ok() {
                    hold(name, "normal");
                    hold(&normal, "normal");
                }
            }
        }
        for (name, part) in std::mem::take(&mut self.kinds.uses) {
            match part {
                None => hold(&name, "whole"),
                Some(part) if size_of(&name).is_some_and(|size| frost_render::wraps_past(size, part)) => {
                    hold(&name, "repeat")
                }
                Some(_) => {}
            }
        }
        let named = |name: &str| self.kinds.chosen.asked_for(name) == Some(frost_assets::Faithful::Any);
        used.retain(|(name, _)| !named(name));
        self.kinds.chosen.used = used;
    }

    /// Notes which pictures the game holds as pixels whatever it asks
    /// ([`Self::hold_as_pixels`]), then cooks the lone pictures among `names` on
    /// several threads at once, each for [`Self::picture_from`] to keep in its turn: the
    /// first load of a game with many pictures, and most of all one that asks for them in
    /// blocks, takes a core's time each. What a picture cooks to is the same bytes whatever is cooked beside it. A file
    /// that does not read is left to `picture_from`, which says so.
    #[cfg(all(feature = "render", feature = "protocol"))]
    pub(crate) fn cook_ahead(&mut self, names: &[String], (folder, source): (&Path, &Source)) -> Ahead {
        self.hold_as_pixels(names, (folder, source));
        let jobs: Vec<_> = names
            .iter()
            .filter(|name| !is_atlas(name))
            .filter_map(|name| {
                let file = folder.join(name);
                let png = source.read_bytes(&file).ok()?.into_owned();
                let asked = self.asked(name, &png);
                Some((name, file, png, asked))
            })
            .collect();
        let cooked = crate::cooking::pictures(
            &jobs.iter().map(|(_, file, png, asked)| (file.as_path(), &png[..], *asked)).collect::<Vec<_>>(),
        );
        jobs.into_iter()
            .zip(cooked)
            .map(|((name, _, png, _), cooked)| (name.clone(), (png, cooked)))
            .collect()
    }

    /// Loads the picture sprites call `name`, from the game's folder: a PNG file, or an
    /// atlas, cooked now (or from the cache) or read cooked (`NAME.vatl`) when the program
    /// has no cook or the atlas file is not there. `ahead` has it when the load cooked it
    /// already ([`Self::cook_ahead`]). The file read, for the export, and whether it loaded.
    pub(crate) fn picture_from(
        &mut self,
        name: &str,
        folder: &Path,
        source: &Source,
        ahead: &mut Ahead,
    ) -> (PathBuf, Result<(), RemoteError>) {
        let file = folder.join(name);
        if !is_atlas(name) {
            // A player cooks nothing ahead.
            #[cfg(not(all(feature = "render", feature = "protocol")))]
            let () = *ahead;
            #[cfg(all(feature = "render", feature = "protocol"))]
            let loaded = match ahead.remove(name) {
                Some((png, cooked)) => self.keep_image(name, &file, &png, cooked),
                None => source.read_bytes(&file).and_then(|png| self.load_image(name, &file, &png)),
            };
            #[cfg(not(all(feature = "render", feature = "protocol")))]
            let loaded = source.read_bytes(&file).and_then(|png| self.load_image(name, &file, &png));
            // A picture that was on its way is here, kept as pixels or as blocks.
            #[cfg(feature = "render")]
            if loaded.is_ok() {
                self.on_its_way.get_mut().retain(|(waiting, _)| waiting != name);
            }
            return (file, loaded);
        }
        let cooked = folder.join(format!("{name}.vatl"));
        if !(cfg!(all(feature = "protocol", feature = "render")) && source.raw(&file).is_ok()) {
            if let Ok(blob) = source.read_bytes(&cooked) {
                let loaded = frost_assets::Atlas::from_bytes(&blob)
                    .map_err(|reason| {
                        RemoteError::Atlas(Box::new(AtlasError::Cook {
                            path: cooked.clone(),
                            code: "E0409",
                            reason,
                        }))
                    })
                    .and_then(|atlas| self.load_atlas(name, &cooked, atlas));
                return (cooked, loaded);
            }
        }
        let loaded = source.read_bytes(&file).and_then(|bytes| {
            #[cfg(all(feature = "protocol", feature = "render"))]
            {
                let near = file.parent().unwrap_or(folder).to_owned();
                let beside = |other: &str| {
                    source
                        .read_bytes(&near.join(other))
                        .map(|bytes| bytes.into_owned())
                        .map_err(|error| error.to_string())
                };
                #[cfg(feature = "basis")]
                let blocks = self.kinds.chosen.blocks_for(name);
                #[cfg(not(feature = "basis"))]
                let blocks = None;
                // An Aseprite file: its atlas, and its tags kept for the clips.
                if is_aseprite(&name.to_ascii_lowercase()) {
                    let made = crate::cooking::cooked_aseprite(&file, &bytes, blocks).map_err(|reason| {
                        RemoteError::Atlas(Box::new(AtlasError::Cook {
                            path: file.clone(),
                            code: if reason.starts_with(frost_assets::atlas::TOO_LARGE) {
                                "E0530"
                            } else {
                                "E0558"
                            },
                            reason,
                        }))
                    })?;
                    self.tags.retain(|(image, _)| image != name);
                    self.tags.push((name.to_owned(), made.clips));
                    return self.load_atlas(name, &file, made.atlas);
                }
                let listed = source.list(&near);
                let atlas = crate::cooking::cooked_atlas_in(&file, &bytes, (&beside, &listed), blocks)
                    .map_err(|reason| {
                        RemoteError::Atlas(Box::new(AtlasError::Cook {
                            path: file.clone(),
                            code: code(&reason),
                            reason,
                        }))
                    })?;
                self.load_atlas(name, &file, atlas)
            }
            #[cfg(not(all(feature = "protocol", feature = "render")))]
            {
                let _ = bytes;
                Err(RemoteError::Atlas(Box::new(AtlasError::Cook {
                    path: file.clone(),
                    code: "E0409",
                    reason: format!(
                        "this program has no cook; `frost export` writes it cooked, as {name}.vatl"
                    ),
                })))
            }
        });
        (file, loaded)
    }

    /// Keeps an atlas's pages as the pictures called `name` (its first) and
    /// `frost_render::page_name` (the others), and its frames.
    fn load_atlas(&mut self, name: &str, file: &Path, atlas: frost_assets::Atlas) -> Result<(), RemoteError> {
        #[cfg(feature = "render")]
        {
            let bad = |reason: String| {
                RemoteError::Atlas(Box::new(AtlasError::Cook {
                    path: file.to_owned(),
                    code: "E0409",
                    reason,
                }))
            };
            for (at, page) in atlas.pages.into_iter().enumerate() {
                let called = frost_render::page_name(name, at as u32);
                let texture = page.texture;
                // A page in blocks waits for the device ([`Painter::pictures_turn`]).
                #[cfg(feature = "basis")]
                let waits = match page.blocks {
                    Some(cooked) => {
                        let (made, _) = frost_assets::Texture::ktx2_in(&cooked)
                            .ok_or("its page is damaged")
                            .map_err(|reason| bad(reason.to_owned()))?;
                        self.in_blocks(&called, made.to_vec()).map_err(bad)?;
                        true
                    }
                    None => {
                        // A page of any size goes into blocks: one kept as pixels was not faithful in them.
                        let kept = self.kinds.kept(name);
                        self.kinds.page(&called, (texture.width, texture.height), (false, false), kept);
                        false
                    }
                };
                #[cfg(not(feature = "basis"))]
                let waits = match page.blocks {
                    Some(_) => return Err(bad(
                        "its page is in blocks (KTX2), which this program reads none of: export the game again"
                            .to_owned(),
                    )),
                    None => false,
                };
                if !waits {
                    self.renderer
                        .set_image(&called, texture.width, texture.height, texture.rgba)
                        .map_err(|error| bad(error.to_string()))?;
                }
            }
            self.renderer.set_frames(
                name,
                atlas.frames.into_iter().map(|frame| {
                    let framed = frost_render::Framed {
                        page: frame.page,
                        rect: [frame.x, frame.y, frame.w, frame.h],
                        turned: frame.turned,
                        source: frame.source,
                        pivot: frame.pivot,
                    };
                    (frame.name, framed)
                }),
            );
        }
        #[cfg(not(feature = "render"))]
        let _ = (name, file, atlas);
        Ok(())
    }

    /// The first sprite whose `frame` its picture does not have, or that repeats a frame,
    /// as the error to give.
    #[cfg(feature = "render")]
    pub(crate) fn missing_frame(&self, world: &frost_core::World) -> Option<RemoteError> {
        if let Some((entity, image, frame)) = self.renderer.repeated_frame(world) {
            return Some(RemoteError::Atlas(Box::new(AtlasError::Repeated {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                image: image.to_owned(),
                frame: frame.to_owned(),
            })));
        }
        if let Some((entity, image)) = self.renderer.repeated_past(world) {
            return Some(RemoteError::Atlas(Box::new(AtlasError::RepeatedPast {
                entity: format!("e{}.{}", entity.index(), entity.generation()),
                image: image.to_owned(),
            })));
        }
        let (entity, image, frame) = self.renderer.missing_frame(world)?;
        Some(RemoteError::Atlas(Box::new(AtlasError::NoFrame {
            entity: format!("e{}.{}", entity.index(), entity.generation()),
            image: image.to_owned(),
            frame: frame.to_owned(),
            nearest: nearest(frame, &self.renderer.frame_names(image)),
        })))
    }
}

impl Painter {
    /// Gives the renderer every clip of `animation` for specks (`Emitter.clip`) and tiles
    /// (`Tilemap.clips`) to play: its frames in the order shown, each the part of its
    /// picture or the atlas frame it names.
    #[cfg(all(feature = "anim", feature = "render"))]
    pub(crate) fn hand_flipbooks(&mut self, animation: &super::Animation) {
        for clip in animation.animator.clips() {
            let frames = clip.sequence().into_iter().map(|at| match clip.frames.get(at as usize) {
                Some(name) => frost_render::Leaf::Frame(name.clone()),
                None => {
                    let left = clip.at.0 + at as i32 * clip.frame.0;
                    frost_render::Leaf::Part([left, clip.at.1, clip.frame.0, clip.frame.1])
                }
            });
            let book = frost_render::Flipbook {
                image: clip.image.clone(),
                frames: frames.collect(),
                fps: clip.fps,
                looped: clip.looped,
            };
            self.renderer.set_flipbook(&clip.name, book);
        }
    }
}

impl super::Animation {
    /// Names the frames of each clip of an atlas's `frames`, from the atlas as `painter`
    /// loaded it: refused (E0453) where a name, pattern or range finds none, or an event is
    /// on a frame past the clip's last. A clip whose atlas did not load is left as it is:
    /// that atlas's error is said where it is loaded.
    #[cfg(feature = "anim")]
    pub(crate) fn name_frames(
        &mut self,
        project: &crate::project::Project,
        painter: &Painter,
        path: &Path,
    ) -> Result<(), RemoteError> {
        for spec in project.clips.iter().filter(|spec| !spec.frames.is_empty()) {
            let refused = |problem: String| RemoteError::ClipFrames {
                path: path.to_owned(),
                line: spec.line,
                clip: spec.name.clone(),
                problem,
            };
            #[cfg(feature = "render")]
            let names = painter.renderer.frame_names(&spec.image);
            #[cfg(not(feature = "render"))]
            let names: Vec<&str> = {
                let _ = painter;
                return Err(refused(
                    "name frames of an atlas, and this program draws nothing to read them from".to_owned(),
                ));
            };
            if names.is_empty() {
                continue;
            }
            let frames = crate::project::frames_named(&spec.frames, &names).map_err(refused)?;
            if let Some((on, event)) = spec.events.iter().find(|(on, _)| *on as usize >= frames.len()) {
                return Err(refused(format!(
                    "name {} frames, counted from 0, and its event \"{event}\" is sent on frame {on}",
                    frames.len()
                )));
            }
            self.animator.set_frames(&spec.name, frames);
        }
        self.clips_changed();
        Ok(())
    }
}

impl super::Animation {
    /// Gives the animator a clip for each tag of each Aseprite file `painter` loaded,
    /// called `STEM/TAG` (the tag `walk` of `art/hero.aseprite` is `hero/walk`): its frames
    /// as the cook laid them out, at its rate. A name another clip has is refused (E0559).
    #[cfg(all(feature = "anim", feature = "protocol", feature = "render"))]
    pub(crate) fn tag_clips(
        &mut self,
        painter: &Painter,
        path: &Path,
        world: &frost_core::World,
    ) -> Result<(), RemoteError> {
        for (image, clips) in &painter.tags {
            for clip in clips {
                let name = tag_clip_name(image, &clip.name);
                if self.animator.clips().iter().any(|known| known.name == name) {
                    let made_by = painter
                        .tags
                        .iter()
                        .find(|(other, clips)| {
                            other != image && clips.iter().any(|c| tag_clip_name(other, &c.name) == name)
                        })
                        .map_or_else(
                            || "a clip of the project's `[clips]`".to_owned(),
                            |(other, _)| format!("the tag \"{}\" of {other}", clip.name),
                        );
                    return Err(RemoteError::Atlas(Box::new(AtlasError::Cook {
                        path: path.parent().unwrap_or(Path::new("")).join(image),
                        code: "E0559",
                        reason: format!(
                            "its tag \"{}\" is the clip \"{name}\", and so is {made_by}: rename one of them",
                            clip.name
                        ),
                    })));
                }
                self.animator.add(frost_anim::Clip {
                    name,
                    image: image.clone(),
                    frame: (0, 0),
                    at: (0, 0),
                    count: clip.frames.len() as u32,
                    fps: clip.fps(),
                    looped: clip.looped,
                    events: Vec::new(),
                    end: String::new(),
                    frames: clip.frames.iter().map(u32::to_string).collect(),
                    order: frost_anim::Order::Forward,
                    keys: Vec::new(),
                });
                self.clips_changed();
            }
        }
        // Only what waited for them: the rest was said as the scene loaded.
        match self.animator.check(world) {
            Err(frost_anim::AnimError::NoClip { entity, clip, known }) if clip.contains('/') => {
                Err(RemoteError::Anim(frost_anim::AnimError::NoClip { entity, clip, known }))
            }
            _ => Ok(()),
        }
    }
}

/// The clip a tag of the Aseprite file `image` is: `STEM/TAG`, the stem the file's name
/// without its folder and its ending.
#[cfg(feature = "protocol")]
pub(crate) fn tag_clip_name(image: &str, tag: &str) -> String {
    let file = image.rsplit('/').next().unwrap_or(image);
    let stem = file.rfind('.').map_or(file, |dot| &file[..dot]);
    format!("{stem}/{tag}")
}

/// The code an atlas the cook refused gets, by its reason.
#[cfg(all(feature = "protocol", feature = "render"))]
fn code(reason: &str) -> &'static str {
    if reason.starts_with(frost_assets::atlas::TOO_LARGE) {
        "E0530"
    } else if reason.starts_with(frost_assets::atlas::PATTERN) {
        "E0532"
    } else {
        "E0409"
    }
}

/// The (at most) three of `names` nearest `name`, fewest letters to change first, then by
/// name.
#[cfg(feature = "render")]
fn nearest(name: &str, names: &[&str]) -> Vec<String> {
    let mut by: Vec<(usize, &str)> =
        names.iter().map(|known| (frost_core::meant::distance(name, known), *known)).collect();
    by.sort();
    by.into_iter().take(3).map(|(_, known)| known.to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_frames_are_those_fewest_letters_away() {
        let names = ["run_0", "run_1", "idle", "jump", "run_10"];
        assert_eq!(nearest("run_2", &names), ["run_0", "run_1", "run_10"]);
        assert_eq!(nearest("idel", &names)[0], "idle");
        assert!(nearest("x", &[]).is_empty());
        assert!(is_atlas("art/Hero.Atlas.TOML") && !is_atlas("art/hero.png"));
    }
}
