//! Playing with peers in real time: what a window (`frost dev --host`, `--join`) and a
//! headless run kept by the clock (`frost run --headless --host ... --realtime`) ask of a
//! session. The clock is [`crate::Play`]'s: each step it owes is one [`Session::net_step`],
//! which stalls (and keeps the time owed) while the step would be more than the window
//! ahead of the confirmed one. What the window says about a stall is
//! [`Session::net_words`], drawn in its title, outside the world.

use std::time::{Duration, Instant};

use frost_core::PlayerId;

use super::link::Condition;
use super::peer::{Hands, Net};
use super::refused;
use crate::error::RemoteError;
use crate::session::Session;

/// Where a live peer's player's input comes from.
pub use super::peer::Hands as NetHands;

/// A stall shorter than this is not worth words.
const SAY_AFTER: Duration = Duration::from_millis(250);
/// A peer silent for this long is not answering.
const NOT_ANSWERING: Duration = Duration::from_secs(3);
/// How long a seat whose game has not begun waits for a relay that says nothing.
const RELAY_WAIT: Duration = Duration::from_secs(10);
/// How many owed steps apart [`Session::net_pace`] lets one go by, or has one more.
pub(super) const PACE: u64 = 10;
/// How long "left" is said.
const SAY_LEFT: Duration = Duration::from_secs(3);

/// What a live session played, for a run to print: the steps, the counters, and what
/// the run measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NetReport {
    /// The player this peer owns.
    pub player: u8,
    /// How many players the game has.
    pub players: u8,
    /// The steps played.
    pub played: u64,
    /// The newest confirmed step.
    pub confirmed: u64,
    /// What the rollback did.
    pub counters: super::Counters,
    /// How many steps ahead of its step this player's input is given, and so felt: `[net]
    /// delay`, and what a relay far away or a slow machine makes it.
    pub delay: u64,
    /// Datagrams sent.
    pub sent: u64,
    /// Datagrams dropped on purpose (`net.condition`).
    pub dropped: u64,
    /// Datagrams received.
    pub received: u64,
    /// The step this machine came in after: 0 when the game began with it.
    pub from: u64,
    /// The checksum after each confirmed step from there on: 0 for one not summed, in a
    /// shipped game's window, which sums those that are compared (`[net] sync_every`).
    pub sums: Vec<u64>,
}

impl NetReport {
    /// The checksum of every confirmed step, the first step's on the first line; a line is
    /// empty for a step before this machine came in.
    pub fn sum_lines(&self) -> String {
        let before = "\n".repeat(self.from as usize);
        self.sums.iter().fold(before, |text, sum| text + &format!("{sum:016x}\n"))
    }
}

/// How a program met the other players ([`Session::net_meet`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NetMet {
    /// It hosts, and the others join it at this address.
    Hosting(String),
    /// It joined a host, as this player.
    Joined(u8),
    /// It has a seat in a relay's room: its player, and the code the others join by.
    Room(u8, String),
}

impl Session {
    /// Meets the other players as a command line asks: joins `to` (a host's IP:PORT, or the
    /// code of a relay's room), or, with none, hosts on `listen` (IP:PORT) or, when that is
    /// empty, in a room of the relay, or on a free port of this machine where there is none.
    /// `relay` is its address, public key and connect token; left out, the project's.
    /// Whoever is asked has `wait` to answer.
    pub fn net_meet(
        &mut self,
        to: Option<&str>,
        listen: Option<&str>,
        relay: Option<(&str, &str, &str)>,
        wait: Duration,
    ) -> Result<NetMet, RemoteError> {
        let machine = to.or(listen).is_some_and(|at| at.contains(':'));
        #[cfg(feature = "relayed")]
        if relay.is_some() || (self.game.net_relay.is_some() && !machine) {
            return self.net_room(relay, to, wait).map(|(player, code)| NetMet::Room(player, code));
        }
        let _ = relay;
        match to {
            Some(address) => self.net_join(address, wait).map(NetMet::Joined),
            None => {
                let at = listen.filter(|_| machine).unwrap_or("127.0.0.1:0");
                self.net_host(at).map(NetMet::Hosting)
            }
        }
    }

