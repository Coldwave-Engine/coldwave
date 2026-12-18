//! `frost test --says PART[@STEP]`: a change that differs only where it said it would.
//!
//! ```text
//! $ frost test --says Transform.x@362 --says state:ball.luau game.toml
//! game.toml: ok: differs from the game as committed only where it said: Transform.x from step 362 (first at step 362), state:ball.luau (first at step 362); 2009 steps, 10 shots
//! $ frost test --says bat.Transform@114 game.toml
//! game.toml: FAILED: at step 131 hero.Health.value is 2 and was 3; last written by script bat.luau:33 in step. It differs where the change did not say (it said: bat.Transform from step 114).
//! ```
//!
//! The game on disk is played beside the same game at a commit (`--against REV`, `HEAD`
//! when left out) on the recorded input, step by step. At each step the two worlds are
//! held to the same checksum over everything but the parts said, each from its step on:
//! a part is what `world.checksum` names (`Transform`, `Transform.x`, `state`,
//! `state:SCRIPT`, `state:SCRIPT:KEY`, `entities`, `names`, `random`, and one thing's,
//! `bat.Transform` or `bat.Transform.x`, which leaves every other thing held). The first step
//! where anything else differs fails, naming the value and the line that wrote it. A
//! shot whose picture differs passes only where a said part differs at its step. A part
//! said that never differs is a warning: the change did less than it said.
//!
//! It uses changes against a git commit, or the accepted baseline a new game keeps
//! without git. With neither it says so (`E0523`) and exits 2. Nothing is written.

use std::path::Path;

use frost_platform::slashed;
use frost_remote::{compare, Replay, RunSum, Session};
use serde_json::{json, Value};

use crate::differs::{ask, every_difference, files_at, folder_of, git, thing_read, writer_in, Differs};
use crate::run::RunError;

mod unexpected;
mod unseen;
use unseen::unseen;

/// One part the change says it changes, from a step on.
pub(crate) struct Said {
    /// As `world.checksum` names it.
    pub(crate) part: String,
    /// The first step it may differ at.
    pub(crate) from: u64,
    /// The first step it did differ at.
    first: Option<u64>,
    /// Said as written over what another copy's landing said (`PART@STEP!`): it then
    /// covers that landing's value too ([`Sides::landed`]).
    over: bool,
}

impl Said {
    /// Reads `PART` or `PART@STEP`.
    pub(crate) fn read(text: &str) -> Result<Self, String> {
        let over = text.ends_with('!');
        let text = text.trim_end_matches('!');
        let (part, from) = match text.rsplit_once('@') {
            Some((part, step)) => {
                let from = step.parse().map_err(|_| {
                    format!("`{text}`: after `@` comes the step it is said from, a whole number")
                })?;
                (part, from)
            }
            None => (text, 0),
        };
        if part.is_empty() {
            return Err(format!("`{text}` names no part: write one as world.checksum names it, like Transform.x or state:ball.luau"));
        }
        Ok(Self { part: part.to_owned(), from, first: None, over })
    }

    /// The same part from the same step, not yet seen to differ: for another recording.
    pub(crate) fn afresh(&self) -> Self {
        Self { part: self.part.clone(), from: self.from, first: None, over: self.over }
    }

    /// As it is said, with the mark of a part said over a landing's.
    fn written_over(&self) -> String {
        match self.from {
            0 => format!("{}!", self.part),
            from => format!("{}@{from}!", self.part),
        }
    }

    fn told(&self) -> String {
        match self.from {
            0 => self.part.clone(),
            from => format!("{} from step {from}", self.part),
        }
    }

