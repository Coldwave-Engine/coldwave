//! The relay's door for browsers (`FROST_RELAY_WEB`). A page may open no UDP socket, so it
//! opens a WebSocket, and each binary message of it is one datagram, the very bytes the UDP
//! socket would have brought: one handshake, one sealing and one room for players in
//! browsers and in desktop programs. All the rest of the relay sees of it is that a
//! datagram came from [`At::Web`].
//!
//! The door speaks HTTP in the clear on its TCP port: the certificate and the `https` are
//! the host's proxy's, in front of it. `GET /` is answered `200`, for a host that asks
//! whether the relay lives. Behind a proxy every connection comes from the proxy: a
//! setting (`FROST_RELAY_WEB_HEADER`) names the header it writes the browser's address in,
//! and without it no header is believed.
//!
//! It is read by the relay's one thread, which never waits for it: every line (a
//! connection) is asked for what came, one short read each, and asked again after a
//! millisecond and two microseconds a line ([`Door::look`]), so many quiet lines cannot fill the thread.
//! What a line cannot take now is dropped, as a network drops a datagram, and the next one
//! carries the same inputs.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use super::handshake::rate_key;
use super::secure::OVERHEAD;
use super::server::At;
use crate::net::wire::MOST;
use crate::web_socket::{accept_key, frame, Frames, Said, BINARY, CLOSE, PING, PONG};

/// The pause between two looks at the lines, and what each line adds to it.
const PAUSE: Duration = Duration::from_millis(1);
const PAUSE_LINE: Duration = Duration::from_micros(2);
/// How long a line no player plays through is kept: long enough to ask for a WebSocket,
/// and for a room.
const UNUSED: Duration = Duration::from_secs(10);
/// How often a browser is pinged: a proxy closes a line nothing passes on for a minute, and
/// a hidden page, which runs nothing, is known to be open by its browser's answer.
const PING_EVERY: Duration = Duration::from_secs(15);
/// How long a line on which nothing comes is kept: three pings unanswered.
const DEAD: Duration = Duration::from_secs(50);
/// The most lines, and the most bytes of a request.
const MOST_LINES: usize = 16_384;
const MOST_REQUEST: usize = 8 * 1024;

/// What a browser's line brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Heard {
    /// It is open: a WebSocket.
    Opened,
    /// A datagram.
    Datagram,
    /// The browser is there: it answered a ping.
    Alive,
    /// The page was closed, or closed its line.
    Left,
}

/// One connection.
struct Line {
    number: u64,
    stream: TcpStream,
    /// Whose it is: the connection's address, or the one the proxy named.
    ip: IpAddr,
    /// The request's bytes, until it is a WebSocket.
    request: Option<Vec<u8>>,
    frames: Frames,
    /// The rest of a frame the system took a part of.
    unsent: Vec<u8>,
    /// Whether it is still to be read at this look.
    unread: bool,
    heard: Instant,
    pinged: Instant,
    /// When a player last played through it.
    used: Instant,
    ended: bool,
}

pub(super) struct Door {
    listener: TcpListener,
    /// The header the proxy names a browser's address in.
    header: Option<String>,
    /// The most lines of one address: twice its clients, for those that come back before
    /// their old line is found dead.
    most: usize,
    /// In the order they came, so by number.
    lines: Vec<Line>,
    made: u64,
    /// The line this look has come to, and when the next look is.
    at: usize,
    next: Instant,
    /// What a read brings, and a frame written.
    bytes: Vec<u8>,
    frame: Vec<u8>,
}

