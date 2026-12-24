//! The client's side of a relay: a question asked until it is answered ([`Asking`]), and the
//! connection the answer makes ([`Relayed`]), over a line of datagrams of the platform's
//! (`frost_platform::Line`: UDP, or a page's WebSocket). Every other player is a seat
//! behind the relay. Nothing here waits or has a thread: a page has neither, so whoever
//! holds one of these asks it for what came.

#[cfg(feature = "relay")]
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use frost_platform::Line;
use x25519_dalek::{PublicKey, StaticSecret};

use super::secure::{exchange, seal_question, unhex, Connection, Exchange};
use super::wire::{self, Ask, Asked};
use crate::error::RemoteError;
use crate::net::refused;
use crate::net::transport::Room;
use crate::net::wire::{self as net_wire, Message, MOST};

/// How often a question is asked again until it is answered.
const ASK_EVERY: Duration = Duration::from_millis(250);

/// A relay as a game names it (`[net] relay` and `relay_key`): its host, and the public key
/// the game pins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Relay {
    host: String,
    port: Option<u16>,
    /// Whether a page reaches it by `wss:` (behind the host's certificate) or `ws:`.
    secure: bool,
    public: [u8; 32],
}

impl Relay {
    /// Reads an address, `wss://HOST` or `ws://HOST` with a port or none, or HOST:PORT, and
    /// a public key; else whether it is the key that is not one, and why.
    pub(crate) fn read(address: &str, key: &str) -> Result<Self, (bool, String)> {
        let not = || {
            (
                false,
                format!(
                    "\"{address}\" is not a relay's address: write wss://HOST, or wss://HOST:PORT where it is not at the usual port."
                ),
            )
        };
        let (secure, rest) = match (address.strip_prefix("wss://"), address.strip_prefix("ws://")) {
            (Some(rest), _) => (true, rest),
            (None, Some(rest)) => (false, rest),
            (None, None) if address.contains("://") => return Err(not()),
            (None, None) => (true, address),
        };
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        // An IPv6 address is in brackets, as in any address of the web.
        let (host, port) = match rest.rsplit_once(':') {
            Some((host, port)) if !port.ends_with(']') => (host, Some(port.parse().map_err(|_| not())?)),
            _ => (rest, None),
        };
        let bare = host.trim_matches(['[', ']']);
        let named = host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'));
        if host.is_empty() || !(named || bare.parse::<std::net::Ipv6Addr>().is_ok()) {
            return Err(not());
        }
        let public = unhex(key).and_then(|bytes| <[u8; 32]>::try_from(bytes).ok()).ok_or_else(|| {
            let why =
                "a relay's key is its public key, 64 hex digits, as `frost relay --public-key` prints it.";
            (true, why.to_owned())
        })?;
        Ok(Self { host: host.to_owned(), port, secure, public })
    }

    /// A line to it: a program's by UDP to the port given, or 7777, where a relay listens;
    /// a page's by WebSocket to the port given, or the usual one.
    fn line(&self) -> Line {
        let Self { host, port, secure, .. } = self;
        let scheme = if *secure { "wss" } else { "ws" };
        let at = port.map(|port| format!(":{port}")).unwrap_or_default();
        Line::open(host, port.unwrap_or(7777), &format!("{scheme}://{host}{at}"))
    }
}

/// A question to a relay, asked until it answers.
pub(crate) struct Asking {
    /// The seat's own, once there is one.
    line: Arc<Line>,
    made: Exchange,
    public: [u8; 32],
    sealed: Vec<u8>,
    cookie: u64,
    /// When it was asked last, and first.
    asked: Option<Instant>,
    since: Instant,
    /// Which relay, for words.
    whom: String,
    came: Vec<u8>,
    plain: Vec<u8>,
}

/// What a relay answered.
pub(crate) enum Answer {
    Room(Relayed),
    #[cfg(feature = "relay")]
    Rooms(Vec<super::wire::Listed>),
}

impl Asking {
    /// Asks a relay a game names: `game` is `id@version`, `files` the hash of the game's
    /// files, `actions` how many actions a player's step has. A game the relay could not
    /// carry is refused here, before anything is sent (`E0588`).
    pub(crate) fn relay(relay: &Relay, asked: &Asked) -> Result<Self, RemoteError> {
        Self::over(relay.line(), &relay.public, relay.host.clone(), asked)
    }

