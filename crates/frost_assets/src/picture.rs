//! A picture file read whatever kind it is, told by its first bytes and never by its name:
//! PNG, and JPEG and KTX2 in a program with their readers (`jpeg`, `basis`), which every
//! tool has and a player has when its game ships such a picture. The one place that says so.

/// Decodes a picture file into its width, height and RGBA bytes, the top row first,
/// straight alpha, eight bits a channel. The error says what is wrong with the file, as
/// the end of a sentence about it.
pub fn decode(file: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    #[cfg(feature = "jpeg")]
    if crate::jpeg::is(file) {
        return crate::jpeg::decode(file);
    }
    #[cfg(feature = "basis")]
    if crate::ktx2::is(file) {
        return crate::ktx2::decode(file);
    }
    crate::image::decode(file)
}

/// A picture's width and height from its headers alone: a PNG file's first 33 bytes are
/// enough, a JPEG's frame header can be anywhere before its pixels, so give the whole file.
pub fn size(file: &[u8]) -> Result<(u32, u32), String> {
    #[cfg(feature = "jpeg")]
    if crate::jpeg::is(file) {
        return crate::jpeg::size(file);
    }
    #[cfg(feature = "basis")]
    if crate::ktx2::is(file) {
        return crate::ktx2::size(file);
    }
    crate::image::size(file)
}
