//! `frost test`: every game under a folder, held to what it says of itself.
//!
//! ```text
//! $ frost test fixtures
//! fixtures/breaker/game.toml: ok: 7236 steps to run checksum 9301dbc80f057bbb, 4 shots the same
//! fixtures/pong/game.toml: FAILED: step 2124 has world checksum 0a1b2c3d4e5f6071, and `replay` says 53612952f7a0fbcf
//! fixtures/2d/game.toml: no recorded run: nothing to replay (no `replay` in the project), 1 shot the same
//! tested 3 games: 1 failed, 1 has no recorded run
//! ```
//!
//! A game with no `replay` has no recorded run to be held to: it is neither passed nor
//! failed, said so on its line and counted apart (`state: "no_replay"` and the count
//! `no_replay` in `--json`). It fails all the same when it does not load or a shot differs.
//!
//! A game is a file named `game.toml`; a folder is searched for them, and a file is
//! tested as it is. Each game is loaded (what `frost check` lists as an error fails it),
//! played with no window on its recorded input for the steps its `replay` gives and held
//! to that checksum, and its `shots` are taken and compared with their pictures.
//!
//! The checksum is of the whole run: the world before the first step and after every
//! step, folded into one number ([`RunSum`]). A game that ends on the same world after
//! going another way on the way there fails. `checkpoints` beside `replay` are that
//! number at some steps, so a failure says between which two the game first strayed.
//! `frost test --write` plays each game and writes both into its project file and takes a
//! shot's first picture; such a game's line says `ACCEPTED:`. A kept picture that changed
//! is left, the frame now and what changed written beside it (`shots/NAME.new.png`,
//! `.diff.png`) and the line says `NOT FINISHED:`, until `--accept-shots`. A project
//! from before this, with a `replay` and no `checkpoints`, is held to the world of its
//! last step alone, and its line says so. `frost test --restore` asks another question
//! of the same recording, whether the game can be put back to a snapshot
//! ([`crate::restore`]), and neither holds it to its checksum nor takes its shots. What a
//! game's scripts `print` is shown under its line only when it failed. The
//! exit status is 1 when a game failed. Shots need a graphics adapter: on a machine
//! with none they are skipped, said so, and the game is judged by its replay alone.
//!
//! The games of a folder are tested several at the same time, each on a thread of its
//! own ([`each_in_order`]), and told in the folder's order: the lines one after another
//! would print. A game shares nothing with another. `--write` tests one at a time.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;
use frost_remote::{with_replay, Replay, RunSum, Session};

use crate::changes::{engine, hint};
use crate::differs::told;
use crate::run::RunError;

pub(crate) const USAGE: &str = "Usage: frost test [--write [--accept-shots] | --restore] [--against DIR] [--set NAME=VALUE]... [--json] [GAME.toml | FOLDER]...\n       frost test GAME.toml --recordings DIR [--write] [--set NAME=VALUE]...\n       frost test --unaccept RUN.toml [--json]\n       frost test --says PART[@STEP]... [--against REV] [--json] [GAME.toml | FOLDER]...\n       frost test --exported [web] [--json] [GAME.toml | FOLDER]...";

/// What `frost test` does with a game's replay.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Holds the game to it.
    Hold,
    /// Writes what it comes to into the project file.
    Write,
    /// Puts the game back to a snapshot on the way: see [`crate::restore`].
    Restore,
}

