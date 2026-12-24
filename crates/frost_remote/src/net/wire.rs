//! What goes between peers: one datagram a message, little-endian, each beginning with
//! `VNET`, the version, the kind, the session's number and the sending peer.
//!
//! Inputs travel as the recording holds them: a player, the first step, and each step's
//! value of every action, so a recording made from the wire replays bit for bit; the last
//! value of a step says whether the player's pointer is held (`rollback.rs`'s `row`, since
//! version 3). Since version 4 a step says only what changed since the one before it
//! ([`Writer::steps`]), so keys held down cost a byte or two however many steps go again.
//! Since version 2 the numbers of an `Input` are small: the steps the sender played, in as
//! many bytes as they need (7 bits a byte), and every other step as its distance from that
//! one, which is a byte in play.
//!
//! Two programs of two versions do not play together, and say so: those 11 bytes and a
//! `Refuse` (its code and its sentence, each a length in 2 bytes and its text) are the
//! same in every version, so a host answers a `Hello` of another version with a `Refuse`
//! written as that version (`refuse_version`), and a joiner answered in another version
//! stops with the same refusal: `E0570`.

use super::rollback::AWAY;

/// The four bytes every datagram begins with.
pub(super) const MAGIC: &[u8; 4] = b"VNET";
/// The version of this format.
pub(crate) const VERSION: u8 = 5;
/// In an `Input`'s acknowledgements, a player number from here on is no player's (a game
/// has 16 at most) and its number no step: it travels as it is, not as a distance.
pub(crate) const NO_PLAYER: u8 = 250;
/// To a relay: a run of inputs began past what the sender holds, so send again from there.
#[cfg_attr(not(feature = "relayed"), allow(dead_code))]
pub(crate) const AGAIN: u8 = 251;
/// The most bytes a datagram may have: what loopback and most networks carry whole.
pub(crate) const MOST: usize = 1200;
/// The most bytes of a moment one `Chunk` carries: a datagram less its header (11
/// bytes), the chunk's number (4) and its length (2).
pub(crate) const CHUNK: usize = MOST - 17;
/// The most chunk numbers one `Missing` names.
pub(crate) const MOST_MISSING: usize = 256;

/// The kinds the reading thread answers (`link.rs`).
pub(crate) const HELLO: u8 = 1;
pub(crate) const INPUT: u8 = 4;
/// The kinds a relay passes on between a late joiner and who sends it the game's moment.
pub(crate) const REFUSE: u8 = 3;
pub(crate) const SEAT: u8 = 11;
pub(crate) const CHUNKS: u8 = 12;
pub(crate) const MISSING: u8 = 13;

/// The kind of a datagram that begins as ours, before it is read whole.
pub(crate) fn kind(bytes: &[u8]) -> Option<u8> {
    (bytes.len() > 5 && bytes[..4] == *MAGIC && bytes[4] == VERSION).then(|| bytes[5])
}

/// The version of a datagram that begins as ours in another version than this program's.
pub(crate) fn other_version(bytes: &[u8]) -> Option<u8> {
    (bytes.len() > 5 && bytes[..4] == *MAGIC && bytes[4] != VERSION).then(|| bytes[4])
}

/// The session and the sender a datagram of ours names in its header.
#[cfg(feature = "relay")]
pub(crate) fn sender(bytes: &[u8]) -> Option<(u32, u8)> {
    kind(bytes)?;
    Some((u32::from_le_bytes(bytes.get(6..10)?.try_into().ok()?), *bytes.get(10)?))
}

/// Whether a datagram of another version is a `Hello`: the one kind answered.
pub(crate) fn is_hello(bytes: &[u8]) -> bool {
    bytes.get(5) == Some(&HELLO)
}

/// What a program is told that speaks another version of this: `E0570`.
pub(crate) fn version_problem(theirs: u8) -> String {
    format!(
        "the two programs speak two versions of Coldwave's multiplayer, {VERSION} here and {theirs} there: every player needs the same version of the engine. Update the older one."
    )
}

