//! `frost doctor`: whether this machine and this `frost` are ready to make, play and ship a
//! game, one line a check, each that fails with the line that fixes it. It reads and asks;
//! it changes nothing: it writes no file, starts no window, browser or server, and
//! reaches no network.
//!
//! The checks are in [`CHECKS`], each a name (what `--why NAME` takes), a long
//! explanation, what to run when it does not answer in time, and a function of the
//! machine ([`Env`]) and the game. They run at once, each on a thread of its own, and
//! each program they ask is stopped when it takes longer than [`Env::patience`]; a check
//! that has not answered when the doctor's time is up is `skip`, with what to run
//! instead. A line is `ok`, `FIX` (with the command or link that fixes it, under it),
//! `warn` (something that limits what can be done here, not broken) or `skip` (not
//! looked at, and why). `--json` is the same, held to 4 KB, which is also the protocol's
//! and MCP's `doctor` ([`over_protocol`]). After the checks it lists the parts
//! ([`crate::parts`]): each here, or not here with the command or link that gets it. A
//! part that is not here is nothing to fix and does not change the exit status.
//!
//! A phone's checks (iOS's, Android's) are run only when that phone is wanted
//! ([`phones`]): asked for (`--ios`, `--android`), or a game made for it. Otherwise each is
//! `skip` with how to have it, so a machine for the desktop and the web is ready without
//! a phone's tools.

mod env;
mod game;
mod machine;
// The machine these tests make up is one of shell scripts.
#[cfg(all(test, unix))]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::run::RunError;
pub(crate) use env::Env;
pub(crate) use game::Game;
pub(crate) use machine::{android_sdk, developer};

const USAGE: &str = "Usage: frost doctor [GAME.toml] [--android] [--ios] [--json] [--why NAME]";

/// The most an answer to an agent holds: the protocol's answer budget.
pub(crate) const ANSWER_BYTES: usize = frost_remote::profiling::ANSWER_BYTES;

/// What one check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// As it should be.
    Ok,
    /// Not as it should be: the line under it fixes it.
    Fix,
    /// Something that limits what can be done here; it may have a fix.
    Warn,
    /// Not looked at, and why.
    Skip,
}

impl Status {
    /// The word a line starts with.
    fn word(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Fix => "FIX",
            Status::Warn => "warn",
            Status::Skip => "skip",
        }
    }

    /// The word in JSON.
    fn json(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Fix => "fix",
            Status::Warn => "warn",
            Status::Skip => "skip",
        }
    }
}

/// What a check says: its status, what it found, and what fixes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) status: Status,
    pub(crate) said: String,
    pub(crate) fix: Option<String>,
}

pub(crate) fn ok(said: impl Into<String>) -> Line {
    Line { status: Status::Ok, said: said.into(), fix: None }
}

pub(crate) fn fix(said: impl Into<String>, fix: impl Into<String>) -> Line {
    Line { status: Status::Fix, said: said.into(), fix: Some(fix.into()) }
}

pub(crate) fn warn(said: impl Into<String>, fix: Option<String>) -> Line {
    Line { status: Status::Warn, said: said.into(), fix }
}

pub(crate) fn skip(said: impl Into<String>) -> Line {
    Line { status: Status::Skip, said: said.into(), fix: None }
}

/// A phone whose apps are made with tools of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phone {
    Android,
    Ios,
}

impl Phone {
    pub(crate) const ALL: [Phone; 2] = [Phone::Android, Phone::Ios];

    /// Its name in a sentence.
    fn name(self) -> &'static str {
        match self {
            Phone::Android => "Android",
            Phone::Ios => "iOS",
        }
    }

    /// Its word: the doctor's option (`--android`) and its project's table (`[android]`).
    pub(crate) fn word(self) -> &'static str {
        match self {
            Phone::Android => "android",
            Phone::Ios => "ios",
        }
    }

    /// The line of one of its checks when it is not wanted.
    fn unwanted(self) -> Line {
        let (name, word) = (self.name(), self.word());
        skip(format!("for {name} apps, looked at with `frost doctor --{word}` or in a game made for {name}"))
    }
}

/// What a check looks at, which says when it is run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Of {
    /// This machine and this frost: always.
    Machine,
    /// The tools a phone's apps are made with: when that phone is wanted ([`phones`]).
    Phone(Phone),
    /// The game: when one is named; left out otherwise.
    Game,
}

/// One check.
pub(crate) struct Check {
    /// Its name: one word, what `--why` takes.
    pub(crate) name: &'static str,
    /// What it looks at.
    pub(crate) of: Of,
    /// What to run instead when it did not answer in time; `{game}` is the game's path.
    pub(crate) instead: &'static str,
    /// What it is about, at length: what `--why` prints.
    pub(crate) why: &'static str,
    /// The check.
    pub(crate) run: fn(&Env, Option<&Game>) -> Line,
}

