//! `Relayed`: the client's side of a relay, a kind of `Transport` (`net/transport.rs`).
//! One UDP socket to the relay, read without a thread of its own; every other player is a
//! seat behind it, and every datagram goes to the relay whatever address it is sent to.

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use x25519_dalek::{PublicKey, StaticSecret};

use super::secure::{exchange, seal_question, Connection};
use super::wire::{self, Ask, Asked, Code, Listed};
use crate::error::RemoteError;
use crate::net::transport::Address;
use crate::net::wire::{self as net_wire, Message, MOST};

/// A client of a relay, seated in a room.
pub(crate) struct Relayed {
    socket: UdpSocket,
    relay: SocketAddr,
    pub(crate) session: u32,
    pub(crate) seat: u8,
    pub(crate) players: u8,
    pub(crate) code: Code,
    connection: Connection,
    /// A datagram sealed, and one as it came.
    sealed: Vec<u8>,
    came: Vec<u8>,
}

/// What a relay answered to a first datagram.
enum Answer {
    Room(u32, u8, Code, u8),
    Rooms(Vec<Listed>),
}

/// Which relay, pinned by its public key (`frost relay --public-key`), and the connect
/// token the game's server gave (empty with an `open` relay).
pub(crate) struct Pinned<'a> {
    pub(crate) relay: SocketAddr,
    pub(crate) public: [u8; 32],
    pub(crate) token: &'a [u8],
}

fn bind(on: &str) -> Result<UdpSocket, RemoteError> {
    let socket = UdpSocket::bind(on).map_err(|error| {
        crate::net::refused("E0548", format!("no UDP socket could be had on {on}: {error}."))
    })?;
    socket
        .set_read_timeout(Some(Duration::from_millis(20)))
        .map_err(|error| crate::net::refused("E0548", format!("the socket on {on} cannot wait: {error}.")))?;
    Ok(socket)
}

/// Asks the relay: a key of this connection's own, the question sealed to the relay's
/// public key; the challenge, then the question again with its cookie, until it answers
/// or `wait` is over (`E0549`). Answers that do not open with this connection's keys are
/// not the relay's and are dropped.
fn ask(
    socket: &UdpSocket,
    pinned: &Pinned,
    asked: Asked,
    wait: Duration,
) -> Result<(Answer, Connection), RemoteError> {
    let mut secret = [0_u8; 32];
    frost_platform::random_bytes(&mut secret).map_err(|error| {
        crate::net::refused("E0548", format!("this machine gave no random bytes: {error}."))
    })?;
    let secret = StaticSecret::from(secret);
    let public = PublicKey::from(&secret).to_bytes();
    let relay = pinned.relay;
    let made = exchange(&secret, &pinned.public, &public, &pinned.public).ok_or_else(|| {
        crate::net::refused(
            "E0583",
            "the relay's public key is not one: check what the game pins.".to_owned(),
        )
    })?;
    let sealed = seal_question(&made.question, &wire::covered(&public), &wire::write_asked(&asked));
    if sealed.len() > MOST - 64 {
        return Err(crate::net::refused(
            "E0583",
            "the connect token is too long for a first datagram.".to_owned(),
        ));
    }
    let mut cookie = 0;
    let until = Instant::now() + wait;
    let (mut buffer, mut bytes) = ([0_u8; 2048], Vec::new());
    let mut sent = Instant::now() - Duration::from_secs(1);
    while Instant::now() < until {
        if sent.elapsed() >= Duration::from_millis(250) {
            let _ = socket.send_to(&wire::write_ask(cookie, &public, &sealed), relay);
            sent = Instant::now();
        }
        let Ok((n, from)) = socket.recv_from(&mut buffer) else { continue };
        if from != relay {
            continue;
        }
        if let Some(theirs) = wire::read_challenge(&buffer[..n]) {
            cookie = theirs;
            sent = Instant::now() - Duration::from_secs(1);
            continue;
        }
        if let Some(theirs) = net_wire::other_version(&buffer[..n]) {
            return Err(crate::net::refused("E0570", net_wire::version_problem(theirs)));
        }
        // The relay's answer: its random bytes make this connection's keys.
        let Some(connection) = made.open_answer(&buffer[..n], &mut bytes) else { continue };
        if let Some((session, seat, code, players)) = wire::read_room(&bytes) {
            return Ok((Answer::Room(session, seat, code, players), connection));
        } else if let Some(rooms) = wire::read_rooms(&bytes) {
            return Ok((Answer::Rooms(rooms), connection));
        } else if let Some(net_wire::Datagram { message: Message::Refuse { code, problem }, .. }) =
            net_wire::read(&bytes)
        {
            let code = ["E0541", "E0546", "E0584", "E0585", "E0588"]
                .into_iter()
                .find(|known| *known == code)
                .unwrap_or("E0584");
            return Err(crate::net::refused(code, format!("the relay refused: {problem}")));
        }
    }
    Err(crate::net::refused("E0549", format!("the relay at {relay} did not answer in {} s.", wait.as_secs())))
}

