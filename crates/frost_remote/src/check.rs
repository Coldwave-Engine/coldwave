//! Checking a game: everything that loading it and playing its first second would
//! refuse, and everything it would warn of, as a list.
//!
//! A check runs what a load runs: each script's top level, and `on_scene` for the scene
//! the game starts in (only when nothing before it failed), in a game of its own that is
//! thrown away, under the scripts' usual budget. Then, when nothing failed, it plays that
//! game's first second ([`CHECK_STEPS`]) on its recording, or at rest where the
//! recording is not in the project file, and the first step that fails is one more
//! problem: a typo in `step` dies there, not in the first run. It opens no sound output
//! and writes no file.
//!
//! Nothing here decides what is wrong. The list is what the one loader (`game.rs`), the
//! key names (`play.rs`) and the script host's warnings say, gathered instead of stopped
//! at. So `frost check`, the protocol's `game.check` and a real load cannot disagree.
//!
//! What a check does not see: anything that fails only after the first second, or only
//! on input the recording does not give (a script that fails in `on_scene` for a scene
//! loaded later, a sprite a script gives an unloaded picture), and a second mistake in
//! one project file or one scene file, because each is read up to its first.

use std::path::{Path, PathBuf};

use crate::error::RemoteError;
use crate::game::{Game, Source};
use crate::play::binding;
use crate::session::Session;

/// One thing a check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// `false` for a warning: the game loads, and this is probably a mistake.
    pub error: bool,
    /// The stable code, like `E0404` or `W0308`.
    pub code: String,
    /// The file it is in, when it is in one.
    pub file: Option<PathBuf>,
    /// The 1-based line, when known.
    pub line: Option<usize>,
    /// What is wrong and what to do, as loading the game would say it, code included.
    pub message: String,
}

impl RemoteError {
    /// Whether the interface or the physics refused a scene: a name in it is then theirs to say.
    #[cfg(feature = "protocol")]
    pub(crate) fn of_a_subsystem(&self) -> bool {
        match self {
            #[cfg(feature = "ui")]
            RemoteError::Ui(_) => true,
            #[cfg(any(feature = "physics", feature = "physics3d"))]
            RemoteError::Physics(_) => true,
            _ => false,
        }
    }
}

impl Problem {
    /// The file as the project names it: its path from `folder`, the project file's
    /// folder, with `/` between its parts on every system. The protocol reports this.
    pub fn file_in(&self, folder: &Path) -> Option<String> {
        let file = self.file.as_deref()?;
        Some(frost_platform::slashed(file.strip_prefix(folder).unwrap_or(file)))
    }

    /// A problem for each error `error` is: one, or each error of one compile of a C#
    /// script with its libraries, at its own file and line.
    fn each(error: &RemoteError, folder: &Path) -> Vec<Self> {
        #[cfg(feature = "script")]
        if let RemoteError::Script(script) = error {
            let each = script.each().into_iter();
            return each.map(|one| Self::of(&RemoteError::Script(one.clone()), folder)).collect();
        }
        vec![Self::of(error, folder)]
    }

    fn of(error: &RemoteError, folder: &Path) -> Self {
        // Scripts are named as the project writes them; every other file by its path.
        let script = error.code().starts_with("E03")
            || matches!(error, RemoteError::NoScripts { .. } | RemoteError::NoCsharp { .. });
        let file = error.file().map(|file| if script { folder.join(file) } else { file.to_owned() });
        Self {
            error: true,
            code: error.code().to_owned(),
            file,
            line: error.line(),
            message: error.to_string(),
        }
    }
}

/// What a game's files declare, read without needing its scripts to load.
#[derive(Clone, Debug)]
pub struct Declared {
    /// Every component: the engine's, then the project's and the interface's.
    pub components: Vec<frost_core::Schema>,
    /// The libraries' paths, as the project wrote them: what a script names one by in
    /// `library(...)`, and where its file is from the project file's folder.
    pub libraries: Vec<String>,
    /// What the components and their fields are, in a sentence each, where anything says.
    pub about: crate::About,
    /// What the scripts and libraries that did not load said, one error each. Empty
    /// when all of them loaded.
    pub broken: Vec<String>,
}

