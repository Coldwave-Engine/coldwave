//! What a failing `frost test` says beyond "between step 256 and step 512": the step the
//! game first goes another way, the first value that differs there, and who wrote it.
//!
//! A checksum says that a run changed and nothing about how. To say how, the run as it
//! was is needed beside the run as it is, and a recording does not hold it: a world a
//! step would be hundreds of megabytes. The game as it was is in the repository
//! instead. When the game's folder has changes that are not committed, the files of
//! `git HEAD` are loaded into memory and played beside the files on disk, step by step;
//! at the first step whose world checksums differ both worlds are there to be compared,
//! value by value, and the changed game is played once more with the world keeping who
//! writes each field, to name the line.
//!
//! This is only said when it is known to be true: the committed files, played with
//! this engine, have to come to the checksum the project records. When they do not
//! (the engine changed too, or the checksum was stale when committed) nothing is
//! narrowed down. Nothing here runs for a game that passes.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use frost_remote::{RunSum, Session, Trust};
use serde_json::{json, Map, Value};

/// A game to play beside the one on disk: its files, and how a sentence names it.
pub(crate) struct Witness {
    /// "accepted" or "git": what `frost test --json` says a failure was told against.
    kind: &'static str,
    pub(crate) files: Vec<(String, Vec<u8>)>,
    /// "the game as accepted", "the game as committed (git HEAD 1a2b3c4)".
    pub(crate) named: String,
    /// The game's files that changed since it, by name: what a failure told against it
    /// names after the step.
    changed: Vec<String>,
}

impl Witness {
    /// The files that changed since this game, as a sentence lists them: five at most,
    /// then how many more.
    fn listed(&self) -> String {
        let mut names = self.changed.clone();
        let more = names.len().saturating_sub(5);
        names.truncate(5);
        if more > 0 {
            names.push(format!("and {more} more"));
        }
        names.join(", ")
    }

    /// "; changed since then: go.luau, speed.toml", or nothing when it knows of none: the
    /// end of the sentence that names the first step differing from this game.
    fn since(&self) -> String {
        match self.changed.is_empty() {
            true => String::new(),
            false => format!("; changed since then: {}", self.listed()),
        }
    }
}

/// The games a failure can be told against, the one to try first first: the game as a
/// person last accepted it (`frost test --write`, or the folder `against` names), then the
/// game as git HEAD has it. Each only when its files differ from those on disk.
pub(crate) fn witnesses(game: &Path, against: Option<&Path>) -> Vec<Witness> {
    let mut all = Vec::new();
    if let Some(files) = crate::accepted::files(game, against) {
        let named = match against {
            Some(folder) => format!("the game as accepted in {}", frost_platform::slashed(folder)),
            None => "the game as accepted (by `frost test --write`)".to_owned(),
        };
        all.push(Witness {
            kind: "accepted",
            files,
            named,
            changed: crate::accepted::changed(game, against),
        });
    }
    if let Some(files) = committed(game) {
        let head = commit(game).map(|head| format!(" {head}")).unwrap_or_default();
        let named = format!("the game as committed (the repository's last commit{head})");
        all.push(Witness { kind: "git", files, named, changed: changed(game) });
    }
    all
}

/// What a failure's lead ends with: the way to accept it.
const MEANT: &str = " If the change is meant, `frost test --write` writes the new checksums.";

/// What a run `frost test --write` accepts changed, as a failing test says it, so that one
/// call accepts a meant change and says what it changed. A failure's JSON `differs` is
/// not set by it.
pub(crate) fn moved(game: &Path, upto: u64, against: Option<&Path>) -> Option<String> {
    let lead = told(game, upto, against).lead;
    take_found();
    lead.map(|lead| format!("; the run now differs {}", lead.replace(MEANT, "")))
}

