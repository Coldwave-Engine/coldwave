//! A game's screens (UI 2, docs/guide/guides/ui2.md): a scene that includes `ui/NAME.tsx`
//! starts with the nodes the compiler made of it, `.frost/ui/NAME.toml`, and the engine
//! runs their logic, `.frost/ui/screens.form` (`frost_ui::screens`), after the game's
//! scripts, in a game in any language. This is what a player of such a game has; the
//! compiler is the tools' (`tsx/`, [`compile`]).

use std::path::{Path, PathBuf};

#[cfg(feature = "tsx")]
use crate::error::RemoteError;
use crate::project::{KeyBinding, Project};
use crate::source::Source;

/// Where the compiler writes, from the project file's folder.
pub(crate) const FOLDER: &str = ".frost/ui";

/// The screens' logic in the engine's own form (`frost_ui::screens`).
pub(crate) const FORM: &str = ".frost/ui/screens.form";

/// The screens' name among the game's scripts, under which they keep their state in the
/// world ([`crate::SCREENS_SCRIPT`]).
pub(crate) const SCRIPT: &str = crate::SCREENS_SCRIPT;

/// Where an export keeps what the compiler made: `.frost/` is a hidden folder, which a web
/// host need not serve.
pub(crate) const EXPORTED: &str = "screens";

/// The file of an export that holds the compiled `path` (under `.frost/ui/`), if it is one.
pub(crate) fn exported(path: &Path) -> Option<PathBuf> {
    let text = path.to_str()?;
    let at = text.find(FOLDER)?;
    Some(PathBuf::from(format!("{}{EXPORTED}{}", &text[..at], &text[at + FOLDER.len()..])))
}

/// The scene part a scene's `include` of a screen reads: `ui/menu.tsx` is
/// `.frost/ui/menu.toml`. Any other include is itself.
pub(crate) fn part(name: &str) -> String {
    match name.strip_suffix(".tsx") {
        Some(stem) => format!("{FOLDER}/{}.toml", stem.rsplit('/').next().unwrap_or(stem)),
        None => name.to_owned(),
    }
}

/// The screens the game's scenes include, in the order they are first named.
pub(crate) fn of(project: &Project, folder: &Path, source: &Source) -> Vec<String> {
    let mut screens = Vec::new();
    for scene in std::iter::once(&project.scene).chain(&project.scenes) {
        let Ok(text) = source.read(&folder.join(scene)) else { continue };
        for name in frost_scene::includes(&text).unwrap_or_default() {
            if name.ends_with(".tsx") && !screens.contains(&name) {
                screens.push(name);
            }
        }
    }
    screens
}

/// What a game with screens has besides its own: the screens' script, last, and the
/// actions that drive the focus where the project names none (`ui_x`, `ui_y`,
/// `ui_accept`, `ui_back`, `ui_prev`, `ui_next`), with their keys.
pub(crate) fn furnish(project: &mut Project) {
    if !project.scripts.iter().any(|script| script == SCRIPT) {
        project.scripts.push(SCRIPT.to_owned());
    }
    let mut ui = project.ui.clone().unwrap_or_default();
    let axis = |action: &str, negative: &str, positive: &str, stick: &str| {
        vec![
            KeyBinding {
                action: action.into(),
                player: 0,
                negative: Some(negative.into()),
                positive: positive.into(),
                line: None,
            },
            KeyBinding {
                action: action.into(),
                player: 0,
                negative: Some(format!("Pad{negative}")),
                positive: format!("Pad{positive}"),
                line: None,
            },
            KeyBinding {
                action: action.into(),
                player: 0,
                negative: None,
                positive: stick.into(),
                line: None,
            },
        ]
    };
    let button = |action: &str, keys: &[&str]| -> Vec<KeyBinding> {
        keys.iter()
            .map(|key| KeyBinding {
                action: action.into(),
                player: 0,
                negative: None,
                positive: (*key).into(),
                line: None,
            })
            .collect()
    };
    let add = |project: &mut Project, action: &str, keys: Vec<KeyBinding>| {
        if !project.actions.iter().any(|known| known == action) {
            project.actions.push(action.to_owned());
            project.keys.extend(keys);
        }
    };
    if ui.x.is_empty() {
        add(project, "ui_x", axis("ui_x", "Left", "Right", "PadLeftX"));
        ui.x = "ui_x".into();
    }
    if ui.y.is_empty() {
        add(project, "ui_y", axis("ui_y", "Down", "Up", "PadLeftY"));
        ui.y = "ui_y".into();
    }
    if ui.accept.is_empty() {
        add(project, "ui_accept", button("ui_accept", &["Enter", "Space", "PadA"]));
        ui.accept = "ui_accept".into();
    }
    if ui.back.is_empty() {
        add(project, "ui_back", button("ui_back", &["Escape", "PadB"]));
        ui.back = "ui_back".into();
    }
    add(project, "ui_prev", button("ui_prev", &["Q", "PadL1"]));
    add(project, "ui_next", button("ui_next", &["E", "PadR1"]));
    project.ui = Some(ui);
}