impl Relayed {
    /// Creates a room or joins one, from a socket on `on` (`127.0.0.1:0` for any port).
    /// `game` is `id@version`, `files` the hash of the game's files, `actions` how many
    /// actions a player's step has; a game the relay could not carry is refused here,
    /// before anything is sent (`E0588`).
    pub(crate) fn connect(
        pinned: &Pinned,
        on: &str,
        game: &str,
        files: u64,
        actions: u16,
        ask_for: Ask,
        wait: Duration,
    ) -> Result<Self, RemoteError> {
        if let Some(problem) = super::too_many_actions(actions) {
            return Err(crate::net::refused("E0588", problem));
        }
        let socket = bind(on)?;
        let asked =
            Asked { game: game.to_owned(), files, actions, ask: ask_for, token: pinned.token.to_vec() };
        match ask(&socket, pinned, asked, wait)? {
            (Answer::Room(session, seat, code, players), connection) => {
                socket.set_nonblocking(true).map_err(|error| {
                    crate::net::refused(
                        "E0548",
                        format!("the socket to the relay cannot be read without waiting: {error}."),
                    )
                })?;
                Ok(Self {
                    socket,
                    relay: pinned.relay,
                    session,
                    seat,
                    players,
                    code,
                    connection,
                    sealed: Vec::with_capacity(MOST + 32),
                    came: vec![0; 2048],
                })
            }
            (Answer::Rooms(_), _) => {
                Err(crate::net::refused("E0584", "the relay answered a list to a room asked.".to_owned()))
            }
        }
    }

    /// The listed rooms of a game that have a seat.
    pub(crate) fn list(pinned: &Pinned, game: &str, wait: Duration) -> Result<Vec<Listed>, RemoteError> {
        let socket = bind("127.0.0.1:0")?;
        let asked = Asked {
            game: game.to_owned(),
            files: 0,
            actions: 0,
            ask: Ask::List,
            token: pinned.token.to_vec(),
        };
        match ask(&socket, pinned, asked, wait)? {
            (Answer::Rooms(rooms), _) => Ok(rooms),
            (Answer::Room(..), _) => {
                Err(crate::net::refused("E0584", "the relay answered a room to a list asked.".to_owned()))
            }
        }
    }
}

/// Sent and read as they are: for `--check`, the tests and `scripts/netscale`, which
/// drive the relay's own messages. A session goes through [`Relayed::seated`].
impl Relayed {
    /// Its socket, the relay's address and the connection's keys: what a seat is made of.
    pub(crate) fn parts(self) -> (UdpSocket, SocketAddr, Connection) {
        (self.socket, self.relay, self.connection)
    }

