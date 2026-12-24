//! The names sprites and tilemaps give: the pictures they name and whether each was
//! handed over, and frames, the named rectangles on an atlas's pages
//! (`frost_assets::Atlas`, handed over as its pages and its frames), and the part of one a
//! sprite shows when its `frame` names one. A whole frame is the rectangle `src_x`, `src_y`,
//! `src_w`, `src_h` would give, so a sprite shows the same pixels either way; a sprite with
//! no `frame` reads its `src_*` as it always has.
//!
//! A frame may be trimmed (it keeps its first size and where the kept part sat), lie a
//! quarter turn clockwise on its page, and have a pivot. A sprite on such a frame is worked
//! out on the first picture, as though it were whole ([`pieces`]): its size, `src_*`, a
//! nine-slice and flips; each piece is then cut to the part kept, and a turned one drawn
//! as a quad a quarter turn anticlockwise with its sides swapped, so the pixels land where
//! the first picture had them.

use std::collections::HashMap;

use frost_core::{Entity, World};

use crate::slice::{self, Cut};
use crate::Renderer;

/// The versions of every sprite's `image` and `frame`, the count of frames handed over
/// and of pictures named, when the rows were worked out.
type Stamp = (u64, u64, usize, usize);

/// A frame of an atlas, as the renderer draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framed {
    /// The page it is on, counted from 0: page 0 is the picture under the atlas's own
    /// name, page N the one under [`page_name`].
    pub page: u32,
    /// Where it is on its page, as it lies there: x, y, w, h in pixels from the top left.
    pub rect: [u32; 4],
    /// Whether it lies a quarter turn clockwise on its page.
    pub turned: bool,
    /// The kept part's left and top in the first picture, and that picture's width and
    /// height: `[0, 0, w, h]` for a whole frame.
    pub source: [u32; 4],
    /// The point of the first picture that stands on `Transform`, in pixels from its top
    /// left: None for its middle.
    pub pivot: Option<[f32; 2]>,
}

impl Framed {
    /// A whole frame on the first page, unturned, with no pivot.
    pub fn whole(rect: [u32; 4]) -> Self {
        Self { page: 0, rect, turned: false, source: [0, 0, rect[2], rect[3]], pivot: None }
    }

    /// Whether it is drawn as a whole frame always was: unturned, untrimmed, centred.
    pub(crate) fn plain(&self) -> bool {
        !self.turned && self.source == [0, 0, self.rect[2], self.rect[3]] && self.pivot.is_none()
    }
}

/// The name the page `page` of the atlas `image` is handed over by: the atlas's own for
/// page 0, and the atlas's with `#` and the page's number after it for the others.
pub fn page_name(image: &str, page: u32) -> String {
    match page {
        0 => image.to_owned(),
        page => format!("{image}#{page}"),
    }
}

/// What a sprite row's frame is drawn from: the frame, and the picture of its page (None
/// while that page was not handed over).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Row {
    pub(crate) framed: Framed,
    pub(crate) picture: Option<u32>,
}

/// Every atlas's frames, and which each sprite row shows.
#[derive(Debug, Default)]
pub(crate) struct Frames {
    /// Each atlas's frames, by its picture's name and then the frame's, and the names of
    /// its pages.
    of: HashMap<String, (HashMap<String, Framed>, Vec<String>)>,
    /// What each sprite row's frame is, or `None` with no frame (or one not handed over):
    /// worked out again only when a sprite's `image` or `frame`, the rows, the atlases or
    /// the pictures change. With those versions and counts, when it was.
    rows: (Stamp, Vec<Option<Row>>),
    /// How many frames were handed over, all atlases together: a change of an atlas
    /// changes the stamp.
    pub(crate) count: usize,
}

/// The part of `frame` (x, y, w, h on the page) that `src` (a sprite's `src_x`, `src_y`,
/// `src_w`, `src_h`) gives, from the frame's top left: a width or height of 0 is the rest
/// of the frame, and a part that reaches past the frame's edge is cut at it, so a sprite
/// never shows what lies beside its frame on the page.
pub(crate) fn within(frame: [u32; 4], src: [i32; 4]) -> [f32; 4] {
    let [x, y, w, h] = frame.map(i64::from);
    let [sx, sy, sw, sh] = src.map(i64::from);
    let (left, top) = (sx.clamp(0, w), sy.clamp(0, h));
    let wide = if sw > 0 { sw.min(w - left) } else { w - left };
    let high = if sh > 0 { sh.min(h - top) } else { h - top };
    [(x + left) as f32, (y + top) as f32, wide as f32, high as f32]
}

