//! SHA-256 (FIPS 180-4), for the hash a source note records of the file it describes.
//!
//! A note says `came = "sha256:…"`, the file as it arrived, written by the editor; the
//! engine hashes the file as it is now to say whether it was changed since. The hash must
//! be the one every other tool computes, so it is the standard one, not the engine's own
//! checksum. Seventy lines are less than a dependency; the tests hold it to the
//! standard's examples.

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Inputs this long or longer are remembered by [`sha256_known`]; shorter ones are hashed
/// each time, which costs about what a fingerprint of them would.
const KNOWN_FROM: usize = 16 << 10;

/// How many inputs [`sha256_known`] remembers before it forgets them all and starts again.
const KNOWN_MOST: usize = 4096;

/// [`sha256`] of `bytes`, remembered for the life of the program by a fingerprint of
/// them: what the cook hashes each time a game is loaded (every picture, model and buffer
/// a key is made of), so a game loaded again, a copy of it or a second session of it in
/// the same program does not hash its files again. The answer is always the standard
/// hash; the fingerprint (two 64-bit lanes over every byte and the length) only finds it.
/// Measured on Embers in a debug build: SHA-256 was 44% of a load.
pub fn sha256_known(bytes: &[u8]) -> String {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    if bytes.len() < KNOWN_FROM {
        return sha256(bytes);
    }
    type Known = Mutex<HashMap<(u64, u64, usize), String>>;
    static KNOWN: OnceLock<Known> = OnceLock::new();
    let known = KNOWN.get_or_init(Mutex::default);
    let print = fingerprint(bytes);
    if let Some(hash) = known.lock().ok().and_then(|known| known.get(&print).cloned()) {
        return hash;
    }
    let hash = sha256(bytes);
    if let Ok(mut known) = known.lock() {
        if known.len() >= KNOWN_MOST {
            known.clear();
        }
        known.insert(print, hash.clone());
    }
    hash
}

/// Two 64-bit lanes over `bytes` eight at a time, each word mixed into both by another
/// multiplier and rotation, then each finished as MurmurHash3 finishes: a different file
/// of the same length gives the same pair about once in 2^128 for files that were not
/// made to. It is also what `frost export` folds the engine's source with, to find a player
/// it has built before: SHA-256 of that source took 0.6 s in a build that is not optimised.
pub fn fingerprint(bytes: &[u8]) -> (u64, u64, usize) {
    let (mut one, mut two) = (0x9E37_79B9_7F4A_7C15u64, 0xC2B2_AE3D_27D4_EB4Fu64);
    let (words, tail) = bytes.as_chunks::<8>();
    for word in words.iter().map(|word| u64::from_le_bytes(*word)) {
        one = (one ^ word).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(31);
        two = (two ^ word.rotate_left(29)).wrapping_mul(0xC4CE_B9FE_1A85_EC53).rotate_left(27);
    }
    let mut last = [0u8; 8];
    last[..tail.len()].copy_from_slice(tail);
    let word = u64::from_le_bytes(last);
    one = (one ^ word).wrapping_mul(0xFF51_AFD7_ED55_8CCD);
    two = (two ^ word.rotate_left(29)).wrapping_mul(0xC4CE_B9FE_1A85_EC53);
    let finish = |mut x: u64| {
        x ^= x >> 33;
        x = x.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        x ^= x >> 33;
        x = x.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        x ^ (x >> 33)
    };
    (finish(one), finish(two ^ one), bytes.len())
}

/// The hash of `bytes`, as `sha256:` and 64 lowercase hexadecimal digits.
pub fn sha256(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in sha256_digest(bytes) {
        text += &format!("{byte:02x}");
    }
    text
}

/// The hash of `bytes`, as its 32 bytes.
pub fn sha256_digest(bytes: &[u8]) -> [u8; 32] {
    let mut state: [u32; 8] =
        [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    // The message, a one bit, zeros, and its length in bits, to a whole number of blocks.
    let mut tail = bytes[bytes.len() / 64 * 64..].to_vec();
    tail.push(0x80);
    while tail.len() % 64 != 56 {
        tail.push(0);
    }
    tail.extend((bytes.len() as u64 * 8).to_be_bytes());
    let whole = &bytes[..bytes.len() / 64 * 64];
    for block in whole.as_chunks::<64>().0.iter().chain(tail.as_chunks::<64>().0) {
        let mut w = [0u32; 64];
        for (word, four) in w.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*four);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let choose = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(choose).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let most = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(most);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (held, add) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *held = held.wrapping_add(add);
        }
    }
    let mut digest = [0; 32];
    for (four, word) in digest.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *four = word.to_be_bytes();
    }
    digest
}

#[cfg(test)]
mod tests {
    use super::{sha256, sha256_known};

    #[test]
    fn the_standard_examples_hash_as_the_standard_says() {
        assert_eq!(sha256(b""), "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256(b"abc"), "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let two_blocks = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(
            sha256(two_blocks),
            "sha256:248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // A million letters a: many whole blocks, and a tail.
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256(&million),
            "sha256:cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        // 55 and 56 bytes: the length fits in the last block, and then it does not.
        assert_eq!(
            sha256(&[b'a'; 55]),
            "sha256:9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318"
        );
        assert_eq!(
            sha256(&[b'a'; 56]),
            "sha256:b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
    }

    #[test]
    fn a_remembered_hash_is_the_standard_one_and_a_changed_byte_is_another() {
        let mut bytes: Vec<u8> = (0..100_003u32).map(|at| (at * 7 % 251) as u8).collect();
        let first = sha256_known(&bytes);
        assert_eq!(first, sha256(&bytes));
        assert_eq!(sha256_known(&bytes), first, "remembered");
        for at in [0, 50_000, 100_002] {
            bytes[at] ^= 1;
            assert_eq!(sha256_known(&bytes), sha256(&bytes), "byte {at} changed");
            assert_ne!(sha256_known(&bytes), first);
            bytes[at] ^= 1;
        }
        bytes.push(0);
        assert_eq!(sha256_known(&bytes), sha256(&bytes), "one longer, the same words");
    }
}
