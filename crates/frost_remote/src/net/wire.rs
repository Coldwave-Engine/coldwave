//! What goes between peers: one datagram a message, little-endian, each beginning with
//! `VNET`, the version, the kind, the session's number and the sending peer.
//!
//! Inputs travel as the recording holds them: a player, the first step, and each step's
//! value of every action as the f32's own bits, so a recording made from the wire
//! replays bit for bit.

/// The four bytes every datagram begins with.
const MAGIC: &[u8; 4] = b"VNET";
/// The version of this format.
const VERSION: u8 = 1;
/// The most bytes a datagram may have: what loopback and most networks carry whole.
pub(crate) const MOST: usize = 1200;
/// The most bytes of a moment one `Chunk` carries: a datagram less its header (11
/// bytes), the chunk's number (4) and its length (2).
pub(crate) const CHUNK: usize = MOST - 17;
/// The most chunk numbers one `Missing` names.
pub(crate) const MOST_MISSING: usize = 256;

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

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn text(&mut self, v: &str) {
        let bytes = &v.as_bytes()[..v.len().min(u16::MAX as usize)];
        self.u16(bytes.len() as u16);
        self.0.extend_from_slice(bytes);
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes(b.try_into().expect("four")))
    }
    fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|b| u64::from_le_bytes(b.try_into().expect("eight")))
    }
    fn text(&mut self) -> Option<String> {
        let n = usize::from(self.u16()?);
        self.take(n).map(|b| String::from_utf8_lossy(b).into_owned())
    }
}

/// The datagram's bytes.
pub(crate) fn write(session: u32, from: u8, message: &Message) -> Vec<u8> {
    let mut w = Writer(Vec::with_capacity(64));
    w.0.extend_from_slice(MAGIC);
    w.u8(VERSION);
    let kind = match message {
        Message::Hello { .. } => 1,
        Message::Welcome { .. } => 2,
        Message::Refuse { .. } => 3,
        Message::Input { .. } => 4,
        Message::Sum { .. } => 5,
        Message::Parts { .. } => 6,
        Message::Values { .. } => 7,
        Message::Bye { .. } => 8,
        Message::Written { .. } => 9,
        Message::Gone { .. } => 10,
        Message::Seat { .. } => 11,
        Message::Chunk { .. } => 12,
        Message::Missing { .. } => 13,
        Message::Ready => 14,
        Message::Joined { .. } => 15,
    };
    w.u8(kind);
    w.u32(session);
    w.u8(from);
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
            w.u64(*played);
            w.u8(*player);
            w.u64(*first);
            w.u16(*actions);
            w.u16(values.len() as u16);
            for value in values {
                w.u32(value.to_bits());
            }
            w.u8(acks.len() as u8);
            for (player, step) in acks {
                w.u8(*player);
                w.u64(*step);
            }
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
    w.0
}

/// The datagram in `bytes`, or `None` for one that is not ours or not whole.
pub(crate) fn read(bytes: &[u8]) -> Option<Datagram> {
    let mut r = Reader(bytes);
    if r.take(4)? != MAGIC || r.u8()? != VERSION {
        return None;
    }
    let kind = r.u8()?;
    let session = r.u32()?;
    let from = r.u8()?;
    let message = match kind {
        1 => Message::Hello { files: r.u64()?, engine: r.text()?, token: r.u64()? },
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
        3 => Message::Refuse { code: r.text()?, problem: r.text()? },
        4 => {
            let played = r.u64()?;
            let (player, first, actions) = (r.u8()?, r.u64()?, r.u16()?);
            let n = usize::from(r.u16()?);
            let values = (0..n).map(|_| r.u32().map(f32::from_bits)).collect::<Option<Vec<_>>>()?;
            let k = r.u8()?;
            let acks = (0..k).map(|_| Some((r.u8()?, r.u64()?))).collect::<Option<Vec<_>>>()?;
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
        11 => {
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
        12 => {
            let number = r.u32()?;
            let n = usize::from(r.u16()?);
            Message::Chunk { number, bytes: r.take(n)?.to_vec() }
        }
        13 => {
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
                values: vec![-1.0, f32::from_bits(1), 0.5, 0.0],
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
}
