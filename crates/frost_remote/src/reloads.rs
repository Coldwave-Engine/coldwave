//! What a session does with a file that changed while its game runs: a script's code is
//! swapped and the swap remembered with its times, a picture is shown as it is now, and
//! anything else starts the game again from its files.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::error::RemoteError;
use crate::session::Session;

/// How many script reloads the session remembers.
const RELOADS_KEPT: usize = 32;

/// One swap of a script's code, or one attempt at it.
#[derive(Clone, Debug, PartialEq)]
pub struct Reload {
    /// Reloads are numbered from 1 in the order they happened.
    pub number: u64,
    /// The script's name.
    pub script: String,
    /// The step count when the code was swapped.
    pub step: u64,
    /// Whether the new code was read from the script's file because the file changed
    /// (`true`), or was handed over by a command (`false`).
    pub from_file: bool,
    /// Why the new code was refused. The old code is still running then.
    pub error: Option<String>,
    /// Whether the reload waited for a step the debugger held stopped. Whoever asked
    /// for it was answered before it was made, and so was not told if it was refused.
    pub waited: bool,
    /// From the moment the session was told of the change to the end of the first step
    /// that ran the new code: the reload is in the game from then on, whether or not
    /// anything is drawn. `None` until that step, and for good when the code was refused.
    pub to_step: Option<Duration>,
    /// From the moment the session was told of the change to the first picture shown in
    /// the window after a step ran the new code. `None` until that picture is shown, which
    /// a window that is hidden, covered or minimised puts off until it is seen again, and
    /// for good when there is no window or the code was refused.
    pub to_screen: Option<Duration>,
    /// The same, measured from the file's modification time: from the save itself.
    pub save_to_screen: Option<Duration>,
    /// How long the C# compiler took, inside `to_step`, whether or not the code compiled.
    /// `None` for Luau, whose compile is a small part of its swap.
    pub compile: Option<Duration>,
    /// What a C# script's `[State]` struct did not keep as it was, a sentence a field:
    /// converted, started again or let go. Empty when it kept everything, and for Luau.
    pub state: Vec<String>,
    saved: Option<SystemTime>,
    noticed: Instant,
}

/// What a changed file did to the running game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Changed {
    /// The file is a script: its code was swapped, and the game went on. Holds the
    /// script's name.
    Reloaded(String),
    /// The file is a script, and the debugger holds a script stopped part way through a
    /// step: the code is swapped when that step is over. Holds the script's name.
    Waiting(String),
    /// The file is a picture: sprites show the new one from the next frame, and the game
    /// went on. Holds the picture's name.
    Redrawn(String),
    /// The file is what is drawn or heard (a material's or an effect's WGSL, a model or
    /// what it names beside itself, a sound, a project file that changes only its frame
    /// graph or what its tests say), taken in place: the game went on where it was, its
    /// world untouched. Holds the file's name from the project's folder.
    Swapped(String),
    /// The file is the project file or the scene: the game started again from its files.
    Restarted,
    /// The file is not one the game was loaded from. Nothing happened.
    Ignored,
}

/// How many files taken in the session remembers.
#[cfg(feature = "protocol")]
const TAKEN_KEPT: usize = 32;

/// A file the session took in by itself because it was saved: what `game.info`'s
/// `taken_in` lists.
#[derive(Clone, Debug, PartialEq)]
pub struct TakenIn {
    /// The file, from the project file's folder, with `/` between its parts.
    pub file: String,
    /// What it did: "reloaded" (a script's code swapped), "waiting" (swapped once the
    /// debugger's step is over), "redrawn" (a picture shown as it is now), "swapped"
    /// (what is only drawn or heard taken in place: [`Changed::Swapped`]), "restarted"
    /// (the game loaded again from its files), or "refused" (it does not load; the game
    /// runs on as it was).
    pub what: &'static str,
    /// The step the game was at once it was taken in.
    pub step: u64,
    /// How long taking it in took, in milliseconds.
    pub ms: f64,
    /// Why it was refused, with its code, file and line.
    pub error: Option<String>,
}

