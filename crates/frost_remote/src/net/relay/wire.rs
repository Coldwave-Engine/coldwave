//! What goes between a client and a relay, beside the peers' own messages (`net/wire.rs`,
//! whose header, `Input`, `Sum`, `Bye` and `Refuse` these share): asking for a room, the
//! relay's challenge and answer, the list of rooms, the runs of several players' inputs
//! in one datagram, and the step at which one player's world differs.
//!
//! A client's first datagram is padded to `MOST` bytes, and the relay answers it with
//! fewer (`handshake.rs`, "no amplification").

use super::super::transport::Room;
use super::super::wire::{head, Reader, Writer, MOST, VERSION};

/// Several players' runs of inputs and the relay's acknowledgement of the client's own.
pub(crate) const RUNS: u8 = 16;
/// A client asks: create, join or list. Padded to `MOST` bytes.
pub(crate) const ASK: u8 = 17;
/// The relay's answer to a first datagram: echo this cookie.
pub(crate) const CHALLENGE: u8 = 18;
/// The relay's answer to a question for a seat, and its word of the room since: the code,
/// the seat, how many players, who is there and whether the game has begun. A client that
/// waits for the game to begin asks for it with the header alone.
pub(crate) const ROOM: u8 = 19;
/// The relay's answer to list.
pub(crate) const ROOMS: u8 = 20;
/// The relay found the worlds to differ: the first step, and the player whose differs.
pub(crate) const DIFFERS: u8 = 21;
/// What a client's page said, for the relay to give a step (`words.rs`).
pub(crate) const WORD: u8 = 22;
/// The kinds of word: the page's own, a line of TOML; and a connect token: a client's whole,
/// the relay's what it says of its player.
pub(crate) const SAID: u8 = 0;
pub(crate) const TOKEN: u8 = 1;
/// The most bytes a word is, its kind before them.
pub(crate) const MOST_WORD: usize = 513;
/// Beside a seat's number: a word of its page's ends the run, at the run's last step.
const WORDED: u8 = 0x80;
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
    /// A room for `players`, whose game begins with `begin_with` of them, listed or not, and
    /// waits `late_ms` for an input that others have given (`clock.rs`).
    Create { players: u8, begin_with: u8, late_ms: u16, listed: bool },
    /// A seat in the room of this code.
    Join { code: Code },
    /// A seat in a listed room of the game that has one, else a listed room made.
    Any { players: u8, begin_with: u8, late_ms: u16 },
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
    /// Which of them are motion, a bit each: ruled 0 where one came too late (`clock.rs`).
    pub(crate) motions: u32,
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

/// A run of one player's inputs in a `RUNS` datagram: its steps, where their values are in the
/// memory read into, and where in the datagram is what the player's page said at its last step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Run {
    pub(crate) player: u8,
    pub(crate) first: u64,
    pub(crate) steps: usize,
    pub(crate) at: usize,
    pub(crate) word: Option<(usize, usize)>,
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
    w.u32(asked.motions);
    match &asked.ask {
        Ask::Create { players, begin_with, late_ms, listed } => {
            w.u8(1);
            w.u8(*players);
            w.u8(*begin_with);
            w.u16(*late_ms);
            w.u8(u8::from(*listed));
        }
        Ask::Join { code } => {
            w.u8(2);
            w.0.extend_from_slice(code);
        }
        Ask::List => w.u8(3),
        Ask::Any { players, begin_with, late_ms } => {
            w.u8(4);
            w.u8(*players);
            w.u8(*begin_with);
            w.u16(*late_ms);
        }
    }
    w.u16(asked.token.len() as u16);
    w.0.extend_from_slice(&asked.token);
    out
}