    /// Whether a difference the commands show is in this part.
    fn covers(&self, differs: &Differs) -> bool {
        let part = self.part.as_str();
        match differs {
            Differs::Field { entity, component, field, .. } => {
                let of = |part: &str| part == component || part.split_once('.') == Some((component, field));
                // One thing's: `ball.Transform.x`.
                of(part)
                    || part == entity
                    || part.split_once('.').is_some_and(|(thing, rest)| thing == entity && of(rest))
            }
            Differs::Only { part: what, what: said, .. } => {
                // The whole thing: `the entity added_7 (e60.0)`, its name, a part of it.
                let whole = |thing: &str| {
                    thing_read(said).is_some_and(|(name, _)| name == thing)
                        || said.starts_with(&format!("the name {thing} of "))
                        || said.strip_suffix(thing).is_some_and(|said| said.ends_with(" of "))
                };
                part == what
                    || (!part.contains('.') && !part.contains(':') && whole(part))
                    || part.split_once('.').is_some_and(|(thing, rest)| {
                        rest == what && said.strip_suffix(thing).is_some_and(|said| said.ends_with(" of "))
                    })
            }
            Differs::State { script, path, .. } => {
                // A key, at the top or below it (`state:main.luau:hero.e`), and what is in it.
                let below = |said: &str| {
                    path.strip_prefix(said)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
                };
                part == "state"
                    || part == format!("state:{script}")
                    || part
                        .strip_prefix(&format!("state:{script}:"))
                        .is_some_and(|said| !said.is_empty() && below(said))
            }
            Differs::Moved { from, to } => {
                part == "state" || part == format!("state:{from}") || part == format!("state:{to}")
            }
            Differs::Hidden => matches!(part, "random" | "captures" | "entities" | "names"),
        }
    }
}

/// What one game came to: whether it passed, its line, its warnings and the answer as
/// `--json` gives it.
pub(crate) struct Held {
    pub(crate) passed: bool,
    pub(crate) line: String,
    pub(crate) warned: Vec<String>,
    pub(crate) json: Value,
    /// The steps of the recording.
    pub(crate) steps: u64,
    /// Where the test stopped, when it failed: [`Stop`].
    pub(crate) stopped: Option<Stop>,
    /// What the changed game's recorded run came to, as `frost test --write` writes it,
    /// when it passed and that is not what its project file says.
    pub(crate) run: Option<Replay>,
    /// Each shot whose picture the change changed, as it said: its name and the picture.
    pub(crate) taken: Vec<(String, Vec<u8>)>,
    /// When [`Sides::put_back`] asked and the rest passed: whether the changed game, put
    /// back at a step, played the same steps the same twice, and the sentence.
    pub(crate) put: Option<(bool, String)>,
    /// Whether the unchanged game's run is what its project file records: `None` when
    /// the test stopped before the end of the recording ([`holds`] then asks).
    pub(crate) before: Option<bool>,
}

/// A run summed as `frost test` sums it: every world folded into one number, with a
/// checkpoint every [`RunSum::EVERY`] steps and at each scene started.
struct Summing {
    run: RunSum,
    marks: Vec<(u64, u64)>,
    scenes: u64,
}

impl Summing {
    fn new(session: &Session) -> Self {
        Self { run: RunSum::new(), marks: Vec::new(), scenes: session.scenes_started() }
    }

    /// Adds the world `session` stands at.
    fn add(&mut self, session: &Session) {
        let step = session.steps();
        self.run.add(session.checksum());
        let started = session.scenes_started();
        if step > 0 && (step.is_multiple_of(RunSum::EVERY) || started != self.scenes) {
            self.marks.push((step, self.run.get()));
        }
        self.scenes = started;
    }

    /// Whether the run so far, ended at `session`'s world, is what `replay` records: at
    /// each checkpoint and at the end, or for a project file from before runs were
    /// summed, the last world.
    fn holds(&self, session: &Session, replay: &Replay) -> bool {
        match &replay.checkpoints {
            Some(stored) => *stored == self.marks && self.run.get() == replay.checksum,
            None => session.checksum() == replay.checksum,
        }
    }
}

/// Whether `session`, played on its recording from where it stands (its start), comes to
/// the run its project file records.
pub(crate) fn holds(session: &mut Session) -> bool {
    let Some(replay) = session.replay().cloned() else { return false };
    let mut summing = Summing::new(session);
    loop {
        summing.add(session);
        if session.steps() >= replay.steps {
            return summing.holds(session, &replay);
        }
        if session.step_recorded().is_err() {
            return false;
        }
    }
}

/// Why a test stopped before the end of the recording.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Stop {
    /// A step of the changed game failed (only when [`Sides::fails_in_words`]).
    Step,
    /// A part it did not say differs.
    Unsaid,
    /// A shot's picture differs where no said part does.
    Picture,
    /// A part said both by the change and by one under it is not what the change made
    /// it alone ([`Sides::alone`]).
    Together,
    /// Put back at a step, the changed game went another way ([`Sides::put_back`]).
    PutBack,
}

