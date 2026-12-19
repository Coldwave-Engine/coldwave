//! What goes between a client and a relay, beside the peers' own messages (`net/wire.rs`,
//! whose header, `Input`, `Sum`, `Bye` and `Refuse` these share): asking for a room, the
//! relay's challenge and answer, the list of rooms, the runs of several players' inputs
//! in one datagram, and the step at which one player's world differs.
//!
//! A client's first datagram is padded to `MOST` bytes, and the relay answers it with
//! fewer (`relay.rs`, "no amplification").

use super::super::wire::{head, Reader, Writer, MOST, VERSION};

/// Several players' runs of inputs and the relay's acknowledgement of the client's own.
pub(crate) const RUNS: u8 = 16;
/// A client asks: create, join or list. Padded to `MOST` bytes.
pub(crate) const ASK: u8 = 17;
/// The relay's answer to a first datagram: echo this cookie.
pub(crate) const CHALLENGE: u8 = 18;
/// The relay's answer to create or join: the room's code, the seat, how many players.
pub(crate) const ROOM: u8 = 19;
/// The relay's answer to list.
pub(crate) const ROOMS: u8 = 20;
/// The relay found the worlds to differ: the first step, and the player whose differs.
pub(crate) const DIFFERS: u8 = 21;
/// The sender of a relay's datagram: no player.
pub(crate) const RELAY: u8 = 255;

/// The 31 symbols of a room's code: no 0, O, 1, I or L, which are mistaken for each
/// other.
pub(crate) const SYMBOLS: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// A room's code: 6 of `SYMBOLS`.
pub(crate) type Code = [u8; 6];

/// What a client asks of a relay.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    /// A room for `players`, listed or not.
    Create { players: u8, listed: bool },
    /// A seat in the room of this code.
    Join { code: Code },
    /// The listed rooms of the game that have a seat.
    List,
}

/// What a client asks, sealed inside its first datagram: the game (`id@version`), the
/// hash of its files, what it asks, and its connect token (empty: none).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Asked {
    pub(crate) game: String,
    pub(crate) files: u64,
    /// How many actions a player's step has: the width of every input it will send.
    pub(crate) actions: u16,
    pub(crate) ask: Ask,
    pub(crate) token: Vec<u8>,
}

/// A first datagram read: the cookie it echoes (0: none yet), the client's public key for
/// this connection, and its question sealed to the relay's key.
pub(crate) struct First<'a> {
    pub(crate) cookie: u64,
    pub(crate) public: [u8; 32],
    /// What the seal covers besides the question: the header and the public key.
    pub(crate) covered: [u8; 43],
    pub(crate) sealed: &'a [u8],
}

/// A run of one player's inputs in a `RUNS` datagram, its values in the reader's memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Run {
    pub(crate) player: u8,
    pub(crate) first: u64,
    pub(crate) actions: u16,
    /// Where its values are in the memory read into, and how many.
    pub(crate) at: usize,
    pub(crate) len: usize,
}

/// A listed room.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Listed {
    pub(crate) code: Code,
    pub(crate) players: u8,
    pub(crate) seated: u8,
}

/// The question's bytes, before they are sealed.
pub(crate) fn write_asked(asked: &Asked) -> Vec<u8> {
    let mut out = Vec::with_capacity(128);
    let mut w = Writer(&mut out);
    w.text(&asked.game);
    w.u64(asked.files);
    w.u16(asked.actions);
    match &asked.ask {
        Ask::Create { players, listed } => {
            w.u8(1);
            w.u8(*players);
            w.u8(u8::from(*listed));
        }
        Ask::Join { code } => {
            w.u8(2);
            w.0.extend_from_slice(code);
        }
        Ask::List => w.u8(3),
    }
    w.u16(asked.token.len() as u16);
    w.0.extend_from_slice(&asked.token);
    out
}

pub(crate) fn read_asked(bytes: &[u8]) -> Option<Asked> {
    let mut r = Reader(bytes);
    let (game, files, actions) = (r.text()?, r.u64()?, r.u16()?);
    let ask = match r.u8()? {
        1 => Ask::Create { players: r.u8()?, listed: r.u8()? == 1 },
        2 => Ask::Join { code: r.take(6)?.try_into().ok()? },
        3 => Ask::List,
        _ => return None,
    };
    let n = usize::from(r.u16()?);
    let token = r.take(n)?.to_vec();
    r.0.is_empty().then_some(Asked { game, files, actions, ask, token })
}

/// What the seal of a first datagram covers besides the question: its header and the
/// client's public key (not the cookie, which changes while the question does not).
pub(crate) fn covered(public: &[u8; 32]) -> [u8; 43] {
    let mut head_bytes = Vec::with_capacity(11);
    head(&mut Writer(&mut head_bytes), ASK, 0, RELAY);
    let mut covered = [0_u8; 43];
    covered[..11].copy_from_slice(&head_bytes);
    covered[11..].copy_from_slice(public);
    covered
}

