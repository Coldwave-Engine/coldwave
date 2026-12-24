//! `frost relay`: a relay a person hosts, "a peer that plays no seat and holds every input"
//! (`docs/design/net-relay.md`, sections 2, 3, 7 and 8).
//!
//! One thread reads one UDP socket (`socket.rs`): every datagram waiting, many a call
//! where the system has it, and a wait of at most 1 ms when none is, for the timers; and,
//! when the settings ask for it, the door for browsers (`web.rs`), whose WebSockets each
//! carry the same datagrams. Clients are a flat array of slots found by where they are
//! ([`At`]) through one map (the standard library's, keyed); rooms a flat array of seats
//! (`rooms.rs`). A datagram is read into one buffer, parsed in place and answered from one
//! buffer: nothing is allocated for it. A client sends one datagram a step (its inputs,
//! `Input` of `net/wire.rs`, with what it holds of every seat) and is answered with one
//! (`RUNS`: every seat's inputs since the last, its own among them as the relay ruled them,
//! `clock.rs`, and how early its own came).
//!
//! Every packet after a client's first is encrypted and authenticated for its connection
//! (`secure.rs`), and a first one is answered only as section 4 says (`handshake.rs`):
//! padded to 1,200 bytes, a cookie before any state, a connect token unless the relay is
//! `open` (`token.rs`). The settings are `settings.rs`, the command `cli.rs`.

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::rooms::Room;
use super::secure::{self, Connection};
use super::settings::{Log, Settings};
use super::web::{Door, Heard};
use super::words::{self, Says};
use super::{socket, wire, SEATS};
use crate::error::RemoteError;
use crate::net::wire::{self as net_wire, Message, Spare, MOST};

/// How many of the newest steps a datagram brings again, over UDP, where one may be lost: a
/// client that lacks an older one says so (`net/wire.rs`, `AGAIN`). None where the new ones
/// leave no room: many seats, or many actions.
const REPEATS: u64 = 3;
/// The most datagrams that answer one, for a client that is behind.
const BURST: usize = 8;
/// How lately the one other player was heard from for new inputs to go on to it: two steps
/// and a little.
const PLAYING: Duration = Duration::from_millis(50);
/// No slot.
pub(super) const NONE: u32 = u32::MAX;

/// Where a datagram came from and its answer goes: an address of the UDP socket, or a
/// browser's line through the door, by its number, with the browser's own address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum At {
    Udp(SocketAddr),
    Web(u64, IpAddr),
}

impl At {
    /// Whose it is, for the limits of one address.
    pub(super) fn ip(self) -> IpAddr {
        match self {
            Self::Udp(address) => address.ip(),
            Self::Web(_, ip) => ip,
        }
    }
}

impl std::fmt::Display for At {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Udp(address) => write!(f, "{address}"),
            Self::Web(_, ip) => write!(f, "{ip} (a browser)"),
        }
    }
}

/// How often the timers run.
const TICK: Duration = Duration::from_millis(100);

/// A client: see the top of this file.
pub(super) struct Client {
    pub(super) address: At,
    pub(super) room: u32,
    pub(super) seat: u8,
    /// When a datagram of its own last came, and when its browser last answered a ping: a
    /// page that is hidden runs nothing, and its browser answers for it.
    pub(super) heard: Instant,
    pub(super) alive: Instant,
    /// The start of its rate's second, and what it sent in it.
    pub(super) second: Instant,
    pub(super) datagrams: u32,
    pub(super) bytes: u32,
    /// For each seat, the newest step it holds every input up to, and the newest sent to it.
    pub(super) acked: [u64; SEATS],
    pub(super) sent: [u64; SEATS],
    /// When it last asked for the game's moment, until it plays; and the bytes of one it
    /// sent in its rate's second (`moment.rs`).
    pub(super) fetches: Option<(u8, Instant)>,
    pub(super) chunks: u32,
    /// Whether it may not be handed a moment of the game (`moment.rs`): a program outside a
    /// browser that asked for any room, so that who else is in it is nobody it chose.
    pub(super) among_strangers: bool,
    /// Its connection's keys and numbers.
    pub(super) connection: Connection,
    /// Its question's public key and tag: the question it may send again.
    pub(super) asked_by: ([u8; 32], [u8; 16]),
    /// What its page said (`words.rs`).
    pub(super) says: Says,
}

