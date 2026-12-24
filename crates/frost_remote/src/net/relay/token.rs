//! Connect tokens, version 2: what a game's own server signs so that the relay knows who
//! plays and what is theirs. A token says which game, which room or none, who the player is
//! (`user`, lasting), what is owned (item numbers) and when it expires, under an HMAC-SHA256
//! with a key the relay's key derives, so that any language signs one with what it has. The
//! bytes are in `docs/guide/guides/relay.md` and are held here by its three vectors.
//!
//! Bytes: version (1), expiry in Unix seconds (8, little-endian), the room's code (6; zeros:
//! none), the game's length (1) and text, the user's length (1) and text, how many items (1)
//! and each one's number (2, little-endian, smallest first, each once), then the HMAC (32) of
//! all before. Written as hex.

use frost_assets::sha256::sha256;

use super::secure::{hex, unhex};
use super::wire::Code;

/// The version of this format.
const VERSION: u8 = 2;
/// The longest a game's text, a user's and a list of items may be.
const MOST: (usize, usize, usize) = (128, 64, 128);
/// The longest token.
pub(crate) const MOST_BYTES: usize = 50 + MOST.0 + MOST.1 + 2 * MOST.2;

/// What a token says.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub(crate) expires: u64,
    /// The one room it lets into, or `None`: any, and it may make one.
    pub(crate) room: Option<Code>,
    pub(crate) game: String,
    pub(crate) user: String,
    /// Item numbers, from 1, smallest first, each once.
    pub(crate) owned: Vec<u16>,
}

impl Token {
    /// The token signed with `key`, as hex. Its items may be in any order.
    pub(crate) fn mint(&self, key: &[u8; 32]) -> String {
        let mut bytes = vec![VERSION];
        bytes.extend_from_slice(&self.expires.to_le_bytes());
        bytes.extend_from_slice(&self.room.unwrap_or_default());
        for text in [&self.game, &self.user] {
            bytes.push(text.len() as u8);
            bytes.extend_from_slice(text.as_bytes());
        }
        let mut owned = self.owned.clone();
        owned.sort_unstable();
        owned.dedup();
        bytes.push(owned.len() as u8);
        bytes.extend(owned.iter().flat_map(|item| item.to_le_bytes()));
        bytes.extend_from_slice(&hmac(key, &bytes));
        hex(&bytes)
    }

    /// A token read and its signature checked against any of `keys`, or in words why it is
    /// none. Its expiry, game and room are the caller's to hold it to.
    pub(crate) fn read(bytes: &[u8], keys: &[[u8; 32]]) -> Result<Self, String> {
        if bytes.first() == Some(&1) {
            return Err("the connect token is of version 1, which this relay reads no more: write the token key again (`frost relay --token-key --out FILE`) and sign version 2 with it, as the relay's guide says.".to_owned());
        }
        let not_ours = || {
            "the connect token is not one signed with this relay's token key (`frost relay --token-key`), or was changed on the way.".to_owned()
        };
        if bytes.first() != Some(&VERSION) || bytes.len() < 50 || bytes.len() > MOST_BYTES {
            return Err(not_ours());
        }
        let (signed, tag) = bytes.split_at(bytes.len() - 32);
        if !keys.iter().any(|key| same(&hmac(key, signed), tag)) {
            return Err(not_ours());
        }
        Self::fields(signed).ok_or_else(|| "the connect token is signed with this relay's token key and does not hold to its format: see the relay's guide for the bytes.".to_owned())
    }

    fn fields(signed: &[u8]) -> Option<Self> {
        let mut rest = &signed[1..];
        let mut take = |n: usize| {
            let (taken, left) = rest.split_at_checked(n)?;
            rest = left;
            Some(taken)
        };
        let expires = u64::from_le_bytes(take(8)?.try_into().ok()?);
        let room: Code = take(6)?.try_into().ok()?;
        let mut text = |most: usize| {
            let n = usize::from(take(1)?[0]);
            let text = std::str::from_utf8(take(n)?).ok()?;
            (n <= most).then(|| text.to_owned())
        };
        let (game, user) = (text(MOST.0)?, text(MOST.1)?);
        let n = usize::from(take(1)?[0]);
        let (items, _) = take(2 * n)?.as_chunks::<2>();
        let owned: Vec<u16> = items.iter().map(|item| u16::from_le_bytes(*item)).collect();
        let in_order = owned.first() != Some(&0) && owned.is_sorted_by(|one, next| one < next);
        (rest.is_empty() && !game.is_empty() && n <= MOST.2 && in_order).then_some(Self {
            expires,
            room: (room != Code::default()).then_some(room),
            game,
            user,
            owned,
        })
    }

    /// A token's hex read into bytes.
    pub(crate) fn bytes_of(text: &str) -> Option<Vec<u8>> {
        unhex(text)
    }
}

/// Whether two tags are one, in the same time whatever differs.
fn same(one: &[u8], other: &[u8]) -> bool {
    one.len() == other.len() && one.iter().zip(other).fold(0, |all, (one, other)| all | (one ^ other)) == 0
}