    fn over(line: Line, relay: &[u8; 32], whom: String, asked: &Asked) -> Result<Self, RemoteError> {
        if let Some(problem) = super::too_many_actions(asked.actions).filter(|_| asked.ask != Ask::List) {
            return Err(refused("E0588", problem));
        }
        // A key of this connection's own, and the question sealed to the relay's.
        let mut secret = [0_u8; 32];
        frost_platform::random_bytes(&mut secret)
            .map_err(|error| refused("E0548", format!("this machine gave no random bytes: {error}.")))?;
        let secret = StaticSecret::from(secret);
        let public = PublicKey::from(&secret).to_bytes();
        let made = exchange(&secret, relay, &public, relay).ok_or_else(|| {
            refused(
                "E0583",
                "the relay's public key is not one: check `[net] relay_key` against what `frost relay --public-key` prints.".to_owned(),
            )
        })?;
        let sealed = seal_question(&made.question, &wire::covered(&public), &wire::write_asked(asked));
        if sealed.len() > MOST - 64 {
            return Err(refused("E0583", "the connect token is too long for a first datagram.".to_owned()));
        }
        Ok(Self {
            line: Arc::new(line),
            made,
            public,
            sealed,
            cookie: 0,
            asked: None,
            since: Instant::now(),
            whom,
            came: vec![0; 2048],
            plain: Vec::new(),
        })
    }

    /// Asks again when it is time, and reads what came: the relay's answer once it is
    /// there, its refusal, or `E0549` when none came in `wait`. What does not open with
    /// this connection's keys is not the relay's and is dropped.
    pub(crate) fn poll(&mut self, wait: Duration) -> Result<Option<Answer>, RemoteError> {
        if self.asked.is_none_or(|asked| asked.elapsed() >= ASK_EVERY)
            && self.line.send(&wire::write_ask(self.cookie, &self.public, &self.sealed))
        {
            self.asked = Some(Instant::now());
        }
        while let Some(n) = self.line.receive(&mut self.came) {
            let bytes = &self.came[..n];
            if let Some(cookie) = wire::read_challenge(bytes) {
                self.cookie = cookie;
                self.line.send(&wire::write_ask(self.cookie, &self.public, &self.sealed));
                self.asked = Some(Instant::now());
                continue;
            }
            if let Some(theirs) = net_wire::other_version(bytes) {
                return Err(refused("E0570", net_wire::version_problem(theirs)));
            }
            // The relay's answer: its random bytes make this connection's keys.
            let Some(connection) = self.made.open_answer(bytes, &mut self.plain) else { continue };
            if let Some((session, seat, room)) = wire::read_room(&self.plain) {
                let line = Arc::clone(&self.line);
                return Ok(Some(Answer::Room(Relayed { line, session, seat, room, connection })));
            }
            #[cfg(feature = "relay")]
            if let Some(rooms) = wire::read_rooms(&self.plain) {
                return Ok(Some(Answer::Rooms(rooms)));
            }
            if let Some(net_wire::Datagram { message: Message::Refuse { code, problem }, .. }) =
                net_wire::read(&self.plain)
            {
                let code = ["E0541", "E0546", "E0584", "E0585", "E0588"]
                    .into_iter()
                    .find(|known| *known == code)
                    .unwrap_or("E0584");
                return Err(refused(code, format!("the relay refused: {problem}")));
            }
        }
        if self.since.elapsed() < wait {
            return Ok(None);
        }
        let because = self.line.trouble().map_or_else(
            || "check that it runs, that `[net] relay` is its address and `relay_key` its public key, and that this machine is on the network".to_owned(),
            |trouble| trouble.to_string(),
        );
        Err(refused(
            "E0549",
            format!("the relay at {} did not answer in {} s: {because}.", self.whom, wait.as_secs()),
        ))
    }

    /// Asks and waits for the answer, for at most `wait`: for a program that does nothing
    /// else meanwhile.
    pub(crate) fn wait(mut self, wait: Duration) -> Result<Answer, RemoteError> {
        loop {
            if let Some(answer) = self.poll(wait)? {
                return Ok(answer);
            }
            std::thread::sleep(Duration::from_micros(500));
        }
    }
}

/// A client of a relay, seated in a room.
pub(crate) struct Relayed {
    pub(crate) line: Arc<Line>,
    pub(crate) session: u32,
    pub(crate) seat: u8,
    pub(crate) room: Room,
    pub(crate) connection: Connection,
}