/// Every check, in the order they are printed: this frost, the GPU, the web, iOS,
/// Android, the disk, agents, then the game.
pub(crate) static CHECKS: &[Check] = &[
    machine::VERSION,
    machine::PATH,
    machine::TEMPLATES,
    machine::PLAYERS,
    machine::QUARANTINE,
    machine::DOTNET,
    machine::RUST,
    machine::GPU,
    machine::GPU_TIMING,
    machine::GPU_TARGETS,
    machine::EMSDK,
    machine::BROWSER,
    machine::XCODE,
    machine::SIMULATORS,
    machine::SIGNING,
    machine::ANDROID_SDK,
    machine::ADB,
    machine::NDK,
    machine::JAVA,
    machine::EMULATORS,
    machine::DEVICES,
    machine::DISK,
    machine::AGENTS,
    game::MCP,
    game::CHECK,
    game::DISPLAY,
    game::RECORDING,
    game::PIN,
    game::SKILLS,
    game::CSHARP,
    game::EXPORT,
];

/// One check's line, with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Checked {
    pub(crate) name: &'static str,
    pub(crate) line: Line,
}

/// What the doctor found.
#[derive(Debug)]
pub(crate) struct Report {
    /// This frost, as `frost --version` names it, shortly.
    pub(crate) frost: String,
    pub(crate) checks: Vec<Checked>,
    /// The parts ([`crate::parts::PARTS`]), when every check was asked for.
    pub(crate) parts: Vec<crate::parts::Listed>,
    pub(crate) took: Duration,
}

impl Report {
    /// How many checks say FIX.
    pub(crate) fn fixes(&self) -> usize {
        self.checks.iter().filter(|checked| checked.line.status == Status::Fix).count()
    }
}

/// The check named `name`.
fn named(name: &str) -> Option<&'static Check> {
    CHECKS.iter().find(|check| check.name == name)
}

/// The phones whose checks are run: those asked for (`--android`, `--ios`) and those the
/// game is made for ([`Game::made_for`]), the game named or else the one in the folder the
/// doctor runs in.
pub(crate) fn phones(env: &Env, asked: &[Phone], game: Option<&Game>) -> Vec<Phone> {
    let here = game.is_none().then(|| Game::read(&env.here.join("game.toml"))).flatten();
    let game = game.or(here.as_ref());
    Phone::ALL
        .into_iter()
        .filter(|phone| asked.contains(phone) || game.is_some_and(|game| game.made_for(*phone)))
        .collect()
}

/// Runs the checks (all, or the one named `only`) at once, for `game` when one is
/// named, and waits for them no longer than `limit`. A phone's check is run when the
/// phone is one of `phones` or the check is `only`; otherwise it says how to have it.
pub(crate) fn examine(
    env: Arc<Env>,
    game: Option<Arc<Game>>,
    phones: &[Phone],
    only: Option<&str>,
    limit: Duration,
) -> Report {
    let started = Instant::now();
    let chosen: Vec<&'static Check> = CHECKS
        .iter()
        .filter(|check| only.is_none_or(|only| only == check.name))
        .filter(|check| check.of != Of::Game || game.is_some())
        .collect();
    // The parts are asked beside the checks, by the same machine and its patience.
    let parts = only.is_none().then(|| {
        let env = env.clone();
        std::thread::spawn(move || crate::parts::listed(&env))
    });
    let (sender, receiver) = mpsc::channel();
    for (at, check) in chosen.iter().enumerate() {
        if let Of::Phone(phone) = check.of {
            if only.is_none() && !phones.contains(&phone) {
                let _ = sender.send((at, phone.unwanted()));
                continue;
            }
        }
        let (mine, env, game) = (sender.clone(), env.clone(), game.clone());
        let run = check.run;
        // A check that panics says so on its own line rather than taking the others down.
        let spawned = std::thread::Builder::new().name(format!("doctor {}", check.name)).spawn(move || {
            let line = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&env, game.as_deref())))
                .unwrap_or_else(|_| skip("the check failed inside frost (a bug: please report it)"));
            let _ = mine.send((at, line));
        });
        if spawned.is_err() {
            let _ = sender.send((at, skip("no thread could be started for it")));
        }
    }
    drop(sender);
    let mut lines: Vec<Option<Line>> = vec![None; chosen.len()];
    let until = started + limit;
    while lines.iter().any(Option::is_none) {
        let left = until.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(left) {
            Ok((at, line)) => lines[at] = Some(line),
            Err(_) => break,
        }
    }
    let shown = game.as_ref().map_or_else(|| "GAME.toml".to_owned(), |game| game.shown());
    let seconds = limit.as_secs_f32();
    let checks = chosen
        .iter()
        .zip(lines)
        .map(|(check, line)| Checked {
            name: check.name,
            line: line.unwrap_or_else(|| {
                skip(format!(
                    "did not answer in {seconds:.1} s: run `{}`",
                    check.instead.replace("{game}", &shown)
                ))
            }),
        })
        .collect();
    let parts = parts.and_then(|asked| asked.join().ok()).unwrap_or_default();
    Report { frost: machine::short_version(), checks, parts, took: started.elapsed() }
}

