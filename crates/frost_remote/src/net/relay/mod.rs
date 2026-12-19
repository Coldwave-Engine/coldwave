//! `frost relay`: a relay a person hosts, "a peer that plays no seat and holds every input"
//! (`docs/design/net-relay.md`, sections 2, 3, 7 and 8). Built only with the `relay`
//! feature, which no player has.
//!
//! One UDP socket read by one thread (`socket.rs`): every datagram waiting, many a call
//! where the system has it, and a wait of at most 1 ms when none is, for the timers. Clients are a flat array of slots found by address through
//! one map (the standard library's, keyed); rooms a flat array of seats. A datagram is
//! read into one buffer, parsed in place and answered from one buffer: nothing is
//! allocated for it. A client sends one datagram a step (its inputs, `Input` of
//! `net/wire.rs`, with what it holds of every other player) and is answered with one
//! (`RUNS`: every other player's inputs it has not acknowledged, and the relay's
//! acknowledgement of its own).
//!
//! Every packet after a client's first is encrypted and authenticated for its connection
//! (`secure.rs`), and a first one is answered only as section 4 says (`handshake.rs`):
//! padded to 1,200 bytes, a cookie before any state, a connect token unless the relay is
//! `open` (`token.rs`). The settings are `settings.rs`, the command `cli.rs`.

// The client's side. A game's session does not play through it yet (`Net` holds a
// `Link`): `frost relay --check`, the tests and the measurement drive it.
#[cfg(test)]
mod attacks;
mod cli;
mod client;
mod handshake;
#[cfg(test)]
mod played;
mod seated;
mod secure;
mod settings;
mod socket;
#[cfg(test)]
mod tests;
mod token;
pub(crate) mod wire;

use std::collections::HashMap;
use std::hash::BuildHasher;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub use cli::relay;
use secure::Connection;
use settings::Log;
pub(crate) use settings::Settings;

use self::wire::Code;
use super::wire::{self as net_wire, Message, Spare, MOST};
use crate::error::RemoteError;

/// The steps of each player's inputs a room holds: what a client may be behind.
pub(crate) const CAP: u64 = 128;
/// No slot.
const NONE: u32 = u32::MAX;
/// The most players.
const SEATS: usize = 8;
/// The most actions a player's step has through a relay: what one step of eight players'
/// inputs fits in one datagram with, and twice what any game here has (`E0588` past it).
pub(crate) const MOST_ACTIONS: usize = 32;
/// Why a game of `actions` actions a step cannot be played through a relay, if it cannot:
/// what the relay answers and what its client says before it asks (`E0588`).
pub(crate) fn too_many_actions(actions: u16) -> Option<String> {
    (actions == 0 || usize::from(actions) > MOST_ACTIONS).then(|| {
        format!(
            "the game has {actions} input actions, and a relay carries 1 to {MOST_ACTIONS} a step: give the game {MOST_ACTIONS} actions or fewer under `[input] actions`, or play it without a relay (`net.host()` and `net.join()`)."
        )
    })
}

/// How often the timers run.
const TICK: Duration = Duration::from_millis(100);

/// A client: see the top of this file.
struct Client {
    address: SocketAddr,
    room: u32,
    seat: u8,
    heard: Instant,
    /// The start of its rate's second, and what it sent in it.
    second: Instant,
    datagrams: u32,
    bytes: u32,
    /// For each player, the newest step it holds every input up to.
    acked: [u64; SEATS],
    /// The seats heard from since its last `RUNS`, a bit each: what it reads as who is
    /// still there.
    news: u8,
    /// Its connection's keys and numbers.
    connection: Connection,
    /// Its question's public key and tag: the question it may send again.
    asked_by: ([u8; 32], [u8; 16]),
}

/// One player's inputs the room holds: the last `CAP` steps, up to `to`.
#[derive(Default)]
struct Held {
    actions: u16,
    to: u64,
    values: Vec<f32>,
}

struct Room {
    code: Code,
    session: u32,
    game: u64,
    files: u64,
    /// The width of every player's step, said when the room was made.
    actions: u16,
    players: u8,
    listed: bool,
    seats: [u32; SEATS],
    held: [Held; SEATS],
    /// Checksums not yet compared: a step, each seat's, which seats sent.
    sums: [(u64, [u64; SEATS], u8); 16],
    /// The first step at which one player's world differs, and whose.
    differs: Option<(u64, u8)>,
    /// The seats a player dropped for silence (its `Gone`, passed on), a bit each: no
    /// longer waited for.
    gone: u8,
    heard: Instant,
}

