//! A picture file read whatever kind it is: PNG, JPEG or KTX2, told by its first bytes and
//! never by its name. For the cook and the tools around it; a player reads PNG alone
//! ([`crate::image`]), because every JPEG a game names reaches it cooked.

/// Decodes a PNG, a JPEG or a KTX2 file into its width, height and RGBA bytes, the top row first,
/// straight alpha, eight bits a channel. The error says what is wrong with the file, as
/// the end of a sentence about it.
pub fn decode(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if crate::jpeg::is(file) {
        crate::jpeg::decode(file)
    } else if crate::ktx2::is(file) {
        crate::ktx2::decode(file)
    } else {
        crate::image::decode(file)
    }
}

/// A picture's width and height from its headers alone: a PNG file's first 33 bytes are
/// enough, a JPEG's frame header can be anywhere before its pixels, so give the whole file.
pub fn size(file: &[u8]) -> Result<(u32, u32), String> {
    if crate::jpeg::is(file) {
        crate::jpeg::size(file)
    } else if crate::ktx2::is(file) {
        crate::ktx2::size(file)
    } else {
        crate::image::size(file)
    }
}
