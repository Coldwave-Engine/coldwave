//! The rollback core, with no network: a game played ahead of the inputs it has, each
//! missing input predicted, and played again from the moment before a step whose real
//! input turned out to differ from what was predicted.
//!
//! It keeps the moments it may have to go back to (`Game::keep_to_replay`, at most one a step
//! of the window, outside the shelf `game.snapshot` keeps): after the confirmed step, after
//! each step played for the first time, and after the steps played again. While guesses are
//! wrong again and again, the last of these is so only of the one before anybody's first
//! guess, the one after it, the newest, and those somebody asks for: the others are played
//! over soon, and a moment costs most of what a step does. One before each player's first
//! guess was seven a frame in a room of eight, for one step played again less in thirty.
//! Where the guesses were right after all, the step whose moment is asked for is played once
//! more. And, for each step not confirmed, it keeps each player's real input once it is
//! given, the input the step was played with and the sounds it was heard to ask for. A step
//! is confirmed once every player's real input for it and for every step before it is given
//! and it was played with them: from then on it is never played again, its checksum is taken
//! if it is asked for, and the newest confirmed step's moment is the oldest one kept.
//!
//! A prediction is the player's newest real input of an earlier step, repeated (at rest
//! when there is none). Putting back is `Game::put_back`: the world, the physics, the
//! clock, the held input and the input so far. The session's sound is not put back: a
//! step played again asks again for what it asked the first time, and only what it asks
//! for that was not heard at that step is played, late and from its start, once. A
//! sound a wrong prediction asked for that the corrected step does not is let finish:
//! the sounds a game plays once are short (a window is at most 16 steps, 267 ms), the
//! mixer has no voice to cut by name, and a sound cut short is heard as a click, which a
//! late one is not. A sound is known by its kind and its name, so a pan or a volume
//! worked out from a place that moved by a bit does not make it another sound.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use frost_core::{InputFrame, PageWord, PlayerId, SoundRequest, Value, World, Writer, WriterKind};

use crate::error::RemoteError;
use crate::session::Session;
use crate::snapshot::Kept;

/// The longest window a rollback keeps, in steps.
pub const MOST_WINDOW: u64 = 16;

/// A step no person played a seat at: these bits in every action, which no input has (they
/// are finite). It is played at rest, and `input.person` is false, for the game's own bot.
pub(crate) const AWAY: f32 = f32::from_bits(0x7FC0_A3A7);

/// Whether a step's input says that no person played it ([`AWAY`]).
pub(crate) fn away(row: &[f32]) -> bool {
    // The last is whether a pointer is held, a byte on the wire, and nobody holds one.
    let values = row.split_last().map_or(row, |(_, values)| values);
    !values.is_empty() && values.iter().all(|value| value.to_bits() == AWAY.to_bits())
}

/// How far ahead of the steps played an input may be given, in steps.
pub(super) const MOST_AHEAD: u64 = 600;

/// What a rollback has done, counted since it began.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counters {
    /// Steps played for the first time.
    pub steps: u64,
    /// Times the game was put back to play steps again.
    pub rollbacks: u64,
    /// Steps played again.
    pub replayed: u64,
    /// The most steps one rollback played again.
    pub deepest: u64,
    /// Real inputs that differed from what had been predicted for their step.
    pub wrong: u64,
    /// Times the next step could not be played: it would have been more than the window
    /// ahead of the confirmed step.
    pub stalls: u64,
    /// Sounds a step played again asked for that were not heard at that step: played late.
    pub late_sounds: u64,
    /// Sounds a step played again no longer asked for, heard already: let finish.
    pub stray_sounds: u64,
    /// Microseconds the slowest call to [`Rollback::advance`] took, a rollback in it.
    pub slowest_us: u64,
}

/// What a machine says of its player's step: the value of each action, and last whether it
/// holds their pointer captured (`input.captured`), 1 or 0: a peer cannot know that of
/// another's, and a script that reads it plays the same on all.
pub(super) fn row(frame: &InputFrame, player: PlayerId) -> impl Iterator<Item = f32> + '_ {
    let held = f32::from(u8::from(frame.captured(player)));
    frame.player(player).iter().copied().chain([held])
}

/// Puts what [`row`] says of a player's step in `frame`.
pub(super) fn put_row(frame: &mut InputFrame, player: PlayerId, row: &[f32]) {
    let actions = frame.player(player).len();
    frame.set_player(player, &row[..actions.min(row.len())]);
    frame.set_captured(player, row.get(actions).is_some_and(|held| *held != 0.0));
}

/// A confirmed step's input and what pages said at it.
#[cfg(feature = "protocol")]
type Played<'a> = (&'a InputFrame, &'a [PageWord]);

