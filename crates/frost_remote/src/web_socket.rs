//! The server side of a WebSocket (RFC 6455): the opening handshake, frames to a browser,
//! and what a browser sends, put together from its bytes as they come. `frost dev --web`
//! tells its pages of saved files with it, and a relay takes players in browsers
//! (`net/relay/web.rs`). Written on `std`: the handshake needs SHA-1, which is the short
//! function below, and base64.

use crate::commands::base64;

/// The value of `Sec-WebSocket-Accept` for a client's `Sec-WebSocket-Key`.
pub fn accept_key(client_key: &str) -> String {
    const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    base64(&sha1(format!("{client_key}{GUID}").as_bytes()))
}

/// One whole text message as a frame.
pub fn text_frame(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 10);
    frame(&mut out, TEXT, text.as_bytes());
    out
}

/// What a frame holds, in the four low bits of its first byte.
const CONTINUED: u8 = 0;
const TEXT: u8 = 1;
pub(crate) const BINARY: u8 = 2;
pub(crate) const CLOSE: u8 = 8;
pub(crate) const PING: u8 = 9;
pub(crate) const PONG: u8 = 10;

/// One whole message as a frame, written over `out`. A server's frames are not masked.
pub(crate) fn frame(out: &mut Vec<u8>, kind: u8, payload: &[u8]) {
    out.clear();
    // 0x80: the last frame of its message.
    out.push(0x80 | kind);
    match payload.len() {
        length @ 0..126 => out.push(length as u8),
        length @ 126..65536 => {
            out.push(126);
            out.extend_from_slice(&(length as u16).to_be_bytes());
        }
        length => {
            out.push(127);
            out.extend_from_slice(&(length as u64).to_be_bytes());
        }
    }
    out.extend_from_slice(payload);
}

/// What a browser sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "relay"), allow(dead_code))]
pub(crate) enum Said {
    /// A whole message of bytes.
    Message,
    /// A ping, to be answered with a [`PONG`] of the same payload.
    Ping,
    /// The answer to a ping.
    Pong,
    /// It closes the connection.
    Close,
    /// What no browser of ours sends (a frame not masked, a text, a message too long).
    Wrong,
}

/// A browser's frames, put together from its bytes as they come.
#[derive(Default)]
#[cfg_attr(not(feature = "relay"), allow(dead_code))]
pub(crate) struct Frames {
    /// What came, read up to `at`.
    came: Vec<u8>,
    at: usize,
    /// The start of a message that comes in several frames.
    begun: Option<Vec<u8>>,
}

#[cfg_attr(not(feature = "relay"), allow(dead_code))]
impl Frames {
    /// Bytes that came.
    pub(crate) fn more(&mut self, bytes: &[u8]) {
        self.came.drain(..self.at);
        self.at = 0;
        self.came.extend_from_slice(bytes);
    }

    /// The next thing the browser said, its payload over `payload`, or `None` until more
    /// of it comes. A message of more than `most` bytes is [`Said::Wrong`], and so is all
    /// that follows a wrong frame: the connection is to be closed.
    pub(crate) fn next(&mut self, most: usize, payload: &mut Vec<u8>) -> Option<Said> {
        loop {
            let bytes = &self.came[self.at..];
            let (first, second) = (*bytes.first()?, *bytes.get(1)?);
            let (last, kind) = (first & 0x80 != 0, first & 0x0f);
            // No extension was agreed on, so its three bits are 0; a client masks.
            if first & 0x70 != 0 || second & 0x80 == 0 {
                return Some(Said::Wrong);
            }
            let (length, mask) = match second & 0x7f {
                126 => (u64::from(u16::from_be_bytes(bytes.get(2..4)?.try_into().ok()?)), 4),
                127 => (u64::from_be_bytes(bytes.get(2..10)?.try_into().ok()?), 10),
                short => (u64::from(short), 2),
            };
            let begun = self.begun.as_ref().map_or(0, Vec::len);
            let fits = usize::try_from(length).ok().filter(|length| begun + length <= most);
            let Some(length) = fits else { return Some(Said::Wrong) };
            let masked = bytes.get(mask..mask + 4 + length)?;
            let (key, masked) = masked.split_at(4);
            payload.clear();
            payload.extend(masked.iter().zip(key.iter().cycle()).map(|(byte, key)| byte ^ key));
            self.at += mask + 4 + length;
            match (kind, last, self.begun.take()) {
                (BINARY, true, None) => return Some(Said::Message),
                (BINARY, false, None) => self.begun = Some(std::mem::take(payload)),
                (CONTINUED, last, Some(mut whole)) => {
                    whole.extend_from_slice(payload);
                    if last {
                        *payload = whole;
                        return Some(Said::Message);
                    }
                    self.begun = Some(whole);
                }
                // Between a message's frames too, and never in several.
                (PING | PONG | CLOSE, true, begun) => {
                    self.begun = begun;
                    return Some(match kind {
                        PING => Said::Ping,
                        PONG => Said::Pong,
                        _ => Said::Close,
                    });
                }
                _ => return Some(Said::Wrong),
            }
        }
    }
}