/// A relay at an address, pinned by its public key, with the connect token the game's server
/// gave (empty with an `open` relay): for `--check`, the tests and `scripts/netscale`.
#[cfg(feature = "relay")]
pub(crate) struct Pinned<'a> {
    pub(crate) relay: SocketAddr,
    pub(crate) public: [u8; 32],
    pub(crate) token: &'a [u8],
}

#[cfg(feature = "relay")]
impl Pinned<'_> {
    /// Asks it from a socket on `on` (`127.0.0.1:0` for any port), and waits for the answer.
    fn ask(&self, on: &str, asked: &Asked, wait: Duration) -> Result<Answer, RemoteError> {
        let line = UdpSocket::bind(on)
            .and_then(|socket| socket.connect(self.relay).map(|()| Line::from(socket)))
            .map_err(|error| refused("E0548", format!("no UDP socket could be had on {on}: {error}.")))?;
        Asking::over(line, &self.public, self.relay.to_string(), asked)?.wait(wait)
    }
}

#[cfg(feature = "relay")]
impl Relayed {
    /// Creates a room or joins one, from a socket on `on`.
    pub(crate) fn connect(
        pinned: &Pinned,
        on: &str,
        game: &str,
        files: u64,
        actions: u16,
        ask: Ask,
        wait: Duration,
    ) -> Result<Self, RemoteError> {
        let asked =
            Asked { game: game.to_owned(), files, actions, motions: 0, ask, token: pinned.token.to_vec() };
        match pinned.ask(on, &asked, wait)? {
            Answer::Room(relayed) => Ok(relayed),
            Answer::Rooms(_) => {
                Err(refused("E0584", "the relay answered a list to a room asked.".to_owned()))
            }
        }
    }

    /// The listed rooms of a game that have a seat.
    pub(crate) fn list(
        pinned: &Pinned,
        game: &str,
        wait: Duration,
    ) -> Result<Vec<super::wire::Listed>, RemoteError> {
        let token = pinned.token.to_vec();
        let asked = Asked { game: game.to_owned(), files: 0, actions: 0, motions: 0, ask: Ask::List, token };
        match pinned.ask("127.0.0.1:0", &asked, wait)? {
            Answer::Rooms(rooms) => Ok(rooms),
            Answer::Room(_) => Err(refused("E0584", "the relay answered a room to a list asked.".to_owned())),
        }
    }

    /// Sends one of the relay's own messages, sealed: for `--check`, the tests and
    /// `scripts/netscale`. A session's go through [`Relayed::seated`].
    pub(crate) fn send(&mut self, bytes: &[u8]) {
        let mut sealed = Vec::with_capacity(MOST + 32);
        self.connection.sending.seal(bytes, &mut sealed);
        self.line.send(&sealed);
    }

    /// The next message that came, opened.
    pub(crate) fn receive(&mut self) -> Option<Vec<u8>> {
        let (mut came, mut plain) = ([0; 2048], Vec::new());
        loop {
            let n = self.line.receive(&mut came)?;
            if self.connection.receiving.open(&came[..n], &mut plain).is_some() {
                return Some(plain);
            }
        }
    }
}

