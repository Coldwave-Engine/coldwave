//! A game's own menu asking to host or join (`net.host`, `net.join`, `net.cancel`): the
//! requests are the scripts' output, done here by the program that plays the game after
//! its steps ([`Session::net_answer`]); a test or a replay never calls it, so a menu that
//! hosts still replays. Until every player is in, the game is local: its menu runs on
//! each machine alone, and `net.state` tells it where it stands. Once they are, every peer
//! loads the game again from its files at the `[net] start` scene, step 0, from the saves
//! the game declares (not a player's own), and plays it with the others: the same world
//! everywhere by construction, whatever each menu did.

use std::net::{SocketAddr, SocketAddrV4};
use std::time::{Duration, Instant};

use frost_core::{NetPhase, NetRequest, NetState};

use super::link::{refusal, Condition, Link};
use super::peer::{playable, Hands, Net, Peer};
use super::refused;
#[cfg(feature = "relayed")]
use super::relay;
use super::wire::{self, Message};
use crate::error::RemoteError;
use crate::project::Netted;
use crate::session::Session;

/// The code of a request from a game the network cannot play: no `[net]` table.
pub(crate) const UNNETTED: &str = "E0565";
/// How long a joiner waits for the host before it gives up, in a menu.
const JOIN_WAIT: Duration = Duration::from_secs(60);
/// How long a menu waits for a relay to answer.
#[cfg(feature = "relayed")]
const RELAY_WAIT: Duration = Duration::from_secs(10);
/// How often a joiner asks again.
const ASK_EVERY: Duration = Duration::from_millis(100);

thread_local! {
    /// The room this machine is invited to, until its game asks for one ([`invite`]).
    #[allow(clippy::missing_const_for_thread_local)] // They are: clippy 1.99 flags them in a browser's build.
    static INVITED: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The connect token this machine's page brought, and whether a relay was given it.
    #[cfg(all(feature = "relayed", feature = "page"))]
    #[allow(clippy::missing_const_for_thread_local)]
    static TOKEN: std::cell::RefCell<(Vec<u8>, bool)> = const { std::cell::RefCell::new((Vec::new(), true)) };
}

/// Keeps the connect token this machine's page brought: a relay asked for a seat is given it.
#[cfg(all(feature = "relayed", feature = "page"))]
pub(crate) fn bring_token(token: &[u8]) {
    TOKEN.set((token.to_vec(), false));
}

/// The token to ask the project's relay with, empty for none.
#[cfg(feature = "relayed")]
pub(super) fn token_brought() -> Vec<u8> {
    #[cfg(feature = "page")]
    return TOKEN.with_borrow_mut(|(token, given)| {
        *given = true;
        token.clone()
    });
    #[cfg(not(feature = "page"))]
    Vec::new()
}

/// Invites this machine to a room, by its code: what `net.state().invited` says until the
/// game asks to host or join. Said before the game is loaded, whose first `on_scene` may
/// ask already. A page's address gives it (`#CODE`), and what is no room's code is no
/// invitation.
#[cfg(feature = "relayed")]
pub fn invite(code: &str) {
    INVITED.set(relay::code(code));
}

/// The room this machine is invited to.
pub(crate) fn invited() -> Option<String> {
    INVITED.with_borrow(Clone::clone)
}

/// What a session keeps of its menu's asking: see the top of this file.
#[derive(Default)]
pub(crate) struct Menu {
    /// A relay asked for a seat that has not answered yet, and whether for a room of this
    /// machine's own.
    #[cfg(feature = "relayed")]
    asking: Option<(relay::Asking, bool)>,
    /// The room the page's address says.
    shown: Option<String>,
    /// The last request that could not be done: its code and why.
    pub(crate) refused: Option<(String, String)>,
    /// The last one printed.
    told: Option<String>,
    /// How the link of each session opened from now on is made worse, for a test.
    pub(crate) condition: Option<Condition>,
    /// When the joining under way began.
    since: Option<Instant>,
    /// Where the player keeps the seat it was given (the host's address and the seat's
    /// token), to come back to it after a crash; and whether this session's is kept.
    seat_file: Option<std::path::PathBuf>,
    seat_kept: bool,
}

