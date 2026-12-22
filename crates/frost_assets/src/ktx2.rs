//! KTX2 pictures of Basis Universal's two kinds (ETC1S and UASTC): a file whose levels are
//! made, as the game loads, into whatever blocks the device reads. The container is read
//! and checked here; what is inside the levels is the transcoder's (`basis.rs`).
//!
//! Every number of the file that says how much to allocate or where to read is checked
//! here before the transcoder sees the file.

/// What every refusal of a KTX2 file has in it, after "it" or the picture's name (`E0538`).
pub use crate::KTX2_REFUSED;

const MAGIC: [u8; 12] = [0xab, b'K', b'T', b'X', b' ', b'2', b'0', 0xbb, 0x0d, 0x0a, 0x1a, 0x0a];
const HEADER: usize = 80;
/// The longest side read: the longest texture the engine's devices are asked for. A larger one
/// is refused here, before anything is allocated for it, so that a file of a few hundred
/// bytes cannot ask for gigabytes.
const SIDE: u32 = 8192;

/// What a level is made into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Into {
    /// RGBA, eight bits a channel.
    Rgba8,
    /// ASTC blocks of 4 by 4.
    Astc,
    /// BC7 blocks.
    Bc7,
    /// ETC2 blocks with EAC alpha.
    Etc2,
}

impl Into {
    /// The bytes of a level `width` by `height`.
    pub(crate) fn bytes(self, width: u32, height: u32) -> usize {
        match self {
            Self::Rgba8 => width as usize * height as usize * 4,
            _ => width.div_ceil(4) as usize * height.div_ceil(4) as usize * 16,
        }
    }
}

/// Makes each level of a file this module checked (the number skipped of the largest, what
/// to make them into): each level's bytes, the largest first, or None when the file is
/// damaged.
type Transcode = fn(file: &[u8], skip: u32, into: Into) -> Option<Vec<Vec<u8>>>;

/// The transcoder: Basis Universal's, in C++ (`basis.rs`).
const TRANSCODER: Transcode = crate::basis::levels;

/// What a KTX2 file's header says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    /// Level 0's width in pixels.
    pub width: u32,
    /// Level 0's height in pixels.
    pub height: u32,
    /// How many levels it has.
    pub levels: u32,
}

/// A picture's levels, made into what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The largest level's width in pixels.
    pub width: u32,
    /// The largest level's height in pixels.
    pub height: u32,
    /// What the levels are.
    pub texels: Into,
    /// Each level's bytes, the largest first.
    pub levels: Vec<Vec<u8>>,
}

/// Whether a file is KTX2, by its first bytes.
pub fn is(file: &[u8]) -> bool {
    file.starts_with(&MAGIC)
}

fn refused(why: &str) -> String {
    format!("it {KTX2_REFUSED}{why}")
}

/// [`refused`], for a file that is not whole: with what to do about it.
fn broken(why: &str) -> String {
    refused(&format!("{why}: {AGAIN}"))
}

/// What to do about a KTX2 file that is not whole.
const AGAIN: &str = "copy the file again, or make it again from the picture it came from (a model's pictures are made as it is packed: `gltfpack -i MODEL.glb -o PACKED.glb -cc -tc`)";

/// A number of four bytes, or of the low four of eight whose rest is 0.
fn word(file: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?))
}

fn long(file: &[u8], at: usize) -> Option<usize> {
    let low = word(file, at)?;
    (word(file, at + 4)? == 0).then_some(low as usize)
}

/// Its width and height from its first 28 bytes: what a model that names it is checked
/// with. The rest is checked when it is read.
pub fn size(file: &[u8]) -> Result<(u32, u32), String> {
    match (word(file, 20), word(file, 24)) {
        (Some(width @ 1..=SIDE), Some(height @ 1..=SIDE)) if is(file) => Ok((width, height)),
        _ => Err(refused("with no size, or a side over 8192 pixels, the longest a device is asked for: make it again smaller (gltfpack: `-tl 4096`)")),
    }
}

/// How many levels its first 44 bytes say it has: what [`head`] checks against the file.
pub fn levels_said(file: &[u8]) -> Option<u32> {
    word(file, 40).filter(|_| is(file)).map(|levels| levels.max(1))
}