/// One step that is not confirmed yet.
struct Slot {
    /// Each player's real input, once given.
    given: Vec<Option<Vec<f32>>>,
    /// One player's input as this machine gave it, until it comes back as it counts
    /// ([`Rollback::guess`]).
    guess: Option<(u8, Vec<f32>)>,
    /// What the players' pages said at it, by player, as a relay gave it (`page.rs`).
    words: Vec<PageWord>,
    /// What the game said to its page in its last play.
    #[cfg(feature = "page")]
    said: Vec<frost_core::PageSaid>,
    /// The input it was last played with; `None` until it is played.
    played: Option<InputFrame>,
    /// The sounds heard at this step, in any of its plays.
    heard: Vec<SoundRequest>,
    /// What the last play asked for that is among them.
    asked: usize,
}

/// What playing came to for a while.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Spent {
    pub time: Duration,
    /// Steps played, new and again.
    pub plays: u32,
    /// Steps in which a player did what would have been guessed wrong, played already or not.
    pub surprises: u32,
}

/// See the top of this file.
pub struct Rollback {
    window: u64,
    players: u8,
    /// The session's step count when the rollback began.
    base: u64,
    /// The steps confirmed: every step up to this one.
    confirmed: u64,
    /// The steps played.
    played: u64,
    /// Steps `confirmed + 1` on, as far as an input was given or a step played.
    slots: VecDeque<Slot>,
    /// The moment after each step from `confirmed` to `played`, with its step.
    moments: VecDeque<(u64, Kept)>,
    /// Each player's input of the confirmed step: what is predicted when nothing newer
    /// is given.
    held: Vec<Vec<f32>>,
    /// Which values of a step are a pointer's motion: predicted to be none.
    motions: Vec<bool>,
    /// What this machine's player made that was ruled not to count, given with the next
    /// ([`Rollback::owe`]).
    #[cfg(any(feature = "relayed", test))]
    owed: Vec<f32>,
    /// What was shown of this machine's player's presses before their steps (`at_once.rs`).
    pub(super) early: super::at_once::Early,
    /// The earliest step played with an input that its real one differs from.
    dirty: Option<u64>,
    /// The checksum after each confirmed step, from `base + 1`: 0 for one not summed.
    sums: Vec<u64>,
    /// Whether only the steps that are compared are summed: see
    /// [`Rollback::sum_compared`].
    compared: bool,
    counters: Counters,
    /// Every this many steps, the world of the confirmed step is kept (0: never).
    every: u64,
    /// The moments kept so, newest last, the one the rollback began at first: what a
    /// peer compares when checksums differ, and plays again from to say who wrote a value.
    marks: VecDeque<(u64, Kept)>,
    /// Each confirmed step's input since the oldest mark, and what pages said at it: what is
    /// played again from it.
    inputs: VecDeque<(u64, InputFrame, Vec<PageWord>)>,
    /// What the game said to its page in confirmed steps, until the program takes it.
    #[cfg(feature = "page")]
    said: Vec<frost_core::PageSaid>,
    /// A step after which this side's world is changed on purpose (`net.desync`), and
    /// what is changed.
    tamper: Option<(u64, Tamper)>,
    /// Whether the world of each step is kept as it is confirmed, for
    /// [`Rollback::take_confirmed`].
    keep_confirmed: bool,
    confirmed_worlds: VecDeque<(u64, World)>,
    /// Every player's input of each step confirmed since a late joiner's moment, while one
    /// joins: what the host passes on to it (`net/join.rs`).
    log: Option<VecDeque<(u64, Vec<Vec<f32>>)>>,
    /// Whether the sounds a game plays once are let go: a session that plays many steps at
    /// once to catch up is not heard.
    quiet: bool,
    /// The steps played when a guess was last found wrong.
    wrong_at: Option<u64>,
    /// Whether the moment after every step is kept, those that will be played over too: what
    /// a test holds the others to.
    #[cfg(test)]
    pub(super) every_moment: bool,
    /// See [`Rollback::take_spent`]; the last step it counted a surprise in.
    spent: Spent,
    surprised: u64,
    /// How much longer than it takes each step is made to take: a slow machine.
    #[cfg(test)]
    pub(crate) slowed: Duration,
}

/// What `net.desync` changes: one number field of one thing, by one; or, left out, the
/// first thing with a `Transform` along x (the random source where there is none).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tamper {
    pub(crate) entity: Option<String>,
    pub(crate) component: Option<String>,
    pub(crate) field: Option<String>,
}

/// Guesses are wrong again and again while two wrong ones are no more steps apart than this:
/// then the moments of steps that will be played over are left out.
const OFTEN: u64 = 4;

/// How many worlds of checksum steps are kept.
const MARKS: usize = 4;

