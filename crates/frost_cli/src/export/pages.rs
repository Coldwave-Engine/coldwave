//! The memory pages an Android library is linked for, read from the library itself.
//!
//! Android 15 and later run on phones whose memory pages are 16 KB, where a library whose
//! segments are aligned to 4 KB cannot be loaded, and Google Play takes no app targeting
//! Android 15 or later without 16 KB support
//! (<https://developer.android.com/guide/practices/page-sizes>). NDK r28 and later link
//! for 16 KB by default; an older one is told to (`mobile.rs`, `ndk_env`; a game's C#
//! scripts, `frost_script`'s `csharp/phone.rs`). Whatever linked a library, the export
//! reads what came out before it puts it in an apk: each `PT_LOAD` segment's alignment in
//! the ELF program headers, what `llvm-readelf -l` prints as `Align`.

/// The page size an apk's libraries are linked for and the apk is aligned to: 16 KB.
pub(crate) const PAGE: u64 = 16 * 1024;

/// The least alignment of the loaded segments (`PT_LOAD`) of a 64-bit little-endian ELF
/// file, as every arm64 Android library is; or why `bytes` is not one.
pub(crate) fn load_alignment(bytes: &[u8]) -> Result<u64, String> {
    let number = |at: usize, wide: usize| -> Result<u64, String> {
        let part = bytes.get(at..at + wide).ok_or("it ends inside its headers")?;
        Ok(part.iter().rev().fold(0, |number, byte| number << 8 | u64::from(*byte)))
    };
    // The magic number, then 2 for 64 bits and 1 for little-endian.
    if bytes.get(..6) != Some(b"\x7fELF\x02\x01") {
        return Err("it is not a 64-bit little-endian ELF file".to_owned());
    }
    // `e_phoff`, `e_phentsize` and `e_phnum`: where the program headers are, how long
    // each is and how many there are.
    let (start, size, count) = (number(0x20, 8)?, number(0x36, 2)?, number(0x38, 2)?);
    let mut least = None;
    for index in 0..count {
        let header = usize::try_from(start + index * size).map_err(|_| "its headers are out of reach")?;
        // `p_type` 1 is `PT_LOAD`; `p_align` is the header's last field.
        if number(header, 4)? == 1 {
            let align = number(header + 0x30, 8)?;
            least = Some(least.map_or(align, |least: u64| least.min(align)));
        }
    }
    least.ok_or_else(|| "it has no segment to load".to_owned())
}

/// Reads an apk (a zip file) and requires that every library in it (`lib/.../*.so`) is
/// stored, not compressed, and starts on a 16 KB boundary, so that a phone maps it from the
/// apk where it lies (`extractNativeLibs="false"`); gives how many there are, or the
/// first library that is not so and why.
pub(crate) fn libraries_in_place(apk: &[u8]) -> Result<usize, (String, String)> {
    let whole = |why: &str| (String::from("the apk"), why.to_owned());
    let number = |at: usize, wide: usize| -> Option<u64> {
        let part = apk.get(at..at + wide)?;
        Some(part.iter().rev().fold(0, |number, byte| number << 8 | u64::from(*byte)))
    };
    // The end of the central directory: its signature, searched for from the end, past a
    // comment of at most 65,535 bytes.
    let floor = apk.len().saturating_sub(22 + 0xffff);
    let end = (floor..apk.len().saturating_sub(21))
        .rev()
        .find(|&at| apk[at..].starts_with(b"PK\x05\x06"))
        .ok_or_else(|| whole("it is not a zip file"))?;
    let read = |at: usize, wide: usize| number(at, wide).ok_or_else(|| whole("it ends inside its directory"));
    let (count, mut at) = (read(end + 10, 2)?, read(end + 16, 4)? as usize);
    let mut libraries = 0;
    for _ in 0..count {
        if !apk.get(at..).is_some_and(|rest| rest.starts_with(b"PK\x01\x02")) {
            return Err(whole("its directory is broken"));
        }
        let (method, named) = (read(at + 10, 2)?, read(at + 28, 2)? as usize);
        let (extra, comment, local) =
            (read(at + 30, 2)? as usize, read(at + 32, 2)? as usize, read(at + 42, 4)?);
        let name = apk.get(at + 46..at + 46 + named).ok_or_else(|| whole("it ends inside its directory"))?;
        let name = String::from_utf8_lossy(name).into_owned();
        at += 46 + named + extra + comment;
        if !(name.starts_with("lib/") && name.ends_with(".so")) {
            continue;
        }
        if method != 0 {
            return Err((name, "it is compressed in the apk, so the phone extracts a second copy".into()));
        }
        // The data starts after the entry's local header, whose name and extra field may
        // differ in length from the directory's.
        let local = local as usize;
        let data = local as u64 + 30 + read(local + 26, 2)? + read(local + 28, 2)?;
        if !data.is_multiple_of(PAGE) {
            return Err((name, format!("it starts at byte {data} of the apk, not on a 16 KB boundary")));
        }
        libraries += 1;
    }
    Ok(libraries)
}