/// The seat kept in `file`: the host's address and the seat's token.
fn kept_seat(file: &std::path::Path) -> Option<(String, u64)> {
    let text = std::fs::read_to_string(file).ok()?;
    let value = |key: &str| {
        text.lines().find_map(|line| {
            line.strip_prefix(key)?.trim().strip_prefix('=').map(str::trim).map(str::to_owned)
        })
    };
    let address = value("address")?.trim_matches('"').to_owned();
    Some((address, value("token")?.parse().ok()?))
}

impl Net {
    /// A joiner's side of a session, asking the host at `address` to be let in: it is
    /// in once [`Net::welcome`] says so.
    pub(crate) fn asking(session: &Session, address: SocketAddr, plan: Netted) -> Result<Self, RemoteError> {
        playable(session)?;
        let link = Link::bind("127.0.0.1:0")?;
        let mut net = Self::new(link, session, plan, false);
        net.joining = Some((address, Instant::now() - ASK_EVERY));
        Ok(net)
    }

    /// Asks the host again when it is time, and reads its answer: true once this peer is
    /// let in (at once on the host), `E0541` or `E0546` when it is refused.
    pub(crate) fn welcome(&mut self) -> Result<bool, RemoteError> {
        let Some((address, asked)) = self.joining else { return Ok(true) };
        if asked.elapsed() >= ASK_EVERY {
            let hello = Message::Hello {
                files: self.files,
                engine: env!("CARGO_PKG_VERSION").to_owned(),
                token: self.token,
            };
            self.link.send(address, wire::write(0, 255, &hello));
            self.joining = Some((address, Instant::now()));
        }
        self.link.flush();
        let mut buffer = [0_u8; 2048];
        while let Some((n, from)) = self.link.receive(&mut buffer) {
            let Some(datagram) = wire::read(&buffer[..n]) else {
                // The host speaks another version: no answer of its would ever be read.
                if let Some(theirs) = wire::other_version(&buffer[..n]).filter(|_| from == address) {
                    return Err(refused("E0570", wire::version_problem(theirs)));
                }
                continue;
            };
            match datagram.message {
                Message::Welcome { peer, players, peers, token } => {
                    self.token = token;
                    self.session = datagram.session;
                    self.me = peer;
                    self.players = players;
                    self.peers = peers
                        .into_iter()
                        .filter(|(number, _)| *number != peer)
                        .map(|(number, at)| {
                            Peer::new(number, if number == 0 { from } else { SocketAddr::V4(at) })
                        })
                        .collect();
                    let mut answering = self.link.answering();
                    answering.session = self.session;
                    answering.known = self.peers.iter().map(|peer| peer.address).collect();
                    drop(answering);
                    self.joining = None;
                    return Ok(true);
                }
                Message::Seat { peer, players, step, bytes, chunks, peers, token } => {
                    self.token = token;
                    self.seated(datagram.session, from, (peer, players), (step, bytes, chunks), peers);
                    return Ok(true);
                }
                Message::Refuse { code, problem } => {
                    let code = match code.as_str() {
                        "E0541" => "E0541",
                        "E0546" => "E0546",
                        "E0568" => "E0568",
                        "E0569" => "E0569",
                        "E0570" => "E0570",
                        _ => "E0544",
                    };
                    return Err(refused(code, problem));
                }
                _ => {}
            }
        }
        Ok(false)
    }
}

impl Net {
    /// A peer asks to join: the host takes it while a player is free and the game has not
    /// begun, and refuses other files (`E0541`) and a game under way (`E0546`).
    pub(super) fn hello(&mut self, session: &Session, from: SocketAddr, files: u64, token: u64) {
        if !self.host {
            return;
        }
        let refuse = |net: &mut Self, code: &str, problem: String| {
            let message = Message::Refuse { code: code.to_owned(), problem };
            net.link.send(from, wire::write(net.session, 0, &message));
        };
        if files != self.files {
            return refuse(self, "E0541", refusal::OTHER_FILES.to_owned());
        }
        if !self.peers.iter().any(|peer| peer.address == from) {
            if self.rollback.is_some() {
                return self.late_hello(session, from, token);
            }
            if self.full() {
                return refuse(self, "E0546", refusal::BEGUN.to_owned());
            }
            let number = self.peers.len() as u8 + 1;
            self.peers.push(Peer::new(number, from));
            if let Some(token) = self.tokens.get_mut(usize::from(number)) {
                *token = super::join::draw();
            }
            self.link.answering().known.push(from);
        }
        if self.full() {
            // No one more before the game begins; once it has, an open seat takes a joiner.
            if self.rollback.is_none() {
                self.link.answering().closed = true;
            }
            let host = SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 0);
            let mut everyone = vec![(0, host)];
            everyone.extend(self.peers.iter().filter_map(|peer| match peer.address {
                SocketAddr::V4(at) => Some((peer.number, at)),
                SocketAddr::V6(_) => None,
            }));
            for peer in &self.peers {
                let token = self.tokens.get(usize::from(peer.number)).copied().unwrap_or(0);
                let message = Message::Welcome {
                    peer: peer.number,
                    players: self.players,
                    peers: everyone.clone(),
                    token,
                };
                self.link.send(peer.address, wire::write(self.session, 0, &message));
            }
            self.link.flush();
        }
    }
}

