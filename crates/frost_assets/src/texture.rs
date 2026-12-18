//! A cooked picture: what the `image` importer makes of a PNG file, and what a model's
//! pictures inside it become.
//!
//! ```text
//! "VTEX"            4 bytes
//! version           u32, little-endian: 2
//! width, height     u32 each: level 0's
//! levels            u32: 1, level 0 alone (a 2D picture); or level 0 and each half of
//!                   the one before, down to 1 by 1 (a model's picture)
//! format            u8: 1, RGBA with eight bits a channel; 2, level 0 as a PNG file;
//!                   3, a KTX2 file, whose own levels are the picture's
//! colour            u8: 1, a colour (sampled through an sRGB view); 0, data (linear)
//! alpha             u8: 0, straight (not premultiplied)
//! skipped           u8: 0; in format 3, how many of the file's largest levels are left out
//!                   (width, height and levels are those of what is left)
//! format 1:         each level, its width × height × 4 bytes, the top row first; a level
//!                   is half the one before, rounded down, and never less than 1
//! format 2:         level 0 as a PNG file (eight bits a channel, RGBA), to its end; the
//!                   further levels are made when it is read, by the same function the
//!                   cook makes them with, so they are the bytes format 1 would hold
//! format 3:         the KTX2 file as it was given, to its end (`ktx2.rs`)
//! ```
//!
//! Format 3 is a KTX2 picture on every profile: it is made into what the device reads as
//! the game loads. Format 2 is how a model's picture is cooked for the web and phone profiles, where
//! what is downloaded counts more than the moment its levels take to make: the Spin Top's
//! three pictures are 12.7 MB so, where their levels are 69.8 MB as format 1.
//!
//! A 2D picture is level 0 alone, the pixels as decoded, for every profile: a sprite
//! draws the same on every target. A model's picture is level 0 and its levels; level 0
//! is the picture as decoded, unless the profile caps its size ([`most_for`]: `web` and
//! `phone`, 2048 on the longest side), when it is halved until it fits. Each further
//! level is the one before averaged two by two (where a side is 1 long, two by one),
//! weighted by alpha so a see-through pixel lends no colour; a colour is averaged in
//! linear light, through a table of the sRGB curve in whole numbers, so every machine
//! makes the same bytes; data is averaged as it is. A side of odd length loses its last
//! row or column at the next level, as a rounded-down half does.

const MAGIC: &[u8; 4] = b"VTEX";
const VERSION: u32 = 2;
const HEADER: usize = 24;

/// A picture as eight bits a channel of red, green, blue and alpha, straight alpha, the
/// top row first, with its smaller levels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    /// Level 0's width in pixels.
    pub width: u32,
    /// Level 0's height in pixels.
    pub height: u32,
    /// Level 0: `width × height × 4` bytes.
    pub rgba: Vec<u8>,
    /// Whether it is a colour, sampled through an sRGB view, rather than data.
    pub colour: bool,
    /// The levels after level 0, each half the one before, down to 1 by 1; none for a 2D
    /// picture.
    pub mips: Vec<Vec<u8>>,
}

/// Whether a model's pictures are cooked packed for `profile` (format 2, level 0 as a PNG
/// file): for `web` and `phone`, where what is downloaded counts most.
#[cfg(feature = "cook")]
pub fn packed_for(profile: &str) -> bool {
    matches!(profile, "web" | "phone")
}

/// The longest side a model's picture may have for `profile`: 2048 for `web` and
/// `phone`; 0, no cap, for the rest.
#[cfg(feature = "cook")]
pub fn most_for(profile: &str) -> u32 {
    match profile {
        "web" | "phone" => 2048,
        _ => 0,
    }
}

/// The size of level `level` of a picture `width` by `height`.
pub fn level_size(width: u32, height: u32, level: u32) -> (u32, u32) {
    ((width >> level).max(1), (height >> level).max(1))
}