impl Changed {
    #[cfg(feature = "protocol")]
    fn word(&self) -> &'static str {
        match self {
            Changed::Reloaded(_) => "reloaded",
            Changed::Waiting(_) => "waiting",
            Changed::Redrawn(_) => "redrawn",
            Changed::Swapped(_) => "swapped",
            Changed::Restarted => "restarted",
            Changed::Ignored => "ignored",
        }
    }
}

impl Session {
    /// Takes in every file of the game saved since it was read, as `frost dev` takes in
    /// a save: a script's code is swapped and keeps its `state`, a picture is shown as it
    /// is now, anything else loads the game again (after which nothing more is to be
    /// taken in). A file that does not load is refused and noted as seen, so it is tried
    /// again only once it is saved again; the game runs on as it was. Each is remembered
    /// ([`Session::taken_in`]). Which files it looks at, and when an asset's save is seen,
    /// is `watching.rs`'s rule: a `stat` a text file when nothing changed, and a watcher on
    /// a thread of its own for the assets.
    #[cfg(feature = "protocol")]
    pub fn take_in(&mut self) -> Vec<(PathBuf, Result<Changed, RemoteError>)> {
        let files = self.saved();
        self.take_in_files(files)
    }

    /// Takes in each of `files`, which were saved since they were read, as [`Session::take_in`].
    #[cfg(feature = "protocol")]
    pub(crate) fn take_in_files(
        &mut self,
        files: Vec<PathBuf>,
    ) -> Vec<(PathBuf, Result<Changed, RemoteError>)> {
        let mut taken = Vec::new();
        for file in files {
            let saved =
                std::fs::metadata(&file).and_then(|file| file.modified()).unwrap_or(SystemTime::now());
            let (began, reads) = (Instant::now(), self.source.reads());
            let mut log = std::mem::take(&mut self.game.taken);
            let result = self.file_changed(&file, saved);
            if let (Err(_), Some(reads)) = (&result, reads) {
                self.source.put_reads(reads);
            }
            self.source.seen(&file);
            let restarted = matches!(result, Ok(Changed::Restarted));
            if let Ok(Changed::Reloaded(script)) = &result {
                // Once for each script: five saves are not five reloads to leave out.
                if !self.game.saved_code.contains(script) {
                    self.game.saved_code.push(script.clone());
                }
            }
            let folder = self.path.parent().unwrap_or(Path::new(""));
            if log.len() == TAKEN_KEPT {
                log.remove(0);
            }
            log.push(TakenIn {
                file: frost_platform::slashed(file.strip_prefix(folder).unwrap_or(&file)),
                what: result.as_ref().map_or("refused", Changed::word),
                step: self.steps(),
                ms: began.elapsed().as_secs_f64() * 1000.0,
                error: result.as_ref().err().map(ToString::to_string),
            });
            self.game.taken = log;
            taken.push((file, result));
            if restarted {
                break;
            }
        }
        taken
    }

    /// The latest files [`Session::take_in`] took in, oldest first: at most 32.
    pub fn taken_in(&self) -> &[TakenIn] {
        &self.game.taken
    }

    /// Swaps one script's code while the game runs. The world and the script's `state`
    /// are kept. If the new code does not load, the old code stays and the error returns.
    ///
    /// While the debugger holds a script stopped ([`Session::stopped`]) the swap waits
    /// until that step is over, and this returns `Ok`: [`Session::reloads`] says how it
    /// went.
    pub fn reload(&mut self, script: &str, source: &str) -> Result<(), RemoteError> {
        if self.defer(script, Some(source), None) {
            return Ok(());
        }
        let noticed = Instant::now();
        self.game.reloading(script, source);
        // The screens' new form (a page sent it, or a client), which they take keeping what
        // they kept.
        #[cfg(feature = "screens")]
        let result = match script == crate::SCREENS_SCRIPT {
            true => self.game.scripts.run_screens(source, &mut self.game.world),
            false => self.game.scripts.reload(script, source),
        };
        #[cfg(not(feature = "screens"))]
        let result = self.game.scripts.reload(script, source);
        self.game.strayed = true;
        self.written_down(script, source, &result);
        self.remember(script, (None, noticed), result)
    }

    /// The script that was loaded from `file`, when `file` is one of the game's scripts
    /// and not its project file or its scene.
    pub fn script_file(&self, file: &Path) -> Option<&str> {
        let scripts = self.game.scripts_at..self.game.scripts_at + self.game.script_names.len();
        let at = self.game.files[scripts].iter().position(|known| known == file)?;
        Some(&self.game.script_names[at])
    }

