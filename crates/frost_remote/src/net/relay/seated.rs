//! A seat in a relay's room as what carries a session's datagrams (`net/transport.rs`):
//! each is sealed for this connection and goes to the relay, and what the relay sends is
//! opened and handed up as it is, for `seat.rs` to read. The relay's word of the room
//! (`ROOM`) stays here: who is in it, whether its game has begun, whether this seat is late.
//!
//! While its room waits for players it asks the relay twice a second who is there, and so
//! is there itself. It has no thread: all of this happens when the session looks for what
//! came, which a window does every frame and a page with no one looking at it does not.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use frost_platform::Line;

use super::client::Relayed;
use super::secure::{Receiving, Sending};
use super::wire;
use crate::net::transport::{Address, Room, Transport, RELAY};
use crate::net::wire::MOST;

/// How often a seat asks who is in its room, until the game begins.
const ASK_EVERY: Duration = Duration::from_millis(500);
/// A line on which the relay answers nothing for this long is opened anew.
const SILENT: Duration = Duration::from_secs(3);
/// A session that looked for nothing for this long was away itself (a hidden page): what
/// the relay did not say meanwhile is no silence of the relay's.
const AWAY: Duration = Duration::from_secs(1);

/// A seat in a relay's room: see the top of this file.
pub(crate) struct Seated {
    line: Arc<Line>,
    session: u32,
    seat: u8,
    out: Mutex<(Sending, Vec<u8>)>,
    came: Mutex<Came>,
    said: Mutex<Said>,
}

struct Came {
    receiving: Receiving,
    bytes: Vec<u8>,
    plain: Vec<u8>,
}

/// What the relay said of the room, and when it last said anything.
struct Said {
    room: Room,
    asked: Instant,
    /// When the first datagram went that the relay has not answered since.
    owed: Option<Instant>,
    /// When the line was last opened, and when the session last looked.
    opened: Instant,
    looked: Instant,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Relayed {
    /// This connection as a session's transport.
    pub(crate) fn seated(self) -> Seated {
        let Self { line, session, seat, room, connection } = self;
        let now = Instant::now();
        Seated {
            line,
            session,
            seat,
            out: Mutex::new((connection.sending, Vec::with_capacity(MOST + 32))),
            came: Mutex::new(Came {
                receiving: connection.receiving,
                bytes: vec![0; 2048],
                plain: Vec::new(),
            }),
            said: Mutex::new(Said { room, asked: now, owed: None, opened: now, looked: now }),
        }
    }
}

impl Transport for Seated {
    fn send_to(&self, bytes: &[u8], _to: Address) -> bool {
        let mut out = lock(&self.out);
        let (sending, sealed) = &mut *out;
        sending.seal(bytes, sealed);
        let sent = self.line.send(sealed);
        lock(&self.said).owed.get_or_insert_with(Instant::now);
        sent
    }

    fn recv_from(&self, buffer: &mut [u8]) -> Option<(usize, Address)> {
        let mut came = lock(&self.came);
        let Came { receiving, bytes, plain } = &mut *came;
        loop {
            let Some(n) = self.line.receive(bytes) else {
                self.ask();
                return None;
            };
            if receiving.open(&bytes[..n], plain).is_none() {
                continue;
            }
            lock(&self.said).owed = None;
            if let Some((_, _, room)) = wire::read_room(plain) {
                lock(&self.said).room = room;
            }
            let n = plain.len().min(buffer.len());
            buffer[..n].copy_from_slice(&plain[..n]);
            return Some((n, RELAY));
        }
    }

    fn address(&self) -> Option<Address> {
        self.line.address()
    }

    fn room(&self) -> Option<(Room, Duration)> {
        let said = lock(&self.said);
        Some((said.room, said.owed.map_or(Duration::ZERO, |since| since.elapsed())))
    }
}

impl Seated {
    /// Asks who is in the room when it is time, until its game begins, and opens a line
    /// anew on which nothing is answered.
    fn ask(&self) {
        let now = Instant::now();
        let mut said = lock(&self.said);
        if now - std::mem::replace(&mut said.looked, now) > AWAY {
            said.owed = said.owed.map(|_| now);
        }
        if said.owed.is_some_and(|since| now - since > SILENT) && now - said.opened > SILENT {
            said.opened = now;
            self.line.again();
        }
        if said.room.begun || now - said.asked < ASK_EVERY {
            return;
        }
        said.asked = now;
        drop(said);
        let mut ask = Vec::new();
        wire::ask_room(&mut ask, self.session, self.seat);
        self.send_to(&ask, RELAY);
    }
}
