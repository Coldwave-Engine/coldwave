//! A player who joins a game under way: the host sends it the confirmed moment as bytes
//! (`snapshot/moment.rs`) in numbered chunks, passes on every player's inputs since,
//! and once it has played up to the others gives it a step from which its own input
//! counts. The others never wait for it.
//!
//! - **Open seats.** A game may begin before every seat is taken (`net.run {begin_with}`).
//!   The host plays each open seat as a player whose input is at rest, and no person's
//!   (`rollback::AWAY`, so `input.person` is false for it): it gives that input
//!   with its own, step by step, and sends it to the others as it sends its own, so every
//!   peer holds the same input for the seat and none waits for it.
//! - **Asking.** A joiner's `Hello` to a game begun is answered with `Seat`: its seat, the
//!   peers, and the moment's step (the confirmed one), size and number of chunks. A moment
//!   past [`MOST_MOMENT`] is refused (`E0568`), and so is a joiner while another joins, or
//!   when no seat is open (`E0546`).
//! - **The moment.** The host sends every chunk once, [`FIRST_SENDS`] a turn; the joiner
//!   names what it lacks ([`Message::Missing`]) once nothing new has come for [`QUIET`],
//!   and the host sends those again. With nothing missing the joiner says so every
//!   [`ALIVE`], so the host knows it is there; one silent for the session's `timeout_ms`
//!   is given up on, and its seat stays open as it was.
//! - **Catching up.** The joiner puts the moment into its session and begins its rollback
//!   at the moment's step. The host keeps every confirmed input from that step on while it
//!   joins, and passes each player's inputs on to it from what the joiner acknowledges; the
//!   joiner plays them as fast as they come (up to [`MOST_CATCH`] steps a turn), then says
//!   it is [`Message::Ready`] once it is within the window of the host's step.
//! - **Joined.** The host then stops giving the seat's input at rest after the last step it
//!   gave, and tells everyone ([`Message::Joined`]) that the joiner's own input counts from
//!   the step after: before it, the seat's input is the rest every peer already holds. The
//!   joiner is from then on a peer like the others.

use std::net::{SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use frost_core::PlayerId;

use super::peer::{Hands, Net, Peer, MOST_STEPS};
use super::rollback::AWAY;
use super::transport::RELAY;
use super::wire::{self, Message, CHUNK, MOST_MISSING};
use super::{refused, Rollback};
use crate::error::RemoteError;
use crate::session::Session;

/// The largest moment a join takes, in bytes: 1,000,000, or 846 chunks of 1,183. A join's bound is
/// the time the moment takes to come, during which the game goes on and the joiner has
/// more to catch up: a megabyte is a second on a link of a megabyte a second, about what a
/// home connection sends, with a tenth lost and asked for again. Every fixture's moment is
/// under it; `stress/scripted`, `animation`, `sprites` and `bodies` are over it.
pub(crate) const MOST_MOMENT: usize = 1_000_000;
/// The chunks sent a turn the first time.
const FIRST_SENDS: usize = 32;
/// How long a joiner waits with nothing new before it names what it lacks.
const QUIET: Duration = Duration::from_millis(40);
/// How often a joiner with nothing missing says it is there.
const ALIVE: Duration = Duration::from_millis(100);
/// The most steps a joiner plays a turn while it catches up.
const MOST_CATCH: u32 = 64;
/// A seat's step while it is open.
pub(crate) const OPEN: u64 = u64::MAX;

/// What the host keeps of a player joining: see the top of this file.
pub(crate) struct Late {
    seat: u8,
    address: SocketAddr,
    step: u64,
    chunks: Vec<Vec<u8>>,
    bytes: usize,
    /// How many chunks were sent the first time.
    sent: usize,
    heard: Instant,
    /// The step its own input counts from, once it is ready.
    from: Option<u64>,
    /// The newest step of each player it holds every input up to.
    acks: Vec<u64>,
    /// Each player's inputs given here when every other peer was known to hold the
    /// joiner's own: what the others may have let go of before they heard of it, which the
    /// host passes on until the joiner holds it all.
    cover: Option<Vec<u64>>,
    /// Whether the seat was no one's before: given up on, it is no one's again.
    fresh: bool,
}

/// What a joiner keeps of the moment it fetches.
pub(crate) struct Download {
    step: u64,
    bytes: u64,
    chunks: Vec<Option<Vec<u8>>>,
    got: usize,
    news: Instant,
    said: Instant,
    began: Instant,
    loaded: bool,
}

impl Download {
    /// Of a moment of `bytes` in `chunks`, of which none came yet.
    pub(crate) fn new(step: u64, bytes: u64, chunks: u32) -> Self {
        let now = Instant::now();
        Self {
            step,
            bytes,
            chunks: vec![None; chunks.min(MOST_MOMENT.div_ceil(CHUNK) as u32) as usize],
            got: 0,
            news: now,
            said: now,
            began: now,
            loaded: false,
        }
    }

    /// Whether it is of the moment after `step`.
    #[cfg(feature = "relayed")]
    pub(crate) fn is_of(&self, step: u64) -> bool {
        self.step == step
    }

    /// When a chunk last came.
    #[cfg(feature = "relayed")]
    pub(crate) fn news(&self) -> Instant {
        self.news
    }
}

/// What a late join measured, on either end: `net.status`'s `join`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Joined {
    /// The seat.
    pub(crate) player: u8,
    /// The moment's step and size.
    pub(crate) step: u64,
    pub(crate) bytes: u64,
    /// The chunks it came in, those sent again (the host's count), and those the joiner
    /// asked for again (the joiner's).
    pub(crate) chunks: u64,
    pub(crate) resent: u64,
    pub(crate) asked: u64,
    /// The step from which the joiner's own input counts, once given.
    pub(crate) from: Option<u64>,
    /// From the joiner's first asking to being told its step, in milliseconds.
    pub(crate) ms: Option<u64>,
    /// Whether the host gave up on the joiner.
    pub(crate) gave_up: bool,
}