/// The two games a change is held between.
pub(crate) struct Sides {
    /// The game unchanged.
    pub(crate) old: Session,
    /// The game changed.
    pub(crate) new: Session,
    /// How a sentence names the unchanged game: "as committed".
    pub(crate) as_at: String,
    /// The changed game loaded once more, to ask who wrote a value that differs.
    pub(crate) again: Box<dyn Fn() -> Option<Session>>,
    /// Whether a step of the changed game that fails is the test's answer (`Stop::Step`)
    /// rather than an error.
    pub(crate) fails_in_words: bool,
    /// The change played alone, from where it was made, and the parts both it and a
    /// change under it said: each must be in the changed game what it is in this one,
    /// from its step on.
    pub(crate) alone: Option<(Session, Vec<Said>)>,
    /// Whether, once the rest passes, the changed game is put back at one step and played
    /// on from there twice, which must come to the same: at the first step a said part
    /// differs, else the first checkpoint, for a second ([`put_back`]).
    pub(crate) put_back: bool,
    /// The parts other copies' landings said, each from the step it first differed at, and
    /// the landing as a sentence names it: a part this change says covers none of their
    /// values unless it is said over them (`PART@STEP!`).
    pub(crate) landed: Vec<(String, u64, String)>,
}

/// Whether two games stand the same without the parts `without` (or in the part `only`),
/// each part read in its own game, things paired by name: a thing added moves others'
/// slots, which is no change (`frost_remote::same_paired`). A part no game has is the same.
fn same(one: &Session, other: &Session, only: Option<&str>, without: &[&str]) -> bool {
    frost_remote::same_paired(one, other, only, without).unwrap_or(true)
}

/// Holds the game at `game` to what the change said, against the commit `rev`.
pub(crate) fn held(game: &Path, said: &mut [Said], rev: &str) -> Result<Held, RunError> {
    let refuse = |why: String| RunError::Says(slashed(game), why);
    let folder = folder_of(game);
    let project = game.file_name().and_then(|name| name.to_str()).unwrap_or("game.toml");
    let in_commit = git(folder, &["cat-file", "-e", &format!("{rev}:./{project}")]).is_some();
    if !in_commit {
        if rev == "HEAD" {
            if let Some(files) = crate::accepted::files(game, None) {
                let old = Session::from_files(game, files)?;
                let new = Session::load(game)?;
                let path = game.to_owned();
                return between(
                    game,
                    Sides {
                        old,
                        new,
                        as_at: "as accepted in .frost/accepted".to_owned(),
                        again: Box::new(move || Session::load(&path).ok()),
                        fails_in_words: false,
                        alone: None,
                        put_back: false,
                        landed: Vec::new(),
                    },
                    said,
                );
            }
        }
        return Err(refuse(format!(
            "its project is not in a git commit `{rev}` and has no changed accepted baseline"
        )));
    }
    let differs = git(folder, &["diff", "--name-only", rev, "--", "."]).unwrap_or_default();
    let untracked =
        git(folder, &["ls-files", "--others", "--exclude-standard", "--", "."]).unwrap_or_default();
    if differs.is_empty() && untracked.is_empty() {
        return Err(refuse(format!(
            "nothing in its folder differs from `{rev}`: there is no change to hold to what it said"
        )));
    }
    let files = files_at(game, rev).ok_or_else(|| refuse(format!("its files at `{rev}` cannot be read")))?;
    let as_at = if rev == "HEAD" { "as committed".to_owned() } else { format!("at {rev}") };
    let old = match Session::from_files(game, files) {
        Ok(session) => session,
        Err(error) => return Err(refuse(format!("the game {as_at} does not load: {error}"))),
    };
    let new = Session::load(game)?;
    let again = game.to_owned();
    let again = Box::new(move || Session::load(&again).ok());
    let sides = Sides {
        old,
        new,
        as_at,
        again,
        fails_in_words: false,
        alone: None,
        put_back: false,
        landed: Vec::new(),
    };
    between(game, sides, said)
}

