//! A session played through a relay: its seat as a `Transport` (`net/transport.rs`), so
//! the session, its link and its tests are the code that plays peer to peer.
//!
//! The session sees a peer for every other seat, at an address of its own
//! ([`seat_address`]), as in a mesh. What it sends one of them goes to the relay, sealed:
//! its inputs once a round (the relay passes them on to every seat), its checksums and its
//! goodbye; what only a mesh has (a late joiner's moment, the parts of a world that
//! differs) is not sent. What the relay sends back is a `RUNS` of every other player's
//! inputs and how far it holds this one's, the seats it heard from since its last, and
//! which of this seat's datagrams came (its connection's replay window): read as a
//! datagram of inputs from each seat heard from (or with inputs), which acknowledges
//! what the relay holds and says which of the session's rounds of inputs came, as a peer
//! says it of its own. So a silent seat goes unheard and is dropped by the mesh's rule,
//! its `Gone` passed on by the relay, and a lost datagram is known as soon as a peer would
//! know it. A `DIFFERS` is read as that seat's checksum of the step, which differs from
//! ours.

use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::client::{Pinned, Relayed};
use super::secure::{Receiving, Sending, HEADER};
use super::wire::{self, Ask, Code, Run};
use super::SEATS;
use crate::error::RemoteError;
use crate::net::link::Link;
use crate::net::pace::{HEARD, MISSING, NUMBER};
use crate::net::peer::{files_hash, playable, Net, Peer};
use crate::net::transport::{Address, Transport};
use crate::net::wire::{self as net_wire, Message};
use crate::net::{refused, transport};
use crate::project::Netted;
use crate::session::Session;

/// Where the session sees a seat behind the relay: an address no datagram is sent to.
pub(crate) fn seat_address(seat: u8) -> Address {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, seat.saturating_add(1))), 0)
}

/// Which relay, and the room: made (no code) or joined (its code).
pub(crate) struct Through {
    pub(crate) relay: SocketAddr,
    pub(crate) public: [u8; 32],
    pub(crate) token: Vec<u8>,
    pub(crate) code: Option<Code>,
}

/// A datagram sent this soon after the same bytes is the same round's to another seat.
const ROUND: Duration = Duration::from_millis(2);

/// A seat in a relay's room: see the top of this file.
pub(crate) struct Seated {
    socket: UdpSocket,
    relay: SocketAddr,
    session: u32,
    seat: u8,
    players: u8,
    actions: u16,
    out: Mutex<Out>,
    came: Mutex<Came>,
}

/// How many of the session's rounds of inputs are remembered with the number each went in.
const ROUNDS: usize = 64;

struct Out {
    sending: Sending,
    sealed: Vec<u8>,
    /// The last datagram sent, and when.
    last: Vec<u8>,
    last_at: Instant,
    /// The session's newest rounds of inputs (`pace.rs`'s numbers, alike to every seat)
    /// and the number of the sealed datagram each went in.
    rounds: VecDeque<(u64, u64)>,
}

struct Came {
    receiving: Receiving,
    bytes: Vec<u8>,
    plain: Vec<u8>,
    values: Vec<f32>,
    runs: Vec<Run>,
    waiting: VecDeque<(Vec<u8>, Address)>,
    /// How many datagrams were read as each seat's.
    numbers: [u64; SEATS],
}

impl Relayed {
    /// This connection as a session's transport, its socket read by the link's thread.
    pub(crate) fn seated(self, actions: u16) -> Result<Seated, RemoteError> {
        let (session, seat, players) = (self.session, self.seat, self.players);
        let (socket, relay, connection) = self.parts();
        let cannot = |error: std::io::Error| {
            refused("E0548", format!("the socket to the relay cannot wait: {error}."))
        };
        socket.set_nonblocking(false).map_err(cannot)?;
        socket.set_read_timeout(Some(Duration::from_millis(20))).map_err(cannot)?;
        Ok(Seated {
            socket,
            relay,
            session,
            seat,
            players,
            actions,
            out: Mutex::new(Out {
                sending: connection.sending,
                sealed: Vec::with_capacity(net_wire::MOST + 32),
                last: Vec::new(),
                last_at: Instant::now(),
                rounds: VecDeque::with_capacity(ROUNDS),
            }),
            came: Mutex::new(Came {
                receiving: connection.receiving,
                bytes: vec![0; 2048],
                plain: Vec::new(),
                values: Vec::new(),
                runs: Vec::new(),
                waiting: VecDeque::new(),
                numbers: [0; SEATS],
            }),
        })
    }
}

