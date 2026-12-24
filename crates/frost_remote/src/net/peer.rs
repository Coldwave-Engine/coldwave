//! A game played with peers over UDP: hosting, joining, playing a stretch of steps,
//! exchanging inputs, acknowledgements and checksums, and naming the first value two
//! worlds differ in.
//!
//! Peer `n` owns player `n`; the host is peer 0. Every peer sends to every other (a full
//! mesh). Each datagram of inputs carries every input of the sender's player the other
//! has not acknowledged, so a lost one costs only its turn.
//! When inputs go is `pace.rs`.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use frost_core::PlayerId;

use super::link::{Condition, Link};
use super::pace::{EARLY, HEARD, HOLD, MISSING, NUMBER};
use super::rollback::Tamper;
use super::wire::{self, Message};
use super::{gone, parts, refused, Rollback};
use crate::error::RemoteError;
use crate::project::Netted;
use crate::session::Session;

/// How long a peer may say nothing while the game waits for it.
#[cfg(feature = "protocol")]
const QUIET: Duration = Duration::from_secs(10);
/// The most inputs of one step's player one datagram carries.
pub(crate) const MOST_STEPS: u64 = 64;
/// Where the local player's input comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    /// The project's recording, for the local player: a bot.
    Recorded,
    /// What `input.set` holds for the local player now.
    Held,
}

/// Another peer.
pub(crate) struct Peer {
    pub(crate) number: u8,
    pub(crate) address: SocketAddr,
    /// The newest step of our player it holds every input up to.
    pub(crate) acked: u64,
    pub(crate) heard: Instant,
    /// The newest count of steps it said it had played.
    pub(crate) played: u64,
    /// For each player, the newest step of theirs it holds every input up to, as its
    /// acknowledgements say (its own player's: all).
    pub(crate) acks: Vec<u64>,
    /// The step from which its player's input is at rest, once it said goodbye.
    pub(crate) left: Option<u64>,
    /// When it said goodbye, for the words a window shows.
    pub(crate) left_at: Option<Instant>,
    /// How many datagrams of inputs were sent to it: the number of the last (`pace.rs`).
    pub(crate) sequence: u64,
    /// The newest number of its datagrams of inputs that came, and whether each of the 32
    /// before it did, the nearest in the lowest bit: what it is told.
    pub(crate) heard_to: u64,
    pub(crate) seen: u32,
    /// The newest of our datagrams it was heard to say came or did not, once it said.
    pub(crate) judged: Option<u64>,
}

impl Peer {
    /// A peer just heard of, holding nothing of ours yet.
    pub(crate) fn new(number: u8, address: SocketAddr) -> Self {
        Self {
            number,
            address,
            acked: 0,
            played: 0,
            acks: Vec::new(),
            heard: Instant::now(),
            left: None,
            left_at: None,
            sequence: 0,
            heard_to: 0,
            seen: u32::MAX,
            judged: None,
        }
    }
}

/// What two peers found when their checksums differed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Desync {
    pub(crate) step: u64,
    pub(crate) peer: u8,
    pub(crate) here: u64,
    pub(crate) there: u64,
    pub(crate) part: Option<String>,
    pub(crate) thing: Option<String>,
    pub(crate) value_here: Option<String>,
    pub(crate) value_there: Option<String>,
    /// Who last wrote the value here, and there: as blame.value's `writer` says it
    /// (a script's file, line and function; a system; a client).
    pub(crate) written_here: Option<String>,
    pub(crate) written_there: Option<String>,
}

impl Desync {
    /// The step at which a peer's world differs, before anything is known of what does.
    pub(crate) fn at(step: u64, peer: u8, here: u64, there: u64) -> Self {
        Self {
            step,
            peer,
            here,
            there,
            part: None,
            thing: None,
            value_here: None,
            value_there: None,
            written_here: None,
            written_there: None,
        }
    }
}

