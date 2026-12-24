//! The relay's security (`docs/design/net-relay.md`, section 4), written from Glenn
//! Fiedler's netcode standard (version 1.02, BSD 3-Clause), with no cryptography of our
//! own: X25519 (`x25519-dalek`) for the key exchange, ChaCha20-Poly1305
//! (`chacha20poly1305`) for every packet, BLAKE3 (`blake3`, pure Rust) to derive keys,
//! sign connect tokens and make the challenge cookie.
//!
//! Where we leave the standard: its connect token carries the connection's keys and so
//! needs a web backend to hand it out; ours is sealed inside a first packet already
//! encrypted to the relay's public key, which a game pins, so a game with no backend can
//! run an `open` relay with the same packets.
//!
//! A sealed datagram is the peers' 11-byte header in the clear (`net/wire.rs`), the
//! packet's number (8 bytes, never used twice in one direction), the body encrypted, and
//! the 16-byte tag over all of it. A number seen before, or too old, is dropped.
//!
//! As in the standard, a connection's keys are its own: they are derived from the key
//! exchange and 32 random bytes the relay chooses when it answers a question, sent in the
//! clear in that answer (`seal_answer`). A question replayed, even from its own address
//! within the cookie's window, is answered under other keys, so no key and number is
//! ever used twice, and a datagram of the old connection opens in none of the new.
//! The question itself is sealed with a key of the exchange alone, number 0, once.

use chacha20poly1305::aead::{AeadInOut, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce, Tag};
use x25519_dalek::{PublicKey, StaticSecret};

/// The peers' header: magic, version, kind, session, sender.
pub(crate) const HEADER: usize = 11;
/// A sealed datagram's bytes beyond the plain one: its number and its tag.
pub(crate) const OVERHEAD: usize = 8 + 16;

/// What a relay's key derives, by its purpose. Changing one changes every key: the date
/// is part of the name so that a later scheme never meets an old one's keys.
#[cfg(feature = "relay")]
const EXCHANGE: &str = "coldwave relay 2026-12-19 key exchange";
#[cfg(feature = "relay")]
const TOKENS: &str = "coldwave relay 2026-12-23 connect token";
#[cfg(feature = "relay")]
const FINGERPRINT: &str = "coldwave relay 2026-12-19 fingerprint";
const SESSION: &str = "coldwave relay 2026-12-19 session keys";
const QUESTION: &str = "coldwave relay 2026-12-19 question";
/// Where the relay's random bytes sit in its answer to a question, after the header.
pub(crate) const FRESH: usize = 32;

/// The relay's secret: 32 bytes, never printed.
#[cfg(feature = "relay")]
#[derive(Clone)]
pub(crate) struct RelayKey([u8; 32]);

#[cfg(feature = "relay")]
impl RelayKey {
    pub(crate) fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The 32 bytes themselves: for a key that is used as it is (a token key from a file).
    pub(crate) fn secret(&self) -> [u8; 32] {
        self.0
    }

    /// The key-exchange secret derived from it.
    pub(crate) fn exchange(&self) -> StaticSecret {
        StaticSecret::from(blake3::derive_key(EXCHANGE, &self.0))
    }

    /// What a game pins: safe to print.
    pub(crate) fn public(&self) -> [u8; 32] {
        PublicKey::from(&self.exchange()).to_bytes()
    }

    /// The key connect tokens are signed with.
    pub(crate) fn token_key(&self) -> [u8; 32] {
        blake3::derive_key(TOKENS, &self.0)
    }

    /// What names the key in a log or a printout: 8 hex digits.
    pub(crate) fn fingerprint(&self) -> String {
        hex(&blake3::derive_key(FINGERPRINT, &self.0)[..4])
    }
}

/// Lowercase hex.
#[cfg(feature = "relay")]
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Hex read back, `None` unless every pair is hex.
pub(crate) fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok()).collect()
}

/// One direction of a connection: its cipher and the next number it sends.
pub(crate) struct Sending {
    cipher: ChaCha20Poly1305,
    next: u64,
}

/// The other direction: its cipher, and which numbers came, the newest and the 64
/// before it (bit k: newest - 1 - k), as the standard's replay protection keeps them.
pub(crate) struct Receiving {
    cipher: ChaCha20Poly1305,
    newest: Option<u64>,
    seen: u64,
}

fn nonce(number: u64) -> Nonce {
    let mut bytes = [0_u8; 12];
    bytes[4..].copy_from_slice(&number.to_le_bytes());
    Nonce::from(bytes)
}