/// Compiles the game's screens and writes what they make under `.frost/ui/` (only what
/// changed, so a load that changes nothing writes nothing). Returns the files compiled
/// from (each screen and its theme), for the watch, and every error.
#[cfg(feature = "tsx")]
pub(crate) fn compile(
    project: &Project,
    folder: &Path,
    source: &Source,
    screens: &[String],
) -> (Vec<PathBuf>, Vec<RemoteError>) {
    use crate::tsx;
    let mut read_from = Vec::new();
    let mut faults = Vec::new();
    let mut inputs = Vec::new();
    for screen in screens {
        let path = folder.join(screen);
        read_from.push(path.clone());
        match source.read_kept(&path) {
            Ok(text) => inputs.push(tsx::Screen { file: screen.clone(), text }),
            Err(error) => faults.push(error),
        }
    }
    // An exported game carries what the compiler made and not its TSX: it is played as made.
    if inputs.is_empty() && source.read(&folder.join(FORM)).is_ok() {
        return (Vec::new(), Vec::new());
    }
    if !faults.is_empty() {
        return (read_from, faults);
    }
    let game = game_of(project);
    let themes = std::cell::RefCell::new(Vec::new());
    // A theme every screen imports is read once a compile.
    let texts = std::cell::RefCell::new(std::collections::HashMap::new());
    let read = |path: &str| -> Result<String, String> {
        let file = folder.join(path);
        themes.borrow_mut().push(file.clone());
        let mut texts = texts.borrow_mut();
        let text = texts
            .entry(file)
            .or_insert_with_key(|file| source.read_kept(file).map_err(|error| error.to_string()));
        text.clone()
    };
    let compiled = tsx::compile(&inputs, &read, &game);
    read_from.extend(themes.into_inner());
    match compiled {
        Ok(compiled) => {
            let mut wrote =
                compiled.parts.iter().map(|(file, text)| (part(file), text.clone())).collect::<Vec<_>>();
            wrote.push((FORM.to_owned(), compiled.form));
            let _span = frost_profile::span("tsx.write");
            for (name, text) in wrote {
                let Some(place) = source.place_for(&folder.join(&name)) else { continue };
                if WROTE.with_borrow(|wrote| wrote.get(&place).is_some_and(|was| was.is(&text, &place))) {
                    continue;
                }
                if std::fs::read_to_string(&place).ok().as_deref() != Some(&*text) {
                    if let Some(parent) = place.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if let Err(error) = std::fs::write(&place, &*text) {
                        faults.push(RemoteError::Read { path: place, reason: error.to_string() });
                        continue;
                    }
                }
                if let Some(was) = Wrote::of(text, &place) {
                    WROTE.with_borrow_mut(|wrote| wrote.insert(place, was));
                }
            }
        }
        Err(found) => {
            // Nothing new is written; where nothing was ever made, an empty screen and
            // script stand, so what is said is the screens' errors and no missing file.
            let empty = screens
                .iter()
                .map(|screen| (part(screen), String::new()))
                .chain(std::iter::once((FORM.to_owned(), String::new())));
            for (name, text) in empty {
                if let Some(place) = source.place_for(&folder.join(&name)).filter(|place| !place.exists()) {
                    if let Some(parent) = place.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::write(place, text);
                }
            }
            for (file, fault) in found {
                let path = folder.join(&file);
                let text = source.read(&path).unwrap_or_default();
                let (line, column) = tsx::place(&text, fault.at);
                faults.push(RemoteError::Screen { path, line, column, code: fault.code, said: fault.said });
            }
        }
    }
    (read_from, faults)
}

/// A file the compiler made, as it left it: the text (shared with what made it, so the
/// same making is known without reading the file) and the file's size and time then.
#[cfg(feature = "tsx")]
struct Wrote {
    text: std::rc::Rc<str>,
    size: u64,
    time: std::time::SystemTime,
    /// When the file was made, where the system keeps it: a file put in its place (a
    /// rename over it) is another file, even with the same size in the same time tick.
    born: Option<std::time::SystemTime>,
}

#[cfg(feature = "tsx")]
impl Wrote {
    fn of(text: std::rc::Rc<str>, place: &Path) -> Option<Self> {
        let meta = std::fs::metadata(place).ok()?;
        Some(Wrote { text, size: meta.len(), time: meta.modified().ok()?, born: meta.created().ok() })
    }

    /// Whether `text` is this very making and the file is as it was left (its size, the
    /// time it was changed and the time it was made): then it holds `text`, and is neither
    /// read nor written again. Reading it to compare would cost more than the rest of a
    /// load that changed nothing (Depot Nine: 0.09 ms for its 7 files, against 0.006 to
    /// look at them); what this cannot see is a tool that writes the file in place with
    /// the same size within the file system's time tick (a nanosecond on APFS and ext4).
    fn is(&self, text: &std::rc::Rc<str>, place: &Path) -> bool {
        std::rc::Rc::ptr_eq(&self.text, text)
            && std::fs::metadata(place).is_ok_and(|meta| {
                meta.len() == self.size
                    && meta.modified().is_ok_and(|time| time == self.time)
                    && meta.created().ok() == self.born
            })
    }
}