/// A seat's token: 64 bits of the operating system's randomness, as std's `RandomState`
/// keys its hash maps with (seeded from the system once a thread, each new one keyed
/// apart); never 0, which is none. Not guessable from when the game began, and session
/// state only: it is in no world, recording or checksum. Not a secret on the wire: see
/// `docs/multiplayer.md`.
pub(crate) fn draw() -> u64 {
    use std::hash::BuildHasher;
    loop {
        let token = std::collections::hash_map::RandomState::new().hash_one(0_u8);
        if token != 0 {
            return token;
        }
    }
}

/// Why a moment of `bytes` is too large for a join, past [`MOST_MOMENT`] (`E0568`).
pub(crate) fn too_large(bytes: usize) -> Option<String> {
    (bytes > MOST_MOMENT).then(|| {
        format!(
            "the game's moment is {bytes} bytes ({} datagrams), and a join takes one of at most {MOST_MOMENT} ({}): it would take too long to come while the game goes on. This game is played by those who are in at its start.",
            bytes.div_ceil(CHUNK),
            MOST_MOMENT.div_ceil(CHUNK)
        )
    })
}

/// The peers of a `Seat` or a `Welcome`, the host's address as the joiner reached it.
pub(crate) fn peers_of(peers: Vec<(u8, SocketAddrV4)>, me: u8, host: SocketAddr) -> Vec<Peer> {
    peers
        .into_iter()
        .filter(|(number, _)| *number != me)
        .map(|(number, at)| Peer::new(number, if number == 0 { host } else { SocketAddr::V4(at) }))
        .collect()
}

impl Net {
    /// The seats no player has, which the host plays at rest: the players with no peer.
    pub(crate) fn open_seats(&mut self) {
        let taken: Vec<u8> = self.peers.iter().map(|peer| peer.number).chain([self.me]).collect();
        for seat in (0..self.players).filter(|seat| !taken.contains(seat)) {
            self.open.entry(seat).or_insert(OPEN);
        }
        self.link.answering().closed = !self.host || !self.open.values().any(|from| *from == OPEN);
    }

    /// The host gives each open seat's input at rest as far as it has given its own.
    pub(crate) fn give_open(&mut self) {
        if !self.host {
            return;
        }
        // A player who left: its seat is open to it, at rest from the step every peer agrees on.
        for peer in &self.peers {
            if let (Some(rests), false) = (peer.left, self.open.get(&peer.number) == Some(&OPEN)) {
                if self.open.get(&peer.number).is_none_or(|back| *back <= rests) {
                    self.open.insert(peer.number, OPEN);
                    self.rests.insert(peer.number, rests);
                    self.link.answering().closed = false;
                }
            }
        }
        let Some(rollback) = self.rollback.as_mut() else { return };
        let rest = vec![AWAY; rollback.width()];
        for (seat, from) in &self.open {
            let player = PlayerId(*seat);
            let first = (rollback.given_through(player) + 1).max(self.rests.get(seat).copied().unwrap_or(1));
            for step in first..=self.given.min(from.saturating_sub(1)) {
                let _ = rollback.give(step, player, &rest);
            }
        }
    }