/// `frost relay --check`: two clients make and join a room, play 60 steps of inputs both
/// ways, compare a checksum and leave. One line a check, `ok` or what failed.
#[cfg(feature = "relay")]
pub(crate) fn check(
    relay: SocketAddr,
    game: &str,
    settings: &super::settings::Settings,
    say: &mut dyn FnMut(String),
) -> Result<(), RemoteError> {
    use super::token::Token;
    let wait = Duration::from_secs(3);
    let failed = |what: &str| refused("E0549", format!("the relay at {relay} {what}."));
    // A token as the game's server would sign one, with these settings' key: of no room, so
    // that it makes one, lists it and joins it.
    let mut token = Vec::new();
    if settings.tokens {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let user = "frost relay --check".to_owned();
        let signed = Token { expires: now + 30, room: None, game: game.to_owned(), user, owned: Vec::new() }
            .mint(&settings.key.token_key());
        token = Token::bytes_of(&signed).expect("hex");
    }
    let pinned = Pinned { relay, public: settings.key.public(), token: &token };
    let create = Ask::Create { players: 2, begin_with: 2, late_ms: 1000, listed: true };
    let mut host = Relayed::connect(&pinned, "127.0.0.1:0", game, 1, 1, create, wait)?;
    let code = host.room.code;
    say(format!("ok   created room {} (key {})", String::from_utf8_lossy(&code), settings.key.fingerprint()));
    if !Relayed::list(&pinned, game, wait)?.iter().any(|room| room.code == code) {
        return Err(failed("did not list the room made"));
    }
    say("ok   listed it".to_owned());
    let mut guest = Relayed::connect(&pinned, "127.0.0.1:0", game, 1, 1, Ask::Join { code }, wait)?;
    if (guest.seat, guest.room.players) != (1, 2) {
        return Err(failed("seated the second client wrongly"));
    }
    say(format!("ok   joined it as seat {} of {}", guest.seat, guest.room.players));
    let (mut out, mut values, mut runs) = (Vec::new(), Vec::new(), Vec::new());
    // How far each holds both seats' inputs, as the relay ruled them.
    let mut has = [[0_u64; 2]; 2];
    let until = Instant::now() + wait;
    while has.iter().flatten().any(|steps| *steps < 60) && Instant::now() < until {
        for (k, client) in [&mut host, &mut guest].into_iter().enumerate() {
            let inputs: Vec<f32> = (1..=60).map(|step| step as f32).collect();
            let acks = [(0, has[k][0]), (1, has[k][1])];
            let input = net_wire::Input {
                player: client.seat,
                first: 1,
                actions: 1,
                values: &inputs,
                acks: &acks,
                played: 60,
            };
            net_wire::write_input(&mut out, client.session, client.seat, &input);
            client.send(&out);
        }
        std::thread::sleep(Duration::from_millis(5));
        for (k, client) in [&mut host, &mut guest].into_iter().enumerate() {
            while let Some(bytes) = client.receive() {
                if wire::read_runs(&bytes, 1, &mut values, &mut runs).is_some() {
                    for run in &runs {
                        let held = &mut has[k][usize::from(run.player).min(1)];
                        if run.first <= *held + 1 {
                            *held = (*held).max(run.first + run.steps as u64 - 1);
                        }
                    }
                }
            }
        }
    }
    if has != [[60, 60]; 2] {
        return Err(failed(&format!("passed {} and {} of 60 steps each way", has[0][1], has[1][0])));
    }
    say("ok   60 steps of inputs went both ways".to_owned());
    for client in [&mut host, &mut guest] {
        let bytes = net_wire::write(
            client.session,
            client.seat,
            &Message::Sum { step: 60, sum: u64::from(client.seat) },
        );
        client.send(&bytes);
    }
    let until = Instant::now() + wait;
    let mut named = None;
    while named.is_none() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
        while let Some(bytes) = host.receive() {
            named = named.or(wire::read_differs(&bytes));
        }
    }
    match named {
        Some((60, 1)) => say("ok   two checksums that differ were named: step 60, player 1".to_owned()),
        _ => return Err(failed("did not name the step at which two checksums differ")),
    }
    for client in [&mut host, &mut guest] {
        let bytes = net_wire::write(client.session, client.seat, &Message::Bye { from: 61 });
        client.send(&bytes);
    }
    say("ok   left".to_owned());
    Ok(())
}

#[cfg(test)]
#[test]
fn a_relay_is_read_from_its_address_and_key_and_refused_in_words() {
    let key = "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c4b5a69788796a5b4c3d2e1f0";
    let read = |address: &str| Relay::read(address, key).map(|relay| (relay.host, relay.port, relay.secure));
    let of = |host: &str, port, secure| Ok((host.to_owned(), port, secure));
    assert_eq!(read("wss://relay.example.com"), of("relay.example.com", None, true));
    assert_eq!(read("wss://relay.example.com:8443/"), of("relay.example.com", Some(8443), true));
    assert_eq!(read("ws://127.0.0.1:7777"), of("127.0.0.1", Some(7777), false));
    assert_eq!(read("192.0.2.4:7777"), of("192.0.2.4", Some(7777), true));
    assert_eq!(read("wss://[2001:db8::1]:7000"), of("[2001:db8::1]", Some(7000), true));
    assert_eq!(read("wss://[2001:db8::1]"), of("[2001:db8::1]", None, true));
    for wrong in ["", "wss://", "https://relay.example.com", "wss://a.b/path", "wss://a b", "a:b"] {
        let (of_key, error) = read(wrong).unwrap_err();
        assert!(!of_key && error.contains("write wss://HOST"), "{wrong}: {error}");
    }
    let (of_key, error) = Relay::read("wss://a.b", "12").unwrap_err();
    assert!(of_key && error.contains("64 hex digits"), "{error}");
}