/// Holds the changed game of `sides` to what the change said, beside the unchanged one.
pub(crate) fn between(game: &Path, sides: Sides, said: &mut [Said]) -> Result<Held, RunError> {
    let refuse = |why: String| RunError::Says(slashed(game), why);
    let Sides { mut old, mut new, as_at, again, fails_in_words, mut alone, put_back: put_asked, landed } =
        sides;
    for one in said.iter() {
        // A bare name that is no part of the game yet is a thing the change makes later.
        let bare = !one.part.contains(['.', ':', '@'])
            && ask(&mut new, "world.checksum", json!({"only": [one.part]})).is_err();
        if bare && one.from > 0 {
            continue;
        }
        if let Err(why) = ask(&mut new, "world.checksum", json!({"only": [one.part]})) {
            return Err(refuse(format!("`{}` is not a part of this game: {why}", one.part)));
        }
    }
    // Each part said (not over) with each landed part it overlaps: (said, landed).
    let mut over_landed: Vec<(usize, usize)> = Vec::new();
    for (at, one) in said.iter().enumerate().filter(|(_, one)| !one.over) {
        for (landing, (part, ..)) in landed.iter().enumerate() {
            if frost_remote::parts_overlap(&new, &one.part, part) {
                over_landed.push((at, landing));
            }
        }
    }
    let steps = new.replay().map(|replay| replay.steps).ok_or_else(|| {
        refuse("it has no `replay`: there is no recorded input to play both games on".to_owned())
    })?;
    let mut shots = new.shots().to_vec();
    shots.retain(|shot| shot.step <= steps);
    shots.sort_by_key(|shot| shot.step);
    let (mut pictures, mut no_adapter) = (Vec::new(), false);
    let mut failure: Option<(String, Value)> = None;
    let mut stopped = None;
    let mut unexpected = unexpected::Unexpected::default();
    // The changed game's run, summed as `frost test` sums it, and the pictures it changed.
    let (mut run, mut was) = (Summing::new(&new), Summing::new(&old));
    let (recorded, mut pictured) = (new.replay().cloned(), Vec::new());
    let mut before = None;
    // The moments the put-back stage may start from, kept on the way: at the first step
    // a said part differs, and at the first checkpoint.
    let (mut kept_differs, mut kept_checkpoint) = (None, None);
    loop {
        let step = new.steps();
        run.add(&new);
        was.add(&old);
        let active: Vec<String> =
            said.iter().filter(|one| one.from <= step).map(|one| one.part.clone()).collect();
        // Which said parts differ at this step.
        let mut differing = Vec::new();
        for one in said.iter_mut().filter(|one| one.from <= step) {
            if one.first.is_some() && !shots.iter().any(|shot| shot.step == step) {
                continue;
            }
            if !same(&old, &new, Some(&one.part), &[]) {
                one.first.get_or_insert(step);
                differing.push(one.part.clone());
            }
        }
        if put_asked && step + PUT_SPAN.min(steps) <= steps {
            let keep = |new: &mut Session| {
                ask(new, "game.snapshot", json!({})).ok().map(|kept| (step, kept["id"].clone()))
            };
            if !differing.is_empty() && kept_differs.is_none() {
                kept_differs = keep(&mut new);
            }
            if step == RunSum::EVERY && kept_checkpoint.is_none() {
                kept_checkpoint = keep(&mut new);
            }
        }
        let active: Vec<&str> = active.iter().map(String::as_str).collect();
        if !same(&old, &new, None, &active) {
            unexpected.collect(game, step, &mut old, &mut new, said, &*again)?;
            if failure.is_none() || stopped == Some(Stop::Picture) {
                failure = unexpected.first();
                stopped = Some(Stop::Unsaid);
            }
        }
        if let Some((alone, both)) = &mut alone {
            if let Some(found) = apart(game, step, alone, &mut new, both, &*again)? {
                failure = Some(found);
                stopped = Some(Stop::Together);
                break;
            }
        }
        // The alone stage says more of a landing under the change; this one is after it.
        if let Some(found) =
            written_over(game, step, &mut old, &mut new, said, &landed, &over_landed, &*again)?
        {
            failure = Some(found);
            stopped = Some(Stop::Unsaid);
            break;
        }
        for shot in shots.iter().filter(|shot| shot.step == step) {
            if failure.is_some() {
                break;
            }
            let taken = new
                .capture_with(u32::MAX, u32::MAX, shot.overlay)
                .and_then(|now| old.capture_with(u32::MAX, u32::MAX, shot.overlay).map(|was| (was, now)));
            let (was, now) = match taken {
                Ok(taken) => taken,
                Err(error) if error.code() == "E0201" => {
                    no_adapter = true;
                    continue;
                }
                Err(error) => return Err(error.into()),
            };
            let file = Path::new("shots").join(format!("{}.png", shot.name));
            let changed = !compare(&file, &was.png, &now.png)?.same();
            let passes = !changed || !differing.is_empty();
            if changed && passes {
                pictured.push((shot.name.clone(), now.png.clone()));
            }
            pictures.push(json!({"name": shot.name, "step": step, "changed": changed, "passes": passes}));
            if !passes && failure.is_none() {
                let line = format!(
                    "the shot {} at step {step} is not the picture of the game {as_at}, and no part it said differs at that step (it said: {}).",
                    shot.name,
                    listed(said)
                );
                failure = Some((line, Value::Null));
                stopped = Some(Stop::Picture);
            }
        }
        if (failure.is_some() && !matches!(stopped, Some(Stop::Unsaid | Stop::Picture))) || step >= steps {
            if failure.is_none() {
                before = Some(old.replay().is_some_and(|replay| was.holds(&old, replay)));
            }
            break;
        }
        old.step_recorded()
            .map_err(|error| refuse(format!("the game {as_at} fails at step {step}: {error}")))?;
        if let Some((alone, _)) = &mut alone {
            alone.step_recorded().map_err(|error| {
                refuse(format!("the change alone, as it was made, fails at step {}: {error}", step + 1))
            })?;
        }
        match new.step_recorded() {
            Err(error) if fails_in_words => {
                let line = format!("the change fails at step {}: {error}", step + 1);
                failure = Some((line, Value::Null));
                stopped = Some(Stop::Step);
                break;
            }
            ran => ran?,
        }
    }
    let mut put = None;
    if put_asked && failure.is_none() && steps > 0 {
        let span = PUT_SPAN.min(steps);
        let first = said.iter().filter_map(|one| one.first).min();
        let kept = if first.is_some() { kept_differs } else { kept_checkpoint };
        let at =
            kept.as_ref().map_or_else(|| first.unwrap_or(RunSum::EVERY).min(steps - span), |(at, _)| *at);
        let to = at + span;
        put = Some(match put_back(&mut new, at, span, kept.map(|(_, id)| id)).map_err(refuse)? {
            None => (true, format!("steps {at} to {to} played twice, put back at step {at} between: the same")),
            Some(went) if put_back(&mut old, at, span, None).map_err(refuse)?.is_some() => (
                true,
                format!("put back at step {at}, the game {as_at} goes another way too ({went}): not this change's doing"),
            ),
            Some(went) => {
                let line = format!(
                    "put back at step {at}, the change goes another way: {went}. A script that keeps part of the game in a `local` does this (a moment holds `state`, not a script's locals): keep it in `state`."
                );
                failure = Some((line.clone(), Value::Null));
                stopped = Some(Stop::PutBack);
                (false, line)
            }
        });
    }
    let warned: Vec<String> = said
        .iter()
        .filter(|one| one.first.is_none() && failure.is_none())
        .map(|one| format!("said {}, but it is the same at every step", one.told()))
        .collect();
    let json_said: Vec<Value> = said
        .iter()
        .map(|one| json!({"part": one.part, "from": one.from, "first_differs": one.first}))
        .collect();
    let (passed, mut line, differs) = match failure {
        Some((line, differs)) => (false, line, differs),
        None => {
            let parts: Vec<String> = said
                .iter()
                .map(|one| match one.first {
                    Some(first) => format!("{} (first at step {first})", one.told()),
                    None => format!("{} (never)", one.told()),
                })
                .collect();
            let shots = match (shots.len(), no_adapter) {
                (_, true) => ", shots skipped: this machine has no graphics adapter (E0201)".to_owned(),
                (1, _) => ", 1 shot".to_owned(),
                (count, _) => format!(", {count} shots"),
            };
            let line = match parts.is_empty() {
                true => format!("differs from the game {as_at} nowhere; {steps} steps{shots}"),
                false => format!(
                    "differs from the game {as_at} only where it said: {}; {steps} steps{shots}",
                    parts.join(", ")
                ),
            };
            (true, line, Value::Null)
        }
    };
    unexpected.describe(&mut line, said);
    if as_at == "as accepted in .frost/accepted" {
        line.push_str("\nbaseline: .frost/accepted");
    }
    let json = json!({"baseline": as_at, "differs_all": unexpected.details(), "says": unexpected.suggestion(said), "passes": passed, "said": json_said, "differs": differs, "shots": pictures});
    let engine = Some(crate::changes::engine());
    // The run's work is not written here: a project whose work it held is held to none
    // again until `frost test --write` writes it.
    let run = Replay { steps, checksum: run.run.get(), checkpoints: Some(run.marks), work: None, engine };
    let same = recorded.is_some_and(|was| {
        (was.steps, was.checksum, &was.checkpoints) == (run.steps, run.checksum, &run.checkpoints)
    });
    let run = (passed && !same).then_some(run);
    Ok(Held { passed, line, warned, json, steps, stopped, run, taken: pictured, put, before })
}