/// What one address did lately.
struct Rate {
    firsts: u32,
    firsts_since: Instant,
    rooms: u32,
    rooms_since: Instant,
    clients: u32,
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
    settings: Settings,
    clients: Vec<Client>,
    free_clients: Vec<u32>,
    by_address: HashMap<SocketAddr, u32>,
    rooms: Vec<Room>,
    free_rooms: Vec<u32>,
    by_code: HashMap<Code, u32>,
    rates: HashMap<IpAddr, Rate>,
    /// Keyed hashes for codes, sessions and games' names.
    hasher: std::collections::hash_map::RandomState,
    /// What the challenge cookie and answers' numbers are made with: random at start.
    cookie_key: [u8; 32],
    /// The relay's key-exchange secrets and public keys: its key's, and the one before.
    exchanges: Vec<(x25519_dalek::StaticSecret, [u8; 32])>,
    started: Instant,
    made: u64,
    /// A datagram written, before it is sealed; and sealed; and one opened.
    out: Vec<u8>,
    sealed: Vec<u8>,
    plain: Vec<u8>,
    spare: Spare,
    pub(crate) counts: Counts,
}

fn hash_game(hasher: &impl BuildHasher, game: &str) -> u64 {
    hasher.hash_one(game)
}

impl Relay {
    /// A relay on its settings' address. `E0548` when the socket cannot be had.
    pub(crate) fn bind(settings: Settings) -> Result<Self, RemoteError> {
        let at = settings.listen;
        let mut cookie_key = [0_u8; 32];
        frost_platform::random_bytes(&mut cookie_key).map_err(|error| {
            super::refused("E0583", format!("this machine gave no random bytes: {error}."))
        })?;
        let exchanges = std::iter::once(&settings.key)
            .chain(settings.key_old.as_ref())
            .map(|key| (key.exchange(), key.public()))
            .collect();
        let socket = socket::Socket::bind(at).map_err(|error| {
            super::refused("E0548", format!("no UDP socket could be had on {at}: {error}."))
        })?;
        Ok(Self {
            socket,
            settings,
            clients: Vec::new(),
            free_clients: Vec::new(),
            by_address: HashMap::new(),
            rooms: Vec::new(),
            free_rooms: Vec::new(),
            by_code: HashMap::new(),
            rates: HashMap::new(),
            hasher: std::collections::hash_map::RandomState::new(),
            cookie_key,
            exchanges,
            started: Instant::now(),
            made: 0,
            out: Vec::with_capacity(MOST),
            sealed: Vec::with_capacity(MOST + secure::OVERHEAD),
            plain: Vec::with_capacity(MOST),
            spare: Spare::default(),
            counts: Counts::default(),
        })
    }

