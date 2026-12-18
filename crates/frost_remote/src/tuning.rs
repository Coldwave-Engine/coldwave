//! Tuning: the numbers of a project's `[tuning]` table, as a running game has them.
//!
//! A script reads `tuning.jump`; the project file says what it is, and a tool may say
//! otherwise without touching a file: `tuning.set` over the protocol, `--set
//! tuning.jump=300` to `frost run`. That is what a sweep is made of: the same game and the
//! same input, played once for each value.
//!
//! - **What was set stays set** when the game is loaded again: a reset, a seek, a saved
//!   scene. The game is loaded with the values already in place, so a script that reads
//!   one as it loads (`local JUMP = tuning.jump`) reads what was set. Set while the game
//!   runs, a value is what `tuning.jump` answers from then on; a `local` that copied it
//!   earlier keeps its copy until the game is loaded again.
//! - **A snapshot holds the values**, and putting one back puts them back.
//! - **They are not in the world's checksum.** What they change is: the same input with
//!   another value comes to another checksum, unless the value changed nothing.
//! - **Every change is written down with its step** (`input.history` answers them as
//!   `tuning`), so a run is its seed, its recording and these.

use std::path::Path;

use crate::error::RemoteError;
use crate::game::Source;
use crate::project::Tunable;

/// A game's tuning: see the top of this file.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tuning {
    entries: Vec<Tunable>,
    /// The value of each entry now.
    values: Vec<f64>,
    /// Every change since the game was loaded: the step count then, which entry, the value.
    sets: Vec<(u64, usize, f64)>,
}

impl Tuning {
    /// Writes the values as they stand and every change since the game was loaded, for
    /// a moment sent as bytes.
    #[cfg(feature = "net")]
    pub(crate) fn write_into(&self, w: &mut frost_core::bytes::Writer) {
        w.put(&self.values);
        w.put(&self.sets);
    }

    /// Reads what [`Tuning::write_into`] wrote into this game's tuning, which must have as
    /// many entries; every value is held to its entry's range as `set` holds it.
    #[cfg(feature = "net")]
    pub(crate) fn read_from(&self, r: &mut frost_core::bytes::Reader<'_>) -> Result<Self, String> {
        let values: Vec<f64> = r.take().map_err(|error| error.0)?;
        let sets: Vec<(u64, usize, f64)> = r.take().map_err(|error| error.0)?;
        if values.len() != self.entries.len() || sets.iter().any(|(_, at, _)| *at >= self.entries.len()) {
            return Err("the moment's tuning values are not this game's".to_owned());
        }
        let inside = |(entry, value): (&Tunable, &f64)| {
            value.is_finite()
                && entry.min.is_none_or(|min| min <= *value)
                && entry.max.is_none_or(|max| *value <= max)
        };
        if !self.entries.iter().zip(&values).all(inside) {
            return Err("a tuning value of the moment is outside its range".to_owned());
        }
        Ok(Self { entries: self.entries.clone(), values, sets })
    }

    /// The project's tuning with what was `set` before the game was loaded again, by
    /// name. A value the project no longer has, or no longer allows, is let go.
    pub(crate) fn new(entries: Vec<Tunable>, set: &[(String, f64)]) -> Self {
        let values = entries.iter().map(|entry| entry.value).collect();
        let mut tuning = Self { entries, values, sets: Vec::new() };
        for (name, value) in set {
            let _ = tuning.set(name, *value, 0);
        }
        tuning
    }

    /// Sets one value, in a game that has run `step` steps.
    pub(crate) fn set(&mut self, name: &str, value: f64, step: u64) -> Result<(), RemoteError> {
        let Some(at) = self.entries.iter().position(|entry| entry.name == name) else {
            return Err(RemoteError::UnknownName {
                what: "tuning value",
                name: name.to_owned(),
                known: self.entries.iter().map(|entry| entry.name.clone()).collect(),
            });
        };
        let entry = &self.entries[at];
        let inside = entry.min.is_none_or(|min| min <= value) && entry.max.is_none_or(|max| value <= max);
        if !value.is_finite() || !inside {
            let range = match (entry.min, entry.max) {
                (Some(min), Some(max)) => format!("from {min} to {max}"),
                (Some(min), None) => format!("{min} or more"),
                (None, Some(max)) => format!("{max} or less"),
                (None, None) => "a finite number".to_owned(),
            };
            return Err(RemoteError::Tuning { name: name.to_owned(), value, range });
        }
        self.values[at] = value;
        self.sets.push((step, at, value));
        Ok(())
    }

    /// Whether every value in `tuned` can be set on the project at `path`: the error
    /// [`Tuning::set`] gives for the first that cannot. A project file that does not read
    /// is let through, for loading it to say why.
    pub(crate) fn check(path: &Path, source: &Source, tuned: &[(String, f64)]) -> Result<(), RemoteError> {
        let project = source.read(path).ok().and_then(|text| crate::project::parse(&text).ok().flatten());
        let Some(project) = project else { return Ok(()) };
        let mut tuning = Self::new(project.tuning, &[]);
        for (name, value) in tuned {
            tuning.set(name, *value, 0)?;
        }
        Ok(())
    }