impl Session {
    /// What the game at `path` on disk declares: its components and its libraries'
    /// names. It needs the project file and what the scene declares to be right, and
    /// not the scripts: one that does not load is listed in `broken` and the rest is
    /// still returned. For tools that describe a game while it is being written.
    pub fn declared(path: &Path) -> Result<Declared, RemoteError> {
        let (mut errors, game) = Game::problems(path, &Source::disk());
        let Some(game) = game else {
            return Err(errors.pop().expect("a game that was not built has an error"));
        };
        let world = &game.world;
        Ok(Declared {
            components: world.components().map(|component| world.schema(component).clone()).collect(),
            about: std::fs::read_to_string(path)
                .map_or_else(|_| crate::About::default(), |text| crate::About::of_project(&text)),
            libraries: game.libraries,
            broken: errors
                .iter()
                .filter(|error| error.code().starts_with("E03"))
                .map(RemoteError::to_string)
                .collect(),
        })
    }

    /// Whether `text` is a project file that has a `replay`: one `frost test` can hold
    /// to it. A bare scene, and a text that is not a project file at all, is not.
    pub fn replayed(text: &str) -> bool {
        crate::project::parse(text)
            .is_ok_and(|project| project.is_some_and(|project| project.replay.is_some()))
    }

    /// Checks the project file, or bare scene, at `path` on disk with everything it
    /// names, and plays its first second. Returns the problems, errors first, and the files
    /// that were read.
    pub fn check(path: &Path) -> (Vec<Problem>, Vec<PathBuf>) {
        check(path, &Source::disk())
    }

    /// Checks this session's game as its files are now. The running game is not
    /// touched: the files are loaded a second time, beside it.
    pub fn problems(&self) -> Vec<Problem> {
        check(self.path(), self.source()).0
    }
}

/// How many steps a check plays of a game that loads: one second.
pub const CHECK_STEPS: u64 = crate::Session::STEPS_PER_SECOND as u64;

/// Plays `game`'s first [`CHECK_STEPS`] on its recording, and returns the first step's
/// error with its step, when one fails.
fn played(game: &mut Game, folder: &Path) -> Option<Problem> {
    for step in 1..=CHECK_STEPS {
        // A step of a game thrown away: no profile keeps it.
        let done = game.step(true, frost_profile::Run::Aside);
        // What a player's game would only leave out is told here as what is wrong.
        if let Err(error) = done.and_then(|()| game.bones.whole(Path::new("the running game"))) {
            let mut problem = Problem::of(&error, folder);
            problem.message = format!(
                "{} (found by `frost check`, which plays the game's first second: it failed in step {step}.)",
                problem.message
            );
            return Some(problem);
        }
    }
    None
}