#[cfg(feature = "tsx")]
thread_local! {
    /// Each file the compiler made in this program, as it left it.
    static WROTE: std::cell::RefCell<std::collections::HashMap<PathBuf, Wrote>> = Default::default();
}

/// What the game has that its screens may name.
#[cfg(feature = "tsx")]
pub(crate) fn game_of(project: &Project) -> crate::tsx::Game {
    use crate::tsx;
    tsx::Game {
        components: project
            .components
            .iter()
            .map(|schema| {
                let fields =
                    schema.fields().iter().map(|field| (field.name.clone(), ty(&field.default))).collect();
                (schema.name().to_owned(), fields)
            })
            .collect(),
        actions: project.actions.clone(),
        tuning: project.tuning.iter().map(|t| t.name.clone()).collect(),
        fonts: project.fonts.iter().map(|f| f.name.clone()).collect(),
        fit: project.ui.as_ref().map_or(0, |ui| ui.fit),
    }
}

#[cfg(feature = "tsx")]
fn ty(value: &frost_core::Value) -> crate::tsx::Ty {
    use frost_core::Value;
    match value {
        Value::Bool(_) => crate::tsx::Ty::Truth,
        Value::Str(_) => crate::tsx::Ty::Text,
        _ => crate::tsx::Ty::Number,
    }
}

/// A saved screen or theme taken in while the game runs (`frost dev`, a served game):
/// compiled again, the nodes that changed made again where they stand, and the screens
/// given their new form, the world and what each component keeps going on. None for a
/// file that is no screen of the game.
#[cfg(all(feature = "tsx", feature = "protocol"))]
impl crate::Session {
    pub(crate) fn screen_changed(&mut self, file: &Path) -> Option<Result<crate::Changed, RemoteError>> {
        let named = file.extension().is_some_and(|ext| ext == "tsx" || ext == "css");
        if !named || !self.game.files.iter().any(|known| known == file) {
            return None;
        }
        let folder = self.folder().to_owned();
        let mut project = self.game.read_as.as_deref()?.clone();
        let screens = of(&project, &folder, &self.source);
        furnish(&mut project);
        let parts: Vec<PathBuf> = screens.iter().map(|screen| folder.join(part(screen))).collect();
        let before: Vec<Option<String>> = parts.iter().map(|p| std::fs::read_to_string(p).ok()).collect();
        let (_, faults) = compile(&project, &folder, &self.source, &screens);
        if let Some(fault) = faults.into_iter().next() {
            return Some(Err(fault));
        }
        let after: Vec<Option<String>> = parts.iter().map(|p| std::fs::read_to_string(p).ok()).collect();
        let form = folder.join(FORM);
        for made in parts.iter().chain(std::iter::once(&form)) {
            self.source.seen(made);
        }
        // The nodes that changed are made again where they stand; the rest are left.
        for (was, now) in before.iter().zip(&after) {
            let (was, now) = (was.as_deref().unwrap_or(""), now.as_deref().unwrap_or(""));
            if was != now {
                if let Err(error) = renode(&mut self.game.world, was, now) {
                    return Some(Err(RemoteError::Scene { path: form.clone(), error: Box::new(error) }));
                }
            }
        }
        // The screens take their new form, keeping what they kept.
        let made = self
            .source
            .read(&form)
            .and_then(|form| self.game.scripts.run_screens(&form, &mut self.game.world));
        Some(made.map(|()| crate::Changed::Reloaded(SCRIPT.to_owned())))
    }
}

/// A screen's nodes as the compiler writes them: each `[name]` and its lines.
#[cfg(all(feature = "tsx", feature = "protocol"))]
fn blocks(text: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            found.push((name.to_owned(), format!("{line}\n")));
        } else if let Some((_, block)) = found.last_mut() {
            if !line.trim().is_empty() && !line.starts_with('#') {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    found
}

/// Makes a screen's nodes in `world` what `now` says where `was` said otherwise: a node
/// that changed or is new is made again from its lines, one that is gone is taken away.
#[cfg(all(feature = "tsx", feature = "protocol"))]
fn renode(world: &mut frost_core::World, was: &str, now: &str) -> Result<(), frost_scene::SceneError> {
    let (was, now) = (blocks(was), blocks(now));
    // Each side by name, so a screen of a thousand nodes is not searched a thousand times.
    let by_name = |blocks: &[(String, String)]| -> std::collections::HashMap<String, String> {
        blocks.iter().cloned().collect()
    };
    let (was_named, now_named) = (by_name(&was), by_name(&now));
    for (name, block) in &was {
        if now_named.get(name) == Some(block) {
            continue;
        }
        if let Some(entity) = world.named(name) {
            world.despawn(entity);
        }
    }
    for (name, block) in &now {
        if was_named.get(name) == Some(block) {
            continue;
        }
        frost_scene::load(world, block)?;
    }
    Ok(())
}