/// How many levels a picture with all of them has, level 0 included.
pub fn levels(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// The sRGB curve as linear light in sixteen bits, for each of the 256 byte values:
/// written out, so no machine's `powf` can make it otherwise (a test holds it to the
/// curve).
const LINEAR: [u16; 256] = [
    0, 20, 40, 60, 80, 99, 119, 139, 159, 179, 199, 219, 241, 264, 288, 313, 340, 367, 396, 427, 458, 491,
    526, 562, 599, 637, 677, 718, 761, 805, 851, 898, 947, 997, 1048, 1101, 1156, 1212, 1270, 1330, 1391,
    1453, 1517, 1583, 1651, 1720, 1790, 1863, 1937, 2013, 2090, 2170, 2250, 2333, 2418, 2504, 2592, 2681,
    2773, 2866, 2961, 3058, 3157, 3258, 3360, 3464, 3570, 3678, 3788, 3900, 4014, 4129, 4247, 4366, 4488,
    4611, 4736, 4864, 4993, 5124, 5257, 5392, 5530, 5669, 5810, 5953, 6099, 6246, 6395, 6547, 6700, 6856,
    7014, 7174, 7335, 7500, 7666, 7834, 8004, 8177, 8352, 8528, 8708, 8889, 9072, 9258, 9445, 9635, 9828,
    10022, 10219, 10417, 10619, 10822, 11028, 11235, 11446, 11658, 11873, 12090, 12309, 12530, 12754, 12980,
    13209, 13440, 13673, 13909, 14146, 14387, 14629, 14874, 15122, 15371, 15623, 15878, 16135, 16394, 16656,
    16920, 17187, 17456, 17727, 18001, 18277, 18556, 18837, 19121, 19407, 19696, 19987, 20281, 20577, 20876,
    21177, 21481, 21787, 22096, 22407, 22721, 23038, 23357, 23678, 24002, 24329, 24658, 24990, 25325, 25662,
    26001, 26344, 26688, 27036, 27386, 27739, 28094, 28452, 28813, 29176, 29542, 29911, 30282, 30656, 31033,
    31412, 31794, 32179, 32567, 32957, 33350, 33745, 34143, 34544, 34948, 35355, 35764, 36176, 36591, 37008,
    37429, 37852, 38278, 38706, 39138, 39572, 40009, 40449, 40891, 41337, 41785, 42236, 42690, 43147, 43606,
    44069, 44534, 45002, 45473, 45947, 46423, 46903, 47385, 47871, 48359, 48850, 49344, 49841, 50341, 50844,
    51349, 51858, 52369, 52884, 53401, 53921, 54445, 54971, 55500, 56032, 56567, 57105, 57646, 58190, 58737,
    59287, 59840, 60396, 60955, 61517, 62082, 62650, 63221, 63795, 64372, 64952, 65535,
];

/// The byte whose linear light is nearest `light` (sixteen bits), by the table.
fn to_byte(table: &[u16; 256], light: u32) -> u8 {
    let at = table.partition_point(|value| u32::from(*value) < light);
    match at {
        0 => 0,
        256 => 255,
        _ => {
            let (below, above) = (u32::from(table[at - 1]), u32::from(table[at]));
            if light - below <= above - light {
                (at - 1) as u8
            } else {
                at as u8
            }
        }
    }
}

/// `pixels` (`width` by `height`) halved: each pixel of the result the alpha-weighted
/// average of the two by two (or fewer, at an odd edge) under it.
pub(crate) fn halved(pixels: &[u8], width: u32, height: u32, colour: bool) -> (u32, u32, Vec<u8>) {
    let table = &LINEAR;
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (mut sums, mut alpha, mut count) = ([0u64; 3], 0u64, 0u64);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (sx, sy) = (x * 2 + dx, y * 2 + dy);
                if sx >= width || sy >= height {
                    continue;
                }
                let at = ((sy * width + sx) * 4) as usize;
                let a = u64::from(pixels[at + 3]);
                for channel in 0..3 {
                    let value = pixels[at + channel];
                    let light =
                        if colour { u64::from(table[value as usize]) } else { u64::from(value) * 257 };
                    sums[channel] += light * a;
                }
                alpha += a;
                count += 1;
            }
            for sum in sums {
                let light = (sum + alpha / 2).checked_div(alpha).unwrap_or(0) as u32;
                out.push(if colour { to_byte(table, light) } else { ((light + 128) / 257) as u8 });
            }
            out.push(((alpha + count / 2) / count) as u8);
        }
    }
    (w, h, out)
}

/// Every level below level 0 (`width` by `height`), each the one before halved, down to 1
/// by 1: what the cook writes, and what reading format 2 makes again.
fn levels_below(width: u32, height: u32, rgba: &[u8], colour: bool) -> Vec<Vec<u8>> {
    let mut mips = Vec::new();
    let (mut w, mut h) = (width, height);
    let mut level = rgba.to_vec();
    while w > 1 || h > 1 {
        (w, h, level) = halved(&level, w, h, colour);
        mips.push(level.clone());
    }
    mips
}