/// A refusal as `net.state` gives it: its code and its words.
fn said(error: &RemoteError) -> (String, String) {
    let words = match error {
        RemoteError::Net { problem, .. } => problem.clone(),
        other => other.to_string(),
    };
    (error.code().to_owned(), words)
}

impl Session {
    /// Where this machine stands with the network, as `net.state` tells a script: what a
    /// menu draws. The same words as the window's title.
    pub fn net_state(&self) -> NetState {
        let mut state = NetState {
            phase: NetPhase::Off,
            players: self.game.players,
            refused: self.net_menu.refused.clone(),
            window: if self.game.netted { self.game.net.window as u8 } else { 0 },
            ..NetState::default()
        };
        if !self.game.netted {
            return state;
        }
        state.invited = invited();
        let Some(net) = &self.net else {
            state.phase = NetPhase::Alone;
            #[cfg(feature = "relayed")]
            if let Some((_, own)) = self.net_menu.asking {
                state.phase = if own { NetPhase::Hosting } else { NetPhase::Joining };
                state.words = Some("asking the relay for a seat".to_owned());
            }
            return state;
        };
        state.words = net.words();
        state.room = net.link.room().map(|(room, _)| room.code());
        if net.rollback.is_some() {
            state.phase = NetPhase::Playing;
            state.player = Some(net.me);
            state.joined = net.players;
            // The host's address stays the one to give: a game begun with seats open takes
            // late joiners.
            state.address = net.host.then(|| net.reached_at()).flatten();
            return state;
        }
        match (net.host, net.joining) {
            (true, _) => {
                state.phase = NetPhase::Hosting;
                state.player = Some(0);
                state.joined = (net.joined() + 1) as u8;
                state.address = net.reached_at();
            }
            (false, asking) => {
                state.phase = NetPhase::Joining;
                state.address = asking.map(|(at, _)| at.to_string());
                if asking.is_none() {
                    state.player = Some(net.me);
                    state.joined = match state.room {
                        Some(_) => (net.joined() + 1) as u8,
                        None => net.players,
                    };
                }
            }
        }
        state
    }

    /// The last request that could not be done, code and words, unless it was told before:
    /// what a window, or a page's console, prints whatever the game's script makes of it.
    pub(crate) fn net_refused_anew(&mut self) -> Option<&str> {
        let (code, words) = self.net_menu.refused.as_ref()?;
        let said = Some(format!("{code}: {words}"));
        if self.net_menu.told == said {
            return None;
        }
        self.net_menu.told = said;
        self.net_menu.told.as_deref()
    }

    /// Does what the scripts asked of the network since the last call, moves a session
    /// that waits for its players on, and tells the scripts where they stand: what the
    /// program that plays the game calls after its steps while the game is local. A
    /// request that cannot be done is not an error here: `net.state` says it (`refused`).
    /// Answers true once the game plays with peers: every player is in, and the game was
    /// loaded again at `[net] start`, step 0.
    pub fn net_answer(&mut self, hands: Hands) -> Result<bool, RemoteError> {
        for request in std::mem::take(&mut self.game.net_asked) {
            if let Err(error) = self.net_request(request) {
                self.net_menu.refused = Some(said(&error));
            }
        }
        #[cfg(feature = "relayed")]
        if let Err(error) = self.net_asked() {
            self.net_menu.asking = None;
            self.net_menu.refused = Some(said(&error));
        }
        if let Some(mut net) = self.net.take() {
            let waited = match net.rollback.is_none() {
                true => self.net_wait(&mut net, hands),
                false => Ok(()),
            };
            match waited {
                Ok(()) => {
                    self.keep_seat(&net);
                    self.net = Some(net);
                }
                Err(error) => {
                    self.net_menu.refused = Some(said(&error));
                    self.net_menu.since = None;
                }
            }
        }
        let state = self.net_state();
        self.game.scripts.set_net(&state);
        if state.room != self.net_menu.shown {
            frost_platform::show_room(state.room.as_deref());
            self.net_menu.shown = state.room;
        }
        Ok(state.phase == NetPhase::Playing)
    }

