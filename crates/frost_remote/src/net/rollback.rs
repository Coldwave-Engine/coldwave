//! The rollback core, with no network: a game played ahead of the inputs it has, each
//! missing input predicted, and played again from the moment before a step whose real
//! input turned out to differ from what was predicted.
//!
//! It keeps a moment after every step it has not confirmed (`Game::keep`, a ring of at
//! most the window's length, outside the shelf `game.snapshot` keeps) and, for each such
//! step, each player's real input once it is given, the input it was played with, the
//! checksum it came to and the sounds it was heard to ask for. A step is confirmed once
//! every player's real input for it and for every step before it is given and it was
//! played with them: from then on it is never played again, its checksum is final and
//! its moment is the oldest one kept.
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
use std::time::Instant;

use frost_core::{InputFrame, PlayerId, SoundRequest, Value, World, Writer, WriterKind};

use crate::error::RemoteError;
use crate::session::Session;
use crate::snapshot::Kept;

/// The longest window a rollback keeps, in steps.
pub const MOST_WINDOW: u64 = 16;

/// How far ahead of the steps played an input may be given, in steps.
const MOST_AHEAD: u64 = 600;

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

/// One step that is not confirmed yet.
struct Slot {
    /// Each player's real input, once given.
    given: Vec<Option<Vec<f32>>>,
    /// The input it was last played with; `None` until it is played.
    played: Option<InputFrame>,
    /// The sounds heard at this step, in any of its plays.
    heard: Vec<SoundRequest>,
    /// What the last play asked for that is among them.
    asked: usize,
    /// The game's checksum after its last play.
    sum: u64,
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
    /// The earliest step played with an input that its real one differs from.
    dirty: Option<u64>,
    /// The checksum after each confirmed step, from `base + 1`.
    sums: Vec<u64>,
    counters: Counters,
    /// Every this many steps, the world of the confirmed step is kept (0: never).
    every: u64,
    /// The moments kept so, newest last, the one the rollback began at first: what a
    /// peer compares when checksums differ, and plays again from to say who wrote a value.
    marks: VecDeque<(u64, Kept)>,
    /// Each confirmed step's input since the oldest mark: what is played again from it.
    inputs: VecDeque<(u64, InputFrame)>,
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
}

