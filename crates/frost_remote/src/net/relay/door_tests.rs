//! Players in browsers through the relay's door, with no browser: a "page" is a loopback UDP
//! socket whose datagrams a thread carries as a browser's WebSocket does, masked frames
//! down one TCP connection, which a test can cut and which is then opened again. (The real
//! page is `frost_cli`'s `tests/web/relay.rs`.)

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::client::{Pinned, Relayed};
use super::server::Relay;
use super::tests::{any, create, heard, input, settings, GAME, WAIT};
use super::wire::{self, Ask};

/// A browser's frame: its kind, its length, a mask and the bytes under it.
fn masked(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | kind];
    match payload.len() {
        n if n < 126 => out.push(0x80 | n as u8),
        n => {
            out.push(0x80 | 126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
    }
    let mask = [7_u8, 77, 177, 3];
    out.extend_from_slice(&mask);
    out.extend(payload.iter().enumerate().map(|(k, byte)| byte ^ mask[k % 4]));
    out
}

/// The first frame a relay sent, once it is whole: its kind and its payload, taken out.
fn unframed(came: &mut Vec<u8>) -> Option<(u8, Vec<u8>)> {
    let (kind, short) = (*came.first()? & 0x0f, usize::from(*came.get(1)?));
    let (head, length) = match short {
        126 => (4, usize::from(u16::from_be_bytes(came.get(2..4)?.try_into().ok()?))),
        short => (2, short),
    };
    let payload = came.get(head..head + length)?.to_vec();
    came.drain(..head + length);
    Some((kind, payload))
}

/// A WebSocket to `door`, opened as a browser opens one, with `more` header lines.
fn open(door: SocketAddr, more: &str) -> std::io::Result<TcpStream> {
    let mut stream = TcpStream::connect(door)?;
    stream.set_read_timeout(Some(WAIT))?;
    write!(
        stream,
        "GET / HTTP/1.1\r\nHost: relay\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n{more}\r\n"
    )?;
    // Its head byte by byte: a frame may be right behind it.
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte)?;
        head.push(byte[0]);
    }
    match head.starts_with(b"HTTP/1.1 101 ") {
        true => Ok(stream),
        false => Err(std::io::Error::other(String::from_utf8_lossy(&head).into_owned())),
    }
}

/// See the top of this file.
pub(super) struct Page {
    /// Where a client that plays through it sends.
    pub(super) address: SocketAddr,
    cut: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    carrying: Option<std::thread::JoinHandle<()>>,
}

impl Page {
    pub(super) fn open(door: SocketAddr) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.set_nonblocking(true).unwrap();
        let address = socket.local_addr().unwrap();
        let (cut, stop) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
        let (cutting, stopping) = (Arc::clone(&cut), Arc::clone(&stop));
        let carrying = std::thread::spawn(move || {
            let mut buffer = [0_u8; 4096];
            let mut client = None;
            let mut cuts = 0;
            while !stopping.load(Ordering::Relaxed) {
                let mut stream = open(door, "").unwrap();
                stream.set_nonblocking(true).unwrap();
                let mut came = Vec::new();
                'open: loop {
                    if stopping.load(Ordering::Relaxed) {
                        // The page is closed: its browser says so.
                        let _ = stream.write_all(&masked(8, &1001_u16.to_be_bytes()));
                        break;
                    }
                    if cutting.load(Ordering::Relaxed) > cuts {
                        cuts += 1;
                        // Gone with no word, as a network cuts it; opened again soon after.
                        std::thread::sleep(Duration::from_millis(300));
                        break;
                    }
                    while let Ok((n, from)) = socket.recv_from(&mut buffer) {
                        client = Some(from);
                        if stream.write_all(&masked(2, &buffer[..n])).is_err() {
                            break 'open;
                        }
                    }
                    match stream.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(n) => came.extend_from_slice(&buffer[..n]),
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                        Err(_) => break,
                    }
                    while let Some((kind, payload)) = unframed(&mut came) {
                        match (kind, client) {
                            (2, Some(client)) => {
                                let _ = socket.send_to(&payload, client);
                            }
                            (9, _) => {
                                let _ = stream.write_all(&masked(10, &payload));
                            }
                            _ => {}
                        }
                    }
                    std::thread::sleep(Duration::from_micros(300));
                }
            }
        });
        Self { address, cut, stop, carrying: Some(carrying) }
    }

    /// Cuts its connection, as a phone going from Wi-Fi to its carrier does.
    pub(super) fn cut(&self) {
        self.cut.fetch_add(1, Ordering::Relaxed);
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(carrying) = self.carrying.take() {
            let _ = carrying.join();
        }
    }
}

/// A relay with a door, on a thread, until it is stopped.
struct Doored {
    udp: SocketAddr,
    web: SocketAddr,
    public: [u8; 32],
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Relay>,
}

fn doored(more: &[(&str, String)]) -> Doored {
    let mut pairs = vec![("TOKENS", "open".to_owned()), ("WEB", "127.0.0.1:0".to_owned())];
    pairs.extend_from_slice(more);
    let mut relay = Relay::bind(settings(&pairs)).unwrap();
    let (udp, web) = (relay.address().unwrap(), relay.web_address().unwrap());
    let public = relay.settings.key.public();
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = Arc::clone(&stop);
    let thread = std::thread::spawn(move || {
        relay.run(&stopping);
        relay
    });
    Doored { udp, web, public, stop, thread }
}

