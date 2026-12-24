//! What a session keeps over whatever carries its datagrams (`transport.rs`): a UDP
//! socket of the standard library, peer to peer, or a seat behind a relay
//! (`relay/seated.rs`). Datagrams to and from peers by address.
//!
//! For tests a link can be made worse on purpose (`net.condition`): each datagram it
//! sends is held back for the latency, give or take the jitter, or dropped, by a seeded
//! choice, so a test is the same every run.
//!
//! A thread of a peer to peer link's own reads the socket all the time, so a peer is answered
//! whether or not the session is playing (a `frost serve` between two `net.run`s, a window
//! between frames): it refuses a joiner the host would refuse (other files, `E0541`; a
//! game begun or full, `E0546`; another version of this wire, `E0570`) by itself, and, while the session is not playing,
//! answers a peer's inputs with the last inputs the session sent it, which carry its
//! acknowledgements, so a peer that finished first never leaves another waiting for
//! them. Everything else it hands to the session, in the order it came. No answer
//! depends on how soon the session looks. Behind a relay there is no such thread: the
//! relay answers for whoever does not, and a page has none to give. The session reads what
//! came when it looks.

use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::transport::{Room, Transport};
use super::wire::{self, Message};
use crate::error::RemoteError;

/// How many links' reading threads are running in this program: each ends when its
/// link is dropped (`net.leave`, a refused or failed join, the session's end), within
/// the 20 ms its read waits.
static READERS: AtomicUsize = AtomicUsize::new(0);

/// Held by each test of this crate that opens a link, so one that counts the reading
/// threads counts only its own.
#[cfg(test)]
pub(crate) static OPENING: Mutex<()> = Mutex::new(());

/// How many links' reading threads are running now.
#[cfg(test)]
pub(crate) fn readers() -> usize {
    READERS.load(Ordering::SeqCst)
}

/// What the reading thread answers by itself: see the top of this file.
#[derive(Default)]
pub(crate) struct Answering {
    /// The session's number, once there is one.
    pub(crate) session: u32,
    /// The hash of the host's files; `None` on a peer that is not the host.
    pub(crate) files: Option<u64>,
    /// Whether the host takes no one more: the game has begun, or has every player.
    pub(crate) closed: bool,
    /// The addresses of the peers in the game.
    pub(crate) known: Vec<SocketAddr>,
    /// Whether the session is not playing now.
    pub(crate) idle: bool,
    /// The last inputs datagram sent to each peer, as it was written.
    pub(crate) last: Vec<(SocketAddr, Vec<u8>)>,
}

/// What the reading thread read and the session has not taken, in the order it came, and
/// the memory of those it took, to read the next into: a datagram allocates nothing
/// while no more than `SPARE` wait at once. Past that (a session that fell behind) the
/// memory is the system's again once the session has caught up.
#[derive(Default)]
struct Inbox {
    waiting: VecDeque<(Vec<u8>, SocketAddr)>,
    spare: Vec<Vec<u8>>,
}

/// The most datagrams' memory a link keeps for the next ones.
const SPARE: usize = 64;

/// How a link makes what it sends worse, for a test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Condition {
    pub(crate) latency_ms: u64,
    pub(crate) jitter_ms: u64,
    /// The share of datagrams dropped, 0 to 1.
    pub(crate) loss: f64,
    pub(crate) seed: u64,
    /// A stretch in which nothing is sent at all, as a cut cable: from this many
    /// milliseconds after the condition is set, for this many.
    pub(crate) cut: Option<(u64, u64)>,
    /// The share of datagrams sent twice, 0 to 1 (a test's; no command asks for it).
    pub(crate) duplicate: f64,
}