/// The steps the put-back stage plays twice: a second.
const PUT_SPAN: u64 = 60;

/// Puts `session` back at step `at` of its recording (the snapshot `kept` was taken
/// there; with none, it is sought and one taken), plays `span` steps, puts the moment
/// back and plays them again: `None` when each step's world came to the same checksum
/// both times, else where it first did not, as the middle of a sentence.
fn put_back(
    session: &mut Session,
    at: u64,
    span: u64,
    kept: Option<Value>,
) -> Result<Option<String>, String> {
    let kept = match kept {
        Some(id) => {
            ask(session, "game.restore", json!({"id": id}))?;
            json!({"id": id})
        }
        None => {
            session.seek(at).map_err(|error| format!("it could not be played to step {at}: {error}"))?;
            ask(session, "game.snapshot", json!({}))?
        }
    };
    let mut first = Vec::new();
    for _ in 0..span {
        session.step_recorded().map_err(|error| error.to_string())?;
        first.push(session.checksum());
    }
    ask(session, "game.restore", json!({"id": kept["id"]}))?;
    for (step, was) in (at + 1..).zip(first) {
        session.step_recorded().map_err(|error| error.to_string())?;
        let now = session.checksum();
        if now != was {
            return Ok(Some(format!(
                "at step {step} the world's checksum is {now:016x} and was {was:016x} the first time"
            )));
        }
    }
    Ok(None)
}