impl Door {
    pub(super) fn open(at: SocketAddr, header: Option<String>, clients: u32) -> std::io::Result<Self> {
        let listener = TcpListener::bind(at)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            header,
            most: 2 * clients as usize,
            lines: Vec::new(),
            made: 0,
            at: 0,
            next: Instant::now(),
            bytes: vec![0; 8 * 1024],
            frame: Vec::with_capacity(MOST + OVERHEAD + 4),
        })
    }

    pub(super) fn address(&self) -> Option<SocketAddr> {
        self.listener.local_addr().ok()
    }

    /// Begins a look at the lines, when the pause since the last is over: takes in who has
    /// connected, sends what was left unsent, and has every line read once by [`Door::next`].
    pub(super) fn look(&mut self, now: Instant) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + PAUSE + PAUSE_LINE * self.lines.len() as u32;
        while let Ok((stream, from)) = self.listener.accept() {
            let ready = stream.set_nonblocking(true).and_then(|()| stream.set_nodelay(true));
            if ready.is_err() || self.lines.len() >= MOST_LINES {
                continue;
            }
            self.made += 1;
            self.lines.push(Line {
                number: self.made,
                stream,
                ip: from.ip(),
                request: Some(Vec::new()),
                frames: Frames::default(),
                unsent: Vec::new(),
                unread: false,
                heard: now,
                pinged: now,
                used: now,
                ended: false,
            });
        }
        for line in &mut self.lines {
            line.unread = true;
            line.send_rest();
        }
        self.at = 0;
        true
    }

    /// The next thing a line brought at this look, a datagram's bytes over `payload`;
    /// `None` once every line was asked.
    pub(super) fn next(&mut self, payload: &mut Vec<u8>, now: Instant) -> Option<(At, Heard)> {
        while let Some(line) = self.lines.get_mut(self.at) {
            let from = At::Web(line.number, line.ip);
            if line.request.is_none() && !line.ended {
                match line.frames.next(MOST + OVERHEAD, payload) {
                    Some(Said::Message) => return Some((from, Heard::Datagram)),
                    Some(Said::Pong) => return Some((from, Heard::Alive)),
                    Some(Said::Ping) => {
                        frame(&mut self.frame, PONG, payload);
                        line.send(&self.frame);
                        continue;
                    }
                    Some(Said::Close) => {
                        line.close(&mut self.frame);
                        return Some((from, Heard::Left));
                    }
                    Some(Said::Wrong) => line.close(&mut self.frame),
                    None => {}
                }
            }
            if line.ended || !std::mem::take(&mut line.unread) {
                self.at += 1;
                continue;
            }
            line.read(&mut self.bytes, now);
            if self.answer_request() {
                return Some((At::Web(self.lines[self.at].number, self.lines[self.at].ip), Heard::Opened));
            }
        }
        None
    }

    /// Ends the line it has come to.
    pub(super) fn end_line(&mut self) {
        if let Some(line) = self.lines.get_mut(self.at) {
            line.ended = true;
        }
    }

    /// Answers the request of the line it has come to, once it is whole: true when it is a
    /// WebSocket now. Every other answer ends the line.
    fn answer_request(&mut self) -> bool {
        let line = &self.lines[self.at];
        let Some(bytes) = &line.request else { return false };
        let asked = match read_request(bytes, self.header.as_deref()) {
            Some(asked) => asked,
            None if bytes.len() > MOST_REQUEST => Request::Refused("431 Request Header Fields Too Large"),
            None => return false,
        };
        let said = match asked {
            Request::Socket { accept, ip } => {
                let ip = ip.unwrap_or(line.ip);
                self.lines[self.at].ip = ip;
                // This one is counted among them.
                let theirs =
                    self.lines.iter().filter(|other| rate_key(other.ip) == rate_key(ip) && !other.ended);
                if theirs.count() <= self.most {
                    let line = &mut self.lines[self.at];
                    let whole = line.request.take().unwrap_or_default();
                    let end = whole.windows(4).position(|four| four == b"\r\n\r\n").map_or(0, |at| at + 4);
                    line.frames.more(&whole[end..]);
                    line.send(
                        format!(
                            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
                        )
                        .as_bytes(),
                    );
                    return !line.ended;
                }
                page("429 Too Many Requests", "this address has its most lines to the relay\n")
            }
            Request::Alive(said) => page("200 OK", said),
            Request::Refused(status) => page(status, ""),
        };
        let line = &mut self.lines[self.at];
        line.send(said.as_bytes());
        line.ended = true;
        false
    }

    /// Sends a datagram down a line: whether the system took it.
    pub(super) fn send(&mut self, number: u64, bytes: &[u8]) -> bool {
        let Ok(at) = self.lines.binary_search_by_key(&number, |line| line.number) else { return false };
        frame(&mut self.frame, BINARY, bytes);
        self.lines[at].send(&self.frame)
    }

    /// Pings the lines, and lets go of those that ended, went dead, or have had no player
    /// (`plays`) for a while.
    pub(super) fn timers(&mut self, now: Instant, plays: &dyn Fn(At) -> bool) {
        for line in &mut self.lines {
            if plays(At::Web(line.number, line.ip)) {
                line.used = now;
            }
            if now - line.used >= UNUSED || now.saturating_duration_since(line.heard) >= DEAD {
                match line.request {
                    Some(_) => line.ended = true,
                    None => line.close(&mut self.frame),
                }
            } else if line.request.is_none() && now - line.pinged >= PING_EVERY {
                line.pinged = now;
                frame(&mut self.frame, PING, &[]);
                line.send(&self.frame);
            }
        }
        self.lines.retain(|line| !line.ended);
    }
}

