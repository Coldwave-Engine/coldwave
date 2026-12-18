//! A renamed script keeps its recorded runs.
//!
//! A script's `state` is kept in the world under the script's file name, and the world's
//! checksum covers that name (`World::checksum`), so a run recorded before a rename does
//! not hold after it although the game does the same. A checksum that left the name out
//! would move every recorded game that keeps a state (at least 37 of the 53 runs the
//! engine records of its own games), so the name stays in it and `project.rename`
//! carries it instead: each recorded run that plays the script is played once, before
//! anything is written, its run summed twice, as it is and as it is once the script has
//! its new name
//! ([`frost_core::World::checksum_renamed`]). When the first is what the project file
//! records, at every checkpoint and at the end, the second is written over it in the
//! same change as the names: the 16 digits of each sum and not a byte else. A run that
//! did not hold before the rename is left as it was, for `frost test` to say why.
//!
//! A renamed picture (any file but a script or a scene) is carried the same way: the world
//! holds its name as a text (each `Sprite`'s `image`), so the run is summed with each text
//! the rename writes over read as it is written now ([`frost_core::World::checksum_retexted`]),
//! only when no place that names it was left as it was (`force`), where the game would
//! not follow. A scene's name is in no checksum, and it moves no run.
//!
//! The game as accepted beside such a project file (`.frost/accepted/NAME`, which a failing
//! `frost test` plays to say where a game first went another way) is carried too, while it
//! is the game on disk: its list names the script by its new name, and the files the
//! change rewrites are kept as they are written. An older acceptance is left as it was.
//! Everything here is part of the change, so one `project.undo` takes it back byte for
//! byte.

use std::fs;
use std::ops::Range;
use std::path::PathBuf;

use frost_platform::slashed;
use serde_json::{json, Value};
use toml::de::{DeTable, DeValue};

use super::Rewrite;
use crate::session::Session;
use crate::RunSum;

/// What one recorded run comes to, as recorded and once the script is renamed: at the
/// end, and at each checkpoint the project file lists.
struct Summed {
    held: bool,
    was: u64,
    now: u64,
    checkpoints: Vec<u64>,
}

/// Plays the recording of the project file at `path`, the files as they are now, summing
/// its run as it is and as it is once `from` is named `to`. `None` when the file does not
/// run the script, has no `replay` or does not load.
fn summed(path: &std::path::Path, from: &str, to: &str, texts: Option<&[(&str, &str)]>) -> Option<Summed> {
    let mut game = Session::load(path).ok()?;
    if texts.is_none() && !game.scripts().iter().any(|script| script == from) {
        return None;
    }
    // A script's name is the name of its `state`; a picture's is a text the world holds.
    let renamed = |game: &crate::game::Game| match texts {
        None => game.checksum_renamed(from, to),
        Some(texts) => game.checksum_retexted(texts),
    };
    let replay = game.replay()?.clone();
    let wanted: Vec<u64> = replay.checkpoints.iter().flatten().map(|(step, _)| *step).collect();
    crate::keyframes::quietly(|| {
        let (mut was, mut now) = (RunSum::new(), RunSum::new());
        let mut last = (game.game.checksum(), renamed(&game.game));
        was.add(last.0);
        now.add(last.1);
        let (mut marks, mut failed) = (Vec::new(), false);
        while game.steps() < replay.steps {
            if game.step_recorded().is_err() {
                failed = true;
                break;
            }
            last = (game.game.checksum(), renamed(&game.game));
            was.add(last.0);
            now.add(last.1);
            if wanted.contains(&game.steps()) {
                marks.push((was.get(), now.get()));
            }
        }
        let summed = match &replay.checkpoints {
            Some(stored) => Summed {
                held: !failed
                    && marks.len() == stored.len()
                    && stored.iter().zip(&marks).all(|((_, sum), (had, _))| sum == had)
                    && was.get() == replay.checksum,
                was: was.get(),
                now: now.get(),
                checkpoints: marks.iter().map(|(_, sum)| *sum).collect(),
            },
            // An older project file records the world its run ends in, and no more.
            None => Summed {
                held: !failed && last.0 == replay.checksum,
                was: last.0,
                now: last.1,
                checkpoints: vec![],
            },
        };
        Some(summed)
    })
}