/// The two directions' keys of a connection: from the exchange, both public keys and the
/// relay's random bytes for it; the client's to the relay first.
fn session_keys(exchange: &Exchange, fresh: &[u8; FRESH]) -> ([u8; 32], [u8; 32]) {
    let mut hasher = blake3::Hasher::new_derive_key(SESSION);
    hasher.update(&exchange.shared).update(&exchange.client).update(&exchange.relay).update(fresh);
    let mut both = [0_u8; 64];
    hasher.finalize_xof().fill(&mut both);
    let (up, down) = both.split_at(32);
    (up.try_into().expect("32"), down.try_into().expect("32"))
}

impl Sending {
    pub(crate) fn new(key: &[u8; 32], first: u64) -> Self {
        Self { cipher: ChaCha20Poly1305::new(key.into()), next: first }
    }

    /// `plain` (a header and a body) sealed over `out`: the header, the number, the body
    /// encrypted, the tag. Allocates nothing once `out` is large enough.
    pub(crate) fn seal(&mut self, plain: &[u8], out: &mut Vec<u8>) {
        let number = self.next;
        self.next += 1;
        out.clear();
        out.extend_from_slice(&plain[..HEADER.min(plain.len())]);
        out.extend_from_slice(&number.to_le_bytes());
        let body = out.len();
        out.extend_from_slice(&plain[HEADER.min(plain.len())..]);
        let (aad, body) = out.split_at_mut(body);
        let tag = self
            .cipher
            .encrypt_inout_detached(&nonce(number), aad, body.into())
            .expect("a datagram is short");
        out.extend_from_slice(&tag);
    }
}

/// The client's question, number 0 of its direction, sealed: the body encrypted and its
/// tag, the number and the header being known to both ends (`wire::covered`).
pub(crate) fn seal_question(key: &[u8; 32], covered: &[u8], plain: &[u8]) -> Vec<u8> {
    let cipher = ChaCha20Poly1305::new(key.into());
    let mut out = plain.to_vec();
    let tag = cipher.encrypt_inout_detached(&nonce(0), covered, out.as_mut_slice().into()).expect("short");
    out.extend_from_slice(&tag);
    out
}

/// The question opened, or `None` when it is not authentic.
pub(crate) fn open_question(key: &[u8; 32], covered: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new(key.into());
    let (body, tag) = sealed.split_at(sealed.len().checked_sub(16)?);
    let mut out = body.to_vec();
    let tag = Tag::try_from(tag).ok()?;
    cipher.decrypt_inout_detached(&nonce(0), covered, out.as_mut_slice().into(), &tag).ok()?;
    Some(out)
}

impl Receiving {
    pub(crate) fn new(key: &[u8; 32]) -> Self {
        Self { cipher: ChaCha20Poly1305::new(key.into()), newest: None, seen: 0 }
    }

    /// `sealed` opened over `out` as the plain datagram (header and body), or `None` when
    /// it is not authentic, is too short, or its number came before or is too old.
    pub(crate) fn open(&mut self, sealed: &[u8], out: &mut Vec<u8>) -> Option<()> {
        let number = self.opens(sealed, out)?;
        self.mark(number);
        Some(())
    }

    /// The number of `sealed`, opened over `out` as [`Receiving::open`] opens it and not
    /// taken for having come: whether it is from this connection's other end.
    pub(crate) fn opens(&self, sealed: &[u8], out: &mut Vec<u8>) -> Option<u64> {
        if sealed.len() < HEADER + OVERHEAD {
            return None;
        }
        let number = u64::from_le_bytes(sealed[HEADER..HEADER + 8].try_into().ok()?);
        if self.was_seen(number) {
            return None;
        }
        let (aad, rest) = sealed.split_at(HEADER + 8);
        let (body, tag) = rest.split_at(rest.len() - 16);
        out.clear();
        out.extend_from_slice(&aad[..HEADER]);
        out.extend_from_slice(body);
        let tag = Tag::try_from(tag).ok()?;
        self.cipher.decrypt_inout_detached(&nonce(number), aad, (&mut out[HEADER..]).into(), &tag).ok()?;
        Some(number)
    }

    fn was_seen(&self, number: u64) -> bool {
        match self.newest {
            None => false,
            Some(newest) if number > newest => false,
            Some(newest) if number == newest => true,
            Some(newest) => newest - number > 64 || self.seen >> (newest - number - 1) & 1 == 1,
        }
    }

    fn mark(&mut self, number: u64) {
        match self.newest {
            Some(newest) if number < newest => self.seen |= 1 << (newest - number - 1),
            Some(newest) => {
                let ahead = number - newest;
                self.seen = if ahead > 64 {
                    0
                } else {
                    (self.seen << 1 | 1).checked_shl(ahead as u32 - 1).unwrap_or(0)
                };
                self.newest = Some(number);
            }
            None => self.newest = Some(number),
        }
    }
}