impl Rollback {
    /// Begins at the step the session stands at, keeping at most `window` steps (1 to
    /// [`MOST_WINDOW`]) ahead of the confirmed one. Refused (`E0544`) outside that. Every
    /// player's input is at rest until one is given.
    pub fn new(session: &Session, window: u64) -> Result<Self, RemoteError> {
        if !(1..=MOST_WINDOW).contains(&window) {
            return Err(super::refused(
                "E0544",
                format!("a rollback window is 1 to {MOST_WINDOW} steps, and {window} was asked for."),
            ));
        }
        let game = &session.game;
        let width = game.map.len() + 1;
        let base = game.time.steps();
        let mut moments = VecDeque::new();
        moments.push_back((base, game.keep_to_replay()));
        let mut marks = VecDeque::new();
        marks.push_back((base, game.keep_to_replay()));
        Ok(Self {
            window,
            players: game.players,
            base,
            confirmed: base,
            played: base,
            slots: VecDeque::new(),
            moments,
            held: (0..game.players).map(|_| vec![0.0; width]).collect(),
            motions: crate::project::motions(game.map.names(), &game.keys)
                .into_iter()
                .chain([false])
                .collect(),
            #[cfg(any(feature = "relayed", test))]
            owed: vec![0.0; width],
            early: Default::default(),
            dirty: None,
            sums: Vec::new(),
            compared: false,
            counters: Counters::default(),
            every: 0,
            marks,
            inputs: VecDeque::new(),
            #[cfg(feature = "page")]
            said: Vec::new(),
            tamper: None,
            keep_confirmed: false,
            confirmed_worlds: VecDeque::new(),
            log: None,
            quiet: false,
            wrong_at: None,
            #[cfg(test)]
            every_moment: false,
            spent: Spent::default(),
            surprised: 0,
            #[cfg(test)]
            slowed: Duration::ZERO,
        })
    }

    /// Sums only the steps [`Rollback::mark_every`] marks from now on: where nobody asks for
    /// the others, a pass over the whole world each step is for nothing.
    #[cfg(any(not(feature = "protocol"), test))]
    pub(crate) fn sum_compared(&mut self) {
        self.compared = true;
    }

    /// Keeps the world of every confirmed step that is a multiple of `every` (0: none),
    /// the last four: the moments whose checksums peers exchange.
    pub(crate) fn mark_every(&mut self, every: u64) {
        self.every = every;
    }

    /// The world after a step kept by [`Rollback::mark_every`].
    pub(crate) fn marked(&self, step: u64) -> Option<&World> {
        self.marks.iter().find(|(at, _)| *at == step).map(|(_, kept)| kept.world())
    }

    #[cfg(feature = "protocol")]
    /// The newest moment kept by [`Rollback::mark_every`] before `step`, with its step,
    /// and the confirmed input of every step after it up to `step`: what plays the game
    /// from there to `step` again.
    pub(crate) fn before(&self, step: u64) -> Option<(u64, &Kept, Vec<Played<'_>>)> {
        let (from, kept) = self.marks.iter().rev().find(|(at, _)| *at < step)?;
        let since = self.inputs.iter().filter(|(at, ..)| *at > *from && *at <= step);
        let inputs: Vec<_> = since.map(|(_, frame, words)| (frame, words.as_slice())).collect();
        (inputs.len() as u64 == step - from).then_some((*from, kept, inputs))
    }

    #[cfg(feature = "protocol")]
    /// What `net.desync` changes and after which step, when it was asked.
    pub(crate) fn tampered(&self) -> Option<&(u64, Tamper)> {
        self.tamper.as_ref()
    }

    /// The step it began after.
    pub(crate) fn base(&self) -> u64 {
        self.base
    }

    /// The moment of the confirmed step, with its step: what a late joiner is sent.
    pub(crate) fn confirmed_moment(&self) -> Option<(u64, &Kept)> {
        self.moments.iter().find(|(step, _)| *step == self.confirmed).map(|(step, kept)| (*step, kept))
    }

    /// Keeps every player's input of each step confirmed from now on, or (`false`) lets
    /// go of what was kept: see [`Rollback::input_of`].
    pub(crate) fn log_inputs(&mut self, on: bool) {
        self.log = on.then(VecDeque::new);
    }

    /// A player's real input of a step: from what was kept of the confirmed steps since
    /// [`Rollback::log_inputs`], or as given for a step not confirmed yet.
    pub(crate) fn input_of(&self, step: u64, player: PlayerId) -> Option<&[f32]> {
        if step > self.confirmed {
            return self.given(step, player);
        }
        let log = self.log.as_ref()?;
        let first = log.front()?.0;
        let (at, values) = log.get(usize::try_from(step.checked_sub(first)?).ok()?)?;
        (*at == step).then(|| values.get(usize::from(player.0)).map(Vec::as_slice)).flatten()
    }