    /// Opens a session to play with peers as its host (player 0) on `address`
    /// (`127.0.0.1:0` for a free port on this machine), with the project's `[net]`
    /// table. Answers the address to join.
    pub fn net_host(&mut self, address: &str) -> Result<String, RemoteError> {
        if self.net.is_some() {
            return Err(refused("E0544", "a session is open already.".to_owned()));
        }
        let net = Net::host(self, address, self.game.net)?;
        let at = net.link.address().map(|at| at.to_string()).unwrap_or_default();
        self.net = Some(Box::new(net));
        Ok(at)
    }

    /// Joins the session the host at `address` opened, waiting at most `wait` for it to
    /// have every player. Answers the player this peer owns.
    pub fn net_join(&mut self, address: &str, wait: Duration) -> Result<u8, RemoteError> {
        if self.net.is_some() {
            return Err(refused("E0544", "a session is open already.".to_owned()));
        }
        let at = address.parse().map_err(|_| {
            refused(
                "E0548",
                format!("\"{address}\" is not an address: write IP:PORT, as the host printed it. A room's code needs a relay: the project's `[net] relay`, or `--relay`."),
            )
        })?;
        let net = Net::join(self, at, wait, self.game.net, 0)?;
        let me = net.me;
        self.net = Some(Box::new(net));
        Ok(me)
    }

    /// Whether the game is played with peers: a session the command line or a client
    /// opened, or one the game's menu opened once every player is in. While a menu's
    /// session waits for its players, the game is still local.
    pub fn net_live(&self) -> bool {
        self.net.as_ref().is_some_and(|net| !net.menu || net.rollback.is_some())
    }

    /// Makes what this peer sends worse, for a test: latency, jitter (ms) and loss.
    /// It holds for the sessions a game's menu opens after this too.
    pub fn net_condition(&mut self, latency_ms: u64, jitter_ms: u64, loss: f64, seed: u64) {
        let condition = Condition { latency_ms, jitter_ms, loss, seed, cut: None, duplicate: 0.0 };
        self.net_menu.condition = Some(condition);
        if let Some(net) = &mut self.net {
            net.condition(condition);
        }
    }

    /// Keeps the world of each step as it is confirmed, so a run can hold what it
    /// showed against what was confirmed ([`Session::net_take_confirmed`]).
    pub fn net_keep_confirmed(&mut self) {
        if let Some(net) = &mut self.net {
            net.keep_confirmed = true;
        }
    }

    /// The worlds of the steps confirmed since the last call, with their steps.
    pub fn net_take_confirmed(&mut self) -> Vec<(u64, frost_core::World)> {
        self.net
            .as_mut()
            .and_then(|net| net.rollback.as_mut())
            .map(super::Rollback::take_confirmed)
            .unwrap_or_default()
    }

    /// One step the clock owes: plays it with the peers, or stalls. True when it was
    /// played; false while the step waits for a peer (or for players to join), or the
    /// steps played are `upto` already.
    pub fn net_step(&mut self, hands: Hands, upto: u64) -> Result<bool, RemoteError> {
        let mut net = self.net.take().ok_or_else(|| refused("E0544", "no session is open.".to_owned()))?;
        let played = net.tick(self, hands, upto, true);
        self.net = Some(net);
        self.net_at_once();
        played
    }

    /// A turn of the session with no step: what came is read and inputs are sent. A
    /// window calls it every frame, so a peer is heard between steps.
    pub fn net_pump(&mut self, hands: Hands) -> Result<(), RemoteError> {
        let Some(mut net) = self.net.take() else { return Ok(()) };
        let pumped = net.tick(self, hands, u64::MAX, false).map(|_| ());
        self.net = Some(net);
        self.net_at_once();
        pumped
    }

    /// Asked once for each step the clock owes, so that the players' clocks come together:
    /// one in ten goes by (-1) while this machine is ahead of the others, or is one more (1)
    /// while its inputs come late to a relay.
    pub fn net_pace(&mut self) -> i8 {
        self.net.as_mut().map_or(0, |net| net.pace())
    }