/// A key exchange done, from either end: the client's, from its key of this connection
/// and the relay's public key; or the relay's, from its secret and the client's public
/// key. `None` when it gives a key that is no one's (a public key of low order).
pub(crate) fn exchange(
    mine: &StaticSecret,
    theirs: &[u8; 32],
    client: &[u8; 32],
    relay: &[u8; 32],
) -> Option<Exchange> {
    let shared = mine.diffie_hellman(&PublicKey::from(*theirs));
    if !shared.was_contributory() {
        return None;
    }
    let mut hasher = blake3::Hasher::new_derive_key(QUESTION);
    hasher.update(shared.as_bytes()).update(client).update(relay);
    Some(Exchange {
        shared: *shared.as_bytes(),
        client: *client,
        relay: *relay,
        question: *hasher.finalize().as_bytes(),
    })
}

/// What a key exchange gives: the key the client's question is sealed with, and what a
/// connection's keys are derived from with the relay's random bytes.
pub(crate) struct Exchange {
    shared: [u8; 32],
    client: [u8; 32],
    relay: [u8; 32],
    pub(crate) question: [u8; 32],
}

impl Exchange {
    /// The connection the relay's random bytes `fresh` make, from one end. Each direction
    /// numbers from 0: its keys are this connection's alone.
    pub(crate) fn connection(&self, fresh: &[u8; FRESH], is_relay: bool) -> Connection {
        let (up, down) = session_keys(self, fresh);
        let (sending, receiving) = if is_relay { (down, up) } else { (up, down) };
        Connection {
            sending: Sending::new(&sending, 0),
            receiving: Receiving::new(&receiving),
            fresh: *fresh,
        }
    }

    /// The relay's answer to a question opened, with the connection its random bytes
    /// make: `None` when it is not this exchange's (`seal_answer`).
    pub(crate) fn open_answer(&self, sealed: &[u8], out: &mut Vec<u8>) -> Option<Connection> {
        if sealed.len() < HEADER + FRESH + OVERHEAD {
            return None;
        }
        let fresh: [u8; FRESH] = sealed[HEADER..HEADER + FRESH].try_into().ok()?;
        let mut stripped = sealed[..HEADER].to_vec();
        stripped.extend_from_slice(&sealed[HEADER + FRESH..]);
        let mut made = self.connection(&fresh, false);
        made.receiving.open(&stripped, out)?;
        Some(made)
    }
}

/// A connection's two directions, and the relay's random bytes that made its keys.
pub(crate) struct Connection {
    pub(crate) sending: Sending,
    pub(crate) receiving: Receiving,
    pub(crate) fresh: [u8; FRESH],
}

impl Connection {
    /// The relay's answer to a question: `plain` sealed as any datagram, with the relay's
    /// random bytes in the clear after the header, so the client can make the keys. A
    /// wrong byte there makes other keys, and the tag fails.
    pub(crate) fn seal_answer(&mut self, plain: &[u8], out: &mut Vec<u8>) {
        self.sending.seal(plain, out);
        let at = HEADER.min(out.len());
        out.splice(at..at, self.fresh);
    }
}