    /// Swaps in the code that is in a script's file now, because the file changed.
    /// `file` is one of [`Session::files`] and `saved` its modification time, from which
    /// the time from save to screen is measured. A file that is not a script of this
    /// game is ignored.
    pub fn reload_file(&mut self, file: &Path, saved: SystemTime) -> Result<(), RemoteError> {
        self.reload_noticed(file, saved, Instant::now())
    }

    /// The same, for a change noticed at `noticed`: its times are from then.
    fn reload_noticed(
        &mut self,
        file: &Path,
        saved: SystemTime,
        noticed: Instant,
    ) -> Result<(), RemoteError> {
        let Some(script) = self.script_file(file).map(str::to_owned) else { return Ok(()) };
        if self.defer(&script, None, Some((file, saved))) {
            return Ok(());
        }
        let result = self.source.read(file).and_then(|source| {
            self.game.reloading(&script, &source);
            let result = self.game.scripts.reload(&script, &source);
            self.written_down(&script, &source, &result);
            result
        });
        self.game.strayed = true;
        self.remember(&script, (Some(saved), noticed), result)
    }

    /// Writes a reload that took into the run, at the steps run so far: the recording
    /// `input.history` answers plays it again there (`reloaded.rs`).
    fn written_down(&mut self, script: &str, source: &str, result: &Result<(), RemoteError>) {
        if result.is_ok() {
            let at = self.steps();
            self.game.reloaded.history.push((at, script.to_owned(), source.to_owned()));
        }
    }

    /// Replaces the contents of one of the game's files, for a session made by
    /// [`Session::from_files`]; `file` is named as it was there. Nothing is loaded from
    /// it until [`Session::file_changed`] says so. A session loaded from disk reads the
    /// disk and ignores this.
    pub fn put_file(&mut self, file: &str, contents: impl Into<Vec<u8>>) {
        let path = self.path_of(file);
        self.source.put(&path, contents.into());
        #[cfg(feature = "protocol")]
        self.frames.drop_all();
    }

    /// The path a file of the game goes by in [`Session::files`], from its name relative
    /// to the project file's folder.
    pub fn path_of(&self, file: &str) -> PathBuf {
        match Path::new(file) == self.path {
            true => self.path.clone(),
            false => self.path.parent().unwrap_or(Path::new("")).join(file),
        }
    }

    /// Takes in a file that changed: a script's code is swapped in, keeping the world
    /// and the script's state; a picture is decoded again and shown from the next frame;
    /// the project file or the scene restarts the game from its files. `saved` is when the file was written, when that is known. On an error the
    /// game runs on as it was.
    pub fn file_changed(&mut self, file: &Path, saved: SystemTime) -> Result<Changed, RemoteError> {
        self.file_noticed(file, saved, Instant::now())
    }