/// What carries the datagrams, and what is held back.
pub(crate) struct Link {
    carrier: Arc<dyn Transport>,
    inbox: Arc<Mutex<Inbox>>,
    answering: Arc<Mutex<Answering>>,
    stop: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
    pub(crate) condition: Condition,
    /// When the cut of [`Condition::cut`] begins and ends.
    cut: Option<(Instant, Instant)>,
    dice: u64,
    held: Vec<(Instant, SocketAddr, Vec<u8>)>,
    pub(crate) sent: u64,
    pub(crate) dropped: u64,
    pub(crate) received: u64,
}

impl Link {
    /// A socket on `address` (`127.0.0.1:0` for any free port). `E0548` when it cannot
    /// be had.
    pub(crate) fn bind(address: &str) -> Result<Self, RemoteError> {
        if frost_platform::WEB {
            return Err(super::refused(
                "E0548",
                "a browser takes no part in a game from machine to machine: name a relay in the project file (`[net] relay` and `relay_key`), and `net.host()` makes a room there that `net.join(CODE)` joins.".to_owned(),
            ));
        }
        let socket = UdpSocket::bind(address).map_err(|error| {
            super::refused("E0548", format!("no UDP socket could be had on {address}: {error}."))
        })?;
        let cannot = |error: std::io::Error| {
            super::refused("E0548", format!("the socket on {address} cannot be read by a thread: {error}."))
        };
        socket.set_read_timeout(Some(Duration::from_millis(20))).map_err(cannot)?;
        Self::over(Arc::new(socket)).map_err(cannot)
    }

    /// A link over what carries its datagrams, with its reading thread.
    fn over(carrier: Arc<dyn Transport>) -> std::io::Result<Self> {
        let mut link = Self::unread(carrier);
        let reading = Arc::clone(&link.carrier);
        let filling = Arc::clone(&link.inbox);
        let (shared, stopped) = (Arc::clone(&link.answering), Arc::clone(&link.stop));
        READERS.fetch_add(1, Ordering::SeqCst);
        let reader = std::thread::Builder::new()
            .name("frost net".to_owned())
            .spawn(move || {
                // Counted out however the thread ends.
                struct Out;
                impl Drop for Out {
                    fn drop(&mut self) {
                        READERS.fetch_sub(1, Ordering::SeqCst);
                    }
                }
                let _out = Out;
                let mut buffer = [0_u8; 2048];
                while !stopped.load(Ordering::Relaxed) {
                    let Some((n, from)) = reading.recv_from(&mut buffer) else { continue };
                    let bytes = &buffer[..n];
                    if answered(&*reading, &shared, bytes, from) {
                        continue;
                    }
                    let mut inbox = filling.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    let mut kept = inbox.spare.pop().unwrap_or_default();
                    kept.clear();
                    kept.extend_from_slice(bytes);
                    inbox.waiting.push_back((kept, from));
                }
            })
            .inspect_err(|_| {
                READERS.fetch_sub(1, Ordering::SeqCst);
            })?;
        link.reader = Some(reader);
        Ok(link)
    }

    /// A link over what never waits for a datagram, read when the session looks: a seat
    /// behind a relay.
    pub(crate) fn unread(carrier: Arc<dyn Transport>) -> Self {
        Self {
            carrier,
            inbox: Arc::default(),
            answering: Arc::new(Mutex::new(Answering { idle: true, ..Answering::default() })),
            stop: Arc::default(),
            reader: None,
            condition: Condition::default(),
            cut: None,
            dice: 1,
            held: Vec::new(),
            sent: 0,
            dropped: 0,
            received: 0,
        }
    }

    /// The relay's room it is a seat of: see [`Transport::room`].
    pub(crate) fn room(&self) -> Option<(Room, Duration)> {
        self.carrier.room()
    }

    /// Where it is.
    pub(crate) fn address(&self) -> Option<SocketAddr> {
        self.carrier.address()
    }

    /// Makes what it sends from now on worse, as `condition` says.
    pub(crate) fn condition(&mut self, condition: Condition) {
        self.dice = condition.seed | 1;
        self.cut = condition.cut.map(|(after, lasting)| {
            let from = Instant::now() + Duration::from_millis(after);
            (from, from + Duration::from_millis(lasting))
        });
        self.condition = condition;
    }

