//! A 2D picture made into blocks for the cook: a KTX2 file of UASTC blocks (one level,
//! Zstandard; a model's picture with every level, [`make_levels`]), which a player makes into the device's own blocks as the game loads (ASTC,
//! BC7, ETC2; RGBA where it has none: `ktx2.rs`), a quarter of the graphics memory of RGBA.
//!
//! Blocks of 4 by 4 pixels hold two or three colours' lines each, so a picture with many
//! hard edges inside a block (small pixel art) comes back changed. The cook decodes what it
//! made and keeps the picture's pixels where blocks are not faithful to them, by the
//! [`Faithful`] the game asks for. Measured (7 Dec 2026, the encoder in `basis/encoder`):
//! painted key art 47 to 49 dB with the worst channel of a seen pixel 49 to 58 levels off,
//! painted grounds 59 dB, a 128 by 16 pixel-art hero 31 dB and 187 levels.
//!
//! The number compared is over every channel of every pixel, a colour's error weighted by
//! how much the pixel is seen (the larger alpha of the two), so the colour under a clear
//! pixel counts for nothing; alpha counts as it is.

/// How strictly a picture made into blocks is held to its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faithful {
    /// A game that blends pictures (`filter = "linear"`): at least [`LEAST_DB`] dB.
    Linear,
    /// A game that shows pictures by the nearest pixel, often magnified (pixel art): no
    /// channel of a seen pixel more than [`MOST_LEVELS`] levels off.
    Nearest,
    /// Blocks whatever they change: the game named the picture in `ktx2`.
    Any,
    /// A model's colour pictures in ETC1S, far fewer bytes and visibly blockier, held to
    /// [`SMALL_DB`]; its data as [`Faithful::Linear`] holds it (`models = "small"`).
    Small,
}

/// The least peak signal-to-noise ratio a picture of a blending game keeps in blocks.
pub const LEAST_DB: f64 = 40.0;
/// The most levels a channel of a seen pixel may move in a game that samples by the nearest pixel.
pub const MOST_LEVELS: u8 = 8;

impl Faithful {
    /// Its name in a cook's key and a profile.
    pub fn name(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Nearest => "nearest",
            Self::Any => "any",
            Self::Small => "small",
        }
    }

    /// The one named `name`.
    pub fn named(name: &str) -> Option<Self> {
        [Self::Linear, Self::Nearest, Self::Any, Self::Small]
            .into_iter()
            .find(|faithful| faithful.name() == name)
    }
}

/// How far blocks moved a picture from its pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    /// Peak signal-to-noise ratio in dB; infinite for none.
    pub db: f64,
    /// The most levels a channel of a seen pixel moved.
    pub worst: u8,
}

impl Moved {
    /// Whether this is faithful enough.
    pub fn kept_by(self, faithful: Faithful) -> bool {
        match faithful {
            Faithful::Linear | Faithful::Small => self.db >= LEAST_DB,
            Faithful::Nearest => self.worst <= MOST_LEVELS,
            Faithful::Any => true,
        }
    }
}

#[cfg(feature = "cook")]
/// How far `made` is from `was`, both RGBA of one size.
pub fn moved(was: &[u8], made: &[u8]) -> Moved {
    let (mut sum, mut worst, mut count) = (0u64, 0u8, 0u64);
    for (a, b) in was.as_chunks::<4>().0.iter().zip(made.as_chunks::<4>().0) {
        let seen = u32::from(a[3].max(b[3]));
        for channel in 0..4 {
            let off = u32::from(a[channel].abs_diff(b[channel]));
            let off = if channel < 3 { (off * seen + 127) / 255 } else { off };
            sum += u64::from(off * off);
            worst = worst.max(off as u8);
            count += 1;
        }
    }
    let db = match sum {
        0 => f64::INFINITY,
        _ => 10.0 * (255.0f64 * 255.0 / (sum as f64 / count.max(1) as f64)).log10(),
    };
    Moved { db, worst }
}