/// What `net.desync` changes: one number field of one thing, by one; or, left out, the
/// first thing with a `Transform` along x (the random source where there is none).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tamper {
    pub(crate) entity: Option<String>,
    pub(crate) component: Option<String>,
    pub(crate) field: Option<String>,
}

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
        let actions = game.map.len();
        let base = game.time.steps();
        let mut moments = VecDeque::new();
        moments.push_back((base, game.keep()));
        let mut marks = VecDeque::new();
        marks.push_back((base, game.keep()));
        Ok(Self {
            window,
            players: game.players,
            base,
            confirmed: base,
            played: base,
            slots: VecDeque::new(),
            moments,
            held: (0..game.players).map(|_| vec![0.0; actions]).collect(),
            dirty: None,
            sums: Vec::new(),
            counters: Counters::default(),
            every: 0,
            marks,
            inputs: VecDeque::new(),
            tamper: None,
            keep_confirmed: false,
            confirmed_worlds: VecDeque::new(),
            log: None,
        })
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
    pub(crate) fn before(&self, step: u64) -> Option<(u64, &Kept, Vec<&InputFrame>)> {
        let (from, kept) = self.marks.iter().rev().find(|(at, _)| *at < step)?;
        let inputs: Vec<&InputFrame> =
            self.inputs.iter().filter(|(at, _)| *at > *from && *at <= step).map(|(_, frame)| frame).collect();
        (inputs.len() as u64 == step - from).then_some((*from, kept, inputs))
    }

    #[cfg(feature = "protocol")]
    /// What `net.desync` changes and after which step, when it was asked.
    pub(crate) fn tampered(&self) -> Option<&(u64, Tamper)> {
        self.tamper.as_ref()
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

    /// How many actions each player has.
    pub fn actions(&self) -> usize {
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
        self.sums.get(at as usize).copied()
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

    /// Gives a player's real input for a step (the step that brings the count to `step`).
    /// An input for a confirmed step, or one given already, is let go: a peer sends each
    /// again until it is acknowledged. One that differs from what its step was played
    /// with has that step played again at the next [`Rollback::advance`]. Refused
    /// (`E0547`) for a player the game has not, values of another length than its
    /// actions, a non-finite value, or a step more than 600 ahead of the steps played.
    pub fn give(&mut self, step: u64, player: PlayerId, values: &[f32]) -> Result<(), RemoteError> {
        if player.0 >= self.players || values.len() != self.held[0].len() {
            return Err(super::refused(
                "E0547",
                format!(
                    "an input was given for player {} with {} values; the game has {} players and {} actions.",
                    player.0,
                    values.len(),
                    self.players,
                    self.held[0].len()
                ),
            ));
        }
        if values.iter().any(|value| !value.is_finite()) {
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
        let at = (step - self.confirmed - 1) as usize;
        while self.slots.len() <= at {
            self.slots.push_back(Slot {
                given: vec![None; usize::from(self.players)],
                played: None,
                heard: Vec::new(),
                asked: 0,
                sum: 0,
            });
        }
        let slot = &mut self.slots[at];
        let p = usize::from(player.0);
        if slot.given[p].is_some() {
            return Ok(());
        }
        slot.given[p] = Some(values.to_vec());
        if let Some(played) = &slot.played {
            // Inputs travel as bits: +0 and -0 compare equal as numbers, but a
            // script can tell them apart (for example, by dividing by the input).
            if played.player(player).iter().zip(values).any(|(one, other)| one.to_bits() != other.to_bits()) {
                self.counters.wrong += 1;
                self.dirty = Some(self.dirty.map_or(step, |dirty| dirty.min(step)));
            }
        }
        Ok(())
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
            self.play(session, self.played + 1)?;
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
        if let Some(from) = self.dirty.take() {
            let before = from - 1;
            let at = self.moments.iter().position(|(step, _)| *step == before).ok_or_else(|| {
                super::refused(
                    "E0547",
                    format!(
                        "step {from} was to be played again, and the moment before it is no longer kept."
                    ),
                )
            })?;
            self.moments.truncate(at + 1);
            let live = session.game.input.clone();
            session.game.put_back(&self.moments[at].1);
            session.game.input = live;
            self.counters.rollbacks += 1;
            let depth = self.played - before;
            self.counters.deepest = self.counters.deepest.max(depth);
            self.counters.replayed += depth;
            for step in from..=self.played {
                self.play(session, step)?;
            }
        }
        self.confirm();
        Ok(())
    }

    /// Plays step `step` with its real inputs, predicting those not given, and keeps the
    /// moment after it.
    fn play(&mut self, session: &mut Session, step: u64) -> Result<(), RemoteError> {
        // A local window losing focus cannot change just one peer's world.
        session.game.activity.network();
        let mut frame = session.game.input.clone();
        for player in 0..self.players {
            let values = self.input_for(step, player).to_vec();
            frame.set_player(PlayerId(player), &values);
            // Peers exchange action values, not physical devices. Use the same labels
            // on every peer rather than letting local hardware change simulation state;
            // so too what a device granted of a pointer's capture, which reads false.
            frame.set_pad(PlayerId(player), false);
            frame.set_captured(PlayerId(player), false);
        }
        let at = (step - self.confirmed - 1) as usize;
        while self.slots.len() <= at {
            self.slots.push_back(Slot {
                given: vec![None; usize::from(self.players)],
                played: None,
                heard: Vec::new(),
                asked: 0,
                sum: 0,
            });
        }
        let again = self.slots[at].played.is_some();
        let live = std::mem::replace(&mut session.game.input, frame.clone());
        let (mut late, mut matched) = (0_u64, 0_usize);
        let slot = &mut self.slots[at];
        let result = {
            let heard = &mut slot.heard;
            session.step_heard(&mut |asked| {
                let mut unmatched: Vec<bool> = vec![true; heard.len()];
                asked.retain(|(_, request)| {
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
                            true
                        }
                    }
                });
            })
        };
        session.game.input = live;
        result?;
        if let Some((_, what)) = self.tamper.as_ref().filter(|(at, _)| *at == step) {
            tamper(&mut session.game.world, what);
        }
        if again {
            self.counters.late_sounds += late;
            self.counters.stray_sounds += (slot.asked.saturating_sub(matched)) as u64;
        }
        slot.asked = matched + late as usize;
        slot.played = Some(frame);
        slot.sum = session.checksum();
        self.moments.push_back((step, session.game.keep()));
        Ok(())
    }

    /// The input a player's step is played with: its real one, or the newest real one of
    /// a step before it, or the confirmed step's.
    fn input_for(&self, step: u64, player: u8) -> &[f32] {
        let p = usize::from(player);
        let last = (step - self.confirmed) as usize;
        self.slots
            .iter()
            .take(last.min(self.slots.len()))
            .rev()
            .find_map(|slot| slot.given[p].as_deref())
            .unwrap_or(&self.held[p])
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
            self.sums.push(slot.sum);
            self.confirmed += 1;
            if let Some(frame) = slot.played {
                self.inputs.push_back((self.confirmed, frame));
            }
            let kept = self.moments.iter().find(|(step, _)| *step == self.confirmed).map(|(_, kept)| kept);
            if self.keep_confirmed {
                if let Some(kept) = kept {
                    self.confirmed_worlds.push_back((self.confirmed, kept.world().clone()));
                }
            }
            if self.every > 0 && self.confirmed.is_multiple_of(self.every) {
                if let Some(kept) = kept {
                    self.marks.push_back((self.confirmed, kept.clone()));
                    if self.marks.len() > MARKS {
                        self.marks.pop_front();
                    }
                    let oldest = self.marks.front().map_or(0, |(step, _)| *step);
                    while self.inputs.front().is_some_and(|(step, _)| *step <= oldest) {
                        self.inputs.pop_front();
                    }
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
/// one name, whatever its gain, pitch and pan.
fn same(one: &SoundRequest, other: &SoundRequest) -> bool {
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
        | (SoundRequest::Haptic(_), SoundRequest::Haptic(_)) => one == other,
        (SoundRequest::StopLoop(id), SoundRequest::StopLoop(other)) => id == other,
        _ => std::mem::discriminant(one) == std::mem::discriminant(other),
    }
}