/// One quad of a sprite on a frame that is not whole: its middle from the point that
/// stands on `Transform` and its size, in units, as the sprite stands; the part of its
/// page it shows; and whether it is drawn a quarter turn anticlockwise, its sides swapped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub(crate) offset: (f32, f32),
    pub(crate) size: (f32, f32),
    pub(crate) uv: [f32; 4],
    pub(crate) turned: bool,
}

/// What a sprite asks of its frame: its `src_*`, its `w` and `h` (0 for the part's own),
/// a nine-slice's borders and its flips.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Asked {
    pub(crate) src: [i32; 4],
    pub(crate) size: (f32, f32),
    pub(crate) borders: [f32; 4],
    pub(crate) flip: (bool, bool),
}

/// The quads a sprite draws from a frame on a page of `page` pixels: worked out on the
/// frame's first picture as though it were whole, each piece then cut to the part kept and
/// moved so the frame's pivot stands on `Transform`.
pub(crate) fn pieces(framed: &Framed, page: (f32, f32), asked: Asked, mut emit: impl FnMut(Piece)) {
    let [ox, oy, first_w, first_h] = framed.source.map(|side| side as f32);
    let [left, top, w, h] = within([0, 0, framed.source[2], framed.source[3]], asked.src);
    let size = (
        if asked.size.0 > 0.0 { asked.size.0 } else { w },
        if asked.size.1 > 0.0 { asked.size.1 } else { h },
    );
    // The pivot: the middle of the part shown, less the pivot, in units, mirrored with
    // the sprite.
    let moved = match framed.pivot {
        Some([px, py]) if w > 0.0 && h > 0.0 => {
            let across = (left + w / 2.0 - px) * size.0 / w;
            let up = (py - (top + h / 2.0)) * size.1 / h;
            (if asked.flip.0 { -across } else { across }, if asked.flip.1 { -up } else { up })
        }
        _ => (0.0, 0.0),
    };
    let (kept_w, kept_h) = if framed.turned {
        (framed.rect[3] as f32, framed.rect[2] as f32)
    } else {
        (framed.rect[2] as f32, framed.rect[3] as f32)
    };
    let (x, y) = (framed.rect[0] as f32, framed.rect[1] as f32);
    let cut = Cut {
        size,
        part: [left, top, w, h],
        image: (first_w, first_h),
        borders: asked.borders,
        flip: asked.flip,
    };
    slice::cells(cut, |cell| {
        let [a0, b0, a1, b1] =
            [cell.uv[0] * first_w, cell.uv[1] * first_h, cell.uv[2] * first_w, cell.uv[3] * first_h];
        if a0 == a1 || b0 == b1 {
            return;
        }
        // Cut to the part kept, along each side; a piece with nothing kept is not drawn.
        let cut = |from: f32, to: f32, low: f32, high: f32| {
            let (lo, hi) = (from.min(to).max(low), from.max(to).min(high));
            (hi > lo).then_some(if from < to { (lo, hi) } else { (hi, lo) })
        };
        let (Some((na0, na1)), Some((nb0, nb1))) =
            (cut(a0, a1, ox, ox + kept_w), cut(b0, b1, oy, oy + kept_h))
        else {
            return;
        };
        // Where each cut edge is in the piece: its left at a0, right at a1, top at b0.
        let (half_w, half_h) = (cell.size.0 / 2.0, cell.size.1 / 2.0);
        let across = |a: f32| cell.offset.0 - half_w + (a - a0) / (a1 - a0) * cell.size.0;
        let up = |b: f32| cell.offset.1 + half_h - (b - b0) / (b1 - b0) * cell.size.1;
        let (l, r, t, bottom) = (across(na0), across(na1), up(nb0), up(nb1));
        let offset = ((l + r) / 2.0 + moved.0, (t + bottom) / 2.0 + moved.1);
        let piece_size = (r - l, t - bottom);
        let uv = match framed.turned {
            false => [x + na0 - ox, y + nb0 - oy, x + na1 - ox, y + nb1 - oy],
            // A quarter turn clockwise on the page: the picture's left edge is the page's
            // top, its bottom the page's left.
            true => {
                let page_x = |b: f32| x + kept_h - (b - oy);
                let page_y = |a: f32| y + (a - ox);
                [page_x(nb1), page_y(na0), page_x(nb0), page_y(na1)]
            }
        };
        let uv = [uv[0] / page.0, uv[1] / page.1, uv[2] / page.0, uv[3] / page.1];
        emit(Piece { offset, size: piece_size, uv, turned: framed.turned });
    });
}