/// The report as lines of text: one a check, a fix under its line, and the sum.
pub(crate) fn text(report: &Report) -> String {
    let mut said = String::new();
    for checked in &report.checks {
        let line = &checked.line;
        said.push_str(&format!("{:<5}{:<12}{}\n", line.status.word(), checked.name, line.said));
        if let Some(fix) = &line.fix {
            said.push_str(&format!("{:17}{fix}\n", ""));
        }
    }
    // A part is never a FIX: it is here, or it is not and the line says what gets it.
    for part in &report.parts {
        match &part.found {
            Some(found) => said.push_str(&format!("{:<5}{:<12}here: {found}\n", "part", part.name)),
            None => {
                said.push_str(&format!("{:<5}{:<12}not here ({})\n", "part", part.name, part.gives));
                said.push_str(&format!("{:17}{}\n", "", part.next));
            }
        }
    }
    let count = |status| report.checks.iter().filter(|checked| checked.line.status == status).count();
    let (warns, skips) = (count(Status::Warn), count(Status::Skip));
    let mut more = Vec::new();
    if warns > 0 {
        more.push(format!("{warns} to note"));
    }
    if skips > 0 {
        more.push(format!("{skips} skipped"));
    }
    more.push(format!("{} checks in {:.2} s", report.checks.len(), report.took.as_secs_f32()));
    let head = match report.fixes() {
        0 => "frost is ready".to_owned(),
        1 => "1 thing to fix".to_owned(),
        n => format!("{n} things to fix"),
    };
    said.push_str(&format!("{head} ({}); `frost doctor --why NAME` explains one\n", more.join(", ")));
    said
}

/// The report as JSON, held to [`ANSWER_BYTES`]: past it, an ok line's words are cut
/// short, then left out, then every line's are cut short.
pub(crate) fn json(report: &Report, why: Option<String>) -> Value {
    let cut = |text: &str, longest: usize| match text.chars().count() > longest {
        true => text.chars().take(longest.saturating_sub(1)).collect::<String>() + "…",
        false => text.to_owned(),
    };
    // `ok`: how long an ok line's words may be (`None`: left out); `rest`: any other's.
    let make = |ok: Option<usize>, rest: usize| {
        let checks: Vec<Value> = report
            .checks
            .iter()
            .map(|checked| {
                let line = &checked.line;
                let mut one = json!({"name": checked.name, "status": line.status.json()});
                match (line.status, ok) {
                    (Status::Ok, None) => {}
                    (Status::Ok, Some(longest)) => one["said"] = json!(cut(&line.said, longest)),
                    _ => one["said"] = json!(cut(&line.said, rest)),
                }
                if let Some(fix) = &line.fix {
                    one["fix"] = json!(cut(fix, rest));
                }
                one
            })
            .collect();
        let parts: Vec<Value> = report
            .parts
            .iter()
            .map(|part| match &part.found {
                Some(_) => json!({"name": part.name, "here": true}),
                None => json!({"name": part.name, "here": false, "next": cut(&part.next, rest)}),
            })
            .collect();
        json!({
            "parts": parts,
            "next": crate::next::command("doctor"),
            "ready": report.fixes() == 0,
            "fixes": report.fixes(),
            "took_ms": report.took.as_millis() as u64,
            "frost": report.frost,
            "checks": checks,
            "why": why.as_deref().map(|why| cut(why, rest.max(1200))),
        })
    };
    let all = usize::MAX;
    let tries = [
        (Some(all), all),
        (Some(100), all),
        (Some(60), all),
        (Some(60), 200),
        (Some(40), 160),
        (None, 160),
        (None, 100),
        (None, 60),
        (None, 30),
    ];
    tries
        .into_iter()
        .map(|(ok, rest)| make(ok, rest))
        .find(|value| value.to_string().len() <= ANSWER_BYTES)
        .unwrap_or_else(|| make(None, 16))
}