    /// Whether the game is played with peers and no step was given this player's input yet.
    pub(crate) fn net_begins(&self) -> bool {
        self.net_live() && self.net.as_ref().is_some_and(|net| !net.giving)
    }

    /// Whether a step was given what the player's hands hold since this was last asked. While
    /// the steps an input is given ahead change, a step played may take none and a turn that
    /// plays none may give one, so a pointer's motion is spent by this and not by the step.
    pub(crate) fn net_gave(&mut self) -> bool {
        let Some(net) = &mut self.net else { return false };
        net.giving |= net.gave;
        std::mem::take(&mut net.gave)
    }

    /// What the window says about the session now, in words, when there is something to
    /// say: players to wait for, a peer that is silent or has left, worlds that differ.
    pub fn net_words(&self) -> Option<String> {
        self.net.as_ref().and_then(|net| net.words())
    }

    /// Says goodbye to the peers and closes the socket: the game is local again, and shows
    /// player 0.
    pub fn net_leave(&mut self) {
        if let Some(mut net) = self.net.take() {
            net.leave();
            self.shows(PlayerId(0));
        }
    }

    /// Whether every step up to `step` is confirmed here and every other peer holds this
    /// peer's inputs of them: a run that plays to a step may end.
    pub fn net_done(&self, step: u64) -> bool {
        self.net.as_ref().is_some_and(|net| net.done(step))
    }

    /// The pixels `world` is drawn as, in place of the session's own: what a window
    /// would have shown of another moment of the game.
    #[cfg(feature = "render")]
    pub fn net_pixels_of(&mut self, world: &frost_core::World) -> Result<(u32, u32, Vec<u8>), RemoteError> {
        let own = std::mem::replace(&mut self.game.world, world.clone());
        let drawn = self.pixels();
        self.game.world = own;
        drawn
    }

    /// The checksum of the world as it stands, played and predicted: what a window shows
    /// now, to hold against the confirmed world of the same step.
    pub fn net_shown_sum(&self) -> u64 {
        self.game.world.checksum()
    }

    /// The step whose input this peer's player gives next: what held keys are read for.
    pub fn net_next_given(&self) -> u64 {
        self.net.as_ref().map_or(1, |net| net.next_given())
    }

    /// This peer's player's input for a step (the step that brings the count to it) as
    /// the project's recording holds it: what a bot at the keys would hold then.
    pub fn net_recorded(&mut self, step: u64) -> Result<Vec<f32>, RemoteError> {
        self.read_recording()?;
        let me = frost_core::PlayerId(self.net.as_ref().map_or(0, |net| net.me));
        let mut frame = self.game.played.clone();
        crate::game::recorded_into(&self.game.recording, step.saturating_sub(1), &mut frame);
        Ok(super::rollback::row(&frame, me).collect())
    }

    /// Holds this peer's player's actions at these values, as keys held down do, and their
    /// pointer as the value after them says (left out: not held).
    pub fn net_hold(&mut self, values: &[f32]) {
        let me = frost_core::PlayerId(self.net.as_ref().map_or(0, |net| net.me));
        super::rollback::put_row(&mut self.game.input, me, values);
    }

    /// Has only the steps whose checksums are compared summed: nobody asks a shipped game's
    /// window for the others.
    #[cfg(not(feature = "protocol"))]
    pub(crate) fn net_sum_compared(&mut self) {
        if let Some(rollback) = self.net.as_mut().and_then(|net| net.rollback.as_mut()) {
            rollback.sum_compared();
        }
    }

    /// What the session played so far.
    pub fn net_report(&self) -> Option<NetReport> {
        let net = self.net.as_ref()?;
        let rollback = net.rollback.as_ref();
        Some(NetReport {
            player: net.me,
            players: net.players,
            played: rollback.map_or(0, super::Rollback::played),
            confirmed: rollback.map_or(0, super::Rollback::confirmed),
            counters: rollback.map(|rollback| rollback.counters().clone()).unwrap_or_default(),
            delay: net.delay(),
            sent: net.link.sent,
            dropped: net.link.dropped,
            received: net.link.received,
            from: rollback.map_or(0, super::Rollback::base),
            sums: rollback.map(|rollback| rollback.sums().to_vec()).unwrap_or_default(),
        })
    }
}