    pub(crate) fn send(&mut self, _to: Address, bytes: &[u8]) {
        self.connection.sending.seal(bytes, &mut self.sealed);
        // A datagram the system will not take now is as good as lost: the next carries
        // the same inputs.
        let _ = self.socket.send_to(&self.sealed, self.relay);
    }
    pub(crate) fn receive(&mut self, buffer: &mut [u8]) -> Option<(usize, Address)> {
        let mut plain = Vec::new();
        loop {
            let (n, from) = self.socket.recv_from(&mut self.came).ok()?;
            if from != self.relay {
                continue;
            }
            std::mem::swap(&mut plain, &mut self.sealed);
            let opened = self.connection.receiving.open(&self.came[..n], &mut plain);
            std::mem::swap(&mut plain, &mut self.sealed);
            if opened.is_some() && self.sealed.len() <= buffer.len() {
                buffer[..self.sealed.len()].copy_from_slice(&self.sealed);
                return Some((self.sealed.len(), from));
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn address(&self) -> Option<Address> {
        self.socket.local_addr().ok()
    }
}

/// `frost relay --check`: two clients make and join a room, play 60 steps of inputs both
/// ways, compare a checksum and leave. One line a check, `ok` or what failed.
pub(crate) fn check(
    relay: SocketAddr,
    game: &str,
    settings: &super::Settings,
    say: &mut dyn FnMut(String),
) -> Result<(), RemoteError> {
    let wait = Duration::from_secs(3);
    let failed = |what: &str| crate::net::refused("E0549", format!("the relay at {relay} {what}."));
    // Tokens as the game's server would mint them, with these settings' key.
    let token = |room: Option<Code>| -> Vec<u8> {
        if !settings.tokens {
            return Vec::new();
        }
        let expires = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
            + 30;
        let minted =
            super::token::Token { expires, room, game: game.to_owned(), user: "frost relay --check".into() }
                .mint(&settings.key.token_key());
        super::token::Token::bytes_of(&minted).expect("hex")
    };
    let create = token(None);
    let pinned = Pinned { relay, public: settings.key.public(), token: &create };
    let mut host =
        Relayed::connect(&pinned, "127.0.0.1:0", game, 1, 1, Ask::Create { players: 2, listed: true }, wait)?;
    say(format!(
        "ok   created room {} (key {})",
        String::from_utf8_lossy(&host.code),
        settings.key.fingerprint()
    ));
    if !Relayed::list(&pinned, game, wait)?.iter().any(|room| room.code == host.code) {
        return Err(failed("did not list the room made"));
    }
    say("ok   listed it".to_owned());
    let join = token(Some(host.code));
    let joining = Pinned { token: &join, ..pinned };
    let mut guest =
        Relayed::connect(&joining, "127.0.0.1:0", game, 1, 1, Ask::Join { code: host.code }, wait)?;
    if (guest.seat, guest.players) != (1, 2) {
        return Err(failed("seated the second client wrongly"));
    }
    say(format!("ok   joined it as seat {} of {}", guest.seat, guest.players));
    let (mut out, mut values, mut runs, mut buffer) = (Vec::new(), Vec::new(), Vec::new(), [0_u8; 2048]);
    let mut has = [0_u64; 2];
    let until = Instant::now() + wait;
    while has.iter().any(|steps| *steps < 60) && Instant::now() < until {
        for (k, client) in [&mut host, &mut guest].into_iter().enumerate() {
            let inputs: Vec<f32> = (1..=60).map(|step| step as f32).collect();
            let acks = [(1 - k as u8, has[k])];
            let input = net_wire::Input {
                player: client.seat,
                first: 1,
                actions: 1,
                values: &inputs,
                acks: &acks,
                played: 60,
            };
            net_wire::write_input(&mut out, client.session, client.seat, &input);
            client.send(relay, &out);
        }
        std::thread::sleep(Duration::from_millis(5));
        for (k, client) in [&mut host, &mut guest].into_iter().enumerate() {
            while let Some((n, _)) = client.receive(&mut buffer) {
                if wire::read_runs(&buffer[..n], &mut values, &mut runs).is_some() {
                    for run in &runs {
                        let last = run.first + run.len as u64 - 1;
                        if run.first <= has[k] + 1 {
                            has[k] = has[k].max(last);
                        }
                    }
                }
            }
        }
    }
    if has != [60, 60] {
        return Err(failed(&format!("passed {} and {} of 60 steps each way", has[0], has[1])));
    }
    say("ok   60 steps of inputs went both ways".to_owned());
    for client in [&mut host, &mut guest] {
        let bytes = net_wire::write(
            client.session,
            client.seat,
            &Message::Sum { step: 60, sum: u64::from(client.seat) },
        );
        client.send(relay, &bytes);
    }
    let until = Instant::now() + wait;
    let mut named = None;
    while named.is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
        while let Some((n, _)) = host.receive(&mut buffer) {
            named = named.or(wire::read_differs(&buffer[..n]));
        }
    }
    match named {
        Some((60, 1)) => say("ok   two checksums that differ were named: step 60, player 1".to_owned()),
        _ => return Err(failed("did not name the step at which two checksums differ")),
    }
    for client in [&mut host, &mut guest] {
        let bytes = net_wire::write(client.session, client.seat, &Message::Bye { from: 61 });
        client.send(relay, &bytes);
    }
    say("ok   left".to_owned());
    Ok(())
}