#[cfg(all(test, feature = "relay"))]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_datagram_opens_once_and_a_changed_or_repeated_one_does_not() {
        let relay_key = RelayKey::new([7; 32]);
        let client_secret = StaticSecret::from([9; 32]);
        let client_public = PublicKey::from(&client_secret).to_bytes();
        let relay_public = relay_key.public();
        let client = exchange(&client_secret, &relay_public, &client_public, &relay_public).unwrap();
        let relay = exchange(&relay_key.exchange(), &client_public, &client_public, &relay_public).unwrap();
        assert_eq!(client.question, relay.question);
        let question = seal_question(&client.question, b"covered", b"a question");
        assert_eq!(
            open_question(&relay.question, b"covered", &question).as_deref(),
            Some(&b"a question"[..])
        );
        assert_eq!(open_question(&relay.question, b"other", &question), None);
        // The relay's answer carries its random bytes: the client makes the same keys.
        let mut answering = relay.connection(&[4; FRESH], true);
        let (mut answer, mut opened_answer) = (Vec::new(), Vec::new());
        answering.seal_answer(b"VNET\x02\x13\x01\x00\x00\x00\x00a room", &mut answer);
        let mut client_made = client.open_answer(&answer, &mut opened_answer).unwrap();
        assert_eq!(&opened_answer[11..], b"a room");
        let mut tampered = answer.clone();
        tampered[HEADER] ^= 1;
        assert!(client.open_answer(&tampered, &mut opened_answer).is_none(), "the random bytes are bound");
        let (mut up, mut down_c, mut down, mut up_r) =
            (client_made.sending, client_made.receiving, answering.sending, answering.receiving);
        let _ = &mut client_made.fresh;
        let plain = b"VNET\x02\x04\x01\x00\x00\x00\x01inputs of a step".to_vec();
        let (mut sealed, mut opened) = (Vec::new(), Vec::new());
        up.seal(&plain, &mut sealed);
        assert_eq!(sealed.len(), plain.len() + OVERHEAD);
        assert_ne!(
            &sealed[HEADER + 8..HEADER + 8 + 6],
            &plain[HEADER..HEADER + 6],
            "the body is not in the clear"
        );
        assert!(up_r.open(&sealed, &mut opened).is_some());
        assert_eq!(opened, plain);
        assert!(up_r.open(&sealed, &mut opened).is_none(), "a repeat is dropped");
        let mut changed = sealed.clone();
        changed[3] ^= 1;
        assert!(up_r.open(&changed, &mut opened).is_none(), "the header is authenticated");
        down.seal(&plain, &mut sealed);
        assert!(down_c.open(&sealed, &mut opened).is_some());

        // Out of order within 64 opens once each; older than 64 behind the newest does not.
        let mut early = Vec::new();
        up.seal(&plain, &mut early);
        let mut later = Vec::new();
        for _ in 0..10 {
            up.seal(&plain, &mut later);
        }
        assert!(up_r.open(&later, &mut opened).is_some());
        assert!(up_r.open(&early, &mut opened).is_some());
        assert!(up_r.open(&early, &mut opened).is_none());
        for _ in 0..70 {
            up.seal(&plain, &mut later);
        }
        assert!(up_r.open(&later, &mut opened).is_some());
        let mut old = Vec::new();
        Sending { cipher: ChaCha20Poly1305::new(&[0; 32].into()), next: 0 }.seal(&plain, &mut old);
        assert!(up_r.open(&old, &mut opened).is_none());

        // Another relay's key gives other keys: nothing opens.
        let other = RelayKey::new([8; 32]);
        let mut wrong = exchange(&other.exchange(), &client_public, &client_public, &other.public())
            .unwrap()
            .connection(&[4; FRESH], true)
            .receiving;
        up.seal(&plain, &mut sealed);
        assert!(wrong.open(&sealed, &mut opened).is_none());
        // The same question answered again: other random bytes, other keys.
        let mut again = relay.connection(&[5; FRESH], true).receiving;
        up.seal(&plain, &mut sealed);
        assert!(again.open(&sealed, &mut opened).is_none(), "a replayed question makes a new connection");
        assert_eq!(relay_key.fingerprint().len(), 8);
        assert_eq!(unhex(&hex(&[0, 255, 16])), Some(vec![0, 255, 16]));
    }

    /// What security costs the relay, on this machine: one connection's key exchange and
    /// question, and one datagram sealed and opened (`docs/multiplayer.md`).
    #[test]
    #[ignore = "a measurement"]
    fn costs() {
        let relay_key = RelayKey::new([7; 32]);
        let (secret, public) = (relay_key.exchange(), relay_key.public());
        let clients: Vec<[u8; 32]> = (0..2000_u32)
            .map(|k| {
                let mut bytes = [9; 32];
                bytes[..4].copy_from_slice(&k.to_le_bytes());
                PublicKey::from(&StaticSecret::from(bytes)).to_bytes()
            })
            .collect();
        let question = vec![5_u8; 120];
        let began = std::time::Instant::now();
        for client in &clients {
            let made = exchange(&secret, client, client, &public).unwrap();
            std::hint::black_box(open_question(&made.question, b"covered", &question));
            std::hint::black_box(made.connection(&[1; FRESH], true));
        }
        let handshake = began.elapsed().as_secs_f64() * 1e6 / clients.len() as f64;
        let made = exchange(&secret, &clients[0], &clients[0], &public).unwrap();
        let (mut sending, mut receiving) =
            (made.connection(&[1; FRESH], true).sending, Receiving::new(&made.question));
        let mut sending_up = Sending::new(&made.question, 1);
        let (mut sealed, mut opened) = (Vec::new(), Vec::new());
        for size in [64, 160, 1200] {
            let plain = vec![3_u8; size];
            let n = 200_000;
            let began = std::time::Instant::now();
            for _ in 0..n {
                sending.seal(&plain, &mut sealed);
                std::hint::black_box(&sealed);
            }
            let seal = began.elapsed().as_secs_f64() * 1e6 / n as f64;
            let began = std::time::Instant::now();
            for _ in 0..n {
                sending_up.seal(&plain, &mut sealed);
                receiving.open(&sealed, &mut opened).unwrap();
            }
            let both = began.elapsed().as_secs_f64() * 1e6 / n as f64;
            println!("COSTS {size} bytes: seal {seal:.3} us, seal and open {both:.3} us");
        }
        println!("COSTS handshake {handshake:.1} us");
    }
}