impl Doored {
    fn connect(&self, at: SocketAddr, ask: Ask) -> Result<Relayed, crate::error::RemoteError> {
        let pinned = Pinned { relay: at, public: self.public, token: &[] };
        Relayed::connect(&pinned, "127.0.0.1:0", GAME, 1, 2, ask, WAIT)
    }

    fn stop(self) -> Relay {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.join().unwrap()
    }
}

#[test]
fn a_page_and_a_desktop_play_in_one_room_and_a_page_that_was_cut_comes_back_to_its_seat() {
    let relay = doored(&[]);
    let page = Page::open(relay.web);
    let mut host = relay.connect(page.address, create(2, 2, false)).unwrap();
    let mut desktop = relay.connect(relay.udp, Ask::Join { code: host.room.code }).unwrap();
    assert_eq!((host.seat, desktop.seat, desktop.session), (0, 1, host.session));
    input(&mut host, 1, 2, &[]);
    assert_eq!(
        heard(&mut desktop).0,
        [(0, 1, vec![1.0, 1.0, 2.0, 0.0])],
        "a browser's inputs at a desktop's"
    );

    page.cut();
    // What the page sends meanwhile is lost, and it sends again, as a session does.
    let until = Instant::now() + WAIT;
    let mut came = 0;
    while came < 4 && Instant::now() < until {
        input(&mut desktop, 1, 0, &[(0, came)]);
        std::thread::sleep(Duration::from_millis(5));
        input(&mut host, 3, 2, &[]);
        std::thread::sleep(Duration::from_millis(20));
        let (mut values, mut runs) = (Vec::new(), Vec::new());
        while let Some(bytes) = desktop.receive() {
            if wire::read_runs(&bytes, 2, &mut values, &mut runs).is_some() && !runs.is_empty() {
                came = runs[0].first + runs[0].steps as u64 - 1;
            }
        }
    }
    assert_eq!(came, 4, "it plays on from its seat");
    // And hears: the desktop's inputs come down the new line.
    input(&mut desktop, 1, 1, &[(0, 4)]);
    let until = Instant::now() + WAIT;
    loop {
        assert!(Instant::now() < until, "nothing came down the new line");
        if heard(&mut host).0.contains(&(1, 1, vec![1.0, 1.0])) {
            break;
        }
    }

    // Closed: its player left, at once.
    drop(page);
    std::thread::sleep(Duration::from_millis(100));
    let relay = relay.stop();
    assert_eq!((relay.sizes(), relay.counts.clients_made), ((1, 1), 2), "the desktop alone is left");
    assert_eq!((relay.counts.lines, relay.counts.came_back), (2, 1));
}

#[test]
fn a_health_check_is_answered_and_a_stranger_s_bytes_end_its_line_alone() {
    let relay = doored(&[]);
    let ask = |text: &[u8]| {
        let mut stream = TcpStream::connect(relay.web).unwrap();
        stream.set_read_timeout(Some(WAIT)).unwrap();
        stream.write_all(text).unwrap();
        let mut said = String::new();
        let _ = stream.read_to_string(&mut said);
        said
    };
    let alive = ask(b"GET / HTTP/1.1\r\nHost: relay\r\n\r\n");
    assert!(alive.starts_with("HTTP/1.1 200 OK\r\n") && alive.ends_with("a Coldwave relay\n"), "{alive}");
    assert!(ask(b"GET /rooms HTTP/1.1\r\n\r\n").starts_with("HTTP/1.1 404 "));
    assert!(ask(&[b'A'; 9000]).starts_with("HTTP/1.1 431 "));
    // A frame with no mask, which no browser sends: the line ends, and no one else's.
    let page = Page::open(relay.web);
    let mut wrong = open(relay.web, "").unwrap();
    wrong.write_all(&[0x82, 3, 1, 2, 3]).unwrap();
    let mut left = Vec::new();
    assert!(wrong.read_to_end(&mut left).is_ok() && left[0] == 0x88, "closed: {left:?}");
    relay.connect(page.address, any(2, 2)).unwrap();
    drop(page);
    relay.stop();
}

/// Behind a proxy every connection is the proxy's: the header it names a browser's address
/// in is what the limits of an address go by, and a line without it is not the proxy's.
#[test]
fn a_proxy_s_header_says_whose_line_it_is() {
    let limits = [("WEB_HEADER", "X-Real-IP".to_owned()), ("RATE_ADDRESS", "10,10,2".to_owned())];
    let relay = doored(&limits);
    let from = |ip: &str| open(relay.web, &format!("X-Real-IP: {ip}\r\n"));
    let first: Vec<_> = (0..4).map(|_| from("203.0.113.7").unwrap()).collect();
    let fifth = from("203.0.113.7").unwrap_err();
    assert!(fifth.to_string().starts_with("HTTP/1.1 429 "), "twice its clients: {fifth}");
    from("203.0.113.8").unwrap();
    assert!(open(relay.web, "").unwrap_err().to_string().starts_with("HTTP/1.1 400 "));
    drop(first);
    assert_eq!(relay.stop().counts.lines, 5);
}
