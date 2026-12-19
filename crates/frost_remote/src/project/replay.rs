//! What a project says its recorded game comes to: `replay` and `checkpoints`. The
//! checksum covers the whole run, not only the world the run ends in, so a change that
//! a later scene throws away still fails a test.

use toml::de::DeTable;

use super::{find, Item, ProjectError, Reader};

/// What a project's recorded game comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    /// How many steps the recorded game is played for.
    pub steps: u64,
    /// With `checkpoints`: the [`RunSum`] of the whole run. Without: the world's own
    /// checksum after the last step, which is all an older project file says.
    pub checksum: u64,
    /// The run's sum after some of its steps, in step order: where a run that strays
    /// is first seen to. `None` in a project file from before the run was summed.
    pub checkpoints: Option<Vec<(u64, u64)>>,
    /// The scripts' work up to some of its steps, as (step, loop turns and calls since the
    /// game was loaded), in step order: the same on every machine, so a run is held to it
    /// exactly. `None` in a project file that has none yet, which is not held to any.
    pub work: Option<Vec<(u64, u64)>>,
    /// The commit of the engine that wrote the checksum, as `frost test --write` says it:
    /// what a checksum that no longer holds is first held against. `None` in a project
    /// file that does not say.
    pub engine: Option<String>,
}

/// The checksum of a whole run: the world's checksum before the first step and after
/// every step, folded into one number in order. Two runs have the same sum only if
/// their worlds were the same at every step (as surely as any 64-bit sum says so).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunSum(u64);

impl Default for RunSum {
    fn default() -> Self {
        Self::new()
    }
}

impl RunSum {
    /// How many steps lie between one checkpoint and the next that `frost test --write`
    /// keeps; it also keeps one at every step in which a scene was started.
    pub const EVERY: u64 = 256;

    /// The sum of no worlds at all.
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    /// Folds in the world's checksum at the next moment of the run.
    pub fn add(&mut self, world: u64) {
        // FNV-1a over the checksum's eight bytes, low byte first.
        for byte in world.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    /// The sum so far.
    pub fn get(&self) -> u64 {
        self.0
    }
}

impl Reader<'_> {
    /// The `replay` table, and the `checkpoints` list beside it when there is one.
    pub(super) fn replay(
        &self,
        item: Item<'_, '_>,
        checkpoints: Option<Item<'_, '_>>,
        work: Option<Item<'_, '_>>,
    ) -> Result<Replay, ProjectError> {
        let replay = self.table("replay", item)?;
        self.only(replay, "replay.", &super::keys::names(super::keys::REPLAY))?;
        // A run not recorded yet has no checksum to write: sixteen zeros stand for it, and
        // `frost test --write` plays the steps and writes the real one over them.
        let missing = |key: &str, steps: u64| {
            ProjectError::BadValue {
            path: format!("replay.{key}"),
            problem: format!(
                "is missing. A `replay` has both. For a run not recorded yet write sixteen zeros for the checksum, `replay = {{ steps = {steps}, checksum = \"0000000000000000\" }}`, and run `frost test --write` on this file: it plays the steps and writes the real checksum over them."
            ),
            line: self.line(item.span().start),
        }
        };
        let steps = find(replay, "steps").ok_or_else(|| missing("steps", 600))?;
        let steps = self.whole("replay.steps", steps, 0, u64::from(u32::MAX), "a number of steps")?;
        let written = find(replay, "checksum").ok_or_else(|| missing("checksum", steps))?;
        let checksum = self.checksum("replay.checksum", written)?;
        let engine = find(replay, "engine").map(|item| self.string("replay.engine", item)).transpose()?;
        let work = work.map(|list| self.work(list, steps)).transpose()?;
        let Some(list) = checkpoints else {
            return Ok(Replay { steps, checksum, checkpoints: None, work, engine });
        };
        let bad = |path: String, problem: String, item: Item<'_, '_>| ProjectError::BadValue {
            path,
            problem,
            line: self.line(item.span().start),
        };
        let shape = "a list of [step, \"checksum\"] pairs, as `frost test --write` writes it";
        let pairs = list.get_ref().as_array().ok_or_else(|| self.wrong("checkpoints", shape, list))?;
        let mut checkpoints: Vec<(u64, u64)> = Vec::new();
        for (at, pair) in pairs.iter().enumerate() {
            let path = format!("checkpoints[{at}]");
            let [step, sum] = pair.get_ref().as_array().map_or(&[][..], |pair| &pair[..]) else {
                return Err(self.wrong(&path, "a [step, \"checksum\"] pair", pair));
            };
            let step = self.whole(&path, step, 0, steps, "a step of the replay")?;
            if checkpoints.last().is_some_and(|(before, _)| *before >= step) {
                let problem = format!("is at step {step}, which is not after the one before it. Checkpoints go in step order; `frost test --write` writes them.");
                return Err(bad(path, problem, pair));
            }
            checkpoints.push((step, self.checksum(&path, sum)?));
        }
        Ok(Replay { steps, checksum, checkpoints: Some(checkpoints), work, engine })
    }

