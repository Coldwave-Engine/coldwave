//! A session record: what happened in a run, a line a fact, on the game's own clock.
//!
//! The format is the run file of a game bench of ours (version 1), so a run recorded here
//! opens there beside a clip: JSON lines, a header and then one record a line.
//!
//! ```json
//! {"engine":"coldwave","every":60,"robin.run":1,"seed":7,"source":"game","step_hz":60}
//! {"checksum":"53612952f7a0fbcf","f":0,"g":0.0,"k":"sync","t":0.0}
//! {"f":61,"g":1.016667,"k":"input","name":"move","phase":"down","player":0,"t":1.016667,"value":-1.0}
//! {"f":118,"g":1.966667,"how":"play","k":"sound","name":"sounds/hit.wav","pan":0.0,"pitch":1.0,"t":1.966667,"volume":1.0}
//! {"f":300,"g":5.0,"k":"beat","name":"goal","t":5.0,"value":1.0}
//! {"f":300,"g":5.0,"k":"log","level":"info","t":5.0,"text":"reloaded pong.luau"}
//! ```
//!
//! | Field | Means |
//! | --- | --- |
//! | `tuning` | In the header, only when a tuning value was set: each one's name with its value as the record began |
//! | `f` | The step the fact belongs to: the step that was given the input, sent the event, asked for the sound |
//! | `g`, `t` | That step's end in seconds of game time, `f / step_hz`, to the microsecond. `t` is the time in a clip; a run with no clip is its own, so the two are equal |
//! | `sync` | Written at step 0, every `every` steps and at the end, with the world's `checksum` then: two runs agree up to the last sync they share |
//! | `input` | A player's action changed: `down` from rest, `up` to rest, `move` between two values |
//! | `beat` | An event a script sent, by name, with its `value` and `entity` when it has them |
//! | `sound` | What was asked to be heard: `how` is `play`, `music`, `stop`, `volume`, `effects`, `mono`, `haptic` (felt in the hand, its kind the `name`), `pause`, `resume` or `fade`. The bench has no such kind and passes it over |
//! | `log` | A reload (`info`), or the error that stopped the run (`error`) |
//!
//! The same game, input and steps write the same bytes on every machine: nothing in a
//! record is read from a clock. The record is something a run writes out, never something
//! a game is loaded from: recorded input lives in the project file (`recording`).

use frost_core::SoundRequest;
use serde_json::{json, Value};

use crate::game::STEP_HZ;
use crate::session::Session;

/// Writes a session's record as it runs. Make one before the first step, call
/// [`Record::step`] after each, and [`Record::end`] when the run is over; each returns
/// the lines to append to the file.
#[derive(Debug)]
pub struct Record {
    /// A `sync` is written every this many steps.
    every: u64,
    /// The input the last step was given.
    held: Vec<f32>,
    /// The number of the last reload written down.
    reloads: u64,
    /// The step the last `sync` was written at.
    synced: u64,
}

impl Record {
    /// The version of the format written.
    pub const VERSION: u32 = 1;

    /// Starts a record of `session` as it is now, with a `sync` every `every` steps
    /// (not less than one). Returns the header and the first `sync`.
    pub fn begin(session: &Session, every: u64) -> (Self, String) {
        let every = every.max(1);
        let header = json!({
            "robin.run": Self::VERSION,
            "source": "game",
            "engine": "coldwave",
            "seed": session.seed(),
            "step_hz": STEP_HZ,
            "every": every,
        });
        let mut header = header;
        // Only a run that was tuned says so: a record of the project as written is as it was.
        let tuned = session.tuned();
        if !tuned.is_empty() {
            let values: serde_json::Map<String, Value> =
                tuned.into_iter().map(|(_, name, value)| (name, json!(value))).collect();
            header["tuning"] = Value::Object(values);
        }
        let record = Self {
            every,
            held: vec![0.0; session.game.played.values().len()],
            reloads: session.reloads().last().map_or(0, |reload| reload.number),
            synced: session.steps(),
        };
        let lines = format!("{header}\n{}\n", record.sync(session));
        (record, lines)
    }