    /// Whether the relay asked answered: a seat is a session that waits for its players.
    #[cfg(feature = "relayed")]
    fn net_asked(&mut self) -> Result<(), RemoteError> {
        let Some((asking, _)) = &mut self.net_menu.asking else { return Ok(()) };
        if let Some(relay::Answer::Room(relayed)) = asking.poll(RELAY_WAIT)? {
            self.net_menu.asking = None;
            #[allow(unused_mut)]
            let mut net = self.net_seated(relayed)?;
            // One the page brought while the relay was asked.
            #[cfg(feature = "page")]
            if TOKEN.with_borrow(|(_, given)| !given) {
                net.says(relay::wire::TOKEN, token_brought())?;
            }
            self.net_from_menu(net);
        }
        Ok(())
    }

    /// Asks the project's relay for the seat a request wants, when it names one and the
    /// request no machine's address: true when it was asked.
    #[cfg(feature = "relayed")]
    fn net_asks_relay(&mut self, request: &NetRequest) -> Result<bool, RemoteError> {
        let (own, seat) = match request {
            _ if self.game.net_relay.is_none() => return Ok(false),
            NetRequest::Host { address: None } => (true, relay::Seat::Room),
            NetRequest::Join { address: None } => (false, relay::Seat::Any),
            NetRequest::Join { address: Some(code) } if !code.contains(':') => (false, relay::Seat::In(code)),
            _ => return Ok(false),
        };
        self.net_menu.asking = Some((self.net_ask(seat, None)?, own));
        self.net_menu.refused = None;
        Ok(true)
    }

    /// Where this player keeps the seat it is given in a game its menu joins, so that,
    /// started again after a crash, its menu's `net.join()` to the same host takes it back.
    pub fn net_keep_seat(&mut self, file: Option<std::path::PathBuf>) {
        self.net_menu.seat_file = file;
    }

    /// Keeps the seat a joiner was let into, once.
    fn keep_seat(&mut self, net: &Net) {
        let Some(file) = self.net_menu.seat_file.as_ref().filter(|_| !net.host && !self.net_menu.seat_kept)
        else {
            return;
        };
        let Some(host) = net
            .peers
            .iter()
            .find(|peer| peer.number == 0)
            .filter(|_| net.joining.is_none() && net.token != 0)
        else {
            return;
        };
        self.net_menu.seat_kept = true;
        // The host's address, the seat and its token: nothing else of this machine or its user.
        let text = format!("address = \"{}\"\nseat = {}\ntoken = {}\n", host.address, net.me, net.token);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::write(file, text);
    }

    /// One request of the scripts'.
    fn net_request(&mut self, request: NetRequest) -> Result<(), RemoteError> {
        if request == NetRequest::Cancel {
            // A session that has begun is left with a goodbye; one that waits just closes.
            self.net_leave();
            #[cfg(feature = "relayed")]
            {
                self.net_menu.asking = None;
            }
            self.net_menu.since = None;
            self.net_menu.refused = None;
            return Ok(());
        }
        INVITED.set(None);
        if !self.game.netted {
            return Err(refused(
                UNNETTED,
                "the game has no `[net]` table, so it is not played over a network: add one to the project file (`[net]` with nothing under it takes the defaults).".to_owned(),
            ));
        }
        #[cfg(feature = "relayed")]
        let asking = self.net_menu.asking.is_some();
        #[cfg(not(feature = "relayed"))]
        let asking = false;
        if asking || self.net.is_some() {
            let what = if matches!(request, NetRequest::Host { .. }) { "host" } else { "join" };
            return Err(refused(
                "E0544",
                format!("a session is open already, so this machine cannot {what} another: `net.cancel()` it first."),
            ));
        }
        #[cfg(feature = "relayed")]
        if self.net_asks_relay(&request)? {
            return Ok(());
        }
        let mut net = match request {
            NetRequest::Host { address } => {
                let address = address.or_else(|| self.game.net_address.clone());
                Net::host(self, address.as_deref().unwrap_or("127.0.0.1:0"), self.game.net)?
            }
            NetRequest::Join { address } => {
                let given = address.or_else(|| self.game.net_address.clone()).ok_or_else(|| {
                    refused(
                        "E0548",
                        "`net.join` was given no address and the project has no `[net] address` and no `[net] relay`: give the host's address, IP:PORT, or name a relay, where players meet by a room's code.".to_owned(),
                    )
                })?;
                let at = given.parse().map_err(|_| {
                    refused(
                        "E0548",
                        format!("\"{given}\" is not an address: write IP:PORT, as the host shows it. A room's code needs the project's `[net] relay`."),
                    )
                })?;
                self.net_menu.since = Some(Instant::now());
                Net::asking(self, at, self.game.net)?
            }
            NetRequest::Cancel => unreachable!("taken above"),
        };
        if net.host {
            net.begin_with = self.game.net_begin_with.unwrap_or(self.game.players);
        } else if let Some((at, token)) = self.net_menu.seat_file.as_deref().and_then(kept_seat) {
            // The seat this player had in this host's game: shown, it is taken back.
            if net.joining.is_some_and(|(host, _)| host.to_string() == at) {
                net.token = token;
            }
        }
        self.net_menu.seat_kept = false;
        self.net_menu.refused = None;
        self.net_from_menu(net);
        Ok(())
    }