impl Session {
    /// Plays with the peers until `steps` steps (since this machine came in) are played and
    /// confirmed and every peer holds this one's inputs of them, 60 steps a second by the
    /// clock, with no window:
    /// what `frost run --headless --host|--join` and a shipped player with no window do.
    /// The clock starts with the first step (before it, players join). A stall is not
    /// made up later, and a peer ahead of the slowest lets one owed step in ten go by.
    /// With `keys`, before each turn this peer's player's actions are held at the
    /// recording's values for the step read next, as a bot at the keys holds them.
    /// `frame` is called 60 times a second, after the steps owed, with the session: what
    /// a window would draw then. Answers the seconds the steps took.
    pub fn net_play_for(
        &mut self,
        steps: u64,
        keys: bool,
        frame: &mut dyn FnMut(&mut Session) -> Result<(), RemoteError>,
    ) -> Result<f64, RemoteError> {
        let hands = if keys { Hands::Held } else { Hands::Recorded };
        let hold = |session: &mut Session| -> Result<(), RemoteError> {
            if keys {
                let values = session.net_recorded(session.net_next_given())?;
                session.net_hold(&values);
            }
            Ok(())
        };
        let step = Duration::from_secs_f64(1.0 / 60.0);
        let mut owed = Duration::ZERO;
        let (mut last, mut frame_at) = (Instant::now(), Instant::now());
        let mut started: Option<Instant> = None;
        loop {
            hold(self)?;
            self.net_pump(hands)?;
            let report = self.net_report().unwrap_or_default();
            let steps = report.from + steps;
            if report.played >= steps && self.net_done(steps) {
                break;
            }
            let now = Instant::now();
            if started.is_some() {
                owed = (owed + (now - last)).min(Duration::from_millis(250));
            }
            last = now;
            if started.is_none() {
                if self.net_step(hands, steps)? {
                    started = Some(Instant::now());
                    frame_at = Instant::now();
                }
                std::thread::sleep(Duration::from_millis(1));
                continue;
            }
            while owed >= step && self.net_report().is_some_and(|report| report.played < steps) {
                match self.net_pace() {
                    -1 => {
                        owed -= step;
                        continue;
                    }
                    1 => owed += step,
                    _ => {}
                }
                hold(self)?;
                if !self.net_step(hands, steps)? {
                    // Waiting for the others: the time waited is not owed again.
                    owed = owed.min(step);
                    break;
                }
                owed -= step;
            }
            if frame_at.elapsed() >= step {
                frame_at = Instant::now();
                frame(self)?;
            }
            std::thread::sleep(Duration::from_micros(500));
        }
        Ok(started.map_or(0.0, |started| started.elapsed().as_secs_f64()))
    }
}

impl Net {
    /// Whether every other peer still in holds our player's inputs up to `step`.
    pub(crate) fn held_by_all(&self, step: u64) -> bool {
        self.peers.iter().all(|peer| peer.left.is_some() || peer.acked >= step)
    }

    /// How many steps this peer's clock is ahead of the furthest behind of the others,
    /// halved out of both sides' view so the latency cancels: here, the steps played less
    /// the newest step of theirs given; there, their steps played less the newest of ours
    /// they hold. (GGPO's frame advantage, from its public description.)
    pub(crate) fn lead(&self) -> i64 {
        let Some(rollback) = &self.rollback else { return 0 };
        self.peers
            .iter()
            .filter(|peer| peer.left.is_none() && peer.played > 0)
            .map(|peer| {
                let here = rollback.played() as i64 - rollback.given_through(PlayerId(peer.number)) as i64;
                let there = peer.played as i64 - peer.acked as i64;
                (here - there) / 2
            })
            .max()
            .unwrap_or(0)
    }

    /// The address the others join a host at: none in a relay's room, which has a code.
    pub(crate) fn reached_at(&self) -> Option<String> {
        self.link.address().filter(|_| self.link.room().is_none()).map(|at| at.to_string())
    }

