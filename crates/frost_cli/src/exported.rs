//! `frost test --exported [web]`: every game under a folder, exported and held to the game
//! `frost` plays.
//!
//! ```text
//! $ frost test --exported fixtures/pong
//! fixtures/pong/game.toml: ok: exported for the desktop, 2124 steps to run checksum 53612952f7a0fbcf; the same again after a reset, and at steps 1062, 0 and 2124 after seeks
//! tested 1 game exported: all passed
//! ```
//!
//! `frost run`, `frost dev` and `frost test` play a game's own folder: its scripts as
//! written, compiled now, in a program that plays one game and ends. A player is given
//! something else: the files an export wrote, a game in C# with its scripts compiled
//! ahead of time into one library, in a program that loads that code once and may start
//! the game again. Three times a game played differently there and nothing said so (text
//! compared by another rule; a recording replayed in another frame; static fields
//! left by the game before). This plays what ships.
//!
//! For each game with a `replay`: the game is played under `frost` on its recorded input,
//! which gives the world's checksum at every step and must come to the run checksum the
//! project records. It is exported for the desktop, with its recording, into `exported/`
//! of the cache: the game's part of the export, which is its files as an export writes
//! them and its C# made into a library, by the compiler an export of it takes
//! (`FROST_FUSION_NATIVE`; `export::desktop_game`). No player is built,
//! since none is started: the player program is held by its own tests, and here a build
//! of one for each game's parts would be most of the time. The exported game is played
//! by a [`Route`] through the same five moves ([`held`]): from its start to the end, started again and played to the end, put
//! at a middle step, back at step 0 and on at the last step, each world's checksum the
//! one `frost` had at that step. The first that differs fails the game, and where both
//! worlds can be read (the desktop route) the line names the first value that differs,
//! by the compare a failing `frost test` uses ([`crate::differs`]).
//!
//! The routes: [`Desktop`] loads the exported folder in this program, which takes a C#
//! game's library as the export made it, .NET's compiled ahead of time or Fusion's machine
//! code (and fails the game when it took neither), so the code is loaded once and every
//! start after the first finds what the game before left. `web` adds the exported page in headless
//! Chrome, in both of its players ([`web`]). A phone is one more [`Route`]: the five moves
//! and what they are held to are not the desktop's.

use std::path::{Path, PathBuf};

use frost_platform::slashed;
use frost_remote::{RunSum, Session};
use serde_json::{json, Value};

use crate::differs::{every_difference, Differs};
use crate::run::RunError;

mod chrome;
mod web;

/// A game as it ships, played somewhere that keeps its code between two starts of it.
/// Every checksum is the world's, as `frost run` prints it.
pub(crate) trait Route {
    /// The game as the program first has it, at step 0 of its recorded run.
    fn start(&mut self) -> Result<u64, String>;
    /// Starts the game again in the same program, at step 0 of its recorded run.
    fn reset(&mut self) -> Result<u64, String>;
    /// Plays the recorded input on, a step for each of `want`, and stops after the first
    /// step whose world is not the one wanted: that step and its checksum.
    fn play(&mut self, want: &[u64]) -> Result<Option<(u64, u64)>, String>;
    /// Puts the game at `step` of its recorded run, back or on.
    fn seek(&mut self, step: u64) -> Result<u64, String>;
}

/// Where an exported game first went another way than `frost`'s.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Strayed {
    /// Which of the five moves it was, as the end of "... at step N, ".
    pub(crate) after: String,
    pub(crate) step: u64,
    /// The world's checksum there, exported and under `frost`.
    pub(crate) exported: u64,
    pub(crate) frost: u64,
}