/// `text`, a project file, with the checksum of its `replay` written as `checksum` and its
/// checkpoints' as `checkpoints`, in order: only the 16 digits of each, every other byte
/// as it was. `None` when a sum is not where `frost test --write` writes it.
fn with_sums(text: &str, checksum: u64, checkpoints: &[u64]) -> Option<String> {
    let root = DeTable::parse(text).ok()?;
    let value =
        |key: &str| root.get_ref().iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value);
    let mut spans: Vec<(Range<usize>, u64)> = Vec::new();
    let DeValue::Table(replay) = value("replay")?.get_ref() else { return None };
    let (_, sum) = replay.iter().find(|(name, _)| name.get_ref() == "checksum")?;
    spans.push((sum.span(), checksum));
    if let Some(list) = value("checkpoints") {
        let DeValue::Array(pairs) = list.get_ref() else { return None };
        if pairs.len() != checkpoints.len() {
            return None;
        }
        for (pair, sum) in pairs.iter().zip(checkpoints) {
            let DeValue::Array(pair) = pair.get_ref() else { return None };
            spans.push((pair.get(1)?.span(), *sum));
        }
    }
    spans.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut out = text.to_owned();
    for (span, sum) in spans {
        let written = text.get(span.clone())?;
        let at = span.start + written.find(|c: char| c.is_ascii_hexdigit())?;
        if !text.get(at..at + 16)?.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        out.replace_range(at..at + 16, &format!("{sum:016x}"));
    }
    Some(out)
}

/// The project files at the top of the game's folder that record a run: the game's own
/// first, then the saved tests beside it by name.
fn recorded(session: &Session) -> Vec<PathBuf> {
    // A game served by a bare file name is in the folder the program runs in.
    let folder = Some(session.folder()).filter(|folder| !folder.as_os_str().is_empty());
    let mut beside: Vec<PathBuf> = fs::read_dir(folder.unwrap_or(std::path::Path::new(".")))
        .into_iter()
        .flatten()
        .flatten()
        // Named as the game's own path is, so a file is one name however it was found.
        .map(|entry| session.folder().join(entry.file_name()))
        .filter(|path| path.extension().is_some_and(|end| end == "toml") && path != session.path())
        .collect();
    beside.sort();
    std::iter::once(session.path().to_owned())
        .chain(beside)
        .filter(|path| fs::read_to_string(path).is_ok_and(|text| Session::replayed(&text)))
        .collect()
}

/// Carries the name of the script `from`, renamed `to`, through each recorded run that
/// plays it, into `rewrites` (the change's texts, by their paths before its moves; a
/// project file the rename wrote nothing else in is added): see the top of this file.
/// Answers each run that keeps the script's state, `{file, was, now, written, accepted}`.
/// `texts` is `None` for a script, whose `state` the world keeps under its name, and for
/// any other file the texts the rename writes over (`{was, now}` of each place, as spelled
/// there), which the world may hold: a picture in a `Sprite`'s `image`.
pub(super) fn carried(
    session: &Session,
    from: &str,
    to: &str,
    texts: Option<&[(&str, &str)]>,
    rewrites: &mut Vec<Rewrite>,
) -> Vec<Value> {
    let folder = session.folder().to_owned();
    let mut runs = Vec::new();
    let mut written = Vec::new();
    for path in recorded(session) {
        let Some(summed) = summed(&path, from, to, texts) else { continue };
        if summed.was == summed.now {
            // Nothing was ever kept under the name: the run does not move.
            continue;
        }
        let file = slashed(path.strip_prefix(&folder).unwrap_or(&path));
        let at = match rewrites.iter().position(|one| one.path == file) {
            Some(at) => Some(at),
            None => fs::read_to_string(&path).ok().map(|text| {
                rewrites.push(Rewrite { path: file.clone(), before: text.clone(), after: text });
                rewrites.len() - 1
            }),
        };
        let wrote = summed.held
            && at.is_some_and(|at| match with_sums(&rewrites[at].after, summed.now, &summed.checkpoints) {
                Some(text) => {
                    rewrites[at].after = text;
                    true
                }
                None => false,
            });
        if wrote {
            written.push((runs.len(), path.clone()));
        }
        runs.push(json!({
            "file": file, "was": format!("{:016x}", summed.was), "now": format!("{:016x}", summed.now),
            "written": wrote, "accepted": false,
        }));
    }
    // A project file the rename wrote nothing in, and whose run it did not write, stays.
    rewrites.retain(|one| one.before != one.after);
    for (at, path) in written {
        runs[at]["accepted"] = json!(accepted(session, &path, from, to, rewrites));
    }
    runs
}