/// What one address did lately.
pub(super) struct Rate {
    pub(super) firsts: u32,
    pub(super) firsts_since: Instant,
    pub(super) rooms: u32,
    pub(super) rooms_since: Instant,
    pub(super) clients: u32,
}

/// What a relay counted.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Counts {
    pub(crate) datagrams_in: u64,
    pub(crate) datagrams_out: u64,
    pub(crate) bytes_in: u64,
    pub(crate) bytes_out: u64,
    pub(crate) inputs_in: u64,
    pub(crate) inputs_out: u64,
    pub(crate) dropped_rate: u64,
    pub(crate) dropped_unread: u64,
    /// Datagrams the system would not take to send.
    pub(crate) send_failed: u64,
    /// Browsers' lines opened, and players who came back to their seat on a new one.
    pub(crate) lines: u64,
    pub(crate) came_back: u64,
    /// Questions opened: key exchanges done.
    pub(crate) handshakes: u64,
    pub(crate) refused: u64,
    pub(crate) rooms_made: u64,
    pub(crate) clients_made: u64,
    pub(crate) clients_most: u64,
}

/// A relay: see the top of this file.
pub(crate) struct Relay {
    socket: socket::Socket,
    /// Where browsers come in (`FROST_RELAY_WEB`).
    door: Option<Door>,
    pub(super) settings: Settings,
    pub(super) clients: Vec<Client>,
    pub(super) free_clients: Vec<u32>,
    pub(super) by_address: HashMap<At, u32>,
    pub(super) rooms: Vec<Room>,
    pub(super) free_rooms: Vec<u32>,
    pub(super) by_code: HashMap<wire::Code, u32>,
    pub(super) by_session: HashMap<u32, u32>,
    pub(super) rates: HashMap<IpAddr, Rate>,
    /// Keyed hashes for codes, sessions and games' names.
    pub(super) hasher: std::collections::hash_map::RandomState,
    /// What the challenge cookie and answers' numbers are made with: random at start.
    pub(super) cookie_key: [u8; 32],
    /// The relay's key-exchange secrets and public keys: its key's, and the one before.
    pub(super) exchanges: Vec<(x25519_dalek::StaticSecret, [u8; 32])>,
    pub(super) started: Instant,
    pub(super) made: u64,
    /// A datagram written, before it is sealed; and sealed; and one opened; and one a
    /// browser sent.
    pub(super) out: Vec<u8>,
    pub(super) sealed: Vec<u8>,
    plain: Vec<u8>,
    came: Vec<u8>,
    spare: Spare,
    pub(crate) counts: Counts,
}

/// What `work` gives, or `None` when it panicked, which the program has said by then.
fn caught<T>(work: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok()
}

pub(super) fn hash_game(hasher: &impl BuildHasher, game: &str) -> u64 {
    hasher.hash_one(game)
}

impl Relay {
    /// A relay on its settings' address. `E0548` when the socket cannot be had.
    pub(crate) fn bind(settings: Settings) -> Result<Self, RemoteError> {
        let at = settings.listen;
        let mut cookie_key = [0_u8; 32];
        frost_platform::random_bytes(&mut cookie_key).map_err(|error| {
            crate::net::refused("E0583", format!("this machine gave no random bytes: {error}."))
        })?;
        let exchanges = std::iter::once(&settings.key)
            .chain(settings.key_old.as_ref())
            .map(|key| (key.exchange(), key.public()))
            .collect();
        let socket = socket::Socket::bind(at).map_err(|error| {
            crate::net::refused("E0548", format!("no UDP socket could be had on {at}: {error}."))
        })?;
        let door = settings
            .web
            .map(|at| {
                Door::open(at, settings.web_header.clone(), settings.rate_address.2).map_err(|error| {
                    crate::net::refused("E0548", format!("no TCP port could be had on {at}: {error}."))
                })
            })
            .transpose()?;
        Ok(Self {
            socket,
            door,
            settings,
            clients: Vec::new(),
            free_clients: Vec::new(),
            by_address: HashMap::new(),
            rooms: Vec::new(),
            free_rooms: Vec::new(),
            by_code: HashMap::new(),
            by_session: HashMap::new(),
            rates: HashMap::new(),
            hasher: std::collections::hash_map::RandomState::new(),
            cookie_key,
            exchanges,
            started: Instant::now(),
            made: 0,
            out: Vec::with_capacity(MOST),
            sealed: Vec::with_capacity(MOST + secure::OVERHEAD),
            plain: Vec::with_capacity(MOST),
            came: Vec::with_capacity(MOST + secure::OVERHEAD),
            spare: Spare::default(),
            counts: Counts::default(),
        })
    }