/// `frost test`: reads the arguments and tests. `Ok(true)` means every game passed.
pub(crate) fn test(args: &[String]) -> Result<bool, RunError> {
    if args.iter().any(|arg| arg == "--says") {
        return says(args);
    }
    if args.iter().any(|arg| arg == "--unaccept") {
        return unaccept(args);
    }
    if args.iter().any(|arg| arg == "--exported") {
        return crate::exported::test(args);
    }
    // `--json`: one line for the whole test, for a program to read, with the engine's
    // own time for it (`took_ms`: the one field that differs from run to run).
    let json = args.iter().any(|arg| arg == "--json");
    let started = std::time::Instant::now();
    let mut args: Vec<String> = args.iter().filter(|arg| *arg != "--json").cloned().collect();
    // `--against DIR`: what was accepted is kept in DIR, not beside the project.
    if let Some(at) = args.iter().position(|arg| arg == "--against") {
        let folder = args.get(at + 1).cloned().ok_or_else(|| {
            RunError::Usage("`--against` needs a folder after it: one `frost test --write` kept a game in (.frost/accepted/NAME).".into(), USAGE)
        })?;
        args.drain(at..at + 2);
        let _ = AGAINST.set(PathBuf::from(folder));
    }
    let recordings = crate::recordings::folder(&mut args)?;
    // `--set NAME=VALUE`: every game is played with that tuning value in place of its own.
    let mut set = Vec::new();
    while let Some(at) = args.iter().position(|arg| arg == "--set") {
        let text = args.get(at + 1).cloned().unwrap_or_default();
        let (name, value) = crate::run::tuning_value(&text)
            .ok_or_else(|| RunError::Usage(crate::run::not_tuning("--set", &text), USAGE))?;
        set.push((name, value.parse::<f64>().unwrap_or(f64::NAN)));
        args.drain(at..(at + 2).min(args.len()));
    }
    if !set.is_empty() && args.iter().any(|arg| arg == "--write") {
        let problem = "`--set` plays another game than the project's: `--write` would keep what it comes to as the project's own. Change the project's [tuning] to accept it.";
        return Err(RunError::Usage(problem.to_owned(), USAGE));
    }
    let _ = SET.set(set);
    let flags = ["--write", "--accept-shots", "--restore"];
    if let Some(flag) = args.iter().find(|arg| arg.starts_with("--") && !flags.contains(&arg.as_str())) {
        return Err(RunError::Usage(format!("`{flag}` is not an option of `frost test`."), USAGE));
    }
    let asked = |flag: &str| args.iter().any(|arg| arg == flag);
    let mode = match (asked("--write"), asked("--restore")) {
        (true, true) => {
            let problem = "`--write` and `--restore` are two runs: give one of them.".to_owned();
            return Err(RunError::Usage(problem, USAGE));
        }
        (true, false) => Mode::Write,
        (false, true) => Mode::Restore,
        (false, false) => Mode::Hold,
    };
    // `--write` takes a shot's first picture, and writes over one that changed only when this
    // says so (an agent's `--write` once replaced one without a word).
    let accept_shots = asked("--accept-shots");
    if accept_shots && mode != Mode::Write {
        let problem =
            "`--accept-shots` goes with `--write`: it lets the Accept write over kept pictures that changed."
                .to_owned();
        return Err(RunError::Usage(problem, USAGE));
    }
    let given: Vec<PathBuf> =
        args.iter().filter(|arg| !flags.contains(&arg.as_str())).map(PathBuf::from).collect();
    if let Some(folder) = recordings {
        let others = json || mode == Mode::Restore || accept_shots;
        return crate::recordings::test(&given, &folder, mode == Mode::Write, others);
    }
    let games = games(given)?;
    let (mut failed, mut unrecorded, mut first) = (0, 0, None::<PathBuf>);
    let (games, skipped) = games;
    // What a game's scripts print is shown only under a game that failed.
    frost_script::hold_prints();
    let mut runs = Vec::new();
    // An Accept writes the games' files, and one game's saved tests are files beside it:
    // one at a time. Every other run reads only.
    let at_once = if mode == Mode::Write { 1 } else { at_once(games.len()) };
    each_in_order(
        &games,
        at_once,
        |game| judge(game, mode, accept_shots, json),
        |game, judged| {
            failed += usize::from(!judged.passed);
            first = first.take().or_else(|| (!judged.passed).then(|| game.to_owned()));
            unrecorded += usize::from(judged.state == State::NoReplay);
            if let Some(run) = judged.run {
                runs.push(run);
                return;
            }
            // What `--write` wrote is accepted, and said so in capitals, as a failure is.
            let label = match (mode, judged.state) {
                (Mode::Write, State::Passed) if judged.wrote => "ACCEPTED",
                (Mode::Write, State::Failed) if judged.said.contains(crate::shots::UNREPLACED) => {
                    "NOT FINISHED"
                }
                (_, state) => state.label(),
            };
            println!("{}: {label}: {}", slashed(game), judged.said);
            for warning in &judged.warned {
                println!("  warning: {warning}");
            }
            for failure in &judged.failures {
                println!("  C# test: {failure}");
            }
            for line in judged.printed.iter().filter(|_| !judged.passed) {
                println!("  printed: {line}");
            }
        },
    );
    if json {
        let took_ms = started.elapsed().as_millis() as u64;
        let passed = games.len() - failed - unrecorded;
        println!(
            "{}",
            serde_json::json!({"next": crate::next::command("test"), "runs": runs, "passed": passed, "failed": failed, "no_replay": unrecorded, "took_ms": took_ms})
        );
        return Ok(failed == 0);
    }
    for (skipped, why) in &skipped {
        println!("{}: skipped: {why}", slashed(skipped));
    }
    let count = if games.len() == 1 { "1 game".to_owned() } else { format!("{} games", games.len()) };
    println!("tested {count}: {}", summary(games.len(), failed, unrecorded));
    first.filter(|_| mode == Mode::Hold).inspect(|game| crate::next::failed(game));
    Ok(failed == 0)
}

/// One game, tested: all that its line, or its part of `--json`, says.
struct Judged {
    passed: bool,
    state: State,
    /// The rest of its line.
    said: String,
    /// What running it warned of.
    warned: Vec<String>,
    /// What its scripts printed.
    printed: Vec<String>,
    /// Whether `--write` wrote a file of it.
    wrote: bool,
    /// Its object in `--json`, when that was asked for.
    run: Option<serde_json::Value>,
    /// Each of its C# unit tests that failed, or what stopped them building.
    failures: Vec<String>,
}

/// Tests one game, on the thread that calls: what is noted of a game on the way is kept
/// for each thread apart (the stretch that differs, what was found, what scripts print),
/// and is all taken here before the thread tests another.
fn judge(game: &Path, mode: Mode, accept_shots: bool, json: bool) -> Judged {
    let _ = crate::differs::take_found();
    let (mut passed, mut said, warned, steps) = one(game, mode, accept_shots);
    // The game's own unit tests, when it has them: on its line, and a failure fails it.
    let unit = crate::unit_tests::project(game)
        .filter(|_| mode == Mode::Hold)
        .map(|tests| crate::unit_tests::run(&tests));
    if let Some(unit) = &unit {
        passed &= unit.ok();
        said = format!("{said}; {}", unit.said);
    }
    // Nothing failed and there was no recorded run to hold it to: not a pass.
    let state = match (passed, steps) {
        (false, _) => State::Failed,
        (true, None) => State::NoReplay,
        (true, Some(_)) => State::Passed,
    };
    let wrote = NOTE.with_borrow(|note| !note.wrote.is_empty());
    let mut run = json.then(|| run(game, state, &said, steps));
    if let (Some(run), Some(unit)) = (&mut run, &unit) {
        run["csharp_tests"] = unit.json();
    }
    let failures = unit.map(|unit| unit.failures).unwrap_or_default();
    Judged { passed, state, said, warned, printed: frost_script::hold_prints(), wrote, run, failures }
}