/// Carries the game as accepted beside the project file at `path` (`.frost/accepted/NAME`)
/// into `rewrites`, when it is the game on disk: whether it did.
fn accepted(
    session: &Session,
    path: &std::path::Path,
    from: &str,
    to: &str,
    rewrites: &mut Vec<Rewrite>,
) -> bool {
    let folder = session.folder();
    let kept = crate::accepted_folder(path);
    let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("game");
    let at = format!(".frost/accepted/{stem}");
    let Ok(text) = fs::read_to_string(kept.join("manifest.json")) else { return false };
    let Ok(mut manifest) = serde_json::from_str::<Value>(&text) else { return false };
    let Some(files) = manifest["files"].as_array_mut() else { return false };
    // Accepted earlier than the files as they are: told against as it was.
    let as_on_disk = |file: &Value| {
        let hash = file["name"].as_str().and_then(|name| fs::read(folder.join(name)).ok());
        hash.map(|bytes| crate::accepted_hash(&bytes)).as_deref() == file["hash"].as_str()
    };
    if !files.iter().all(as_on_disk) {
        return false;
    }
    let mut kept_texts = Vec::new();
    for file in files.iter_mut() {
        let name = file["name"].as_str().unwrap_or_default().to_owned();
        if let Some(one) = rewrites.iter().find(|one| one.path == name) {
            file["hash"] = json!(crate::accepted_hash(one.after.as_bytes()));
            if let Some(copy) = file["kept"].as_str() {
                let Ok(before) = fs::read_to_string(kept.join(copy)) else { return false };
                kept_texts.push(Rewrite { path: format!("{at}/{copy}"), before, after: one.after.clone() });
            }
        }
        if name == from {
            file["name"] = json!(to);
        }
    }
    let after = serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n";
    kept_texts.push(Rewrite { path: format!("{at}/manifest.json"), before: text, after });
    rewrites.extend(kept_texts.into_iter().filter(|one| one.before != one.after));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_digits_of_each_sum_are_written_over() {
        let text = "scene = \"a\"\nreplay = { steps = 9, checksum = \"00000000000000aa\", engine = \"0.0.1 r9\" } # here\n# On the way.\ncheckpoints = [\n    [3, \"0000000000000001\"], [6, '0000000000000002'],\n]\n";
        assert_eq!(
            with_sums(text, 0xbb, &[0xc, 0xd]).unwrap(),
            "scene = \"a\"\nreplay = { steps = 9, checksum = \"00000000000000bb\", engine = \"0.0.1 r9\" } # here\n# On the way.\ncheckpoints = [\n    [3, \"000000000000000c\"], [6, '000000000000000d'],\n]\n"
        );
        let older = "replay = { steps = 2, checksum = \"0000000000000001\" }\n";
        assert_eq!(
            with_sums(older, 2, &[]).unwrap(),
            "replay = { steps = 2, checksum = \"0000000000000002\" }\n"
        );
        assert_eq!(with_sums(text, 1, &[1]), None, "a list of another length is not this run's");
    }
}