/// The refusal of a program of version `theirs`, written as its own version reads it.
pub(crate) fn refuse_version(theirs: u8) -> Vec<u8> {
    let message = Message::Refuse { code: "E0570".to_owned(), problem: version_problem(theirs) };
    let mut bytes = write(0, 0, &message);
    bytes[4] = theirs;
    bytes
}

/// One message.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Message {
    /// A peer asks to join: the hash of its game's files, the engine it runs, and the
    /// token of the seat it had, coming back to it (0: none).
    Hello { files: u64, engine: String, token: u64 },
    /// The host's answer: the peer's number (its player), how many players, and where
    /// every peer is, by number (the host's own address as the joiner reached it is 0).
    /// `token` is the seat's: what its player shows to come back to it (`net/join.rs`).
    Welcome { peer: u8, players: u8, peers: Vec<(u8, std::net::SocketAddrV4)>, token: u64 },
    /// The host refuses: a code and its sentence.
    Refuse { code: String, problem: String },
    /// A player's inputs from step `first` on, and the newest step of each player the
    /// sender holds every input up to.
    /// `played` is the steps the sender has played: with the acknowledgements, what
    /// tells two peers' clocks apart (`Net::ahead`).
    Input { player: u8, first: u64, actions: u16, values: Vec<f32>, acks: Vec<(u8, u64)>, played: u64 },
    /// The world's checksum after a confirmed step.
    Sum { step: u64, sum: u64 },
    /// The checksum of each part of the world after a step, to find where two differ.
    /// Sent in pieces that each fit a datagram: `total` is how many parts there are.
    Parts { step: u64, total: u16, parts: Vec<(String, u64)> },
    /// The values of one field after a step, by thing.
    Values { step: u64, part: String, values: Vec<(String, String)> },
    /// Who last wrote the value that differs, on the sender's side: blame.value's
    /// `writer` as JSON text, `null` when it could not be said.
    Written { step: u64, said: String },
    /// A player was dropped for silence by the peer that decides: its input is at rest
    /// from step `from` on, on every peer.
    Gone { player: u8, from: u64 },
    /// The peer is leaving: its player's input is at rest from step `from` on.
    Bye { from: u64 },
    /// The host's answer to a joiner once the game has begun: its seat (its player),
    /// how many players, every peer in the game, and the moment it is sent (`net/join.rs`):
    /// its step, its size in bytes and how many chunks it comes in.
    Seat {
        peer: u8,
        players: u8,
        step: u64,
        bytes: u64,
        chunks: u32,
        peers: Vec<(u8, std::net::SocketAddrV4)>,
        token: u64,
    },
    /// One chunk of the moment, by its number from 0.
    Chunk { number: u32, bytes: Vec<u8> },
    /// The joiner lacks these chunks (none: it is still there, downloading).
    Missing { numbers: Vec<u32> },
    /// The joiner has the moment and has played up to the others: it may be given a step.
    Ready,
    /// A player joined: its input is at rest before step `from` and its own from then
    /// on, and its peer is at `address`.
    Joined { player: u8, from: u64, address: std::net::SocketAddrV4 },
}

/// A datagram read, with the session and peer it came from.
#[derive(Debug, PartialEq)]
pub(crate) struct Datagram {
    pub(crate) session: u32,
    pub(crate) from: u8,
    pub(crate) message: Message,
}

pub(super) struct Writer<'a>(pub(super) &'a mut Vec<u8>);