    /// The host sends each peer the open seats' inputs it has not acknowledged, as it
    /// sends its own.
    pub(crate) fn send_open(&mut self) {
        let Some(rollback) = self.rollback.as_ref().filter(|_| self.host) else { return };
        let (actions, played) = (rollback.width(), rollback.played());
        for (seat, from) in &self.open {
            // At rest before its joiner's step only: from then on the input is the joiner's.
            let through = rollback.given_through(PlayerId(*seat)).min(from.saturating_sub(1));
            for peer in self.peers.iter().filter(|peer| peer.left.is_none() && peer.number != *seat) {
                let acked = peer.acks.get(usize::from(*seat)).copied().unwrap_or(0) + 1;
                let first = acked.max(self.rests.get(seat).copied().unwrap_or(1));
                let last = through.min(first + MOST_STEPS - 1);
                if last < first {
                    continue;
                }
                let values = vec![AWAY; actions * (last + 1 - first) as usize];
                let message = Message::Input {
                    player: *seat,
                    first,
                    actions: actions as u16,
                    values,
                    acks: Vec::new(),
                    played,
                };
                self.link.send(peer.address, wire::write(self.session, self.me, &message));
            }
        }
    }

    /// A joiner's `Hello` to a game under way (the host's): see the top of this file.
    pub(crate) fn late_hello(&mut self, session: &Session, from: SocketAddr, token: u64) {
        let refuse = |net: &mut Self, code: &str, problem: String| {
            let message = Message::Refuse { code: code.to_owned(), problem };
            net.link.send(from, wire::write(net.session, 0, &message));
        };
        if let Some(late) = &self.late {
            if late.address != from {
                return refuse(
                    self,
                    "E0546",
                    "another player is joining this game now: ask again in a moment.".to_owned(),
                );
            }
            return self.send_seat();
        }
        let open: Vec<u8> =
            self.open.iter().filter(|(_, from)| **from == OPEN).map(|(seat, _)| *seat).collect();
        let owner = |seat: &u8| self.tokens.get(usize::from(*seat)).copied().unwrap_or(0);
        // A seat whose player left is that player's, known by its token; another is anyone's.
        let theirs = open.iter().find(|seat| token != 0 && owner(seat) == token);
        let free = open.iter().find(|seat| owner(seat) == 0);
        let Some(&seat) = theirs.or(free) else {
            if let Some(left) = open.first() {
                let problem = format!(
                    "seat {left} is player {}'s, who left the game: only they can take it back, with the token their seat was given.",
                    left + 1
                );
                return refuse(self, "E0569", problem);
            }
            return refuse(self, "E0546", super::link::refusal::BEGUN.to_owned());
        };
        let fresh = owner(&seat) == 0;
        if fresh {
            if let Some(owned) = self.tokens.get_mut(usize::from(seat)) {
                *owned = draw();
            }
        }
        let Some((step, kept)) = self.rollback.as_ref().and_then(Rollback::confirmed_moment) else { return };
        let bytes = session.moment_to_join(kept);
        if let Some(problem) = too_large(bytes.len()) {
            return refuse(self, "E0568", problem);
        }
        if let Some(rollback) = self.rollback.as_mut() {
            rollback.log_inputs(true);
        }
        let chunks: Vec<Vec<u8>> = bytes.chunks(CHUNK).map(<[u8]>::to_vec).collect();
        self.joined = Some(Joined {
            player: seat,
            step,
            bytes: bytes.len() as u64,
            chunks: chunks.len() as u64,
            ..Joined::default()
        });
        self.late = Some(Box::new(Late {
            seat,
            address: from,
            step,
            bytes: bytes.len(),
            chunks,
            sent: 0,
            heard: Instant::now(),
            from: None,
            acks: vec![step; usize::from(self.players)],
            cover: None,
            fresh,
        }));
        self.send_seat();
    }