/// How many games are tested at the same time: half the machine's processors, six at
/// most (each game with shots opens a graphics device), and no more than there are games.
pub(crate) fn at_once(games: usize) -> usize {
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    (processors / 2).clamp(1, 6).min(games.max(1))
}

/// Calls `judge` for every game, `at_once` of them at the same time each on a thread of
/// its own, and `each` with what it answered in the order of `games`, whichever was done
/// first: what is printed is the same lines in the same order as one at a time. Games
/// share nothing: each is a session of its own, loaded from its own files, and a session
/// keeps what it knows on its thread. With `at_once` 1 everything is done on this thread.
pub(crate) fn each_in_order<T: Send>(
    games: &[PathBuf],
    at_once: usize,
    judge: impl Fn(&Path) -> T + Sync,
    mut each: impl FnMut(&Path, T),
) {
    if at_once <= 1 {
        return games.iter().for_each(|game| each(game, judge(game)));
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (send, done) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let mut started = 0;
        for _ in 0..at_once {
            let (send, next, judge) = (send.clone(), &next, &judge);
            // A game is played on a stack as deep as the first thread's.
            let worker = std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(scope, move || {
                frost_script::hold_prints();
                loop {
                    let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(game) = games.get(at) else { break };
                    if send.send((at, judge(game))).is_err() {
                        break;
                    }
                }
            });
            started += usize::from(worker.is_ok());
        }
        drop(send);
        // With no thread to be had: on this one, as ever.
        if started == 0 {
            return games.iter().for_each(|game| each(game, judge(game)));
        }
        let (mut waiting, mut due) = (std::collections::BTreeMap::new(), 0);
        for (at, judged) in done {
            waiting.insert(at, judged);
            while let Some(judged) = waiting.remove(&due) {
                each(&games[due], judged);
                due += 1;
            }
        }
    });
}

/// What became of one game: a game with no `replay` has no recorded run to be held to,
/// which is neither a pass nor a failure.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Passed,
    Failed,
    NoReplay,
}

impl State {
    /// What a game's line says after its name.
    fn label(self) -> &'static str {
        match self {
            State::Passed => "ok",
            State::Failed => "FAILED",
            State::NoReplay => "no recorded run",
        }
    }

    /// `state` in `--json`.
    fn name(self) -> &'static str {
        match self {
            State::Passed => "passed",
            State::Failed => "failed",
            State::NoReplay => "no_replay",
        }
    }
}

/// The last line of `frost test`: of `games`, how many failed and how many had no recorded
/// run. Games with no recorded run are never counted among those that pass.
fn summary(games: usize, failed: usize, unrecorded: usize) -> String {
    let passed = games - failed - unrecorded;
    let without = match unrecorded {
        0 => None,
        1 => Some("1 has no recorded run".to_owned()),
        many => Some(format!("{many} have no recorded run")),
    };
    match (failed, without) {
        (0, None) => "all passed".to_owned(),
        (0, Some(without)) if passed == 0 => without,
        (0, Some(without)) => format!("{passed} {}, {without}", if passed == 1 { "passes" } else { "pass" }),
        (failed, None) => format!("{failed} failed"),
        (failed, Some(without)) => format!("{failed} failed, {without}"),
    }
}

/// What a failing run says beside its line in `frost test --json`, noted on the way: the
/// stretch of steps its run checksum first differs in, from the checkpoint that held to the
/// one that did not; why no step could be named, as one plain sentence; and whether
/// `frost test --write` would accept the run as it stands (not when the game does not load
/// or a step fails).
#[derive(Default)]
struct Note {
    stretch: Option<(u64, u64)>,
    reason: Option<String>,
    sound: bool,
    /// The game's files `--write` wrote, as `run` names them, with the SHA-256 of what
    /// was written: [`written`].
    wrote: Vec<serde_json::Value>,
}

/// A file the engine wrote, as `--json` gives it: its path and the SHA-256 of its bytes,
/// 64 hex digits, for a program to tell the engine's write from one made after it.
pub(crate) fn written(path: &str, bytes: &[u8]) -> serde_json::Value {
    let hash = frost_assets::sha256::sha256(bytes);
    serde_json::json!({"path": path, "sha256": hash.trim_start_matches("sha256:")})
}

thread_local! {
    static NOTE: RefCell<Note> = RefCell::default();
}

fn note(change: impl FnOnce(&mut Note)) {
    NOTE.with_borrow_mut(change);
}