/// At `step`, the first part said both by the change and by a change under it that is
/// not in the changed game what it is in the change played alone (`alone`): the
/// sentence, and the answer's `differs`. `None` when each is the same.
fn apart(
    game: &Path,
    step: u64,
    alone: &mut Session,
    new: &mut Session,
    both: &[Said],
    again: &dyn Fn() -> Option<Session>,
) -> Result<Option<(String, Value)>, RunError> {
    let Some(part) = both.iter().find(|one| one.from <= step && !same(alone, new, Some(&one.part), &[]))
    else {
        return Ok(None);
    };
    let all = every_difference(alone, new).map_err(|why| RunError::Says(slashed(game), why))?;
    let first = all.into_iter().find(|differs| part.covers(differs)).unwrap_or(Differs::Hidden);
    let (wrote, differs) = match &first {
        Differs::Field { entity, id, component, field, now, was } => {
            let wrote = again().and_then(|session| writer_in(session, step, id, component, field));
            let json = json!({"step": step, "entity": entity, "component": component, "field": field, "value": now, "was": was, "writer": wrote});
            (wrote, json)
        }
        _ => (
            None,
            json!({"step": step, "entity": null, "component": null, "field": null, "value": null, "was": null, "writer": null, "said": first.said()}),
        ),
    };
    let wrote = wrote.map(|who| format!("; last written by {who}")).unwrap_or_default();
    let line = format!(
        "at step {step} {} with the change alone{wrote}. It said {}, and so did a change under it: together, that part is not what the change made it alone.",
        first.said(),
        part.told()
    );
    Ok(Some((line, differs)))
}