    /// Takes a session the game's menu asked for as this machine's.
    fn net_from_menu(&mut self, mut net: Net) {
        net.menu = true;
        if let Some(condition) = self.net_menu.condition {
            net.condition(condition);
        }
        self.net = Some(Box::new(net));
    }

    /// A session that waits for its players: a joiner asks to be let in, and once every
    /// player is in, the game begins (`Net::tick` loads it again at `[net] start`).
    fn net_wait(&mut self, net: &mut Net, hands: Hands) -> Result<(), RemoteError> {
        if !net.welcome()? {
            if self.net_menu.since.is_some_and(|since| since.elapsed() > JOIN_WAIT) {
                return Err(refused(
                    "E0549",
                    format!("the host did not let this machine in in {} s.", JOIN_WAIT.as_secs()),
                ));
            }
            return Ok(());
        }
        self.net_menu.since = None;
        net.tick(self, hands, 0, false).map(|_| ())
    }

    /// Loads the game again from its files for a game played with peers: step 0, the
    /// `[net] start` scene, the saves the game declares.
    pub(crate) fn net_restart(&mut self) -> Result<(), RemoteError> {
        let start = self.game.net_start.clone();
        let mut game = self.load_game_at(None, None, start.as_deref())?;
        // What is held stays held: a window tells the game only what changes.
        game.input.clone_from(&self.game.input);
        self.restart(game);
        Ok(())
    }

    /// Plays the game's menu with no window, 60 steps a second by the clock, on the
    /// recording the session plays (a test's), doing what the scripts ask of the network,
    /// until the game plays with peers; `seen` is told each new state. Fails when a
    /// request is refused, or nothing plays after `wait`.
    pub fn net_menu_for(
        &mut self,
        wait: Duration,
        seen: &mut dyn FnMut(&NetState),
    ) -> Result<(), RemoteError> {
        let step = Duration::from_secs_f64(1.0 / 60.0);
        let begun = Instant::now();
        let mut next = Instant::now();
        let mut last = NetState::default();
        loop {
            if Instant::now() >= next && self.net.as_ref().is_none_or(|net| net.rollback.is_none()) {
                next += step;
                self.step_recorded()?;
            }
            let playing = self.net_answer(Hands::Recorded)?;
            let state = self.net_state();
            if state != last {
                seen(&state);
                last = state.clone();
            }
            if let Some((code, words)) = &state.refused {
                return Err(RemoteError::Net { code: refused_code(code), problem: words.clone() });
            }
            if playing {
                return Ok(());
            }
            if begun.elapsed() > wait {
                return Err(refused(
                    "E0549",
                    format!("no game with other players began in {} s of the menu.", wait.as_secs()),
                ));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// A code as `RemoteError::Net` holds it.
fn refused_code(code: &str) -> &'static str {
    let codes = "E0541 E0544 E0545 E0546 E0548 E0549 E0565 E0568 E0569 E0570 E0583 E0584 E0585 E0588";
    codes.split(' ').find(|known| *known == code).unwrap_or("E0544")
}