/// A session played with peers: see the top of this file.
pub(crate) struct Net {
    pub(crate) link: Link,
    pub(crate) session: u32,
    pub(crate) me: u8,
    pub(crate) players: u8,
    pub(crate) host: bool,
    pub(crate) plan: Netted,
    pub(crate) files: u64,
    pub(crate) peers: Vec<Peer>,
    pub(crate) rollback: Option<Rollback>,
    /// The newest step our player's input is given for.
    pub(crate) given: u64,
    /// Whether what the player's hands hold was given to a step ([`Session::net_gave`]).
    pub(crate) gave: bool,
    /// Whether any ever was: until then the game is joined, not played.
    pub(crate) giving: bool,
    /// Our player's inputs that some peer has not acknowledged yet, by step.
    pub(crate) own: BTreeMap<u64, Vec<f32>>,
    /// When two worlds were first found to differ.
    pub(crate) since: Option<Instant>,
    /// Checksums the others sent, by step and every peer's, not yet compared.
    pub(crate) theirs: BTreeMap<(u64, u8), u64>,
    /// The newest checksum step sent.
    pub(crate) summed: u64,
    pub(crate) desync: Option<Desync>,
    /// The parts a peer sent of the step that differs, as they come.
    pub(crate) their_parts: Vec<(String, u64)>,
    /// The step whose parts we sent, once we did.
    pub(crate) parts_sent: Option<u64>,
    pub(crate) tamper: Option<(u64, Tamper)>,
    /// When a peer was last heard from.
    pub(crate) heard: Instant,
    /// When inputs were last sent.
    pub(crate) sent: Instant,
    /// The newest step of our player's inputs sent, and when a new one last went.
    pub(crate) told: u64,
    pub(crate) told_at: Instant,
    /// Whether inputs came since ours last went: an acknowledgement is owed.
    pub(crate) owing: bool,
    /// Until when the link is taken for one that loses (`Net::careful`).
    pub(crate) careful: Instant,
    /// When a late joiner was last served.
    pub(crate) served: Instant,
    /// What inputs are read and written into (`wire::Spare`), and a datagram's bytes.
    pub(crate) spare: wire::Spare,
    /// The steps the clock owed so far ([`Session::net_pace`]).
    pub(crate) turns: u64,
    pub(crate) bytes: Vec<u8>,
    /// Since when the next step has waited for an input.
    pub(crate) stalled: Option<Instant>,
    /// Whether the rollback keeps each confirmed world (a measurement of what a window
    /// showed wrong).
    pub(crate) keep_confirmed: bool,
    /// Whether goodbye was said.
    pub(crate) said_bye: bool,
    /// The players this peer dropped for silence, each with the step its input rests
    /// from: sent with every round of inputs.
    pub(crate) gone: Vec<(u8, u64)>,
    /// Other players' inputs some peer still in may lack, by player and step: what is
    /// passed on when their player is dropped.
    pub(crate) kept: BTreeMap<(u8, u64), Vec<f32>>,
    /// The step from which the others played on without this peer, once it was told.
    pub(crate) cut_off: Option<u64>,
    /// How long a peer may be silent before it is dropped.
    pub(crate) drop_after: Duration,
    /// Whether the game's own menu asked for the session: every peer loads the game
    /// again at `[net] start` once everyone is in (`menu.rs`).
    pub(crate) menu: bool,
    /// The host a joiner asks to be let in by, until it is (`None` once welcomed, and on
    /// the host), with when it last asked.
    pub(crate) joining: Option<(SocketAddr, Instant)>,
    /// How many players in begin the game; the other seats are open (`net/join.rs`).
    pub(crate) begin_with: u8,
    /// The seats a late joiner may take, each with the step its own input counts from
    /// (`join::OPEN` while open): the host plays them at rest until then.
    pub(crate) open: BTreeMap<u8, u64>,
    /// The host's: a player joining the game under way.
    pub(crate) late: Option<Box<super::join::Late>>,
    /// A joiner's: the moment it fetches.
    pub(crate) download: Option<Box<super::join::Download>>,
    /// What a late join measured, on this end.
    pub(crate) joined: Option<super::join::Joined>,
    /// This peer's seat's token: what it shows to come back to its seat (`net/join.rs`).
    pub(crate) token: u64,
    /// The host's: every seat's token, by player, 0 for a seat never taken.
    pub(crate) tokens: Vec<u64>,
    /// The host's: the step each seat whose player left rests from.
    pub(crate) rests: BTreeMap<u8, u64>,
    /// What it keeps of its seat in a relay's room; `None` among peers.
    #[cfg(feature = "relayed")]
    pub(crate) at: Option<Box<super::relay::AtRelay>>,
    /// The step a run plays to, in place of the steps played and the run's.
    #[cfg(feature = "protocol")]
    pub(crate) until: Option<u64>,
}