#[cfg(feature = "cook")]
/// What the cook made of a picture asked for in blocks.
#[derive(Clone, Debug, PartialEq)]
pub enum Made {
    /// A KTX2 file of its blocks.
    Blocks(Vec<u8>),
    /// Blocks move it more than the game lets them: kept as pixels.
    Unfaithful(Moved),
}

#[cfg(feature = "cook")]
/// The picture `width` by `height` (RGBA, straight alpha, the top row first) made into
/// blocks, held to it by `faithful`. A side that is no whole number of 4 pixels ends in
/// blocks that run past it, which the encoder fills with the picture's edge again: the file
/// says the picture's own size, and whoever draws it reads no further (`ktx2::padded`).
/// The error is the encoder's failure, which no picture a tool reads should meet.
pub fn make(width: u32, height: u32, rgba: &[u8], faithful: Faithful) -> Result<Made, String> {
    encoded(width, height, (1, true), rgba, faithful)
}

/// What a model's picture is to its material, which says how its blocks are held to it
/// (with `models = "blocks"`; a sprite's are held as ever, [`moved`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A base colour or a glow: sRGB, at least [`COLOUR_DB`] over its seen colour.
    Colour,
    /// A normal map: at most [`NORMAL_DEGREES`] off on average.
    Normal,
    /// Metal and roughness, or occlusion: linear, at least [`DATA_DB`].
    Data,
}

/// The least a model's colour picture keeps in blocks, over red, green and blue.
pub const COLOUR_DB: f64 = 40.0;
/// The least a model's data picture keeps (a real metal and roughness picture of 1024 is
/// 38.6 dB in UASTC, measured 13 Dec 2026, and looks as it was).
pub const DATA_DB: f64 = 36.0;
/// The most a normal map's normals turn on average in blocks (a real one of 512 is 1.25°).
pub const NORMAL_DEGREES: f64 = 2.0;
/// The least a colour picture keeps in ETC1S (`Faithful::Small`): below it ETC1S has lost
/// the picture, not only blurred it (noise falls to 15 dB).
pub const SMALL_DB: f64 = 30.0;
/// The ETC1S quality `Faithful::Small` asks for (1 to 255): 192 measured best for its bytes.
#[cfg(feature = "cook")]
const SMALL_QUALITY: u32 = 192;

#[cfg(feature = "cook")]
/// Peak signal-to-noise ratio over red, green and blue of every pixel, each weighted by how
/// much it is seen (the larger alpha), and over alpha too where the picture is not opaque:
/// an opaque picture's alpha comes back exact, and counting it would raise every number.
pub fn rgb_db(was: &[u8], made: &[u8]) -> f64 {
    let opaque = was.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255);
    let (mut sum, mut count) = (0u64, 0u64);
    for (a, b) in was.as_chunks::<4>().0.iter().zip(made.as_chunks::<4>().0) {
        let seen = u32::from(a[3].max(b[3]));
        for channel in 0..if opaque { 3 } else { 4 } {
            let off = u32::from(a[channel].abs_diff(b[channel]));
            let off = if channel < 3 { (off * seen + 127) / 255 } else { off };
            sum += u64::from(off * off);
            count += 1;
        }
    }
    match sum {
        0 => f64::INFINITY,
        _ => 10.0 * (255.0f64 * 255.0 / (sum as f64 / count.max(1) as f64)).log10(),
    }
}

#[cfg(feature = "cook")]
/// The mean angle in degrees between the normals two normal maps hold, pixel by pixel.
pub fn mean_degrees(was: &[u8], made: &[u8]) -> f64 {
    let normal = |p: &[u8; 4]| [0, 1, 2].map(|at| f64::from(p[at]) / 127.5 - 1.0);
    let (mut sum, mut count) = (0.0, 0u64);
    for (a, b) in was.as_chunks::<4>().0.iter().zip(made.as_chunks::<4>().0) {
        let (a, b) = (normal(a), normal(b));
        let dot: f64 = (0..3).map(|at| a[at] * b[at]).sum();
        let lengths =
            (0..3).map(|at| a[at] * a[at]).sum::<f64>() * (0..3).map(|at| b[at] * b[at]).sum::<f64>();
        sum += (dot / lengths.sqrt().max(1e-12)).clamp(-1.0, 1.0).acos().to_degrees();
        count += 1;
    }
    sum / count.max(1) as f64
}