impl Transport for Seated {
    fn send_to(&self, bytes: &[u8], _to: Address) {
        let mut round = None;
        let plain = match net_wire::kind(bytes) {
            Some(net_wire::INPUT) => {
                let Some(datagram) = net_wire::read(bytes) else { return };
                let Message::Input { player, first, actions, values, mut acks, played } = datagram.message
                else {
                    return;
                };
                // Another player's inputs, passed on in a mesh: the relay holds them all.
                if player != self.seat {
                    return;
                }
                // The numbers of a mesh's datagrams are the session's to each seat, alike
                // for every seat: kept to be said back, and not sent on.
                round = acks.iter().find(|(p, _)| *p == NUMBER).map(|(_, number)| *number);
                acks.retain(|(p, _)| *p < MISSING);
                let input = Message::Input { player, first, actions, values, acks, played };
                net_wire::write(datagram.session, datagram.from, &input)
            }
            // Checksums, goodbye, and a player dropped for silence.
            Some(5 | 8 | 10) => bytes.to_vec(),
            _ => return,
        };
        let mut out = self.out.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if out.last == plain && out.last_at.elapsed() < ROUND {
            return;
        }
        out.last_at = Instant::now();
        let Out { sending, sealed, rounds, .. } = &mut *out;
        sending.seal(&plain, sealed);
        let _ = self.socket.send_to(sealed, self.relay);
        if let (Some(round), Some(number)) = (round, sealed.get(HEADER..HEADER + 8)) {
            if rounds.len() == ROUNDS {
                rounds.pop_front();
            }
            rounds.push_back((round, u64::from_le_bytes(number.try_into().expect("8"))));
        }
        out.last = plain;
    }

    fn recv_from(&self, buffer: &mut [u8]) -> Option<(usize, Address)> {
        let mut came = self.came.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if came.waiting.is_empty() {
            let Came { receiving, bytes, plain, .. } = &mut *came;
            let (n, from) = self.socket.recv_from(bytes).ok()?;
            if from != self.relay {
                return None;
            }
            receiving.open(&bytes[..n], plain)?;
            let plain = std::mem::take(&mut came.plain);
            self.read(&mut came, &plain);
            came.plain = plain;
        }
        let (bytes, from) = came.waiting.pop_front()?;
        let n = bytes.len().min(buffer.len());
        buffer[..n].copy_from_slice(&bytes[..n]);
        Some((n, from))
    }

    fn address(&self) -> Option<Address> {
        self.socket.local_addr().ok()
    }
}

impl Seated {
    /// Which of the session's rounds came, by the relay's window of this seat's datagrams
    /// (`newest`, and `seen` of the 64 before it): the newest round that came, and of the
    /// 32 before it those that did not (a round never sent, all its copies lost on
    /// purpose, did not), in `pace.rs`'s words.
    fn came_of(&self, newest: u64, seen: u64) -> (u64, u64) {
        let out = self.out.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let arrived = |number: u64| {
            number == newest
                || (number < newest && newest - number <= 64 && seen >> (newest - number - 1) & 1 == 1)
        };
        let Some(heard) =
            out.rounds.iter().rev().find(|(_, number)| arrived(*number)).map(|(round, _)| *round)
        else {
            return (0, 0);
        };
        let oldest = out.rounds.front().map_or(0, |(round, _)| *round);
        let mut missing = 0_u64;
        for k in 0..32_u64 {
            let Some(round) = heard.checked_sub(1 + k).filter(|round| *round >= oldest.max(1)) else { break };
            let came = out.rounds.iter().any(|(at, number)| *at == round && arrived(*number));
            if !came {
                missing |= 1 << k;
            }
        }
        (heard, missing)
    }

    /// A datagram of the relay's, read as what each seat would have sent.
    fn read(&self, came: &mut Came, plain: &[u8]) {
        let Came { values, runs, waiting, numbers, .. } = came;
        if let Some(said) = wire::read_runs(plain, values, runs) {
            if said.session != self.session {
                return;
            }
            let held = said.held;
            let (heard, missing) = self.came_of(said.newest, said.seen);
            for seat in (0..self.players).filter(|seat| *seat != self.seat) {
                let theirs = runs.iter().filter(|run| run.player == seat && run.actions == self.actions);
                let mut said_any = said.news & 1 << seat == 0;
                for run in theirs.map(Some).chain(std::iter::once(None)) {
                    // Every run of the seat's, or, when the relay heard from it, one with
                    // no inputs to say what the relay holds. A seat not heard from with
                    // no inputs says nothing: it is silent.
                    if run.is_none() && said_any {
                        break;
                    }
                    said_any = true;
                    let (first, steps) =
                        run.map_or((0, &[][..]), |run| (run.first, &values[run.at..run.at + run.len]));
                    let width = u64::from(self.actions.max(1));
                    let played = (first + steps.len() as u64 / width).saturating_sub(1);
                    let number = &mut numbers[usize::from(seat)];
                    *number += 1;
                    let input = Message::Input {
                        player: seat,
                        first,
                        actions: self.actions,
                        values: steps.to_vec(),
                        acks: vec![(self.seat, held), (NUMBER, *number), (HEARD, heard), (MISSING, missing)],
                        played,
                    };
                    waiting.push_back((net_wire::write(self.session, seat, &input), seat_address(seat)));
                }
            }
        } else if net_wire::kind(plain) == Some(10) {
            // A player dropped for silence, passed on by the relay from the seat that decided.
            if let Some(datagram) = net_wire::read(plain).filter(|datagram| datagram.session == self.session)
            {
                waiting.push_back((plain.to_vec(), seat_address(datagram.from)));
            }
        } else if let Some((step, player)) = wire::read_differs(plain) {
            // The seat that differs, or, when it is this one, the first other.
            let other = if player != self.seat {
                player
            } else {
                (0..self.players).find(|seat| *seat != self.seat).unwrap_or(0)
            };
            let sum = Message::Sum { step, sum: 0 };
            waiting.push_back((net_wire::write(self.session, other, &sum), seat_address(other)));
        }
    }
}

