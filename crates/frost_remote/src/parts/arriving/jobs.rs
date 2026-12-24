//! What a job does for a picture on its way ([`super`]): reads and decodes the levels asked
//! for, on a worker's thread, or where there are none in a frame's own turn.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use frost_assets::{Head, Texture};
use frost_gfx::Texels;

use crate::source::Behind;

/// What a job made: a run of a picture's levels from `first`, whose size is `size`.
#[derive(Debug, PartialEq)]
pub(in crate::parts) struct Made {
    pub(in crate::parts) size: (u32, u32),
    pub(in crate::parts) texels: Texels,
    pub(in crate::parts) levels: Vec<Vec<u8>>,
    /// How many levels the picture has in all, and where the cache keeps it.
    pub(super) count: u8,
    pub(super) kept: Option<PathBuf>,
}

/// What a job reads.
pub(super) enum What {
    /// Every level, as a game with no view ring has them: a KTX2 file's in `Texels` where
    /// its size is whole blocks.
    Whole(Held, Texels, u8),
    /// A run of levels, a KTX2 file's in `Texels`; the bool, whether a file beside a model is
    /// a colour. The number: which level of the whole picture its first is.
    Run(Held, Texels, bool, u8),
}

/// Where a job has a picture's bytes: in its model's, held; or in the file beside it, read
/// by the first of its jobs that needs it, never on the frame's thread, for the cache may
/// keep it cooked, in the last.
pub(super) enum Held {
    Inside(frost_assets::Shared, Decoded),
    Beside(PathBuf, Behind, Decoded, Option<PathBuf>),
}

/// Level 0 of a picture whose cooked bytes hold it as a file, once a job decoded it: the
/// levels below are another job's, which a page runs in another frame.
pub(super) type Decoded = Mutex<Option<Result<Texture, String>>>;

/// `decoded` with level 0 of `cooked` in it, decoded now when no job has; None for a cooked
/// texture that holds no picture's file.
fn decode<'a>(
    cooked: &[u8],
    decoded: &'a Decoded,
) -> Option<MutexGuard<'a, Option<Result<Texture, String>>>> {
    Texture::head(cooked).filter(|head| matches!(head.format, 2 | 4))?;
    let mut decoded = decoded.lock().unwrap_or_else(PoisonError::into_inner);
    if decoded.is_none() {
        *decoded = Texture::first_level(cooked);
    }
    Some(decoded)
}

/// What a job does, on a worker's thread: the levels `range` of `what`.
pub(super) fn make(what: &What, range: std::ops::Range<u8>) -> Result<Made, String> {
    #[cfg(test)]
    let _running = super::tests::Running::now();
    match what {
        What::Whole(held, wanted, cutoff) => whole(held, *wanted, *cutoff, range.is_empty()),
        What::Run(Held::Inside(cooked, _), texels, _, first) => {
            let head = Texture::head(cooked).ok_or("it is not a cooked texture")?;
            cooked_run(&head, cooked, range, *texels, *first)
        }
        What::Run(Held::Beside(file, bytes, decoded, cached), texels, colour, _) => {
            // Read from its file again where the cache let it go meanwhile (`frost_assets::Cache`).
            if let Some(made) = cached.as_ref().and_then(|cached| kept(cached, range.clone(), None).ok()) {
                return Ok(made);
            }
            let bytes = bytes.as_ref().map_err(String::clone)?;
            // One that was on its way is a cooked texture's file.
            if let Some(head) = Texture::head(bytes) {
                let Some(whole) = decode(bytes, decoded) else {
                    return cooked_run(&head, bytes, range, *texels, 0);
                };
                let whole = whole.as_ref().expect("just decoded").as_ref().map_err(String::clone)?;
                let below = if range.end > 1 { whole.levels_of(bytes) } else { Vec::new() };
                let level = |level: u8| match level {
                    0 => Ok(whole.rgba.clone()),
                    level => below.get(usize::from(level) - 1).cloned().ok_or_else(|| lacks(level)),
                };
                return run(&head, range, level, None);
            }
            #[cfg(feature = "basis")]
            if frost_assets::ktx2::is(bytes) {
                let levels = frost_assets::ktx2::head(bytes)?.levels;
                return ktx2_run(bytes, 0, range, *texels, levels);
            }
            let _ = texels;
            // Through the cache, which keeps it with its levels; else decoded and halved now.
            #[cfg(feature = "protocol")]
            if let Some(cooked) = crate::cooking::picture_levels(file, bytes, *colour) {
                let cooked = cooked?;
                return kept(&cooked, range, Some(cooked.clone()));
            }
            let _ = file;
            let (width, height, rgba) = super::super::atlases::decoded(bytes)?;
            made_run(Texture::made(width, height, rgba, *colour, 0), range)
        }
    }
}

/// The levels `range` of a whole picture, of which the cooked texture `cooked`, whose header is
/// `head`, holds those from `first` on: each read in place, or all made where it is packed.
fn cooked_run(
    head: &Head,
    cooked: &[u8],
    range: std::ops::Range<u8>,
    texels: Texels,
    first: u8,
) -> Result<Made, String> {
    #[cfg(feature = "basis")]
    if let Some((file, skip)) = Texture::ktx2_in(cooked) {
        return ktx2_run(file, skip, range, texels, head.levels);
    }
    let _ = texels;
    let range = range.start.saturating_sub(first)..range.end.saturating_sub(first);
    if head.format != 1 {
        let made = made_run(Texture::from_bytes(cooked)?, range)?;
        return Ok(Made { count: made.count + first, ..made });
    }
    let level = |level| {
        let at = head.level(u32::from(level)).ok_or("it has fewer levels than its header says")?;
        cooked.get(at).map(<[u8]>::to_vec).ok_or_else(|| format!("it ends inside level {level}"))
    };
    run(head, range, level, None)
}