/// The first datagram, padded to `MOST` bytes: the header, the cookie, the client's
/// public key, the sealed question's length and the sealed question.
pub(crate) fn write_ask(cookie: u64, public: &[u8; 32], sealed: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(MOST);
    let mut w = Writer(&mut out);
    head(&mut w, ASK, 0, RELAY);
    w.u64(cookie);
    w.0.extend_from_slice(public);
    w.u16(sealed.len() as u16);
    w.0.extend_from_slice(sealed);
    out.resize(MOST, 0);
    out
}

/// The tag that ends a sealed question: what a question sent again must match.
pub(crate) fn tag_of(sealed: &[u8]) -> [u8; 16] {
    let mut tag = [0_u8; 16];
    let n = sealed.len().min(16);
    tag[16 - n..].copy_from_slice(&sealed[sealed.len() - n..]);
    tag
}

/// A first datagram: `None` unless it is whole, padded to `MOST` with zeros.
pub(crate) fn read_ask(bytes: &[u8]) -> Option<First<'_>> {
    if bytes.len() != MOST {
        return None;
    }
    let mut r = body(bytes, ASK)?.1;
    let cookie = r.u64()?;
    let public: [u8; 32] = r.take(32)?.try_into().ok()?;
    let n = usize::from(r.u16()?);
    let at = bytes.len() - r.0.len();
    let sealed = bytes.get(at..at + n)?;
    bytes[at + n..].iter().all(|byte| *byte == 0).then_some(First {
        cookie,
        public,
        covered: covered(&public),
        sealed,
    })
}

/// The header of one of the relay's kinds read, and the reader after it: the session and
/// the sender.
fn body(bytes: &[u8], kind: u8) -> Option<((u32, u8), Reader<'_>)> {
    let mut r = Reader(bytes);
    if r.take(4)? != super::super::wire::MAGIC || r.u8()? != VERSION || r.u8()? != kind {
        return None;
    }
    Some(((r.u32()?, r.u8()?), r))
}

/// The relay's challenge, written over `out`.
pub(crate) fn write_challenge(out: &mut Vec<u8>, cookie: u64) {
    let mut w = Writer(out);
    head(&mut w, CHALLENGE, 0, RELAY);
    w.u64(cookie);
}

pub(crate) fn read_challenge(bytes: &[u8]) -> Option<u64> {
    let mut r = body(bytes, CHALLENGE)?.1;
    let cookie = r.u64()?;
    r.0.is_empty().then_some(cookie)
}

/// The relay's answer to create or join, written over `out`.
pub(crate) fn write_room(out: &mut Vec<u8>, session: u32, seat: u8, code: &Code, players: u8) {
    let mut w = Writer(out);
    head(&mut w, ROOM, session, seat);
    w.0.extend_from_slice(code);
    w.u8(players);
}

/// The session, the seat, the code and how many players.
pub(crate) fn read_room(bytes: &[u8]) -> Option<(u32, u8, Code, u8)> {
    let ((session, seat), mut r) = body(bytes, ROOM)?;
    let code = r.take(6)?.try_into().ok()?;
    let players = r.u8()?;
    r.0.is_empty().then_some((session, seat, code, players))
}

/// The relay's list, written over `out`: as many rooms as fit in `room` bytes.
pub(crate) fn write_rooms(out: &mut Vec<u8>, rooms: &[Listed], room: usize) {
    let mut w = Writer(out);
    head(&mut w, ROOMS, 0, RELAY);
    let n = rooms.len().min(room.saturating_sub(12) / 8).min(255);
    w.u8(n as u8);
    for listed in &rooms[..n] {
        w.0.extend_from_slice(&listed.code);
        w.u8(listed.players);
        w.u8(listed.seated);
    }
}

pub(crate) fn read_rooms(bytes: &[u8]) -> Option<Vec<Listed>> {
    let mut r = body(bytes, ROOMS)?.1;
    let n = r.u8()?;
    let rooms = (0..n)
        .map(|_| Some(Listed { code: r.take(6)?.try_into().ok()?, players: r.u8()?, seated: r.u8()? }))
        .collect::<Option<Vec<_>>>()?;
    r.0.is_empty().then_some(rooms)
}

/// Begins a `RUNS` datagram over `out`; then `run` for each run and `end` once.
pub(crate) fn begin_runs(out: &mut Vec<u8>, session: u32, runs: u8) {
    let mut w = Writer(out);
    head(&mut w, RUNS, session, RELAY);
    w.u8(runs);
}