    /// The same, for a change a watch noticed at `noticed`, a moment before (a C# script
    /// may have been compiled since: [`frost_platform::Watcher`]): a reload's times are
    /// from then, so its compile is inside them.
    pub fn file_noticed(
        &mut self,
        file: &Path,
        saved: SystemTime,
        noticed: Instant,
    ) -> Result<Changed, RemoteError> {
        // A screen (UI 2): compiled again, its changed nodes made again and its form swapped.
        #[cfg(all(feature = "tsx", feature = "protocol"))]
        if let Some(changed) = self.screen_changed(file) {
            return changed;
        }
        if let Some(script) = self.script_file(file).map(str::to_owned) {
            let waits = self.stopped();
            // Code a command handed over, saved after: it runs already (`held.rs`).
            #[cfg(feature = "protocol")]
            if !waits && self.source.read(file).is_ok_and(|source| self.runs(&script, &source)) {
                return Ok(Changed::Swapped(script));
            }
            let changed = if waits { Changed::Waiting(script) } else { Changed::Reloaded(script) };
            return self.reload_noticed(file, saved, noticed).map(|()| changed);
        }
        if !self.game.files.iter().any(|known| known == file) {
            return Ok(Changed::Ignored);
        }
        // A picture is known by its file, not by where it sits among the game's files:
        // models and shaders are read after the pictures. An atlas's file is the one it
        // was read from, or the one an export cooked (NAME.vatl); it is loaded again the
        // way it was first.
        let ours =
            |name: &String| self.path_of(name) == file || self.path_of(&format!("{name}.vatl")) == file;
        // And a picture's normal map (2D normal maps), taken in with its picture.
        #[cfg(feature = "normals2d")]
        let ours = |name: &String| {
            ours(name)
                || crate::parts::lit2d::normal_name(name).is_some_and(|normal| self.path_of(&normal) == file)
        };
        if let Some(name) = self.game.images.iter().find(|name| ours(name)).cloned() {
            let folder = self.path.parent().unwrap_or(Path::new("")).to_owned();
            #[cfg(all(feature = "protocol", feature = "render"))]
            let tags =
                |painter: &crate::parts::Painter| painter.tags.iter().find(|(of, _)| *of == name).cloned();
            #[cfg(all(feature = "protocol", feature = "render"))]
            let before = tags(&self.game.painter);
            let (_, loaded) =
                self.game.painter.picture_from(&name, &folder, &self.source, &mut Default::default());
            // An Aseprite file whose tags changed changes the game's clips, which are the
            // world's: the game starts again, as for a changed `[clips]`.
            #[cfg(all(feature = "protocol", feature = "render"))]
            if loaded.is_ok() && tags(&self.game.painter) != before {
                return self.reset().map(|()| Changed::Restarted);
            }
            #[cfg(feature = "normals2d")]
            self.game.painter.normal_of(&name, &folder, &self.source);
            return loaded.map(|()| Changed::Redrawn(name));
        }
        if let Some(swapped) = self.swap(file) {
            return swapped;
        }
        // A value a client set in the game and wrote into the scene too (`held.rs`).
        #[cfg(feature = "protocol")]
        if let Some(held) = self.held_scene(file) {
            return held;
        }
        self.reset().map(|()| Changed::Restarted)
    }

    /// Takes `file` in without loading the game again, when it is only what is drawn or
    /// heard ([`Changed::Swapped`]). `None` when it is not, or would change the world.
    fn swap(&mut self, file: &Path) -> Option<Result<Changed, RemoteError>> {
        let folder = self.folder().to_owned();
        let name = frost_platform::slashed(file.strip_prefix(&folder).unwrap_or(file));
        let swapped = |done: Result<(), RemoteError>| Some(done.map(|()| Changed::Swapped(name.clone())));
        if let Some(at) = self.game.sounds.names.iter().position(|sound| folder.join(sound) == file) {
            let wav = match self.source.read_bytes(file) {
                Ok(wav) => wav.into_owned(),
                Err(error) => return Some(Err(error)),
            };
            let done = self.game.sounds.swap(at, file, &wav)?;
            if done.is_ok() {
                self.sound_swapped(at);
            }
            return swapped(done);
        }
        if file == self.path {
            return self.swap_project().map(|done| done.map(|()| Changed::Swapped(name.clone())));
        }
        let read = (self.path.as_path(), folder.as_path(), &self.source);
        if let Some(done) = self.game.painter.swap_stage(file, read) {
            return swapped(done);
        }
        #[cfg(feature = "render")]
        if let Some(done) = self.game.painter.picture_here(file, &self.source) {
            return swapped(done);
        }
        #[cfg(feature = "render")]
        if let Some(done) = self.game.painter.level_here(file, read) {
            return swapped(done);
        }
        swapped(self.game.painter.swap_model(file, &folder, &self.source)?)
    }