impl Writer<'_> {
    pub(super) fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    pub(super) fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(super) fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(super) fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(super) fn text(&mut self, v: &str) {
        let bytes = &v.as_bytes()[..v.len().min(u16::MAX as usize)];
        self.u16(bytes.len() as u16);
        self.0.extend_from_slice(bytes);
    }
    /// A number in as many bytes as it needs: 7 bits a byte, the lowest first, the top
    /// bit of a byte saying another follows.
    pub(super) fn small(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.0.push(v as u8 | 0x80);
            v >>= 7;
        }
        self.0.push(v as u8);
    }
    /// A number as its distance from `base`, either way: near it, one byte.
    pub(super) fn near(&mut self, base: u64, v: u64) {
        let away = v.wrapping_sub(base) as i64;
        self.small(((away << 1) ^ (away >> 63)) as u64);
    }
    /// Steps' values, `width` a step, as many whole steps as fit in `most` more bytes (255 at
    /// most): how many. A byte says how many; then each step is the set of its values that
    /// changed since the step before (since zeros, for the first), 64 of them a number, and
    /// those values. A step with none says how many after it change nothing either. A value
    /// is a byte when it is a whole number from -126 to 127 or `AWAY`, else a byte and its bits.
    pub(super) fn steps(&mut self, values: &[f32], width: usize, most: usize) -> usize {
        let (count, end) = (self.0.len(), self.0.len() + most);
        self.u8(0);
        let mut rows = values.chunks_exact(width.max(1)).take(255).peekable();
        let (mut before, mut n) = (None::<&[f32]>, 0);
        while let Some(row) = rows.next() {
            let start = self.0.len();
            let was = |at: usize| before.map_or(0, |before| before[at].to_bits());
            let changed = |at: &usize| row[*at].to_bits() != was(*at);
            for from in (0..width).step_by(64) {
                let of = (from..width.min(from + 64)).filter(changed);
                self.small(of.fold(0_u64, |set, at| set | 1 << (at - from)));
            }
            let mut same = 0;
            if !(0..width).any(|at| changed(&at)) {
                let still = |next: &&[f32]| next.iter().zip(row).all(|(a, b)| a.to_bits() == b.to_bits());
                while rows.next_if(still).is_some() {
                    same += 1;
                }
                self.small(same as u64);
            }
            for value in (0..width).filter(changed).map(|at| row[at]) {
                let whole = value as i8;
                if value.to_bits() == AWAY.to_bits() {
                    self.u8(NOBODY);
                } else if whole > -127 && f32::from(whole).to_bits() == value.to_bits() {
                    self.u8(whole as u8);
                } else {
                    self.u8(BITS);
                    self.u32(value.to_bits());
                }
            }
            if self.0.len() > end {
                self.0.truncate(start);
                break;
            }
            n += 1 + same;
            before = Some(row);
        }
        self.0[count] = n as u8;
        n
    }
}

/// The two bytes that are no whole number of a step's value: `AWAY`, and that its bits follow.
const NOBODY: u8 = 0x80;
const BITS: u8 = 0x81;
/// The most values a step read may have: far past any game's actions, so that no datagram
/// has a reader ask for more memory than it is worth.
const MOST_WIDTH: usize = 256;

pub(super) struct Reader<'a>(pub(super) &'a [u8]);

impl Reader<'_> {
    pub(super) fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }
    pub(super) fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    pub(super) fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    pub(super) fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().expect("four")))
    }
    pub(super) fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().expect("eight")))
    }
    pub(super) fn text(&mut self) -> Option<String> {
        let n = usize::from(self.u16()?);
        self.take(n).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    pub(super) fn small(&mut self) -> Option<u64> {
        let mut v = 0_u64;
        for shift in (0..64).step_by(7) {
            let byte = self.u8()?;
            v |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(v);
            }
        }
        None
    }
    /// Steps as [`Writer::steps`] wrote them, after those in `values`: how many.
    pub(super) fn steps(&mut self, width: usize, values: &mut Vec<f32>) -> Option<usize> {
        let (n, start) = (usize::from(self.u8()?), values.len());
        let mut sets = [0_u64; MOST_WIDTH / 64];
        if n > 0 && !(1..=MOST_WIDTH).contains(&width) {
            return None;
        }
        while values.len() < start + n * width {
            let row = values.len();
            match row > start {
                true => values.extend_from_within(row - width..),
                false => values.resize(row + width, 0.0),
            }
            for set in &mut sets[..width.div_ceil(64)] {
                *set = self.small()?;
            }
            if sets == [0; MOST_WIDTH / 64] {
                for _ in 0..self.small()?.min(255) {
                    values.extend_from_within(row..row + width);
                }
            }
            for at in (0..MOST_WIDTH).filter(|at| sets[at / 64] >> (at % 64) & 1 == 1) {
                let value = match self.u8()? {
                    NOBODY => AWAY,
                    BITS => f32::from_bits(self.u32()?),
                    whole => f32::from(whole as i8),
                };
                *values.get_mut(row + at).filter(|_| at < width)? = value;
            }
        }
        (values.len() == start + n * width).then_some(n)
    }
    pub(super) fn near(&mut self, base: u64) -> Option<u64> {
        let folded = self.small()?;
        let away = (folded >> 1) as i64 ^ -((folded & 1) as i64);
        Some(base.wrapping_add(away as u64))
    }
}