impl Frames {
    /// The frame called `frame` of the atlas called `atlas`.
    #[cfg(feature = "fonts")]
    pub(crate) fn frame(&self, atlas: &str, frame: &str) -> Option<Framed> {
        self.of.get(atlas)?.0.get(frame).copied()
    }

    /// The frame called `frame` of the atlas called `atlas`, with the name of its page's
    /// picture: what a speck or a clip's tile shows of an atlas.
    pub(crate) fn paged(&self, atlas: &str, frame: &str) -> Option<(Framed, &str)> {
        let (frames, pages) = self.of.get(atlas)?;
        let framed = *frames.get(frame)?;
        Some((framed, pages.get(framed.page as usize)?.as_str()))
    }

    /// Every frame of the atlas called `atlas`, as [`Renderer::set_frames`] was given them.
    pub(crate) fn all_of(&self, atlas: &str) -> Option<HashMap<String, Framed>> {
        self.of.get(atlas).map(|(frames, _)| frames.clone())
    }

    /// What each sprite row of `world` shows from its frame, with the picture of its page
    /// among `named`.
    pub(crate) fn rows(
        &mut self,
        world: &World,
        sprite: frost_core::ComponentId,
        named: &HashMap<String, u32>,
    ) -> &[Option<Row>] {
        let version = |field| world.version(sprite, field).expect("Renderer::new declared this field");
        let stamp = (version("image"), version("frame"), self.count, named.len());
        let frames = world.column_str(sprite, "frame").expect("Renderer::new declared this field");
        if self.rows.0 != stamp || self.rows.1.len() != frames.len() {
            let images = world.column_str(sprite, "image").expect("Renderer::new declared this field");
            let of = &self.of;
            let found = images.iter().zip(frames).map(|(image, frame)| {
                if frame.is_empty() {
                    return None;
                }
                let (frames, pages) = of.get(image)?;
                let framed = *frames.get(frame)?;
                let picture = pages.get(framed.page as usize).and_then(|page| named.get(page)).copied();
                Some(Row { framed, picture })
            });
            self.rows = (stamp, found.collect());
        }
        &self.rows.1
    }
}

/// Whether a picture is one the renderer makes itself, which no file of a game is: the
/// specks' effect sheet.
fn engine_made(name: &str) -> bool {
    #[cfg(feature = "specks")]
    return crate::specks::is_effects(name);
    #[cfg(not(feature = "specks"))]
    {
        let _ = name;
        false
    }
}