    /// What the step that has just run adds: changed input, events, sounds, reloads,
    /// and a `sync` when one is due.
    pub fn step(&mut self, session: &Session) -> String {
        let mut lines = String::new();
        let mut add = |kind: &str, mut fields: Value| {
            fields["k"] = json!(kind);
            (fields["t"], fields["g"], fields["f"]) = stamp(session.steps());
            lines += &format!("{fields}\n");
        };
        let actions = session.game.map.names();
        let played = session.game.played.values();
        for (at, (&now, before)) in played.iter().zip(&mut self.held).enumerate() {
            if now.to_bits() != before.to_bits() {
                let phase = if *before == 0.0 {
                    "down"
                } else if now == 0.0 {
                    "up"
                } else {
                    "move"
                };
                let (player, action) = (at / actions.len(), &actions[at % actions.len()]);
                add("input", json!({"name": action, "phase": phase, "value": now, "player": player}));
                *before = now;
            }
        }
        let world = &session.game.world;
        for event in world.new_events() {
            let mut beat = json!({"name": world.event_name(event.id)});
            if let Some(entity) = event.entity {
                beat["entity"] = json!(crate::commands::id(entity));
            }
            if let Some(other) = event.other {
                beat["other"] = json!(crate::commands::id(other));
            }
            if let Some(value) = &event.value {
                beat["value"] = crate::commands::field_value(value);
            }
            add("beat", beat);
        }
        for (_, request) in session.sound_requests().iter().filter(|(step, _)| *step == session.steps()) {
            let mut said = match request {
                SoundRequest::Loop { .. }
                | SoundRequest::SetLoop { .. }
                | SoundRequest::StopLoop(_)
                | SoundRequest::StopLoops
                | SoundRequest::Crossfade { .. } => crate::sound::loop_json(request).unwrap(),
                SoundRequest::Play { name, volume, pitch, pan, .. } => {
                    json!({"how": "play", "name": name, "volume": volume, "pitch": pitch, "pan": pan})
                }
                SoundRequest::Music { name, volume } => {
                    json!({"how": "music", "name": name, "volume": volume})
                }
                SoundRequest::StopMusic { seconds } => json!({"how": "stop", "seconds": seconds}),
                SoundRequest::Volume(volume) => json!({"how": "volume", "volume": volume}),
                SoundRequest::EffectsVolume(volume) => json!({"how": "effects", "volume": volume}),
                SoundRequest::Mono(on) => json!({"how": "mono", "on": on}),
                SoundRequest::Haptic(kind, _) => json!({"how": "haptic", "name": kind.name()}),
                SoundRequest::PauseMusic => json!({"how": "pause"}),
                SoundRequest::ResumeMusic => json!({"how": "resume"}),
                SoundRequest::MusicVolume { volume, seconds } => {
                    json!({"how": "fade", "volume": volume, "seconds": seconds})
                }
            };
            if let Some(player) = request.player() {
                said["player"] = json!(player.0);
            }
            add("sound", said);
        }
        let seen = self.reloads;
        for reload in session.reloads().iter().filter(|reload| reload.number > seen) {
            self.reloads = reload.number;
            match &reload.error {
                None => add("log", json!({"level": "info", "text": format!("reloaded {}", reload.script)})),
                Some(error) => add("log", json!({"level": "error", "text": error})),
            }
        }
        if session.steps().is_multiple_of(self.every) {
            self.synced = session.steps();
            lines += &format!("{}\n", self.sync(session));
        }
        lines
    }

    /// What ends the record: the error that stopped the run, if one did, as a `log`,
    /// and a last `sync` unless the last step wrote one.
    pub fn end(&self, session: &Session, error: Option<&str>) -> String {
        let mut lines = String::new();
        if let Some(error) = error {
            let mut log = json!({"k": "log", "level": "error", "text": error});
            (log["t"], log["g"], log["f"]) = stamp(session.steps());
            lines += &format!("{log}\n");
        }
        if self.synced != session.steps() {
            lines += &format!("{}\n", self.sync(session));
        }
        lines
    }

    fn sync(&self, session: &Session) -> Value {
        let mut sync = json!({"k": "sync", "checksum": format!("{:016x}", session.checksum())});
        (sync["t"], sync["g"], sync["f"]) = stamp(session.steps());
        sync
    }
}

/// A step as a record's `t`, `g` and `f`: its end in seconds, to the microsecond, twice,
/// and its number.
fn stamp(step: u64) -> (Value, Value, Value) {
    let seconds = (step as f64 / f64::from(STEP_HZ) * 1e6).round() / 1e6;
    (json!(seconds), json!(seconds), json!(step))
}
