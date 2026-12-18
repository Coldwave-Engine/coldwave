//! `change.test {folder, with, before}`: a folder of changed files held to what it said
//! against the game as it is served, with no repository.
//!
//! The changed game is the served game's files with the folders of `with` over them, each
//! on the one before, and `folder` over those; the unchanged game the same without
//! `folder`, or, with `before`, that folder's files with `with` over them. Both are read
//! through [`Session::load_over`] and held to each other by [`between`], as `frost test
//! --says` holds the disk to a commit. Its answer is that test's, with the stages the
//! test went through, what it was played on and the lines each folder changed. Nothing
//! is written, and the served game is not touched: both games are loaded beside it.

use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;
use frost_remote::{listed, test_of, with_replay, Folders, Replay, Session};
use serde_json::{json, Value};

use crate::differs::folder_of;
use crate::run::RunError;
use crate::says::{between, holds, Said, Sides, Stop};

/// [`between`] for the folders asked: the answer, or a refusal's code and sentence.
pub(crate) fn tested(
    game: &Path,
    said: &mut [Said],
    folders: &Folders,
) -> Result<Value, (&'static str, String)> {
    let home = folder_of(game).to_owned();
    // Top first, as `Session::load_over` reads them.
    let under: Vec<PathBuf> = folders.with.iter().rev().cloned().collect();
    let changed: Vec<PathBuf> = folders.folder.iter().cloned().chain(under.iter().cloned()).collect();
    let unchanged = folders.before.clone().unwrap_or_else(|| home.clone());
    let as_at = match &folders.before {
        Some(before) => format!("in {}", slashed(before)),
        None => "as served".to_owned(),
    };
    let gone = &folders.gone;
    let old = Session::load_over(game, &under, gone, &unchanged).map_err(|error| {
        let with = if under.is_empty() { "" } else { " with the folders of \"with\"" };
        ("E0472", format!("E0472: {}: the game {as_at}{with} does not load: {error}", slashed(game)))
    })?;
    let mut hands: Vec<Value> = Vec::new();
    for (at, with) in folders.with.iter().enumerate() {
        let below: Vec<PathBuf> = folders.with[..at].iter().rev().cloned().collect();
        hands.push(json!({"folder": slashed(with), "lines": lines(with, &below, &home, gone)}));
    }
    if let Some(folder) = &folders.folder {
        hands.push(json!({"folder": slashed(folder), "lines": lines(folder, &under, &home, gone)}));
    }
    // With before alone the change is the game's own files, against before's; a file a
    // folder of with has is that folder's on both sides.
    if let (None, Some(before)) = (&folders.folder, &folders.before) {
        let shadowed = |line: &Value| {
            let path = line["path"].as_str().unwrap_or_default();
            under.iter().any(|with| with.join(path).is_file())
        };
        let own: Vec<Value> =
            lines(&home, &[], before, &[]).into_iter().filter(|line| !shadowed(line)).collect();
        hands.push(json!({"folder": slashed(&home), "lines": own}));
    }
    let on =
        json!({"landing": null, "with": folders.with.iter().map(|with| slashed(with)).collect::<Vec<_>>()});
    let new = match Session::load_over(game, &changed, gone, &home) {
        Ok(new) => new,
        Err(error) => {
            let line = format!("the change does not load: {error}");
            let said: Vec<Value> = said
                .iter()
                .map(|one| json!({"part": one.part, "from": one.from, "first_differs": null}))
                .collect();
            let steps = old.replay().map(|replay| replay.steps);
            return Ok(json!({
                "passes": false, "said": said, "differs": null, "shots": [], "game": slashed(game),
                "line": line, "warnings": [], "steps": steps, "on": on, "hands": hands,
                "stages": [
                    {"name": "loads", "passes": false, "line": line},
                    {"name": "plays", "passes": null, "line": null},
                    {"name": "said", "passes": null, "line": null},
                    {"name": "pictures", "passes": null, "line": null},
                    {"name": "put_back", "passes": null, "line": null},
                ],
            }));
        }
    };
    let again = (game.to_owned(), changed.clone(), gone.clone(), home.clone());
    let again = Box::new(move || Session::load_over(&again.0, &again.1, &again.2, &again.3).ok());
    let alone = match &folders.alone {
        Some((project, both)) => {
            let alone = Session::load(project).map_err(|error| {
                ("E0472", format!("E0472: {}: the change alone does not load: {error}", slashed(project)))
            })?;
            let both = both
                .iter()
                .map(|part| Said::read(part).map_err(|problem| ("E0413", format!("E0413: {problem}."))));
            Some((alone, both.collect::<Result<Vec<_>, _>>()?))
        }
        None => None,
    };
    let mut held = between(
        game,
        Sides {
            old,
            new,
            as_at,
            again,
            fails_in_words: true,
            alone,
            put_back: true,
            landed: folders.landed.clone(),
        },
        said,
    )
    .map_err(|error| {
        let code = match &error {
            RunError::Game(remote) => remote.code(),
            RunError::Stepped { error, .. } => error.code(),
            _ => "E0523",
        };
        (code, error.to_string())
    })?;
    // Only a together test that stopped on a field is played again, for that field.
    if !folders.with.is_empty() && held.json["differs"]["field"].is_string() {
        let comparison = crate::change_values::compare(game, folders, &held.json["differs"]);
        held.json["differs"]["comparison"] = comparison;
    }
    // A landing accepts the run of every saved test of the game too, held the same way.
    let saved = match (folders.accept, held.passed) {
        (true, true) => saved_tests(game, &home, &unchanged, &under, &changed, gone, said),
        _ => Vec::new(),
    };
    let red = saved.iter().find(|one| one.held && !one.passes);
    if let (true, true, None, Some(folder)) = (folders.accept, held.passed, red, &folders.folder) {
        accepted(game, folder, &home, &held, &saved)
            .map_err(|problem| ("E0478", format!("E0478: {problem}")))?;
    }
    let shots = held.json["shots"].as_array().map_or(0, Vec::len);
    let stage = |name: &str, passes: Option<bool>, line: Option<String>| json!({"name": name, "passes": passes, "line": line});
    let failed = Some(held.line.clone());
    let put = held.put.clone().map_or_else(
        || stage("put_back", None, None),
        |(passes, line)| stage("put_back", Some(passes), Some(line)),
    );
    let stages = match held.stopped {
        Some(Stop::Step | Stop::Together) => [
            stage("plays", Some(false), failed),
            stage("said", None, None),
            stage("pictures", None, None),
            put,
        ],
        Some(Stop::Unsaid) => [
            stage("plays", Some(true), Some("no step of the change failed before the test stopped".into())),
            stage("said", Some(false), failed),
            stage("pictures", None, None),
            put,
        ],
        Some(Stop::Picture) => [
            stage("plays", Some(true), Some(format!("{} steps, none failed", held.steps))),
            stage("said", Some(true), Some("it differs only where it said".into())),
            stage("pictures", Some(false), failed),
            put,
        ],
        Some(Stop::PutBack) | None => [
            stage("plays", Some(true), Some(format!("{} steps, none failed", held.steps))),
            stage("said", Some(true), Some("it differs only where it said".into())),
            stage("pictures", Some(true), Some(format!("{shots} shots, each as said"))),
            put,
        ],
    };
    let mut answer = held.json;
    let mut all = vec![stage("loads", Some(true), Some("the change loads".into()))];
    all.extend(stages);
    let mut line = held.line;
    if folders.accept {
        let told = match (red, saved.len()) {
            (Some(red), _) => format!("on the recording of the saved test {}, {}", red.run, red.line),
            (None, 0) => "no saved test of the game".to_owned(),
            (None, count) => {
                let wrote = saved.iter().filter(|one| one.run_now.is_some()).count();
                format!(
                    "{count} saved test{}, each as said; {wrote} run{} accepted",
                    plural(count),
                    plural(wrote)
                )
            }
        };
        let passes = match held.passed {
            true => Some(red.is_none()),
            false => None,
        };
        all.push(stage("tests", passes, passes.map(|_| told.clone())));
        if let Some(red) = red {
            (answer["passes"], answer["differs"]) = (json!(false), red.differs.clone());
            line = told;
        }
        answer["saved"] = saved.iter().map(Saved::answer).collect();
    }
    for (key, value) in [
        ("game", json!(slashed(game))),
        ("line", json!(line)),
        ("warnings", json!(held.warned)),
        ("steps", json!(held.steps)),
        ("on", on),
        ("hands", json!(hands)),
        ("stages", json!(all)),
    ] {
        answer[key] = value;
    }
    Ok(answer)
}