/// SHA-1 (FIPS 180-4). Used only for the handshake above, where the protocol fixes it;
/// it protects nothing.
pub fn sha1(message: &[u8]) -> [u8; 20] {
    let mut state: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&(message.len() as u64 * 8).to_be_bytes());

    for block in padded.as_chunks::<64>().0 {
        let mut words = [0u32; 80];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for at in 16..80 {
            words[at] = (words[at - 3] ^ words[at - 8] ^ words[at - 14] ^ words[at - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = state;
        for (at, word) in words.iter().enumerate() {
            let (mixed, constant) = match at {
                0..20 => ((b & c) | (!b & d), 0x5A827999),
                20..40 => (b ^ c ^ d, 0x6ED9EBA1),
                40..60 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let next = a
                .rotate_left(5)
                .wrapping_add(mixed)
                .wrapping_add(e)
                .wrapping_add(constant)
                .wrapping_add(*word);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (sum, value) in state.iter_mut().zip([a, b, c, d, e]) {
            *sum = sum.wrapping_add(value);
        }
    }
    let mut digest = [0; 20];
    for (bytes, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *bytes = word.to_be_bytes();
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn sha1_matches_the_standard_s_examples() {
        assert_eq!(hex(&sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(hex(&sha1(b"abc")), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let two_blocks = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hex(&sha1(two_blocks)), "84983e441c3bd26ebaae4aa1f95129e5e54670f1");
        assert_eq!(hex(&sha1(&[b'a'; 1_000_000])), "34aa973cd4c4daa4f61eeb2bdbad27316534016f");
    }

    #[test]
    fn the_handshake_answer_is_the_one_in_the_rfc() {
        assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn a_frame_carries_its_length_in_the_shortest_form_the_protocol_has() {
        assert_eq!(text_frame("Hello"), [0x81, 0x05, b'H', b'e', b'l', b'l', b'o'], "the RFC's own example");
        let medium = text_frame(&"x".repeat(300));
        assert_eq!((&medium[..4], medium.len()), (&[0x81, 126, 0x01, 0x2c][..], 304));
        let long = text_frame(&"x".repeat(70_000));
        assert_eq!((&long[..10], long.len()), (&[0x81, 127, 0, 0, 0, 0, 0, 0x01, 0x11, 0x70][..], 70_010));
    }

    /// A client's frame, masked with a key of its own.
    fn masked(first: u8, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        frame(&mut out, 0, payload);
        (out[0], out[1]) = (first, out[1] | 0x80);
        let (key, start) = ([0x37, 0xfa, 0x21, 0x3d], out.len() - payload.len());
        for (byte, key) in out[start..].iter_mut().zip(key.iter().cycle()) {
            *byte ^= key;
        }
        out.splice(start..start, key);
        out
    }

    #[test]
    fn a_browser_s_messages_are_read_however_their_bytes_come() {
        let mut sent = masked(0x82, b"one");
        sent.extend(masked(0x02, b"tw"));
        sent.extend(masked(0x89, b"there?"));
        sent.extend(masked(0x80, b"o"));
        sent.extend(masked(0x82, &[7; 1_300]));
        sent.extend(masked(0x88, &1001_u16.to_be_bytes()));
        for piece in [1, 3, 700, sent.len()] {
            let (mut frames, mut payload, mut said) = (Frames::default(), Vec::new(), Vec::new());
            for bytes in sent.chunks(piece) {
                frames.more(bytes);
                while let Some(next) = frames.next(2_048, &mut payload) {
                    said.push((next, payload.len(), payload.first().copied()));
                }
            }
            let wanted = [
                (Said::Message, 3, Some(b'o')),
                (Said::Ping, 6, Some(b't')),
                (Said::Message, 3, Some(b't')),
                (Said::Message, 1_300, Some(7)),
                (Said::Close, 2, Some(3)),
            ];
            assert_eq!(said, wanted, "{piece} bytes at a time");
        }
    }

    #[test]
    fn a_frame_no_browser_of_ours_sends_is_wrong() {
        let says = |bytes: &[u8]| {
            let mut frames = Frames::default();
            frames.more(bytes);
            frames.next(2_048, &mut Vec::new())
        };
        assert_eq!(says(&text_frame("not masked")), Some(Said::Wrong));
        assert_eq!(says(&masked(0x81, b"a text")), Some(Said::Wrong));
        assert_eq!(says(&masked(0xc2, b"an extension")), Some(Said::Wrong));
        assert_eq!(says(&masked(0x80, b"the end of nothing")), Some(Said::Wrong));
        assert_eq!(says(&masked(0x09, b"a ping in two")), Some(Said::Wrong));
        // Refused by the length it says, before the message is here.
        assert_eq!(says(&masked(0x82, &[0; 2_049])[..8]), Some(Said::Wrong));
        assert_eq!(says(&[0x82, 0xff, 255, 255, 255, 255, 255, 255, 255, 255]), Some(Said::Wrong));
    }
}