    /// Each entry with its value now.
    pub(crate) fn values(&self) -> impl Iterator<Item = (&Tunable, f64)> {
        self.entries.iter().zip(self.values.iter().copied())
    }

    /// The values that are not the project's, by name: what to load the game again with.
    pub(crate) fn set_values(&self) -> Vec<(String, f64)> {
        let changed = self.values().filter(|(entry, value)| entry.value != *value);
        changed.map(|(entry, value)| (entry.name.clone(), value)).collect()
    }

    /// Whether the entry `name` was set since the game was loaded.
    pub(crate) fn was_set(&self, name: &str) -> bool {
        self.sets().any(|(_, set, _)| set == name)
    }

    /// The project file says these values now: what each entry's own value is from here on.
    /// The entries are the same, and so are the values the game has.
    pub(crate) fn written(&mut self, entries: &[Tunable]) {
        for (entry, new) in self.entries.iter_mut().zip(entries) {
            entry.value = new.value;
        }
    }

    /// Every change since the game was loaded, in order: the step count, the name, the value.
    pub(crate) fn sets(&self) -> impl Iterator<Item = (u64, &str, f64)> {
        self.sets.iter().map(|(step, at, value)| (*step, self.entries[*at].name.as_str(), *value))
    }
}

impl crate::session::Session {
    /// Sets one of the project's tuning values, by its name under `[tuning]`: what
    /// `tuning.NAME` answers in a script from now on. It stays set when the game is
    /// loaded again ([`Session::reset`], [`Session::seek`]), and the game is then loaded
    /// with it in place. `E0415` for a name the project does not have, `E0435` for a
    /// value outside the entry's `min` and `max`.
    ///
    /// [`Session::reset`]: crate::session::Session::reset
    /// [`Session::seek`]: crate::session::Session::seek
    pub fn tune(&mut self, name: &str, value: f64) -> Result<(), RemoteError> {
        let game = &mut self.game;
        game.tuning.set(name, value, game.time.steps())?;
        game.scripts.tune(&game.tuning);
        // Not where the project's recording alone would have brought it.
        game.strayed = true;
        // The recording played with another value comes to other worlds.
        #[cfg(feature = "protocol")]
        self.frames.drop_all();
        Ok(())
    }

    /// Every tuning value set since the game was loaded, in order: how many steps had
    /// run, the name, the value. What was set before the game was loaded again is here
    /// at step 0. With the seed and the recording, this is the whole of a run.
    pub fn tuned(&self) -> Vec<(u64, String, f64)> {
        self.game.tuning.sets().map(|(step, name, value)| (step, name.to_owned(), value)).collect()
    }

    /// The tuning values that are not the project's own, `NAME=VALUE` each with a space
    /// between, in the project's order: what a picture of the game says made it, in its PNG
    /// text `frost set`. Empty for the game as its project file has it.
    pub fn off_default(&self) -> String {
        let said: Vec<String> =
            self.game.tuning.set_values().iter().map(|(name, value)| format!("{name}={value}")).collect();
        said.join(" ")
    }

    /// The project's tuning values as they stand: each name with its value now.
    pub fn tuning(&self) -> Vec<(String, f64)> {
        self.game.tuning.values().map(|(entry, value)| (entry.name.clone(), value)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_set_inside_its_range_written_down_and_carried_by_name() {
        let entry = |name: &str, value, min, max| Tunable {
            name: name.into(),
            value,
            min,
            max,
            step: None,
            about: None,
        };
        let entries =
            vec![entry("jump", 280.0, Some(100.0), Some(500.0)), entry("gravity", 900.0, None, None)];
        let mut tuning = Tuning::new(entries.clone(), &[]);
        assert!(tuning.set_values().is_empty());
        tuning.set("jump", 300.0, 7).unwrap();
        tuning.set("gravity", -1.5, 9).unwrap();
        assert_eq!(tuning.sets().collect::<Vec<_>>(), [(7, "jump", 300.0), (9, "gravity", -1.5)]);
        let over = tuning.set("jump", 501.0, 9).unwrap_err().to_string();
        assert!(
            over.starts_with("E0435: the tuning value `jump` cannot be 501: it is from 100 to 500."),
            "{over}"
        );
        assert_eq!(tuning.set("gravity", f64::NAN, 9).unwrap_err().code(), "E0435");
        let unknown = tuning.set("jmup", 1.0, 9).unwrap_err().to_string();
        assert!(unknown.contains("jmup") && unknown.contains("jump, gravity"), "{unknown}");

        // Loaded again: what was set is set from step 0; what no longer fits is let go.
        let set = tuning.set_values();
        assert_eq!(set, [("jump".to_owned(), 300.0), ("gravity".to_owned(), -1.5)]);
        let again = Tuning::new(entries, &set);
        assert_eq!(again.sets().collect::<Vec<_>>(), [(0, "jump", 300.0), (0, "gravity", -1.5)]);
        let narrower = Tuning::new(vec![entry("jump", 280.0, Some(100.0), Some(290.0))], &set);
        assert_eq!(narrower.values().map(|(_, value)| value).collect::<Vec<_>>(), [280.0]);
    }
}