impl Texture {
    /// A 2D picture's texture: level 0 alone, a colour.
    pub fn picture(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self { width, height, rgba, colour: true, mips: Vec::new() }
    }

    /// A model's picture's texture with every level: level 0 `rgba`, halved first until its
    /// longest side is at most `most` (none with 0).
    pub fn made(width: u32, height: u32, rgba: Vec<u8>, colour: bool, most: u32) -> Self {
        let (mut width, mut height, mut rgba) = (width, height, rgba);
        while most > 0 && width.max(height) > most {
            (width, height, rgba) = halved(&rgba, width, height, colour);
        }
        let mips = levels_below(width, height, &rgba, colour);
        Self { width, height, rgba, colour, mips }
    }

    /// The cooked bytes as format 2: level 0 as a PNG file; the levels below it are made
    /// again when it is read.
    #[cfg(feature = "cook")]
    pub fn to_packed_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER);
        bytes.extend(MAGIC);
        for word in [VERSION, self.width, self.height, 1 + self.mips.len() as u32] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend([2, u8::from(self.colour), 0, 0]);
        bytes.extend(crate::image::encode(self.width, self.height, &self.rgba));
        bytes
    }

    /// The cooked bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let size: usize = self.rgba.len() + self.mips.iter().map(Vec::len).sum::<usize>();
        let mut bytes = Vec::with_capacity(HEADER + size);
        bytes.extend(MAGIC);
        for word in [VERSION, self.width, self.height, 1 + self.mips.len() as u32] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend([1, u8::from(self.colour), 0, 0]);
        bytes.extend(&self.rgba);
        for level in &self.mips {
            bytes.extend(level);
        }
        bytes
    }

    /// The largest level of a cooked texture kept as its levels (format 1) whose sides are
    /// at most `most` (else its smallest), read in place with nothing decoded: its width,
    /// height and RGBA bytes. Each level is the one above averaged in linear light. None for
    /// a texture kept another way.
    pub fn level_within(bytes: &[u8], most: u32) -> Option<(u32, u32, &[u8])> {
        let header = bytes.get(..HEADER).filter(|header| &header[..4] == MAGIC && header[20] == 1)?;
        let word =
            |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        let (width, height, count) = (word(8), word(12), word(16));
        let mut at = HEADER;
        for level in 0..count {
            let (w, h) = level_size(width, height, level);
            let size = (w * h * 4) as usize;
            if w.max(h) <= most || level + 1 == count {
                return Some((w, h, bytes.get(at..at + size)?));
            }
            at += size;
        }
        None
    }

    /// Level 0's width and height, read from a cooked texture's header alone: `None` for
    /// bytes that are not one.
    pub fn size_of(bytes: &[u8]) -> Option<(u32, u32)> {
        let header = bytes.get(..HEADER).filter(|header| &header[..4] == MAGIC)?;
        let word =
            |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        Some((word(8), word(12)))
    }

    /// Its width and height when it is a KTX2 file's cooked bytes (format 3), read from its
    /// header alone: None for any other. A program with no reader for KTX2 knows them so.
    pub fn ktx2_size(bytes: &[u8]) -> Option<(u32, u32)> {
        let format = bytes.get(..HEADER).filter(|header| &header[..4] == MAGIC)?[20];
        (format == 3).then(|| Self::size_of(bytes)).flatten()
    }

    /// A KTX2 file's cooked bytes: the file as it is, with as many of its largest levels
    /// left out as bring its longest side to `most` (0: none), if it has that many.
    #[cfg(feature = "cook")]
    pub fn ktx2_bytes(file: &[u8], colour: bool, most: u32) -> Result<Vec<u8>, String> {
        let head = crate::ktx2::head(file)?;
        let over = |skip: &u32| {
            let (width, height) = level_size(head.width, head.height, *skip);
            most == 0 || width.max(height) <= most
        };
        let skip = (0..head.levels).find(over).unwrap_or(head.levels - 1);
        let (width, height) = level_size(head.width, head.height, skip);
        let mut bytes = Vec::with_capacity(HEADER + file.len());
        bytes.extend(MAGIC);
        for word in [VERSION, width, height, head.levels - skip] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend([3, u8::from(colour), 0, skip as u8]);
        bytes.extend(file);
        Ok(bytes)
    }

    /// The KTX2 file a cooked picture holds (format 3) and how many of its largest levels
    /// are left out; None for one of another format.
    #[cfg(feature = "basis")]
    pub fn ktx2_in(bytes: &[u8]) -> Option<(&[u8], u32)> {
        let header = bytes.get(..HEADER)?;
        let is = &header[..4] == MAGIC && header[4..8] == VERSION.to_le_bytes() && header[20] == 3;
        is.then(|| (&bytes[HEADER..], u32::from(header[23])))
    }

    /// Reads cooked bytes, or says why they are not a texture this engine reads.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let header = bytes.get(..HEADER).ok_or("it is shorter than a texture's header")?;
        if &header[..4] != MAGIC {
            return Err("it is not a cooked texture".to_owned());
        }
        let word =
            |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        let (version, width, height, count) = (word(4), word(8), word(12), word(16));
        #[cfg(feature = "basis")]
        if let Some((file, skip)) = Self::ktx2_in(bytes) {
            let mut made = crate::ktx2::made(file, skip, crate::ktx2::Into::Rgba8)?;
            let rgba = made.levels.remove(0);
            let (width, height) = (made.width, made.height);
            return Ok(Self { width, height, rgba, colour: header[21] == 1, mips: made.levels });
        }
        let chain = count == 1 || count == levels(width, height);
        if version != VERSION || !(1..=2).contains(&header[20]) || header[21] > 1 || header[22] != 0 || !chain
        {
            return Err(format!("it is a texture of version {version} or a form this engine does not read"));
        }
        let colour = header[21] == 1;
        if header[20] == 2 {
            return Self::unpacked(&bytes[HEADER..], (width, height), count, colour);
        }
        let mut at = HEADER;
        let mut parts = Vec::new();
        for level in 0..count {
            let (w, h) = level_size(width, height, level);
            let size = (w * h * 4) as usize;
            let part = bytes.get(at..at + size).ok_or_else(|| format!("it ends inside level {level}"))?;
            parts.push(part.to_vec());
            at += size;
        }
        if at != bytes.len() {
            return Err("it has bytes after its last level".to_owned());
        }
        let rgba = parts.remove(0);
        Ok(Self { width, height, rgba, colour, mips: parts })
    }

    /// Format 2: level 0 read from its PNG file, and the levels below made as the cook makes
    /// them.
    #[cfg(feature = "png")]
    fn unpacked(png: &[u8], size: (u32, u32), count: u32, colour: bool) -> Result<Self, String> {
        let (width, height, rgba) =
            crate::image::decode(png).map_err(|reason| format!("its level 0 {reason}"))?;
        if (width, height) != size {
            return Err(format!("its level 0 is {width} by {height} where it says {} by {}", size.0, size.1));
        }
        let mips = if count > 1 { levels_below(width, height, &rgba, colour) } else { Vec::new() };
        Ok(Self { width, height, rgba, colour, mips })
    }

    #[cfg(not(feature = "png"))]
    fn unpacked(_: &[u8], _: (u32, u32), _: u32, _: bool) -> Result<Self, String> {
        Err("its level 0 is a PNG file, and this program reads none".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_texture_reads_back_as_it_was_written_with_every_level_and_a_wrong_one_says_why() {
        let rgba: Vec<u8> = (0..4 * 2 * 4).map(|at| at as u8).collect();
        let texture = Texture::made(4, 2, rgba.clone(), true, 0);
        assert_eq!((texture.width, texture.height, &texture.rgba), (4, 2, &rgba), "level 0 is the picture");
        assert_eq!(texture.mips.iter().map(Vec::len).collect::<Vec<_>>(), [2 * 4, 4], "2 by 1, then 1 by 1");
        let bytes = texture.to_bytes();
        assert_eq!(&bytes[..4], b"VTEX");
        assert_eq!(Texture::from_bytes(&bytes), Ok(texture));
        assert_eq!(Texture::from_bytes(b"VTEX").unwrap_err(), "it is shorter than a texture's header");
        assert!(Texture::from_bytes(&bytes[..bytes.len() - 1])
            .unwrap_err()
            .starts_with("it ends inside level 2"));
        let mut later = bytes.clone();
        later[4] = 3;
        assert!(Texture::from_bytes(&later).unwrap_err().contains("version 3"));
        let mut two = bytes;
        two[16] = 2;
        assert!(Texture::from_bytes(&two).is_err(), "one level, or all of them");
        let sprite = Texture::picture(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        let bytes = sprite.to_bytes();
        assert_eq!((bytes.len(), bytes[16], bytes[21]), (24 + 8, 1, 1), "one level, a colour");
        assert_eq!(Texture::from_bytes(&bytes), Ok(sprite));
    }

    #[test]
    fn levels_are_averaged_in_linear_light_for_a_colour_as_they_are_for_data_and_weighted_by_alpha() {
        // Black beside white, two by two: half the light is sRGB 188, half the number 128.
        let pixels: Vec<u8> = [[0, 0, 0, 255], [255, 255, 255, 255]].repeat(2).concat();
        let colour = Texture::made(2, 2, pixels.clone(), true, 0);
        assert_eq!(colour.mips[0], [188, 188, 188, 255]);
        let data = Texture::made(2, 2, pixels, false, 0);
        assert_eq!(data.mips[0], [128, 128, 128, 255]);
        // A see-through pixel lends no colour, only its alpha.
        let pixels: Vec<u8> = [[255, 0, 0, 255], [0, 255, 0, 0]].repeat(2).concat();
        assert_eq!(Texture::made(2, 2, pixels, true, 0).mips[0], [255, 0, 0, 128]);
    }

    #[test]
    fn a_profile_s_cap_halves_the_picture_until_it_fits() {
        let big = Texture::made(8, 4, vec![7; 8 * 4 * 4], false, 4);
        assert_eq!((big.width, big.height), (4, 2));
        assert_eq!(big.rgba, vec![7; 4 * 2 * 4]);
        assert_eq!(big.mips.len(), 2);
        assert_eq!(Texture::made(8, 4, vec![7; 8 * 4 * 4], false, 0).width, 8, "no cap");
        assert_eq!((most_for("web"), most_for("phone"), most_for("desktop")), (2048, 2048, 0));
        assert_eq!((levels(1, 1), levels(4096, 4096), levels(5, 2)), (1, 13, 3));
    }

    #[test]
    fn the_table_is_the_srgb_curve() {
        for (byte, light) in LINEAR.iter().enumerate() {
            let c = byte as f64 / 255.0;
            let exact = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } * 65535.0;
            assert!((f64::from(*light) - exact).abs() <= 0.5 + 1e-6, "{byte}");
            assert_eq!(to_byte(&LINEAR, u32::from(*light)), byte as u8, "the byte comes back");
        }
    }

    #[cfg(feature = "cook")]
    #[test]
    fn a_ktx2_picture_is_kept_as_it_is_and_its_largest_levels_left_out_for_a_cap() {
        let file = crate::ktx2::tests::file(16, 8, 5);
        let whole = Texture::ktx2_bytes(&file, true, 0).unwrap();
        assert_eq!(
            (Texture::size_of(&whole), Texture::ktx2_in(&whole)),
            (Some((16, 8)), Some((&file[..], 0)))
        );
        let capped = Texture::ktx2_bytes(&file, true, 8).unwrap();
        assert_eq!((Texture::size_of(&capped), capped[16], capped[23]), (Some((8, 4)), 4, 1));
        let alone = Texture::ktx2_bytes(&crate::ktx2::tests::file(16, 8, 1), true, 8).unwrap();
        assert_eq!(Texture::size_of(&alone), Some((16, 8)), "it has no smaller level");
        assert_eq!(Texture::ktx2_in(&Texture::picture(1, 1, vec![0; 4]).to_bytes()), None);
    }

    #[cfg(feature = "cook")]
    #[test]
    fn a_packed_texture_reads_back_with_the_levels_the_cook_writes_byte_for_byte() {
        // A picture with see-through pixels and a gradient, odd in one side.
        let (width, height) = (13u32, 6u32);
        let rgba: Vec<u8> = (0..width * height)
            .flat_map(|at| {
                [(at * 7) as u8, (at * 13) as u8, (255 - at * 3) as u8, if at % 5 == 0 { 0 } else { 200 }]
            })
            .collect();
        for colour in [true, false] {
            let cooked = Texture::made(width, height, rgba.clone(), colour, 0);
            let packed = cooked.to_packed_bytes();
            assert_eq!((packed[20], Texture::size_of(&packed)), (2, Some((width, height))));
            assert!(packed.len() < cooked.to_bytes().len(), "smaller than its levels as they are");
            assert_eq!(
                Texture::from_bytes(&packed),
                Ok(cooked),
                "colour {colour}: every level, byte for byte"
            );
        }
        let mut broken = Texture::made(2, 2, vec![9; 16], true, 0).to_packed_bytes();
        broken.truncate(HEADER + 8);
        assert!(Texture::from_bytes(&broken).unwrap_err().starts_with("its level 0 "));
    }
}
