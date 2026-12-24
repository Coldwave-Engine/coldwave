//! How a session plays in a relay's room (`Net::tick_seated`). The relay rules every
//! player's input of every step, this one's too, and keeps the time (`clock.rs`); so where
//! a session among peers waits for each of them, this one waits for nobody:
//!
//! - **What is known.** Each `RUNS` of the relay's brings every seat's ruled inputs since
//!   the last. This player's own are a guess until they come back ruled
//!   ([`Rollback::guess`]): nearly always as they were given, else (they came too late) as
//!   the relay had them, and the steps since are played again.
//! - **When to give.** Each `RUNS` says how many steps early this player's newest input
//!   came. Too late, or not given yet when the relay ruled it, and the next is given past
//!   what is ruled at once ([`AtRelay::extra`] steps ahead); then the clock runs a tenth
//!   faster and plays each of those steps further past instead ([`Net::pace_seated`]): what
//!   the network takes is then predicted, not felt, but for the few steps a slow machine
//!   cannot afford to play again (`afford.rs`). The steps the relay ruled since are
//!   played at once: nobody gains by seeing them late.
//! - **Coming late, or back.** Behind by the inputs alone, a session plays them as fast as
//!   it can, silently. Behind what the relay holds, or new to a game under way, it asks for
//!   the game's moment (`Hello`), which another player sends through the relay
//!   ([`Supply`]) as a host sends it to a late joiner (`net/join.rs`), and goes on from
//!   there; from the first of its inputs to come in time the seat is its player's.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use frost_core::PlayerId;

use super::afford::Afford;
use super::wire::{self as relay_wire, Run, Said};
use super::SEATS;
use crate::error::RemoteError;
use crate::net::join::{too_large, Download, Joined};
use crate::net::live::PACE;
use crate::net::peer::{Desync, Hands, Net, MOST_STEPS};
use crate::net::refused;
use crate::net::rollback::{away, row, Rollback};
use crate::net::transport::RELAY;
use crate::net::wire::{self, Message, AGAIN, CHUNK};
use crate::session::Session;

/// How early an input should be, in steps, once it had come too late.
const SPARE: i64 = 3;
/// The most steps an input is given ahead of the project's `delay`.
const MOST_EXTRA: u64 = 40;
/// How long inputs must have come early before they are given a step less ahead.
const STEADY: Duration = Duration::from_secs(2);
/// How often a session with nothing new to say asks for what it lacks, and how often one
/// that lacks nothing says it is there.
const ASK_EVERY: Duration = Duration::from_millis(8);
const ALIVE: Duration = Duration::from_millis(50);
/// How long after its newest input a session still counts as giving them: two steps.
const GIVING: Duration = Duration::from_millis(34);
/// How often the relay is told to send again what did not come, and the moment asked for.
const AGAIN_EVERY: Duration = Duration::from_millis(60);
const HELLO_EVERY: Duration = Duration::from_millis(250);
/// The most words of the page's that wait for the relay.
#[cfg(feature = "page")]
const MOST_WORDS: usize = 8;
/// How long a turn plays steps to catch up.
const CATCH_FOR: Duration = Duration::from_millis(10);
/// How long "left" is said, and a silence before it is said.
const SAY_LEFT: Duration = Duration::from_secs(3);
/// How old a moment may be for one who asks for it now, and how long after it was last
/// asked for it is kept.
const FRESH: Duration = Duration::from_secs(4);
const KEPT: Duration = Duration::from_secs(3);
/// The chunks of a moment sent a millisecond, and at once: just under a megabyte a second,
/// which a home line sends beside its player's inputs.
const CHUNKS: (f64, f64) = (0.8, 16.0);