fn check(path: &Path, source: &Source) -> (Vec<Problem>, Vec<PathBuf>) {
    let folder = path.parent().unwrap_or(Path::new(""));
    let (errors, game) = Game::problems(path, source);
    let loaded = errors.is_empty();
    let mut problems: Vec<Problem> = errors.iter().flat_map(|error| Problem::each(error, folder)).collect();
    // A saved test is a test of a project file beside it.
    let named = source.read(path).ok().as_deref().and_then(crate::project::test_of);
    if let Some(of) = named {
        let text = source.read(&folder.join(&of)).ok();
        if text.as_deref().and_then(crate::project::outline).is_none() || of.contains("..") {
            let message = format!(
                "E0445: `test_of` names {of}, and no project file of that name is in this folder: a saved test is a test of a project file beside it (game.toml when the key is left out)."
            );
            problems.push(Problem {
                error: true,
                code: "E0445".into(),
                file: Some(path.to_owned()),
                line: None,
                message,
            });
        }
    }
    for problem in problems.iter_mut().filter(|problem| problem.code == "E0401") {
        let Some(at) = problem.file.as_deref().and_then(|missing| named_at(path, missing, source)) else {
            continue;
        };
        problem.message =
            problem.message.replacen(". Check the path", &format!(", named at {at}. Check the path"), 1);
    }
    let Some(mut game) = game else { return (problems, vec![path.to_owned()]) };
    // A clip or a face a thing plays that its model has not.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for message in game.painter.unknown_clips(&game.world) {
        let file = Some(path.to_owned());
        problems.push(Problem { error: false, code: "W0473".to_owned(), file, line: None, message });
    }
    // Faces that weigh more shapes together than are drawn.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for message in game.painter.crowded_faces(&game.world) {
        let file = Some(path.to_owned());
        problems.push(Problem { error: false, code: "W0475".to_owned(), file, line: None, message });
    }
    // A clip a thing plays that holds its end though it nearly ends where it began.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for message in game.painter.nearly_round(&game.world, game.animation.poses()) {
        let file = Some(path.to_owned());
        problems.push(Problem { error: false, code: "W0461".to_owned(), file, line: None, message });
    }
    // A picture whose floor is a large share of the view ring's budget.
    #[cfg(all(feature = "protocol", feature = "render"))]
    if let Some(message) = game.painter.arriving.floor_warning() {
        let file = Some(path.to_owned());
        problems.push(Problem { error: false, code: "W0465".to_owned(), file, line: None, message });
    }
    // A model's level of detail painted with other materials than the model.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for message in game.painter.level_warnings() {
        let file = Some(path.to_owned());
        problems.push(Problem { error: false, code: "W0462".to_owned(), file, line: None, message });
    }
    // A file called like a level of a model beside it, which nothing reads.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for (file, message) in game.painter.never_read(&game.files, source) {
        problems.push(Problem {
            error: false,
            code: "W0469".to_owned(),
            file: Some(file),
            line: None,
            message,
        });
    }
    // A model with no far pictures, or whose material does not draw them right, and a
    // material on a part no model has.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for message in game.painter.far_warnings().into_iter().chain(game.painter.worn_warnings()) {
        let (code, file) = (message.split(' ').next().unwrap_or_default().to_owned(), Some(path.to_owned()));
        problems.push(Problem { error: false, code, file, line: None, message });
    }
    // A normal map that is not drawn: of another size than its picture, or by an atlas.
    #[cfg(all(feature = "protocol", feature = "normals2d"))]
    for (file, message) in game.painter.normal_warnings(&game.images, folder, source) {
        let code = message.split(' ').next().unwrap_or_default().to_owned();
        problems.push(Problem { error: false, code, file: Some(file), line: None, message });
    }
    #[cfg(feature = "protocol")]
    let of_the_page = [
        crate::loading::page(path, &game.web.loader, source).err(),
        crate::page_script::files(path, game.web.script.as_ref(), source).err(),
    ];
    #[cfg(feature = "protocol")]
    for error in of_the_page.into_iter().flatten() {
        problems.push(Problem::of(&error, folder));
    }
    for bound in &game.keys {
        if let Err(error) = binding(path, bound) {
            problems.push(Problem::of(&error, folder));
        }
    }
    for (file, message) in std::mem::take(&mut game.strays) {
        let code = message.split(' ').next().unwrap_or_default().to_owned();
        problems.push(Problem { error: false, code, file: Some(file), line: None, message });
    }
    for message in game.scripts.warnings() {
        let code = message.split(' ').next().unwrap_or_default().to_owned();
        // A script's warning names the script right after its code.
        let named = |script: &&String| message[code.len()..].trim_start().starts_with(&format!("{script}: "));
        let script = game.script_names.iter().find(named);
        // And the line, when it says one right after the script: `W0314 main.cs: line 9: ...`.
        let line = script.and_then(|script| {
            let rest = message[code.len()..].trim_start()[script.len() + 2..].strip_prefix("line ")?;
            rest.split(':').next()?.parse().ok()
        });
        let file = script.map(|script| folder.join(script));
        problems.push(Problem { error: false, code, file, line, message });
    }
    // What a script keeps where no snapshot holds it.
    #[cfg(feature = "script")]
    for name in game.script_names.iter().chain(&game.libraries) {
        let file = folder.join(name);
        let Ok(text) = source.read(&file) else { continue };
        for write in frost_script::kept_writes(&text) {
            let (kept, line, declared) = (&write.name, write.line, write.declared);
            let what = match write.field {
                true => format!("a function writes into the table in `{kept}`"),
                false => format!("a function writes `{kept}`"),
            };
            let message = format!(
                "W0309 {name}: line {line}: {what}, a `local` declared outside the script's functions (line {declared}). A snapshot does not hold it: after `game.restore` or `game.try` it keeps the value from the future the game came back from, and `frost test --restore` fails the game. Move it into `state` (`state.{kept}`), which a snapshot holds, or, for a cache built from `state`, empty it in the script's `on_restore()`. See `frost reference state`."
            );
            let (file, line) = (Some(file.clone()), Some(line));
            problems.push(Problem { error: false, code: "W0309".to_owned(), file, line, message });
        }
    }
    #[cfg(all(feature = "protocol", feature = "render"))]
    for file in &game.files {
        if !file.extension().is_some_and(|ext| ext == "glb" || ext == "gltf") {
            continue;
        }
        let Ok(bytes) = source.read_bytes(file) else { continue };
        let near = file.parent().unwrap_or(Path::new(""));
        let beside = |other: &str| {
            source.read_bytes(&near.join(other)).map(|b| b.into_owned()).map_err(|e| e.to_string())
        };
        for loss in frost_assets::model_omissions(&bytes, &beside) {
            problems.push(Problem {
                error: false,
                code: "W0460".to_owned(),
                file: Some(file.clone()),
                line: None,
                message: format!("W0460 {}: {loss}.", frost_platform::slashed(file)),
            });
        }
    }
    // Shapes the device has no room for, or a level of detail's that are not its model's.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for (name, why) in game.painter.shapes_left() {
        let (file, message) = (Some(folder.join(name)), format!("W0460 {name}: {why}."));
        problems.push(Problem { error: false, code: "W0460".to_owned(), file, line: None, message });
    }
    // A model whose rig file gives it clips that move joints it has none for.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for file in &game.files {
        if !frost_assets::is_model(&file.to_string_lossy()) {
            continue;
        }
        let near = file.parent().unwrap_or(Path::new(""));
        let beside = |other: &str| {
            source.read_bytes(&near.join(other)).map(|b| b.into_owned()).map_err(|e| e.to_string())
        };
        let Ok(bytes) = source.read_bytes(file) else { continue };
        let name = frost_platform::slashed(file);
        if let Ok(Some(fitted)) =
            frost_assets::rig::fitted(&name, &bytes, &beside).map(|f| f.filter(|f| !f.lacks.is_empty()))
        {
            problems.push(Problem {
                error: false,
                code: "W0464".to_owned(),
                file: Some(near.join(&fitted.file)),
                line: None,
                message: format!("W0464 {name}: {}", roles_lacked(&fitted)),
            });
        }
    }
    // A picture inside a model that the web draws smaller than here.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for (file, message) in crate::cooking::over_the_web_cap(folder, &game.files) {
        problems.push(Problem {
            error: false,
            code: "W0455".to_owned(),
            file: Some(file),
            line: None,
            message,
        });
    }
    // A shader's function that asks for what WebGL2 has not.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for (file, line, message) in game.painter.drawing.not_in_webgl2() {
        let (code, file) = ("W0470".to_owned(), Some(folder.join(file)));
        problems.push(Problem { error: false, code, file, line: Some(line), message });
    }
    // A ground whose one mesh a phone or a browser may not have room for.
    #[cfg(all(feature = "protocol", feature = "render"))]
    for (file, message) in crate::cooking::grounds_over_the_cap(folder, &game.files) {
        problems.push(Problem {
            error: false,
            code: "W0459".to_owned(),
            file: Some(file),
            line: None,
            message,
        });
    }
    // A file a service made or a person brought with no licence named and no terms saved.
    #[cfg(feature = "protocol")]
    for sourced in crate::sources::sourced(folder, &game.files, source, &|_| false) {
        if sourced.unlicensed() {
            let file = Some(folder.join(&sourced.path));
            problems.push(Problem {
                error: false,
                code: "W1410".to_owned(),
                file,
                line: None,
                message: sourced.warning(),
            });
        }
    }
    // A note whose file was renamed or deleted without it: the game ignores it.
    #[cfg(feature = "protocol")]
    for (note, file) in crate::sources::orphans(&game.files, source) {
        let shown = |path: &Path| frost_platform::slashed(path.strip_prefix(folder).unwrap_or(path));
        let message = format!(
            "W1411 {}: a source note for {}, which is not there: renamed or deleted without its note. The game ignores the note. Rename it with its file, or delete it.",
            shown(&note),
            shown(&file)
        );
        problems.push(Problem {
            error: false,
            code: "W1411".to_owned(),
            file: Some(note),
            line: None,
            message,
        });
    }
    // A joint something that hangs from nothing holds, and only what wears it later may have.
    for message in crate::bones::loose(&game.world) {
        let file = Some(path.to_owned());
        problems.push(Problem { error: false, code: "W0474".to_owned(), file, line: None, message });
    }
    // What the physics found in the scene as loaded (a joint that holds nothing), and
    // says of the project's table on this machine (`threads`): each once.
    for message in game.physics.warnings() {
        let code = message.split(' ').next().unwrap_or_default().to_owned();
        problems.push(Problem { error: false, code, file: None, line: None, message });
    }
    // A sound a script names by a literal that the project does not list: found without
    // playing it, wherever in the game it would play (E0421 stops the run there).
    #[cfg(feature = "script")]
    let unlisted = unlisted_sounds(&game, folder, source);
    #[cfg(not(feature = "script"))]
    let unlisted: Vec<Problem> = Vec::new();
    let at = problems.iter().take_while(|problem| problem.error).count();
    problems.splice(at..at, unlisted.iter().cloned());
    // Only a game that loaded whole is played: the steps of one that did not would
    // only fail for what is already said.
    if loaded {
        // What winning is in this game, and the pilot that plays to it.
        #[cfg(feature = "protocol")]
        if let Err(error) = crate::playtest::checked(path, &game, source) {
            let at = problems.iter().take_while(|problem| problem.error).count();
            problems.insert(at, Problem::of(&error, folder));
        }
        // The same sound, already found in a script's text, is not said again.
        let said = |problem: &Problem| {
            let sound = problem.message.split('"').nth(1).unwrap_or_default();
            problem.code == "E0421" && unlisted.iter().any(|one| one.message.split('"').nth(1) == Some(sound))
        };
        if let Some(problem) = played(&mut game, folder).filter(|problem| !said(problem)) {
            let at = problems.iter().take_while(|problem| problem.error).count();
            problems.insert(at, problem);
        }
    }
    (problems, game.files)
}