/// Plays the game of `route` through the five moves and holds each world to `want`, the
/// world's checksum under `frost` at every step from 0. `Ok(None)` when all hold, the
/// first that does not otherwise, with the route standing there; `Err` when the route
/// itself failed. The middle step is half way, so with a run of one step it is step 0.
pub(crate) fn held(route: &mut dyn Route, want: &[u64]) -> Result<Option<Strayed>, String> {
    let last = want.len() as u64 - 1;
    let strayed = |after: &str, step: u64, exported: u64| {
        Some(Strayed { after: after.to_owned(), step, exported, frost: want[step as usize] })
    };
    for (after, again) in [("the first time it is played", false), ("played again after a reset", true)] {
        let at = if again { route.reset()? } else { route.start()? };
        if at != want[0] {
            return Ok(strayed(after, 0, at));
        }
        if let Some((step, at)) = route.play(&want[1..])? {
            return Ok(strayed(after, step, at));
        }
    }
    let middle = last / 2;
    for (after, step) in [
        (format!("after a seek back to step {middle}"), middle),
        ("after a seek back to step 0".to_owned(), 0),
        (format!("after a seek on to step {last}"), last),
    ] {
        let at = route.seek(step)?;
        if at != want[step as usize] {
            return Ok(strayed(&after, step, at));
        }
    }
    Ok(None)
}

/// The exported folder loaded in this program: see the top.
struct Desktop {
    session: Session,
}

impl Route for Desktop {
    fn start(&mut self) -> Result<u64, String> {
        Ok(self.session.checksum())
    }

    fn reset(&mut self) -> Result<u64, String> {
        self.session.reset().map_err(|error| error.to_string())?;
        Ok(self.session.checksum())
    }

    fn play(&mut self, want: &[u64]) -> Result<Option<(u64, u64)>, String> {
        for want in want {
            self.session.step_recorded().map_err(|error| error.to_string())?;
            if self.session.checksum() != *want {
                return Ok(Some((self.session.steps(), self.session.checksum())));
            }
        }
        Ok(None)
    }

    fn seek(&mut self, step: u64) -> Result<u64, String> {
        self.session.seek(step).map_err(|error| error.to_string())?;
        Ok(self.session.checksum())
    }
}

/// What became of one game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum State {
    Passed,
    Failed,
    /// No `replay`: no recorded run to play exported.
    NoReplay,
    /// Asked for in a browser, on a machine that cannot: said, and never a pass.
    Unplayed,
}

impl State {
    fn label(self) -> &'static str {
        match self {
            State::Passed => "ok",
            State::Failed => "FAILED",
            State::NoReplay => "no recorded run",
            State::Unplayed => "NOT PLAYED",
        }
    }

    fn name(self) -> &'static str {
        match self {
            State::Passed => "passed",
            State::Failed => "failed",
            State::NoReplay => "no_replay",
            State::Unplayed => "unplayed",
        }
    }
}

/// One game, checked: its line and what `--json` adds.
pub(crate) struct Checked {
    pub(crate) state: State,
    pub(crate) said: String,
    steps: Option<u64>,
    /// `{route, after, step, exported, frost, thing, part, field, ...}` of the first
    /// difference, for a game that strayed.
    differs: Value,
}

impl Checked {
    fn failed(said: String) -> Self {
        Self { state: State::Failed, said, steps: None, differs: Value::Null }
    }
}

/// Where the exports of `game` are written: a folder of its own in `exported/` of the
/// cache (`FROST_CACHE`, or the system's folder for caches), named by the game's folder
/// and its whole path, so two games of one name are two folders.
fn folder_of(game: &Path) -> Result<PathBuf, String> {
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|_| name != "FROST_CACHE");
    let chosen = std::env::var_os("FROST_CACHE").filter(|folder| !folder.is_empty() && folder != "off");
    // The system's folder for the engine's caches, beside what the cook keeps there.
    let beside = || frost_assets::Cache::folder_for(std::env::consts::OS, env)?.parent().map(Path::to_owned);
    let cache = chosen.map(PathBuf::from).or_else(beside).ok_or(
        "there is no folder to export it into: this system names none for caches. Set FROST_CACHE to one",
    )?;
    let whole = std::path::absolute(game).unwrap_or_else(|_| game.to_owned());
    let hash = frost_assets::sha256::sha256(slashed(&whole).as_bytes());
    let name = crate::differs::folder_of(&whole)
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || "-_".contains(*c)).collect();
    Ok(cache.join("exported").join(format!("{name}-{}", &hash.trim_start_matches("sha256:")[..12])))
}

/// Waits for the turn to check the game whose folder in the cache is `folder`: two
/// commands that check one game at once would write one folder. Let go when the file is
/// dropped; `None` when it cannot be taken, which costs only that.
fn turn(folder: &Path) -> Option<std::fs::File> {
    std::fs::create_dir_all(folder.parent()?).ok()?;
    let file = std::fs::File::create(folder.with_extension("lock")).ok()?;
    file.lock().ok()?;
    Some(file)
}