/// What a session keeps of its seat: see the top of this file.
pub(crate) struct AtRelay {
    /// The newest step of each seat it holds every ruled input up to.
    known: [u64; SEATS],
    /// The seats a person plays, a bit each, and who left last.
    here: u32,
    pub(crate) left: Option<(u8, Instant)>,
    /// Whether it plays with the others, or behind them, to catch up; and the step the relay
    /// had ruled every person's input to when it last said.
    caught: bool,
    ruled: u64,
    /// Whether the game's moment is on its way here.
    pub(crate) fetching: bool,
    /// Since when, until it is played with the others, and when it was last asked for.
    asked: Option<(Instant, Instant)>,
    /// Whether a run came that began past what is known, and when the relay was last told.
    lacking: bool,
    told: Instant,
    /// The steps past the project's `delay` this player's input is given ahead; how early
    /// one was at least lately; since when; and the step only inputs after which count.
    pub(in crate::net) extra: u64,
    least: i64,
    since: Instant,
    judged: u64,
    /// How many of those stay, since this machine could not play them again in time.
    afford: Afford,
    /// The newest step of this player's the relay heard.
    newest: u64,
    supply: Option<Supply>,
    /// What this player's page said that the relay has not taken (`words.rs`), how many it has,
    /// when the first was last sent, and what it said of one it did not take.
    #[cfg(feature = "page")]
    words: std::collections::VecDeque<Vec<u8>>,
    #[cfg(feature = "page")]
    taken: u32,
    #[cfg(feature = "page")]
    said: Option<Instant>,
    #[cfg(feature = "page")]
    untaken: Option<String>,
    /// Whether this player ever caught up: what the game said before that, when it ran
    /// already, was none of theirs.
    #[cfg(feature = "page")]
    came: bool,
    /// What a `RUNS` is read into.
    values: Vec<f32>,
    runs: Vec<Run>,
}

/// The game's moment on its way to whoever comes in late.
struct Supply {
    step: u64,
    bytes: u64,
    chunks: Vec<Vec<u8>>,
    /// The chunks to send, by number.
    queue: BTreeSet<u32>,
    made: Instant,
    heard: Instant,
    /// How many may go now, and when that was last counted.
    may: f64,
    counted: Instant,
}

impl AtRelay {
    pub(crate) fn new() -> Self {
        let now = Instant::now();
        Self {
            known: [0; SEATS],
            here: 0,
            left: None,
            caught: false,
            ruled: u64::MAX,
            fetching: false,
            asked: None,
            lacking: false,
            told: now,
            extra: 0,
            least: i64::MAX,
            since: now,
            judged: 0,
            afford: Afford::new(now),
            newest: 0,
            supply: None,
            #[cfg(feature = "page")]
            words: Default::default(),
            #[cfg(feature = "page")]
            taken: 0,
            #[cfg(feature = "page")]
            said: None,
            #[cfg(feature = "page")]
            untaken: None,
            #[cfg(feature = "page")]
            came: false,
            values: Vec::new(),
            runs: Vec::new(),
        }
    }

    /// It stands at a step, everything up to it known: the game's beginning, or a moment.
    pub(crate) fn stands_at(&mut self, step: u64) {
        self.known = [step; SEATS];
        (self.caught, self.ruled, self.fetching) = (false, u64::MAX, false);
        self.look_again(step);
    }

    /// Judges how early this player's inputs come from step `after` on anew.
    fn look_again(&mut self, after: u64) {
        (self.judged, self.least, self.since) = (after, i64::MAX, Instant::now());
    }

    /// Gives inputs further ahead, or less, by how early the relay says they came.
    fn judge(&mut self, said: Said, given: u64) {
        (self.newest, self.ruled) = (self.newest.max(said.newest), said.ruled);
        if said.newest <= self.judged || !self.caught {
            return;
        }
        if said.early < 1 {
            let more = (SPARE - said.early) as u64;
            self.extra = (self.extra + more).min(MOST_EXTRA);
            return self.look_again(given);
        }
        self.least = self.least.min(said.early);
        if self.since.elapsed() >= STEADY {
            let less = (self.least - SPARE - 1).max(0) as u64;
            if self.extra.min(less) > 0 {
                // All of it: a step less every two seconds would be felt for half a minute.
                self.extra -= self.extra.min(less);
                return self.look_again(given);
            }
            (self.least, self.since) = (i64::MAX, Instant::now());
        }
    }
}