#[cfg(feature = "cook")]
/// A model's picture made into blocks with every level it has ([`crate::Texture`]: level 0
/// and its `mips`, as the cook made them, so the levels are the bytes the plain picture
/// would have), a colour in sRGB and the rest linear, held to level 0 by its `kind`
/// ([`Kind`]) as `faithful` asks: `Any` whatever they change; `Small` a colour in ETC1S
/// held to [`SMALL_DB`]. A picture whose side is no whole number of 4 pixels is not made
/// into blocks (`Made::Unfaithful` with nothing moved): a model's part reads its picture
/// from edge to edge, so a device would hold it as its pixels anyway (`ktx2::made`).
pub fn make_levels(texture: &crate::Texture, kind: Kind, faithful: Faithful) -> Result<Made, String> {
    let crate::Texture { width, height, .. } = *texture;
    let kept = Made::Unfaithful(Moved { db: f64::INFINITY, worst: 0 });
    if !width.is_multiple_of(4) || !height.is_multiple_of(4) {
        return Ok(kept);
    }
    let levels = [texture.rgba.as_slice(), &texture.mips.concat()].concat();
    let small = match (faithful, kind) {
        (Faithful::Small, Kind::Colour) => SMALL_QUALITY,
        _ => 0,
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8) as u32;
    let count = 1 + texture.mips.len() as u32;
    let file =
        crate::basis::encode_on((threads, small), width, height, (count, kind == Kind::Colour), &levels)
            .ok_or("it could not be made into blocks by Basis Universal's encoder")?;
    let (_, _, back) = crate::ktx2::decode(&file)?;
    let db = rgb_db(&texture.rgba, &back);
    let held = match (faithful, kind) {
        (Faithful::Any, _) => true,
        (_, Kind::Normal) => mean_degrees(&texture.rgba, &back) <= NORMAL_DEGREES,
        (_, Kind::Data) => db >= DATA_DB,
        (Faithful::Small, Kind::Colour) => db >= SMALL_DB,
        (_, Kind::Colour) => db >= COLOUR_DB,
    };
    Ok(if held {
        Made::Blocks(file)
    } else {
        Made::Unfaithful(Moved { db, worst: moved(&texture.rgba, &back).worst })
    })
}

#[cfg(feature = "cook")]
/// [`make`] and [`make_levels`]: `rgba` is every level, one after another.
fn encoded(
    width: u32,
    height: u32,
    (levels, colour): (u32, bool),
    rgba: &[u8],
    faithful: Faithful,
) -> Result<Made, String> {
    let file = crate::basis::encode(width, height, levels, colour, rgba)
        .ok_or("it could not be made into blocks by Basis Universal's encoder")?;
    let (_, _, back) = crate::ktx2::decode(&file)?;
    let moved = moved(&rgba[..back.len().min(rgba.len())], &back);
    Ok(match moved.kept_by(faithful) {
        true => Made::Blocks(file),
        false => Made::Unfaithful(moved),
    })
}

#[cfg(feature = "cook")]
/// A picture grown to a whole number of 4 pixels each way with clear pixels to its right
/// and below, which nothing draws: an atlas's page, whose frames say where each picture is
/// and are placed by the page's size, so the page itself is whole blocks.
pub fn padded(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let (wide, high) = (width.next_multiple_of(4), height.next_multiple_of(4));
    if (wide, high) == (width, height) {
        return (width, height, rgba.to_vec());
    }
    let mut out = vec![0u8; (wide * high * 4) as usize];
    for (row, line) in rgba.chunks_exact((width * 4) as usize).enumerate() {
        let at = row * (wide * 4) as usize;
        out[at..at + line.len()].copy_from_slice(line);
    }
    (wide, high, out)
}

#[cfg(all(test, feature = "cook"))]
mod tests {
    use super::*;