    fn roll(&mut self) -> f64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 11) as f64 / (1u64 << 53) as f64
    }

    /// The longest this link holds a datagram back.
    pub(crate) fn longest(&self) -> Duration {
        Duration::from_millis(self.condition.latency_ms + self.condition.jitter_ms)
    }

    /// Sends a datagram, now or when its latency is over, or drops it. False when the system
    /// would not take it now.
    pub(crate) fn send(&mut self, to: SocketAddr, bytes: impl AsRef<[u8]>) -> bool {
        let bytes = bytes.as_ref();
        self.sent += 1;
        let now = Instant::now();
        if self.cut.is_some_and(|(from, until)| now >= from && now < until) {
            self.dropped += 1;
            return true;
        }
        let Condition { loss, duplicate, .. } = self.condition;
        if loss > 0.0 && self.roll() < loss {
            self.dropped += 1;
            return true;
        }
        if duplicate > 0.0 && self.roll() < duplicate {
            self.pass(to, bytes);
        }
        self.pass(to, bytes)
    }

    /// Sends a datagram that is not dropped, now or when its latency is over.
    fn pass(&mut self, to: SocketAddr, bytes: &[u8]) -> bool {
        let Condition { latency_ms, jitter_ms, .. } = self.condition;
        let jitter = if jitter_ms > 0 { (self.roll() * (2 * jitter_ms + 1) as f64) as u64 } else { 0 };
        let wait = (latency_ms + jitter).saturating_sub(jitter_ms);
        if wait == 0 {
            // A datagram the system will not take now is as good as lost: the next
            // carries the same inputs.
            self.carrier.send_to(bytes, to)
        } else {
            self.held.push((Instant::now() + Duration::from_millis(wait), to, bytes.to_vec()));
            true
        }
    }

    /// Sends what was held back and is due.
    pub(crate) fn flush(&mut self) {
        let now = Instant::now();
        let mut at = 0;
        while at < self.held.len() {
            if self.held[at].0 <= now {
                let (_, to, bytes) = self.held.swap_remove(at);
                self.carrier.send_to(&bytes, to);
            } else {
                at += 1;
            }
        }
    }

    /// The next datagram that came, with who sent it, or `None` when none is waiting.
    pub(crate) fn receive(&mut self, buffer: &mut [u8]) -> Option<(usize, SocketAddr)> {
        if self.reader.is_none() {
            let came = self.carrier.recv_from(buffer)?;
            self.received += 1;
            return Some(came);
        }
        let mut inbox = self.inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (bytes, from) = inbox.waiting.pop_front()?;
        let n = bytes.len().min(buffer.len());
        buffer[..n].copy_from_slice(&bytes[..n]);
        if inbox.spare.len() < SPARE {
            inbox.spare.push(bytes);
        }
        if inbox.waiting.is_empty() && inbox.waiting.capacity() > 4 * SPARE {
            inbox.waiting.shrink_to(SPARE);
        }
        self.received += 1;
        Some((n, from))
    }

    /// What the reading thread answers by itself, to change.
    pub(crate) fn answering(&self) -> MutexGuard<'_, Answering> {
        self.answering.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