    /// Keeps the world of each step as it is confirmed, for [`Rollback::take_confirmed`].
    pub(crate) fn keep_confirmed(&mut self) {
        self.keep_confirmed = true;
    }

    /// The worlds of the steps confirmed since the last call, oldest first.
    pub(crate) fn take_confirmed(&mut self) -> Vec<(u64, World)> {
        self.confirmed_worlds.drain(..).collect()
    }

    /// Has this side's world changed on purpose after `step`, every time that step is
    /// played: the first thing with a `Transform` is moved one unit along x (the random
    /// source is drawn from in a game with none). For a test that peers find it.
    pub(crate) fn tamper_at(&mut self, step: u64, what: Tamper) {
        self.tamper = Some((step, what));
    }

    /// How many values a player's step has: one for each action, and one more ([`Rollback::give`]).
    pub fn width(&self) -> usize {
        self.held.first().map_or(0, Vec::len)
    }

    /// The window, in steps.
    pub fn window(&self) -> u64 {
        self.window
    }

    /// The steps played: the step the game stands at.
    pub fn played(&self) -> u64 {
        self.played
    }

    /// The newest confirmed step.
    pub fn confirmed(&self) -> u64 {
        self.confirmed
    }

    /// The checksum after a confirmed step, while it is one of those since the rollback
    /// began.
    pub fn sum(&self, step: u64) -> Option<u64> {
        let at = step.checked_sub(self.base + 1)?;
        self.sums.get(at as usize).copied().filter(|sum| *sum != 0)
    }

    /// The checksum after every confirmed step since the rollback began, in order.
    pub fn sums(&self) -> &[u64] {
        &self.sums
    }

    /// What it has done.
    pub fn counters(&self) -> &Counters {
        &self.counters
    }

    /// The newest step this player's real input is given for, every step before it given
    /// too: what a peer acknowledges.
    pub fn given_through(&self, player: PlayerId) -> u64 {
        let p = usize::from(player.0);
        let run = self.slots.iter().take_while(|slot| slot.given.get(p).is_some_and(Option::is_some)).count();
        self.confirmed + run as u64
    }

    /// This player's real input for a step, while that step is not confirmed.
    pub fn given(&self, step: u64, player: PlayerId) -> Option<&[f32]> {
        let slot = self.slots.get(step.checked_sub(self.confirmed + 1)? as usize)?;
        slot.given.get(usize::from(player.0))?.as_deref()
    }

    /// Gives a player's real input for a step (the step that brings the count to `step`): the
    /// value of each action, and last 1 while the pointer at their machine is captured, else 0.
    /// An input for a confirmed step, or one given already, is let go: a peer sends each
    /// again until it is acknowledged. One that differs from what its step was played
    /// with has that step played again at the next [`Rollback::advance`]. Refused
    /// (`E0547`) for a player the game has not, values of another length than
    /// that, a non-finite value, or a step more than 600 ahead of the steps played.
    pub fn give(&mut self, step: u64, player: PlayerId, values: &[f32]) -> Result<(), RemoteError> {
        if player.0 >= self.players || values.len() != self.held[0].len() {
            return Err(super::refused(
                "E0547",
                format!(
                    "an input was given for player {} with {} values; the game has {} players and {} actions, and a step has one value more than it has actions.",
                    player.0,
                    values.len(),
                    self.players,
                    self.held[0].len() - 1
                ),
            ));
        }
        let nobody = away(values);
        if !nobody && values.iter().any(|value| !value.is_finite()) {
            return Err(super::refused(
                "E0547",
                "input values must be finite numbers; send finite axis or button values. Nothing was changed.".to_owned(),
            ));
        }
        if step <= self.confirmed {
            return Ok(());
        }
        if step > self.played + MOST_AHEAD {
            return Err(super::refused(
                "E0547",
                format!(
                    "an input was given for step {step}, more than {MOST_AHEAD} steps ahead of step {}.",
                    self.played
                ),
            ));
        }
        let p = usize::from(player.0);
        if self.slot(step).given[p].is_some() {
            return Ok(());
        }
        if step > self.surprised {
            let guess = self.input_for(step, player.0);
            if guess.iter().zip(values).any(|(guess, value)| guess.to_bits() != value.to_bits()) {
                self.surprised = step;
                self.spent.surprises += 1;
            }
        }
        let slot = self.slot(step);
        slot.given[p] = Some(values.to_vec());
        if let Some(played) = &slot.played {
            // Inputs travel as bits: +0 and -0 compare equal as numbers, but a
            // script can tell them apart (for example, by dividing by the input).
            let differs = match nobody {
                true => played.person(player),
                false => {
                    let mut both = row(played, player).zip(values);
                    !played.person(player) || both.any(|(one, other)| one.to_bits() != other.to_bits())
                }
            };
            if differs {
                self.counters.wrong += 1;
                self.dirty = Some(self.dirty.map_or(step, |dirty| dirty.min(step)));
            }
        }
        #[cfg(any(feature = "relayed", test))]
        if !nobody {
            self.owe(step, player.0);
        }
        Ok(())
    }