/// A datagram's inputs, lent: what `Message::Input` owns.
pub(crate) struct Input<'a> {
    pub(crate) player: u8,
    pub(crate) first: u64,
    /// The values of a step: one for each action, and whether the pointer is held.
    pub(crate) actions: u16,
    pub(crate) values: &'a [f32],
    pub(crate) acks: &'a [(u8, u64)],
    pub(crate) played: u64,
}

/// What a session keeps to read and write inputs into, so that a datagram allocates
/// nothing: an `Input`'s values and acknowledgements, taken by `read_with` and given back
/// by whoever read them.
pub(crate) type Spare = (Vec<f32>, Vec<(u8, u64)>);

pub(super) fn head(w: &mut Writer<'_>, kind: u8, session: u32, from: u8) {
    w.0.clear();
    w.0.extend_from_slice(MAGIC);
    w.u8(VERSION);
    w.u8(kind);
    w.u32(session);
    w.u8(from);
}

fn input(w: &mut Writer<'_>, input: &Input<'_>) {
    let Input { player, first, actions, values, acks, played } = *input;
    w.small(played);
    w.u8(player);
    w.near(played, first);
    w.small(u64::from(actions));
    // What a datagram holds, or one step where a step alone is more.
    let width = usize::from(actions);
    w.steps(values, width, (MOST - 64 - 11 * acks.len()).max(6 * width + 8));
    w.u8(acks.len() as u8);
    for (player, step) in acks {
        w.u8(*player);
        match *player < NO_PLAYER {
            true => w.near(played, *step),
            false => w.small(*step),
        }
    }
}

/// A datagram of inputs, written over `out`: `write` of a `Message::Input` with nothing
/// allocated once `out` is large enough.
pub(crate) fn write_input(out: &mut Vec<u8>, session: u32, from: u8, inputs: &Input<'_>) {
    let mut w = Writer(out);
    head(&mut w, INPUT, session, from);
    input(&mut w, inputs);
}