/// Whether the reading thread answered a datagram itself: a joiner the host refuses,
/// or, while the session is not playing, a peer's inputs.
fn answered(socket: &dyn Transport, shared: &Mutex<Answering>, bytes: &[u8], from: SocketAddr) -> bool {
    // Only these are answered here, and inputs only while the session is not playing:
    // nothing else is read twice, once here and once by the session.
    let lock = || shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // A joiner of another version is told so by a host, in its own version's bytes.
    if let Some(theirs) = wire::other_version(bytes) {
        let asked = wire::is_hello(bytes) && lock().files.is_some();
        if asked {
            socket.send_to(&wire::refuse_version(theirs), from);
        }
        return asked;
    }
    match wire::kind(bytes) {
        Some(wire::HELLO) => {}
        Some(wire::INPUT) if lock().idle => {}
        _ => return false,
    }
    let Some(datagram) = wire::read(bytes) else { return false };
    let answering = lock();
    match datagram.message {
        Message::Hello { files, .. } => {
            let Some(host) = answering.files else { return false };
            let refusal = if files != host {
                Some(("E0541", refusal::OTHER_FILES))
            } else if answering.closed && !answering.known.contains(&from) {
                Some(("E0546", refusal::BEGUN))
            } else {
                None
            };
            let Some((code, problem)) = refusal else { return false };
            let message = Message::Refuse { code: code.to_owned(), problem: problem.to_owned() };
            socket.send_to(&wire::write(answering.session, 0, &message), from);
            true
        }
        Message::Input { .. } if answering.idle && datagram.session == answering.session => {
            if let Some((_, last)) = answering.last.iter().find(|(to, _)| *to == from) {
                socket.send_to(last, from);
            }
            false
        }
        _ => false,
    }
}

/// The sentences of the host's refusals of a joiner.
pub(crate) mod refusal {
    /// `E0541`.
    pub(crate) const OTHER_FILES: &str =
        "the joining game's files are not the host's: both must play the same game, file for file, on the same version of the engine.";
    /// `E0546`.
    pub(crate) const BEGUN: &str =
        "the game has begun and every seat is taken, or it has every player: there is no seat to join.";
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use super::readers;
    use crate::net::Net;
    use crate::session::Session;

    fn duel(name: &str) -> Session {
        Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/duel").join(name)).unwrap()
    }

    /// A link's reading thread lives as long as its link: a host's while its session is
    /// open (between runs too, where it answers for it), none after a refused join, and
    /// none once the host's session is gone. No other test of this crate opens a link
    /// while it runs (`OPENING`).
    #[test]
    fn a_link_s_reading_thread_ends_with_its_link_and_a_refused_join_leaves_none() {
        let _alone = super::OPENING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = readers();
        let host_game = duel("game.toml");
        let host = Net::host(&host_game, "127.0.0.1:0", host_game.game.net).unwrap();
        let address = host.link.address().unwrap();
        assert_eq!(readers(), before + 1, "the host's");

        let other = duel("four.toml");
        let refused = Net::join(&other, address, Duration::from_secs(30), other.game.net, 0).err().unwrap();
        assert_eq!(
            refused.code(),
            "E0541",
            "the host's thread refuses another game while the host does nothing"
        );
        assert_eq!(readers(), before + 1, "the refused joiner's thread is gone with its link");

        drop(host);
        assert_eq!(readers(), before, "and the host's with its");
    }

    /// What the reading thread spends on a datagram of inputs before it hands it on,
    /// while the session plays: a measurement, printed (docs/multiplayer.md, "How far it
    /// goes").
    #[test]
    #[ignore = "a measurement: cargo test --release -p frost_remote --lib -- --ignored --nocapture the_reading_thread"]
    fn the_reading_thread_s_own_time_on_a_datagram_of_inputs() {
        use crate::net::wire::{self, Message};
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let from = socket.local_addr().unwrap();
        let shared = std::sync::Mutex::new(super::Answering { session: 7, ..Default::default() });
        let message = Message::Input {
            player: 1,
            first: 100,
            actions: 2,
            values: vec![1.0; 16],
            acks: vec![(0, 99), (2, 98), (3, 97)],
            played: 107,
        };
        let bytes = wire::write(7, 1, &message);
        let mut best = f64::MAX;
        for _ in 0..5 {
            let start = std::time::Instant::now();
            for _ in 0..1_000_000 {
                assert!(!super::answered(&socket, &shared, std::hint::black_box(&bytes), from));
            }
            best = best.min(start.elapsed().as_secs_f64() * 1000.0);
        }
        println!("NETSCALE {{\"kind\":\"reading\",\"bytes\":{},\"ns_per_datagram\":{best:.1}}}", bytes.len());
    }
}