/// One game's line of `frost test --json`: whether it passed, how long its run is, what a
/// failure was told against ("accepted", "git", or "checkpoints" when no game could be
/// played beside it) and what differs first, the .NET it was accepted on when this is
/// another, and the line `frost test` prints.
///
/// `state` is "passed", "failed" or "no_replay" (no recorded run to hold it to). `passed`
/// is kept for the programs that read it and is false only for a failure: a reader that
/// must tell a pass from a game with no recorded run reads `state`.
fn run(game: &Path, state: State, said: &str, steps: Option<u64>) -> serde_json::Value {
    let passed = state != State::Failed;
    let (against, differs) = match crate::differs::take_found() {
        _ if passed => (None, serde_json::Value::Null),
        Some((kind, detail)) => (Some(kind), detail),
        None => (said.contains("goes another way").then_some("checkpoints"), serde_json::Value::Null),
    };
    let note = NOTE.take();
    let stretch =
        note.stretch.filter(|_| !passed).map(|(from, to)| serde_json::json!({"from": from, "to": to}));
    let reason = note.reason.filter(|_| !passed && differs.is_null());
    let dotnet = crate::accepted::runtimes(game, self::against())
        .map(|(accepted, here)| serde_json::json!({"accepted": accepted, "here": here}));
    serde_json::json!({
        "run": slashed(game),
        "passed": passed,
        "state": state.name(),
        "steps": steps,
        "against": against,
        "differs": differs,
        "stretch": stretch,
        "reason": reason,
        "accept_sound": passed || note.sound,
        "test_of": fs::read_to_string(game).ok().as_deref().and_then(frost_remote::test_of),
        "wrote": note.wrote,
        "dotnet": dotnet,
        "said": said,
    })
}

/// The games the places name, or `.` when none is named, and the exported copies
/// found and left out.
/// Why a game is passed over: one exported (see [`find`]), or one in C# where this `frost`
/// has no C#.
const EXPORTED: &str = "an exported copy of a game; name the file to test it";
#[cfg(not(feature = "dotnet"))]
const IN_CSHARP: &str = "a game in C#, and this frost was built without C# (the `dotnet` feature)";

pub(crate) type Skipped = Vec<(PathBuf, &'static str)>;

pub(crate) fn games(given: Vec<PathBuf>) -> Result<(Vec<PathBuf>, Skipped), RunError> {
    let places = if given.is_empty() { vec![PathBuf::from(".")] } else { given };
    let (mut games, mut skipped) = (Vec::new(), Vec::new());
    for place in &places {
        match place.is_dir() {
            true => find(place, &mut games, &mut skipped),
            false => games.push(place.clone()),
        }
    }
    let skipped: Skipped = skipped.into_iter().map(|game| (game, EXPORTED)).collect();
    // A game named by its file is played, and says itself why it cannot be.
    #[cfg(not(feature = "dotnet"))]
    let skipped = {
        let mut skipped = skipped;
        if places.iter().any(|place| place.is_dir()) {
            let (sharp, rest): (Vec<PathBuf>, Vec<PathBuf>) =
                games.into_iter().partition(|game| in_csharp(game));
            skipped.extend(sharp.into_iter().map(|game| (game, IN_CSHARP)));
            games = rest;
        }
        skipped
    };
    if games.is_empty() && skipped.is_empty() {
        let looked = places.iter().map(|place| slashed(place)).collect::<Vec<_>>().join(", ");
        let problem = format!(
            "no `game.toml` and no other project file with a `replay` was found under {looked}. Name a project file or a folder that holds games."
        );
        return Err(RunError::Usage(problem, USAGE));
    }
    Ok((games, skipped))
}

/// Whether a project file names a C# script: a name ending in `.cs` in its top-level
/// `scripts` list, which may run over several lines. A file that does not parse is no
/// game in C# here: playing it says what is wrong with it.
#[cfg(not(feature = "dotnet"))]
fn in_csharp(game: &Path) -> bool {
    let Ok(text) = fs::read_to_string(game) else { return false };
    let Some((_, after)) =
        text.split_once("\nscripts").or_else(|| text.strip_prefix("scripts").map(|rest| ("", rest)))
    else {
        return false;
    };
    let list =
        after.trim_start().strip_prefix('=').and_then(|rest| rest.split_once(']')).map(|(list, _)| list);
    list.is_some_and(|list| list.lines().any(|line| line.split('#').next().unwrap_or("").contains(".cs\"")))
}

/// The folder what was accepted is kept in, when `--against` names one.
static AGAINST: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
/// The tuning values `--set` gives every game of the test, by name.
pub(crate) static SET: std::sync::OnceLock<Vec<(String, f64)>> = std::sync::OnceLock::new();

fn against() -> Option<&'static Path> {
    AGAINST.get().map(PathBuf::as_path)
}

/// `frost test --unaccept RUN.toml [--json]`: see [`crate::accepted::unaccept`].
fn unaccept(args: &[String]) -> Result<bool, RunError> {
    let json = args.iter().any(|arg| arg == "--json");
    let given: Vec<&String> = args.iter().filter(|arg| !arg.starts_with("--")).collect();
    let [run] = given.as_slice() else {
        return Err(RunError::Usage(
            "`--unaccept` takes one project file: the run whose Accept is undone.".into(),
            USAGE,
        ));
    };
    if let Some(flag) =
        args.iter().find(|arg| arg.starts_with("--") && !["--unaccept", "--json"].contains(&arg.as_str()))
    {
        return Err(RunError::Usage(format!("`{flag}` does not go with `--unaccept`."), USAGE));
    }
    let run = PathBuf::from(run);
    let done = crate::accepted::unaccept(&run);
    let said = match &done {
        Ok(_) => "put back as accepted before the last Accept".to_owned(),
        Err(why) => format!("not put back: {why}"),
    };
    match json {
        true => {
            let wrote = done.clone().unwrap_or_default();
            let row = serde_json::json!({"run": slashed(&run), "passed": done.is_ok(), "wrote": wrote, "said": said});
            println!(
                "{}",
                serde_json::json!({"next": crate::next::command("test"), "runs": [row], "failed": usize::from(done.is_err())})
            );
        }
        false => println!("{}: {said}", slashed(&run)),
    }
    Ok(done.is_ok())
}