    /// Where it listens.
    pub(crate) fn address(&self) -> Option<SocketAddr> {
        self.socket.local_addr()
    }

    /// Where browsers come in.
    pub(crate) fn web_address(&self) -> Option<SocketAddr> {
        self.door.as_ref()?.address()
    }

    /// How many clients and rooms it has now.
    #[cfg(test)]
    pub(crate) fn sizes(&self) -> (usize, usize) {
        (self.by_address.len(), self.by_code.len())
    }

    /// Reads and answers until `stop` is set.
    pub(crate) fn run(&mut self, stop: &AtomicBool) {
        let mut reads = self.socket.reads(MOST);
        let mut ticked = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            let n = self.socket.receive(&mut reads);
            let now = Instant::now();
            for k in 0..n {
                let from = reads.meta[k].addr;
                for datagram in reads.datagrams(k) {
                    self.handle(datagram, At::Udp(from), now);
                }
            }
            self.read_door(now);
            if ticked.elapsed() >= TICK {
                ticked = Instant::now();
                self.timers(ticked);
            }
        }
    }

    /// What browsers sent, when it is time to look again.
    pub(super) fn read_door(&mut self, now: Instant) {
        if !self.door.as_mut().is_some_and(|door| door.look(now)) {
            return;
        }
        let mut came = std::mem::take(&mut self.came);
        loop {
            let next = caught(|| self.door.as_mut().and_then(|door| door.next(&mut came, now)));
            let Some(next) = next else {
                // What the line brought cannot be read: that line ends, and no other.
                self.door.as_mut().expect("read just now").end_line();
                continue;
            };
            let Some((from, heard)) = next else { break };
            let slot = self.by_address.get(&from).copied();
            match (heard, slot) {
                (Heard::Opened, _) => self.counts.lines += 1,
                (Heard::Datagram, _) => self.handle(&came, from, now),
                (Heard::Alive, Some(slot)) => self.clients[slot as usize].alive = now,
                // The page was closed, or went elsewhere: its player left.
                (Heard::Left, Some(slot)) => self.remove_client(slot, now),
                (Heard::Alive | Heard::Left, None) => {}
            }
        }
        self.came = came;
    }

    pub(super) fn log(&self, level: Log, line: impl FnOnce() -> String) {
        if level <= self.settings.log {
            let level = format!("{level:?}").to_lowercase();
            println!(
                "{{\"level\":\"{level}\",\"s\":{:.3},{}}}",
                self.started.elapsed().as_secs_f64(),
                line()
            );
        }
    }

    /// Sends `self.sealed` (or, for an answer to a stranger that holds no secret,
    /// `self.out`).
    pub(super) fn transmit(&mut self, to: At, sealed: bool) -> bool {
        let bytes = if sealed { &self.sealed } else { &self.out };
        self.counts.datagrams_out += 1;
        self.counts.bytes_out += bytes.len() as u64;
        // A datagram the system will not take now is as good as lost: the next carries
        // the same inputs.
        let sent = match to {
            At::Udp(address) => self.socket.send(address, bytes),
            At::Web(line, _) => self.door.as_mut().is_some_and(|door| door.send(line, bytes)),
        };
        self.counts.send_failed += u64::from(!sent);
        sent
    }

    /// Sends `self.out` to a client, sealed for its connection: whether the system took it.
    pub(super) fn send_to_client(&mut self, slot: u32) -> bool {
        let client = &mut self.clients[slot as usize];
        client.connection.sending.seal(&self.out, &mut self.sealed);
        let to = client.address;
        self.transmit(to, true)
    }

    /// One datagram that came. Should reading it panic, that player's room ends and the relay
    /// goes on: nothing one player sends reaches into another room.
    pub(crate) fn handle(&mut self, bytes: &[u8], from: At, now: Instant) {
        if caught(|| self.read(bytes, from, now)).is_none() {
            caught(|| self.end_room_of(from, now));
        }
    }

    /// Ends the room of a player whose datagram the relay failed on, and tells everyone in it.
    fn end_room_of(&mut self, from: At, now: Instant) {
        let room = self.by_address.get(&from).map(|slot| self.clients[*slot as usize].room);
        let Some(room) = room.map(|room| &self.rooms[room as usize]) else {
            return self.log(Log::Error, || "\"event\":\"failed\"".to_owned());
        };
        let (code, session, seats) = (room.code, room.session, room.seats);
        self.log(Log::Error, || {
            format!("\"event\":\"failed\",\"room\":\"{}\"", String::from_utf8_lossy(&code))
        });
        let problem = "the relay made a mistake in this room and closed it: ask for a room again.".to_owned();
        let message = Message::Refuse { code: "E0549".to_owned(), problem };
        for slot in seats.into_iter().filter(|slot| *slot != NONE) {
            self.out = net_wire::write(session, wire::RELAY, &message);
            self.send_to_client(slot);
            self.remove_client(slot, now);
        }
    }

    fn read(&mut self, bytes: &[u8], from: At, now: Instant) {
        self.counts.datagrams_in += 1;
        self.counts.bytes_in += bytes.len() as u64;
        match self.by_address.get(&from).copied().or_else(|| self.comes_back(bytes, from)) {
            Some(slot) => self.heard_from_client(slot, bytes, now),
            None => self.heard_from_stranger(bytes, from, now),
        }
    }

    /// The player a datagram on a new line of a browser's is from, when it opens with that
    /// player's keys and its number is new: its old line was cut, and it goes on here. Only
    /// a browser's: that a TCP connection stands proves its address, where a datagram's may
    /// be forged and would have its player's datagrams sent to a stranger.
    fn comes_back(&mut self, bytes: &[u8], from: At) -> Option<u32> {
        let At::Web(..) = from else { return None };
        let (session, seat) = net_wire::sender(bytes)?;
        let room = *self.by_session.get(&session)?;
        let slot = *self.rooms[room as usize].seats.get(usize::from(seat)).filter(|slot| **slot != NONE)?;
        let client = &mut self.clients[slot as usize];
        client.connection.receiving.opens(bytes, &mut self.plain)?;
        let before = std::mem::replace(&mut client.address, from);
        // What went down the old line may not have come.
        client.sent = [0; SEATS];
        self.by_address.remove(&before);
        self.by_address.insert(from, slot);
        self.count_client(before, -1);
        self.count_client(from, 1);
        self.counts.came_back += 1;
        Some(slot)
    }

    /// Counts a client more or fewer of an address.
    pub(super) fn count_client(&mut self, at: At, by: i32) {
        if let Some(rate) = self.rates.get_mut(&super::handshake::rate_key(at.ip())) {
            rate.clients = rate.clients.saturating_add_signed(by);
        }
    }

    fn heard_from_client(&mut self, slot: u32, bytes: &[u8], now: Instant) {
        // Its question again (our answer was lost): answered again, if it is the same
        // question (its key and its tag), and with no more bytes than it sent.
        if bytes.len() == MOST && net_wire::kind(bytes) == Some(wire::ASK) {
            let same = wire::read_ask(bytes).is_some_and(|first| {
                (first.public, wire::tag_of(first.sealed)) == self.clients[slot as usize].asked_by
            });
            if same && self.within_rate(slot, bytes.len(), now) {
                self.answer_room(slot, now);
            } else {
                self.counts.dropped_unread += u64::from(!same);
            }
            return;
        }
        // Opened before it is counted: a datagram forged from a client's address neither
        // spends that client's rate nor keeps it.
        let client = &mut self.clients[slot as usize];
        let mut plain = std::mem::take(&mut self.plain);
        if client.connection.receiving.open(bytes, &mut plain).is_none() {
            self.counts.dropped_unread += 1;
            self.plain = plain;
            return;
        }
        let (room, seat) = (client.room, usize::from(client.seat));
        let within = match net_wire::kind(&plain) == Some(net_wire::CHUNKS) {
            true => self.may_supply(slot, bytes.len()),
            false => self.within_rate(slot, bytes.len(), now),
        };
        if within {
            self.clients[slot as usize].heard = now;
            self.opened(slot, room, seat, &plain, now);
        }
        self.plain = plain;
    }

    /// Counts a client's datagram of `bytes` against its rate: whether it is within.
    fn within_rate(&mut self, slot: u32, bytes: usize, now: Instant) -> bool {
        let (most_datagrams, most_bytes) = self.settings.rate_client;
        let client = &mut self.clients[slot as usize];
        if now - client.second >= Duration::from_secs(1) {
            (client.second, client.datagrams, client.bytes, client.chunks) = (now, 0, 0, 0);
        }
        client.datagrams += 1;
        client.bytes = client.bytes.saturating_add(bytes as u32);
        let within = client.datagrams <= most_datagrams && client.bytes <= most_bytes;
        self.counts.dropped_rate += u64::from(!within);
        within
    }

    /// A client's datagram, opened.
    fn opened(&mut self, slot: u32, room: u32, seat: usize, bytes: &[u8], now: Instant) {
        match net_wire::kind(bytes) {
            Some(net_wire::INPUT) => self.inputs(slot, bytes, now),
            // It asks who is in, twice a second until its game begins.
            Some(wire::ROOM) => {
                self.begin_when_full(room, now);
                self.tell_room(slot, now);
            }
            Some(5) => match net_wire::read(bytes) {
                Some(datagram) if datagram.session == self.rooms[room as usize].session => {
                    if let Message::Sum { step, sum } = datagram.message {
                        self.sum(room, seat, step, sum);
                    }
                }
                _ => self.counts.dropped_unread += 1,
            },
            // Goodbye: its seat is away from the next step on.
            Some(8) => self.remove_client(slot, now),
            Some(net_wire::HELLO | net_wire::MISSING) => self.asks_moment(slot, bytes, now),
            Some(net_wire::REFUSE | net_wire::SEAT | net_wire::CHUNKS) => self.gives_moment(slot, bytes, now),
            Some(wire::WORD) => self.says(slot, bytes, now),
            _ => self.counts.dropped_unread += 1,
        }
    }

    /// A client's inputs: its acknowledgements taken, its steps ruled on (`clock.rs`), and
    /// answered with `RUNS`.
    fn inputs(&mut self, slot: u32, bytes: &[u8], now: Instant) {
        let Some(datagram) = net_wire::read_with(bytes, &mut self.spare) else {
            self.counts.dropped_unread += 1;
            return;
        };
        let Message::Input { player, first, actions, values, acks, .. } = datagram.message else { return };
        let client = &mut self.clients[slot as usize];
        let (room, seat) = (&mut self.rooms[client.room as usize], client.seat);
        // A seat's width is the room's, said when it was made (at most `MOST_ACTIONS`), and
        // its memory was had when its game began: never on the way of a datagram.
        if !room.began || (datagram.session, player, actions) != (room.session, seat, room.actions) {
            self.counts.dropped_unread += 1;
            self.spare = (values, acks);
            return;
        }
        client.fetches = None;
        for (player, step) in &acks {
            match client.acked.get_mut(usize::from(*player)) {
                Some(acked) => *acked = (*acked).max(*step),
                None if *player == net_wire::AGAIN => client.sent = [0; SEATS],
                None => {}
            }
        }
        self.counts.inputs_in += room.give(usize::from(seat), first, &values, &self.clients, now);
        self.spare = (values, acks);
        // With one other player there, new inputs go to it now and nothing back to the sender,
        // whose own come with the other's: one datagram out for each in, as answering the
        // sender is, and half the wait (`docs/multiplayer.md`, "Through one relay"). With
        // more, each new input would be n - 1 datagrams out for one in, which fills the
        // relay's thread first: the sender is answered, as it is while the other is quiet.
        let room = &self.rooms[self.clients[slot as usize].room as usize];
        let mut others = room.seats.iter().filter(|other| **other != NONE && **other != slot);
        let to = match (others.next(), others.next()) {
            (Some(&other), None) => {
                let there = &self.clients[other as usize];
                let away = [there.seat, seat].iter().any(|seat| room.held[usize::from(*seat)].away);
                let plays = now - there.heard < PLAYING && there.fetches.is_none() && !away;
                if plays {
                    other
                } else {
                    slot
                }
            }
            _ => slot,
        };
        self.runs(to, now);
    }

    /// Writes and sends `RUNS` to a client: every seat's inputs it lacks and was not sent, one
    /// datagram, or a few while it is behind. One that lacks what the room no longer holds
    /// is told so (`ROOM`).
    fn runs(&mut self, slot: u32, now: Instant) {
        // The seat a datagram begins with: one whose page's word found no room in the last.
        let mut from = 0;
        let udp = matches!(self.clients[slot as usize].address, At::Udp(_));
        let mut again = if udp { REPEATS } else { 0 };
        for _ in 0..BURST {
            let client = &self.clients[slot as usize];
            let room = &self.rooms[client.room as usize];
            if room.late(&client.acked) {
                return self.tell_room(slot, now);
            }
            let (width, base) = (usize::from(room.actions), room.clock.passed);
            let (mut sent, mut more, mut inputs) = (client.sent, false, 0);
            wire::begin_runs(&mut self.out, room.session, base);
            let seats = usize::from(room.players);
            let first = from;
            for (k, seat) in (0..seats).map(|k| (k, (first + k) % seats)) {
                let held = &room.held[seat];
                let known = client.acked[seat].max(sent[seat].min(held.to).saturating_sub(again));
                if known >= held.to {
                    continue;
                }
                // Each seat has its share of the datagram and of what those before it left,
                // one whole step at least.
                let left = words::left(&self.out);
                let share = (left / (seats - k)).max(6 * width + 16).min(left);
                let (wrote, cut) =
                    words::runs(&mut self.out, (seat as u8, held), (base, known), width, share);
                inputs += wrote;
                sent[seat] = known + wrote;
                if cut {
                    from = seat;
                }
                more |= sent[seat] < held.to;
            }
            if more && again > 0 {
                (again, from) = (0, first);
                continue;
            }
            self.counts.inputs_out += inputs;
            let own = &room.held[usize::from(client.seat)];
            wire::end_runs(&mut self.out, base, own.newest, own.early, client.says.taken as u8);
            if !self.send_to_client(slot) {
                return;
            }
            self.clients[slot as usize].sent = sent;
            if !more {
                return;
            }
        }
    }

    /// A seat's checksum of a step: once every seated player's is in, compared.
    fn sum(&mut self, room_at: u32, seat: usize, step: u64, sum: u64) {
        let room = &mut self.rooms[room_at as usize];
        // A person's worlds are compared from the step their input first counted from.
        let compared =
            |s: &usize| room.seats[*s] != NONE && !room.held[*s].away && room.held[*s].from <= step;
        // One that has not come in yet, or was away then, says nothing to compare.
        if !compared(&seat) {
            return;
        }
        let seated = (0..SEATS).filter(compared).fold(0_u32, |mask, s| mask | 1 << s);
        let at = room.sums.iter().position(|(s, _, mask)| *s == step && *mask != 0).unwrap_or_else(|| {
            let oldest =
                (0..room.sums.len()).min_by_key(|k| (room.sums[*k].2 != 0, room.sums[*k].0)).expect("16");
            room.sums[oldest] = (step, [0; SEATS], 0);
            oldest
        });
        let entry = &mut room.sums[at];
        entry.1[seat] = sum;
        entry.2 |= 1 << seat;
        if entry.2 & seated != seated {
            return;
        }
        let (sums, mask) = (entry.1, entry.2 & seated);
        *entry = (0, [0; SEATS], 0);
        let present: Vec<usize> = (0..SEATS).filter(|s| mask & 1 << s != 0).collect();
        // The value most seats have (the lowest seat's on a tie); the first seat without it.
        let most = present
            .iter()
            .map(|s| sums[*s])
            .max_by_key(|value| {
                (
                    present.iter().filter(|s| sums[**s] == *value).count(),
                    std::cmp::Reverse(present.iter().position(|s| sums[*s] == *value)),
                )
            })
            .expect("seated");
        let Some(&differs) = present.iter().find(|s| sums[**s] != most) else { return };
        if room.differs.is_some_and(|(first, _)| first <= step) {
            return;
        }
        room.differs = Some((step, differs as u8));
        let (session, code, seats) = (room.session, room.code, room.seats);
        self.log(Log::Warn, || {
            format!(
                "\"event\":\"differs\",\"room\":\"{}\",\"step\":{step},\"player\":{differs}",
                String::from_utf8_lossy(&code)
            )
        });
        for slot in seats.into_iter().filter(|slot| *slot != NONE) {
            self.out.clear();
            wire::write_differs(&mut self.out, session, step, differs as u8);
            self.send_to_client(slot);
        }
    }

    /// The first step at which a room's worlds differ, and whose, by its code.
    #[cfg(test)]
    pub(crate) fn differs(&self, code: &wire::Code) -> Option<(u64, u8)> {
        self.by_code.get(code).and_then(|room| self.rooms[*room as usize].differs)
    }

    fn timers(&mut self, now: Instant) {
        self.drop_the_silent(now);
        if let Some(door) = &mut self.door {
            door.timers(now, &|at| self.by_address.contains_key(&at));
        }
        self.rates.retain(|_, rate| {
            rate.clients > 0
                || now - rate.firsts_since < Duration::from_secs(10)
                || now - rate.rooms_since < Duration::from_secs(60)
        });
    }
}
