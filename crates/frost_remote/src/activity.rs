//! What the system says to a running game is input: queued until a step, recorded there,
//! and replayed. The window going away and coming back, a phone turned so that its
//! notch and home bar cover other sides of the frame, a warning that memory is low,
//! a gamepad that comes or goes, and what the web page around the game says.

use frost_core::World;

use crate::Session;

/// One thing the system said.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Said {
    /// Focus or visibility lost: `events("away")`.
    Away,
    /// Both back: `events("back")`.
    Back,
    /// A gamepad came to a player's seat (plugged in, paired, or there as the game
    /// starts) or went from it: `events("pad_came")`, `events("pad_gone")`, each with the
    /// player's number as its value.
    Pad {
        /// Whose seat, from 0.
        player: u8,
        /// Came, or went.
        came: bool,
    },
    /// The system was short of memory and the engine let go of what it could
    /// ([`Session::low_memory`]): `events("memory")`, for a game to drop caches of its own.
    Memory,
    /// The frame's safe insets from this step on, left, right, top and bottom in its
    /// units (`frame.safe()`): `events("reshaped")`.
    Safe([f32; 4]),
    /// What a player's web page said: `events("page")` (`page.rs`).
    Page(frost_core::PageWord),
}

pub(crate) type Changes = Vec<(u64, Said)>;

/// What [`Session::low_memory`] let go of, in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Freed {
    /// Garbage of the scripts' machine.
    pub scripts: usize,
    /// Glyph pages, as the program holds them and as the graphics device does.
    pub glyphs: usize,
    /// The pool of poses rigged models are drawn by.
    pub poses: usize,
    /// The pixels of the pictures on the graphics device, which draws from its own copy.
    pub pictures: usize,
}

#[derive(Clone, Default)]
pub(crate) struct Live {
    away: bool,
    /// The insets a turn gave in place of those the game started with.
    safe: Option<[f32; 4]>,
    pending: Vec<Said>,
    history: Changes,
}

pub(crate) struct Activity {
    pub(crate) recorded: Changes,
    pub(crate) live: Live,
}

impl Activity {
    pub(crate) fn new(recorded: Changes) -> Self {
        Self { recorded, live: Live::default() }
    }

    fn active(&mut self, active: bool) {
        if self.live.away == active {
            self.live.away = !active;
            self.live.pending.push(if active { Said::Back } else { Said::Away });
        }
    }

    /// Queues the insets `safe` for the next live step, in place of any still waiting;
    /// `now` is what the game has, which is not said again. Whether what waits changed.
    fn turned(&mut self, safe: [f32; 4], now: [f32; 4]) -> bool {
        let pending = &mut self.live.pending;
        let waited = pending.iter().find_map(|said| match said {
            Said::Safe(safe) => Some(*safe),
            _ => None,
        });
        pending.retain(|said| !matches!(said, Said::Safe(_)));
        if safe != now {
            pending.push(Said::Safe(safe));
        }
        safe != waited.unwrap_or(now)
    }

    /// What a player's page said, for the next step.
    #[cfg(feature = "page")]
    pub(crate) fn said_by_page(&mut self, word: frost_core::PageWord) {
        self.live.pending.push(Said::Page(word));
    }

    /// Peers exchange actions only, like pointer capture and device labels; through a relay
    /// their pages' `words` for the step too.
    #[cfg(feature = "net")]
    pub(crate) fn network(&mut self, words: &[frost_core::PageWord]) {
        self.live.pending.clear();
        self.live.pending.extend(words.iter().cloned().map(Said::Page));
    }

    /// Gives `step` what the system said for it, recorded or live, and returns whether
    /// the safe insets changed ([`Live::safe`]).
    pub(crate) fn step(&mut self, step: u64, recorded: bool, world: &mut World) -> bool {
        let before = self.live.safe;
        if recorded {
            // Live notifications do not leak into a replay. Several can belong to one
            // step: the OS stops callbacks while the app is away.
            self.live.pending.clear();
            for at in 0..self.recorded.len() {
                if self.recorded[at].0 == step {
                    self.live.take(step, self.recorded[at].1.clone(), world);
                }
            }
        } else {
            for said in std::mem::take(&mut self.live.pending) {
                self.live.take(step, said, world);
            }
        }
        self.live.safe != before
    }

