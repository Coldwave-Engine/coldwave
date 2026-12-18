//! `change.test`: the test of a change, `frost test --says`, asked over the protocol and
//! MCP. The test plays the game's files beside the same game at a commit, which needs
//! git and the command line's own code: the program that serves the game hands it over
//! ([`serve_change_test`]), and a program that does not (a browser's) refuses (`E0452`).
//!
//! Or it plays a folder of changed files over the served game's beside the served game
//! (`folder`), each on top of the folders `with` names, or the served game's files beside
//! another folder that is the game unchanged (`before`): no repository, nothing written.
//! What cannot be such a folder is refused in words (`E0472`).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

use frost_platform::slashed;
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// The folders a test of a change plays, when it is not against a commit: each as the
/// client named it.
#[derive(Debug, Default)]
pub struct Folders {
    /// The changed files, over the game's (or over `before`).
    pub folder: Option<PathBuf>,
    /// Changes both sides have, the first lowest: each on top of the ones before it.
    pub with: Vec<PathBuf>,
    /// The game unchanged, whole, in a folder of its own: the served game's files are
    /// then the changed side, under `folder` when one is given too.
    pub before: Option<PathBuf>,
    /// Files `folder` or a folder of `with` takes away, each that folder joined to the
    /// file's path from the project file's folder: a file a copy took away
    /// (`change.test {copy}`), read from no folder below it.
    pub gone: Vec<PathBuf>,
    /// The change played alone (a project file, the change's whole game as it was made)
    /// and the parts it and a change under it both said, each `PART[@STEP]`: a landing's
    /// third world (`copy.land`), where each must be what it is alone.
    pub alone: Option<(PathBuf, Vec<String>)>,
    /// The parts other copies' landings said and landed, each with the step it first
    /// differed at and the landing as a sentence names it (`landing 1 (the copy "lamp")`):
    /// a part the change says covers no value of one of these from its step on, unless the
    /// change says it writes over it (`PART@STEP!`).
    pub landed: Vec<(String, u64, String)>,
    /// Whether a change that passes is written into `folder` as accepted: its project
    /// file with the recorded run it now comes to, and each shot it changed as said
    /// (`copy.land`).
    pub accept: bool,
}

impl Folders {
    /// Whether the test is of folders, not against a commit.
    pub fn any(&self) -> bool {
        self.folder.is_some() || self.before.is_some()
    }
}

/// The test of a change: the game's project file, the parts said (each `PART[@STEP]`),
/// the commit to hold it against (`None`: HEAD), and the folders to play instead of a
/// commit. Its answer is `frost test --says --json`'s for the one game, or its refusal's
/// code and sentence.
pub type ChangeTest = fn(&Path, &[String], Option<&str>, &Folders) -> Result<Value, (&'static str, String)>;

static TEST: OnceLock<ChangeTest> = OnceLock::new();

/// Gives the protocol's `change.test` the test to run: the command line's, set once by
/// the program that serves games.
pub fn serve_change_test(test: ChangeTest) {
    let _ = TEST.set(test);
}

/// `change.test`.
pub(crate) fn change_test(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let started = Instant::now();
    let says: Vec<String> = args
        .get("says")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let mut copies = Vec::new();
    let folders = folders(session, args, &mut copies)?;
    if says.is_empty() && !folders.any() {
        return Err(RemoteError::BadParams {
            command: "change.test".into(),
            problem: "\"says\" names no part: list what the change changes, as world.checksum names parts, each from its step if not from the first: [\"Transform.x@362\", \"state:ball.luau\"].".into(),
        });
    }
    let against = Some(args.text("against")).filter(|against| !against.is_empty());
    // A copy's changes alone are tested as its landing tests them (accepted into its
    // staged folder, its saved tests too), so a landing of the same change reuses this.
    let mut folders = folders;
    let proof = match (copies.as_slice(), args.get("folder").is_none() && folders.with.is_empty()) {
        ([(_, copy, _)], true) if folders.folder.is_some() => {
            folders.accept = true;
            crate::copies::proved::proof_key(session, copy, &says, &folders.landed)
                .map(|key| (copy.clone(), key))
        }
        _ => None,
    };
    let mut answer = tested(session, &says, against, &folders, &copies)?;
    if let Some((copy, key)) = &proof {
        crate::copies::proved::proved(session, copy, *key, &answer);
    }
    if folders.any() {
        answer["ms"] = json!(started.elapsed().as_secs_f64() * 1000.0);
    }
    // A copy behind a landing on a file it changed is told so first: its own files do not
    // have what landed, so the test reads that as taken away.
    let copy = copies.first().filter(|_| args.get("folder").is_none() && folders.folder.is_some());
    if let Some((line, behind)) = copy.and_then(|(_, copy, _)| crate::copies::behind_on(session, copy)) {
        match answer["passes"] == json!(true) {
            true => {
                let head = line.split(" What the test found").next().unwrap_or_default();
                let warned = format!("{head} It passes all the same: a landing merges the two.");
                match answer["warnings"].as_array_mut() {
                    Some(warnings) => warnings.push(json!(warned)),
                    None => answer["warnings"] = json!([warned]),
                }
            }
            false => answer["line"] = json!(format!("{line}{}", answer["line"].as_str().unwrap_or_default())),
        }
        answer["behind"] = behind;
    }
    if let Some((_, copy, _)) =
        copies.first().filter(|_| args.get("folder").is_none() && folders.folder.is_some())
    {
        crate::copies::remember(session, copy, &says, &answer);
    }
    Ok(answer)
}

/// The test of a change, as asked: its answer, with each folder that holds a copy's
/// changes (`copies`: the folder, the copy's name, its hand's who) named by its copy, and
/// for folders, the landing the game is on.
pub(crate) fn tested(
    session: &Session,
    says: &[String],
    against: Option<&str>,
    folders: &Folders,
    copies: &[(PathBuf, String, Option<String>)],
) -> Result<Value, RemoteError> {
    let test = TEST.get().ok_or(RemoteError::NoChangeTest)?;
    let mut answer = test(session.path(), says, against, folders)
        .map_err(|(code, message)| RemoteError::Tool { code, message })?;
    if folders.any() {
        answer["on"]["landing"] = json!(crate::copies::landing(session));
    }
    // A copy's changes were played from a folder of their own: the answer names the copy.
    let copy_of =
        |folder: &Value| copies.iter().find(|(staged, ..)| folder.as_str() == Some(&slashed(staged)));
    for hand in answer["hands"].as_array_mut().into_iter().flatten() {
        if let Some((_, copy, who)) = copy_of(&hand["folder"]) {
            *hand = json!({"copy": copy, "who": who, "lines": hand["lines"].take()});
        }
    }
    for alone in answer
        .get_mut("differs")
        .and_then(|differs| differs.get_mut("comparison"))
        .and_then(|comparison| comparison.get_mut("alone"))
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some((_, copy, who)) = copy_of(&alone["folder"]) {
            alone.as_object_mut().unwrap().remove("folder");
            alone["copy"] = json!(copy);
            alone["who"] = json!(who);
        }
    }
    for with in answer["on"]["with"].as_array_mut().into_iter().flatten() {
        if let Some((_, copy, _)) = copy_of(with) {
            *with = json!(copy);
        }
    }
    Ok(answer)
}

