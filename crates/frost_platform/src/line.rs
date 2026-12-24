//! A line of datagrams to one host: what a game plays through a relay on, the same calls
//! on every platform. A desktop's and a phone's is a UDP socket. A page may open none, and
//! has a WebSocket instead with a datagram a message (`src/web.rs`, `web/seam.js`).
//!
//! Nothing here waits, and nothing is promised: what cannot go now is dropped, as a
//! network drops a datagram, and whoever sent it sends again.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::{Arc, OnceLock};

/// A line of datagrams to one host.
pub struct Line {
    /// The socket, once the host's name is known; or why there is none.
    socket: Arc<OnceLock<Result<UdpSocket, String>>>,
}

impl Line {
    /// A line to `host`, a name or an address: by UDP to its port `udp`, or, in a page, by
    /// the WebSocket at `web` (`wss://HOST`). A name is looked up on a thread of its own:
    /// until it is found the line sends nothing.
    pub fn open(host: &str, udp: u16, _web: &str) -> Self {
        let socket = Arc::new(OnceLock::new());
        if let Ok(ip) = host.trim_matches(['[', ']']).parse::<IpAddr>() {
            let _ = socket.set(to(SocketAddr::new(ip, udp)));
            return Self { socket };
        }
        let (found, name) = (Arc::clone(&socket), host.to_owned());
        let looking = std::thread::Builder::new().name("frost name".to_owned()).spawn(move || {
            let _ = found.set(match (name.as_str(), udp).to_socket_addrs() {
                // A relay listens on IPv4 unless it is told otherwise.
                Ok(all) => {
                    let all: Vec<SocketAddr> = all.collect();
                    match all.iter().find(|at| at.is_ipv4()).or(all.first()) {
                        Some(at) => to(*at),
                        None => Err(format!("{name} has no address")),
                    }
                }
                Err(error) => Err(format!("{name} could not be found: {error}")),
            });
        });
        if let Err(error) = looking {
            let _ = socket.set(Err(format!("{host} could not be looked up: {error}")));
        }
        Self { socket }
    }

    /// Sends a datagram: false when the line takes none now.
    pub fn send(&self, bytes: &[u8]) -> bool {
        matches!(self.socket.get(), Some(Ok(socket)) if socket.send(bytes).is_ok())
    }

    /// The next datagram that came, over `buffer`: its length, or `None` when none waits.
    pub fn receive(&self, buffer: &mut [u8]) -> Option<usize> {
        match self.socket.get() {
            Some(Ok(socket)) => socket.recv(buffer).ok(),
            _ => None,
        }
    }

    /// Opens the line anew: for one on which nothing has come for a while. A socket of
    /// datagrams has nothing to open.
    pub fn again(&self) {}

    /// Where this end of it is, when it can say: a page cannot.
    pub fn address(&self) -> Option<SocketAddr> {
        self.socket.get()?.as_ref().ok()?.local_addr().ok()
    }

    /// Why nothing can come over it, in words, when that is known.
    pub fn trouble(&self) -> Option<String> {
        self.socket.get()?.as_ref().err().cloned()
    }
}

/// Over a socket that is connected already.
impl From<UdpSocket> for Line {
    fn from(socket: UdpSocket) -> Self {
        let ready = socket.set_nonblocking(true).map(|()| socket);
        Self { socket: Arc::new(OnceLock::from(ready.map_err(|error| error.to_string()))) }
    }
}

/// A socket of its own port that sends to `at` and hears only from there.
fn to(at: SocketAddr) -> Result<UdpSocket, String> {
    let any = match at.ip() {
        ip if ip.is_loopback() => ip,
        IpAddr::V4(_) => IpAddr::from([0_u8; 4]),
        IpAddr::V6(_) => IpAddr::from([0_u8; 16]),
    };
    let made = UdpSocket::bind((any, 0)).and_then(|socket| {
        socket.connect(at)?;
        socket.set_nonblocking(true)?;
        Ok(socket)
    });
    made.map_err(|error| format!("no UDP socket to {at} could be had: {error}"))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// Waits for what a line, or its thread, does soon.
    fn soon<T>(mut done: impl FnMut() -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(done) = done() {
                return done;
            }
            assert!(Instant::now() < until, "it did not come");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_line_carries_datagrams_both_ways_by_address_and_by_name_and_never_waits() {
        let host = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = host.local_addr().unwrap().port();
        let mut buffer = [0; 64];
        for name in ["127.0.0.1", "localhost"] {
            let line = Line::open(name, port, "ws://not.used");
            assert_eq!(line.receive(&mut buffer), None, "{name}: nothing came, and it does not wait");
            soon(|| line.send(b"there?").then_some(()));
            let (n, from) = host.recv_from(&mut buffer).unwrap();
            assert_eq!(&buffer[..n], b"there?");
            host.send_to(b"here", from).unwrap();
            let n = soon(|| line.receive(&mut buffer));
            assert_eq!(&buffer[..n], b"here", "{name}");
            assert_eq!((line.address(), line.trouble()), (Some(from), None));
        }
    }

    #[test]
    fn a_name_no_one_has_is_said_and_sends_nothing() {
        let line = Line::open("no-such-host.invalid", 7777, "wss://no-such-host.invalid");
        let trouble = soon(|| line.trouble());
        assert!(trouble.starts_with("no-such-host.invalid could not be found: "), "{trouble}");
        assert!(!line.send(b"x"));
    }
}