/// The world's checksum under `frost` at every step of the game's recorded run, from
/// step 0, with the session standing at the end; or why the game is not one to export:
/// it must come to the run its project records before an export is held to it.
fn wanted(game: &Path, session: &mut Session, replay: &frost_remote::Replay) -> Result<Vec<u64>, String> {
    let mut run = RunSum::new();
    let mut want = vec![session.checksum()];
    run.add(want[0]);
    for _ in 0..replay.steps {
        if let Err(error) = session.step_recorded() {
            return Err(format!("under `frost` step {} failed. {error}", session.steps()));
        }
        want.push(session.checksum());
        run.add(session.checksum());
    }
    let (came, kind) = match replay.checkpoints {
        Some(_) => (run.get(), "run"),
        None => (session.checksum(), "world"),
    };
    if came != replay.checksum {
        return Err(format!(
            "under `frost` the game comes to {kind} checksum {came:016x} and `replay` says {:016x}, so there is no recorded run to hold an export to: `frost test {}` says where it strays",
            replay.checksum,
            slashed(game)
        ));
    }
    Ok(want)
}

/// The C# scripts of an exported game that this program compiled now, taken from neither
/// library an export makes, .NET's nor Fusion's: then what was played is not what ships.
fn compiled_now(shipped: &Session) -> Vec<String> {
    let made = [shipped.ahead(), shipped.fused()].concat();
    let csharp = shipped.scripts().iter().filter(|script| script.ends_with(".cs"));
    csharp.filter(|script| !made.contains(&script.as_str())).cloned().collect()
}

/// What differs first between the game under `frost` and the exported one, both standing
/// at the step that strayed: a sentence, and its parts for `--json`.
fn first_difference(frost: &mut Session, shipped: &mut Session, step: u64) -> (String, Value) {
    if let Err(error) = frost.seek(step) {
        return (
            format!("the game under `frost` could not be put at step {step} to compare: {error}"),
            Value::Null,
        );
    }
    let all = match every_difference(frost, shipped) {
        Ok(all) => all,
        Err(error) => return (format!("the two worlds could not be compared: {error}"), Value::Null),
    };
    let more = match all.len().saturating_sub(1) {
        0 => String::new(),
        1 => ", and 1 more value differs".to_owned(),
        more => format!(", and {more} more values differ"),
    };
    let shown = |value: &Option<Value>| value.as_ref().map_or("not there".to_owned(), Value::to_string);
    match all.into_iter().next() {
        Some(Differs::Field { entity, component, field, now, was, .. }) => (
            format!("`{entity}.{component}.{field}` is {now} exported and {was} under `frost`{more}"),
            json!({"thing": entity, "part": component, "field": field, "exported": now, "frost": was}),
        ),
        Some(Differs::State { script, path, now, was }) => (
            format!(
                "`state.{path}` of {script} is {} exported and {} under `frost`{more}",
                shown(&now),
                shown(&was)
            ),
            json!({"thing": null, "part": format!("state:{script}"), "field": path, "exported": now, "frost": was}),
        ),
        Some(Differs::Only { what, now, part }) => (
            format!(
                "{what} is {} exported and {} under `frost`{more}",
                if now { "there" } else { "not there" },
                if now { "not there" } else { "there" }
            ),
            json!({"thing": null, "part": part, "field": null, "exported": now, "frost": !now}),
        ),
        Some(other) => (other.said(), Value::Null),
        None => (Differs::Hidden.said(), Value::Null),
    }
}