/// The datagram's bytes.
pub(crate) fn write(session: u32, from: u8, message: &Message) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(64);
    let mut w = Writer(&mut bytes);
    let kind = match message {
        Message::Hello { .. } => HELLO,
        Message::Welcome { .. } => 2,
        Message::Refuse { .. } => REFUSE,
        Message::Input { .. } => INPUT,
        Message::Sum { .. } => 5,
        Message::Parts { .. } => 6,
        Message::Values { .. } => 7,
        Message::Bye { .. } => 8,
        Message::Written { .. } => 9,
        Message::Gone { .. } => 10,
        Message::Seat { .. } => SEAT,
        Message::Chunk { .. } => CHUNKS,
        Message::Missing { .. } => MISSING,
        Message::Ready => 14,
        Message::Joined { .. } => 15,
    };
    head(&mut w, kind, session, from);
    match message {
        Message::Hello { files, engine, token } => {
            w.u64(*files);
            w.text(engine);
            w.u64(*token);
        }
        Message::Welcome { peer, players, peers, token } => {
            w.u64(*token);
            w.u8(*peer);
            w.u8(*players);
            w.u8(peers.len() as u8);
            for (number, address) in peers {
                w.u8(*number);
                w.u32(u32::from(*address.ip()));
                w.u16(address.port());
            }
        }
        Message::Refuse { code, problem } => {
            w.text(code);
            w.text(problem);
        }
        Message::Input { player, first, actions, values, acks, played } => {
            let lent =
                Input { player: *player, first: *first, actions: *actions, values, acks, played: *played };
            input(&mut w, &lent);
        }
        Message::Sum { step, sum } => {
            w.u64(*step);
            w.u64(*sum);
        }
        Message::Parts { step, total, parts } => {
            w.u64(*step);
            w.u16(*total);
            w.u16(parts.len() as u16);
            for (name, sum) in parts {
                w.text(name);
                w.u64(*sum);
            }
        }
        Message::Values { step, part, values } => {
            w.u64(*step);
            w.text(part);
            w.u16(values.len() as u16);
            for (thing, value) in values {
                w.text(thing);
                w.text(value);
            }
        }
        Message::Written { step, said } => {
            w.u64(*step);
            w.text(said);
        }
        Message::Bye { from } => w.u64(*from),
        Message::Seat { peer, players, step, bytes, chunks, peers, token } => {
            w.u64(*token);
            w.u8(*peer);
            w.u8(*players);
            w.u64(*step);
            w.u64(*bytes);
            w.u32(*chunks);
            w.u8(peers.len() as u8);
            for (number, address) in peers {
                w.u8(*number);
                w.u32(u32::from(*address.ip()));
                w.u16(address.port());
            }
        }
        Message::Chunk { number, bytes } => {
            w.u32(*number);
            w.u16(bytes.len() as u16);
            w.0.extend_from_slice(bytes);
        }
        Message::Missing { numbers } => {
            w.u16(numbers.len() as u16);
            for number in numbers {
                w.u32(*number);
            }
        }
        Message::Ready => {}
        Message::Joined { player, from, address } => {
            w.u8(*player);
            w.u64(*from);
            w.u32(u32::from(*address.ip()));
            w.u16(address.port());
        }
        Message::Gone { player, from } => {
            w.u8(*player);
            w.u64(*from);
        }
    }
    bytes
}

/// The datagram in `bytes`, or `None` for one that is not ours or not whole.
pub(crate) fn read(bytes: &[u8]) -> Option<Datagram> {
    read_with(bytes, &mut Spare::default())
}