impl Line {
    /// Reads what came, `buffer`'s worth at most: the rest at the next look.
    fn read(&mut self, buffer: &mut [u8], now: Instant) {
        match self.stream.read(buffer) {
            Ok(0) => self.ended = true,
            Ok(n) => {
                self.heard = now;
                match &mut self.request {
                    Some(request) => request.extend_from_slice(&buffer[..n]),
                    None => self.frames.more(&buffer[..n]),
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(_) => self.ended = true,
        }
    }

    /// Sends bytes whole or not at all: whether the system took them. What it takes a part
    /// of is finished before anything else goes.
    fn send(&mut self, bytes: &[u8]) -> bool {
        if self.ended || !self.send_rest() {
            return false;
        }
        match self.stream.write(bytes) {
            Ok(n) => {
                self.unsent.extend_from_slice(&bytes[n..]);
                true
            }
            Err(error) => {
                self.ended = error.kind() != ErrorKind::WouldBlock;
                false
            }
        }
    }

    /// Sends the rest of a frame taken in part: whether none is left.
    fn send_rest(&mut self) -> bool {
        while !self.unsent.is_empty() && !self.ended {
            match self.stream.write(&self.unsent) {
                Ok(0) => self.ended = true,
                Ok(n) => {
                    self.unsent.drain(..n);
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return false,
                Err(_) => self.ended = true,
            }
        }
        !self.ended
    }

    /// Says that the line is closed, and ends it.
    fn close(&mut self, out: &mut Vec<u8>) {
        frame(out, CLOSE, &1000_u16.to_be_bytes());
        self.send(out);
        self.ended = true;
    }
}

/// What a browser, or a host's health check, asked of the port.
#[derive(Debug, PartialEq, Eq)]
enum Request {
    /// A WebSocket: the answer to its key, and the browser's address where a proxy names it.
    Socket { accept: String, ip: Option<IpAddr> },
    /// Whether the relay lives, and with which words it says so.
    Alive(&'static str),
    /// Neither: the status it is answered with.
    Refused(&'static str),
}

/// A request read, once its head is whole. `header` names the header a proxy writes the
/// browser's address in: the last address of it, which is the one the proxy itself added.
fn read_request(bytes: &[u8], header: Option<&str>) -> Option<Request> {
    let end = bytes.windows(4).position(|four| four == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&bytes[..end]);
    let mut lines = head.split("\r\n");
    let mut asked = lines.next().unwrap_or("").split(' ');
    let (method, path) = (asked.next().unwrap_or(""), asked.next().unwrap_or(""));
    let headers: Vec<(&str, &str)> = lines.filter_map(|line| line.split_once(':')).collect();
    let value = |name: &str| {
        headers
            .iter()
            .rev()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
    };
    let upgrade = value("Upgrade").is_some_and(|to| to.eq_ignore_ascii_case("websocket"));
    Some(match (method, value("Sec-WebSocket-Key")) {
        ("GET", Some(key)) if upgrade => {
            let ip = header.map(|name| {
                value(name).and_then(|named| named.rsplit(',').next()?.trim().parse::<IpAddr>().ok())
            });
            match ip {
                // It did not come through the proxy, which writes one.
                Some(None) => Request::Refused("400 Bad Request"),
                ip => Request::Socket { accept: accept_key(key), ip: ip.flatten() },
            }
        }
        ("GET", None) if path == "/" => Request::Alive("a Coldwave relay\n"),
        ("HEAD", None) if path == "/" => Request::Alive(""),
        ("GET" | "HEAD", _) => Request::Refused("404 Not Found"),
        _ => Request::Refused("405 Method Not Allowed"),
    })
}

/// A short answer, after which the connection closes.
fn page(status: &str, text: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_and_a_proxy_s_header_is_believed_only_when_it_is_named() {
        let asks = |more: &str| {
            format!(
                "GET /?x=1 HTTP/1.1\r\nHost: relay.example\r\nupgrade: WebSocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{more}\r\n"
            )
            .into_bytes()
        };
        let socket = |ip: Option<&str>| {
            let accept = "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=".to_owned();
            Some(Request::Socket { accept, ip: ip.map(|ip| ip.parse().unwrap()) })
        };
        let named = "X-Forwarded-For: 10.0.0.9, 203.0.113.7\r\n";
        assert_eq!(read_request(&asks(named), None), socket(None), "not named: not believed");
        assert_eq!(read_request(&asks(named), Some("x-forwarded-for")), socket(Some("203.0.113.7")));
        assert_eq!(
            read_request(&asks(""), Some("X-Forwarded-For")),
            Some(Request::Refused("400 Bad Request")),
            "past the proxy"
        );
        assert_eq!(read_request(&asks("")[..60], None), None, "not whole yet");
        let plain = |line: &str| read_request(format!("{line}\r\nHost: a\r\n\r\n").as_bytes(), None);
        assert_eq!(plain("GET / HTTP/1.1"), Some(Request::Alive("a Coldwave relay\n")));
        assert_eq!(plain("GET /admin HTTP/1.1"), Some(Request::Refused("404 Not Found")));
        assert_eq!(plain("POST / HTTP/1.1"), Some(Request::Refused("405 Method Not Allowed")));
    }
}