/// HMAC (RFC 2104) with SHA-256, for a key of 32 bytes.
fn hmac(key: &[u8; 32], bytes: &[u8]) -> [u8; 32] {
    let hash = |pad: u8, bytes: &[u8]| -> [u8; 32] {
        let mut block = vec![pad; 64];
        block.iter_mut().zip(key).for_each(|(byte, key)| *byte ^= key);
        block.extend_from_slice(bytes);
        let hash = unhex(sha256(&block).trim_start_matches("sha256:")).expect("hex");
        hash.try_into().expect("32 bytes")
    };
    hash(0x5c, &hash(0x36, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Key, expiry, room, game, user, items and the whole token: the vectors a signer is held to
    /// (`docs/guide/guides/relay.md`).
    type Vector = (&'static str, u64, Option<Code>, &'static str, &'static str, &'static [u16], &'static str);
    const VECTORS: [Vector; 3] = [
        (
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            1_800_000_000,
            None,
            "com.example.duel@1.0",
            "9f3c1a7be0d24458a6c1d0f2b7e95a13",
            &[],
            "0200d2496b0000000000000000000014636f6d2e6578616d706c652e6475656c40312e302039663363316137626530643234343538613663316430663262376539356131330096b96a784d7af080085afdce59e063e2df14d5754e716748ff9a9cbfba4cb201",
        ),
        (
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            1_800_000_600,
            Some(*b"K7MX2Q"),
            "com.example.duel@1.0",
            "9f3c1a7be0d24458a6c1d0f2b7e95a13",
            &[1, 7, 300],
            "0258d4496b000000004b374d58325114636f6d2e6578616d706c652e6475656c40312e3020396633633161376265306432343435386136633164306632623765393561313303010007002c01357ebfcf80ea97cd2ab1daa078c7ce60e692fed567e58d9da0c370d544b2a065",
        ),
        (
            "fff8f1eae3dcd5cec7c0b9b2aba49d968f88817a736c655e575049423b342d26",
            4_294_967_301,
            None,
            "duel@0",
            "Zoë",
            &[255, 256, 65535],
            "020500000001000000000000000000066475656c4030045a6fc3ab03ff000001ffffdcdeba8407aa86a6fe048812bf73d9e5bba04484a63c5b550dde1e4a4d244308",
        ),
    ];

    #[test]
    fn the_guide_s_three_tokens_are_these_bytes_and_read_back() {
        let guide = include_str!("../../../../../docs/guide/guides/relay.md");
        for (key, expires, room, game, user, owned, text) in VECTORS {
            let key: [u8; 32] = unhex(key).unwrap().try_into().unwrap();
            let token = Token { expires, room, game: game.into(), user: user.into(), owned: owned.to_vec() };
            assert_eq!(token.mint(&key), text);
            assert_eq!(Token::read(&unhex(&text.to_uppercase()).unwrap(), &[key]), Ok(token));
            assert!(guide.contains(text), "the guide has another token for {user}");
        }
        // Items given in any order, or twice, are signed in theirs.
        let token = |owned: &[u16]| Token {
            expires: 9,
            room: None,
            game: "duel@0".into(),
            user: String::new(),
            owned: owned.to_vec(),
        };
        assert_eq!(token(&[7, 1, 7]).mint(&[1; 32]), token(&[1, 7]).mint(&[1; 32]));
    }

    #[test]
    fn a_token_reads_with_its_key_or_the_old_one_and_not_changed_nor_out_of_its_form() {
        let token = Token {
            expires: 1_800_000_000,
            room: Some(*b"ABC234"),
            game: "com.example.duel@1.0".into(),
            user: "player 7".into(),
            owned: vec![3, 4],
        };
        let (key, old, other) = ([1_u8; 32], [2_u8; 32], [3_u8; 32]);
        let bytes = unhex(&token.mint(&key)).unwrap();
        assert_eq!(Token::read(&unhex(&token.mint(&old)).unwrap(), &[key, old]), Ok(token));
        assert!(Token::read(&bytes, &[other]).unwrap_err().contains("not one signed"));
        for at in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[at] ^= 2;
            assert!(Token::read(&changed, &[key]).is_err(), "byte {at}");
            assert!(Token::read(&bytes[..at], &[key]).is_err(), "cut at {at}");
        }
        assert!(Token::read(&[1; 80], &[key]).unwrap_err().contains("version 1"));
        // Signed with the right key, and not in the form: items out of order, twice, or 0, a byte
        // left over, an empty game, a count past the end.
        let signed = |body: &[u8]| {
            let mut bytes = [&[VERSION], &[9; 8][..], &[0; 6], body].concat();
            let tag = hmac(&key, &bytes);
            bytes.extend_from_slice(&tag);
            Token::read(&bytes, &[key])
        };
        assert!(signed(&[1, b'g', 0, 2, 1, 0, 2, 0]).is_ok());
        for body in [
            &[1, b'g', 0, 2, 2, 0, 1, 0][..],
            &[1, b'g', 0, 2, 1, 0, 1, 0],
            &[1, b'g', 0, 1, 0, 0],
            &[1, b'g', 0, 0, 7],
            &[0, 0, 0],
            &[1, b'g', 0, 9, 1, 0],
            &[1, 0xff, 0, 0],
        ] {
            assert!(signed(body).unwrap_err().contains("does not hold to its format"), "{body:?}");
        }
    }
}