/// Each `sound.play`, `sound.loop` and `music.play` of a Luau script whose sound is a
/// literal name the project does not list under `sounds`: E0421, at the call's line,
/// as playing it would say it. A name made as the script runs is not followed.
#[cfg(feature = "script")]
fn unlisted_sounds(game: &Game, folder: &Path, source: &Source) -> Vec<Problem> {
    let loaded = &game.sounds.names;
    let mut found = Vec::new();
    for name in game.script_names.iter().chain(&game.libraries).filter(|name| name.ends_with(".luau")) {
        let file = folder.join(name);
        let Ok(text) = source.read(&file) else { continue };
        for call in frost_script::syntax::files_named(&text) {
            let playing = matches!(call.how, "sound.play" | "sound.loop" | "music.play");
            let Some(sound) = call.name.filter(|sound| playing && !loaded.contains(sound)) else { continue };
            let error = RemoteError::NoSound { sound, loaded: loaded.clone() };
            let (file, line) = (Some(file.clone()), Some(call.line as usize));
            let message =
                format!("{error} (found in the script's text by `frost check`, without playing it.)");
            found.push(Problem { error: true, code: "E0421".to_owned(), file, line, message });
        }
    }
    found
}

/// Where the game names `missing`, a file it could not read, as `FILE:LINE` from the
/// project file's folder: the first line of the project file, or of a scene or script
/// beside it, that writes its path in quotes. `None` when none does.
fn named_at(project: &Path, missing: &Path, source: &Source) -> Option<String> {
    let folder = project.parent().unwrap_or(Path::new(""));
    let name = frost_platform::slashed(missing.strip_prefix(folder).ok()?);
    let mut files = vec![project.to_owned()];
    let mut beside: Vec<PathBuf> = crate::refs::listed(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| folder.join(entry.file_name()))
        .filter(|file| file.extension().is_some_and(|end| end == "toml" || end == "luau") && file != project)
        .collect();
    beside.sort();
    files.extend(beside);
    files.iter().find_map(|file| {
        let text = source.read(file).ok()?;
        let line = text.lines().position(|line| line.contains(&format!("\"{name}\"")))? + 1;
        Some(format!("{}:{line}", frost_platform::slashed(file.strip_prefix(folder).unwrap_or(file))))
    })
}

/// What `W0464` says of a model whose rig file gives it clips of joints it has none for:
/// which, what becomes of their moves, and the model's joints by role as they were guessed.
#[cfg(all(feature = "protocol", feature = "render"))]
pub fn roles_lacked(fitted: &frost_assets::rig::Fitted) -> String {
    format!(
        "its clips are those of {}, which move joints this model has none for: {}. Each is passed over (what hangs from it still moves as it does in the clip). If the model has such a joint, say which in {}, as `{} = \"JOINT\"`. Its joints by role, as guessed: {}.",
        fitted.library,
        fitted.lacks.join(", "),
        fitted.file,
        fitted.lacks[0].replace("_fingers", "_index"),
        fitted.roles.lines().collect::<Vec<_>>().join("; ")
    )
}
