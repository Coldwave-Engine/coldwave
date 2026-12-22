//! What a game's pictures take of a graphics device's memory, and how many of them are
//! held in blocks (KTX2 pictures a model is painted with, and sprites' pictures and atlases
//! a game asks for in blocks, `[pictures] sprites`): one line for `frost export` and
//! `frost check --costs`, and the same as JSON for `--json` and the protocol's
//! `assets.pictures`. Every number is worked out from the pictures' own sizes and levels,
//! as their files say them; nothing is estimated.
//!
//! A device with blocks (ASTC, BC7 or ETC2: every desktop, phone and browser we know of
//! has one of them) holds a block of 4 by 4 pixels in 16 bytes, where RGBA takes 64.

use serde_json::{json, Value};

use crate::{Picture, Session};

/// The saving in bytes from which a game with no picture in blocks is told of them: 16 MB.
const WORTH_SAYING: u64 = 16 << 20;
/// Where a person or an agent reads how.
const READ: &str = "`frost reference optimize` (Graphics memory)";

/// Why a picture the game asks for in blocks is held as pixels (`Picture::kept`), and what
/// the line says of it.
pub const KEPT: [(&str, &str); 4] = [
    ("faithful", "blocks would change them too much"),
    ("normal", "drawn with a normal map"),
    ("repeat", "repeated past a side no multiple of 4"),
    ("whole", "read whole by a light's cookie or a sky"),
];

/// The sums over a game's pictures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pictured {
    /// How many pictures the game loaded.
    pub count: usize,
    /// How many of them a device holds in blocks.
    pub in_blocks: usize,
    /// How many are not in blocks and could be: a sprite's of any size, a model's of whole blocks.
    pub could: usize,
    /// How many of them are a sprite's picture or an atlas's page, which `sprites = "blocks"`
    /// would make into blocks.
    pub could_sprites: usize,
    /// Of the sprites' pictures and atlases the game asks for in blocks, how many are held as
    /// pixels, by why (`KEPT`: blocks change them more than the game lets them, a normal
    /// map, a `Repeat`, a light's cookie or a sky).
    pub kept: [usize; 4],
    /// The bytes a device with blocks holds of them all.
    pub gpu_bytes: u64,
    /// The same with every picture as RGBA.
    pub gpu_bytes_plain: u64,
    /// The same with every picture that can be in blocks in them.
    pub gpu_bytes_blocks: u64,
    /// How many sizes the sprites' pictures and atlases' pages come in: where quads of two
    /// sizes follow each other in drawing order, each begins a draw (`frost_gfx`'s shelves).
    pub sizes: usize,
}

impl Pictured {
    /// The sums over `pictures`.
    pub fn of(pictures: &[Picture]) -> Self {
        let mut sum = Self { count: pictures.len(), ..Self::default() };
        for picture in pictures {
            sum.in_blocks += usize::from(picture.in_blocks());
            let could = !picture.in_blocks() && picture.block_bytes().is_some() && picture.kept.is_none();
            sum.could += usize::from(could);
            sum.could_sprites += usize::from(could && !picture.model);
            if let Some(at) = KEPT.iter().position(|(why, _)| picture.kept == Some(why)) {
                sum.kept[at] += 1;
            }
            sum.gpu_bytes += picture.gpu_bytes();
            sum.gpu_bytes_plain += picture.rgba_bytes();
            sum.gpu_bytes_blocks += picture.block_bytes().unwrap_or_else(|| picture.rgba_bytes());
        }
        let mut sizes: Vec<(u32, u32)> = pictures
            .iter()
            .filter(|picture| !picture.model)
            .map(|picture| (picture.width, picture.height))
            .collect();
        sizes.sort_unstable();
        sizes.dedup();
        sum.sizes = sizes.len();
        sum
    }

    /// The one line: how many are in blocks and the graphics memory with and without them.
    pub fn line(&self) -> String {
        let (held, plain) = (grouped(self.gpu_bytes), grouped(self.gpu_bytes_plain));
        let pictures = if self.count == 1 { "picture" } else { "pictures" };
        let line = match (self.count, self.in_blocks) {
            (0, _) => "pictures: none".to_owned(),
            (count, 0) => format!("pictures: {count}, none in blocks: {held} bytes of graphics memory"),
            (count, blocks) => format!(
                "pictures: {blocks} of {count} {pictures} in blocks (KTX2): {held} bytes of graphics memory, {plain} with plain pictures"
            ),
        };
        let whys: Vec<(usize, &str)> = self
            .kept
            .iter()
            .zip(KEPT)
            .filter(|(count, _)| **count > 0)
            .map(|(count, (_, why))| (*count, why))
            .collect();
        let kept = match whys.as_slice() {
            [] => String::new(),
            [(count, why)] => format!("; {count} asked for in blocks kept as pixels ({why})"),
            whys => {
                let count: usize = whys.iter().map(|(count, _)| count).sum();
                let said: Vec<String> = whys.iter().map(|(count, why)| format!("{count} {why}")).collect();
                format!("; {count} asked for in blocks kept as pixels ({})", said.join(", "))
            }
        };
        line + &kept
    }