    /// What this machine's player made at a step that was ruled without it, their input having
    /// come too late, is owed to the next they give: the way a pointer went, whole, and a key
    /// that is up again since, once more, or a click shorter than a hitch of the line would do
    /// nothing. One still down in a step not ruled yet is not lost.
    #[cfg(any(feature = "relayed", test))]
    fn owe(&mut self, step: u64, player: u8) {
        let mut slots = self.slots.iter().skip((step - self.confirmed - 1) as usize);
        let own = |slot: &'_ Slot| slot.guess.as_ref().is_some_and(|(of, _)| *of == player);
        let Some(slot) = slots.next().filter(|slot| own(slot)) else { return };
        let (Some((_, made)), Some(ruled)) = (&slot.guess, &slot.given[usize::from(player)]) else { return };
        // The last says whether their pointer is held, and is no press.
        let actions = made.len() - 1;
        for (at, (owed, motion)) in self.owed.iter_mut().zip(&self.motions).enumerate().take(actions) {
            let (made, ruled) = (made[at], ruled[at]);
            if *motion {
                *owed += made - ruled;
            } else if ruled != 0.0 && made * ruled >= 0.0 {
                *owed = 0.0;
            } else if made != 0.0 {
                self.early.lost(at, step);
                let later =
                    |slot: &Slot| own(slot) && slot.guess.as_ref().is_some_and(|(_, row)| row[at] != 0.0);
                *owed = if slots.clone().any(later) { 0.0 } else { made };
            }
        }
    }

    /// Whether what this player made of an action is still to be given.
    pub(super) fn owes(&self, action: usize) -> bool {
        #[cfg(any(feature = "relayed", test))]
        let owes = self.owed[action] != 0.0;
        #[cfg(not(any(feature = "relayed", test)))]
        let (owes, _) = (false, action);
        owes
    }

    /// Gives what a player's page said at a step, before that player's input for it: no guess
    /// ever has it, so a step played already is played again.
    #[cfg(all(feature = "relayed", feature = "page"))]
    pub(crate) fn say(&mut self, step: u64, word: PageWord) {
        if step <= self.confirmed {
            return;
        }
        let slot = self.slot(step);
        // The same order on every machine, whichever came first.
        let at = slot.words.partition_point(|other| other.player < word.player);
        slot.words.insert(at, word);
        if slot.played.is_some() {
            self.dirty = Some(self.dirty.map_or(step, |dirty| dirty.min(step)));
        }
    }

    /// Takes what the game said to its page in the steps confirmed since the last call.
    #[cfg(feature = "page")]
    pub(crate) fn take_said(&mut self) -> Vec<frost_core::PageSaid> {
        std::mem::take(&mut self.said)
    }

    /// Has a step not played yet played with this input of a player's until its real one is
    /// given: this machine's own player's, where a relay says what counts (`relay/seat.rs`).
    /// What they made that came too late to count is given with it ([`Rollback::owe`]).
    #[cfg(any(feature = "relayed", test))]
    pub(crate) fn guess(&mut self, step: u64, player: PlayerId, mut values: Vec<f32>) {
        if step > self.played {
            let owed = self.owed.iter_mut().zip(&mut values).zip(&self.motions);
            for (action, ((owed, value), motion)) in owed.enumerate() {
                let owed = std::mem::take(owed);
                if *motion || *value == 0.0 {
                    *value += owed;
                }
                if !*motion && owed != 0.0 {
                    self.early.given(action, step);
                }
            }
            self.slot(step).guess = Some((player.0, values));
        }
    }

    /// What [`Rollback::guess`] was told of a step, while it is not confirmed.
    #[cfg(feature = "relayed")]
    pub(crate) fn guessed(&self, step: u64, player: PlayerId) -> Option<&[f32]> {
        let slot = self.slots.get(step.checked_sub(self.confirmed + 1)? as usize)?;
        slot.guess.as_ref().filter(|(p, _)| *p == player.0).map(|(_, values)| values.as_slice())
    }

    /// What a player's steps after the newest played are given, the next one's first, and
    /// what is still owed to the next of them.
    #[cfg(feature = "3d")]
    pub(crate) fn given_ahead(&self, player: PlayerId) -> impl Iterator<Item = &[f32]> {
        let past = (self.played - self.confirmed) as usize;
        let given = self.slots.iter().skip(past).filter_map(move |slot| {
            let guess = slot.guess.as_ref().filter(|(of, _)| *of == player.0);
            slot.given[usize::from(player.0)].as_deref().or(guess.map(|(_, values)| values.as_slice()))
        });
        #[cfg(any(feature = "relayed", test))]
        let given = given.chain([self.owed.as_slice()]);
        given
    }