/// The bytes a level `width` by `height` takes as `texels`.
pub fn bytes(texels: Into, width: u32, height: u32) -> u64 {
    texels.bytes(width, height) as u64
}

/// Checks a whole file and says what it is.
pub fn head(file: &[u8]) -> Result<Head, String> {
    let (width, height) = size(file)?;
    let cut = || broken("that is cut short");
    let number = |at: usize| word(file, at).ok_or_else(cut);
    if number(12)? != 0 {
        return Err(refused("of a kind this does not read: save it as Basis Universal (ETC1S or UASTC)"));
    }
    if number(28)? != 0 || number(32)? > 1 || number(36)? != 1 {
        return Err(refused("that is a volume, an array or a cube; save it as one flat picture"));
    }
    let (levels, packing) = (number(40)?, number(44)?);
    if !(1..=crate::texture::levels(width, height)).contains(&levels) {
        return Err(broken("whose number of levels does not fit its size"));
    }
    // The data format descriptor: its length again, two words, then the colour model.
    let descriptor = number(48)? as usize;
    let model = descriptor.checked_add(12).and_then(|at| file.get(at)).copied().ok_or_else(cut)?;
    // ETC1S is always in BasisLZ; UASTC is as it is or in Zstandard.
    if !matches!((model, packing), (163, 1) | (166, 0 | 2)) {
        return Err(refused("of a kind this does not read: save it as Basis Universal (ETC1S or UASTC)"));
    }
    for level in 0..levels {
        let at = HEADER + level as usize * 24;
        let (Some(offset), Some(length), Some(whole)) =
            (long(file, at), long(file, at + 8), long(file, at + 16))
        else {
            return Err(cut());
        };
        if length == 0 || offset < HEADER || offset.checked_add(length).is_none_or(|end| end > file.len()) {
            return Err(cut());
        }
        // UASTC is sixteen bytes a block, so what a level unpacks to is known.
        let (w, h) = crate::texture::level_size(width, height, level);
        if model == 166 && whole != Into::Bc7.bytes(w, h) {
            return Err(broken("one level of which is not the bytes its size takes"));
        }
    }
    Ok(Head { width, height, levels })
}

/// Makes the file's levels, but the `skip` largest, into `texels`, or into RGBA when the
/// size is no whole number of blocks.
pub fn made(file: &[u8], skip: u32, texels: Into) -> Result<Made, String> {
    made_by(TRANSCODER, file, skip, texels, false)
}

/// One level of the file alone, the one after the `skip` largest, made into `texels` as it
/// is given: the bytes [`made`] gives for that level when it makes them into `texels` too.
/// For a picture drawn from fewer levels than its file has, a level at a time.
pub fn level(file: &[u8], skip: u32, texels: Into) -> Result<Vec<u8>, String> {
    let head = head(file)?;
    if skip >= head.levels {
        return Err(refused("with fewer levels than are asked of it"));
    }
    let (width, height) = crate::texture::level_size(head.width, head.height, skip);
    let made = crate::basis::run(file, skip, 1, texels).and_then(|mut levels| levels.pop());
    made.filter(|level| level.len() == texels.bytes(width, height)).ok_or_else(|| broken("that is damaged"))
}

/// Makes a 2D picture's one level into `texels` whatever its size: where a side is no whole
/// number of 4 pixels its last blocks run past it, holding the picture's edge again, and
/// the size said is the picture's own. Whoever draws it puts whole blocks on the device
/// and reads no further than the picture (a sprite; a model's part reads its picture from
/// edge to edge, which is why [`made`] gives it pixels).
pub fn padded(file: &[u8], texels: Into) -> Result<Made, String> {
    made_by(TRANSCODER, file, 0, texels, true)
}

fn made_by(transcode: Transcode, file: &[u8], skip: u32, texels: Into, pad: bool) -> Result<Made, String> {
    let head = head(file)?;
    if skip >= head.levels {
        return Err(refused("with fewer levels than the cooked model skips"));
    }
    let (width, height) = crate::texture::level_size(head.width, head.height, skip);
    let whole = width.is_multiple_of(4) && height.is_multiple_of(4);
    let texels = if whole || (pad && head.levels == 1) { texels } else { Into::Rgba8 };
    let levels = transcode(file, skip, texels).ok_or_else(|| broken("that is damaged"))?;
    let fits = levels.iter().enumerate().all(|(at, level)| {
        let (w, h) = crate::texture::level_size(width, height, at as u32);
        level.len() == texels.bytes(w, h)
    });
    if !fits || levels.len() as u32 != head.levels - skip {
        return Err(broken("that is damaged"));
    }
    Ok(Made { width, height, texels, levels })
}