    /// A painted picture: smooth, so blocks hold it.
    fn smooth(width: u32, height: u32) -> Vec<u8> {
        (0..width * height)
            .flat_map(|at| {
                let (x, y) = (at % width, at / width);
                [(x * 255 / width) as u8, (y * 255 / height) as u8, 128, 255]
            })
            .collect()
    }

    /// Pixel art: a different hard colour every pixel, which no block can hold.
    fn noisy(width: u32, height: u32) -> Vec<u8> {
        let mut seed = 7u32;
        (0..width * height * 4)
            .map(|at| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                if at % 4 == 3 {
                    255
                } else {
                    (seed >> 16) as u8
                }
            })
            .collect()
    }

    #[test]
    fn a_smooth_picture_goes_into_blocks_and_comes_back_near_its_pixels() {
        let rgba = smooth(64, 32);
        let Made::Blocks(file) = make(64, 32, &rgba, Faithful::Linear).unwrap() else { panic!("in blocks") };
        assert!(crate::ktx2::is(&file));
        assert_eq!(crate::ktx2::head(&file).unwrap(), crate::ktx2::Head { width: 64, height: 32, levels: 1 });
        let (_, _, back) = crate::ktx2::decode(&file).unwrap();
        assert!(moved(&rgba, &back).db >= LEAST_DB);
        assert_eq!(
            make(64, 32, &rgba, Faithful::Linear).unwrap(),
            Made::Blocks(file),
            "the same bytes again"
        );
    }

    #[test]
    fn a_picture_blocks_change_too_much_keeps_its_pixels_unless_named() {
        let rgba = noisy(32, 32);
        for faithful in [Faithful::Linear, Faithful::Nearest] {
            assert!(matches!(make(32, 32, &rgba, faithful).unwrap(), Made::Unfaithful(_)), "{faithful:?}");
        }
        assert!(matches!(make(32, 32, &rgba, Faithful::Any).unwrap(), Made::Blocks(_)));
    }

    #[test]
    fn a_picture_of_no_whole_blocks_goes_into_them_and_keeps_its_size() {
        let rgba = smooth(30, 18);
        let Made::Blocks(file) = make(30, 18, &rgba, Faithful::Linear).unwrap() else { panic!("in blocks") };
        assert_eq!(crate::ktx2::head(&file).unwrap(), crate::ktx2::Head { width: 30, height: 18, levels: 1 });
        let (width, height, back) = crate::ktx2::decode(&file).unwrap();
        assert_eq!((width, height, back.len()), (30, 18, 30 * 18 * 4));
        assert!(moved(&rgba, &back).db >= LEAST_DB);
        // On a device: 8 by 5 blocks, the picture's own size said with them.
        let made = crate::ktx2::padded(&file, crate::ktx2::Into::Bc7).unwrap();
        assert_eq!((made.width, made.height, made.levels[0].len()), (30, 18, 8 * 5 * 16));
    }

    #[test]
    fn the_colour_under_a_clear_pixel_does_not_count_and_a_page_is_padded_with_clear_pixels() {
        assert_eq!(moved(&[9, 9, 9, 0], &[200, 0, 50, 0]), Moved { db: f64::INFINITY, worst: 0 });
        assert_eq!(moved(&[0, 0, 0, 255], &[8, 0, 0, 255]).worst, 8);
        let (w, h, page) = padded(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!((w, h, page.len()), (4, 4, 64));
        assert_eq!(
            (&page[..8], page[8..].iter().all(|byte| *byte == 0)),
            (&[1, 2, 3, 4, 5, 6, 7, 8][..], true)
        );
    }

    #[test]
    fn a_model_picture_goes_into_blocks_with_every_level_the_same_bytes_on_any_thread() {
        let colour = crate::Texture::made(64, 32, smooth(64, 32), true, 0);
        let Made::Blocks(file) = make_levels(&colour, Kind::Colour, Faithful::Linear).unwrap() else {
            panic!("in blocks")
        };
        let head = crate::ktx2::head(&file).unwrap();
        assert_eq!(
            head,
            crate::ktx2::Head { width: 64, height: 32, levels: 7 },
            "every level down to 1 by 1"
        );
        // The levels in the file are the cook's own (`texture.rs`), each near what it holds.
        let made = crate::ktx2::made(&file, 0, crate::ktx2::Into::Rgba8).unwrap();
        assert_eq!(made.levels.len(), 1 + colour.mips.len());
        for (level, (back, was)) in made.levels[1..].iter().zip(&colour.mips).enumerate() {
            let db = moved(was, back).db;
            assert!(db >= LEAST_DB, "level {} is {db:.1} dB from the cook's own", level + 1);
        }
        // The same bytes made at once on eight threads, and again on this one.
        let at_once: Vec<Made> = std::thread::scope(|scope| {
            let made: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| make_levels(&colour, Kind::Colour, Faithful::Linear).unwrap()))
                .collect();
            made.into_iter().map(|thread| thread.join().unwrap()).collect()
        });
        assert!(
            at_once.iter().all(|made| *made == Made::Blocks(file.clone())),
            "the same bytes on any thread"
        );
        // And the encoder's own threads: one, two or eight share its blocks to the same bytes.
        let big = crate::Texture::made(256, 128, smooth(256, 128), true, 0);
        let levels = [big.rgba.clone(), big.mips.concat()].concat();
        let on = |threads| crate::basis::encode_on((threads, 0), 256, 128, (9, true), &levels).unwrap();
        let one = on(1);
        assert!(on(2) == one && on(8) == one, "the same bytes on any number of the encoder's threads");
        // Data is weighed otherwise than a colour: another file of the same pixels.
        let data = crate::Texture { colour: false, ..colour.clone() };
        let Made::Blocks(other) = make_levels(&data, Kind::Data, Faithful::Linear).unwrap() else {
            panic!("in blocks")
        };
        assert_ne!(other, file, "a colour in sRGB, data linear");
    }

    #[test]
    fn a_model_picture_of_no_whole_blocks_keeps_its_pixels() {
        let odd = crate::Texture::made(30, 18, smooth(30, 18), true, 0);
        assert!(matches!(make_levels(&odd, Kind::Colour, Faithful::Any).unwrap(), Made::Unfaithful(_)));
    }

    #[test]
    fn a_small_model_s_colour_is_etc1s_far_smaller_and_its_data_stays_uastc() {
        // A painted surface: smooth, with a grain of a few levels.
        let grain = noisy(128, 128);
        let painted: Vec<u8> = smooth(128, 128)
            .iter()
            .zip(&grain)
            .enumerate()
            .map(|(at, (base, grain))| if at % 4 == 3 { 255 } else { base.saturating_add(grain % 8) })
            .collect();
        let colour = crate::Texture::made(128, 128, painted, true, 0);
        let made = |kind, faithful| match make_levels(&colour, kind, faithful).unwrap() {
            Made::Blocks(file) => file,
            other => panic!("{kind:?} {faithful:?}: {other:?}"),
        };
        let (small, whole) = (made(Kind::Colour, Faithful::Small), made(Kind::Colour, Faithful::Linear));
        assert!(small.len() * 2 < whole.len(), "ETC1S {} against UASTC {}", small.len(), whole.len());
        assert_eq!(
            made(Kind::Data, Faithful::Small),
            made(Kind::Data, Faithful::Linear),
            "data is UASTC either way"
        );
        // Noise no block holds: a colour's gate keeps its pixels, as a normal's does.
        let noise = crate::Texture::made(32, 32, noisy(32, 32), true, 0);
        for kind in [Kind::Colour, Kind::Normal, Kind::Data] {
            assert!(
                matches!(make_levels(&noise, kind, Faithful::Linear).unwrap(), Made::Unfaithful(_)),
                "{kind:?}"
            );
        }
        // An opaque picture's alpha, which comes back exact, is not counted.
        let flat = [10u8, 20, 30, 255].repeat(16);
        let mut off = flat.clone();
        off[0] = 20;
        assert!(rgb_db(&flat, &off) < moved(&flat, &off).db, "alpha left out of an opaque picture");
        assert!(mean_degrees(&[128, 128, 255, 255], &[128, 128, 255, 255]) < 1e-9);
    }
}