    /// What playing steps, new and again, came to since it was last asked.
    #[cfg(feature = "relayed")]
    pub(crate) fn take_spent(&mut self) -> Spent {
        std::mem::take(&mut self.spent)
    }

    /// See [`Rollback::quiet`]'s field.
    #[cfg(feature = "relayed")]
    pub(crate) fn quiet(&mut self, quiet: bool) {
        self.quiet = quiet;
    }

    /// The slot of a step not confirmed.
    fn slot(&mut self, step: u64) -> &mut Slot {
        let at = (step - self.confirmed - 1) as usize;
        while self.slots.len() <= at {
            self.slots.push_back(Slot {
                given: vec![None; usize::from(self.players)],
                guess: None,
                words: Vec::new(),
                #[cfg(feature = "page")]
                said: Vec::new(),
                played: None,
                heard: Vec::new(),
                asked: 0,
            });
        }
        &mut self.slots[at]
    }

    /// The steps whose moment is kept, with it.
    #[cfg(test)]
    pub(super) fn moments(&self) -> impl Iterator<Item = &(u64, Kept)> {
        self.moments.iter()
    }

    /// Has the steps from `step` on played again at the next [`Rollback::advance`], as
    /// a correction would: for tests that put a game back where no input differs.
    #[cfg(test)]
    pub(crate) fn again_from(&mut self, step: u64) {
        if step > self.confirmed && step <= self.played {
            self.dirty = Some(self.dirty.map_or(step, |dirty| dirty.min(step)));
        }
    }

    /// Plays the steps whose real input differs from what they were played with again,
    /// then the next step, unless it would be more than the window ahead of the confirmed
    /// step: then it plays none (a stall) and answers false.
    pub fn advance(&mut self, session: &mut Session) -> Result<bool, RemoteError> {
        let start = Instant::now();
        self.settle(session)?;
        let next = self.played < self.confirmed + self.window;
        if next {
            self.play(session, self.played + 1, true)?;
            self.played += 1;
            self.counters.steps += 1;
            self.confirm();
        } else {
            self.counters.stalls += 1;
        }
        let took = start.elapsed().as_micros() as u64;
        self.counters.slowest_us = self.counters.slowest_us.max(took);
        Ok(next)
    }

    /// Plays again the steps whose real input differs from what they were played with,
    /// and confirms what can be.
    pub fn settle(&mut self, session: &mut Session) -> Result<(), RemoteError> {
        let dirty = self.dirty.take();
        let certain = self.certain();
        let mut steps = self.confirmed + 1..=certain;
        let bare = steps.find(|step| {
            (*step == certain || self.asked(*step)) && self.moments.iter().all(|(at, _)| at != step)
        });
        let from = dirty.into_iter().chain(bare).min();
        if let Some(from) = from {
            let at = self.moments.iter().rposition(|(step, _)| *step < from).ok_or_else(|| {
                super::refused(
                    "E0547",
                    format!("step {from} was to be played again, and no moment before it is kept any more."),
                )
            })?;
            let before = self.moments[at].0;
            // Where no guess was wrong the game goes back to where it stands once the steps
            // that are certain have their moments.
            let stands = dirty.is_none().then(|| self.moments.split_off(at + 1));
            self.moments.truncate(at + 1);
            let live = session.game.input.clone();
            {
                let _span = frost_profile::span("net.back");
                session.game.put_back(&self.moments[at].1);
            }
            session.game.input = live;
            self.counters.rollbacks += 1;
            let last = if stands.is_some() { certain } else { self.played };
            // A guess that was wrong after many that were right: the next ones may be right too.
            let again = self.wrong_at.is_some_and(|at| self.played <= at + OFTEN);
            if dirty.is_some() {
                self.wrong_at = Some(self.played);
            }
            let depth = last - before;
            self.counters.deepest = self.counters.deepest.max(depth);
            self.counters.replayed += depth;
            // Those that stay are the one before anybody's first guess and that first one,
            // where the next wrong guess is found or hardly later, and those asked for.
            let told = self.told();
            for step in before + 1..=last {
                let stays =
                    step == told || step == told + 1 || step == certain || step < told && self.asked(step);
                self.play(session, step, !again || stays || step == last)?;
            }
            if let Some(stands) = stands {
                let live = session.game.input.clone();
                self.moments.extend(stands.into_iter().filter(|(step, _)| *step > last));
                if let Some((_, kept)) = self.moments.back().filter(|(step, _)| *step > last) {
                    session.game.put_back(kept);
                }
                session.game.input = live;
            }
        }
        self.confirm();
        Ok(())
    }