    /// Takes in a saved project file that differs from the one read only in what is
    /// drawn (its frame graph: `[render]`, `bloom`, `ao`; the `background`) or in what
    /// its tests say (`replay`, its checkpoints, `shots`: what `frost test --write`
    /// writes; `[playtest]`). `None` for any other change, which loads the game again.
    fn swap_project(&mut self) -> Option<Result<(), RemoteError>> {
        let old = self.game.read_as.as_deref()?.clone();
        let text = match self.source.read(&self.path) {
            Ok(text) => text,
            Err(error) => return Some(Err(error)),
        };
        let new = match crate::project::parse(&text) {
            Ok(new) => new?,
            Err(error) => return Some(Err(RemoteError::Project { path: self.path.clone(), error })),
        };
        let bare = |project: &crate::project::Project| {
            let mut project = project.clone();
            (project.render, project.bloom, project.ao, project.replay) = (None, None, None, None);
            project.taa = None;
            #[cfg(feature = "protocol")]
            {
                project.playtest = None;
            }
            (project.shots, project.background) = (Vec::new(), 0);
            project.display = frost_core::Display::default();
            // A number the running game was set to (`tuning.set`) and has written here too.
            for (entry, (held, value)) in project.tuning.iter_mut().zip(self.game.tuning.values()) {
                if entry.name == held.name && entry.value == value && self.game.tuning.was_set(&entry.name) {
                    entry.value = held.value;
                }
            }
            project
        };
        if bare(&old) != bare(&new) {
            return None;
        }
        if (&old.render, old.bloom, old.ao, old.taa) != (&new.render, new.bloom, new.ao, new.taa) {
            let mut files = Vec::new();
            let folder = self.folder().to_owned();
            let read = (self.path.as_path(), folder.as_path(), &self.source);
            // In the tier the game is drawn in, which a save of the graph does not change.
            let drawn = new.tiered(self.game.display.tier);
            if let Err(error) = self.game.painter.swap_graph(&self.game.world, &drawn, read, &mut files) {
                return Some(Err(error));
            }
            for file in files {
                if !self.game.files.contains(&file) {
                    self.game.files.push(file);
                }
            }
        }
        // What the project file asks of the display, where the save changed it.
        if old.display != new.display {
            self.game.show(frost_core::Display { tier: self.game.display.tier, ..new.display });
        }
        self.game.painter.paint_behind(new.background);
        #[cfg(feature = "protocol")]
        {
            self.game.background = new.background;
        }
        self.game.tuning.written(&new.tuning);
        (self.game.replay, self.game.shots) = (new.replay.clone(), new.shots.clone());
        self.game.read_as = Some(Box::new(new));
        Some(Ok(()))
    }

    /// A step has run: reloaded code has run now, whether or not it then failed.
    pub(crate) fn reloads_stepped(&mut self) {
        let waiting = |reload: &&mut Reload| reload.error.is_none() && reload.to_step.is_none();
        for reload in self.reloads.iter_mut().filter(waiting) {
            reload.to_step = Some(reload.noticed.elapsed());
        }
    }

    /// A picture was shown in the window: it is the first of whatever a step has run.
    pub(crate) fn reloads_shown(&mut self) {
        let waiting = |reload: &&mut Reload| reload.to_step.is_some() && reload.to_screen.is_none();
        for reload in self.reloads.iter_mut().filter(waiting) {
            reload.to_screen = Some(reload.noticed.elapsed());
            reload.save_to_screen = reload.saved.and_then(|saved| saved.elapsed().ok());
        }
    }

    /// Keeps a reload made of `script`, saved at `saved` (none: handed over by a command)
    /// and taken in from `noticed`, before its compile, so that its times hold the compile.
    fn remember(
        &mut self,
        script: &str,
        (saved, noticed): (Option<SystemTime>, Instant),
        result: Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        self.reloads_made += 1;
        // Other code: the recording comes to other worlds, and a snapshot from before
        // is put back into it.
        #[cfg(feature = "protocol")]
        self.frames.drop_all();
        if result.is_ok() {
            match self.game.code.iter_mut().find(|(known, _)| known == script) {
                Some((_, times)) => *times += 1,
                None => self.game.code.push((script.to_owned(), 1)),
            }
        }
        if self.reloads.len() == RELOADS_KEPT {
            self.reloads.remove(0);
        }
        self.reloads.push(Reload {
            number: self.reloads_made,
            script: script.to_owned(),
            step: self.steps(),
            from_file: saved.is_some(),
            error: result.as_ref().err().map(ToString::to_string),
            waited: false,
            to_step: None,
            to_screen: None,
            save_to_screen: None,
            compile: self.game.scripts.compile_took(script),
            state: match result.is_ok() {
                true => self.game.scripts.reshaped(script),
                false => Vec::new(),
            },
            saved,
            noticed,
        });
        result
    }