/// The hash of a game's files, their names and their bytes, and of the engine's version:
/// two peers must play one game. An exported game's is written by its export
/// (`made_from`), since what it ships is not what the game was made from.
pub(crate) fn files_hash(session: &Session) -> u64 {
    if let Some(files) = session.game.made_from {
        return files;
    }
    let folder = session.path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    let mut names: Vec<_> = session.files().to_vec();
    names.sort();
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01B3);
        }
    };
    for file in names {
        let name = file.strip_prefix(&folder).unwrap_or(&file);
        feed(name.to_string_lossy().as_bytes());
        feed(&session.source.read_bytes(&file).unwrap_or_default());
    }
    feed(env!("CARGO_PKG_VERSION").as_bytes());
    hash
}

/// What a game must be to be played over a network: two players or more (`E0545`), no
/// C# yet (`E0543`), and a put-back that is exact on its recording (`E0540`).
pub(super) fn playable(session: &Session) -> Result<(), RemoteError> {
    if session.game.players < 2 {
        return Err(refused(
            "E0545",
            "the game has one player. A game played over a network has two or more: write `players = 2` (up to 8) under `[input]`, and read each player's input with input.get(player, action).".to_owned(),
        ));
    }
    if session.game.map.is_empty() {
        return Err(refused(
            "E0545",
            "the game has no input actions: a game played over a network is driven by its players' actions, named under `[input] actions`.".to_owned(),
        ));
    }
    if session.scripts().iter().any(|script| script.ends_with(".cs")) {
        return Err(refused(
            "E0543",
            "a game in C# is not played over a network yet: C# can read the clock and an unseeded random, which the engine does not refuse yet, and no second kind of CPU has played one. Write it in Luau to play it over a network.".to_owned(),
        ));
    }
    exact(session)
}

/// Plays the game's recording (at most 600 steps) and plays its second half again from
/// a moment put back: every checksum must be the same (`E0540` otherwise).
fn exact(session: &Session) -> Result<(), RemoteError> {
    let Some(steps) = session.replay().map(|replay| replay.steps.min(600)) else { return Ok(()) };
    let mut aside = Session::load(&session.path)?;
    let half = steps / 2;
    for _ in 0..half {
        aside.step_recorded()?;
    }
    let kept = aside.game.keep();
    let mut first = Vec::new();
    for _ in half..steps {
        aside.step_recorded()?;
        first.push(aside.checksum());
    }
    aside.game.put_back(&kept);
    for (k, sum) in first.iter().enumerate() {
        aside.step_recorded()?;
        if aside.checksum() != *sum {
            return Err(refused(
                "E0540",
                format!(
                    "the game put back at step {half} goes on another way: step {} differs. A game whose moment cannot be put back cannot be rolled back; keep what it is in the world or in `state`, not in a script's `local`, and run `frost test --restore` to find where.",
                    half + k as u64 + 1
                ),
            ));
        }
    }
    Ok(())
}

impl Net {
    pub(super) fn new(link: Link, session: &Session, plan: Netted, host: bool) -> Self {
        Self {
            link,
            session: 0,
            me: 0,
            players: session.game.players,
            host,
            plan,
            files: files_hash(session),
            peers: Vec::new(),
            rollback: None,
            given: 0,
            gave: false,
            giving: false,
            own: BTreeMap::new(),
            since: None,
            theirs: BTreeMap::new(),
            summed: 0,
            desync: None,
            their_parts: Vec::new(),
            parts_sent: None,
            heard: Instant::now(),
            sent: Instant::now(),
            told: 0,
            told_at: Instant::now(),
            owing: false,
            careful: Instant::now() + HOLD,
            served: Instant::now(),
            spare: wire::Spare::default(),
            turns: 0,
            bytes: Vec::new(),
            stalled: None,
            keep_confirmed: false,
            said_bye: false,
            gone: Vec::new(),
            kept: BTreeMap::new(),
            drop_after: Duration::from_millis(plan.wait_ms),
            cut_off: None,
            tamper: None,
            menu: false,
            joining: None,
            begin_with: session.game.players,
            open: BTreeMap::new(),
            late: None,
            download: None,
            joined: None,
            token: 0,
            tokens: vec![0; usize::from(session.game.players)],
            rests: BTreeMap::new(),
            #[cfg(feature = "relayed")]
            at: None,
            #[cfg(feature = "protocol")]
            until: None,
        }
    }