    /// What sprites' pictures of more sizes than a draw binds together cost in draws, and the
    /// two cures, as one line, when they come in that many.
    pub fn sizes_hint(&self) -> Option<String> {
        (self.sizes > 8).then(|| {
            format!(
                "the sprites' pictures come in {} sizes, more than the 8 a draw binds together: where a size past the eight follows them in drawing order, it begins a draw (`frost bench --draw` counts them, size_draws). Pictures of 8 sizes or fewer are drawn together, with no pixel changed; an atlas file (docs/atlases.md) draws pictures of many sizes from one page, by its edge rule",
                self.sizes
            )
        })
    }

    /// What a game with no picture in blocks would gain from them, as one line, when that
    /// is worth saying: at least 16 MB less.
    pub fn hint(&self) -> Option<String> {
        let saved = self.gpu_bytes.saturating_sub(self.gpu_bytes_blocks);
        (self.in_blocks == 0 && saved >= WORTH_SAYING).then(|| {
            let sprites = match self.could_sprites {
                0 => String::new(),
                count => format!(
                    "; {count} of them a sprite's picture or an atlas, which `sprites = \"blocks\"` under `[pictures]` makes into blocks"
                ),
            };
            format!(
                "the {} pictures not in blocks would take {} bytes of graphics memory less in them ({} in all, not {}){sprites}: see {READ}",
                self.could,
                grouped(saved),
                grouped(self.gpu_bytes_blocks),
                grouped(self.gpu_bytes)
            )
        })
    }
}

/// A number with a comma between each three digits, as `frost export` writes its sizes.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The same as one JSON object, which `assets.pictures` answers and `frost check --costs
/// --json` carries as `pictures`: the keys are in the reference (`assets.pictures`).
pub fn pictures_report(session: &Session) -> Value {
    let pictures = session.pictures();
    let sum = Pictured::of(pictures);
    let each: Vec<Value> = pictures
        .iter()
        .map(|picture| {
            json!({
                "name": picture.name,
                "of": if picture.model { "model" } else { "sprite" },
                "form": if picture.ktx2 { "ktx2" } else { "plain" },
                "width_px": picture.width,
                "height_px": picture.height,
                "levels": picture.levels,
                "in_blocks": picture.in_blocks(),
                "kept": picture.kept,
                "gpu_bytes": picture.gpu_bytes(),
                "gpu_bytes_plain": picture.rgba_bytes(),
                "gpu_bytes_blocks": picture.block_bytes(),
            })
        })
        .collect();
    json!({
        "use": session.pictures_chosen().used(),
        "count": sum.count,
        "in_blocks": sum.in_blocks,
        "could_be_in_blocks": sum.could,
        "kept_as_pixels": KEPT.iter().zip(sum.kept).map(|((why, _), count)| (why.to_string(), json!(count))).collect::<serde_json::Map<_, _>>(),
        "gpu_bytes": sum.gpu_bytes,
        "gpu_bytes_plain": sum.gpu_bytes_plain,
        "gpu_bytes_blocks": sum.gpu_bytes_blocks,
        "line": sum.line(),
        "hint": sum.hint(),
        "pictures": each,
    })
}