/// At `step`, the first part said (not over) that differs where a part another copy's
/// landing said, from its step on, differs too: the change writes over a value that landing
/// made. The sentence, and the answer's `differs`; `None` when there is none.
#[allow(clippy::too_many_arguments)]
fn written_over(
    game: &Path,
    step: u64,
    old: &mut Session,
    new: &mut Session,
    said: &[Said],
    landed: &[(String, u64, String)],
    pairs: &[(usize, usize)],
    again: &dyn Fn() -> Option<Session>,
) -> Result<Option<(String, Value)>, RunError> {
    let found = pairs.iter().find(|(at, landing)| {
        let (one, (part, from, _)) = (&said[*at], &landed[*landing]);
        one.from <= step
            && *from <= step
            && !same(old, new, Some(&one.part), &[])
            && !same(old, new, Some(part), &[])
    });
    let Some((at, landing)) = found else { return Ok(None) };
    let (one, (part, from, told)) = (&said[*at], &landed[*landing]);
    let theirs = Said { part: part.clone(), from: *from, first: None, over: false };
    let all = every_difference(old, new).map_err(|why| RunError::Says(slashed(game), why))?;
    let first = all
        .into_iter()
        .find(|differs| one.covers(differs) && theirs.covers(differs))
        .unwrap_or(Differs::Hidden);
    let (wrote, mut differs) = match &first {
        Differs::Field { entity, id, component, field, now, was } => {
            let wrote = again().and_then(|session| writer_in(session, step, id, component, field));
            let json = json!({"step": step, "entity": entity, "component": component, "field": field, "value": now, "was": was, "writer": wrote});
            (wrote, json)
        }
        _ => (
            None,
            json!({"step": step, "entity": null, "component": null, "field": null, "value": null, "was": null, "writer": null, "said": first.said()}),
        ),
    };
    differs["landing"] = json!(told);
    let wrote = wrote.map(|who| format!("; last written by {who}")).unwrap_or_default();
    let line = format!(
        "at step {step} {}{wrote}. It is a value {} made: it said {} and landed it, and this change says {} over it. A part said does not cover a value another copy's landing made: if the change means to write over it, say `{}`.",
        first.said(),
        told,
        theirs.told(),
        one.told(),
        one.written_over()
    );
    Ok(Some((line, differs)))
}

fn listed(said: &[Said]) -> String {
    said.iter().map(Said::told).collect::<Vec<_>>().join(", ")
}

/// What differs at `step` that no part said covers: the sentence, and the answer's
/// `differs`.
fn unsaid(
    game: &Path,
    step: u64,
    old: &mut Session,
    new: &mut Session,
    said: &[Said],
    again: &dyn Fn() -> Option<Session>,
) -> Result<(String, Value), RunError> {
    let active: Vec<&Said> = said.iter().filter(|one| one.from <= step).collect();
    // When only what the scripts keep differs, things paired by name, that is named first:
    // a thing listed as differing there would only have moved slot.
    let mut parts: Vec<&str> = active.iter().map(|one| one.part.as_str()).collect();
    parts.push("state");
    let in_state = same(old, new, None, &parts);
    let all = every_difference(old, new).map_err(|why| RunError::Says(slashed(game), why))?;
    let mut rest: Vec<Differs> =
        all.into_iter().filter(|differs| !active.iter().any(|one| one.covers(differs))).collect();
    if in_state {
        // A key whose values are the same with things paired (a declared thing that only
        // moved slot) is no difference.
        rest.retain(|differs| match differs {
            Differs::State { script, path, .. } => {
                let key = path.split(['.', '[']).next().unwrap_or_default();
                !same(old, new, Some(&format!("state:{script}:{key}")), &[])
            }
            _ => true,
        });
        rest.sort_by_key(|differs| !matches!(differs, Differs::State { .. }));
    }
    if rest.is_empty() {
        // No value a command shows differs that a said part does not cover: what does is
        // in a part as a whole (a thing made, whose parts `entities` does not cover; the
        // random source), found part by part.
        if let Some(found) = unseen(step, old, new, &active, again) {
            return Ok(found);
        }
    }
    let entities = active.iter().any(|one| one.part == "entities");
    let mut rest = rest.into_iter();
    let first = rest.next().unwrap_or(Differs::Hidden);
    // `entities` said pairs the things with no name by their slot: an add moves them.
    let by_slot = match entities && unnamed(&first) {
        true => " Saying `entities` pairs the things with no name by their slot, and a thing added before them moves each to another: leave `entities` out and say the thing added by its name.",
        false => "",
    };
    // A whole thing said: an add, which moves every thing made after it to another number.
    let adds = active.iter().any(|one| {
        !one.part.contains(['.', ':'])
            && !matches!(one.part.as_str(), "entities" | "names" | "random" | "captures" | "state")
            && ask(new, "world.get", json!({"entity": one.part})).is_ok()
    });
    let way_out = match (in_state && adds, &first) {
        (true, Differs::State { script, path, now, was }) => {
            // A number: the line that declares it, its list items as `*`.
            let number = |value: &Option<Value>| value.as_ref().is_some_and(Value::is_number);
            let declare = match number(now) && number(was) && script.ends_with(".luau") {
                true => {
                    let mut pattern = String::new();
                    let mut in_brackets = false;
                    for c in path.chars() {
                        match c {
                            '[' => (in_brackets, pattern) = (true, pattern + ".*"),
                            ']' => in_brackets = false,
                            _ if in_brackets => {}
                            c => pattern.push(c),
                        }
                    }
                    format!("if it is a thing's, declare it with keeps_things {{ \"{pattern}\" }} at the top of {script}; else ")
                }
                false => String::new(),
            };
            let key = match path.contains('[') {
                true => "state:SCRIPT:KEY".to_owned(),
                false => format!("state:{script}:{path}"),
            };
            format!(" A number a script keeps is compared as a number, and a thing added moves every thing made after it to another slot and number: {declare}keep such data on the things themselves (a part of each, found with each) rather than their numbers in state, or say the key the change moves ({key}).")
        }
        _ => String::new(),
    };
    let more = match rest.count() {
        0 => String::new(),
        1 => " (1 more value differs there)".to_owned(),
        more => format!(" ({more} more values differ there)"),
    };
    let (wrote, differs) = match &first {
        Differs::Field { entity, id, component, field, now, was } => {
            let wrote = again().and_then(|session| writer_in(session, step, id, component, field));
            let json = json!({"step": step, "entity": entity, "component": component, "field": field, "value": now, "was": was, "writer": wrote});
            (wrote, json)
        }
        _ => (
            None,
            json!({"step": step, "entity": null, "component": null, "field": null, "value": null, "was": null, "writer": null, "said": first.said()}),
        ),
    };
    let wrote = wrote.map(|who| format!("; last written by {who}")).unwrap_or_default();
    let line = format!(
        "at step {step} {}{more}{wrote}. It differs where the change did not say (it said: {}).{way_out}{by_slot}",
        first.said(),
        listed(said)
    );
    let mut differs = differs;
    differs["part"] = json!(match &first {
        Differs::Field { component, field, .. } => format!("{component}.{field}"),
        Differs::State { script, .. } => format!("state:{script}"),
        Differs::Only { part, .. } => part.clone(),
        Differs::Moved { .. } => "state".to_owned(),
        Differs::Hidden => "captures".to_owned(),
    });
    Ok((line, differs))
}