    /// How many other peers are in.
    pub(crate) fn joined(&self) -> usize {
        match self.link.room() {
            Some((room, _)) => (room.there & !(1 << self.me)).count_ones() as usize,
            None => self.peers.len(),
        }
    }

    /// Whether the game waits for players before its first step: a host for as many as it
    /// begins with, a seat behind a relay for the relay's word.
    pub(crate) fn waits(&mut self) -> Result<bool, RemoteError> {
        let Some((room, silent)) = self.link.room() else {
            return Ok(self.host && !self.full());
        };
        if !room.begun {
            if silent > RELAY_WAIT {
                return Err(refused(
                    "E0549",
                    format!("the relay has not answered for {} s: ask for a room again.", silent.as_secs()),
                ));
            }
            return Ok(true);
        }
        if silent > self.drop_after {
            return Err(refused(
                "E0549",
                format!("the relay has not answered for {} s: ask for a room again.", silent.as_secs()),
            ));
        }
        Ok(false)
    }

    /// The player whose peer said goodbye last, and when.
    pub(crate) fn left_lately(&self) -> Option<(u8, Instant)> {
        self.peers.iter().filter_map(|peer| Some((peer.number, peer.left_at?))).max_by_key(|(_, at)| *at)
    }

    /// The player of the peer silent the longest, of those still in, and for how long.
    pub(crate) fn quietest(&self) -> Option<(u8, Duration)> {
        self.peers
            .iter()
            .filter(|peer| peer.left.is_none())
            .map(|peer| (peer.number, peer.heard.elapsed()))
            .max_by_key(|(_, silent)| *silent)
    }

    /// See [`Session::net_done`].
    pub(crate) fn done(&self, step: u64) -> bool {
        self.rollback.as_ref().is_some_and(|rollback| rollback.confirmed() >= step) && self.held_by_all(step)
    }

    /// See [`NetReport::delay`].
    pub(super) fn delay(&self) -> u64 {
        #[cfg(feature = "relayed")]
        if let Some(at) = &self.at {
            return self.plan.delay + at.extra;
        }
        self.plan.delay
    }

    /// See [`Session::net_pace`]: among peers, slower while more than a step ahead of the
    /// furthest behind.
    pub(crate) fn pace(&mut self) -> i8 {
        self.turns += 1;
        if !self.turns.is_multiple_of(PACE) {
            return 0;
        }
        #[cfg(feature = "relayed")]
        if self.at.is_some() {
            return self.pace_seated();
        }
        -i8::from(self.lead() > 0)
    }

    /// See [`Session::net_words`].
    pub(crate) fn words(&self) -> Option<String> {
        if let Some(desync) = &self.desync {
            return Some(format!("the worlds differ from step {}", desync.step));
        }
        if let Some(fetching) = self.fetching() {
            return Some(fetching);
        }
        #[cfg(feature = "relayed")]
        if self.at.is_some() && self.link.room().is_some_and(|(room, _)| room.begun) {
            return self.words_seated();
        }
        if self.rollback.is_none() {
            let relay = self.link.room();
            let of = usize::from(if relay.is_some() { self.begin_with } else { self.players });
            let missing = of.saturating_sub(self.joined() + 1);
            let players = format!("{missing} more player{}", if missing == 1 { "" } else { "s" });
            return Some(match (relay, self.host) {
                (Some((room, _)), _) => format!("waiting for {players} to join room {}", room.code()),
                (None, true) => {
                    let at = self.link.address().map(|at| at.to_string()).unwrap_or_default();
                    format!("waiting for {players} to join at {at}")
                }
                (None, false) => "waiting for the host".to_owned(),
            });
        }
        if let Some((player, at)) = self.left_lately() {
            if at.elapsed() < SAY_LEFT {
                return Some(format!("player {} left", player + 1));
            }
        }
        self.stalled.filter(|since| since.elapsed() >= SAY_AFTER)?;
        let (player, silent) = self.quietest()?;
        Some(match silent >= NOT_ANSWERING {
            true => format!("player {} is not answering", player + 1),
            false => format!("waiting for player {}: silent {:.1} s", player + 1, silent.as_secs_f64()),
        })
    }
}