impl Renderer {
    /// The name of every sprite, tilemap and light cookie picture in `world`, as often as it
    /// is used, then every picture a text's icon shows. Empty names are left out. An icon
    /// whose picture is not handed over draws nothing, so it is never missing.
    pub fn image_names<'a>(&self, world: &'a World) -> impl Iterator<Item = &'a str> {
        self.named_images(world).map(|(_, name, _)| name).chain(self.icon_pictures(world))
    }

    /// The versions of what [`Renderer::missing_image`], [`Renderer::missing_frame`] and
    /// [`Renderer::missing_font`] read of `world`: every sprite's and tilemap's `image`,
    /// each light's `cookie`, every sprite's `frame` and which sprites have a `Repeat`
    /// ([`Renderer::repeated_frame`]), the meshes' model files, every `Font`'s `style`,
    /// every `Emitter`'s `image` and every tilemap's `clips` ([`Renderer::missing_tile_clip`]).
    /// While they are what they were when all found nothing, and no picture or style was
    /// taken from the renderer since, all still find nothing.
    pub fn named_versions(&self, world: &World) -> [u64; 11] {
        let version =
            |component, field| world.version(component, field).expect("Renderer::new declared this field");
        // A game with no `Font` has no style to have changed.
        let style = self.font.map_or(0, |font| version(font, "style"));
        let models = self.solid.as_ref().map_or(0, |solid| solid.files_version(world));
        let (image, frame) = (version(self.sprite, "image"), version(self.sprite, "frame"));
        [
            image,
            version(self.tilemap, "image"),
            style,
            models,
            frame,
            world.rows_version(self.repeat),
            self.solid.as_ref().map_or(0, |solid| version(solid.light, "cookie")),
            self.solid.as_ref().map_or(0, |solid| version(solid.tints, "list")),
            self.solid.as_ref().map_or(0, |solid| version(solid.sky, "picture")),
            world
                .component(frost_core::EMITTER)
                .and_then(|emitter| world.version(emitter, "image"))
                .unwrap_or(0),
            version(self.tilemap, "clips"),
        ]
    }

    /// The first sprite, tilemap or light cookie of `world` naming a picture that was not
    /// handed over: its entity, that name, and which it is ("sprite", "tilemap" or
    /// "light cookie"). An empty name is not a picture and is never reported.
    pub fn missing_image<'a>(&self, world: &'a World) -> Option<(Entity, &'a str, &'static str)> {
        self.named_images(world).find(|(_, name, _)| !self.named.contains_key(*name))
    }

    /// Every picture a sprite, tilemap, light cookie, sky, emitter or fur names, with the
    /// entity and which it is.
    fn named_images<'a>(&self, world: &'a World) -> impl Iterator<Item = (Entity, &'a str, &'static str)> {
        [(self.sprite, "image", "sprite"), (self.tilemap, "image", "tilemap")]
            .into_iter()
            .chain(self.solid.as_ref().map(|solid| (solid.light, "cookie", "light cookie")))
            .chain(self.solid.as_ref().map(|solid| (solid.sky, "picture", "sky")))
            // An emitter's picture and a fur's, found by name: animation declares them.
            .chain(world.component(frost_core::EMITTER).map(|emitter| (emitter, "image", "emitter")))
            .chain(world.component(frost_core::FUR).map(|fur| (fur, "comb", "fur")))
            .flat_map(move |(component, field, what)| {
                let names = world.column_str(component, field).unwrap_or_default();
                let named = world.entities(component).zip(names);
                named
                    .filter(|(_, name)| !name.is_empty() && !engine_made(name))
                    .map(move |(entity, name)| (entity, name.as_str(), what))
            })
    }

    /// Gives the atlas called `image` its frames, each a name and where it is: a sprite
    /// whose `image` is the atlas shows the frame its `frame` names, from the picture of
    /// the frame's page ([`page_name`]; page 0 is the picture called `image`). An atlas
    /// given frames again has only the new ones.
    pub fn set_frames(&mut self, image: &str, frames: impl IntoIterator<Item = (String, Framed)>) {
        let frames: HashMap<String, Framed> = frames.into_iter().collect();
        // A text's icon may show one, as `ATLAS:FRAME`, as high and wide as its first
        // picture.
        #[cfg(feature = "fonts")]
        {
            let mut faces = self.faces.borrow_mut();
            faces.forget_frames(image);
            for (name, framed) in &frames {
                faces.icon(format!("{image}:{name}"), framed.source[2] as f32, framed.source[3] as f32);
            }
        }
        let pages = frames.values().map(|framed| framed.page + 1).max().unwrap_or(1);
        let pages = (0..pages).map(|page| page_name(image, page)).collect();
        self.frames.count = self.frames.count.wrapping_add(frames.len() + 1);
        self.frames.of.insert(image.to_owned(), (frames, pages));
    }

    /// The first sprite of `world` whose `frame` its picture does not have (or whose
    /// picture has no frames at all): its entity, its image and that frame. A sprite with
    /// no `frame`, or whose picture was not handed over (see
    /// [`Renderer::missing_image`]), is never reported.
    pub fn missing_frame<'a>(&self, world: &'a World) -> Option<(Entity, &'a str, &'a str)> {
        let images = world.column_str(self.sprite, "image").expect("Renderer::new declared this field");
        let frames = world.column_str(self.sprite, "frame").expect("Renderer::new declared this field");
        world.entities(self.sprite).zip(images.iter().zip(frames)).find_map(|(entity, (image, frame))| {
            let unknown = !frame.is_empty()
                && self.named.contains_key(image)
                && self.frames.of.get(image).is_none_or(|(names, _)| !names.contains_key(frame));
            unknown.then_some((entity, image.as_str(), frame.as_str()))
        })
    }

    /// The first sprite of `world` that shows a frame and has a `Repeat`: its entity, its
    /// image and its frame. A repeat reads the whole picture, not the frame, so such a
    /// sprite is refused rather than drawn wrong.
    pub fn repeated_frame<'a>(&self, world: &'a World) -> Option<(Entity, &'a str, &'a str)> {
        let images = world.column_str(self.sprite, "image").expect("Renderer::new declared this field");
        let frames = world.column_str(self.sprite, "frame").expect("Renderer::new declared this field");
        world.entities(self.sprite).zip(images.iter().zip(frames)).find_map(|(entity, (image, frame))| {
            let repeats = !frame.is_empty() && world.row(entity, self.repeat).is_some();
            repeats.then_some((entity, image.as_str(), frame.as_str()))
        })
    }

    /// The picture and the part (`src_x`, `src_y`, `src_w`, `src_h`) of each sprite of
    /// `world` that has a `Repeat`, in the order of the sprites: a load holds a picture as
    /// its pixels where such a part wraps past a side of it that blocks cannot wrap
    /// ([`wraps_past`]).
    pub fn repeated_parts<'a>(&self, world: &'a World) -> Vec<(&'a str, [i32; 4])> {
        let images = world.column_str(self.sprite, "image").expect("Renderer::new declared this field");
        let part = ["src_x", "src_y", "src_w", "src_h"]
            .map(|field| world.column_i32(self.sprite, field).expect("Renderer::new declared this field"));
        world
            .entities(self.sprite)
            .enumerate()
            .filter(|(_, entity)| world.row(*entity, self.repeat).is_some())
            .map(|(row, _)| (images[row].as_str(), part.map(|column| column.at(row))))
            .collect()
    }

    /// The pictures a light's cookie, a sky or a fur's `comb` of `world` names, which are
    /// read from edge to edge and not as a quad's part: a load holds them as their pixels.
    pub fn whole_images<'a>(&self, world: &'a World) -> Vec<&'a str> {
        let mut found: Vec<&str> = Vec::new();
        for (_, name, what) in self.named_images(world) {
            if matches!(what, "light cookie" | "sky" | "fur") && !found.contains(&name) {
                found.push(name);
            }
        }
        found
    }

    /// The first sprite of `world` with a `Repeat` whose part runs past a side of its
    /// picture that is held in blocks running past it too (a picture the cook made into
    /// blocks, [`wraps_past`]): its entity and its image. What is past the picture there is
    /// its edge again, not its other side, so such a sprite is refused rather than drawn
    /// wrong, on every device alike.
    pub fn repeated_past<'a>(&self, world: &'a World) -> Option<(Entity, &'a str)> {
        let images = world.column_str(self.sprite, "image").expect("Renderer::new declared this field");
        let part = ["src_x", "src_y", "src_w", "src_h"]
            .map(|field| world.column_i32(self.sprite, field).expect("Renderer::new declared this field"));
        world.entities(self.sprite).enumerate().find_map(|(row, entity)| {
            world.row(entity, self.repeat)?;
            let picture = &self.pictures[*self.named.get(images[row].as_str())? as usize];
            let past = wraps_past((picture.width, picture.height), part.map(|column| column.at(row)));
            (picture.cooked.is_some() && past).then_some((entity, images[row].as_str()))
        })
    }

    /// The names of the pictures the one called `image` is: an atlas's pages, else itself.
    pub fn pages_of(&self, image: &str) -> Vec<String> {
        self.frames.of.get(image).map_or_else(|| vec![image.to_owned()], |(_, pages)| pages.clone())
    }

    /// The frames of the picture called `image`, by name, sorted: none when it has none.
    pub fn frame_names(&self, image: &str) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .frames
            .of
            .get(image)
            .map(|(names, _)| names.keys().map(String::as_str).collect())
            .unwrap_or_default();
        names.sort_unstable();
        names
    }
}