/// Whether a difference is of a thing with no name: one a sentence names by its id.
fn unnamed(differs: &Differs) -> bool {
    let id = |text: &str| {
        text.strip_prefix('e').and_then(|rest| rest.split_once('.')).is_some_and(|(slot, generation)| {
            !slot.is_empty()
                && slot.bytes().all(|byte| byte.is_ascii_digit())
                && !generation.is_empty()
                && generation.bytes().all(|byte| byte.is_ascii_digit())
        })
    };
    match differs {
        Differs::Field { entity, .. } => id(entity),
        Differs::Only { what, .. } => {
            let thing = thing_read(what).map(|(name, _)| name);
            thing.or_else(|| what.rsplit(" of ").next()).is_some_and(id)
        }
        _ => false,
    }
}

/// `change.test` over the protocol: [`held`] for the game served, with its answer as
/// `frost test --says --json` gives it, its line and its warnings; for folders,
/// [`crate::over::tested`]. Handed to `frost_remote` by `main`.
pub(crate) fn over_protocol(
    game: &Path,
    says: &[String],
    against: Option<&str>,
    folders: &frost_remote::Folders,
) -> Result<Value, (&'static str, String)> {
    let mut said = Vec::new();
    for part in says.iter().flat_map(|parts| parts.split(',')).filter(|part| !part.is_empty()) {
        said.push(Said::read(part).map_err(|problem| ("E0413", format!("E0413: {problem}.")))?);
    }
    if folders.any() {
        return crate::over::tested(game, &mut said, folders);
    }
    let held = held(game, &mut said, against.unwrap_or("HEAD")).map_err(|error| {
        let code = match &error {
            RunError::Game(remote) => remote.code(),
            _ => "E0523",
        };
        (code, error.to_string())
    })?;
    let mut answer = held.json;
    answer["game"] = json!(slashed(game));
    answer["line"] = json!(held.line);
    answer["warnings"] = json!(held.warned);
    Ok(answer)
}