    pub(crate) fn text(&self) -> String {
        if self.live.history.is_empty() {
            return String::new();
        }
        let mut text = String::from("activity = [\n");
        for (step, said) in &self.live.history {
            text += &format!("    {{ step = {step}, event = {:?}", said.name());
            match said {
                Said::Safe([left, right, top, bottom]) => {
                    text += &format!(", safe = [{left}, {right}, {top}, {bottom}]");
                }
                Said::Pad { player, .. } => text += &format!(", player = {player}"),
                Said::Page(word) => {
                    text += &format!(", player = {}, name = ", word.player);
                    crate::saves::quoted(&word.name, &mut text);
                    text += ", said = ";
                    // It was read from such a text, or from a moment such a text was in.
                    let _ = crate::saves::inline(&word.said, "said", &mut text);
                }
                _ => {}
            }
            text += " },\n";
        }
        text + "]\n"
    }
}

impl Live {
    /// The safe insets a turn gave, when one did.
    pub(crate) fn safe(&self) -> Option<[f32; 4]> {
        self.safe
    }

    fn take(&mut self, step: u64, said: Said, world: &mut World) {
        match said {
            Said::Away => self.away = true,
            Said::Back => self.away = false,
            Said::Safe(safe) => self.safe = Some(safe),
            Said::Memory | Said::Pad { .. } | Said::Page(_) => {}
        }
        self.history.push((step, said.clone()));
        let event = world.declare_event(said.name());
        let value = match said {
            Said::Page(word) => return world.send_page(word),
            Said::Pad { player, .. } => Some(frost_core::Value::I32(i32::from(player))),
            _ => None,
        };
        world.send(event, None, value);
    }

    #[cfg(feature = "net")]
    pub(crate) fn written(&self) -> Option<Vec<u8>> {
        if !self.away && self.safe.is_none() && self.pending.is_empty() && self.history.is_empty() {
            return None;
        }
        let mut writer = frost_core::bytes::Writer::new();
        writer.put(&self.away);
        writer.put(&self.safe);
        writer.put(&self.pending);
        writer.put(&self.history);
        Some(writer.into_bytes())
    }

    #[cfg(feature = "net")]
    pub(crate) fn read(
        reader: &mut frost_core::bytes::Reader<'_>,
        step: u64,
    ) -> Result<Self, frost_core::bytes::BytesError> {
        let live = Self {
            away: reader.take()?,
            safe: reader.take()?,
            pending: reader.take()?,
            history: reader.take()?,
        };
        if live.history.iter().any(|(at, _)| *at == 0 || *at > step)
            || live.history.windows(2).any(|pair| pair[0].0 > pair[1].0)
        {
            return Err(frost_core::bytes::BytesError(
                "activity history is outside the run or out of step order".into(),
            ));
        }
        Ok(live)
    }

    #[cfg(feature = "net")]
    pub(crate) fn bytes(&self) -> usize {
        (self.pending.len() + self.history.len()) * size_of::<(u64, Said)>()
    }
}

impl Said {
    /// The event a script reads it by.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Said::Away => "away",
            Said::Back => "back",
            Said::Safe(_) => "reshaped",
            Said::Memory => "memory",
            Said::Pad { came: true, .. } => "pad_came",
            Said::Pad { came: false, .. } => "pad_gone",
            Said::Page(_) => "page",
        }
    }
}