/// Level 0 alone as RGBA bytes, for what reads a picture's pixels: a sprite, a sky.
pub fn decode(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut made = made(file, 0, Into::Rgba8)?;
    Ok((made.width, made.height, made.levels.swap_remove(0)))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A UASTC file of `width` by `height` with `levels` levels of zeros: its container is
    /// right, and nothing here looks at what is in a level.
    pub(crate) fn file(width: u32, height: u32, levels: u32) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        let descriptor = (HEADER + levels as usize * 24) as u32;
        for number in [0, 1, width, height, 0, 0, 1, levels, 0, descriptor, 44, 0, 0, 0, 0, 0, 0] {
            out.extend(u32::to_le_bytes(number));
        }
        let mut at = u64::from(descriptor) + 44;
        for level in 0..levels {
            let (w, h) = crate::texture::level_size(width, height, level);
            let bytes = Into::Bc7.bytes(w, h) as u64;
            out.extend([at, bytes, bytes].into_iter().flat_map(u64::to_le_bytes));
            at += bytes;
        }
        out.resize(at as usize, 0);
        out[descriptor as usize + 12] = 166;
        out
    }

    /// Levels of the right sizes, as a transcoder gives them.
    fn zeros(file: &[u8], skip: u32, into: Into) -> Option<Vec<Vec<u8>>> {
        let head = head(file).ok()?;
        let size = |level| crate::texture::level_size(head.width, head.height, level);
        Some((skip..head.levels).map(|at| vec![0; into.bytes(size(at).0, size(at).1)]).collect())
    }

    #[test]
    fn a_file_is_read_and_made_into_blocks_or_into_rgba_where_it_is_no_whole_blocks() {
        let whole = file(16, 8, 5);
        assert!(is(&whole));
        assert_eq!(head(&whole), Ok(Head { width: 16, height: 8, levels: 5 }));
        assert_eq!(size(&whole[..28]), Ok((16, 8)));
        let made = made_by(zeros, &whole, 0, Into::Astc, false).unwrap();
        assert_eq!((made.texels, made.levels.len(), made.levels[0].len()), (Into::Astc, 5, 128));
        let half = made_by(zeros, &whole, 1, Into::Bc7, false).unwrap();
        assert_eq!((half.width, half.height, half.texels, half.levels.len()), (8, 4, Into::Bc7, 4));
        let quarter = made_by(zeros, &whole, 2, Into::Bc7, false).unwrap();
        assert_eq!((quarter.width, quarter.height, quarter.texels), (4, 2, Into::Rgba8));
        assert!(made_by(|_, _, _| None, &whole, 0, Into::Bc7, false).unwrap_err().contains("damaged"));
        assert!(made_by(|_, _, _| Some(vec![]), &whole, 0, Into::Bc7, false)
            .unwrap_err()
            .contains("damaged"));
    }

    #[test]
    fn a_bad_file_says_what_is_wrong_with_its_code() {
        let with = |at: usize, byte: u8| {
            let mut bad = file(16, 8, 5);
            bad[at] = byte;
            bad
        };
        let cases = [
            (with(12, 37), "Basis Universal"),
            (with(28, 2), "a volume"),
            (with(36, 6), "a cube"),
            (with(40, 9), "number of levels"),
            (with(20, 0), "no size"),
            (with(26, 1), "8192"),
            (with(HEADER + 5 * 24 + 12, 1), "Basis Universal"),
            (with(HEADER + 16, 1), "not the bytes"),
            (with(HEADER + 7, 1), "cut short"),
            (file(16, 8, 5)[..200].to_vec(), "cut short"),
            (file(16, 8, 5)[..100].to_vec(), "cut short"),
        ];
        for (bad, why) in cases {
            let said = head(&bad).unwrap_err();
            assert!(said.contains(why), "{why}: {said}");
            assert_eq!(crate::refusal_code(&said), "E0538", "{said}");
        }
    }
}