/// A sentence to add to a failure of the game at `game`, whose run was found to differ
/// from what the project records by step `upto`. Empty when there is nothing true to
/// add: nothing was accepted and the folder is not in a git repository, or neither
/// differs from the files on disk. A witness that cannot say (it does not come to its
/// own checksum with this engine) gives way to the next.
pub(crate) fn told(game: &Path, upto: u64, against: Option<&Path>) -> Told {
    if !PLAYING.with_borrow(|(_, tell)| *tell) {
        return Told::default();
    }
    let (mut cannot, mut reason) = (None, None);
    let witnesses = witnesses(game, against);
    if witnesses.is_empty() {
        let committed = files_at(game, "HEAD").is_some_and(|files| !files.is_empty());
        let kept = frost_remote::accepted_files(game, against).is_some() || committed;
        reason = Some(match kept {
            true => "The game's files are as they were accepted or committed, so the earlier game is this one: what changed is the engine or a file read from outside the game's folder.",
            false => "No earlier game is kept to play beside this one: nothing was accepted and the folder is not a repository.",
        }.to_owned());
    }
    for witness in witnesses {
        let since = witness.since();
        let (named, kind) = (witness.named, witness.kind);
        match first(game, witness.files, upto) {
            Ok(Some(Found::Step(finding, detail))) => {
                found(kind, detail);
                return Told {
                    lead: Some(format!(
                        "{finding} That is the first step that differs from {named}{since}.{MEANT}"
                    )),
                    ..Told::default()
                };
            }
            Ok(Some(Found::Same(said))) => {
                let reason = Some(format!("{} plays the same world at every step: {said}", capital(&named)));
                let said = format!(" Beside {named}, {said}");
                return Told { said, found: true, lead: None, reason };
            }
            Ok(None) => return Told::default(),
            // A game accepted by an older `frost` was kept without its recording: it is
            // kept again whole by accepting the game once more.
            Err(why) if kind == "accepted" && why.starts_with(LACKS) => {
                let file = why.trim_start_matches(LACKS).trim_end_matches(", which it reads");
                reason.get_or_insert(format!("The game as accepted was kept without {file}, which it reads, so it cannot be played again beside this one."));
                cannot.get_or_insert(format!(
                    " The game as accepted was kept without {file}, which it reads (an older `frost` kept no recording), so it cannot be played again to say where. Run `frost test --write` once with the game as you accept it, putting back first what changed if that is not meant: it is kept again whole, and a failure after that names the first step that differs."
                ));
            }
            Err(why) => {
                let named = capital(&named);
                reason.get_or_insert(format!("{named} cannot be played beside this one: {}", uncoded(&why)));
                cannot.get_or_insert(format!(" {named} cannot say where: {why}"));
            }
        }
    }
    Told { said: cannot.unwrap_or_default(), reason, ..Told::default() }
}

/// A name that starts a sentence.
fn capital(named: &str) -> String {
    let mut named = named.to_owned();
    if let Some(first) = named.get(..1) {
        let upper = first.to_uppercase();
        named.replace_range(..1, &upper);
    }
    named
}

/// A sentence without the codes the engine's errors start with (`E0401: `): what a
/// person reads in a card, where the code is not theirs.
pub(crate) fn uncoded(said: &str) -> String {
    let mut out = String::with_capacity(said.len());
    let mut rest = said;
    while let Some(at) = rest.find('E') {
        let code = &rest.as_bytes()[at..];
        let is_code = code.len() >= 7 && code[1..5].iter().all(u8::is_ascii_digit) && &code[5..7] == b": ";
        let before = at == 0 || !rest.as_bytes()[at - 1].is_ascii_alphanumeric();
        out.push_str(&rest[..at]);
        rest = match is_code && before {
            true => &rest[at + 7..],
            false => {
                out.push('E');
                &rest[at + 1..]
            }
        };
    }
    out.push_str(rest);
    out
}

/// The same for a game whose run holds and whose pictures do not: its shots, the last
/// of them taken at step `upto`, are not as their files have them. When the world is
/// what the witness's is at every step, the change is in what is drawn from it, and the
/// files that changed are named.
pub(crate) fn told_shot(game: &Path, upto: u64, against: Option<&Path>) -> Told {
    for witness in witnesses(game, against) {
        let (since, listed) = (witness.since(), witness.listed());
        let (named, kind) = (witness.named, witness.kind);
        match first(game, witness.files, upto) {
            Ok(Some(Found::Step(finding, detail))) => {
                found(kind, detail);
                let lead =
                    Some(format!("{finding} That is the first step that differs from {named}{since}."));
                return Told { lead, ..Told::default() };
            }
            Ok(Some(Found::Same(_))) => {
                let files = match listed.is_empty() {
                    true => String::new(),
                    false => format!(" Changed since then: {listed}."),
                };
                return Told {
                    said: format!(
                        " The world is the same as in {named} at every step to step {upto}, so the change is in what is drawn from it: a picture, a font, or how the engine draws.{files}"
                    ),
                    found: true,
                    ..Told::default()
                };
            }
            Ok(None) => return Told::default(),
            Err(_) => continue,
        }
    }
    Told::default()
}