/// `apk` (a zip file) with `files` added after its entries as stored ones, not compressed,
/// which a phone maps in place once `zipalign -P 16` has put them on 16 KB boundaries. The
/// SDK's old `aapt add` compresses every file it adds and takes no `-0` (only its `package`
/// does), so the export adds the libraries itself.
pub(crate) fn add_stored(apk: &[u8], files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    add(apk, files, false)
}

/// `apk` with `files` added compressed (deflated, at the best level): GameActivity's
/// `classes.dex`, which no tool of the SDK's adds for the export either.
pub(crate) fn add_compressed(apk: &[u8], files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    add(apk, files, true)
}

fn add(apk: &[u8], files: &[(String, Vec<u8>)], deflate: bool) -> Result<Vec<u8>, String> {
    let number = |at: usize, wide: usize| -> Result<u64, String> {
        let part = apk.get(at..at + wide).ok_or("it ends inside its directory")?;
        Ok(part.iter().rev().fold(0, |number, byte| number << 8 | u64::from(*byte)))
    };
    let floor = apk.len().saturating_sub(22 + 0xffff);
    let end = (floor..apk.len().saturating_sub(21))
        .rev()
        .find(|&at| apk[at..].starts_with(b"PK\x05\x06"))
        .ok_or("it is not a zip file")?;
    let count = number(end + 10, 2)?;
    let (size, start) = (number(end + 12, 4)? as usize, number(end + 16, 4)? as usize);
    let directory = apk.get(start..start + size).ok_or("its directory is out of reach")?;
    let mut out = apk[..start].to_vec();
    let mut added = Vec::new();
    // Version 2.0, no flags, stored (0) or deflated (8), 1 January 1980.
    let method: u8 = if deflate { 8 } else { 0 };
    let fixed = |bytes: &mut Vec<u8>, crc: u32, packed: u32, length: u32, name: &str| {
        bytes.extend_from_slice(&[20, 0, 0, 0, method, 0, 0, 0, 0x21, 0]);
        bytes.extend_from_slice(&crc.to_le_bytes());
        bytes.extend_from_slice(&packed.to_le_bytes());
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&[0, 0]);
    };
    for (name, data) in files {
        let length = u32::try_from(data.len()).map_err(|_| format!("{name} is over 4 GB"))?;
        let local = u32::try_from(out.len()).map_err(|_| "the apk is over 4 GB".to_owned())?;
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let packed: std::borrow::Cow<[u8]> = match deflate {
            true => {
                use std::io::Write;
                let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
                let packed = packer.write_all(data).and_then(|()| packer.finish());
                packed.map_err(|error| error.to_string())?.into()
            }
            false => data.into(),
        };
        let size = u32::try_from(packed.len()).map_err(|_| format!("{name} is over 4 GB"))?;
        out.extend_from_slice(b"PK\x03\x04");
        fixed(&mut out, crc.sum(), size, length, name);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&packed);
        added.extend_from_slice(b"PK\x01\x02\x14\x00");
        fixed(&mut added, crc.sum(), size, length, name);
        // No comment; disk 0; no attributes; where its local header is.
        added.extend_from_slice(&[0; 10]);
        added.extend_from_slice(&local.to_le_bytes());
        added.extend_from_slice(name.as_bytes());
    }
    let begins = u32::try_from(out.len()).map_err(|_| "the apk is over 4 GB".to_owned())?;
    let entries = u16::try_from(count + files.len() as u64).map_err(|_| "too many files".to_owned())?;
    out.extend_from_slice(directory);
    out.extend_from_slice(&added);
    out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    out.extend_from_slice(&entries.to_le_bytes());
    out.extend_from_slice(&entries.to_le_bytes());
    out.extend_from_slice(&((directory.len() + added.len()) as u32).to_le_bytes());
    out.extend_from_slice(&begins.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An ELF file of nothing but its headers: one program header of each `(type, align)`.
    fn elf(headers: &[(u32, u64)]) -> Vec<u8> {
        let mut bytes = vec![0; 0x40 + headers.len() * 0x38];
        bytes[..6].copy_from_slice(b"\x7fELF\x02\x01");
        bytes[0x20] = 0x40;
        bytes[0x36] = 0x38;
        bytes[0x38] = headers.len() as u8;
        for (index, (kind, align)) in headers.iter().enumerate() {
            let at = 0x40 + index * 0x38;
            bytes[at..at + 4].copy_from_slice(&kind.to_le_bytes());
            bytes[at + 0x30..at + 0x38].copy_from_slice(&align.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn a_library_s_page_size_is_the_least_alignment_of_what_it_loads() {
        // As NDK r27 links by default: every loaded segment at 4 KB. Refused by the export.
        assert_eq!(load_alignment(&elf(&[(6, 8), (1, 0x1000), (1, 0x1000), (2, 8)])), Ok(0x1000));
        // Linked for 16 KB: segments that are not loaded (the headers' own, the dynamic
        // section) are aligned to less and do not count.
        assert_eq!(load_alignment(&elf(&[(6, 8), (1, 0x4000), (1, 0x4000), (2, 8)])), Ok(PAGE));
        // One segment left at 4 KB is the library's.
        assert_eq!(load_alignment(&elf(&[(1, 0x4000), (1, 0x1000)])), Ok(0x1000));
        assert_eq!(load_alignment(&elf(&[(1, 0x10000)])), Ok(0x10000));
        assert!(load_alignment(&elf(&[(2, 8)])).unwrap_err().contains("no segment to load"));
        assert!(load_alignment(b"\x7fELF\x01\x01 and more").unwrap_err().contains("not a 64-bit"));
        assert!(load_alignment(b"").unwrap_err().contains("not a 64-bit"));
        let cut = &elf(&[(1, 0x4000)])[..0x50];
        assert!(load_alignment(cut).unwrap_err().contains("ends inside"));
    }

    /// A zip file of `(name, method, data)` entries, each local header's extra field
    /// padded so its data starts at a multiple of `align`.
    fn zip(entries: &[(&str, u16, &[u8])], align: usize) -> Vec<u8> {
        let (mut bytes, mut directory) = (Vec::new(), Vec::new());
        for (name, method, data) in entries {
            let local = bytes.len();
            let pad = (align - (local + 30 + name.len()) % align) % align;
            bytes.extend_from_slice(b"PK\x03\x04");
            bytes.extend_from_slice(&[0; 4]);
            bytes.extend_from_slice(&method.to_le_bytes());
            bytes.extend_from_slice(&[0; 16]);
            bytes.extend_from_slice(&(name.len() as u16).to_le_bytes());
            bytes.extend_from_slice(&(pad as u16).to_le_bytes());
            bytes.extend_from_slice(name.as_bytes());
            bytes.extend(std::iter::repeat_n(0, pad));
            bytes.extend_from_slice(data);
            directory.extend_from_slice(b"PK\x01\x02");
            directory.extend_from_slice(&[0; 6]);
            directory.extend_from_slice(&method.to_le_bytes());
            directory.extend_from_slice(&[0; 16]);
            directory.extend_from_slice(&(name.len() as u16).to_le_bytes());
            directory.extend_from_slice(&[0; 12]);
            directory.extend_from_slice(&(local as u32).to_le_bytes());
            directory.extend_from_slice(name.as_bytes());
        }
        let start = bytes.len() as u32;
        let count = entries.len() as u16;
        bytes.extend_from_slice(&directory);
        bytes.extend_from_slice(b"PK\x05\x06");
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&count.to_le_bytes());
        bytes.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&start.to_le_bytes());
        bytes.extend_from_slice(&[0; 2]);
        bytes
    }

    #[test]
    fn an_apk_s_libraries_are_stored_on_16_kb_boundaries_to_be_loaded_in_place() {
        let page = PAGE as usize;
        let stored =
            zip(&[("AndroidManifest.xml", 8, b"m"), ("lib/arm64-v8a/libfrost_player.so", 0, b"elf")], page);
        assert_eq!(libraries_in_place(&stored), Ok(1));
        // Deflated, as `aapt add` put it before `-0 so`.
        let deflated = zip(&[("lib/arm64-v8a/libfrost_player.so", 8, b"elf")], page);
        let (name, why) = libraries_in_place(&deflated).unwrap_err();
        assert_eq!(name, "lib/arm64-v8a/libfrost_player.so");
        assert!(why.contains("compressed"), "{why}");
        // Stored, but aligned to 4 bytes only.
        let (name, why) =
            libraries_in_place(&zip(&[("x", 0, b"a"), ("lib/a/libb.so", 0, b"elf")], 4)).unwrap_err();
        assert_eq!(name, "lib/a/libb.so");
        assert!(why.contains("not on a 16 KB boundary"), "{why}");
        // Only libraries are held to it.
        assert_eq!(libraries_in_place(&zip(&[("assets/game/a.png", 0, b"png")], 4)), Ok(0));
        assert!(libraries_in_place(b"not a zip").unwrap_err().1.contains("not a zip"));
    }

    #[test]
    fn libraries_are_added_to_an_apk_stored_after_what_it_had() {
        let apk = zip(&[("AndroidManifest.xml", 8, b"m"), ("assets/a.png", 0, b"png")], 4);
        let player = (String::from("lib/arm64-v8a/libfrost_player.so"), b"elf".to_vec());
        let added = add_stored(&apk, &[player]).unwrap();
        // Stored: the reader passes the entry as uncompressed and holds only its place.
        let (name, why) = libraries_in_place(&added).unwrap_err();
        assert_eq!(name, "lib/arm64-v8a/libfrost_player.so");
        assert!(why.contains("not on a 16 KB boundary"), "{why}");
        // Its bytes and its CRC are where a zip reader looks for them.
        let at = added.windows(3).position(|bytes| bytes == b"elf").unwrap();
        let crc = u32::from_le_bytes(added[at - 32 - 30 + 14..][..4].try_into().unwrap());
        let mut sum = flate2::Crc::new();
        sum.update(b"elf");
        assert_eq!(crc, sum.sum());
        assert!(add_stored(b"not a zip", &[]).unwrap_err().contains("not a zip"));
    }
}