    /// Marks the reloads made after reload `number` as ones that waited.
    #[cfg(feature = "debug")]
    pub(crate) fn waited_since(&mut self, number: u64) {
        self.reloads
            .iter_mut()
            .filter(|reload| reload.number > number)
            .for_each(|reload| reload.waited = true);
    }

    /// How many reloads were made so far: the number of the latest.
    #[cfg(feature = "debug")]
    pub(crate) fn reloads_made(&self) -> u64 {
        self.reloads_made
    }

    /// The latest script reloads, oldest first: at most 32 of them.
    pub fn reloads(&self) -> &[Reload] {
        &self.reloads
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use frost_core::{Entity, Value};

    fn fixture() -> Session {
        Session::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/game.toml")).unwrap()
    }

    fn player(game: &Session) -> Entity {
        let player = game.world().component("Player").unwrap();
        game.world().entities(player).next().expect("the scene has a player")
    }

    fn number(game: &Session, entity: Entity, component: &str, field: &str) -> f32 {
        match game.world().get(entity, game.world().component(component).unwrap(), field) {
            Ok(Value::F32(value)) => value,
            other => panic!("{component}.{field} is not a number: {other:?}"),
        }
    }

    fn notes(game: &Session) -> usize {
        game.world().len(game.world().component("Note").unwrap())
    }

    #[test]
    fn the_checksum_is_worked_out_only_once_a_script_names_it() {
        let mut game = fixture();
        assert!(!game.game.scripts.reads_checksum);
        for _ in 0..3 {
            game.step_recorded().unwrap();
            assert_eq!(game.game.completed_checksum, None);
        }
        // A comment that names it is not a read.
        game.reload("demo.luau", "-- the checksum\nfunction step(dt) end").unwrap();
        assert_eq!(game.game.completed_checksum, None);
        let sum = game.checksum();
        game.reload("demo.luau", "function step(dt) print(world.checksum()) end").unwrap();
        assert_eq!(game.game.completed_checksum, Some(sum), "the last step's, at once");
        game.step_recorded().unwrap();
        assert_eq!(game.game.completed_checksum, Some(game.checksum()));
    }

    #[test]
    fn a_reload_changes_the_rules_mid_run_and_keeps_the_world_and_the_score() {
        let mut game = fixture();
        let player = player(&game);
        let source =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d/demo.luau"))
                .unwrap();
        let higher = source.replace("jump_speed = 620", "jump_speed = 900");
        assert_ne!(higher, source, "the tunable is where the test expects it");

        for _ in 0..149 {
            game.step_recorded().unwrap();
        }
        let (before, notes_before) = (game.world().checksum(), notes(&game));
        assert_eq!(game.script_named_like(Path::new("/somewhere/else/demo.luau")), Some("demo.luau"));
        game.reload("demo.luau", &higher).unwrap();
        assert_eq!(game.world().checksum(), before, "a reload does not touch the world");

        let mut highest: f32 = 0.0;
        let mut scores = Vec::new();
        for _ in 149..360 {
            game.step_recorded().unwrap();
            highest = highest.max(number(&game, player, "Transform", "y"));
            scores.extend(game.world().events().iter().map(|event| event.value.clone()));
        }
        // From the platform the centre peaks near 300 at a jump speed of 620, and near 415 at 900.
        assert!((405.0..425.0).contains(&highest), "the jump after the reload is higher: {highest}");
        assert_eq!(notes_before, 2, "three notes were collected before the reload");
        assert_eq!(scores.first(), Some(&Some(Value::F32(4.0))), "the score carried on from 3");
    }

    #[test]
    fn a_changed_script_file_is_reloaded_from_disk_and_remembered() {
        let folder =
            frost_platform::test_folder().join(format!("frost_remote_reload_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for file in ["game.toml", "demo.toml", "demo.luau"] {
            fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d").join(file),
                folder.join(file),
            )
            .unwrap();
        }
        let mut game = Session::load(&folder.join("game.toml")).unwrap();
        let script = folder.join("demo.luau");
        let (before, saved) = (game.checksum(), SystemTime::now());

        // A file that is not a script of the game is not reloaded and not remembered.
        game.reload_file(&folder.join("demo.toml"), saved).unwrap();
        assert!(game.reloads().is_empty());

        fs::write(&script, "function step(dt) set(each(\"Player\")[1], \"Transform\", \"x\", 7) end")
            .unwrap();
        game.reload_file(&script, saved).unwrap();
        assert_eq!(game.checksum(), before, "a reload does not touch the world");
        assert_eq!(game.reloads()[0].to_step, None, "no step has run the new code yet");
        game.step().unwrap();
        let ran = game.reloads()[0].to_step.expect("the step ran it: the reload is done, window or not");
        assert_eq!(
            number(&game, player(&game), "Transform", "x"),
            7.0,
            "the code on disk is the code that ran"
        );

        fs::write(&script, "function step(").unwrap();
        let error = game.reload_file(&script, saved).unwrap_err();
        assert_eq!(error.code(), "E0301");
        fs::remove_file(&script).unwrap();
        assert_eq!(
            game.reload_file(&script, saved).unwrap_err().code(),
            "E0401",
            "a file that cannot be read"
        );
        game.step().unwrap();
        assert_eq!(number(&game, player(&game), "Transform", "x"), 7.0, "the last good code still runs");

        let log: Vec<_> =
            game.reloads().iter().map(|r| (r.number, r.from_file, r.step, r.error.is_some())).collect();
        assert_eq!(log, [(1, true, 0, false), (2, true, 1, true), (3, true, 1, true)]);
        assert!(game.reloads().iter().all(|reload| reload.to_screen.is_none()), "there is no window");
        assert_eq!(game.reloads()[0].to_step, Some(ran), "the time is taken once, by the first step");
        let done: Vec<_> = game.reloads().iter().map(|reload| reload.to_step.is_some()).collect();
        assert_eq!(done, [true, false, false], "code that was refused never runs");
        assert_eq!(game.present(960, 540), Ok(false), "and so nothing to present into");
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_changed_text_reloads_a_script_or_restarts_the_game() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
        let text = |name: &str| (name.to_owned(), fs::read_to_string(folder.join(name)).unwrap());
        let mut game =
            Session::from_files(Path::new("game.toml"), ["game.toml", "demo.toml", "demo.luau"].map(text))
                .unwrap();
        let now = SystemTime::now();
        for _ in 0..30 {
            game.step().unwrap();
        }

        game.put_file("demo.luau", "function step(dt) set(each(\"Player\")[1], \"Transform\", \"x\", 7) end");
        assert_eq!(game.steps(), 30, "putting a text loads nothing");
        assert_eq!(game.file_changed(Path::new("demo.luau"), now), Ok(Changed::Reloaded("demo.luau".into())));
        game.step().unwrap();
        assert_eq!((game.steps(), number(&game, player(&game), "Transform", "x")), (31, 7.0));

        game.put_file("demo.luau", "function step(");
        assert_eq!(game.file_changed(Path::new("demo.luau"), now).unwrap_err().code(), "E0301");

        // The broken text is what a restart would load, so a scene with a thing added
        // cannot restart yet.
        let added = format!("{}\n[added]\nTransform = {{ x = 1, y = 1 }}\n", text("demo.toml").1);
        game.put_file("demo.toml", added);
        assert_eq!(game.file_changed(Path::new("demo.toml"), now).unwrap_err().code(), "E0301");
        game.put_file("demo.luau", text("demo.luau").1);
        assert_eq!(game.file_changed(Path::new("demo.luau"), now), Ok(Changed::Reloaded("demo.luau".into())));
        game.step().unwrap();
        // A value changed by hand is written into the game, which goes on from its step.
        let scene = text("demo.toml")
            .1
            .replace("Transform = { x = 120, y = 118 }", "Transform = { x = 400, y = 118 }");
        game.put_file("demo.toml", scene);
        assert_eq!(game.file_changed(Path::new("demo.toml"), now), Ok(Changed::Swapped("demo.toml".into())));
        assert_eq!((game.steps(), number(&game, player(&game), "Transform", "x")), (32, 400.0));
        assert_eq!(game.file_changed(Path::new("other.toml"), now), Ok(Changed::Ignored));

        game.put_file("demo.toml", "[a]\nNope = {}\n");
        assert_eq!(game.file_changed(Path::new("demo.toml"), now).unwrap_err().code(), "E0103");
        assert_eq!(number(&game, player(&game), "Transform", "x"), 400.0, "the game runs on as it was");
    }
}