/// The long explanation of the check named `name`, then what it found now.
fn explained(check: &Check, report: &Report) -> String {
    let mut said = format!("{}\n\n{}\n", check.name, check.why);
    if let Some(checked) = report.checks.first() {
        said.push_str(&format!("\nNow: {} {}\n", checked.line.status.word(), checked.line.said));
        if let Some(fix) = &checked.line.fix {
            said.push_str(&format!("Fix: {fix}\n"));
        }
    } else {
        said.push_str("\nNow: it looks at a game: name one (`frost doctor GAME.toml --why NAME`).\n");
    }
    said
}

/// The checks' names, for a refusal.
fn names() -> String {
    CHECKS.iter().map(|check| check.name).collect::<Vec<_>>().join(", ")
}

/// What the doctor's time is: every program's patience and a little more.
fn limit(env: &Env) -> Duration {
    env.patience + Duration::from_millis(300)
}

/// The game a path names: a project file, or a folder with a `game.toml`.
fn game_at(env: &Env, path: &Path) -> Result<Game, String> {
    let path = match path.is_absolute() {
        true => path.to_owned(),
        false => env.here.join(path),
    };
    let file = match path.is_dir() {
        true => path.join("game.toml"),
        false => path,
    };
    Game::read(&file).ok_or_else(|| {
        format!("`{}` is not a game's project file that can be read.", frost_platform::slashed(&file))
    })
}

/// `frost doctor [GAME.toml] [--android] [--ios] [--json] [--why NAME]`: `Ok(true)` when
/// nothing is to fix.
pub(crate) fn doctor(args: &[String]) -> Result<bool, RunError> {
    let wrong = |problem: String| RunError::Usage(problem, USAGE);
    let (mut game, mut json_wanted, mut why) = (None::<PathBuf>, false, None::<String>);
    let mut asked = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json_wanted = true,
            "--android" => asked.push(Phone::Android),
            "--ios" => asked.push(Phone::Ios),
            "--why" => {
                let name = rest
                    .next()
                    .ok_or_else(|| wrong(format!("`--why` needs a check's name: {}.", names())))?;
                why = Some(name.clone());
            }
            flag if flag.starts_with("--") => {
                return Err(wrong(format!("`{flag}` is not an option of `frost doctor`.")))
            }
            path if game.is_none() => game = Some(PathBuf::from(path)),
            extra => return Err(wrong(format!("`{extra}` is a second game. `frost doctor` takes one."))),
        }
    }
    let check = match &why {
        Some(name) => Some(named(name).ok_or_else(|| {
            wrong(format!(
                "there is no check named `{name}`.{} The checks: {}.",
                frost_core::meant::did_you_mean(name, CHECKS.iter().map(|check| check.name)),
                names()
            ))
        })?),
        None => None,
    };
    let env = Arc::new(Env::real());
    let game = match game {
        Some(path) => Some(Arc::new(game_at(&env, &path).map_err(wrong)?)),
        None => None,
    };
    let phones = phones(&env, &asked, game.as_deref());
    let limit = limit(&env);
    let report = examine(env, game, &phones, why.as_deref(), limit);
    match (check, json_wanted) {
        (Some(check), false) => print!("{}", explained(check, &report)),
        (Some(check), true) => println!("{}", json(&report, Some(explained(check, &report)))),
        (None, false) => print!("{}", text(&report)),
        (None, true) => println!("{}", json(&report, None)),
    }
    Ok(report.fixes() == 0)
}

/// The protocol's and MCP's `doctor`: `frost doctor GAME.toml --json`, or with `why`,
/// that check's explanation.
pub(crate) fn over_protocol(game: Option<&Path>, why: Option<&str>) -> Value {
    let env = Arc::new(Env::real());
    let check = why.map(|name| named(name).ok_or(name));
    if let Some(Err(name)) = check {
        let mut answer = json(
            &Report {
                frost: machine::short_version(),
                checks: Vec::new(),
                parts: Vec::new(),
                took: Duration::ZERO,
            },
            None,
        );
        answer["why"] = json!(format!(
            "There is no check named `{name}`.{} The checks: {}.",
            frost_core::meant::did_you_mean(name, CHECKS.iter().map(|check| check.name)),
            names()
        ));
        return answer;
    }
    let game = game.and_then(|path| game_at(&env, path).ok()).map(Arc::new);
    let phones = phones(&env, &[], game.as_deref());
    let limit = limit(&env);
    let report = examine(env, game, &phones, why, limit);
    let why = check.and_then(Result::ok).map(|check| explained(check, &report));
    json(&report, why)
}