/// The levels `range` of `texture`.
fn made_run(texture: Texture, range: std::ops::Range<u8>) -> Result<Made, String> {
    let (width, height, levels) = (texture.width, texture.height, 1 + texture.mips.len() as u32);
    let head = Head { width, height, levels, format: 1, colour: texture.colour };
    let mut all: Vec<Option<Vec<u8>>> = std::iter::once(texture.rgba).chain(texture.mips).map(Some).collect();
    let level = |level: u8| {
        let taken = all.get_mut(usize::from(level)).and_then(Option::take);
        taken.ok_or_else(|| lacks(level))
    };
    run(&head, range, level, None)
}

/// Why a job has no `level` to give.
fn lacks(level: u8) -> String {
    format!("it has no level {level}")
}

/// The levels `range` of a picture whose header is `head`, each read by `level`.
fn run(
    head: &Head,
    range: std::ops::Range<u8>,
    level: impl FnMut(u8) -> Result<Vec<u8>, String>,
    kept: Option<PathBuf>,
) -> Result<Made, String> {
    let size = frost_assets::level_size(head.width, head.height, u32::from(range.start));
    let count = head.levels.min(250) as u8;
    let levels = (range.start..range.end.min(count)).map(level).collect::<Result<Vec<_>, _>>()?;
    Ok(Made { size, texels: Texels::Rgba8, levels, count, kept })
}

/// The levels `range` of the picture the cache keeps in `file` (VTEX 1, RGBA levels in
/// sequence): its header, then one seek and one read for the run.
pub(super) fn kept(file: &Path, range: std::ops::Range<u8>, kept: Option<PathBuf>) -> Result<Made, String> {
    use std::io::{Read, Seek, SeekFrom};
    let said = |error: std::io::Error| format!("the cache's copy of it could not be read: {error}");
    let mut open = std::fs::File::open(file).map_err(said)?;
    let mut header = [0u8; Head::BYTES];
    open.read_exact(&mut header).map_err(said)?;
    let head = Texture::head(&header).ok_or("the cache's copy of it is not a cooked texture")?;
    let first = head.level(u32::from(range.start)).ok_or("the cache's copy of it has fewer levels")?;
    open.seek(SeekFrom::Start(first.start as u64)).map_err(said)?;
    let level = |level: u8| {
        let at = head.level(u32::from(level)).ok_or("the cache's copy of it has fewer levels")?;
        let mut bytes = vec![0u8; at.len()];
        open.read_exact(&mut bytes).map_err(said)?;
        Ok(bytes)
    };
    run(&head, range, level, kept)
}

/// The levels `range` of a KTX2 file, past the `skip` largest, each made into `texels`.
#[cfg(feature = "basis")]
fn ktx2_run(
    file: &[u8],
    skip: u32,
    range: std::ops::Range<u8>,
    texels: Texels,
    count: u32,
) -> Result<Made, String> {
    let head = frost_assets::ktx2::head(file)?;
    let size = frost_assets::level_size(head.width, head.height, skip + u32::from(range.start));
    let count = count.min(head.levels.saturating_sub(skip)).min(250) as u8;
    let into = super::super::basis::into(texels);
    let levels = (range.start..range.end.min(count))
        .map(|level| frost_assets::ktx2::level(file, skip + u32::from(level), into))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Made { size, texels, levels, count, kept: None })
}

/// Every level of a picture, as a game with no view ring draws it: a KTX2 file's in
/// `wanted` where its size is whole blocks, a cooked one's as cooked, a file beside a model
/// through the cache as its pixels (one level).
/// With `first` nothing but level 0 of one packed as a file is decoded, for the next job.
fn whole(held: &Held, wanted: Texels, cutoff: u8, first: bool) -> Result<Made, String> {
    let file = match held {
        Held::Inside(cooked, decoded) => decode(cooked, decoded).map(|file| (cooked, file)),
        Held::Beside(..) => None,
    };
    if first {
        return Ok(Made { size: (0, 0), texels: Texels::Rgba8, levels: Vec::new(), count: 0, kept: None });
    }
    let bytes = match held {
        Held::Inside(cooked, _) => super::super::meshes::Bytes::Inside(cooked),
        Held::Beside(file, bytes, ..) => {
            let bytes = bytes.as_ref().map_err(String::clone)?;
            super::super::meshes::Bytes::Beside(file, Ok(std::borrow::Cow::Borrowed(&bytes[..])))
        }
    };
    #[cfg(feature = "basis")]
    if let Some(packed) = super::super::basis::packed(&bytes, wanted) {
        let packed = packed?;
        let count = packed.levels.len() as u8;
        return Ok(Made {
            size: packed.size,
            texels: packed.texels,
            levels: packed.levels,
            count,
            kept: None,
        });
    }
    let _ = wanted;
    let mut texture = match file {
        Some((cooked, mut file)) => {
            let read = file.take().expect("just decoded")?;
            Texture { mips: read.levels_of(cooked), ..read }
        }
        None => super::super::meshes::texture(&bytes)?,
    };
    // One beside its model whose material asks has the levels that keep its coverage.
    if cutoff > 0 {
        texture.keep_coverage(cutoff);
    }
    // Every level it has, so a big picture drawn small does not shimmer.
    let levels: Vec<Vec<u8>> = std::iter::once(texture.rgba).chain(texture.mips).collect();
    let count = levels.len() as u8;
    Ok(Made { size: (texture.width, texture.height), texels: Texels::Rgba8, levels, count, kept: None })
}