impl Net {
    /// One turn of play in a relay's room, as [`Net::tick`] is among peers.
    pub(in crate::net) fn tick_seated(
        &mut self,
        session: &mut Session,
        hands: Hands,
        target: u64,
        play: bool,
    ) -> Result<bool, RemoteError> {
        self.hear(session)?;
        if self.waits()? {
            self.link.flush();
            return Ok(false);
        }
        if self.rollback.is_none() && !self.at().fetching {
            let late = self.link.room().is_some_and(|(room, _)| room.late);
            self.at().fetching = late;
            if !late {
                self.begin(session, hands)?;
                let step = self.given;
                self.at().stands_at(step);
            }
        }
        if self.at().fetching && !self.fetch_seated(session, hands)? {
            self.link.flush();
            return Ok(false);
        }
        let moved = self.play_seated(session, hands, target, play)?;
        // Once a frame, for `frost.timings()` and a profile.
        if !play {
            frost_profile::count("net.delay", self.delay());
            let lead = self.rollback.as_ref().map_or(0, |rollback| rollback.played() - rollback.confirmed());
            frost_profile::count("net.lead", lead);
        }
        self.send_seated();
        self.sum_seated();
        #[cfg(feature = "page")]
        self.say_seated();
        self.supply();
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

    fn at(&mut self) -> &mut AtRelay {
        self.at.as_mut().expect("a seat in a relay's room")
    }

    /// Reads what the relay sent.
    fn hear(&mut self, session: &mut Session) -> Result<(), RemoteError> {
        let mut buffer = [0_u8; 2048];
        while let Some((n, _)) = self.link.receive(&mut buffer) {
            self.heard = Instant::now();
            let bytes = &buffer[..n];
            if wire::kind(bytes) == Some(relay_wire::RUNS) {
                self.heard_runs(bytes)?;
                continue;
            }
            if let Some((_, _, room)) = relay_wire::read_room(bytes) {
                // Too far behind for the inputs alone: the game's moment, anew.
                self.at().fetching |= room.late && self.rollback.is_some();
                continue;
            }
            if let Some((step, player)) = relay_wire::read_differs(bytes) {
                self.differs(step, player);
                continue;
            }
            let Some(datagram) = wire::read(bytes).filter(|datagram| datagram.session == self.session) else {
                continue;
            };
            match datagram.message {
                Message::Hello { .. } => self.asked_for_moment(session),
                Message::Missing { numbers } => {
                    if let Some(supply) = &mut self.at().supply {
                        supply.heard = Instant::now();
                        let all = supply.chunks.len() as u32;
                        supply.queue.extend(numbers.into_iter().filter(|number| *number < all));
                    }
                }
                Message::Seat { step, bytes, chunks, .. } if self.at().fetching => {
                    let known = self.download.as_ref().is_some_and(|download| download.is_of(step));
                    if !known {
                        self.download = Some(Box::new(Download::new(step, bytes, chunks)));
                        self.joined = Some(Joined {
                            player: self.me,
                            step,
                            bytes,
                            chunks: u64::from(chunks),
                            ..Joined::default()
                        });
                    }
                }
                Message::Chunk { number, bytes } => self.chunk(number, bytes),
                #[cfg(feature = "page")]
                Message::Refuse { code, problem } if code == "E0585" => {
                    self.at().untaken = Some(format!("{code}: the relay refused what the page brought: {problem} The game goes on without it."));
                }
                Message::Refuse { code, problem } if code == "E0549" => {
                    return Err(refused("E0549", problem));
                }
                Message::Refuse { code, problem } if self.at().fetching => {
                    return Err(refused(if code == "E0568" { "E0568" } else { "E0567" }, problem));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Takes the ruled inputs of a `RUNS`.
    fn heard_runs(&mut self, bytes: &[u8]) -> Result<(), RemoteError> {
        let (given, me, players) = (self.given, self.me, self.players);
        let (Some(at), Some(rollback)) = (self.at.as_mut(), self.rollback.as_mut()) else { return Ok(()) };
        let width = rollback.width();
        let AtRelay { known, here, left, lacking, values, runs, .. } = &mut **at;
        let Some(said) = relay_wire::read_runs(bytes, width as u16, values, runs)
            .filter(|said| said.session == self.session)
        else {
            return Ok(());
        };
        // As far ahead as a rollback takes them.
        let most = rollback.played() + super::super::rollback::MOST_AHEAD;
        for run in runs.iter().filter(|run| run.player < players) {
            let known = &mut known[usize::from(run.player)];
            if run.first > *known + 1 {
                *lacking = true;
                continue;
            }
            for (step, row) in (run.first..=most).zip(values[run.at..].chunks_exact(width).take(run.steps)) {
                if step > *known {
                    #[cfg(feature = "page")]
                    if let Some((from, to)) = run.word.filter(|_| step + 1 == run.first + run.steps as u64) {
                        if let Some(word) = super::page_word(run.player, &bytes[from..to]) {
                            rollback.say(step, word);
                        }
                    }
                    rollback.give(step, PlayerId(run.player), row)?;
                    *known = step;
                    let seat = 1 << run.player;
                    if !away(row) {
                        *here |= seat;
                    } else if *here & seat != 0 {
                        *here &= !seat;
                        if run.player != me {
                            *left = Some((run.player, Instant::now()));
                        }
                    }
                }
            }
        }
        #[cfg(feature = "page")]
        if !at.words.is_empty() && said.words == at.taken.wrapping_add(1) as u8 {
            at.words.pop_front();
            (at.taken, at.said) = (at.taken.wrapping_add(1), None);
        }
        at.judge(said, given);
        Ok(())
    }

    /// Takes what this player's page said, of a kind (`relay/wire.rs`), to give the relay.
    /// Peers who meet without one exchange inputs alone.
    #[cfg(feature = "page")]
    pub(crate) fn says(&mut self, kind: u8, bytes: Vec<u8>) -> Result<(), RemoteError> {
        let Some(at) = self.at.as_mut() else { return Ok(()) };
        if at.words.len() >= MOST_WORDS {
            return Err(refused(
                "E0544",
                format!("{MOST_WORDS} words of the page's wait for the relay, which takes one a second: say less."),
            ));
        }
        at.words.push_back([vec![kind], bytes].concat());
        Ok(())
    }

    /// Whether this player takes a seat now and has not caught up.
    #[cfg(feature = "page")]
    pub(crate) fn comes_in(&self) -> bool {
        self.at.as_ref().is_some_and(|at| !at.came)
    }

    /// Takes why the relay did not take a token the page brought.
    #[cfg(feature = "page")]
    pub(crate) fn page_untaken(&mut self) -> Option<String> {
        self.at.as_mut()?.untaken.take()
    }

    /// Sends the relay the word whose turn it is, until it says it took it.
    #[cfg(feature = "page")]
    fn say_seated(&mut self) {
        let Some(at) = self.at.as_mut().filter(|at| at.caught) else { return };
        let Some(word) = at.words.front() else { return };
        if at.said.is_none_or(|said| said.elapsed() >= HELLO_EVERY) {
            relay_wire::write_word(&mut self.bytes, self.session, self.me, at.taken.wrapping_add(1), word);
            at.said = Some(Instant::now());
            self.link.send(RELAY, &self.bytes);
        }
    }

    /// The relay found the worlds to differ at a step, and whose.
    fn differs(&mut self, step: u64, player: u8) {
        if self.desync.is_some() {
            return;
        }
        let here = self.rollback.as_ref().and_then(|rollback| rollback.sum(step)).unwrap_or(0);
        self.since = Some(Instant::now());
        self.desync = Some(Desync::at(step, player, here, 0));
    }

    /// Fetches the game's moment: true once it is in and the game goes on from it.
    fn fetch_seated(&mut self, session: &mut Session, hands: Hands) -> Result<bool, RemoteError> {
        let now = Instant::now();
        let (since, last) = *self.at().asked.get_or_insert((now, now - HELLO_EVERY));
        // Silent as long as the game waits for a silent player: nobody is there to send it.
        let stuck = self.download.as_ref().map_or(since, |download| download.news());
        if stuck.elapsed() > self.drop_after {
            return Err(refused(
                "E0549",
                "no other player sent the game as it stands: ask for a room again.".to_owned(),
            ));
        }
        if self.download.as_ref().is_none_or(|download| download.news().elapsed() > KEPT)
            && last.elapsed() >= HELLO_EVERY
        {
            self.at().asked = Some((since, now));
            let hello = Message::Hello { files: self.files, engine: String::new(), token: 0 };
            self.link.send(RELAY, wire::write(self.session, self.me, &hello));
        }
        let landed = self.fetch(session, hands)?;
        if let Some(step) = landed {
            self.download = None;
            self.at().stands_at(step);
        }
        Ok(landed.is_some())
    }

    /// The newest step whose every ruled input is known here.
    fn known_all(&self) -> u64 {
        let known = self.at.as_ref().map_or(&[][..], |at| &at.known[..usize::from(self.players)]);
        known.iter().copied().min().unwrap_or(0)
    }

    /// Gives this player's input and plays: one step, or as many as catch up in
    /// [`CATCH_FOR`] while behind.
    fn play_seated(
        &mut self,
        session: &mut Session,
        hands: Hands,
        target: u64,
        play: bool,
    ) -> Result<bool, RemoteError> {
        let (known, window) = (self.known_all(), self.plan.window);
        let me = usize::from(self.me);
        let rollback = self.rollback.as_mut().expect("begun or landed");
        let at = self.at.as_mut().expect("a seat in a relay's room");
        if known > rollback.played() + window {
            at.caught = false;
        }
        if play {
            let (began, behind) = (Instant::now(), rollback.played());
            // One that plays with the others keeps their time: what is late now, not what they
            // gave ahead of it.
            let due = if at.caught { known.min(at.ruled) } else { known };
            rollback.quiet(!at.caught);
            while rollback.played() + 1 < due.min(target) && began.elapsed() < CATCH_FOR {
                if !rollback.advance(session)? {
                    break;
                }
            }
            rollback.quiet(false);
            at.extra = at.extra.saturating_sub(rollback.played() - behind);
            if !at.caught && known >= at.ruled && rollback.played() + 1 >= known {
                at.caught = true;
                #[cfg(feature = "page")]
                if !std::mem::replace(&mut at.came, true) && at.ruled > window {
                    rollback.take_said();
                }
                at.look_again(self.given.max(rollback.played()));
                let asked = at.asked.take();
                if let (Some((since, _)), Some(joined)) = (asked, &mut self.joined) {
                    joined.from = Some(rollback.played() + 1);
                    joined.ms = Some(since.elapsed().as_millis() as u64);
                }
            }
        }
        if !at.caught {
            return Ok(false);
        }
        // The relay ruled steps this player has not given: it hears nothing in time, and so says
        // nothing of how early it comes. The next is given past what it ruled.
        if at.known[me] > self.given {
            let ahead = (at.known[me] + SPARE as u64).saturating_sub(rollback.played() + self.plan.delay);
            at.extra = at.extra.max(ahead).min(MOST_EXTRA);
            at.look_again(at.known[me]);
        }
        // What the relay ruled is given, and a step played already has no input to give.
        self.given = self.given.max(at.known[me]).max(rollback.played());
        let upto = target.min(rollback.played() + 1 + self.plan.delay + at.extra);
        while self.given < upto {
            let step = self.given + 1;
            let values: Vec<f32> = match hands {
                Hands::Recorded => {
                    let mut frame = session.game.played.clone();
                    crate::game::recorded_into(&session.game.recording, step - 1, &mut frame);
                    row(&frame, PlayerId(self.me)).collect()
                }
                Hands::Held => session.held_by(PlayerId(self.me)),
            };
            rollback.guess(step, PlayerId(self.me), values);
            self.given = step;
            // Held input is what the keys hold now: one step's worth a turn.
            if hands == Hands::Held {
                self.gave = true;
                break;
            }
        }
        // Not as far ahead yet as it means to be, a step a turn: how early these come says
        // nothing of how early they will.
        if hands == Hands::Held && self.given < upto {
            at.look_again(self.given);
        }
        if play && rollback.played() < target {
            return rollback.advance(session);
        }
        rollback.settle(session)?;
        Ok(false)
    }

    /// Sends the relay this player's inputs it has not ruled, and what is known here: once a
    /// step, or sooner while something is lacking.
    fn send_seated(&mut self) {
        let Some(rollback) = &self.rollback else { return };
        let at = self.at.as_mut().expect("a seat in a relay's room");
        let first = at.known[usize::from(self.me)] + 1;
        let idle = self.told_at.elapsed() >= GIVING;
        let waits = !at.caught || at.lacking || (idle && (first <= self.given || self.stalled.is_some()));
        let since = self.sent.elapsed();
        if self.given == self.told && since < if waits { ASK_EVERY } else { ALIVE } {
            return;
        }
        let me = PlayerId(self.me);
        let (mut values, mut acks) = std::mem::take(&mut self.spare);
        acks.clear();
        acks.extend((0..self.players).map(|seat| (seat, at.known[usize::from(seat)])));
        if at.lacking && at.told.elapsed() >= AGAIN_EVERY {
            acks.push((AGAIN, 0));
            (at.lacking, at.told) = (false, Instant::now());
        }
        // One that caught up has none for the steps it played behind the others.
        let first = (first..=self.given).find(|step| rollback.guessed(*step, me).is_some());
        let first = first.unwrap_or(self.given + 1);
        values.clear();
        for step in first..=self.given.min(first + MOST_STEPS - 1) {
            values.extend_from_slice(rollback.guessed(step, me).unwrap_or_default());
        }
        let inputs = wire::Input {
            player: self.me,
            first,
            actions: rollback.width() as u16,
            values: &values,
            acks: &acks,
            played: rollback.played(),
        };
        wire::write_input(&mut self.bytes, self.session, self.me, &inputs);
        self.link.send(RELAY, &self.bytes);
        self.spare = (values, acks);
        let now = Instant::now();
        if self.given > self.told {
            self.told_at = now;
        }
        (self.told, self.sent) = (self.given, now);
    }

    /// Sends the relay the checksum of each confirmed step that is a multiple of
    /// `sync_every`: it compares them.
    fn sum_seated(&mut self) {
        let Some(rollback) = &self.rollback else { return };
        let every = self.plan.sync_every;
        while self.summed + every <= rollback.confirmed() {
            self.summed += every;
            if let Some(sum) = rollback.sum(self.summed) {
                let message = Message::Sum { step: self.summed, sum };
                self.link.send(RELAY, wire::write(self.session, self.me, &message));
            }
        }
    }

    /// See [`Session::net_pace`]: one step more while this player's inputs are given further
    /// ahead than the project asks and there is room to play further past the confirmed step
    /// instead, which it then does; one less where this machine cannot afford that, and while
    /// it is ahead of the others.
    pub(in crate::net) fn pace_seated(&mut self) -> i8 {
        let (Some(at), Some(rollback)) = (&mut self.at, &mut self.rollback) else { return 0 };
        let spent = rollback.take_spent();
        if !at.caught {
            return 0;
        }
        let lead = rollback.played() - rollback.confirmed();
        at.afford.judge(&spent, PACE as u32, Instant::now());
        match at.extra.cmp(&at.afford.delay) {
            Ordering::Greater => {
                let room = lead + 4 < self.plan.window;
                at.extra -= u64::from(room);
                return i8::from(room);
            }
            Ordering::Less => {
                at.extra += 1;
                return -1;
            }
            Ordering::Equal => {}
        }
        // The middle one of where the persons are, this one among them; the earlier of two.
        let (mut persons, mut n) = ([0; SEATS], 0);
        for seat in (0..usize::from(self.players)).filter(|seat| at.here & 1 << seat != 0) {
            persons[n] = if seat == usize::from(self.me) { at.newest } else { at.known[seat] };
            n += 1;
        }
        persons[..n].sort_unstable();
        let middle = persons[n.saturating_sub(1) / 2];
        -i8::from(at.newest > middle + 2)
    }

    /// Another player, come in late, asks for the game as it stands: the confirmed moment,
    /// one for all who ask within a while.
    fn asked_for_moment(&mut self, session: &Session) {
        let players = self.players;
        let at = self.at.as_mut().expect("a seat in a relay's room");
        if at.fetching || !at.caught {
            return;
        }
        let now = Instant::now();
        if at.supply.as_ref().is_none_or(|supply| now - supply.made > FRESH) {
            let Some((step, kept)) = self.rollback.as_ref().and_then(Rollback::confirmed_moment) else {
                return;
            };
            let bytes = session.moment_to_join(kept);
            if let Some(problem) = too_large(bytes.len()) {
                let message = Message::Refuse { code: "E0568".to_owned(), problem };
                self.link.send(RELAY, wire::write(self.session, self.me, &message));
                return;
            }
            let chunks: Vec<Vec<u8>> = bytes.chunks(CHUNK).map(<[u8]>::to_vec).collect();
            at.supply = Some(Supply {
                step,
                bytes: bytes.len() as u64,
                queue: (0..chunks.len() as u32).collect(),
                chunks,
                made: now,
                heard: now,
                may: CHUNKS.1,
                counted: now,
            });
        }
        let supply = at.supply.as_mut().expect("made above");
        supply.heard = now;
        let message = Message::Seat {
            peer: self.me,
            players,
            step: supply.step,
            bytes: supply.bytes,
            chunks: supply.chunks.len() as u32,
            peers: Vec::new(),
            token: 0,
        };
        self.link.send(RELAY, wire::write(self.session, self.me, &message));
    }

    /// Sends the chunks of a moment whose turn it is.
    fn supply(&mut self) {
        let Some(supply) = self.at.as_mut().and_then(|at| at.supply.as_mut()) else { return };
        let now = Instant::now();
        if now - supply.heard > KEPT {
            self.at().supply = None;
            return;
        }
        let since = (now - supply.counted).as_secs_f64() * 1000.0;
        supply.may = (supply.may + since * CHUNKS.0).min(CHUNKS.1);
        supply.counted = now;
        while supply.may >= 1.0 {
            let Some(number) = supply.queue.pop_first() else { break };
            let message = Message::Chunk { number, bytes: supply.chunks[number as usize].clone() };
            if !self.link.send(RELAY, wire::write(self.session, self.me, &message)) {
                // The line is full: next turn.
                supply.queue.insert(number);
                break;
            }
            supply.may -= 1.0;
        }
    }

    /// Says goodbye: the relay has every input of this player's it is sent, and the seat is
    /// no person's from the next step on. Three times, so a lost datagram leaves no one
    /// waiting; a relay's line takes them at once, and a page may not wait.
    pub(in crate::net) fn leave_seated(&mut self) {
        for _ in 0..3 {
            self.told = 0;
            self.send_seated();
            self.link.send(RELAY, wire::write(self.session, self.me, &Message::Bye { from: self.given + 1 }));
        }
        self.link.flush();
        std::thread::sleep(self.link.longest());
        self.link.flush();
    }

    /// Who left lately, what is fetched and how long the relay has said nothing, in words.
    pub(in crate::net) fn words_seated(&self) -> Option<String> {
        let at = self.at.as_ref()?;
        if at.fetching {
            return Some(self.fetching().unwrap_or_else(|| "asking the others for the game".to_owned()));
        }
        if let Some((player, _)) = at.left.filter(|(_, when)| when.elapsed() < SAY_LEFT) {
            return Some(format!("player {} left", player + 1));
        }
        let (_, silent) = self.link.room()?;
        (silent >= SAY_LEFT).then(|| format!("the relay has not answered for {} s", silent.as_secs()))
    }
}