/// One player's run: `values` are its steps' inputs from `first` on, `actions` a step.
pub(crate) fn run(out: &mut Vec<u8>, player: u8, first: u64, actions: u16, values: &[f32]) {
    let mut w = Writer(out);
    w.u8(player);
    w.small(first);
    w.small(u64::from(actions));
    w.small(values.len() as u64);
    for value in values {
        w.u32(value.to_bits());
    }
}

/// Ends a `RUNS` datagram: the newest step of the client's own player the relay holds
/// every input up to; the seats heard from since the last, a bit each; and which of the
/// client's datagrams came (`Receiving::window`).
pub(crate) fn end_runs(out: &mut Vec<u8>, held: u64, news: u8, newest: u64, seen: u64) {
    let mut w = Writer(out);
    w.small(held);
    w.u8(news);
    w.small(newest);
    w.u64(seen);
}

/// What ends a `RUNS`: see [`end_runs`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) session: u32,
    pub(crate) held: u64,
    pub(crate) news: u8,
    pub(crate) newest: u64,
    pub(crate) seen: u64,
}

/// A `RUNS` datagram read into memory that is kept: its session, its runs (values in
/// `values`) and the relay's acknowledgement of the reader's own inputs.
pub(crate) fn read_runs(bytes: &[u8], values: &mut Vec<f32>, runs: &mut Vec<Run>) -> Option<Said> {
    let ((session, _), mut r) = body(bytes, RUNS)?;
    values.clear();
    runs.clear();
    for _ in 0..r.u8()? {
        let (player, first) = (r.u8()?, r.small()?);
        let actions = u16::try_from(r.small()?).ok()?;
        let len = usize::try_from(r.small()?).ok().filter(|n| *n <= MOST / 4)?;
        let at = values.len();
        for _ in 0..len {
            values.push(f32::from_bits(r.u32()?));
        }
        runs.push(Run { player, first, actions, at, len });
    }
    let said = Said { session, held: r.small()?, news: r.u8()?, newest: r.small()?, seen: r.u64()? };
    r.0.is_empty().then_some(said)
}

/// The relay's word that the worlds differ, written over `out`.
pub(crate) fn write_differs(out: &mut Vec<u8>, session: u32, step: u64, player: u8) {
    let mut w = Writer(out);
    head(&mut w, DIFFERS, session, RELAY);
    w.u64(step);
    w.u8(player);
}

pub(crate) fn read_differs(bytes: &[u8]) -> Option<(u64, u8)> {
    let mut r = body(bytes, DIFFERS)?.1;
    let found = (r.u64()?, r.u8()?);
    r.0.is_empty().then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_relay_s_messages_read_back_and_a_short_first_datagram_is_not_read() {
        for ask in [Ask::Create { players: 8, listed: true }, Ask::Join { code: *b"ABC234" }, Ask::List] {
            let asked = Asked {
                game: "com.example.duel@1.0".into(),
                files: 77,
                actions: 15,
                ask,
                token: vec![1, 2, 3],
            };
            assert_eq!(read_asked(&write_asked(&asked)), Some(asked));
        }
        let bytes = write_ask(9, &[4; 32], &[5; 40]);
        assert_eq!(bytes.len(), MOST);
        let first = read_ask(&bytes).unwrap();
        assert_eq!((first.cookie, first.public, first.sealed), (9, [4; 32], &[5_u8; 40][..]));
        assert!(read_ask(&bytes[..MOST - 1]).is_none(), "not padded: not read");
        let mut out = Vec::new();
        write_challenge(&mut out, 5);
        assert_eq!(read_challenge(&out), Some(5));
        write_room(&mut out, 3, 1, b"ZZZ999", 2);
        assert_eq!(read_room(&out), Some((3, 1, *b"ZZZ999", 2)));
        let listed = vec![Listed { code: *b"AAAAAA", players: 4, seated: 1 }; 300];
        write_rooms(&mut out, &listed, MOST);
        assert!(out.len() <= MOST);
        assert_eq!(read_rooms(&out).unwrap().len(), 148);
        write_differs(&mut out, 3, 120, 1);
        assert_eq!(read_differs(&out), Some((120, 1)));

        begin_runs(&mut out, 7, 2);
        run(&mut out, 0, 10, 2, &[1.0, -1.0, 0.0, 0.5]);
        run(&mut out, 3, 12, 2, &[0.25, 0.0]);
        end_runs(&mut out, 40, 0b101, 9, 0b11);
        let (mut values, mut runs) = (Vec::new(), Vec::new());
        assert_eq!(
            read_runs(&out, &mut values, &mut runs),
            Some(Said { session: 7, held: 40, news: 0b101, newest: 9, seen: 0b11 })
        );
        assert_eq!(runs[1], Run { player: 3, first: 12, actions: 2, at: 4, len: 2 });
        assert_eq!(values, [1.0, -1.0, 0.0, 0.5, 0.25, 0.0]);
    }
}