    /// The newest step played that every real input is given for, and for every step before it.
    fn certain(&self) -> u64 {
        let given = self.slots.iter().take_while(|slot| slot.given.iter().all(Option::is_some)).count();
        self.played.min(self.confirmed + given as u64)
    }

    /// The newest step nobody's input is guessed in, nor in any before it. What this machine
    /// gave for its own player is no guess: a relay hands it back as it was.
    fn told(&self) -> u64 {
        let told = |slot: &&Slot| {
            let own = slot.guess.as_ref().map(|(player, _)| usize::from(*player));
            (0..).zip(&slot.given).all(|(player, given)| given.is_some() || own == Some(player))
        };
        self.confirmed + self.slots.iter().take_while(told).count() as u64
    }

    /// Whether the moment after a confirmed step is one [`Rollback::mark_every`] marks.
    fn marks(&self, step: u64) -> bool {
        self.every > 0 && step.is_multiple_of(self.every)
    }

    /// Whether somebody asks for the moment after a step, once it is confirmed.
    fn asked(&self, step: u64) -> bool {
        !self.compared || self.keep_confirmed || self.marks(step)
    }

    /// Plays step `step` with its real inputs, predicting those not given, and keeps the
    /// moment after it if it is to be `kept`.
    fn play(&mut self, session: &mut Session, step: u64, kept: bool) -> Result<(), RemoteError> {
        let began = Instant::now();
        #[cfg(test)]
        std::thread::sleep(self.slowed);
        #[cfg(test)]
        let kept = kept || self.every_moment;
        // What it said as it was loaded, or before the others were in, is certain.
        #[cfg(feature = "page")]
        crate::page::hold(&mut self.said, std::mem::take(&mut session.game.page_said));
        // A local window losing focus cannot change just one peer's world.
        let words = self.slots.get((step - self.confirmed - 1) as usize).map_or(&[][..], |slot| &slot.words);
        session.game.activity.network(words);
        let mut frame = session.game.input.clone();
        for player in 0..self.players {
            let mut values = self.input_for(step, player);
            let person = !away(&values);
            if !person {
                values.fill(0.0);
            }
            put_row(&mut frame, PlayerId(player), &values);
            frame.set_person(PlayerId(player), person);
            // Peers exchange action values, not physical devices. Use the same labels
            // on every peer rather than letting local hardware change simulation state.
            frame.set_pad(PlayerId(player), false);
        }
        let live = std::mem::replace(&mut session.game.input, frame.clone());
        let (mut late, mut matched) = (0_u64, 0_usize);
        let quiet = self.quiet;
        self.slot(step);
        let slot = &mut self.slots[(step - self.confirmed - 1) as usize];
        let again = slot.played.is_some();
        session.game.passing(!kept, step < self.played);
        let result = {
            let (heard, early) = (&mut slot.heard, &mut self.early);
            early.plays(step);
            session.step_heard(&mut |asked| {
                let mut unmatched: Vec<bool> = vec![true; heard.len()];
                asked.retain(|(_, request)| {
                    if early.heard(step, request) {
                        return false;
                    }
                    let known =
                        heard.iter().zip(&unmatched).position(|(was, free)| *free && same(was, request));
                    match known {
                        Some(found) => {
                            unmatched[found] = false;
                            matched += 1;
                            false
                        }
                        None => {
                            heard.push(request.clone());
                            unmatched.push(false);
                            late += 1;
                            !(quiet && matches!(request, SoundRequest::Play { .. }))
                        }
                    }
                });
            })
        };
        session.game.input = live;
        session.game.passing(false, false);
        result?;
        if let Some((_, what)) = self.tamper.as_ref().filter(|(at, _)| *at == step) {
            tamper(&mut session.game.world, what);
        }
        if again {
            self.counters.late_sounds += late;
            self.counters.stray_sounds += (slot.asked.saturating_sub(matched)) as u64;
        }
        #[cfg(feature = "page")]
        {
            slot.said = std::mem::take(&mut session.game.page_said);
        }
        slot.asked = matched + late as usize;
        slot.played = Some(frame);
        if kept {
            let _span = frost_profile::span("net.keep");
            self.moments.push_back((step, session.game.keep_to_replay()));
        }
        self.spent.time += began.elapsed();
        self.spent.plays += 1;
        Ok(())
    }

    /// The input a player's step is played with: its real one, or what is guessed of it, or
    /// the newest of either of a step before it, or the confirmed step's: a pointer's motion
    /// in that step was that step's, and is not predicted again.
    pub(super) fn input_for(&self, step: u64, player: u8) -> Vec<f32> {
        let p = usize::from(player);
        let last = (step - self.confirmed) as usize;
        let newest = self.slots.iter().take(last).enumerate().rev().find_map(|(at, slot)| {
            let guess = slot.guess.as_ref().filter(|(of, _)| *of == player);
            let values = slot.given[p].as_deref().or(guess.map(|(_, values)| values.as_slice()))?;
            Some((at + 1 == last, values))
        });
        let (own, values) = newest.unwrap_or((false, &self.held[p]));
        let mut values = values.to_vec();
        if !own && !away(&values) {
            values
                .iter_mut()
                .zip(&self.motions)
                .filter(|(_, motion)| **motion)
                .for_each(|(value, _)| *value = 0.0);
        }
        values
    }