    /// The `work` list: [step, units] pairs in step order, each step one of the replay's.
    fn work(&self, list: Item<'_, '_>, steps: u64) -> Result<Vec<(u64, u64)>, ProjectError> {
        let shape = "a list of [step, work] pairs, as `frost test --write` writes it";
        let pairs = list.get_ref().as_array().ok_or_else(|| self.wrong("work", shape, list))?;
        let mut work: Vec<(u64, u64)> = Vec::new();
        for (at, pair) in pairs.iter().enumerate() {
            let path = format!("work[{at}]");
            let [step, units] = pair.get_ref().as_array().map_or(&[][..], |pair| &pair[..]) else {
                return Err(self.wrong(&path, "a [step, work] pair", pair));
            };
            let step = self.whole(&path, step, 0, steps, "a step of the replay")?;
            let units = self.whole(&path, units, 0, i64::MAX as u64, "a number of loop turns and calls")?;
            if work.last().is_some_and(|(before, _)| *before >= step) {
                return Err(ProjectError::BadValue {
                    path,
                    problem: format!("is at step {step}, which is not after the one before it. `frost test --write` writes them in step order."),
                    line: self.line(pair.span().start),
                });
            }
            work.push((step, units));
        }
        Ok(work)
    }

    /// A checksum as it is written: 16 hex digits in a string.
    fn checksum(&self, path: &str, item: Item<'_, '_>) -> Result<u64, ProjectError> {
        let text = self.string(path, item)?;
        u64::from_str_radix(&text, 16).ok().filter(|_| text.len() == 16).ok_or_else(|| {
            ProjectError::BadValue {
                path: path.to_owned(),
                problem: format!(
                    "is \"{text}\", which is not a checksum: 16 hex digits, as `frost test --write` writes them."
                ),
                line: self.line(item.span().start),
            }
        })
    }
}

/// What a recording's own file says its run comes to: its `replay` and the `checkpoints`
/// beside it, which `frost test GAME.toml --recordings DIR` holds the game as it is now
/// to. `None` when it says nothing of its run. The game's own `work` is not a recording's.
pub fn recording_replay(text: &str) -> Result<Option<Replay>, ProjectError> {
    let root = DeTable::parse(text).map_err(|error| ProjectError::Syntax {
        message: error.message().to_owned(),
        line: error.span().map(|span| super::line_at(text, span.start)),
    })?;
    let root = root.get_ref();
    let reader = Reader { text };
    reader.only(root, "", &super::keys::names(super::keys::RECORDED))?;
    let Some(item) = find(root, "replay") else { return Ok(None) };
    reader.replay(item, find(root, "checkpoints"), None).map(Some)
}

