//! Connect tokens (`docs/design/net-relay.md`, section 4): what a game's own server hands
//! a player so that a relay with `TOKENS=required` lets it create, join or list. A token
//! says which game, which room or "may create", an opaque `user` of up to 64 bytes and
//! when it expires, and is signed with a key the relay's key derives (keyed BLAKE3). Any
//! language mints one with a hash library: the format is below and in the deploy page.
//!
//! Bytes: version (1), expiry in Unix seconds (8, little-endian), 1 for "may create" or
//! 0 (1), the room's code (6; zeros with "may create"), the game's length (1) and text,
//! the user's length (1) and text, then the 32-byte keyed BLAKE3 of all before. Written
//! as hex.

use super::secure::{hex, unhex};
use super::wire::Code;

/// The version of this format.
const VERSION: u8 = 1;

/// What a token allows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Token {
    pub(crate) expires: u64,
    /// The room it may join, or `None`: it may create one.
    pub(crate) room: Option<Code>,
    pub(crate) game: String,
    pub(crate) user: String,
}

impl Token {
    /// The token signed with `key`, as hex.
    pub(crate) fn mint(&self, key: &[u8; 32]) -> String {
        let mut bytes = vec![VERSION];
        bytes.extend_from_slice(&self.expires.to_le_bytes());
        bytes.push(u8::from(self.room.is_none()));
        bytes.extend_from_slice(&self.room.unwrap_or([0; 6]));
        for text in [&self.game, &self.user] {
            let text = &text.as_bytes()[..text.len().min(255)];
            bytes.push(text.len() as u8);
            bytes.extend_from_slice(text);
        }
        let tag = blake3::keyed_hash(key, &bytes);
        bytes.extend_from_slice(tag.as_bytes());
        hex(&bytes)
    }

    /// A token read and its signature checked against any of `keys`: `None` when it is
    /// not one of theirs or is malformed. Its expiry is the caller's to hold it to.
    pub(crate) fn read(bytes: &[u8], keys: &[[u8; 32]]) -> Option<Self> {
        if bytes.len() < 18 + 32 || bytes[0] != VERSION {
            return None;
        }
        let (signed, tag) = bytes.split_at(bytes.len() - 32);
        let tag = blake3::Hash::from_bytes(tag.try_into().ok()?);
        // `Hash`'s comparison takes the same time whatever differs.
        if !keys.iter().any(|key| blake3::keyed_hash(key, signed) == tag) {
            return None;
        }
        let expires = u64::from_le_bytes(signed[1..9].try_into().ok()?);
        let create = signed[9] == 1;
        let code: Code = signed[10..16].try_into().ok()?;
        let mut at = 16;
        let mut text = || -> Option<String> {
            let n = usize::from(*signed.get(at)?);
            let text = std::str::from_utf8(signed.get(at + 1..at + 1 + n)?).ok()?.to_owned();
            at += 1 + n;
            Some(text)
        };
        let (game, user) = (text()?, text()?);
        (at == signed.len() && user.len() <= 64).then_some(Self {
            expires,
            room: (!create).then_some(code),
            game,
            user,
        })
    }

    /// A token's hex read into bytes.
    pub(crate) fn bytes_of(text: &str) -> Option<Vec<u8>> {
        unhex(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_reads_back_with_its_key_or_the_old_one_and_not_with_another_or_changed() {
        let token = Token {
            expires: 1_800_000_000,
            room: Some(*b"ABC234"),
            game: "com.example.duel@1.0".into(),
            user: "player 7".into(),
        };
        let (key, old, other) = ([1_u8; 32], [2_u8; 32], [3_u8; 32]);
        let bytes = Token::bytes_of(&token.mint(&key)).unwrap();
        assert_eq!(Token::read(&bytes, &[key]), Some(token.clone()));
        assert_eq!(
            Token::read(&Token::bytes_of(&token.mint(&old)).unwrap(), &[key, old]),
            Some(token.clone())
        );
        assert_eq!(Token::read(&bytes, &[other]), None);
        let mut changed = bytes.clone();
        changed[5] ^= 1;
        assert_eq!(Token::read(&changed, &[key]), None, "a later expiry is not ours");
        let create = Token { room: None, ..token };
        assert_eq!(Token::read(&Token::bytes_of(&create.mint(&key)).unwrap(), &[key]), Some(create));
    }
}