/// `read`, an `Input`'s values and acknowledgements read into `spare`'s memory and taken
/// from it: the reader gives them back when it is done with them.
pub(crate) fn read_with(bytes: &[u8], spare: &mut Spare) -> Option<Datagram> {
    let mut r = Reader(bytes);
    if r.take(4)? != MAGIC || r.u8()? != VERSION {
        return None;
    }
    let kind = r.u8()?;
    let session = r.u32()?;
    let from = r.u8()?;
    let message = match kind {
        HELLO => Message::Hello { files: r.u64()?, engine: r.text()?, token: r.u64()? },
        2 => {
            let token = r.u64()?;
            let (peer, players, n) = (r.u8()?, r.u8()?, r.u8()?);
            let mut peers = Vec::new();
            for _ in 0..n {
                let number = r.u8()?;
                let ip = std::net::Ipv4Addr::from(r.u32()?);
                peers.push((number, std::net::SocketAddrV4::new(ip, r.u16()?)));
            }
            Message::Welcome { peer, players, peers, token }
        }
        REFUSE => Message::Refuse { code: r.text()?, problem: r.text()? },
        INPUT => {
            let played = r.small()?;
            let (player, first) = (r.u8()?, r.near(played)?);
            let actions = u16::try_from(r.small()?).ok()?;
            let (mut values, mut acks) = std::mem::take(spare);
            values.clear();
            r.steps(usize::from(actions), &mut values)?;
            acks.clear();
            for _ in 0..r.u8()? {
                let player = r.u8()?;
                acks.push((player, if player < NO_PLAYER { r.near(played)? } else { r.small()? }));
            }
            Message::Input { player, first, actions, values, acks, played }
        }
        5 => Message::Sum { step: r.u64()?, sum: r.u64()? },
        6 => {
            let (step, total) = (r.u64()?, r.u16()?);
            let n = r.u16()?;
            let parts = (0..n).map(|_| Some((r.text()?, r.u64()?))).collect::<Option<Vec<_>>>()?;
            Message::Parts { step, total, parts }
        }
        7 => {
            let (step, part) = (r.u64()?, r.text()?);
            let n = r.u16()?;
            let values = (0..n).map(|_| Some((r.text()?, r.text()?))).collect::<Option<Vec<_>>>()?;
            Message::Values { step, part, values }
        }
        8 => Message::Bye { from: r.u64()? },
        9 => Message::Written { step: r.u64()?, said: r.text()? },
        10 => Message::Gone { player: r.u8()?, from: r.u64()? },
        SEAT => {
            let token = r.u64()?;
            let (peer, players, step, bytes, chunks, n) =
                (r.u8()?, r.u8()?, r.u64()?, r.u64()?, r.u32()?, r.u8()?);
            let mut peers = Vec::new();
            for _ in 0..n {
                let number = r.u8()?;
                let ip = std::net::Ipv4Addr::from(r.u32()?);
                peers.push((number, std::net::SocketAddrV4::new(ip, r.u16()?)));
            }
            Message::Seat { peer, players, step, bytes, chunks, peers, token }
        }
        CHUNKS => {
            let number = r.u32()?;
            let n = usize::from(r.u16()?);
            Message::Chunk { number, bytes: r.take(n)?.to_vec() }
        }
        MISSING => {
            let n = r.u16()?;
            Message::Missing { numbers: (0..n).map(|_| r.u32()).collect::<Option<Vec<_>>>()? }
        }
        14 => Message::Ready,
        15 => {
            let (player, from) = (r.u8()?, r.u64()?);
            let ip = std::net::Ipv4Addr::from(r.u32()?);
            Message::Joined { player, from, address: std::net::SocketAddrV4::new(ip, r.u16()?) }
        }
        _ => return None,
    };
    r.0.is_empty().then_some(Datagram { session, from, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_reads_back_as_it_was_written_and_a_stranger_is_let_go() {
        let address = std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 4000);
        let messages = [
            Message::Hello { files: 7, engine: "r191".into(), token: 0x1234_5678_9abc },
            Message::Welcome { peer: 1, players: 2, peers: vec![(0, address)], token: u64::MAX },
            Message::Refuse { code: "E0541".into(), problem: "other files.".into() },
            Message::Input {
                player: 1,
                first: 9,
                actions: 2,
                values: vec![-1.0, 1.0, f32::from_bits(1), 0.0],
                acks: vec![(0, 8)],
                played: 12,
            },
            Message::Sum { step: 30, sum: u64::MAX },
            Message::Parts { step: 30, total: 1, parts: vec![("Transform.x".into(), 3)] },
            Message::Values {
                step: 30,
                part: "Transform.x".into(),
                values: vec![("ball".into(), "131.5".into())],
            },
            Message::Written { step: 30, said: "{\"kind\":\"script\"}".into() },
            Message::Gone { player: 2, from: 300 },
            Message::Bye { from: 301 },
            Message::Seat {
                peer: 3,
                players: 4,
                step: 300,
                bytes: 15_304,
                chunks: 13,
                peers: vec![(0, address)],
                token: 7,
            },
            Message::Chunk { number: 12, bytes: vec![7; CHUNK] },
            Message::Missing { numbers: vec![1, 5, 12] },
            Message::Ready,
            Message::Joined { player: 3, from: 321, address },
        ];
        for message in messages {
            let bytes = write(42, 1, &message);
            assert!(bytes.len() <= MOST);
            assert_eq!(read(&bytes), Some(Datagram { session: 42, from: 1, message }));
            assert_eq!(read(&bytes[..bytes.len() - 1]), None, "a datagram cut short");
        }
        assert_eq!(read(b"GET / HTTP/1.1"), None);
    }

    /// An `Input`'s numbers read back whatever they are, and in play they are small: two
    /// steps of one action and the pointer, acknowledged, with its datagram's number and what was heard.
    #[test]
    fn an_input_s_numbers_read_back_at_every_size_and_are_small_in_play() {
        let input = |played: u64, first: u64, acks: Vec<(u8, u64)>| Message::Input {
            player: 1,
            first,
            actions: 2,
            values: vec![1.0, 0.0, -1.0, 1.0],
            acks,
            played,
        };
        for played in [0, 1, 127, 128, 20_000, u64::from(u32::MAX) + 9, u64::MAX] {
            for away in [0_i64, 1, -1, 63, -64, 64, 600, -70_000, i64::MAX, i64::MIN] {
                let first = played.wrapping_add(away as u64);
                let message = input(played, first, vec![(0, first), (7, played), (254, u64::MAX), (250, 0)]);
                let bytes = write(42, 1, &message);
                assert_eq!(read(&bytes), Some(Datagram { session: 42, from: 1, message }));
            }
        }
        // Ten minutes in: step 36,000, inputs from two steps back, the other's held to
        // one step back, this datagram the 36,100th and the 36,050th of theirs heard.
        let acks = vec![(0, 35_999), (254, 36_100), (253, 36_050), (252, 0)];
        let bytes = write(42, 1, &input(36_000, 35_999, acks));
        assert_eq!(
            bytes.len(),
            36,
            "11 of head, 3 + 1 + 1 + 1, 1 + 2 + 3 of values, 1 + 2 + 4 + 4 + 2 (of each step what changed)"
        );
    }

    /// Steps read back bit for bit whatever they hold, as many as fit are said, and keys
    /// held down cost nothing a step.
    #[test]
    fn steps_say_only_what_changed_and_read_back_bit_for_bit() {
        let back = |values: &[f32], width: usize, most: usize| {
            let mut bytes = Vec::new();
            let n = Writer(&mut bytes).steps(values, width, most);
            let (mut read, mut reader) = (vec![7.0], Reader(&bytes));
            assert_eq!(reader.steps(width, &mut read), Some(n));
            assert!(reader.0.is_empty());
            let bits = |values: &[f32]| values.iter().map(|value| value.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&read[1..]), bits(&values[..n * width]));
            for cut in 0..bytes.len() {
                assert_eq!(Reader(&bytes[..cut]).steps(width, &mut Vec::new()), None, "cut at {cut}");
            }
            (n, bytes.len())
        };
        let odd =
            [0.0, -0.0, 0.5, -1.0, 127.0, 128.0, -126.0, -127.0, AWAY, f32::MAX, f32::from_bits(1), 1.0];
        for width in [1, 2, 3, 4, 6, 12] {
            assert_eq!(back(&odd, width, 1200).0, 12 / width);
        }
        assert_eq!(back(&[], 3, 1200), (0, 1));
        assert_eq!(back(&[1.0, 0.0, 1.0].repeat(64), 3, 1200), (64, 6), "held down");
        assert_eq!(back(&[AWAY; 600], 3, 1200), (200, 8), "nobody there");
        assert_eq!(back(&[0.0; 300], 100, 1200), (3, 4), "two sets of a hundred values");
        let turning: Vec<f32> = (1..=300).map(|step| step as f32 / 7.0).collect();
        let (fit, bytes) = back(&turning, 1, 100);
        assert!(fit > 12 && fit < 20 && bytes <= 100, "{fit} steps in {bytes} bytes");
        // More steps than there are values for, and a value past the width.
        assert_eq!(Reader(&[2, 0, 200]).steps(1, &mut Vec::new()), None);
        assert_eq!(Reader(&[1, 2, 1]).steps(1, &mut Vec::new()), None);
    }

    /// Inputs written over kept bytes and read into kept memory are the same datagram,
    /// and neither asks for memory once what is kept is large enough: the bytes, the
    /// values and the acknowledgements stay where they were.
    #[test]
    fn inputs_are_written_and_read_in_memory_that_is_kept() {
        let (values, acks) = (vec![1.0, 1.0, 0.5, 0.0], vec![(0, 8), (254, 3), (253, 2), (252, 0)]);
        let lent = Input { player: 1, first: 9, actions: 2, values: &values, acks: &acks, played: 12 };
        let message = Message::Input {
            player: 1,
            first: 9,
            actions: 2,
            values: values.clone(),
            acks: acks.clone(),
            played: 12,
        };
        let mut bytes = Vec::new();
        write_input(&mut bytes, 42, 1, &lent);
        assert_eq!(bytes, write(42, 1, &message));
        let mut spare = Spare::default();
        let (mut at, mut rounds) = ((bytes.as_ptr(), values.as_ptr(), acks.as_ptr()), 0);
        for round in 0..100 {
            write_input(&mut bytes, 42, 1, &lent);
            let datagram = read_with(&bytes, &mut spare).unwrap();
            assert_eq!(datagram.message, message);
            let Message::Input { values, acks, .. } = datagram.message else { panic!() };
            let now = (bytes.as_ptr(), values.as_ptr(), acks.as_ptr());
            spare = (values, acks);
            if round > 0 && now == at {
                rounds += 1;
            }
            at = now;
        }
        assert_eq!(rounds, 99, "after the first, every round in the same memory");
    }

    /// What writing and reading a datagram of inputs costs, with new memory each time
    /// and with memory kept: a measurement, printed (docs/multiplayer.md).
    #[test]
    #[ignore = "a measurement: cargo test --release -p frost_remote --lib -- --ignored --nocapture a_datagram_of_inputs_written"]
    fn a_datagram_of_inputs_written_and_read_a_million_times() {
        let (values, acks) = (vec![1.0; 6], vec![(0, 35_999), (254, 36_100), (253, 36_050), (252, 0)]);
        let message = Message::Input {
            player: 1,
            first: 35_998,
            actions: 2,
            values: values.clone(),
            acks: acks.clone(),
            played: 36_000,
        };
        let lent =
            Input { player: 1, first: 35_998, actions: 2, values: &values, acks: &acks, played: 36_000 };
        let (mut new, mut kept) = (f64::MAX, f64::MAX);
        let (mut bytes, mut spare) = (Vec::new(), Spare::default());
        for _ in 0..5 {
            let start = std::time::Instant::now();
            for _ in 0..1_000_000 {
                // As a peer did: the values and the acknowledgements gathered, then written.
                let message = std::hint::black_box(message.clone());
                let bytes = write(42, 1, &message);
                std::hint::black_box(read(std::hint::black_box(&bytes)));
            }
            new = new.min(start.elapsed().as_secs_f64() * 1000.0);
            let start = std::time::Instant::now();
            for _ in 0..1_000_000 {
                write_input(&mut bytes, 42, 1, std::hint::black_box(&lent));
                let datagram = read_with(std::hint::black_box(&bytes), &mut spare).unwrap();
                let Message::Input { values, acks, .. } = datagram.message else { panic!() };
                spare = (values, acks);
            }
            kept = kept.min(start.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "NETSCALE {{\"kind\":\"wire\",\"bytes\":{},\"ns_new_memory\":{new:.1},\"ns_kept_memory\":{kept:.1}}}",
            bytes.len()
        );
    }

    /// A program of another version is told so in its own version's bytes.
    #[test]
    fn another_version_s_hello_is_known_and_refused_as_that_version_reads_it() {
        let mut hello = write(0, 255, &Message::Hello { files: 7, engine: "0.5.0".into(), token: 0 });
        assert_eq!(other_version(&hello), None);
        hello[4] = 1;
        assert_eq!(other_version(&hello), Some(1));
        assert!(is_hello(&hello) && read(&hello).is_none());
        let mut refusal = refuse_version(1);
        assert_eq!(refusal[4], 1, "written as version 1");
        // What a program of version 1 reads: these bytes, the version its own.
        refusal[4] = VERSION;
        let Some(Datagram { message: Message::Refuse { code, problem }, .. }) = read(&refusal) else {
            panic!("no refusal")
        };
        assert_eq!(code, "E0570");
        assert!(problem.contains(&format!("{VERSION} here and 1 there")), "{problem}");
    }
}