/// The files of the game's folder that are not as committed, by name from the folder:
/// the first five, and how many more.
fn changed(game: &Path) -> Vec<String> {
    let folder = game.parent().filter(|folder| *folder != Path::new("")).unwrap_or(Path::new("."));
    let listed = git(folder, &["status", "--porcelain", "-z", "--no-renames", "--", "."]).unwrap_or_default();
    let listed = String::from_utf8_lossy(&listed).into_owned();
    // Named from the repository's top: the folder's own part of the path is cut off.
    let prefix = git(folder, &["rev-parse", "--show-prefix"]).unwrap_or_default();
    let prefix = String::from_utf8_lossy(&prefix).trim().to_owned();
    listed
        .split('\0')
        .filter_map(|entry| entry.get(3..))
        .map(|name| name.strip_prefix(prefix.as_str()).unwrap_or(name).to_owned())
        // What `frost test --write` keeps beside the game is not a file of the game.
        .filter(|name| !name.is_empty() && !name.starts_with(".frost/"))
        .collect()
}

/// What [`told`] has to say. `lead` is the whole of a failure's message when the step,
/// the value and its writer were found: a reader wants those and not two checksums.
/// Else `said` follows the checksums, and `found` says the game's own files are known
/// to be what changed: then a hint about the engine having changed would point the
/// wrong way.
/// `reason` says in one plain sentence why no step could be named, when none was.
#[derive(Default)]
pub(crate) struct Told {
    pub(crate) lead: Option<String>,
    pub(crate) said: String,
    pub(crate) found: bool,
    pub(crate) reason: Option<String>,
}

/// What playing the committed game beside the game on disk found.
enum Found {
    /// The first step that differs, the value and who wrote it, as a sentence, and as
    /// `frost test --json` gives it.
    Step(String, Value),
    /// The two runs are the same: what that means, as a sentence.
    Same(String),
}

