//! The calls into `basis.cpp`, the C++ file that holds Basis Universal's transcoder, and,
//! with the `cook` feature (tools alone), into `encode.cpp`, which holds its encoder: the one
//! file of this crate with `unsafe` in it, built only with the `basis` feature. The maintainers
//! allowed it on 3 Dec 2026, documented as it is here; the encoder's one call
//! was added to it on 7 Dec 2026, on the same terms.
//!
//! What crosses is numbers and byte arrays. No pointer is kept on the other side after a
//! call, and nothing there calls back, so no panic can cross. The C++ is built without
//! exceptions, so none can cross either. A damaged file is answered with "no".
//!
//! One limit: where the library finds no memory it calls `abort()`, which ends the program, as
//! an allocation of Rust's does. [`crate::ktx2::head`] bounds what a file can ask for before
//! it comes here: no side over 8192 pixels, and no level that says it is more than its size. The transcoder is for pictures a game ships: it is never given a file from a
//! player or the network.
#![allow(unsafe_code)]

use std::sync::Once;

use crate::ktx2::{head, Into};

unsafe extern "C" {
    fn frost_basis_open();
    fn frost_basis_levels(
        file: *const u8,
        length: u32,
        skip: u32,
        levels: u32,
        into: u32,
        out: *mut u8,
        room: usize,
    ) -> i32;
}

#[cfg(feature = "cook")]
unsafe extern "C" {
    fn frost_basis_encoder_open();
    fn frost_basis_encode(
        rgba: *const u8,
        width: u32,
        height: u32,
        levels: u32,
        colour: u32,
        threads: u32,
        small: u32,
        out: *mut u8,
        room: usize,
    ) -> usize;
}

/// The transcoder's tables are made once for the program.
static OPEN: Once = Once::new();

/// The encoder's tables (`encode.cpp`), made once for the program.
#[cfg(feature = "cook")]
static ENCODER: Once = Once::new();

/// A picture `width` by `height` (RGBA, straight alpha, the top row first) and its smaller
/// levels after it in `rgba` (each half the one before, a side never below 1; `levels` in
/// all) as a KTX2 file of those levels of UASTC blocks packed with Zstandard, or None when
/// the encoder could not make it. `colour`: sRGB, its error weighed as an eye sees it; else
/// data, every channel alike. For the cook: `blocks.rs`. On up to 8 of the machine's
/// threads, which make the same bytes as one ([`encode_on`]).
#[cfg(feature = "cook")]
pub(crate) fn encode(width: u32, height: u32, levels: u32, colour: bool, rgba: &[u8]) -> Option<Vec<u8>> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8) as u32;
    encode_on((threads, 0), width, height, (levels, colour), rgba)
}

/// [`encode`] on `threads` threads (1 to 64), in UASTC, or with `small` (1 to 255) in ETC1S of
/// that quality: far fewer bytes, visibly blockier.
#[cfg(feature = "cook")]
pub(crate) fn encode_on(
    (threads, small): (u32, u32),
    width: u32,
    height: u32,
    (levels, colour): (u32, bool),
    rgba: &[u8],
) -> Option<Vec<u8>> {
    let size = |level| crate::texture::level_size(width, height, level);
    let bytes: u64 = (0..levels).map(size).map(|(w, h)| u64::from(w) * u64::from(h) * 4).sum();
    let fits = (1..=crate::texture::levels(width, height)).contains(&levels) && rgba.len() as u64 == bytes;
    if !fits || width.max(height) > 8192 || !(1..=64).contains(&threads) || small > 255 {
        return None;
    }
    ENCODER.call_once(|| {
        // SAFETY: it takes nothing and writes only the encoder's and transcoder's own
        // tables, once, every other thread held back by `Once` until it is done.
        unsafe { frost_basis_encoder_open() }
    });
    // Room for the blocks unpacked and the file's headers: Zstandard makes them no larger
    // but for a few bytes, and a longer file is asked for again below.
    let blocks: usize =
        (0..levels).map(size).map(|(w, h)| (w.div_ceil(4) * h.div_ceil(4)) as usize * 16).sum();
    let mut out = vec![0u8; blocks + 4096];
    for _ in 0..2 {
        // SAFETY: `rgba` is a slice this function was lent, holding every level's
        // `w × h × 4` readable bytes for the `levels` the C++ side is told (checked above),
        // which nothing writes. `out` is this function's own vector,
        // `out.len()` writable bytes that nothing else points at; the C++ side writes into
        // it only when the whole file fits and keeps no pointer to either after the call.
        let made = unsafe {
            frost_basis_encode(
                rgba.as_ptr(),
                width,
                height,
                levels,
                u32::from(colour),
                threads,
                small,
                out.as_mut_ptr(),
                out.len(),
            )
        };
        match made {
            0 => return None,
            fits if fits <= out.len() => {
                out.truncate(fits);
                return Some(out);
            }
            longer => out = vec![0u8; longer],
        }
    }
    None
}

/// [`crate::ktx2::TRANSCODER`]: makes each level but the `skip` largest into `into`.
pub(crate) fn levels(file: &[u8], skip: u32, into: Into) -> Option<Vec<Vec<u8>>> {
    run(file, skip, u32::MAX, into)
}

/// Makes `most` levels at most, from the one after the `skip` largest on, into `into`: one
/// level alone with 1, for a picture drawn from fewer levels than its file has.
pub(crate) fn run(file: &[u8], skip: u32, most: u32, into: Into) -> Option<Vec<Vec<u8>>> {
    let head = head(file).ok()?;
    let length = u32::try_from(file.len()).ok()?;
    let count = head.levels.checked_sub(skip).filter(|count| *count > 0)?.min(most);
    let sizes: Vec<usize> = (skip..skip + count)
        .map(|level| {
            let (width, height) = crate::texture::level_size(head.width, head.height, level);
            into.bytes(width, height)
        })
        .collect();
    let mut out = vec![0u8; sizes.iter().sum()];
    let kind = match into {
        Into::Rgba8 => 0,
        Into::Astc => 1,
        Into::Bc7 => 2,
        Into::Etc2 => 3,
    };
    OPEN.call_once(|| {
        // SAFETY: it takes nothing and writes only the library's own tables. `Once` lets one
        // thread in and holds every other back until it is done, and nothing writes them after.
        unsafe { frost_basis_open() }
    });
    // SAFETY: `file` is a slice this function was lent: `length` readable bytes, its length
    // converted above without loss, and nothing writes to it. `out` is this function's own
    // vector: `out.len()` writable bytes that nothing else points at, which the C++ side is
    // told and checks before each level. Both outlive the call, and the C++ side keeps
    // neither: its transcoder is a local of the call. The tables it reads were made above.
    // A damaged file gives 0.
    let made =
        unsafe { frost_basis_levels(file.as_ptr(), length, skip, count, kind, out.as_mut_ptr(), out.len()) };
    if made != 1 {
        return None;
    }
    let mut rest = out.as_slice();
    let mut cut = |size: usize| {
        let (level, after) = rest.split_at(size);
        rest = after;
        level.to_vec()
    };
    Some(sizes.into_iter().map(&mut cut).collect())
}