pub(crate) fn read_asked(bytes: &[u8]) -> Option<Asked> {
    let mut r = Reader(bytes);
    let (game, files, actions, motions) = (r.text()?, r.u64()?, r.u16()?, r.u32()?);
    let ask = match r.u8()? {
        1 => Ask::Create { players: r.u8()?, begin_with: r.u8()?, late_ms: r.u16()?, listed: r.u8()? == 1 },
        2 => Ask::Join { code: r.take(6)?.try_into().ok()? },
        3 => Ask::List,
        4 => Ask::Any { players: r.u8()?, begin_with: r.u8()?, late_ms: r.u16()? },
        _ => return None,
    };
    let n = usize::from(r.u16()?);
    let token = r.take(n)?.to_vec();
    r.0.is_empty().then_some(Asked { game, files, actions, motions, ask, token })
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

/// The relay's word of a seat's room, written over `out`.
pub(crate) fn write_room(out: &mut Vec<u8>, session: u32, seat: u8, room: &Room) {
    let mut w = Writer(out);
    head(&mut w, ROOM, session, seat);
    w.0.extend_from_slice(&room.code);
    w.u8(room.players);
    w.u32(room.there);
    w.u8(u8::from(room.begun) | u8::from(room.late) << 1);
}

/// A client asks for that word, over `out`.
pub(crate) fn ask_room(out: &mut Vec<u8>, session: u32, seat: u8) {
    head(&mut Writer(out), ROOM, session, seat);
}

/// The session, the seat and the room.
pub(crate) fn read_room(bytes: &[u8]) -> Option<(u32, u8, Room)> {
    let ((session, seat), mut r) = body(bytes, ROOM)?;
    let code = r.take(6)?.try_into().ok()?;
    let (players, there, said) = (r.u8()?, r.u32()?, r.u8()?);
    let room = Room { code, players, there, begun: said & 1 != 0, late: said & 2 != 0 };
    r.0.is_empty().then_some((session, seat, room))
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

/// Begins a `RUNS` datagram over `out`: every step in it is near `base`, the newest that is
/// late now. Then `run` for each
/// run and `end_runs` once.
pub(crate) fn begin_runs(out: &mut Vec<u8>, session: u32, base: u64) {
    out.clear();
    let mut w = Writer(out);
    head(&mut w, RUNS, session, RELAY);
    w.small(base);
}

/// One seat's run: its steps' values from `first` on, `width` a step, as many steps as fit in
/// `most` bytes: how many.
pub(crate) fn run(
    out: &mut Vec<u8>,
    seat: u8,
    (base, first): (u64, u64),
    values: &[f32],
    width: usize,
    most: usize,
) -> usize {
    let start = out.len();
    let mut w = Writer(out);
    w.u8(seat);
    w.near(base, first);
    let head = w.0.len() - start;
    let steps = w.steps(values, width, most.saturating_sub(head + 1));
    if steps == 0 {
        out.truncate(start);
    }
    steps
}

/// Ends the run that begins at `start` of `out` with what its seat's page said at its last
/// step: false, and nothing written, when the datagram has no room for it.
pub(crate) fn run_says(out: &mut Vec<u8>, start: usize, word: &[u8]) -> bool {
    let fits = out.len() + 2 + word.len() <= MOST - RUNS_END;
    if fits {
        out[start] |= WORDED;
        let mut w = Writer(out);
        w.u16(word.len() as u16);
        w.0.extend_from_slice(word);
    }
    fits
}

/// The most bytes [`end_runs`] writes.
pub(crate) const RUNS_END: usize = 13;

/// Ends a `RUNS` datagram: the newest step of its own the relay heard the reader give, how
/// many steps early it was (none or fewer: too late to count), and how many words of the
/// reader's page the relay took, past 255 from 0 again.
pub(crate) fn end_runs(out: &mut Vec<u8>, base: u64, newest: u64, early: i64, words: u8) {
    let mut w = Writer(out);
    w.u8(RELAY);
    w.near(base, newest);
    w.u8(early.clamp(-127, 127) as i8 as u8);
    w.u8(words);
}

/// What a client's page said, its number from 1, written over `out`.
pub(crate) fn write_word(out: &mut Vec<u8>, session: u32, seat: u8, number: u32, word: &[u8]) {
    let mut w = Writer(out);
    head(&mut w, WORD, session, seat);
    w.u32(number);
    w.0.extend_from_slice(word);
}

/// The session, the number, and the word: its kind and its bytes.
pub(crate) fn read_word(bytes: &[u8]) -> Option<(u32, u32, &[u8])> {
    let ((session, _), mut r) = body(bytes, WORD)?;
    let number = r.u32()?;
    (2..=MOST_WORD).contains(&r.0.len()).then_some((session, number, r.0))
}

/// What a `RUNS` says beside its runs: the newest step that is late now, up to which every
/// input is ruled, and what ends it ([`end_runs`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) session: u32,
    pub(crate) ruled: u64,
    pub(crate) newest: u64,
    pub(crate) early: i64,
    pub(crate) words: u8,
}

/// A `RUNS` datagram read into memory that is kept: its runs, their values (`width` a step) in
/// `values`, and what it says of the reader's own.
pub(crate) fn read_runs(
    bytes: &[u8],
    width: u16,
    values: &mut Vec<f32>,
    runs: &mut Vec<Run>,
) -> Option<Said> {
    let ((session, _), mut r) = body(bytes, RUNS)?;
    let base = r.small()?;
    values.clear();
    runs.clear();
    loop {
        let player = r.u8()?;
        if player == RELAY {
            break;
        }
        let (first, at) = (r.near(base)?, values.len());
        let steps = r.steps(usize::from(width), values)?;
        let mut word = None;
        if player & WORDED != 0 {
            let n = usize::from(r.u16()?);
            let from = bytes.len() - r.0.len();
            r.take(n)?;
            word = Some((from, from + n));
        }
        runs.push(Run { player: player & !WORDED, first, steps, at, word });
    }
    let (newest, early) = (r.near(base)?, i64::from(r.u8()? as i8));
    let said = Said { session, ruled: base, newest, early, words: r.u8()? };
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
        for ask in [
            Ask::Create { players: 8, begin_with: 3, late_ms: 100, listed: true },
            Ask::Join { code: *b"ABC234" },
            Ask::Any { players: 4, begin_with: 2, late_ms: 60 },
            Ask::List,
        ] {
            let asked = Asked {
                game: "com.example.duel@1.0".into(),
                files: 77,
                actions: 15,
                motions: 0b101,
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
        let room = Room { code: *b"ZZZ999", players: 2, there: 0b10, begun: true, late: true };
        write_room(&mut out, 3, 1, &room);
        assert_eq!(read_room(&out), Some((3, 1, room)));
        let listed = vec![Listed { code: *b"AAAAAA", players: 4, seated: 1 }; 300];
        write_rooms(&mut out, &listed, MOST);
        assert!(out.len() <= MOST);
        assert_eq!(read_rooms(&out).unwrap().len(), 148);
        write_differs(&mut out, 3, 120, 1);
        assert_eq!(read_differs(&out), Some((120, 1)));

        begin_runs(&mut out, 7, 9);
        assert_eq!(run(&mut out, 0, (9, 10), &[1.0, -1.0, 0.0, 0.5, 0.0, 1.0], 3, 60), 2);
        let start = out.len();
        assert_eq!(run(&mut out, 3, (9, 2), &[0.25, 0.0, 1.0], 3, 60), 1);
        assert!(run_says(&mut out, start, b"\0hi") && !run_says(&mut Vec::new(), 0, &[0; MOST]));
        assert_eq!(run(&mut out, 4, (9, 2), &[0.25, 0.0, 1.0], 3, 6), 0, "no room: not begun");
        end_runs(&mut out, 9, 40, -3, 5);
        let (mut values, mut runs) = (Vec::new(), Vec::new());
        assert_eq!(
            read_runs(&out, 3, &mut values, &mut runs),
            Some(Said { session: 7, ruled: 9, newest: 40, early: -3, words: 5 })
        );
        let word = runs[1].word;
        assert_eq!(word.map(|(from, to)| &out[from..to]), Some(&b"\0hi"[..]));
        assert_eq!(
            runs,
            [
                Run { player: 0, first: 10, steps: 2, at: 0, word: None },
                Run { player: 3, first: 2, steps: 1, at: 6, word }
            ]
        );
        write_word(&mut out, 7, 3, 1, b"\0hi");
        assert_eq!(read_word(&out), Some((7, 1, &b"\0hi"[..])));
        write_word(&mut out, 7, 3, 1, &[0; MOST_WORD + 1]);
        assert_eq!(read_word(&out), None, "too long");
        assert_eq!(values, [1.0, -1.0, 0.0, 0.5, 0.0, 1.0, 0.25, 0.0, 1.0]);
    }
}