/// Whether a `Repeat` of the part `[x, y, w, h]` (a length of 0 or less: to the side) of a
/// picture of `size` runs past a side that is no whole number of 4 pixels: where a picture in
/// blocks holds its edge again, not its other side.
pub fn wraps_past(size: (u32, u32), [x, y, w, h]: [i32; 4]) -> bool {
    let past = |side: u32, from: i32, length: i32| {
        let end = if length > 0 { from + length } else { side as i32 };
        !side.is_multiple_of(4) && (from < 0 || end > side as i32)
    };
    past(size.0, x, w) || past(size.1, y, h)
}

#[cfg(test)]
mod tests {
    use super::{pieces, within, Asked, Framed, Piece};

    fn all(framed: &Framed, asked: Asked) -> Vec<Piece> {
        let mut found = Vec::new();
        pieces(framed, (64.0, 32.0), asked, |piece| found.push(piece));
        found
    }

    const PLAIN: Asked = Asked { src: [0; 4], size: (0.0, 0.0), borders: [0.0; 4], flip: (false, false) };

    #[test]
    fn a_trimmed_frame_is_drawn_where_its_kept_part_sat_and_a_turned_one_a_quarter_turn() {
        // A picture of 16 by 24, kept 6 by 10 from (4, 8): on the page at (10, 2).
        let trimmed =
            Framed { page: 0, rect: [10, 2, 6, 10], turned: false, source: [4, 8, 16, 24], pivot: None };
        let [piece] = all(&trimmed, PLAIN)[..] else { panic!() };
        // Its middle is (7, 13) of the picture, whose own middle is (8, 12): one left, one down.
        assert_eq!(piece.offset, (-1.0, -1.0));
        assert_eq!(piece.size, (6.0, 10.0));
        assert_eq!(piece.uv, [10.0 / 64.0, 2.0 / 32.0, 16.0 / 64.0, 12.0 / 32.0]);
        // The same kept part lying turned at (10, 2): 10 wide and 6 tall on the page. Its
        // left side (uv's left) is the picture's bottom, its top the picture's left.
        let turned = Framed { rect: [10, 2, 10, 6], turned: true, ..trimmed };
        let [piece] = all(&turned, PLAIN)[..] else { panic!() };
        assert_eq!((piece.offset, piece.size, piece.turned), ((-1.0, -1.0), (6.0, 10.0), true));
        assert_eq!(piece.uv, [10.0 / 64.0, 2.0 / 32.0, 20.0 / 64.0, 8.0 / 32.0]);
        // Mirrored, the kept part goes to the other side, and its uv runs the other way.
        let [mirrored] = all(&trimmed, Asked { flip: (true, false), ..PLAIN })[..] else { panic!() };
        assert_eq!(mirrored.offset, (1.0, -1.0));
        assert_eq!(mirrored.uv, [16.0 / 64.0, 2.0 / 32.0, 10.0 / 64.0, 12.0 / 32.0]);
        // A part of the picture that is all trimmed away draws nothing.
        assert!(all(&trimmed, Asked { src: [0, 0, 4, 0], ..PLAIN }).is_empty());
    }