    /// Confirms each step from the oldest that has every real input and was played with
    /// them, and lets go of what it no longer needs.
    fn confirm(&mut self) {
        if self.dirty.is_some() {
            return;
        }
        while self.confirmed < self.played {
            let Some(slot) = self.slots.front() else { break };
            if slot.given.iter().any(Option::is_none) {
                break;
            }
            let slot = self.slots.pop_front().expect("looked at above");
            if let Some(log) = &mut self.log {
                log.push_back((self.confirmed + 1, slot.given.iter().flatten().cloned().collect()));
            }
            for (p, values) in slot.given.into_iter().enumerate() {
                self.held[p] = values.expect("every one given");
            }
            #[cfg(feature = "page")]
            crate::page::hold(&mut self.said, slot.said);
            self.confirmed += 1;
            if let Some(frame) = slot.played {
                self.inputs.push_back((self.confirmed, frame, slot.words));
            }
            if !self.asked(self.confirmed) {
                self.sums.push(0);
                continue;
            }
            let kept = self.moments.iter().find(|(step, _)| *step == self.confirmed);
            let kept = &kept.expect("the moment after every step asked for is kept").1;
            // Summed once it is certain and not at each of its plays, most of which are
            // played over.
            self.sums.push({
                let _span = frost_profile::span("net.sum");
                kept.checksum()
            });
            if self.keep_confirmed {
                self.confirmed_worlds.push_back((self.confirmed, kept.world().clone()));
            }
            if self.marks(self.confirmed) {
                self.marks.push_back((self.confirmed, kept.clone()));
                if self.marks.len() > MARKS {
                    self.marks.pop_front();
                }
                let oldest = self.marks.front().map_or(0, |(step, _)| *step);
                while self.inputs.front().is_some_and(|(step, ..)| *step <= oldest) {
                    self.inputs.pop_front();
                }
            }
        }
        while self.moments.front().is_some_and(|(step, _)| *step < self.confirmed) {
            self.moments.pop_front();
        }
    }
}

/// See [`Rollback::tamper_at`]: the write is a client's to blame, as `world.set`'s is.
pub(crate) fn tamper(world: &mut World, what: &Tamper) {
    let client = Writer { kind: WriterKind::Client, a: 1, b: 0 };
    let before = world.writing(client);
    let named = |world: &World| -> Option<(frost_core::Entity, frost_core::ComponentId, String)> {
        match (&what.entity, &what.component, &what.field) {
            (Some(entity), Some(component), Some(field)) => {
                Some((world.named(entity)?, world.component(component)?, field.clone()))
            }
            _ => {
                let transform = world.component("Transform")?;
                Some((world.entities(transform).next()?, transform, "x".to_owned()))
            }
        }
    };
    let moved = named(world).and_then(|(entity, component, field)| {
        let more = match world.get(entity, component, &field).ok()? {
            Value::F32(x) => Value::F32(x + 1.0),
            Value::I32(n) => Value::I32(n.wrapping_add(1)),
            _ => return None,
        };
        world.set(entity, component, &field, more).ok()
    });
    if moved.is_none() {
        world.rng().next_u64();
    }
    world.writing(before);
}

/// Whether two requests are the same sound: of one kind, and for a sound or music of
/// one name, whatever its gain, pitch and pan. One for another player is another sound: a
/// click guessed for one of them was not heard by the other.
pub(super) fn same(one: &SoundRequest, other: &SoundRequest) -> bool {
    if one.player() != other.player() {
        return false;
    }
    match (one, other) {
        (SoundRequest::Play { name, .. }, SoundRequest::Play { name: other, .. })
        | (SoundRequest::Music { name, .. }, SoundRequest::Music { name: other, .. })
        | (SoundRequest::Crossfade { name, .. }, SoundRequest::Crossfade { name: other, .. }) => {
            name == other
        }
        (SoundRequest::Loop { id, name, .. }, SoundRequest::Loop { id: other, name: other_name, .. }) => {
            id == other && name == other_name
        }
        (SoundRequest::SetLoop { .. }, SoundRequest::SetLoop { .. })
        | (SoundRequest::Haptic(..), SoundRequest::Haptic(..)) => one == other,
        (SoundRequest::StopLoop(id), SoundRequest::StopLoop(other)) => id == other,
        _ => std::mem::discriminant(one) == std::mem::discriminant(other),
    }
}