pub(crate) fn assets_pictures(
    session: &mut Session,
    _: &crate::catalogue::Args,
) -> Result<Value, crate::RemoteError> {
    Ok(pictures_report(session))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(name: &str, side: u32, levels: u32, ktx2: bool, model: bool) -> Picture {
        let (blocks, kept) = (ktx2 && model, None);
        Picture { name: name.to_owned(), width: side, height: side, levels, ktx2, model, blocks, kept }
    }

    #[test]
    fn a_game_s_pictures_are_summed_as_a_device_holds_them_and_said_in_one_line() {
        // A model's KTX2 picture of 1024 with its 11 levels, a plain one of the same size
        // beside a model (one level), and a sprite's KTX2 picture the game does not ask for in
        // blocks, which is read as RGBA.
        let pictures = [
            picture("art/hull.glb#0", 1024, 11, true, true),
            picture("art/deck.png", 1024, 1, false, true),
            picture("art/sign.ktx2", 64, 1, true, false),
        ];
        let blocks: u64 =
            (0..11).map(|level| u64::from((1024u32 >> level).max(1).div_ceil(4)).pow(2) * 16).sum();
        let rgba: u64 = (0..11).map(|level| u64::from((1024u32 >> level).max(1)).pow(2) * 4).sum();
        assert_eq!((pictures[0].gpu_bytes(), pictures[0].rgba_bytes()), (blocks, rgba));
        assert!(pictures[0].in_blocks() && !pictures[1].in_blocks() && !pictures[2].in_blocks());
        assert_eq!(pictures[2].block_bytes(), Some(64 * 64), "a sprite's could be, asked for");
        let sum = Pictured::of(&pictures);
        let (deck, sign) = (1024 * 1024 * 4, 64 * 64 * 4);
        assert_eq!((sum.count, sum.in_blocks, sum.could, sum.could_sprites), (3, 1, 2, 1));
        assert_eq!(sum.gpu_bytes, blocks + deck + sign);
        assert_eq!(sum.gpu_bytes_plain, rgba + deck + sign);
        assert_eq!(sum.gpu_bytes_blocks, blocks + deck / 4 + sign / 4);
        assert_eq!(
            sum.line(),
            "pictures: 1 of 3 pictures in blocks (KTX2): 5,608,816 bytes of graphics memory, 9,803,092 with plain pictures"
        );
        assert_eq!(sum.hint(), None, "a game with a picture in blocks knows of them");
        // A model's picture with a side that is no whole blocks stays RGBA, as the reader
        // makes it; a sprite's ends in blocks that run past it.
        assert_eq!(picture("art/odd.glb#0", 30, 1, true, true).gpu_bytes(), 30 * 30 * 4);
        let odd = Picture { blocks: true, ..picture("art/odd.png", 30, 1, true, false) };
        assert_eq!((odd.in_blocks(), odd.gpu_bytes()), (true, 8 * 8 * 16));
    }

    #[test]
    fn a_game_with_none_in_blocks_is_told_what_they_would_save_only_when_it_is_much() {
        let small = Pictured::of(&[picture("art/a.glb#0", 1024, 11, false, true)]);
        assert_eq!(small.line(), "pictures: 1, none in blocks: 5,592,404 bytes of graphics memory");
        assert_eq!(small.hint(), None, "4 MB less is not worth a line");
        let large: Vec<Picture> =
            (0..6).map(|at| picture(&format!("art/hull.glb#{at}"), 2048, 12, false, true)).collect();
        let said = Pictured::of(&large).hint().unwrap();
        assert_eq!(
            said,
            "the 6 pictures not in blocks would take 100,663,128 bytes of graphics memory less in them (33,554,592 in all, not 134,217,720): see `frost reference optimize` (Graphics memory)"
        );
        assert_eq!(Pictured::of(&[]).line(), "pictures: none");
        // A 2D game's: its sprites' pictures, and which way to ask.
        let sprites: Vec<Picture> =
            (0..2).map(|at| picture(&format!("art/bg{at}.png"), 2048, 1, false, false)).collect();
        assert!(Pictured::of(&sprites).hint().unwrap().contains("2 of them a sprite's picture or an atlas, which `sprites = \"blocks\"` under `[pictures]` makes into blocks"));
    }

    #[test]
    fn a_sprite_s_picture_in_blocks_counts_so_and_one_kept_as_pixels_says_why() {
        let blocks = Picture { blocks: true, ktx2: true, ..picture("art/key.png", 256, 1, false, false) };
        let pixel_art_again =
            || Picture { kept: Some("faithful"), ..picture("art/hero.png", 64, 1, false, false) };
        let pixel_art = pixel_art_again();
        let odd = Picture { blocks: true, ktx2: true, ..picture("art/odd.png", 30, 1, false, false) };
        let sum = Pictured::of(&[blocks, pixel_art, odd]);
        assert_eq!((sum.in_blocks, sum.could, sum.kept), (2, 0, [1, 0, 0, 0]));
        assert_eq!(sum.gpu_bytes, 256 * 256 + 64 * 64 * 4 + 8 * 8 * 16);
        assert_eq!(
            sum.line(),
            "pictures: 2 of 3 pictures in blocks (KTX2): 82,944 bytes of graphics memory, 282,128 with plain pictures; 1 asked for in blocks kept as pixels (blocks would change them too much)"
        );
        let lit = Picture { kept: Some("normal"), ..picture("art/wall.png", 64, 1, false, false) };
        let sum = Pictured::of(&[pixel_art_again(), lit]);
        assert_eq!(sum.kept, [1, 1, 0, 0]);
        assert!(
            sum.line().ends_with("; 2 asked for in blocks kept as pixels (1 blocks would change them too much, 1 drawn with a normal map)"),
            "{}",
            sum.line()
        );
    }
}