/// `frost test --says`: see [`crate::says`].
fn says(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut said, mut rev, mut json, mut given) = (Vec::new(), None, false, Vec::new());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--says" => {
                let parts = rest
                    .next()
                    .ok_or_else(|| wrong("`--says` needs a part after it, like Transform.x@362.".into()))?;
                for part in parts.split(',').filter(|part| !part.is_empty()) {
                    said.push(crate::says::Said::read(part).map_err(|problem| wrong(format!("{problem}.")))?);
                }
            }
            "--against" => {
                rev = Some(
                    rest.next()
                        .ok_or_else(|| wrong("`--against` needs a commit after it, like HEAD~1.".into()))?,
                );
            }
            "--json" => json = true,
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` does not go with `--says`.")));
            }
            place => given.push(PathBuf::from(place)),
        }
    }
    if said.is_empty() {
        return Err(wrong(
            "`--against` and `--json` go with `--says PART[@STEP]`: say what the change changes.".into(),
        ));
    }
    let rev = rev.map_or("HEAD", String::as_str);
    let (games, _) = games(given)?;
    let mut failed = 0;
    frost_script::hold_prints();
    for game in &games {
        let mut said: Vec<crate::says::Said> = said
            .iter()
            .map(|one| crate::says::Said::read(&format!("{}@{}", one.part, one.from)))
            .collect::<Result<_, _>>()
            .map_err(wrong)?;
        let held = crate::says::held(game, &mut said, rev)?;
        failed += usize::from(!held.passed);
        if json {
            let mut answer = held.json;
            answer["next"] = serde_json::json!(crate::next::command("test"));
            answer["game"] = serde_json::json!(slashed(game));
            println!("{answer}");
            continue;
        }
        println!("{}: {}: {}", slashed(game), if held.passed { "ok" } else { "FAILED" }, held.line);
        for warning in &held.warned {
            println!("  warning: {warning}");
        }
    }
    Ok(failed == 0)
}

/// Every `game.toml` under `folder`, and every other `.toml` file that is a project
/// file with a `replay` (a second recording of one game: `game-pad.toml`), in name
/// order. Hidden folders and build output
/// are not looked into. A folder named `export` holds copies of games made by `frost
/// export`, which leave out what a test needs: those are noted in `skipped`.
pub(crate) fn find(folder: &Path, games: &mut Vec<PathBuf>, skipped: &mut Vec<PathBuf>) {
    for entry in entries(folder) {
        let name = entry.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_owned();
        if entry.is_dir() {
            if name == "export" {
                find(&entry, skipped, &mut Vec::new());
            } else if !name.starts_with('.') && name != "target" {
                find(&entry, games, skipped);
            }
        } else if name == "game.toml" || (name.ends_with(".toml") && replayed(&entry)) {
            games.push(entry);
        }
    }
}

/// What is in `folder`, files and folders, in the order a test walks them: by name.
pub(crate) fn entries(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> =
        fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    entries
}

/// Whether a file is a project file with a `replay`.
fn replayed(file: &Path) -> bool {
    fs::read_to_string(file).is_ok_and(|text| Session::replayed(&text))
}

/// What a failed checksum is followed by: where the game as committed first differs
/// from the game on disk, when that can be found, and otherwise what to do about an
/// engine that may have changed.
/// Every file the game read: those it loaded, and the file its recording came from (read
/// when it was first stepped on it, so it is not one of those).
fn read(session: &Session) -> Vec<std::path::PathBuf> {
    let mut read = session.files().to_vec();
    read.extend(session.recorded_from().map(Path::to_path_buf).filter(|file| !read.contains(file)));
    read
}

fn why(game: &Path, upto: u64, wrote: Option<&str>, checksums: String) -> String {
    let told = told(game, upto, against());
    note(|note| note.reason = told.reason.clone());
    let said = match (told.lead, told.found) {
        // The step, the value and the line: nothing a reader can use is left to add.
        (Some(lead), _) => lead,
        (None, true) => format!("{checksums}{}", told.said),
        (None, false) => format!("{checksums}{}{}", hint(wrote, &engine()), told.said),
    };
    match crate::accepted::other_runtime(game, against()) {
        Some(runtime) => format!("{runtime}{said}"),
        None => said,
    }
}