#[cfg(feature = "net")]
impl frost_core::bytes::Bytes for Said {
    fn put(&self, w: &mut frost_core::bytes::Writer) {
        match self {
            Said::Away => w.put(&0u8),
            Said::Back => w.put(&1u8),
            Said::Safe(safe) => {
                w.put(&2u8);
                w.put(safe);
            }
            Said::Memory => w.put(&3u8),
            Said::Pad { player, came } => {
                w.put(&4u8);
                w.put(player);
                w.put(came);
            }
            Said::Page(word) => {
                w.put(&5u8);
                w.put(word);
            }
        }
    }

    fn take(r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, frost_core::bytes::BytesError> {
        match r.take::<u8>()? {
            0 => Ok(Said::Away),
            1 => Ok(Said::Back),
            2 => Ok(Said::Safe(r.take()?)),
            3 => Ok(Said::Memory),
            4 => Ok(Said::Pad { player: r.take()?, came: r.take()? }),
            5 => Ok(Said::Page(r.take()?)),
            n => Err(frost_core::bytes::BytesError(format!("{n} is nothing the system says to a game"))),
        }
    }
}

impl Session {
    /// Queues a change of window activity for the next live step: `events("away")`
    /// when focus or visibility is lost, `events("back")` when both return. Repeated
    /// notifications are ignored. This changes neither time, rendering nor audio;
    /// the input recording carries each transition at the step that reads it.
    pub fn set_active(&mut self, active: bool) {
        self.game.activity.active(active);
    }

    /// Queues new safe insets for the next live step: what a phone's notch, island and
    /// home bar cover of the frame now that it was turned, left, right, top and bottom
    /// in its units ([`Session::insets_in_frame`]). From that step `frame.safe()`
    /// answers them, the interface's anchors keep clear of them and scripts read
    /// `events("reshaped")`; the game goes on, where [`Session::set_safe`] starts
    /// it again. Insets the game already has are not said; the answer is whether what
    /// waits to be said changed. The recording carries them at the step that reads them.
    pub fn turn_safe(&mut self, safe: [f32; 4]) -> bool {
        let now = self.game.safe_now();
        self.game.activity.turned(safe, now)
    }

    /// Queues `events("pad_came")` or `events("pad_gone")` about a player for the next live
    /// step: a gamepad came to that player's seat or went from it. Whoever reads the pads
    /// says each change once ([`crate::Play::input`]); the recording carries it at the step
    /// that reads it, and it is never sent between network peers.
    pub fn pad_said(&mut self, player: frost_core::PlayerId, came: bool) {
        self.game.activity.live.pending.push(Said::Pad { player: player.0, came });
    }

    /// The system is short of memory (a phone's warning, which ends an app that keeps too
    /// much): lets go at once of what the engine can make again, the scripts' garbage,
    /// every glyph page but the first, the pool of poses and the pixels of the pictures on
    /// the graphics device (read again from their files if it is ever new), and queues `events("memory")`
    /// for the next live step, so that a game drops caches of its own. Nothing of the
    /// world changes, and the next picture is the same picture. The recording carries the
    /// event at the step that reads it; a replay sends it and frees nothing.
    pub fn low_memory(&mut self) -> Freed {
        let game = &mut self.game;
        if !game.activity.live.pending.contains(&Said::Memory) {
            game.activity.live.pending.push(Said::Memory);
        }
        let scripts = game.scripts.collect();
        let (glyphs, poses, pictures) = game.painter.let_go(&game.world);
        Freed { scripts, glyphs, poses, pictures }
    }

    /// Adds a turn to the recording the game is stepped on: the insets `safe` from
    /// `step` on, as [`Session::turn_safe`] gives a live one (`frost run --safe ...@STEP`).
    /// A recording taken after it (`Session::play_recording`) has only its own.
    pub fn turn_safe_at(&mut self, step: u64, safe: [f32; 4]) -> Result<(), crate::RemoteError> {
        self.own_recording()?;
        let recorded = &mut self.game.activity.recorded;
        let at = recorded.partition_point(|(at, _)| *at <= step);
        recorded.insert(at, (step, Said::Safe(safe)));
        Ok(())
    }
}

#[cfg(all(test, feature = "protocol", feature = "script"))]
mod tests;