/// The short name of the commit the game is compared with.
fn commit(game: &Path) -> Option<String> {
    let folder = game.parent().filter(|folder| *folder != Path::new("")).unwrap_or(Path::new("."));
    let name = String::from_utf8(git(folder, &["rev-parse", "--short", "HEAD"])?).ok()?;
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// Runs git in the game's folder: what it printed, when it ran and succeeded.
pub(crate) fn git(folder: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new("git").arg("-C").arg(folder).args(args).stderr(Stdio::null()).output().ok()?;
    output.status.success().then_some(output.stdout)
}

/// The files under the game's folder as `git HEAD` has them, each named from that
/// folder, with the project file named as `game` names it. `None` when the folder is
/// not in a repository, or is as committed.
fn committed(game: &Path) -> Option<Vec<(String, Vec<u8>)>> {
    let changed = git(folder_of(game), &["status", "--porcelain", "--", "."])?;
    if changed.is_empty() {
        return None;
    }
    files_at(game, "HEAD")
}

/// The folder a game's project file is in, `.` for one named without a folder.
pub(crate) fn folder_of(game: &Path) -> &Path {
    match game.parent() {
        Some(folder) if folder != Path::new("") => folder,
        _ => Path::new("."),
    }
}

/// The files under the game's folder as the commit `rev` has them, named as
/// [`committed`] names them. `None` when the folder is not in a repository or `rev`
/// is not a commit of it.
pub(crate) fn files_at(game: &Path, rev: &str) -> Option<Vec<(String, Vec<u8>)>> {
    let folder = folder_of(game);
    let listed = git(folder, &["ls-tree", "-r", "-z", "--name-only", rev, "--", "."])?;
    let names: Vec<String> = String::from_utf8(listed)
        .ok()?
        .split('\0')
        .filter(|name| !name.is_empty() && !name.contains('\n'))
        .map(str::to_owned)
        .collect();
    let mut child = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["cat-file", "--batch"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // Asked from a thread of its own: git answers while it is still being asked.
    let mut asking = child.stdin.take()?;
    let (asked, rev) = (names.clone(), rev.to_owned());
    let writer = std::thread::spawn(move || {
        for name in asked {
            if writeln!(asking, "{rev}:./{name}").is_err() {
                break;
            }
        }
    });
    let mut answered = Vec::new();
    child.stdout.take()?.read_to_end(&mut answered).ok()?;
    let _ = writer.join();
    let _ = child.wait();
    let project = game.file_name()?.to_str()?;
    let mut files = Vec::new();
    let mut rest = answered.as_slice();
    for name in names {
        // `OID blob SIZE`, a line break, the bytes, a line break; or `NAME missing`.
        let end = rest.iter().position(|byte| *byte == b'\n')?;
        let head = std::str::from_utf8(&rest[..end]).ok()?;
        rest = &rest[end + 1..];
        let mut words = head.rsplitn(3, ' ');
        let (size, kind) = (words.next()?, words.next()?);
        if size == "missing" {
            continue;
        }
        let size: usize = size.parse().ok()?;
        let contents = rest.get(..size)?.to_vec();
        rest = rest.get(size + 1..)?;
        if kind == "blob" {
            let named = if name == project { game.to_str()?.to_owned() } else { name };
            files.push((named, contents));
        }
    }
    Some(files)
}

pub(crate) fn ask(session: &mut Session, command: &str, params: Value) -> Result<Value, String> {
    let params = params.as_object().cloned().unwrap_or_else(Map::new);
    frost_remote::call(session, Trust::Write, command, &params).map_err(|error| error.to_string())
}

/// Plays the committed files beside those on disk. `Ok(None)` when the two never
/// differ; `Err` when the committed game cannot be the witness.
/// Why the witness's game could not be played, as the end of a sentence: a file it reads
/// that it was not given is said so (a game accepted by an older `frost` was kept without
/// its recording), anything else as the engine says it.
fn unplayed(game: &Path, what: String, error: &frost_remote::RemoteError) -> String {
    match error {
        frost_remote::RemoteError::Read { path, .. } => {
            format!("{LACKS}{}, which it reads", frost_remote::accepted_name(game, path))
        }
        _ => format!("{what} {error}"),
    }
}

/// How [`unplayed`] begins for a file the witness was kept without.
const LACKS: &str = "it was kept without ";

/// A recording played in place of the game's own (`frost test --recordings`): its file,
/// its text and the run it records.
pub(crate) type Recording = (std::path::PathBuf, String, frost_remote::Replay);

thread_local! {
    /// The recording this thread's failures are told on, when it is not the game's own,
    /// and whether they are told at all.
    static PLAYING: std::cell::RefCell<(Option<Recording>, bool)> = const { std::cell::RefCell::new((None, true)) };
}

/// Tells this thread's failures on `recording` from now on, or on the game's own with
/// `None`; not `tell`, a failure is not played beside an earlier game, only counted.
pub(crate) fn playing(recording: Option<Recording>, tell: bool) {
    PLAYING.set((recording, tell));
}

/// Gives a session just loaded the recording failures are told on, when it is not its own.
fn on_recording(session: &mut Session) -> Result<(), frost_remote::RemoteError> {
    PLAYING.with_borrow(|(playing, _)| match playing {
        Some((file, text, _)) => session.play_recording(file, text),
        None => Ok(()),
    })
}

fn first(game: &Path, files: Vec<(String, Vec<u8>)>, upto: u64) -> Result<Option<Found>, String> {
    let mut old = Session::from_files(game, files)
        .map_err(|error| unplayed(game, "it does not load.".to_owned(), &error))?;
    let mut new = Session::load(game).map_err(|error| error.to_string())?;
    on_recording(&mut old)
        .map_err(|error| unplayed(game, "it does not play the recording.".to_owned(), &error))?;
    on_recording(&mut new).map_err(|error| error.to_string())?;
    // The committed game is the witness only if it still is the game its own project
    // records: held to its checkpoint at `upto`, or else to the end of its run.
    let recording = PLAYING.with_borrow(|(playing, _)| playing.as_ref().map(|(_, _, replay)| replay.clone()));
    let recorded = recording.or_else(|| old.replay().cloned()).ok_or("it has no `replay`")?;
    let at = recorded.checkpoints.iter().flatten().find(|(step, _)| *step == upto).copied();
    let (end, sum) = at.unwrap_or((recorded.steps.max(upto), recorded.checksum));
    let mut run = RunSum::new();
    run.add(old.checksum());
    let mut found = None;
    // The last step the two differ at, played to the end of the recording: whether the
    // game comes back to the witness's. `None` once the game on disk fails a step.
    let (mut last, mut playing) = (None, true);
    loop {
        let differ = playing && old.checksum() != new.checksum();
        if differ {
            last = Some(old.steps());
        }
        if found.is_none() && old.steps() <= upto && differ {
            found = Some((old.steps(), differences(&mut old, &mut new)?));
        }
        if old.steps() >= end {
            break;
        }
        let step = old.steps();
        old.step_recorded().map_err(|error| unplayed(game, format!("its step {step} fails."), &error))?;
        run.add(old.checksum());
        if playing && new.step_recorded().is_err() {
            if found.is_none() && old.steps() <= upto {
                // The failing step is the test's own to report.
                return Ok(None);
            }
            (playing, last) = (false, None);
        }
    }
    // Null when it differs to the end, or when that is not known.
    let until = last.filter(|last| playing && *last < end);
    // A project from before runs were summed records its last world alone.
    let holds = match recorded.checkpoints {
        Some(_) => run.get() == sum,
        None => old.checksum() == sum,
    };
    if !holds {
        return Err(format!(
            "it fails this test too (played with this engine it does not come to the checksum it records for step {end}), so the engine changed as well, or the checksum was not written again before that commit."
        ));
    }
    if found.is_none() {
        return Ok(Some(Found::Same(format!(
            "the run is the same at every step to step {upto}: what changed is the checksum the project file records, or a file the game reads from outside its folder."
        ))));
    }
    let Some((step, (differs, more))) = found else { return Ok(None) };
    let written = match &differs {
        Differs::Field { id, component, field, .. } => {
            Session::load(game).ok().and_then(|session| writer_of(session, step, id, component, field))
        }
        _ => None,
    };
    let (count, more) = (more, more_said(more));
    let wrote =
        written.as_ref().map(|writer| format!("; last written by {}", said_of(writer))).unwrap_or_default();
    let mut detail = differs.detail(step, count, written.as_ref());
    detail["until"] = serde_json::json!(until);
    Ok(Some(Found::Step(format!("at step {step} {}{more}{wrote}.", differs.said()), detail)))
}

fn more_said(more: usize) -> String {
    match more {
        0 => String::new(),
        1 => " (1 more value differs there)".to_owned(),
        more => format!(" ({more} more values differ there)"),
    }
}

/// The game at `game` loaded as `frost test` loads it, on the recording it is tested on.
pub(crate) fn loaded_again(game: &Path) -> Result<Session, String> {
    let mut session = crate::recordings::loaded(game).map_err(|error| error.to_string())?;
    on_recording(&mut session).map_err(|error| error.to_string())?;
    Ok(session)
}

/// What first differs in `now`, a game put back and played on, from the same game played
/// to the same step from its start, whose world has the checksum `sum`: a sentence, or
/// `None` when that game does not come to `sum`.
pub(crate) fn from_the_start(now: &mut Session, sum: u64) -> Option<String> {
    let mut old = loaded_again(now.path()).ok()?;
    while old.steps() < now.steps() {
        old.step_recorded().ok()?;
    }
    let (differs, more) = (old.checksum() == sum).then(|| differences(&mut old, now))?.ok()?;
    Some(format!("There {}{}.", differs.said(), more_said(more)))
}

thread_local! {
    /// The last failure a witness told: which, and its finding, for `frost test --json`.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static FOUND: std::cell::RefCell<Option<(&'static str, Value)>> = const { std::cell::RefCell::new(None) };
}

fn found(kind: &'static str, detail: Value) {
    FOUND.set(Some((kind, detail)));
}

/// The witness the last told failure was told against ("accepted" or "git") and its
/// finding: `{step, thing, part, field, now, was, more, written}`. Taken, so the next game
/// starts with none.
pub(crate) fn take_found() -> Option<(&'static str, Value)> {
    FOUND.take()
}

/// One thing that is not the same in two worlds.
pub(crate) enum Differs {
    /// A field of a component of an entity: its values now and before, as JSON.
    Field { entity: String, id: String, component: String, field: String, now: Value, was: Value },
    /// An entity, a name or a component of one, that only one of the worlds has; `part`
    /// is what `world.checksum` calls what differs: "entities", "names" or the component.
    Only { what: String, now: bool, part: String },
    /// A value a script keeps in its `state`, by its path.
    State { script: String, path: String, now: Option<Value>, was: Option<Value> },
    /// What a script kept is kept under another script's name: a script renamed by
    /// hand, since a state is kept under its script's file name.
    Moved { from: String, to: String },
    /// Nothing the commands show: the random source, or the order of rows.
    Hidden,
}

impl Differs {
    /// As `frost test --json` gives it: the step, the thing, its part and field (for what a
    /// script keeps, `state:SCRIPT` and the key's path), the values now and before, how
    /// many more differ there, and who wrote it last.
    fn detail(&self, step: u64, more: usize, written: Option<&Value>) -> Value {
        let written = written.map(|writer| {
            json!({"kind": writer["kind"], "file": writer["file"], "line": writer["line"], "function": writer["function"]})
        });
        let (thing, part, field, now, was) = match self {
            Differs::Field { entity, component, field, now, was, .. } => {
                (json!(entity), json!(component), json!(field), now.clone(), was.clone())
            }
            Differs::State { script, path, now, was } => {
                (Value::Null, json!(format!("state:{script}")), json!(path), json!(now), json!(was))
            }
            Differs::Moved { from, to } => {
                (Value::Null, json!(format!("state:{from}")), Value::Null, json!(to), json!(from))
            }
            Differs::Only { .. } | Differs::Hidden => {
                (Value::Null, Value::Null, Value::Null, Value::Null, Value::Null)
            }
        };
        json!({"step": step, "thing": thing, "part": part, "field": field, "now": now, "was": was, "more": more, "written": written, "what": self.said()})
    }

    pub(crate) fn said(&self) -> String {
        let shown = |value: &Option<Value>| value.as_ref().map_or("not there".to_owned(), Value::to_string);
        match self {
            // A world's value is never null: null is a field one of the two has not.
            Differs::Field { entity, component, field, now, was, .. } => {
                let shown = |value: &Value| if value.is_null() { "not there".to_owned() } else { value.to_string() };
                format!("{entity}.{component}.{field} is {} and was {}", shown(now), shown(was))
            }
            Differs::Only { what, now: true, .. } => format!("{what} is there and was not"),
            Differs::Only { what, now: false, .. } => format!("{what} is not there and was"),
            Differs::State { script, path, now, was } => {
                format!("`state.{path}` of {script} is {} and was {}", shown(now), shown(was))
            }
            Differs::Moved { from, to } => format!(
                "the `state` of {from} is kept by {to} now: the script was renamed from {from}: run `frost test --write` or rename it through project.rename"
            ),
            Differs::Hidden => {
                "no value a command shows differs: the random source stands elsewhere, or entities were made in another order"
                    .to_owned()
            }
        }
    }
}

/// The first difference between two games that stand at the same step, and how many
/// more there are.
fn differences(old: &mut Session, new: &mut Session) -> Result<(Differs, usize), String> {
    let all = every_difference(old, new)?;
    let more = all.len().saturating_sub(1);
    Ok((all.into_iter().next().unwrap_or(Differs::Hidden), more))
}

/// A thing as a difference names it, its parts read in `session` when it has no name.
fn described(session: &mut Session, id: &str, name: &str) -> Result<String, String> {
    if name != id {
        return Ok(thing_said(name, id, &[]));
    }
    let got = ask(session, "world.get", json!({"entity": id}))?;
    let parts: Vec<&str> =
        got["components"].as_object().into_iter().flatten().map(|(part, _)| part.as_str()).collect();
    Ok(thing_said(name, id, &parts))
}

/// How a difference says a thing there on one side only: by its name (`the entity ball
/// (e5.0)`), or, with none (its name is its id), by what it is made of (`a thing with no
/// name, e5.0, with Transform, Rect and Ball,`). [`thing_read`] reads it back: what reads
/// a difference's thing reads it there, never by its own copy of these words.
pub(crate) fn thing_said(name: &str, id: &str, parts: &[&str]) -> String {
    if name != id {
        return format!("the entity {name} ({id})");
    }
    match parts.split_last() {
        None => format!("{NO_NAME} and no components, {id},"),
        Some((last, [])) => format!("{NO_NAME}, {id}, with {last},"),
        Some((last, rest)) => format!("{NO_NAME}, {id}, with {} and {last},", rest.join(", ")),
    }
}

const NO_NAME: &str = "a thing with no name";

/// The name and the id of the thing [`thing_said`] wrote (a thing with no name: its id
/// twice), or `None` for another difference's words. Only these words are read: they are
/// made and read in one program, and never kept on disk.
pub(crate) fn thing_read(what: &str) -> Option<(&str, &str)> {
    if let Some(rest) = what.strip_prefix("the entity ") {
        let (name, id) = rest.split_once(" (")?;
        return Some((name, id.strip_suffix(')')?));
    }
    let rest = what.strip_prefix(NO_NAME)?;
    let rest = rest.strip_prefix(" and no components").unwrap_or(rest);
    let id = rest.strip_prefix(", ")?.split(',').next()?;
    Some((id, id))
}

/// Every difference between two games that stand at the same step: entities in id
/// order, their components and fields by name, then what the scripts keep.
pub(crate) fn every_difference(old: &mut Session, new: &mut Session) -> Result<Vec<Differs>, String> {
    let mut all = Vec::new();
    let listed = |session: &mut Session| -> Result<Vec<(String, String)>, String> {
        let living = ask(session, "world.entities", json!({}))?;
        let pair = |entity: &Value| {
            let id = entity["id"].as_str().unwrap_or_default().to_owned();
            (id.clone(), entity["name"].as_str().map_or(id, str::to_owned))
        };
        Ok(living["entities"].as_array().into_iter().flatten().map(pair).collect())
    };
    let (before, after) = (listed(old)?, listed(new)?);
    // A named thing is the same thing by its name in whatever slot; another by its id.
    let same = |(one, one_name): &(String, String), (other, other_name): &(String, String)| match (
        one_name != one,
        other_name != other,
    ) {
        (true, true) => one_name == other_name,
        (false, false) => one == other,
        _ => false,
    };
    for now in &after {
        let (id, name) = now;
        if !before.iter().any(|was| same(was, now)) {
            all.push(Differs::Only { what: described(new, id, name)?, now: true, part: "entities".into() });
        }
    }
    for was_pair in &before {
        let (id, name) = was_pair;
        let Some((now_id, named)) = after.iter().find(|now| same(was_pair, now)) else {
            all.push(Differs::Only { what: described(old, id, name)?, now: false, part: "entities".into() });
            continue;
        };
        if named != name {
            all.push(Differs::Only {
                what: format!("the name {named} of {id} (it was {name})"),
                now: true,
                part: "names".into(),
            });
        }
        let was = ask(old, "world.get", json!({"entity": id}))?["components"].take();
        let now = ask(new, "world.get", json!({"entity": now_id}))?["components"].take();
        let (empty, none) = (Map::new(), Map::new());
        let (was, now) = (was.as_object().unwrap_or(&empty), now.as_object().unwrap_or(&none));
        for component in now.keys().filter(|component| !was.contains_key(*component)) {
            all.push(Differs::Only {
                what: format!("{component} of {named}"),
                now: true,
                part: component.clone(),
            });
        }
        for (component, fields) in was {
            let Some(current) = now.get(component) else {
                all.push(Differs::Only {
                    what: format!("{component} of {named}"),
                    now: false,
                    part: component.clone(),
                });
                continue;
            };
            for (field, value) in fields.as_object().into_iter().flatten() {
                if current.get(field) != Some(value) {
                    all.push(Differs::Field {
                        entity: named.clone(),
                        id: now_id.clone(),
                        component: component.clone(),
                        field: field.clone(),
                        now: current[field].clone(),
                        was: value.clone(),
                    });
                }
            }
            // A field the component was given since: every thing with it holds one from
            // the first step, so the checksum moves where nothing else does.
            let fields = fields.as_object();
            for (field, value) in current.as_object().into_iter().flatten() {
                if fields.is_none_or(|fields| !fields.contains_key(field)) {
                    all.push(Differs::Field {
                        entity: named.clone(),
                        id: now_id.clone(),
                        component: component.clone(),
                        field: field.clone(),
                        now: value.clone(),
                        was: Value::Null,
                    });
                }
            }
        }
    }
    let was = ask(old, "script.state", json!({}))?["states"].take();
    let now = ask(new, "script.state", json!({}))?["states"].take();
    let scripts = was.as_object().into_iter().chain(now.as_object()).flat_map(Map::keys);
    let scripts: std::collections::BTreeSet<&String> = scripts.collect();
    let moved = renamed(&was, &now);
    for script in scripts {
        if let Some((from, to)) = moved.iter().find(|(from, _)| from == script) {
            // An empty state is no state, under any name.
            let kept = |state: Option<&Value>| state.is_some_and(|state| state != &json!({}));
            if kept(was.get(from)) || kept(now.get(to)) {
                all.push(Differs::Moved { from: from.clone(), to: to.clone() });
            }
            // What it keeps is compared under its new name.
            states(to, "", was.get(from), now.get(to), &mut all);
            continue;
        }
        if moved.iter().any(|(_, to)| to == script) {
            continue;
        }
        states(script, "", was.get(script), now.get(script), &mut all);
    }
    Ok(all)
}

/// The scripts whose state one game keeps under a name the other has no script of, each
/// with the name the other keeps it under: `(was, now)`. A state is paired first with one
/// that holds the same, then the rest one to one in order of their names, when as many
/// went as came.
fn renamed(was: &Value, now: &Value) -> Vec<(String, String)> {
    let only = |one: &Value, other: &Value| -> Vec<String> {
        let other = other.as_object();
        let names = one.as_object().into_iter().flat_map(Map::keys);
        names.filter(|name| other.is_none_or(|other| !other.contains_key(*name))).cloned().collect()
    };
    let (mut gone, mut came) = (only(was, now), only(now, was));
    let mut pairs = Vec::new();
    gone.retain(|from| match came.iter().position(|to| was.get(from) == now.get(to)) {
        Some(at) => {
            pairs.push((from.clone(), came.remove(at)));
            false
        }
        None => true,
    });
    if gone.len() == came.len() {
        pairs.extend(gone.into_iter().zip(came));
    }
    pairs
}

/// What differs between two values of a script's state, each by its path.
fn states(script: &str, path: &str, was: Option<&Value>, now: Option<&Value>, all: &mut Vec<Differs>) {
    if was == now {
        return;
    }
    if let (Some(Value::Object(before)), Some(Value::Object(after))) = (was, now) {
        let keys: std::collections::BTreeSet<&String> = before.keys().chain(after.keys()).collect();
        for key in keys {
            let deeper = if path.is_empty() { key.clone() } else { format!("{path}.{key}") };
            states(script, &deeper, before.get(key), after.get(key), all);
        }
        return;
    }
    // A list of as many on both sides, item by item, counted from 1 as a script counts.
    if let (Some(Value::Array(before)), Some(Value::Array(after))) = (was, now) {
        if before.len() == after.len() {
            for (at, (one, other)) in before.iter().zip(after).enumerate() {
                states(script, &format!("{path}[{}]", at + 1), Some(one), Some(other), all);
            }
            return;
        }
    }
    let (script, path) = (script.to_owned(), path.to_owned());
    all.push(Differs::State { script, path, now: now.cloned(), was: was.cloned() });
}

/// Who last wrote a field at `step` in a game just loaded: it is played to there with the
/// world keeping its writers. `None` when that cannot be asked.
pub(crate) fn writer_in(
    session: Session,
    step: u64,
    entity: &str,
    component: &str,
    field: &str,
) -> Option<String> {
    writer_of(session, step, entity, component, field).as_ref().map(said_of)
}

/// The same as blame answers it.
fn writer_of(mut session: Session, step: u64, entity: &str, component: &str, field: &str) -> Option<Value> {
    ask(&mut session, "blame.on", json!({})).ok()?;
    match PLAYING.with_borrow(|(playing, _)| playing.is_some()) {
        // A seek plays the game's own recording: another is stepped on, from the start.
        true => {
            on_recording(&mut session).ok()?;
            while session.steps() < step {
                session.step_recorded().ok()?;
            }
        }
        false => session.seek(step).ok()?,
    }
    let asked = json!({"entity": entity, "component": component, "field": field});
    let mut answer = ask(&mut session, "blame.value", asked).ok()?;
    Some(answer["writer"].take())
}

/// A writer as a sentence names it, with the functions that called it.
fn said_of(writer: &Value) -> String {
    let mut said = crate::blame::who(writer, &|id| id.to_owned());
    for caller in writer["callers"].as_array().into_iter().flatten() {
        said.push_str(&format!(", called from {}", crate::blame::frame(caller)));
    }
    said
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever words a difference says a thing in, what reads them finds the thing's name
    /// and id again: for a named thing, and for one with no name and any number of parts.
    #[test]
    fn a_thing_said_is_read_back_as_its_name_and_id() {
        assert_eq!(thing_read(&thing_said("extra", "e51.0", &[])), Some(("extra", "e51.0")));
        for parts in [&[][..], &["Transform"], &["Transform", "Rect", "Speck"]] {
            let said = thing_said("e61.0", "e61.0", parts);
            assert_eq!(thing_read(&said), Some(("e61.0", "e61.0")), "{said}");
        }
        assert_eq!(
            thing_said("e61.0", "e61.0", &["Transform", "Rect"]),
            "a thing with no name, e61.0, with Transform and Rect,"
        );
        for other in ["the name hero of e5.0 (it was e5.0)", "Rect of ball", "state:main.luau:n"] {
            assert_eq!(thing_read(other), None, "{other}");
        }
    }
}