/// Plays a game's replay. `Ok` is what the run comes to, as `--write` writes it, and the
/// world's checksum after the last step; `Err` is why the game failed on the way.
/// Unless `write`, the run is held to the checkpoints the project has as it passes them.
pub(crate) fn play(
    game: &Path,
    session: &mut Session,
    replay: &Replay,
    write: bool,
) -> Result<(Replay, u64), String> {
    let mut run = RunSum::new();
    run.add(session.checksum());
    let mut stored = replay.checkpoints.iter().flatten().filter(|_| !write).peekable();
    let (mut marks, mut scenes, mut held) = (Vec::new(), session.scenes_started(), 0);
    // The scripts' work, step by step, held to `work` where the project has it: the same
    // on every machine, so any difference is a change of the game's code or data.
    let mut stored_work = replay.work.iter().flatten().filter(|_| !write).peekable();
    let (mut worked, mut work_marks, mut work_held) = (0u64, Vec::new(), 0);
    // Work that differs is told once the checksums are all held: a run that goes another
    // way is that failure first, and its work differs with it.
    let mut work_failed = None;
    // One stretch is played twice, from a snapshot: a game that cannot be put back to
    // one fails here and not in a tool that trusts it can. `--restore` plays them all.
    let (from, to) = if write { (u64::MAX, 0) } else { crate::restore::stretch(replay) };
    let mut twice: Option<(u64, Vec<u64>)> = None;
    // Written, the run is the whole recording when it is longer than `replay` says: it was
    // recorded on since (its file is read at the first step).
    let end = |session: &Session| match write {
        true => replay.steps.max(session.recorded_steps()),
        false => replay.steps,
    };
    while session.steps() < end(session) {
        if session.steps() == from && from < to {
            let (id, _) = session.snapshot().map_err(|error| error.to_string())?;
            twice = Some((id, Vec::new()));
        }
        let before = session.script_work();
        let stepped = session.step_recorded();
        worked += session.script_work().saturating_sub(before);
        if let Err(error) = stepped {
            let step = session.steps();
            let reason =
                format!("Step {step} fails, so the run stops before it can be held to what was recorded.");
            note(|note| (note.sound, note.reason) = (false, Some(reason)));
            return Err(format!("step {step} failed. {error}"));
        }
        run.add(session.checksum());
        let (step, started) = (session.steps(), session.scenes_started());
        if let Some((_, first)) = &mut twice {
            first.push(session.checksum());
        }
        if let Some((id, first)) = twice.take_if(|_| step == to) {
            crate::restore::again(session, id, from, &first)?;
        }
        if step.is_multiple_of(RunSum::EVERY) || started != scenes {
            marks.push((step, run.get()));
            work_marks.push((step, worked));
        }
        scenes = started;
        if let Some((_, sum)) = stored.next_if(|(at, _)| *at == step) {
            if *sum != run.get() {
                let checksums = format!(
                    "the game first goes another way between step {held} and step {step}: the run checksum there is {:016x}, and `checkpoints` says {sum:016x}. If the change is meant, `frost test --write` writes the new ones.",
                    run.get()
                );
                note(|note| note.stretch = Some((held, step)));
                return Err(why(game, step, replay.engine.as_deref(), checksums));
            }
            held = step;
        }
        if let Some(&(_, units)) = stored_work.next_if(|(at, _)| *at == step) {
            if units != worked && work_failed.is_none() {
                work_failed = Some(((work_held, step), units, worked));
            }
            work_held = step;
        }
    }
    let (sum, steps) = (run.get(), session.steps().max(replay.steps));
    if !write && replay.checkpoints.is_some() && sum != replay.checksum {
        let checksums = format!(
            "the game goes another way after step {held}: the run checksum at step {steps} is {sum:016x}, and `replay` says {:016x}. If the change is meant, `frost test --write` writes the new one.",
            replay.checksum
        );
        note(|note| note.stretch = Some((held, steps)));
        return Err(why(game, steps, replay.engine.as_deref(), checksums));
    }
    if let Some((stretch, units, worked)) = work_failed {
        return Err(work_differs(game, stretch, units, worked));
    }
    let engine = Some(engine());
    if work_marks.last().is_none_or(|(step, _)| *step != steps) {
        work_marks.push((steps, worked));
    }
    // A game whose scripts did no work (or that has none) has none to be held to.
    let work = (worked > 0).then_some(work_marks);
    Ok((Replay { steps, checksum: sum, checkpoints: Some(marks), work, engine }, session.checksum()))
}

/// Why a run whose every checksum holds failed: its scripts' work differs from `work`
/// between the steps `held` and `step`. What it says comes from playing the game as it
/// was beside it (`worked.rs`): the first step whose work differs and the lines.
fn work_differs(game: &Path, (held, step): (u64, u64), was: u64, now: u64) -> String {
    let change = (now as f64 / was.max(1) as f64 - 1.0) * 100.0;
    let found = crate::worked::told(game, step, against());
    let reason = format!(
        "The game plays the same world at every step, but its scripts' work differs from the work the project records, between step {held} and step {step}."
    );
    note(|note| (note.stretch, note.reason) = (Some((held, step)), Some(reason)));
    if let Some(said) = crate::worked::screens(game, (now, was), step, &found) {
        return said;
    }
    format!(
        "the scripts' work goes another way between step {held} and step {step}: {now} loop turns and calls by step {step}, and `work` says {was} ({change:+.2} %). Every checksum holds: the game does the same, with other work.{found} If the change is meant, `frost test --write` writes the new work."
    )
}

/// Tests one game: whether it passed, the rest of its line, and what running it warned
/// of that loading it did not (`frost check` says the rest). With `write`, what its replay
/// comes to is written into its project file instead of being held to it.
fn one(game: &Path, mode: Mode, accept_shots: bool) -> (bool, String, Vec<String>, Option<u64>) {
    NOTE.set(Note { sound: true, ..Note::default() });
    let set = SET.get().map_or(&[][..], Vec::as_slice);
    let mut session = match Session::load_keeping_tuned(game, |_, _| None, set) {
        Ok(session) => session,
        Err(error) => {
            note(|note| {
                (note.sound, note.reason) =
                    (false, Some("The game does not load, so its run cannot be played.".into()))
            });
            return (false, format!("it does not load. {error}"), Vec::new(), None);
        }
    };
    let steps = session.replay().map(|replay| replay.steps);
    let told = session.warnings();
    // The replay is listened to as well, with no device: a run that is too loud to be
    // played as it is passes, and is told.
    if !session.sounds().is_empty() {
        session.tape_sound();
    }
    let (passed, said) = played(game, &mut session, mode, accept_shots);
    let warned = session.warnings().into_iter().filter(|warning| !told.contains(warning));
    (passed, said, warned.chain(session.taped_too_loud()).collect(), steps)
}