    /// Where it listens.
    pub(crate) fn address(&self) -> Option<SocketAddr> {
        self.socket.local_addr()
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
                    self.handle(datagram, from, now);
                }
            }
            if ticked.elapsed() >= TICK {
                ticked = Instant::now();
                self.timers(ticked);
            }
        }
    }

    fn log(&self, level: Log, line: impl FnOnce() -> String) {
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
    fn transmit(&mut self, to: SocketAddr, sealed: bool) {
        let bytes = if sealed { &self.sealed } else { &self.out };
        self.counts.datagrams_out += 1;
        self.counts.bytes_out += bytes.len() as u64;
        // A datagram the system will not take now is as good as lost: the next carries
        // the same inputs.
        if !self.socket.send(to, bytes) {
            self.counts.send_failed += 1;
        }
    }

    /// Sends `self.out` to a client, sealed for its connection.
    fn send_to_client(&mut self, slot: u32) {
        let client = &mut self.clients[slot as usize];
        client.connection.sending.seal(&self.out, &mut self.sealed);
        let to = client.address;
        self.transmit(to, true);
    }

    /// One datagram that came.
    pub(crate) fn handle(&mut self, bytes: &[u8], from: SocketAddr, now: Instant) {
        self.counts.datagrams_in += 1;
        self.counts.bytes_in += bytes.len() as u64;
        match self.by_address.get(&from) {
            Some(&slot) => self.heard_from_client(slot, bytes, now),
            None => self.heard_from_stranger(bytes, from, now),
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
                self.answer_room(slot);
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
        if self.within_rate(slot, bytes.len(), now) {
            self.clients[slot as usize].heard = now;
            self.rooms[room as usize].heard = now;
            for other in self.rooms[room as usize].seats {
                if other != NONE && other != slot {
                    self.clients[other as usize].news |= 1 << seat;
                }
            }
            self.opened(slot, room, seat, &plain);
        }
        self.plain = plain;
    }

    /// Counts a client's datagram of `bytes` against its rate: whether it is within.
    fn within_rate(&mut self, slot: u32, bytes: usize, now: Instant) -> bool {
        let (most_datagrams, most_bytes) = self.settings.rate_client;
        let client = &mut self.clients[slot as usize];
        if now - client.second >= Duration::from_secs(1) {
            (client.second, client.datagrams, client.bytes) = (now, 0, 0);
        }
        client.datagrams += 1;
        client.bytes = client.bytes.saturating_add(bytes as u32);
        let within = client.datagrams <= most_datagrams && client.bytes <= most_bytes;
        self.counts.dropped_rate += u64::from(!within);
        within
    }

    /// A client's datagram, opened.
    fn opened(&mut self, slot: u32, room: u32, seat: usize, bytes: &[u8]) {
        match net_wire::kind(bytes) {
            Some(net_wire::INPUT) => self.inputs(slot, bytes),
            Some(5) => match net_wire::read(bytes) {
                Some(datagram) if datagram.session == self.rooms[room as usize].session => {
                    if let Message::Sum { step, sum } = datagram.message {
                        self.sum(room, seat, step, sum);
                    }
                }
                _ => self.counts.dropped_unread += 1,
            },
            Some(8) => self.remove_client(slot),
            // A player dropped for silence, said by the seat that decides: passed on to
            // every other seat, the dropped one too, and no longer waited for here.
            Some(10) => match net_wire::read(bytes) {
                Some(net_wire::Datagram { session, message: Message::Gone { player, .. }, .. })
                    if session == self.rooms[room as usize].session && usize::from(player) < SEATS =>
                {
                    let at = &mut self.rooms[room as usize];
                    at.gone |= 1 << player;
                    self.out.clear();
                    self.out.extend_from_slice(bytes);
                    for other in at.seats {
                        if other != NONE && other != slot {
                            self.send_to_client(other);
                        }
                    }
                }
                _ => self.counts.dropped_unread += 1,
            },
            _ => self.counts.dropped_unread += 1,
        }
    }

    /// A client's inputs: held, its acknowledgements taken, and answered with one `RUNS`.
    fn inputs(&mut self, slot: u32, bytes: &[u8]) {
        let (room_at, seat) = {
            let client = &self.clients[slot as usize];
            (client.room as usize, usize::from(client.seat))
        };
        let Some(datagram) = net_wire::read_with(bytes, &mut self.spare) else {
            self.counts.dropped_unread += 1;
            return;
        };
        let Message::Input { player, first, actions, values, acks, .. } = datagram.message else { return };
        let room = &mut self.rooms[room_at];
        if datagram.session != room.session || usize::from(player) != seat || actions == 0 {
            self.counts.dropped_unread += 1;
            self.spare = (values, acks);
            return;
        }
        let client = &mut self.clients[slot as usize];
        for (player, step) in &acks {
            if usize::from(*player) < SEATS && *player as usize != seat {
                let acked = &mut client.acked[usize::from(*player)];
                *acked = (*acked).max(*step);
            }
        }
        // The oldest step another seat still lacks: no step more than `CAP` past it is
        // taken, so none it lacks is written over.
        let behind = (0..usize::from(room.players))
            .filter(|other| *other != seat && room.seats[*other] != NONE && room.gone & 1 << other == 0)
            .map(|other| self.clients[room.seats[other] as usize].acked[seat])
            .min()
            .unwrap_or(u64::MAX);
        // A seat's width is the room's, said when it was made (at most `MOST_ACTIONS`),
        // and its memory was had when it was seated: never on the way of a datagram.
        let held = &mut room.held[seat];
        if held.actions != actions {
            self.counts.dropped_unread += 1;
            self.spare = (values, acks);
            return;
        }
        let width = usize::from(actions);
        let before = held.to;
        for (k, step_values) in values.chunks_exact(width).enumerate() {
            // Numbers from the wire are added without overflow: past the end, dropped.
            let Some(step) = first.checked_add(k as u64) else { break };
            if Some(step) != held.to.checked_add(1) || step > behind.saturating_add(CAP) {
                continue;
            }
            let at = (step % CAP) as usize * width;
            held.values[at..at + width].copy_from_slice(step_values);
            held.to = step;
            self.counts.inputs_in += 1;
        }
        let fresh = held.to > before;
        self.spare = (values, acks);
        // With one other player seated, new inputs go to it now, with every input it lacks
        // and the relay's acknowledgement of its own, and nothing back to the sender, whose
        // acknowledgement comes with the other's inputs: one datagram out for each in, as
        // answering the sender is, and half the wait (`docs/multiplayer.md`, "Through one
        // relay"). With more, each new input would be n - 1 datagrams out for one in, which
        // fills the relay's thread first: the sender is answered, as is a repeat.
        let room = &self.rooms[room_at];
        let mut others =
            (0..usize::from(room.players)).filter(|other| *other != seat && room.seats[*other] != NONE);
        match (fresh, others.next(), others.next()) {
            (true, Some(other), None) => {
                let other = room.seats[other];
                self.runs(other);
            }
            _ => self.runs(slot),
        }
    }

    /// Writes and sends one `RUNS` to a client: every other seat's inputs it lacks.
    fn runs(&mut self, slot: u32) {
        let client = &self.clients[slot as usize];
        let room = &self.rooms[client.room as usize];
        let seat = usize::from(client.seat);
        let others =
            (0..usize::from(room.players)).filter(|other| *other != seat && room.held[*other].to > 0).count();
        self.out.clear();
        wire::begin_runs(&mut self.out, room.session, 0);
        let mut runs = 0_u8;
        // Each run's share of the datagram, in steps of its player.
        let room_left = (MOST - 32) / others.max(1);
        for other in (0..usize::from(room.players)).filter(|other| *other != seat) {
            let held = &room.held[other];
            if held.to == 0 {
                continue;
            }
            let width = usize::from(held.actions);
            let oldest = held.to.saturating_sub(CAP - 1).max(1);
            let from = client.acked[other].saturating_add(1).max(oldest);
            let most =
                (room_left.saturating_sub(10) / (4 * width)).min(super::peer::MOST_STEPS as usize) as u64;
            let to = held.to.min(from.saturating_add(most.max(1) - 1));
            let mut step = from;
            while step <= to {
                // A run ends where the ring goes round.
                let start = (step % CAP) as usize;
                let n = ((to - step + 1) as usize).min(CAP as usize - start);
                wire::run(
                    &mut self.out,
                    other as u8,
                    step,
                    held.actions,
                    &held.values[start * width..(start + n) * width],
                );
                self.counts.inputs_out += n as u64;
                runs += 1;
                step += n as u64;
            }
        }
        let (newest, seen) = client.connection.receiving.window();
        wire::end_runs(&mut self.out, room.held[seat].to, client.news, newest, seen);
        self.out[11] = runs;
        self.clients[slot as usize].news = 0;
        self.send_to_client(slot);
    }

    /// A seat's checksum of a step: once every seated player's is in, compared.
    fn sum(&mut self, room_at: u32, seat: usize, step: u64, sum: u64) {
        let room = &mut self.rooms[room_at as usize];
        let seated = (0..SEATS)
            .filter(|s| room.seats[*s] != NONE && room.gone & 1 << s == 0)
            .fold(0_u8, |mask, s| mask | 1 << s);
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
    pub(crate) fn differs(&self, code: &Code) -> Option<(u64, u8)> {
        self.by_code.get(code).and_then(|room| self.rooms[*room as usize].differs)
    }

    fn remove_client(&mut self, slot: u32) {
        let client = &self.clients[slot as usize];
        let (address, room_at, seat) = (client.address, client.room, usize::from(client.seat));
        self.by_address.remove(&address);
        self.free_clients.push(slot);
        if let Some(rate) = self.rates.get_mut(&handshake::rate_key(address.ip())) {
            rate.clients = rate.clients.saturating_sub(1);
        }
        let room = &mut self.rooms[room_at as usize];
        room.seats[seat] = NONE;
        if room.seats.iter().all(|slot| *slot == NONE) {
            let code = room.code;
            self.by_code.remove(&code);
            self.free_rooms.push(room_at);
            self.log(Log::Info, || {
                format!("\"event\":\"closed\",\"room\":\"{}\"", String::from_utf8_lossy(&code))
            });
        }
    }

    fn timers(&mut self, now: Instant) {
        let idle = Duration::from_secs(self.settings.idle_s);
        let gone: Vec<u32> = self
            .by_address
            .values()
            .copied()
            .filter(|slot| now - self.clients[*slot as usize].heard >= idle)
            .collect();
        for slot in gone {
            self.remove_client(slot);
        }
        self.rates.retain(|_, rate| {
            rate.clients > 0
                || now - rate.firsts_since < Duration::from_secs(10)
                || now - rate.rooms_since < Duration::from_secs(60)
        });
    }
}

fn seated(room: &Room) -> u8 {
    room.seats.iter().filter(|slot| **slot != NONE).count() as u8
}