/// The folders asked for, each one checked: refused (`E0472`) when it is no folder, when
/// `before` is not a whole game, and when they are asked with a commit or of a game that
/// was handed to the program.
///
/// A copy (`copy`, or `{copy}` in `with`) is played as the folder of its changes alone
/// (`copies::changes`), each kept in `copies` with the copy's name and its hand's who; a
/// hand in a copy that names neither a copy nor a folder tests its own.
fn folders(
    session: &mut Session,
    args: &Args,
    copies: &mut Vec<(PathBuf, String, Option<String>)>,
) -> Result<Folders, RemoteError> {
    let refuse = |message: String| RemoteError::Tool { code: "E0472", message: format!("E0472: {message}") };
    let named = |value: &Value, what: &str| -> Result<PathBuf, RemoteError> {
        let Some(name) = value.get("folder").and_then(Value::as_str).filter(|name| !name.is_empty()) else {
            return Err(refuse(format!(
                "{what} is {value}: it is {{\"folder\": PATH}}, a folder of the game's files"
            )));
        };
        let path = PathBuf::from(name);
        match path.is_dir() {
            true => Ok(path),
            false => Err(refuse(format!(
                "{what} `{name}` is no folder: give the path of a folder of the game's files, from where the engine was started or whole"
            ))),
        }
    };
    let mut folders = Folders::default();
    let given = |key: &str| args.get(key).is_some_and(|given| !given.is_null());
    if given("copy") && (given("folder") || given("before")) {
        return Err(refuse(
            "\"copy\" is the change, and so is \"folder\" (or \"before\" the game unchanged): give one of them".into(),
        ));
    }
    let copy = match given("folder") || given("before") {
        true => None,
        false => crate::copies::tested(session, args)?,
    };
    if let Some(copy) = copy {
        let (staged, who, gone) = crate::copies::changes(session, &copy)?;
        folders.folder = Some(staged.clone());
        folders.gone.extend(gone);
        folders.landed = crate::copies::landed_parts(session, &copy);
        copies.push((staged, copy, who));
    }
    if let Some(folder) = args.get("folder").filter(|folder| !folder.is_null()) {
        folders.folder = Some(named(&json!({"folder": folder}), "\"folder\"")?);
    }
    if let Some(before) = args.get("before").filter(|before| !before.is_null()) {
        let before = named(before, "\"before\"")?;
        let project = session.path().file_name().unwrap_or_default();
        if !before.join(project).is_file() {
            return Err(refuse(format!(
                "\"before\" `{}` has no {}: it is the game unchanged, every file of it, with the project file the game is served from",
                slashed(&before),
                slashed(Path::new(project))
            )));
        }
        folders.before = Some(before);
    }
    for (at, with) in args.get("with").and_then(Value::as_array).into_iter().flatten().enumerate() {
        match with.get("copy").and_then(Value::as_str) {
            Some(copy) => {
                let (staged, who, gone) = crate::copies::changes(session, copy)?;
                folders.with.push(staged.clone());
                folders.gone.extend(gone);
                copies.push((staged, copy.to_owned(), who));
            }
            None => folders.with.push(named(with, &format!("\"with\"[{at}]"))?),
        }
    }
    if !folders.any() {
        if !folders.with.is_empty() {
            return Err(refuse(
                "\"with\" names changes both sides have, under the change: give the change as \"folder\" (or the game unchanged as \"before\")".into(),
            ));
        }
        return Ok(folders);
    }
    if !args.text("against").is_empty() {
        return Err(refuse(
            "\"against\" is a commit, and a test of folders has none: leave it out, or leave out \"folder\" and \"before\" to test the game's files against a commit".into(),
        ));
    }
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        return Err(refuse(
            "the game served was handed to the program, not read from a folder: there are no files for a folder to change".into(),
        ));
    }
    Ok(folders)
}