    /// Opens a session on `address` as its host, peer 0, for the game's players.
    pub(crate) fn host(session: &Session, address: &str, plan: Netted) -> Result<Self, RemoteError> {
        playable(session)?;
        if session.game.players > 8 {
            return Err(refused(
                "E0544",
                format!(
                    "peers who meet by an address are 2 to 8, each sending to every other, and this game has {} players: play it through a relay, which carries 16 (`[net] relay`).",
                    session.game.players
                ),
            ));
        }
        let link = Link::bind(address)?;
        let mut net = Self::new(link, session, plan, true);
        // A number for the session, from the clock: only to tell its datagrams apart.
        net.session = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |time| time.subsec_nanos())
            | 1;
        {
            let mut answering = net.link.answering();
            answering.session = net.session;
            answering.files = Some(net.files);
        }
        net.token = super::join::draw();
        net.tokens[0] = net.token;
        Ok(net)
    }

    /// Joins the session the host at `address` opened, waiting at most `wait` for it to
    /// have every player: `E0549` when it does not answer, `E0541`, `E0546` when it refuses.
    pub(crate) fn join(
        session: &Session,
        address: SocketAddr,
        wait: Duration,
        plan: Netted,
        token: u64,
    ) -> Result<Self, RemoteError> {
        let mut net = Self::asking(session, address, plan)?;
        net.token = token;
        let start = Instant::now();
        while start.elapsed() < wait {
            if net.welcome()? {
                return Ok(net);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Err(refused(
            "E0549",
            format!(
                "the host at {address} did not answer in {} ms, or did not have every player. A host \
                 on Coldwave 0.5.0 cannot answer this version: both need the same one.",
                wait.as_millis()
            ),
        ))
    }

    /// Makes what this peer sends worse from now on, for a test.
    pub(crate) fn condition(&mut self, condition: Condition) {
        self.link.condition(condition);
    }

    #[cfg(feature = "protocol")]
    /// Changes this peer's world on purpose after a step, for a test.
    pub(crate) fn desync_at(&mut self, step: u64, what: Tamper) {
        self.tamper = Some((step, what.clone()));
        if let Some(rollback) = &mut self.rollback {
            rollback.tamper_at(step, what);
        }
    }

    /// Whether every player is in, or as many as the game begins with, peer to peer: the
    /// host waits for them before the first step.
    pub(super) fn full(&self) -> bool {
        self.peers.len() + 1 >= usize::from(self.begin_with.min(self.players))
    }

    /// Makes the rollback, once every player is in: the game begins at the step the
    /// session stands at.
    pub(super) fn begin(&mut self, session: &mut Session, hands: Hands) -> Result<(), RemoteError> {
        // Every peer plays from the same moment: the game as its files make it at the
        // `[net] start` scene, step 0, whatever a menu did before.
        let elsewhere = session.game.net_start.as_ref().is_some_and(|start| *start != session.game.scene_now);
        if self.menu || (elsewhere && session.steps() == 0) {
            session.net_restart()?;
        }
        session.game.scripts.set_net(&frost_core::NetState {
            phase: frost_core::NetPhase::Playing,
            player: Some(self.me),
            players: self.players,
            joined: self.players,
            window: self.plan.window as u8,
            ..Default::default()
        });
        session.shows(PlayerId(self.me));
        if hands == Hands::Recorded {
            session.read_recording()?;
        }
        let mut rollback = Rollback::new(session, self.plan.window)?;
        rollback.mark_every(self.plan.sync_every);
        if let Some((step, what)) = self.tamper.clone() {
            rollback.tamper_at(step, what);
        }
        if self.keep_confirmed {
            rollback.keep_confirmed();
        }
        self.given = rollback.played();
        self.told = self.given;
        self.careful = Instant::now() + HOLD;
        self.rollback = Some(rollback);
        // The game has begun: the link's thread takes no one more but a late joiner to an
        // open seat, and while a window plays the session reads the socket itself.
        if self.link.room().is_none() {
            self.open_seats();
        }
        self.link.answering().idle = false;
        Ok(())
    }

    /// One turn of play: reads what came, gives our player's input up to `delay` steps
    /// ahead (no further than `target`), plays one step when `play` (and the steps are
    /// below `target`) or stalls at the window, and sends inputs and checksums. True when
    /// a step was played. Before every player is in, it only takes joiners in.
    pub(crate) fn tick(
        &mut self,
        session: &mut Session,
        hands: Hands,
        target: u64,
        play: bool,
    ) -> Result<bool, RemoteError> {
        #[cfg(feature = "relayed")]
        if self.at.is_some() {
            return self.tick_seated(session, hands, target, play);
        }
        let mut buffer = [0_u8; 2048];
        if self.receive(session, &mut buffer)? {
            self.heard = Instant::now();
        }
        if let Some(from) = self.cut_off {
            return Err(refused(
                "E0549",
                format!(
                    "the others played on without you from step {from}: this peer went unheard for longer than they wait (timeout_ms), and its player's input is at rest from there on theirs. The game here stops; join a new one."
                ),
            ));
        }
        if self.rollback.is_none() {
            if self.download.is_some() {
                self.fetch(session, hands)?;
            } else if !self.waits()? {
                self.begin(session, hands)?;
            }
            if self.rollback.is_none() {
                self.link.flush();
                return Ok(false);
            }
        }
        self.give_own(session, target, hands)?;
        self.drop_silent();
        self.give_left();
        self.give_open();
        let rollback = self.rollback.as_mut().expect("made above");
        let moved = if play && rollback.played() < target {
            rollback.advance(session)?
        } else {
            rollback.settle(session)?;
            false
        };
        if play {
            self.catch_up(session, target)?;
        }
        if self.due(moved) {
            self.send_inputs();
            self.send_open();
            self.send_gone();
            self.sent = Instant::now();
        }
        // A late joiner is served at the pace it always was.
        if moved || self.served.elapsed() >= EARLY {
            self.serve();
            self.served = Instant::now();
        }
        self.send_sums();
        self.link.flush();
        match (moved, play) {
            (true, _) => self.stalled = None,
            (false, true) => {
                self.stalled.get_or_insert_with(Instant::now);
            }
            (false, false) => {}
        }
        Ok(moved)
    }

    #[cfg(feature = "protocol")]
    /// Plays until `steps` steps are played and confirmed, and every other peer holds our
    /// player's inputs of them, or two worlds were found to differ. `wait` is how long
    /// a peer may be silent, players take to join, and the peers take to name a
    /// difference: the caller's setting (`timeout_ms`), never a constant that a busy
    /// machine can outrun. Between runs the link's thread answers for the session.
    pub(crate) fn run(
        &mut self,
        session: &mut Session,
        steps: u64,
        hands: Hands,
        wait: Duration,
    ) -> Result<(), RemoteError> {
        self.link.answering().idle = false;
        let ran = self.play(session, steps, hands, wait);
        self.link.answering().idle = true;
        ran
    }

    #[cfg(feature = "protocol")]
    fn play(
        &mut self,
        session: &mut Session,
        steps: u64,
        hands: Hands,
        wait: Duration,
    ) -> Result<(), RemoteError> {
        let begun = Instant::now();
        self.drop_after = wait;
        // The host takes joiners until every player is in.
        while self.waits()? {
            self.tick(session, hands, 0, false)?;
            if begun.elapsed() > wait {
                return Err(refused(
                    "E0549",
                    format!(
                        "{} of {} players joined in {} ms.",
                        self.joined() + 1,
                        self.players,
                        wait.as_millis()
                    ),
                ));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        // A late joiner fetches the moment first.
        while self.rollback.is_none() && (self.download.is_some() || self.link.room().is_some()) {
            self.tick(session, hands, 0, false)?;
            if begun.elapsed() > wait.max(QUIET) {
                return Err(refused(
                    "E0549",
                    format!("the game's moment did not come in {} ms.", wait.as_millis()),
                ));
            }
            std::thread::sleep(Duration::from_micros(500));
        }
        if self.rollback.is_none() {
            self.begin(session, hands)?;
        }
        let target = self.until.unwrap_or(self.rollback.as_ref().map_or(0, Rollback::played) + steps);
        self.heard = Instant::now();
        loop {
            let moved = self.tick(session, hands, target, true)?;
            let rollback = self.rollback.as_ref().expect("made above");
            let others_hold = self.peers.iter().all(|peer| peer.left.is_some() || peer.acked >= target);
            let summed = self.summed + self.plan.sync_every > target;
            // Named: the thing, and who wrote it on both sides (or the part alone, where
            // it is no field of a thing).
            let named = self.desync.as_ref().is_some_and(|desync| {
                desync.written_there.is_some()
                    || desync.part.as_deref().is_some_and(|part| !part.contains('.'))
            });
            if named || self.since.is_some_and(|since| since.elapsed() > wait) {
                break;
            }
            if rollback.confirmed() >= target && others_hold && summed {
                break;
            }
            // A peer silent for `wait` is dropped (`drop_silent`); this is for a peer that
            // still waits on one it may not drop, with nobody else heard.
            let waiting = self.peers.iter().any(|peer| peer.left.is_none());
            if waiting && self.heard.elapsed() > wait.max(QUIET) {
                return Err(refused(
                    "E0549",
                    format!(
                        "no peer was heard for {} ms, at step {} with step {} confirmed.",
                        self.heard.elapsed().as_millis(),
                        rollback.played(),
                        rollback.confirmed()
                    ),
                ));
            }
            if !moved {
                std::thread::sleep(Duration::from_micros(500));
            }
        }
        // A relay has every input of this player's, and answers the others.
        if self.link.room().is_some() {
            return Ok(());
        }
        // A last few rounds of acknowledgements, so the others can end too: for as long
        // as what this link holds back takes to go.
        let end = Instant::now();
        let mut buffer = [0_u8; 2048];
        while end.elapsed() < self.link.longest() + Duration::from_millis(40) {
            self.receive(session, &mut buffer)?;
            self.compare();
            self.send_inputs();
            self.link.flush();
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }

    /// Gives the rollback our player's input up to `delay` steps past the next one.
    fn give_own(&mut self, session: &mut Session, target: u64, hands: Hands) -> Result<(), RemoteError> {
        // A late joiner's own input counts only from the step it was given.
        if self.open.get(&self.me).is_some_and(|from| self.given + 1 < *from) {
            return Ok(());
        }
        let rollback = self.rollback.as_mut().expect("made before");
        let upto = target.min(rollback.played() + 1 + self.plan.delay);
        let me = PlayerId(self.me);
        while self.given < upto {
            let step = self.given + 1;
            let values = match hands {
                Hands::Recorded => {
                    let mut frame = session.game.played.clone();
                    crate::game::recorded_into(&session.game.recording, step - 1, &mut frame);
                    super::rollback::row(&frame, me).collect()
                }
                Hands::Held => session.held_by(me),
            };
            rollback.give(step, me, &values)?;
            self.own.insert(step, values);
            self.given = step;
            // Held input is what the keys hold now: one step's worth a turn, each step
            // sampled at its own moment, as a keyboard is.
            if hands == Hands::Held {
                self.gave = true;
                break;
            }
        }
        Ok(())
    }

    /// The step whose input our player gives next.
    pub(crate) fn next_given(&self) -> u64 {
        self.given + 1
    }

    /// Sends the checksum of each confirmed step that is a multiple of `sync_every`.
    fn send_sums(&mut self) {
        let Some(rollback) = &self.rollback else { return };
        let every = self.plan.sync_every;
        while self.summed + every <= rollback.confirmed() {
            self.summed += every;
            let Some(sum) = rollback.sum(self.summed) else { continue };
            let message = Message::Sum { step: self.summed, sum };
            for peer in self.peers.iter().filter(|peer| peer.left.is_none()) {
                self.link.send(peer.address, wire::write(self.session, self.me, &message));
            }
        }
        self.compare();
    }

    /// Compares each checksum another peer sent with ours, once ours is final.
    fn compare(&mut self) {
        let Some(confirmed) = self.rollback.as_ref().map(Rollback::confirmed) else { return };
        let ready: Vec<(u64, u8)> = self.theirs.range(..=(confirmed, u8::MAX)).map(|(key, _)| *key).collect();
        for (step, peer) in ready {
            let there = self.theirs.remove(&(step, peer)).expect("listed");
            let Some(here) = self.rollback.as_ref().and_then(|rollback| rollback.sum(step)) else { continue };
            if here == there {
                continue;
            }
            match &mut self.desync {
                Some(desync) if desync.step == step => desync.there = there,
                Some(_) => {}
                None => {
                    self.since = Some(Instant::now());
                    self.desync = Some(Desync::at(step, peer, here, there));
                }
            }
            self.send_parts(step, peer);
        }
    }

    /// Sends a peer the checksum of every part of our world after `step`, in pieces.
    fn send_parts(&mut self, step: u64, to: u8) {
        if self.parts_sent == Some(step) {
            return;
        }
        self.parts_sent = Some(step);
        let Some(world) = self.rollback.as_ref().and_then(|rollback| rollback.marked(step)) else { return };
        let all = parts::parts(world);
        let Some(address) = self.peers.iter().find(|peer| peer.number == to).map(|peer| peer.address) else {
            return;
        };
        let total = all.len() as u16;
        let mut piece = Vec::new();
        let mut size = 0;
        for part in all {
            size += part.0.len() + 10;
            piece.push(part);
            if size > wire::MOST - 100 {
                let message = Message::Parts { step, total, parts: std::mem::take(&mut piece) };
                self.link.send(address, wire::write(self.session, self.me, &message));
                size = 0;
            }
        }
        if !piece.is_empty() {
            let message = Message::Parts { step, total, parts: piece };
            self.link.send(address, wire::write(self.session, self.me, &message));
        }
    }

    /// Reads every datagram waiting. True when any came from a peer.
    fn receive(&mut self, session: &mut Session, buffer: &mut [u8]) -> Result<bool, RemoteError> {
        let mut heard = false;
        while let Some((n, from)) = self.link.receive(buffer) {
            let Some(datagram) = wire::read_with(&buffer[..n], &mut self.spare) else { continue };
            if let Message::Hello { files, token, .. } = datagram.message {
                self.hello(session, from, files, token);
                continue;
            }
            if datagram.session != self.session || self.heard_late(from, &datagram.message) {
                continue;
            }
            let Some(peer) = self.peers.iter_mut().find(|peer| peer.number == datagram.from) else {
                continue;
            };
            peer.heard = Instant::now();
            heard = true;
            match datagram.message {
                Message::Input { player, first, actions, mut values, acks, played } => {
                    peer.played = peer.played.max(played);
                    if peer.acks.len() < usize::from(self.players) {
                        peer.acks.resize(usize::from(self.players), 0);
                    }
                    self.owing = true;
                    let mut heard = 0;
                    for &(p, step) in &acks {
                        match p {
                            NUMBER => peer.numbered(step),
                            HEARD => heard = step,
                            MISSING if peer.says_heard(heard, step) => self.careful = Instant::now() + HOLD,
                            _ => {}
                        }
                        if p == self.me {
                            peer.acked = peer.acked.max(step);
                        }
                        if let Some(held) = peer.acks.get_mut(usize::from(p)) {
                            *held = (*held).max(step);
                        }
                    }
                    gone::let_go(peer.left.filter(|_| player == datagram.from), first, actions, &mut values);
                    'given: {
                        let Some(rollback) = &mut self.rollback else { break 'given };
                        // A peer's own player's inputs, or a dropped player's that another
                        // peer passes on.
                        let relayed = datagram.from == 0
                            || self.peers.iter().any(|other| other.number == player && other.left.is_some());
                        // A late joiner's own seat, at rest before its step: the host's to give.
                        let rested = datagram.from == 0 && self.open.contains_key(&self.me);
                        if actions == 0
                            || (player != datagram.from && !relayed)
                            || (player == self.me && !rested)
                        {
                            break 'given;
                        }
                        for (k, step_values) in values.chunks(usize::from(actions)).enumerate() {
                            let step = first + k as u64;
                            rollback.give(step, PlayerId(player), step_values)?;
                            // Kept only while a third peer may lack it and has to be passed it.
                            if gone::lacked(&self.peers, player, step)
                                && !self.kept.contains_key(&(player, step))
                            {
                                self.kept.insert((player, step), step_values.to_vec());
                            }
                        }
                    }
                    self.spare = (values, acks);
                }
                Message::Chunk { number, bytes } => self.chunk(number, bytes),
                Message::Joined { player, from, address } => {
                    self.took_seat(player, from, SocketAddr::V4(address))
                }
                Message::Gone { player, from } => {
                    // A decision about this player's seat before it came back to it is old.
                    // A decision about a seat from before its player came back to it is old.
                    let stale = self.open.get(&player).is_some_and(|back| from < *back);
                    if player == self.me && !stale {
                        self.cut_off.get_or_insert(from);
                        self.link.answering().last.clear(); // No one's to play now (`link.rs`).
                    } else if !stale {
                        if let Some(gone) = self.peers.iter_mut().find(|other| other.number == player) {
                            if gone.left.is_none() {
                                gone.left = Some(from);
                                gone.left_at = Some(Instant::now());
                            }
                        }
                    }
                }
                Message::Sum { step, sum } => {
                    self.theirs.insert((step, datagram.from), sum);
                }
                Message::Parts { step, total, parts: theirs } => {
                    self.their_parts.extend(theirs);
                    if self.their_parts.len() >= usize::from(total) {
                        self.named(step, datagram.from);
                    }
                }
                Message::Values { step, part, values } => self.valued(session, step, &part, &values),
                Message::Written { step, said } => {
                    if let Some(desync) = self.desync.as_mut().filter(|desync| desync.step == step) {
                        desync.written_there = Some(said).filter(|said| said != "null");
                    }
                }
                Message::Bye { from } => {
                    if let Some(peer) = self.peers.iter_mut().find(|peer| peer.number == datagram.from) {
                        if peer.left.is_none() {
                            peer.left = Some(from);
                            peer.left_at = Some(Instant::now());
                        }
                    }
                }
                _ => {}
            }
        }
        let _ = session;
        Ok(heard)
    }

    /// Every part of the other world after `step` is in: names the first that differs,
    /// and for a field asks for its values by sending ours.
    fn named(&mut self, step: u64, from: u8) {
        let theirs = std::mem::take(&mut self.their_parts);
        let Some(world) = self.rollback.as_ref().and_then(|rollback| rollback.marked(step)) else { return };
        let ours = parts::parts(world);
        let Some(part) = parts::first_differing(&ours, &theirs) else { return };
        let values = parts::values(world, &part);
        if self.desync.is_none() {
            self.since = Some(Instant::now());
            let here = self.rollback.as_ref().and_then(|rollback| rollback.sum(step)).unwrap_or(0);
            self.desync = Some(Desync::at(step, from, here, 0));
        }
        if let Some(desync) = &mut self.desync {
            desync.part = Some(part.clone());
        }
        // The other side names it from our parts.
        self.send_parts(step, from);
        if let Some(address) = self.peers.iter().find(|peer| peer.number == from).map(|peer| peer.address) {
            let values = values.into_iter().take(40).collect();
            let message = Message::Values { step, part, values };
            self.link.send(address, wire::write(self.session, self.me, &message));
            self.link.flush();
        }
    }

    /// The other world's values of the part that differs: names the first thing whose
    /// value differs.
    fn valued(&mut self, session: &Session, step: u64, part: &str, theirs: &[(String, String)]) {
        let Some(world) = self.rollback.as_ref().and_then(|rollback| rollback.marked(step)) else { return };
        let ours = parts::values(world, part);
        let Some(desync) = &mut self.desync else { return };
        desync.part = Some(part.to_owned());
        let Some((thing, value, there)) = ours.iter().find_map(|(thing, value)| {
            let there = theirs.iter().find(|(other, _)| other == thing).map(|(_, value)| value);
            (there != Some(value)).then(|| (thing.clone(), value.clone(), there.cloned()))
        }) else {
            return;
        };
        desync.thing = Some(thing.clone());
        desync.value_here = Some(value);
        desync.value_there = there;
        // Who wrote it here, played again from the moment before with blame on; told to
        // the other peer, which names its own.
        #[cfg(feature = "protocol")]
        let written = self
            .rollback
            .as_ref()
            .and_then(|rollback| super::blame::written(session, rollback, step, part, &thing))
            .map(|writer| writer.to_string());
        // A program with no protocol has no blame to ask.
        #[cfg(not(feature = "protocol"))]
        let written: Option<String> = {
            let _ = session;
            None
        };
        let said = written.clone().unwrap_or_else(|| "null".to_owned());
        if let Some(desync) = &mut self.desync {
            desync.written_here = written;
        }
        let peer = self.desync.as_ref().map_or(0, |desync| desync.peer);
        if let Some(address) = self.peers.iter().find(|other| other.number == peer).map(|other| other.address)
        {
            let message = Message::Written { step, said };
            self.link.send(address, wire::write(self.session, self.me, &message));
            self.link.flush();
        }
    }

    /// Says goodbye: our player's input is at rest from the step after the last one
    /// given. What the others have not acknowledged of our inputs is sent with it, three
    /// times, so a lost datagram does not leave them waiting, and what the link holds back
    /// is let go before the socket closes.
    pub(crate) fn leave(&mut self) {
        // A peer the others dropped has nothing to say: its inputs are not theirs to play.
        if self.said_bye || self.cut_off.is_some() {
            return;
        }
        self.said_bye = true;
        #[cfg(feature = "relayed")]
        if self.at.is_some() {
            return self.leave_seated();
        }
        let bye = wire::write(self.session, self.me, &Message::Bye { from: self.given + 1 });
        for _ in 0..3 {
            self.send_inputs();
            for peer in self.peers.iter().filter(|peer| peer.left.is_none()) {
                self.link.send(peer.address, &bye);
            }
            self.link.flush();
        }
        let end = Instant::now();
        while end.elapsed() < self.link.longest() + Duration::from_millis(20) {
            self.link.flush();
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Drop for Net {
    /// A peer that goes, however it goes, says goodbye.
    fn drop(&mut self) {
        if self.rollback.is_some() || self.link.room().is_some() {
            self.leave();
        }
    }
}