    fn send_seat(&mut self) {
        let Some(late) = &self.late else { return };
        let host = SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 0);
        let mut everyone = vec![(0, host)];
        everyone.extend(self.peers.iter().filter(|peer| peer.left.is_none()).filter_map(|peer| {
            match peer.address {
                SocketAddr::V4(at) => Some((peer.number, at)),
                SocketAddr::V6(_) => None,
            }
        }));
        let token = self.tokens.get(usize::from(late.seat)).copied().unwrap_or(0);
        let message = Message::Seat {
            token,
            peer: late.seat,
            players: self.players,
            step: late.step,
            bytes: late.bytes as u64,
            chunks: late.chunks.len() as u32,
            peers: everyone,
        };
        let address = late.address;
        self.link.send(address, wire::write(self.session, 0, &message));
    }

    /// What the host does for a joiner each round of inputs: chunks sent the first time,
    /// every player's inputs it lacks, its step once it is ready; or it gives up on one
    /// silent for longer than the session waits, and the seat stays open.
    pub(crate) fn serve(&mut self) {
        let Some(late) = self.late.as_mut() else { return };
        if late.heard.elapsed() > self.drop_after {
            if late.from.is_none() {
                let seat = late.seat;
                if late.fresh {
                    if let Some(owned) = self.tokens.get_mut(usize::from(seat)) {
                        *owned = 0;
                    }
                }
                self.late = None;
                if let Some(joined) = &mut self.joined {
                    joined.gave_up = true;
                }
                if let Some(rollback) = self.rollback.as_mut() {
                    rollback.log_inputs(false);
                }
                self.open.insert(seat, OPEN);
                self.link.answering().closed = false;
            }
            return;
        }
        let Some(rollback) = self.rollback.as_ref() else { return };
        let (session, address) = (self.session, late.address);
        for number in late.sent..(late.sent + FIRST_SENDS).min(late.chunks.len()) {
            let message = Message::Chunk { number: number as u32, bytes: late.chunks[number].clone() };
            self.link.send(address, wire::write(session, 0, &message));
        }
        late.sent = (late.sent + FIRST_SENDS).min(late.chunks.len());
        // Every player's inputs it lacks, the open seats' and the host's own among them.
        let (actions, played) = (rollback.width(), rollback.played());
        for player in 0..self.players {
            let first = late.acks[usize::from(player)] + 1;
            let mut values = Vec::new();
            let stop = late.from.filter(|_| player == late.seat).unwrap_or(u64::MAX);
            for step in first..(first + MOST_STEPS).min(stop) {
                match rollback.input_of(step, PlayerId(player)) {
                    Some(given) => values.extend_from_slice(given),
                    None => break,
                }
            }
            if !values.is_empty() {
                let message = Message::Input {
                    player,
                    first,
                    actions: actions as u16,
                    values,
                    acks: Vec::new(),
                    played,
                };
                self.link.send(address, wire::write(session, 0, &message));
            }
        }
        if let (Some(from), SocketAddr::V4(at)) = (late.from, address) {
            let message = Message::Joined { player: late.seat, from, address: at };
            let bytes = wire::write(session, 0, &message);
            for peer in self.peers.iter().filter(|peer| peer.left.is_none()) {
                self.link.send(peer.address, bytes.clone());
            }
            // Once every other peer holds its own input from its step, it is their peer and
            // they let go of nothing it lacks: the host passes on, to the joiner, what they
            // may have let go of before, then is done.
            let others = self.peers.iter().filter(|peer| peer.left.is_none() && peer.number != late.seat);
            let known = others
                .clone()
                .all(|peer| peer.acks.get(usize::from(late.seat)).is_some_and(|ack| *ack >= from));
            if known && late.cover.is_none() {
                late.cover =
                    Some((0..self.players).map(|player| rollback.given_through(PlayerId(player))).collect());
            }
            let covered = late.cover.as_ref().is_some_and(|cover| {
                cover
                    .iter()
                    .zip(&late.acks)
                    .enumerate()
                    .all(|(player, (cover, ack))| player == usize::from(late.seat) || ack >= cover)
            });
            if rollback.confirmed() >= from && covered {
                self.late = None;
                if let Some(rollback) = self.rollback.as_mut() {
                    rollback.log_inputs(false);
                }
            }
        }
    }

    /// What a joiner sends the host while it joins: handled here when the host takes it
    /// (true: nothing more to do with it).
    pub(crate) fn heard_late(&mut self, from: SocketAddr, message: &Message) -> bool {
        let Some(late) = self.late.as_mut().filter(|late| late.address == from) else { return false };
        late.heard = Instant::now();
        match message {
            Message::Missing { numbers } => {
                let (session, address) = (self.session, late.address);
                let mut resent = 0;
                for number in numbers.iter().filter_map(|number| usize::try_from(*number).ok()) {
                    if let Some(bytes) = late.chunks.get(number) {
                        let message = Message::Chunk { number: number as u32, bytes: bytes.clone() };
                        self.link.send(address, wire::write(session, 0, &message));
                        resent += 1;
                    }
                }
                if let Some(joined) = &mut self.joined {
                    joined.resent += resent;
                }
                true
            }
            Message::Ready => {
                if late.from.is_none() {
                    // The seat's input at rest ends where the host has given it.
                    let seat = late.seat;
                    let rested =
                        self.rollback.as_ref().map_or(0, |rollback| rollback.given_through(PlayerId(seat)));
                    let from_step = rested + 1;
                    late.from = Some(from_step);
                    self.open.insert(seat, from_step);
                    // Its peer again, at its new address, or a new one.
                    self.peers.retain(|peer| peer.number != seat);
                    self.peers.push(Peer::new(seat, from));
                    self.gone.retain(|(player, _)| *player != seat);
                    self.link.answering().known.push(from);
                    if let Some(joined) = &mut self.joined {
                        joined.from = Some(from_step);
                    }
                }
                true
            }
            Message::Input { acks, .. } => {
                for (player, step) in acks {
                    if let Some(ack) = late.acks.get_mut(usize::from(*player)) {
                        *ack = (*ack).max(*step);
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// A `Seat` taken: the joiner's side of a game under way begins its download.
    pub(crate) fn seated(
        &mut self,
        session: u32,
        host: SocketAddr,
        seat: (u8, u8),
        moment: (u64, u64, u32),
        peers: Vec<(u8, SocketAddrV4)>,
    ) {
        let (me, players) = seat;
        let (step, bytes, chunks) = moment;
        self.session = session;
        self.me = me;
        self.players = players;
        self.peers = peers_of(peers, me, host);
        let mut answering = self.link.answering();
        answering.session = session;
        answering.known = self.peers.iter().map(|peer| peer.address).collect();
        drop(answering);
        self.open.insert(me, OPEN);
        self.joining = None;
        self.download = Some(Box::new(Download::new(step, bytes, chunks)));
        self.joined =
            Some(Joined { player: me, step, bytes, chunks: u64::from(chunks), ..Joined::default() });
    }

    /// A chunk of the moment came.
    pub(crate) fn chunk(&mut self, number: u32, bytes: Vec<u8>) {
        let Some(download) = self.download.as_mut() else { return };
        if let Some(slot) = download.chunks.get_mut(number as usize).filter(|slot| slot.is_none()) {
            *slot = Some(bytes);
            download.got += 1;
            download.news = Instant::now();
        }
    }

    /// The joiner's turn while it fetches the moment: names what it lacks, or says it is
    /// there; once every chunk is in, puts the moment into the session and begins its
    /// rollback at the moment's step, which it answers.
    pub(crate) fn fetch(&mut self, session: &mut Session, hands: Hands) -> Result<Option<u64>, RemoteError> {
        let Some(download) = self.download.as_mut() else { return Ok(None) };
        let host = match self.link.room() {
            Some(_) => Some(RELAY),
            None => self.peers.iter().find(|peer| peer.number == 0).map(|peer| peer.address),
        };
        let Some(host) = host else { return Ok(None) };
        if download.got < download.chunks.len() {
            let lacking: Vec<u32> = download
                .chunks
                .iter()
                .enumerate()
                .filter(|(_, chunk)| chunk.is_none())
                .map(|(number, _)| number as u32)
                .take(MOST_MISSING)
                .collect();
            let quiet = download.news.elapsed() > QUIET && download.said.elapsed() > QUIET;
            if quiet || download.said.elapsed() > ALIVE {
                let numbers = if quiet { lacking } else { Vec::new() };
                if let Some(joined) = &mut self.joined {
                    joined.asked += numbers.len() as u64;
                }
                let message = Message::Missing { numbers };
                self.link.send(host, wire::write(self.session, self.me, &message));
                download.said = Instant::now();
            }
            return Ok(None);
        }
        if download.loaded {
            return Ok(None);
        }
        download.loaded = true;
        let bytes: Vec<u8> = download.chunks.iter().flatten().flatten().copied().collect();
        if bytes.len() as u64 != download.bytes {
            return Err(refused("E0567", "the moment that came is not as long as the host said.".to_owned()));
        }
        let step = download.step;
        // The moment goes into the game as the host began it: loaded again at `[net] start`
        // when a menu asked (its world has the menu's events) or the start is elsewhere.
        let elsewhere = session.game.net_start.as_ref().is_some_and(|start| *start != session.game.scene_now);
        if self.menu || elsewhere {
            session.net_restart()?;
        }
        session.put_moment(&bytes)?;
        // What the game said as it was loaded was of a match this player was not in.
        #[cfg(feature = "page")]
        session.game.page_said.clear();
        if hands == Hands::Recorded {
            session.read_recording()?;
        }
        let mut rollback = Rollback::new(session, self.plan.window)?;
        rollback.mark_every(self.plan.sync_every);
        if self.keep_confirmed {
            rollback.keep_confirmed();
        }
        session.game.scripts.set_net(&frost_core::NetState {
            phase: frost_core::NetPhase::Playing,
            player: Some(self.me),
            players: self.players,
            joined: self.players,
            window: self.plan.window as u8,
            ..Default::default()
        });
        session.shows(PlayerId(self.me));
        self.summed = step - step % self.plan.sync_every.max(1);
        self.given = step;
        self.rollback = Some(rollback);
        Ok(Some(step))
    }

    /// The joiner, once it has the moment and before it has its step: plays what it can,
    /// up to [`MOST_CATCH`] steps a turn, and says it is ready once within the window of
    /// the host's step.
    pub(crate) fn catch_up(&mut self, session: &mut Session, target: u64) -> Result<(), RemoteError> {
        if self.download.is_none() || self.open.get(&self.me) != Some(&OPEN) {
            return Ok(());
        }
        let Some(rollback) = self.rollback.as_mut() else { return Ok(()) };
        for _ in 0..MOST_CATCH {
            if rollback.played() >= target || !rollback.advance(session)? {
                break;
            }
        }
        let host = self.peers.iter().find(|peer| peer.number == 0);
        let ready = host.is_some_and(|host| rollback.played() + self.plan.window >= host.played);
        if let (true, Some(address)) = (ready, host.map(|host| host.address)) {
            if self.sent.elapsed() >= Duration::from_millis(4) {
                self.link.send(address, wire::write(self.session, self.me, &Message::Ready));
            }
        }
        Ok(())
    }

    /// A player joined: its own input counts from `from`. For the joiner itself, its step.
    pub(crate) fn took_seat(&mut self, player: u8, from: u64, address: SocketAddr) {
        if player == self.me {
            if self.open.get(&player) != Some(&OPEN) {
                return;
            }
            self.open.insert(player, from);
            self.given = from - 1;
            if let (Some(download), Some(joined)) = (self.download.take(), self.joined.as_mut()) {
                joined.from = Some(from);
                joined.ms = Some(download.began.elapsed().as_millis() as u64);
            }
            return;
        }
        if self.open.get(&player) == Some(&OPEN) {
            self.open.insert(player, from);
        }
        // A player back in its seat is a peer again at its new address.
        if self
            .peers
            .iter()
            .any(|peer| peer.number == player && peer.address == address && peer.left.is_none())
        {
            return;
        }
        self.peers.retain(|peer| peer.number != player);
        self.peers.push(Peer::new(player, address));
        self.gone.retain(|(gone, _)| *gone != player);
        self.link.answering().known.push(address);
    }

    /// While the joiner fetches the moment: how far it has come, in words.
    pub(crate) fn fetching(&self) -> Option<String> {
        let download = self.download.as_ref()?;
        Some(match download.loaded {
            false => format!("fetching the game: {} of {} parts", download.got, download.chunks.len()),
            true => format!("catching up from step {}", download.step),
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_moment_past_a_megabyte_is_too_large_to_join_by_and_the_refusal_says_its_size() {
        assert_eq!(super::too_large(super::MOST_MOMENT), None);
        let said = super::too_large(13_465_967).unwrap();
        assert!(
            said.contains("13465967 bytes (11383 datagrams)") && said.contains("at most 1000000 (846)"),
            "{said}"
        );
    }
}
