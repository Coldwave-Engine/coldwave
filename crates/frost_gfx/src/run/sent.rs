//! What a buffer the runner writes every frame was last sent, so that a frame sends only
//! what changed: an interface that stands still writes nothing, and a number that ticks
//! writes its own quads. What the buffer holds after the frame's writes is byte for byte
//! what writing it whole would leave, so no picture can tell.

use super::Device;

/// Two changed stretches closer than this are sent as one write: each write is a call into
/// the device (and a few allocations in wgpu's queue), which costs more than the bytes.
const GAP: usize = 256;

/// The bytes a buffer was last sent, and which buffer they went to.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    bytes: Vec<u8>,
    buffer: Option<u32>,
}

impl Sent {
    /// Forgets what was sent: the buffer was let go, and its number may come back for
    /// another.
    pub(crate) fn forget(&mut self) {
        self.buffer = None;
    }

    /// Writes into `buffer` the stretches of `now` that differ from what was sent to it
    /// last (all of `now` to a buffer it does not know), at whole words, as the device
    /// wants writes; returns the bytes written.
    pub(crate) fn write<D: Device + ?Sized>(&mut self, device: &mut D, buffer: u32, now: &[u8]) -> u64 {
        if self.buffer != Some(buffer) {
            self.bytes.clear();
            self.buffer = Some(buffer);
        }
        let mut written = 0;
        changed(&self.bytes, now, |from, to| {
            device.write_at(buffer, from as u64, &now[from..to]);
            written += (to - from) as u64;
        });
        self.bytes.clear();
        self.bytes.extend_from_slice(now);
        written
    }
}

/// Whether `was` is there and holds `now`: a whole block by its eight words of eight bytes
/// at once, with no call (a slice's comparison calls `memcmp`, which cost a still sprite
/// more than its bytes).
#[inline]
fn same(was: Option<&[u8]>, now: &[u8]) -> bool {
    match (was.and_then(|was| was.as_array::<64>()), now.as_array::<64>()) {
        (Some(was), Some(now)) => {
            let (was, now) = (was.as_chunks::<8>().0, now.as_chunks::<8>().0);
            let word = |bytes: &[u8; 8]| u64::from_ne_bytes(*bytes);
            was.iter().zip(now).fold(0, |differs, (a, b)| differs | (word(a) ^ word(b))) == 0
        }
        _ => was == Some(now),
    }
}

/// Gives `write` each stretch of `now` that differs from `was` (what lies past `was` is
/// new), as byte ranges starting and ending on whole words (or at the end of `now`), those
/// nearer than [`GAP`] as one.
fn changed(was: &[u8], now: &[u8], mut write: impl FnMut(usize, usize)) {
    const WORD: usize = 4;
    // Looked at a block at a time, and word by word only in a block that differs: a frame
    // of ten thousand still sprites is a few hundred comparisons, not a call for each word.
    const BLOCK: usize = 16 * WORD;
    let mut open: Option<(usize, usize)> = None;
    let mut at = 0;
    while at < now.len() {
        let block = (at + BLOCK).min(now.len());
        if same(was.get(at..block), &now[at..block]) {
            at = block;
            continue;
        }
        while at < block {
            let end = (at + WORD).min(block);
            let differs = match (was.get(at..end), &now[at..end]) {
                (Some(&[a, b, c, d]), &[e, f, g, h]) => [a, b, c, d] != [e, f, g, h],
                (old, new) => old != Some(new),
            };
            if differs {
                open = match open {
                    Some((from, to)) if at <= to + GAP => Some((from, end)),
                    Some((from, to)) => {
                        write(from, to);
                        Some((at, end))
                    }
                    None => Some((at, end)),
                };
            }
            at = end;
        }
    }
    if let Some((from, to)) = open {
        write(from, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stretches(was: &[u8], now: &[u8]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        changed(was, now, |from, to| out.push((from, to)));
        out
    }

    #[test]
    fn only_the_words_that_changed_are_written_and_near_ones_together() {
        let was = vec![0u8; 4096];
        assert_eq!(stretches(&was, &was), [], "nothing changed, nothing written");
        let mut now = was.clone();
        now[5] = 1;
        assert_eq!(stretches(&was, &now), [(4, 8)], "a byte's whole word");
        now[100] = 1;
        assert_eq!(stretches(&was, &now), [(4, 104)], "two near stretches are one write");
        now[2000] = 1;
        assert_eq!(stretches(&was, &now), [(4, 104), (2000, 2004)]);
        let longer = [&now[..], &[9; 6]].concat();
        assert_eq!(stretches(&now, &longer), [(4096, 4102)], "what is new is written, to its end");
        assert_eq!(stretches(&[], &now[..10]), [(0, 10)], "a buffer never sent is written whole");
    }

    /// The stretches as a word at a time finds them, which a block at a time must match.
    fn by_words(was: &[u8], now: &[u8]) -> Vec<(usize, usize)> {
        let (mut out, mut open, mut at) = (Vec::new(), None::<(usize, usize)>, 0);
        while at < now.len() {
            let end = (at + 4).min(now.len());
            if was.get(at..end) != Some(&now[at..end]) {
                open = match open {
                    Some((from, to)) if at <= to + GAP => Some((from, end)),
                    Some(stretch) => {
                        out.push(stretch);
                        Some((at, end))
                    }
                    None => Some((at, end)),
                };
            }
            at = end;
        }
        out.extend(open);
        out
    }

    #[test]
    fn blocks_find_the_stretches_words_do() {
        // Sizes on and off a block and a word, changes alone, in runs and everywhere, and
        // a buffer that was shorter or longer.
        let mut seed = 7u32;
        let mut next = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        };
        for len in [0usize, 3, 4, 63, 64, 65, 1000, 4099, 44 * 500 + 2] {
            let was: Vec<u8> = (0..len).map(|_| next() as u8).collect();
            for every in [0u32, 1, 7, 50, 900] {
                let mut now = was.clone();
                for byte in now.iter_mut() {
                    if every > 0 && next() % every == 0 {
                        *byte = byte.wrapping_add(1);
                    }
                }
                for shorter in [0, 5, 70] {
                    let old = &was[..len.saturating_sub(shorter)];
                    assert_eq!(
                        stretches(old, &now),
                        by_words(old, &now),
                        "{len} bytes, 1 in {every}, {shorter} fewer"
                    );
                }
                let longer = [&was[..], &[1, 2, 3, 4, 5, 6, 7]].concat();
                assert_eq!(stretches(&longer, &now), by_words(&longer, &now), "{len} bytes, was longer");
            }
        }
    }
}