/// A saved test's project file with the key that says which game it is a test of, when
/// it lacks one: a project file other than game.toml whose recording is a file under
/// `tests/` is the folder's game.toml's. Written at the top, so no table can hold it; it
/// plays nothing differently.
fn with_test_of(game: &Path, session: &Session, text: String) -> String {
    let folder = crate::differs::folder_of(game);
    let saved = session.recorded_from().is_some_and(|file| file.starts_with(folder.join("tests")));
    let named = game.file_name().is_some_and(|name| name == "game.toml");
    if !saved || named || frost_remote::test_of(&text).is_some() || !folder.join("game.toml").is_file() {
        return text;
    }
    format!("test_of = \"game.toml\"\n{text}")
}

/// Whether two replays come to the same, whichever engine wrote each.
fn same(one: &Replay, other: &Replay) -> bool {
    (one.steps, one.checksum, &one.checkpoints, &one.work)
        == (other.steps, other.checksum, &other.checkpoints, &other.work)
}

fn played(game: &Path, session: &mut Session, mode: Mode, accept_shots: bool) -> (bool, String) {
    let write = mode == Mode::Write;
    // The project file as it was before an Accept writes it: what `--unaccept` of the
    // game's first Accept waits for it to be again.
    let then = write.then(|| fs::read(game).ok()).flatten();
    let mut moved = String::new();
    let replayed = match session.replay().cloned() {
        // What to write for a first recording, where one was asked to be written.
        None if write => "nothing to write (no `replay` in the project). For its first recording write `replay = { steps = 600, checksum = \"0000000000000000\" }` in the project file, with the steps to play, and run this again: it writes the real checksum over the zeros".to_owned(),
        None => "nothing to replay (no `replay` in the project)".to_owned(),
        // Shots are of the game as recorded, which this run does not ask about.
        Some(replay) if mode == Mode::Restore => {
            return match crate::restore::held(session, &replay) {
                Ok(said) => (true, said),
                Err(said) => (false, said),
            };
        }
        Some(replay) => {
            let steps = replay.steps;
            let (now, world) = match play(game, session, &replay, write) {
                Ok(played) => played,
                Err(said) => return (false, said),
            };
            // A project from before the run was summed says what its last world is.
            let old = replay.checkpoints.is_none();
            let sum = now.checksum;
            match (write, old) {
                // A replay that holds and names this engine is left as it is. One that
                // holds and names an older engine, or none, is given this one: the changes
                // since then are known not to have moved it.
                (true, _) if same(&now, &replay) && replay.engine == now.engine => {
                    format!("{steps} steps to run checksum {sum:016x}, as written")
                }
                (true, _) => {
                    if !old && !same(&now, &replay) {
                        moved = crate::differs::moved(game, steps, against()).unwrap_or_default();
                    }
                    let text = fs::read_to_string(game).ok().and_then(|text| with_replay(&text, &now));
                    let text = text.map(|text| with_test_of(game, session, text));
                    if let Err(error) = text.ok_or_else(|| "it has no `replay`".to_owned()).and_then(|text| {
                        fs::write(game, &text).map_err(|error| error.to_string())?;
                        note(|note| note.wrote.push(written(&slashed(game), text.as_bytes())));
                        Ok(())
                    }) {
                        return (false, format!("its project file could not be written: {error}"));
                    }
                    let was = match old {
                        true if world == replay.checksum => "its last world is what `replay` said".to_owned(),
                        true => format!(
                            "its last world has checksum {world:016x}, which is NOT what `replay` said, {:016x}",
                            replay.checksum
                        ),
                        false if same(&now, &replay) => "the same checksum, with the engine that wrote it".to_owned(),
                        false => format!("it was {:016x}", replay.checksum),
                    };
                    let longer = match now.steps > steps {
                        true => format!("; the recording goes on to step {}, and `replay` said {steps}", now.steps),
                        false => String::new(),
                    };
                    format!("{} steps to run checksum {sum:016x}: written ({was}{longer})", now.steps)
                }
                (false, true) if world != replay.checksum => {
                    let checksums = format!(
                        "step {steps} has world checksum {world:016x}, and `replay` says {:016x}. If the change is meant, `frost test --write` writes the new one.",
                        replay.checksum
                    );
                    return (false, why(game, steps, replay.engine.as_deref(), checksums));
                }
                (false, true) => format!(
                    "{steps} steps to world checksum {world:016x} (of the last step alone: `frost test --write` makes it cover the whole run)"
                ),
                (false, false) => format!("{steps} steps to run checksum {sum:016x}"),
            }
        }
    };
    // What was written is what a person accepted: kept, for a later failure to be told
    // against it, whatever its shots say.
    let replayed = match (write, session.replay().is_some()) {
        (true, true) => match crate::accepted::keep(game, &read(session), then.as_deref()) {
            Ok(kept) => format!("{replayed}, kept as accepted in {}{moved}", slashed(&kept)),
            Err(why) => {
                return (false, format!("{replayed}, and what was accepted could not be kept: {why}"))
            }
        },
        _ => replayed,
    };
    let shots = session.shots().len();
    if shots == 0 || mode == Mode::Restore {
        return (true, replayed);
    }
    let count = if shots == 1 { "1 shot".to_owned() } else { format!("{shots} shots") };
    // An Accept takes a shot that has no picture yet, its first, and writes over a kept
    // one that changed, with a picture of what changed beside it: the author's act.
    let taking = match (write, accept_shots) {
        (false, _) => crate::shots::Write::Nothing,
        (true, false) => crate::shots::Write::Firsts,
        (true, true) => crate::shots::Write::Accept,
    };
    let firsts = match crate::shots::compared(game, taking) {
        Ok(compared) => {
            let mut said: Vec<String> = compared
                .firsts
                .iter()
                .map(|(path, step, _)| format!("took {path} (step {step}), its first picture"))
                .collect();
            for (_, _, written) in compared.firsts {
                note(|note| note.wrote.push(written));
            }
            if !compared.replaced.is_empty() {
                let pictures: Vec<String> =
                    compared.replaced.iter().map(|(path, step, _)| format!("{path} (step {step})")).collect();
                said.push(format!("accepted the changed picture of {}", pictures.join(", ")));
            }
            for (_, _, written) in compared.replaced {
                note(|note| note.wrote.push(written));
            }
            let accepted = !said.is_empty();
            let replayed = if accepted { format!("{replayed}, {}", said.join(", ")) } else { replayed };
            if !compared.held.is_empty() {
                let held = crate::shots::unreplaced(&compared.held, &replayed, game);
                return (false, held);
            }
            Ok((compared.differ.0, compared.differ.1, replayed, accepted))
        }
        Err(error) => Err((error, replayed)),
    };
    match firsts {
        Ok((0, _, replayed, false)) => (true, format!("{replayed}, {count} the same")),
        Ok((0, _, replayed, true)) => (true, replayed),
        Ok((differ, last, replayed, _)) => {
            let shots = format!(
                "{differ} of {count} changed or new: `frost check --shots {}` lists them",
                slashed(game)
            );
            // The run holds and the pictures do not: where the game as committed first
            // differs, when git has one, leads as it does for a checksum.
            let told = crate::differs::told_shot(game, last, against());
            match told.lead {
                Some(lead) => (false, format!("{lead} {shots}")),
                None if told.said.is_empty() => (false, format!("{replayed}, {shots}")),
                None => (false, format!("{replayed}, {shots}.{}", told.said)),
            }
        }
        Err((RunError::Game(error), replayed)) if error.code() == "E0201" => {
            (true, format!("{replayed}, {count} skipped: this machine has no graphics adapter (E0201)"))
        }
        Err((error, replayed)) => (false, format!("{replayed}, and the shots could not be taken. {error}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_tested_at_once_are_told_in_their_order_each_once() {
        let games: Vec<PathBuf> = (0..40).map(|n| PathBuf::from(format!("{n}/game.toml"))).collect();
        let number = |game: &Path| game.parent().unwrap().to_str().unwrap().parse::<u64>().unwrap();
        for at_once in [1, 2, 6, 64] {
            let judged = std::sync::atomic::AtomicUsize::new(0);
            let mut told = Vec::new();
            each_in_order(
                &games,
                at_once,
                |game| {
                    // The first games take the longest: they are done last and told first.
                    std::thread::sleep(std::time::Duration::from_millis(40u64.saturating_sub(number(game))));
                    judged.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    number(game) * 2
                },
                |game, twice| told.push((game.to_owned(), twice)),
            );
            let wanted: Vec<(PathBuf, u64)> =
                games.iter().map(|game| (game.clone(), number(game) * 2)).collect();
            assert_eq!(told, wanted, "{at_once} at once");
            assert_eq!(judged.into_inner(), games.len(), "{at_once} at once");
        }
        each_in_order(&[], 6, |_| (), |_, ()| panic!("no game, nothing told"));
        assert!((1..=6).contains(&at_once(100)) && at_once(1) == 1 && at_once(0) == 1);
    }

    #[test]
    fn an_option_and_a_place_with_no_games_are_usage_errors() {
        let flag = test(&["--fast".to_owned()]).unwrap_err().to_string();
        assert!(
            flag.starts_with("E0501: `--fast` is not an option of `frost test`.") && flag.ends_with(USAGE)
        );
        let empty = frost_platform::test_folder().join("frost-test-holds-no-games");
        fs::create_dir_all(&empty).unwrap();
        let none = test(&[empty.to_str().unwrap().to_owned()]).unwrap_err().to_string();
        let _ = fs::remove_dir_all(&empty);
        assert!(
            none.starts_with("E0501: no `game.toml` and no other project file with a `replay` was"),
            "{none}"
        );
    }

    #[test]
    fn a_game_with_no_recorded_run_is_never_counted_among_those_that_pass() {
        assert_eq!(summary(3, 0, 0), "all passed");
        assert_eq!(summary(2, 0, 1), "1 passes, 1 has no recorded run");
        assert_eq!(summary(5, 0, 2), "3 pass, 2 have no recorded run");
        assert_eq!(summary(1, 0, 1), "1 has no recorded run");
        assert_eq!(summary(3, 2, 0), "2 failed");
        assert_eq!(summary(3, 2, 1), "2 failed, 1 has no recorded run");
    }
}