/// Checks one game: see the top. `browsers` adds the web route.
fn one(game: &Path, browsers: bool) -> Checked {
    let mut frost = match Session::load(game) {
        Ok(session) => session,
        Err(error) => return Checked::failed(format!("it does not load. {error}")),
    };
    let Some(replay) = frost.replay().cloned() else {
        let said = "nothing to play exported (no `replay` in the project)".to_owned();
        return Checked { state: State::NoReplay, said, steps: None, differs: Value::Null };
    };
    let steps = Some(replay.steps);
    let failed = |said: String| Checked { steps, ..Checked::failed(said) };
    let want = match wanted(game, &mut frost, &replay) {
        Ok(want) => want,
        Err(said) => return failed(said),
    };
    let folder = match folder_of(game) {
        Ok(folder) => folder,
        Err(said) => return failed(said),
    };
    // One check of a game at a time, among every `frost` that keeps its exports here.
    let _turn = turn(&folder);
    // The folder is this command's own, made again each time: nothing of an export before.
    let out = folder.join("desktop");
    let _ = std::fs::remove_dir_all(&out);
    if let Err(error) = crate::export::desktop_game(game, &out, true, crate::export::Engine::default()) {
        return failed(format!("it could not be exported for the desktop. {error}"));
    }
    // The game as a player has it: its sealed pack, opened and checked as a player opens it,
    // or its files as they are when the project asks for them loose.
    let project = out.join("game").join("game.toml");
    let shipped = out.join("game").join(frost_remote::PACK);
    let loaded = match shipped.is_file() {
        true => frost_remote::Pack::open(&shipped).map_err(|error| error.to_string()).and_then(|pack| {
            Session::from_pack_keeping(&project, (pack, None), |_, _| None, None)
                .map_err(|error| error.to_string())
        }),
        false => Session::load(&project).map_err(|error| error.to_string()),
    };
    let shipped = if shipped.is_file() { shipped } else { project };
    let mut desktop = match loaded {
        Ok(session) => Desktop { session },
        Err(error) => {
            return failed(format!(
                "exported for the desktop it does not load ({}). {error}",
                slashed(&shipped)
            ))
        }
    };
    let now = compiled_now(&desktop.session);
    if !now.is_empty() {
        return failed(format!(
            "exported for the desktop, {} compiled now and not taken from the library the export made, so what was played is not what ships ({})",
            now.join(", ") + if now.len() == 1 { " was" } else { " were" },
            slashed(&shipped)
        ));
    }
    match held(&mut desktop, &want) {
        Err(error) => return failed(format!("exported for the desktop it stopped. {error}")),
        Ok(Some(strayed)) => {
            let (what, mut differs) = first_difference(&mut frost, &mut desktop.session, strayed.step);
            if differs.is_null() {
                differs = json!({});
            }
            differs["route"] = json!("desktop");
            differs["after"] = json!(strayed.after);
            differs["step"] = json!(strayed.step);
            differs["checksums"] = json!({"exported": format!("{:016x}", strayed.exported), "frost": format!("{:016x}", strayed.frost)});
            let said = format!(
                "exported for the desktop the game goes another way at step {}, {}: {what}. The world's checksum there is {:016x} exported and {:016x} under `frost`, which plays the game's own folder and never sees this. The exported game is {}",
                strayed.step, strayed.after, strayed.exported, strayed.frost, slashed(&shipped)
            );
            return Checked { state: State::Failed, said, steps, differs };
        }
        Ok(None) => {}
    }
    let last = replay.steps;
    let kind = if replay.checkpoints.is_some() { "run" } else { "world" };
    let fused = desktop.session.fused();
    let fused = match fused.is_empty() {
        true => String::new(),
        false => format!("{} as Fusion's machine code, ", fused.join(", ")),
    };
    let mut said = format!(
        "exported for the desktop, {fused}{last} steps to {kind} checksum {:016x}; the same again after a reset, and at steps {}, 0 and {last} after seeks",
        replay.checksum,
        last / 2
    );
    if !browsers {
        return Checked { state: State::Passed, said, steps, differs: Value::Null };
    }
    match web::played(game, &folder, &want) {
        web::Played::Held => {
            said += "; and in a browser, in the WebGPU player and the WebGL2 one";
            Checked { state: State::Passed, said, steps, differs: Value::Null }
        }
        web::Played::Unplayed(why) => {
            let said = format!("{said}; NOT PLAYED IN A BROWSER: {why}");
            Checked { state: State::Unplayed, said, steps, differs: Value::Null }
        }
        web::Played::Stopped(why) => failed(format!("{said}; in a browser it stopped. {why}")),
        web::Played::Strayed(backend, strayed) => {
            let differs = json!({
                "route": backend, "after": strayed.after, "step": strayed.step,
                "checksums": {"exported": format!("{:016x}", strayed.exported), "frost": format!("{:016x}", strayed.frost)},
            });
            let said = format!(
                "{said}; in a browser's {} player the game goes another way at step {}, {}: the world's checksum there is {:016x} in the page and {:016x} under `frost`. A page's world cannot be read value by value: the exported page is {}, and `frost play` serves it",
                web::named(backend), strayed.step, strayed.after, strayed.exported, strayed.frost, slashed(&folder.join("web"))
            );
            Checked { state: State::Failed, said, steps, differs }
        }
    }
}