fn plural(count: usize) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

/// What one saved test of the game came to with the change.
struct Saved {
    /// Its project file, by its name in the game's folder.
    run: String,
    /// Whether, played on its own recording, the change differs only where it said.
    passes: bool,
    /// Whether its run held before the change: one that did not was never told it
    /// passed, and is neither held to the change nor written.
    held: bool,
    line: String,
    differs: Value,
    /// The run it now comes to, when it held, passes and that is another.
    run_now: Option<Replay>,
}

impl Saved {
    fn answer(&self) -> Value {
        json!({"run": self.run, "passes": self.passes, "held": self.held, "wrote": self.run_now.is_some(), "line": self.line})
    }
}

/// The saved tests of the game at `game`: each other project file at the top of its
/// folder that records a run and is a test of no other game (its `test_of` names this
/// one, or nothing), by name, in order.
fn saved_of(game: &Path, home: &Path) -> Vec<String> {
    let own = game.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let top = if home.as_os_str().is_empty() { Path::new(".") } else { home };
    let mut found: Vec<String> = fs::read_dir(top)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".toml") && *name != own)
        .filter(|name| {
            fs::read_to_string(top.join(name))
                .is_ok_and(|text| Session::replayed(&text) && test_of(&text).is_none_or(|of| of == own))
        })
        .collect();
    found.sort();
    found
}