/// A project file's text with its `replay` and `checkpoints` saying what `replay`
/// says: the one line rewritten and the list after it, everything else as it was.
/// `None` when the text is not a project file with a `replay`.
pub fn with_replay(text: &str, replay: &Replay) -> Option<String> {
    // Without the list it has now, and the comment above that list.
    let root = DeTable::parse(text).ok()?;
    let old =
        root.get_ref().iter().filter(|(key, _)| ["checkpoints", "work"].contains(&key.get_ref().as_ref()));
    let cuts: Vec<(usize, usize)> = old.map(|(key, value)| (key.span().start, value.span().end)).collect();
    let text = match cuts.is_empty() {
        false => crate::shipped::without(text, cuts),
        true => text.to_owned(),
    };
    let root = DeTable::parse(&text).ok()?;
    let (_, value) = root.get_ref().iter().find(|(key, _)| key.get_ref() == "replay")?;
    let (from, to) = (value.span().start, value.span().end);
    let line_end = text[to..].find('\n').map_or(text.len(), |at| to + at + 1);
    let mut out = String::with_capacity(text.len() + 256);
    out.push_str(&text[..from]);
    out.push_str(&format!("{{ steps = {}, checksum = \"{:016x}\"", replay.steps, replay.checksum));
    if let Some(engine) = &replay.engine {
        out.push_str(&format!(", engine = {engine:?}"));
    }
    out.push_str(" }");
    out.push_str(&text[to..line_end]);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("# The run's checksum on the way there, written by `frost test --write`: a test that\n");
    out.push_str("# fails says between which two of these steps the game first went another way.\n");
    let marks = replay.checkpoints.as_deref().unwrap_or_default();
    match marks.is_empty() {
        true => out.push_str("checkpoints = []\n"),
        false => {
            out.push_str("checkpoints = [\n");
            for row in marks.chunks(3) {
                let pairs: Vec<String> =
                    row.iter().map(|(step, sum)| format!("[{step}, \"{sum:016x}\"]")).collect();
                out.push_str(&format!("    {},\n", pairs.join(", ")));
            }
            out.push_str("]\n");
        }
    }
    if let Some(work) = replay.work.as_deref().filter(|work| work.iter().any(|(_, units)| *units > 0)) {
        out.push_str(
            "# The scripts' work on the way, written by `frost test --write`: loop turns and calls\n",
        );
        out.push_str(
            "# up to each step, the same on every machine. A test whose work differs fails at the line.\n",
        );
        out.push_str("work = [\n");
        for row in work.chunks(4) {
            let pairs: Vec<String> = row.iter().map(|(step, units)| format!("[{step}, {units}]")).collect();
            out.push_str(&format!("    {},\n", pairs.join(", ")));
        }
        out.push_str("]\n");
    }
    out.push_str(&text[line_end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_s_sum_depends_on_every_world_and_on_their_order() {
        let sum = |worlds: &[u64]| {
            let mut run = RunSum::new();
            worlds.iter().for_each(|world| run.add(*world));
            run.get()
        };
        assert_eq!(sum(&[]), 0xcbf2_9ce4_8422_2325);
        assert_eq!(sum(&[1, 2, 3]), sum(&[1, 2, 3]));
        assert_ne!(sum(&[1, 2, 3]), sum(&[1, 3, 2]), "order");
        assert_ne!(sum(&[1, 2, 3]), sum(&[1, 9, 3]), "a world on the way, with the same end");
        assert_ne!(sum(&[0]), sum(&[]), "a world of checksum 0 still counts");
        // Pinned: every project's `replay` depends on it.
        assert_eq!(sum(&[0x0123_4567_89ab_cdef]), 0x37eb_3f33_4776_1c55);
    }

    #[test]
    fn a_recording_s_own_file_says_the_run_it_comes_to_or_none() {
        let bare = "recording = [{ steps = 5, left = 1 }]\n";
        assert_eq!(recording_replay(bare).unwrap(), None);
        let held = format!("{bare}replay = {{ steps = 5, checksum = \"00000000000000ff\" }}\ncheckpoints = [[2, \"0000000000000001\"]]\n");
        let replay = recording_replay(&held).unwrap().unwrap();
        assert_eq!((replay.steps, replay.checksum, replay.checkpoints), (5, 255, Some(vec![(2, 1)])));
        assert_eq!(replay.work, None, "the game's own work is not a recording's");
        // What the file holds is only what a recording's file may.
        assert!(recording_replay(&format!("{held}scene = \"s.toml\"\n")).is_err());
        // And it is written over as a project file's is.
        let now = Replay { steps: 5, checksum: 7, checkpoints: Some(vec![]), work: None, engine: None };
        let written = with_replay(&held, &now).unwrap();
        assert_eq!(recording_replay(&written).unwrap(), Some(now));
    }

    #[test]
    fn a_replay_is_written_over_the_old_one_and_nothing_else_moves() {
        let text = "scene = \"a\"\n# Old.\ncheckpoints = [[1, \"0000000000000000\"]]\nreplay = { steps = 2, checksum = \"0000000000000001\" } # here\nseed = 3\n\n[window]\nsize = [8, 8]\n";
        let replay = Replay {
            steps: 700,
            checksum: 0xab,
            checkpoints: Some(vec![(256, 1), (300, 2), (512, 3), (600, 4)]),
            work: None,
            engine: None,
        };
        let written = with_replay(text, &replay).unwrap();
        assert_eq!(
            written,
            "scene = \"a\"\nreplay = { steps = 700, checksum = \"00000000000000ab\" } # here\n# The run's checksum on the way there, written by `frost test --write`: a test that\n# fails says between which two of these steps the game first went another way.\ncheckpoints = [\n    [256, \"0000000000000001\"], [300, \"0000000000000002\"], [512, \"0000000000000003\"],\n    [600, \"0000000000000004\"],\n]\nseed = 3\n\n[window]\nsize = [8, 8]\n"
        );
        // What was written reads back as what was meant, and writes the same text again.
        assert_eq!(super::super::parse(&written).unwrap().unwrap().replay, Some(replay.clone()));
        assert_eq!(with_replay(&written, &replay).unwrap(), written);
        let none = Replay { steps: 2, checksum: 1, checkpoints: Some(Vec::new()), work: None, engine: None };
        // The engine that wrote it is written into the one line, and read back.
        let by = Replay { engine: Some("0123456789ab".into()), ..replay.clone() };
        let signed = with_replay(&written, &by).unwrap();
        assert!(
            signed.contains("replay = { steps = 700, checksum = \"00000000000000ab\", engine = \"0123456789ab\" } # here\n"),
            "{signed}"
        );
        assert_eq!(super::super::parse(&signed).unwrap().unwrap().replay, Some(by.clone()));
        assert_eq!(with_replay(&signed, &by).unwrap(), signed);
        assert_eq!(with_replay(&signed, &replay).unwrap(), written, "and taken out again");
        assert!(with_replay("scene = \"a\"\nreplay = { steps = 2, checksum = \"0000000000000001\" }", &none)
            .unwrap()
            .ends_with("checkpoints = []\n"));
        assert_eq!(with_replay("scene = \"a\"\n", &none), None);
    }
}