/// The name a relay knows a game by: `ID@VERSION`, the project's `id` (else its folder's
/// name) and its `[export] version` (else 0).
pub(crate) fn game_name(session: &Session) -> String {
    let folder = session
        .path
        .parent()
        .and_then(|folder| folder.file_name())
        .map_or_else(|| "game".to_owned(), |name| name.to_string_lossy().into_owned());
    let id = session.game.id.clone().unwrap_or(folder);
    let text = session.source.read(&session.path).unwrap_or_default();
    let version = toml::de::DeTable::parse(&text).ok().and_then(|root| {
        let root = root.get_ref();
        let export = root.iter().find(|(key, _)| key.get_ref() == "export")?.1.get_ref().as_table()?;
        let version = export.iter().find(|(key, _)| key.get_ref() == "version")?.1.get_ref().as_str()?;
        Some(version.to_owned())
    });
    format!("{id}@{}", version.as_deref().unwrap_or("0"))
}

impl Net {
    /// A session through a relay: a room made (the first seat, the host) or joined by
    /// its code, waiting at most `wait` for the relay. Every seat is a peer from the
    /// first step; the game plays as their inputs come.
    pub(crate) fn through(
        session: &Session,
        through: &Through,
        plan: Netted,
        wait: Duration,
    ) -> Result<(Self, Code), RemoteError> {
        playable(session)?;
        let actions = u16::try_from(session.game.map.len()).unwrap_or(u16::MAX);
        let ask = match through.code {
            Some(code) => Ask::Join { code },
            None => Ask::Create { players: session.game.players, listed: false },
        };
        let on = match through.relay.ip() {
            ip if ip.is_loopback() && ip.is_ipv4() => "127.0.0.1:0",
            IpAddr::V4(_) => "0.0.0.0:0",
            IpAddr::V6(_) => "[::]:0",
        };
        let pinned = Pinned { relay: through.relay, public: through.public, token: &through.token };
        let relayed =
            Relayed::connect(&pinned, on, &game_name(session), files_hash(session), actions, ask, wait)?;
        let (code, room, seat, players) = (relayed.code, relayed.session, relayed.seat, relayed.players);
        let seated: Arc<dyn transport::Transport> = Arc::new(relayed.seated(actions)?);
        let link = Link::over(seated).map_err(|error| {
            refused("E0548", format!("the socket to the relay cannot be read by a thread: {error}."))
        })?;
        let mut net = Net::new(link, session, plan, seat == 0);
        net.session = room;
        net.me = seat;
        net.players = players;
        net.begin_with = players;
        net.relayed = true;
        net.peers = (0..players).filter(|p| *p != seat).map(|p| Peer::new(p, seat_address(p))).collect();
        Ok((net, code))
    }
}

impl Session {
    /// Plays through the relay at `relay` (`HOST:PORT`), pinned by its public key
    /// (`frost relay --public-key`, 64 hex digits), with a connect token from the game's
    /// server (hex; none for an `open` relay): makes a room, or joins the one `code`
    /// names. Answers this peer's player and the room's code, which the others join by.
    pub fn net_relay(
        &mut self,
        relay: &str,
        key: &str,
        token: &str,
        code: Option<&str>,
        wait: Duration,
    ) -> Result<(u8, String), RemoteError> {
        if self.net.is_some() {
            return Err(refused("E0544", "a session is open already.".to_owned()));
        }
        let bad = |problem: String| refused("E0548", problem);
        let relay = relay
            .parse()
            .map_err(|_| bad(format!("\"{relay}\" is not a relay's address: write IP:PORT.")))?;
        let public = super::secure::unhex(key)
            .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
            .ok_or_else(|| bad("the relay's key is its public key, 64 hex digits, as `frost relay --public-key` prints it.".to_owned()))?;
        let token = super::secure::unhex(token)
            .ok_or_else(|| bad("the connect token is hex, as the game's server minted it.".to_owned()))?;
        let code = match code {
            None => None,
            Some(code) => Some(code.to_ascii_uppercase().as_bytes().try_into().map_err(|_| {
                bad(format!("\"{code}\" is not a room's code: 6 characters, as the host printed it."))
            })?),
        };
        let through = Through { relay, public, token, code };
        let (net, code) = Net::through(self, &through, self.game.net, wait)?;
        let me = net.me;
        self.net = Some(Box::new(net));
        Ok((me, String::from_utf8_lossy(&code).into_owned()))
    }
}