/// Holds each saved test of the game to what the change said, on its own recording, as
/// the game's own is held (with no put-back stage and no third game): `home` is the game's
/// folder, `unchanged` the unchanged side's, `under` the folders both sides have and
/// `changed` the changed side's folders, top first.
fn saved_tests(
    game: &Path,
    home: &Path,
    unchanged: &Path,
    under: &[PathBuf],
    changed: &[PathBuf],
    gone: &[PathBuf],
    said: &[Said],
) -> Vec<Saved> {
    let mut all = Vec::new();
    for run in saved_of(game, home) {
        let path = home.join(&run);
        let old = || Session::load_over(&path, under, gone, unchanged);
        let held_before = || old().is_ok_and(|mut old| holds(&mut old));
        let mut fresh: Vec<Said> = said.iter().map(Said::afresh).collect();
        let tested = match (old(), Session::load_over(&path, changed, gone, home)) {
            (Err(error), _) => Err(format!("it does not load as served: {error}")),
            (_, Err(error)) => Err(format!("the change does not load: {error}")),
            (Ok(old), Ok(new)) => {
                let again = (path.clone(), changed.to_vec(), gone.to_vec(), home.to_owned());
                let again = Box::new(move || Session::load_over(&again.0, &again.1, &again.2, &again.3).ok());
                let as_at = "as served".to_owned();
                let sides = Sides {
                    old,
                    new,
                    as_at,
                    again,
                    fails_in_words: true,
                    alone: None,
                    put_back: false,
                    landed: Vec::new(),
                };
                between(&path, sides, &mut fresh).map_err(|error| error.to_string())
            }
        };
        all.push(match tested {
            Ok(test) => {
                let held = test.before.unwrap_or_else(held_before);
                let run_now = test.run.filter(|_| held && test.passed);
                Saved {
                    run,
                    passes: test.passed,
                    held,
                    line: test.line,
                    differs: test.json["differs"].clone(),
                    run_now,
                }
            }
            Err(line) => {
                Saved { run, passes: false, held: held_before(), line, differs: Value::Null, run_now: None }
            }
        });
    }
    all
}

/// Writes into `folder` what the change it holds comes to, as accepted: the project file
/// (the folder's, else the game's in `home`) with the recorded run it now comes to, when
/// that is another ([`crate::says::Held::run`]), the same for each saved test in `saved`,
/// and the picture of each shot it changed as it said, in `shots/`.
fn accepted(
    game: &Path,
    folder: &Path,
    home: &Path,
    held: &crate::says::Held,
    saved: &[Saved],
) -> Result<(), String> {
    let name = game.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let said =
        |error: std::io::Error, path: &Path| format!("{} could not be written ({error})", slashed(path));
    let runs = held.run.iter().map(|run| (&name, run));
    let runs = runs.chain(saved.iter().filter_map(|one| one.run_now.as_ref().map(|run| (&one.run, run))));
    for (name, run) in runs {
        let project = folder.join(name);
        let text = fs::read_to_string(&project)
            .or_else(|_| fs::read_to_string(home.join(name)))
            .map_err(|error| format!("{} could not be read ({error})", slashed(Path::new(name))))?;
        if let Some(text) = with_replay(&text, run) {
            fs::write(&project, text).map_err(|error| said(error, &project))?;
        }
    }
    for (shot, png) in &held.taken {
        let to = folder.join("shots").join(format!("{shot}.png"));
        fs::create_dir_all(folder.join("shots")).map_err(|error| said(error, &to))?;
        fs::write(&to, png).map_err(|error| said(error, &to))?;
    }
    Ok(())
}

/// The lines each file of `folder` changes, against the same file in the first folder of
/// `below` that has it, else in `under`: `{path, from, to}`, the first and last line of
/// the folder's file that differ (both null for a file that is not text). A file that is
/// the same is not listed; one the folder takes away (in `gone`) is `{path, from: null,
/// to: null, gone: true}`.
fn lines(folder: &Path, below: &[PathBuf], under: &Path, gone: &[PathBuf]) -> Vec<Value> {
    let mut changed = Vec::new();
    let taken = gone.iter().filter_map(|file| file.strip_prefix(folder).ok()).map(slashed);
    changed.extend(taken.map(|path| json!({"path": path, "from": null, "to": null, "gone": true})));
    for path in listed(folder) {
        let Ok(now) = fs::read(folder.join(&path)) else { continue };
        let was = below.iter().chain([&under.to_owned()]).find_map(|top| fs::read(top.join(&path)).ok());
        if was.as_ref() == Some(&now) {
            continue;
        }
        let was = was.unwrap_or_default();
        let (from, to) = match (std::str::from_utf8(&was), std::str::from_utf8(&now)) {
            (Ok(was), Ok(now)) => {
                let (was, now): (Vec<&str>, Vec<&str>) =
                    (was.split('\n').collect(), now.split('\n').collect());
                let first = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
                let most = was.len().min(now.len()) - first;
                let last =
                    was.iter().rev().zip(now.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
                let from = first + 1;
                (json!(from), json!((now.len() - last).max(from)))
            }
            _ => (Value::Null, Value::Null),
        };
        changed.push(json!({"path": path, "from": from, "to": to}));
    }
    changed.sort_by(|one, other| one["path"].as_str().cmp(&other["path"].as_str()));
    changed
}