const USAGE: &str = "Usage: frost test --exported [web] [--json] [GAME.toml | FOLDER]...";

/// `frost test --exported`: reads the arguments and checks. `Ok(true)` when every game
/// with a recorded run passed.
pub(crate) fn test(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let started = std::time::Instant::now();
    let (mut json, mut browsers, mut given) = (false, false, Vec::new());
    let mut rest = args.iter().peekable();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--exported" => match rest.peek().map(|next| next.as_str()) {
                Some("web") => {
                    browsers = true;
                    rest.next();
                }
                Some("desktop") => {
                    rest.next();
                }
                _ => {}
            },
            "--json" => json = true,
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` does not go with `--exported`.")));
            }
            place => given.push(PathBuf::from(place)),
        }
    }
    let (games, skipped) = crate::test::games(given)?;
    frost_script::hold_prints();
    let (mut counts, mut runs) = ([0usize; 4], Vec::new());
    // Several games at once, each on a thread of its own, told in the folder's order (as
    // `frost test` does); one at a time where a browser is opened for each.
    let at_once = if browsers { 1 } else { crate::test::at_once(games.len()) };
    crate::test::each_in_order(
        &games,
        at_once,
        |game| {
            let checked = one(game, browsers);
            let _ = frost_script::hold_prints();
            checked
        },
        |game, checked| {
            counts[checked.state as usize] += 1;
            if json {
                runs.push(json!({
                    "run": slashed(game),
                    "passed": !matches!(checked.state, State::Failed | State::Unplayed),
                    "state": checked.state.name(),
                    "steps": checked.steps,
                    "differs": checked.differs,
                    "said": checked.said,
                }));
            } else {
                println!("{}: {}: {}", slashed(game), checked.state.label(), checked.said);
            }
        },
    );
    let [passed, failed, unrecorded, unplayed] = counts;
    if json {
        let took_ms = started.elapsed().as_millis() as u64;
        println!(
            "{}",
            json!({"next": NEXT, "exported": if browsers { "web" } else { "desktop" }, "runs": runs, "passed": passed, "failed": failed, "no_replay": unrecorded, "unplayed": unplayed, "took_ms": took_ms})
        );
        return Ok(failed + unplayed == 0);
    }
    for (skipped, why) in &skipped {
        println!("{}: skipped: {why}", slashed(skipped));
    }
    let count = if games.len() == 1 { "1 game".to_owned() } else { format!("{} games", games.len()) };
    println!("tested {count} exported: {}", summary(passed, failed, unrecorded, unplayed));
    Ok(failed + unplayed == 0)
}

/// What follows a check that passed: the stores' own list.
pub(crate) const NEXT: &str = "frost store check android game.toml";

/// The last line: how many passed, failed, had no recorded run and were not played in a
/// browser. A game with no recorded run is never counted among those that pass.
fn summary(passed: usize, failed: usize, unrecorded: usize, unplayed: usize) -> String {
    let mut parts = Vec::new();
    if failed > 0 {
        parts.push(format!("{failed} failed"));
    }
    if unplayed > 0 {
        parts.push(format!("{unplayed} not played in a browser"));
    }
    if unrecorded > 0 {
        parts.push(format!("{unrecorded} {} no recorded run", if unrecorded == 1 { "has" } else { "have" }));
    }
    match (parts.is_empty(), passed) {
        (true, _) => "all passed".to_owned(),
        (false, 0) => parts.join(", "),
        (false, passed) if failed + unplayed == 0 => {
            format!("{passed} {}, {}", if passed == 1 { "passes" } else { "pass" }, parts.join(", "))
        }
        (false, _) => parts.join(", "),
    }
}

#[cfg(test)]
#[path = "exported/tests.rs"]
mod tests;