    #[test]
    fn a_frame_s_pivot_stands_where_transform_is_grown_and_mirrored_with_the_sprite() {
        let feet = Framed {
            page: 0,
            rect: [0, 0, 16, 24],
            turned: false,
            source: [0, 0, 16, 24],
            pivot: Some([8.0, 22.0]),
        };
        // The feet are 10 below the middle: the picture is drawn 10 up.
        assert_eq!(all(&feet, PLAIN)[0].offset, (0.0, 10.0));
        assert_eq!(
            all(&feet, Asked { size: (32.0, 48.0), ..PLAIN })[0].offset,
            (0.0, 20.0),
            "twice the size"
        );
        assert_eq!(all(&feet, Asked { flip: (false, true), ..PLAIN })[0].offset, (0.0, -10.0), "upside down");
    }

    #[test]
    fn src_is_a_part_of_the_frame_cut_at_its_edge() {
        let frame = [100, 50, 16, 8];
        assert_eq!(within(frame, [0, 0, 0, 0]), [100.0, 50.0, 16.0, 8.0], "no src: the whole frame");
        assert_eq!(within(frame, [4, 2, 8, 4]), [104.0, 52.0, 8.0, 4.0], "src from the frame's top left");
        assert_eq!(within(frame, [4, 2, 0, 0]), [104.0, 52.0, 12.0, 6.0], "0 is the rest of the frame");
        assert_eq!(within(frame, [12, 6, 40, 40]), [112.0, 56.0, 4.0, 2.0], "cut at the frame's edge");
        assert_eq!(within(frame, [-3, 30, 0, 0]), [100.0, 58.0, 16.0, 0.0], "never outside it");
    }
}
