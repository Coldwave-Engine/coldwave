//! The game's own files in an export: which they are, by the names they have inside the
//! exported folder, and how they are copied there.

use std::fs;
use std::path::{Path, PathBuf};

use frost_remote::Session;

use super::{written, PROJECT};
use crate::run::RunError;

/// The game's files with the names they have inside an exported folder: their paths
/// from the project file's folder, with `/` between the parts. The project file is first.
/// A recording the project keeps in a file of its own is no file of the game: a player
/// plays live input. `recorded` adds it, for a player started with `--hold`.
pub(crate) fn game_files(
    session: &Session,
    game: &Path,
    recorded: bool,
) -> Result<Vec<(PathBuf, String)>, RunError> {
    let folder = game.parent().unwrap_or(Path::new(""));
    let mut names = Vec::new();
    let recording = session.recording_file().filter(|_| recorded);
    // A screen's TSX and its theme are the compiler's: the export carries what they made.
    let compiled = |file: &&Path| file.extension().is_some_and(|ext| ext == "tsx" || ext == "css");
    // What only the cook reads for a model's rig: the cooked model has the clips.
    let cooked = session.cook_only();
    let shipped = |file: &&Path| !compiled(file) && !cooked.iter().any(|only| only == file);
    for file in session.files().iter().map(PathBuf::as_path).filter(shipped).chain(recording) {
        let inside = file.strip_prefix(folder).ok().filter(|path| path.is_relative());
        let name =
            inside.and_then(inside_name).map(|name| match name.strip_prefix(frost_remote::SCREENS_MADE.0) {
                Some(rest) => format!("{}{rest}", frost_remote::SCREENS_MADE.1),
                None => name,
            });
        let name =
            name.ok_or_else(|| RunError::Outside { file: file.to_owned(), folder: folder.to_owned() })?;
        // A file named twice (`art/a.png`, and `art/b/../a.png` from a model) is one file.
        if !names.iter().any(|(_, known)| *known == name) {
            names.push((file.to_owned(), name));
        }
    }
    Ok(names)
}

/// A path from the project's folder as its name in the export, `/` between the parts: a
/// `..` takes back the part before it (a model's picture beside its folder), and a path
/// that goes above the project's folder has no name.
fn inside_name(path: &Path) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.components() {
        match part {
            std::path::Component::Normal(name) => parts.push(name.to_str()?),
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// How an export writes the game's files: sealed in one pack, `game.pack`, the default
/// (`frost_assets::pack`), or loose, each as it is (`[export] files = "loose"`, `--files loose`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Packing {
    Pack,
    Loose,
}

impl Packing {
    /// What `--files` says, when it says one of the two.
    pub(crate) fn said(word: &str) -> Option<Self> {
        match word {
            "pack" => Some(Packing::Pack),
            "loose" => Some(Packing::Loose),
            _ => None,
        }
    }

    /// How this export writes the game's files: as `--files` says, else as the project's
    /// `[export] files` says.
    pub(crate) fn of(said: Option<Self>, session: &Session) -> Self {
        said.unwrap_or(if session.loose_files() { Packing::Loose } else { Packing::Pack })
    }
}

/// Writes the game's files into `to`, each under its name, or sealed in one pack there
/// (`files`), and gives the names written there. What each file is as shipped is
/// [`shipped_files`], but for those `over` names: each the text given in its place (the
/// description a player reads of a script Fusion compiled, in place of its C#), in the
/// pack as in the loose files. A pack holds the same bytes under the same names as the
/// loose files.
pub(super) fn copy_game(
    names: &[(PathBuf, String)],
    to: &Path,
    recorded: bool,
    id: Option<&str>,
    profile: (&str, &frost_remote::Pictures),
    (files, over): (Packing, &[(String, Vec<u8>)]),
) -> Result<Vec<String>, RunError> {
    let shipped = shipped_over(names, recorded, id, profile, over)?;
    write_game(to, &shipped, files)
}

/// [`copy_game`] for a web page that starts on its first scene's files
/// (docs/design/web-loading.md): the files the page fetches while the game plays
/// ([`Session::later_files`]) are written loose beside the others, which hold
/// `later.toml`, the list of them. Gives the names fetched first (as `copy_game` does) and
/// those fetched later, in that order. A game with a file of its own named `later.toml`
/// is fetched whole, as before.
pub(super) fn copy_web(
    session: &Session,
    names: &[(PathBuf, String)],
    to: &Path,
    (recorded, id): (bool, Option<&str>),
    (files, over): (Packing, &[(String, Vec<u8>)]),
) -> Result<(Vec<String>, Vec<String>), RunError> {
    let shipped = shipped_over(names, recorded, id, ("web", session.pictures_chosen()), over)?;
    let (later, text) = match shipped.iter().any(|(name, _)| name == frost_remote::LATER) {
        true => (Vec::new(), String::new()),
        false => session.later_files(&shipped),
    };
    let (waiting, mut first): (Vec<_>, Vec<_>) =
        shipped.into_iter().partition(|(name, _)| later.contains(name));
    if !later.is_empty() {
        first.push((frost_remote::LATER.to_owned(), text.into_bytes()));
    }
    let written = write_game(to, &first, files)?;
    write_game(to, &waiting, Packing::Loose)?;
    Ok((written, later))
}

/// The game's files as [`shipped_files`] makes them, but for those `over` names.
fn shipped_over(
    names: &[(PathBuf, String)],
    recorded: bool,
    id: Option<&str>,
    profile: (&str, &frost_remote::Pictures),
    over: &[(String, Vec<u8>)],
) -> Result<Vec<(String, Vec<u8>)>, RunError> {
    let mut shipped = shipped_files(names, recorded, id, profile)?;
    for (name, text) in over {
        match shipped.iter_mut().find(|(shipped, _)| shipped == name) {
            Some((_, bytes)) => *bytes = text.clone(),
            None => shipped.push((name.clone(), text.clone())),
        }
    }
    Ok(shipped)
}

/// Writes `shipped` into `to`, each file under its name, or sealed in one pack there, and
/// gives the names written.
fn write_game(to: &Path, shipped: &[(String, Vec<u8>)], files: Packing) -> Result<Vec<String>, RunError> {
    fs::create_dir_all(to).map_err(written(to))?;
    if files == Packing::Loose {
        for (name, bytes) in shipped {
            let to = to.join(name);
            let parent = to.parent().unwrap_or(Path::new(""));
            fs::create_dir_all(parent).map_err(written(parent))?;
            fs::write(&to, bytes).map_err(written(&to))?;
        }
        return Ok(shipped.iter().map(|(name, _)| name.clone()).collect());
    }
    let pack = to.join(frost_remote::PACK);
    fs::write(&pack, frost_assets::pack::write(shipped)).map_err(written(&pack))?;
    Ok(vec![frost_remote::PACK.to_owned()])
}

/// The engine a build that shows its frame times names in its project's `[export] timings`
/// (`export.rs`'s `timed`): set once, by the one export a `frost` makes.
pub(crate) static TIMED: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Each of the game's files as an export for `profile` ships it, under its name. The
/// project file is the first: it is shipped without what an export leaves behind (its
/// `[playtest]` and, unless the recording goes along, `shots`, `replay`, a recording in a
/// file), so the exported game still checks. Each model is cooked for `profile` (`frost_remote::model_profile`: its
/// pictures in blocks, or plain where the project file asks for them), and each sprite's
/// picture and atlas `pictures` asks for in blocks (the loaded game's `[pictures]`,
/// `Session::pictures_chosen`, with what its use holds as pixels) is cooked into them
/// where they are faithful. What `frost export` writes and what its costs say
/// (`crate::costs`) are both these bytes.
pub(crate) fn shipped_files(
    names: &[(PathBuf, String)],
    recorded: bool,
    id: Option<&str>,
    (profile, pictures): (&str, &frost_remote::Pictures),
) -> Result<Vec<(String, Vec<u8>)>, RunError> {
    let plain = |name: &str| name.strip_suffix(".vmsh").is_some_and(|model| pictures.plain_for(model));
    // A sprite's picture or an atlas the project asks for in blocks is cooked into them.
    let blocks = |name: &str| match name.strip_suffix(".vatl") {
        Some(atlas) => pictures.blocks_for(atlas),
        None => crate::models::is_picture(name).then(|| pictures.blocks_for(name)).flatten(),
    };
    // An Aseprite file's tags are clips the shipped project carries.
    let tagged = crate::models::tagged(names)?;
    let mut shipped = Vec::new();
    for (at, (file, name)) in names.iter().enumerate() {
        let profile = &match name.ends_with(".vmsh") {
            true => {
                let model = name.strip_suffix(".vmsh").unwrap_or(name);
                frost_remote::model_profile(profile, (plain(name), pictures.model_blocks_for(model)))
            }
            false => frost_assets::profile_in_blocks(profile, blocks(name)),
        };
        let timed = TIMED.get();
        let bytes = match fs::read_to_string(file).ok().filter(|_| at == 0) {
            Some(project) => {
                let shipped = frost_remote::shipped_project(&project, recorded);
                let shipped = frost_remote::with_tag_clips(&shipped, &tagged)
                    .map_err(|reason| RunError::Cook { path: file.clone(), reason })?;
                let shipped = match timed {
                    Some(line) => frost_remote::timed_project(&shipped, line),
                    None => shipped,
                };
                // The id goes first: a key at the top of the file belongs to no table.
                let named = id.map(|id| format!("id = \"{id}\"\n")).unwrap_or_default();
                (named + &shipped).into_bytes()
            }
            None => crate::models::shipped(file, name, profile)?,
        };
        shipped.push((name.clone(), bytes));
    }
    Ok(shipped)
}

/// What an export writes over the game's own files or beside them, as `copy_game` takes it:
/// `described` (what the player reads of each script Fusion compiled) and each scene's baked
/// light as `SCENE.baked`, where a player reads it (`[render.baked]`: a player has no bake),
/// baked in a session of its own loaded from `game`, which starts every scene. Nothing more
/// for a game with no bake, which is not loaded again.
pub(crate) fn over(
    session: &Session,
    game: &Path,
    names: &[(PathBuf, String)],
    described: Vec<(String, String)>,
) -> Result<Vec<(String, Vec<u8>)>, RunError> {
    let mut over: Vec<(String, Vec<u8>)> =
        described.into_iter().map(|(name, text)| (name, text.into_bytes())).collect();
    if !session.bakes() {
        return Ok(over);
    }
    let mut aside = Session::load(game)?;
    for (scene, bytes) in aside.baked_scenes()? {
        let Some((_, name)) = names.iter().find(|(file, _)| *file == scene) else { continue };
        over.push((format!("{name}.baked"), bytes));
    }
    Ok(over)
}

/// The game's files as [`game_files`] names them, with the project file as `game.toml`:
/// the one name a player looks for. Everything else is named from the project file, so
/// only a file of the game that already has that name could be in its way.
pub(crate) fn project_named(
    session: &Session,
    game: &Path,
    recorded: bool,
) -> Result<Vec<(PathBuf, String)>, RunError> {
    let mut names = game_files(session, game, recorded)?;
    crate::models::cooked_names(&mut names);
    let project = std::mem::replace(&mut names[0].1, PROJECT.to_owned());
    if project != PROJECT {
        if let Some((taken, _)) = names[1..].iter().find(|(_, name)| name == PROJECT) {
            return Err(RunError::NameTaken { file: taken.clone() });
        }
    }
    Ok(names)
}

#[cfg(test)]
mod named {
    use super::*;

    #[test]
    fn a_name_that_goes_up_and_down_again_inside_the_game_is_the_file_it_names() {
        let named = |path: &str| inside_name(Path::new(path));
        assert_eq!(
            named("art/world/mystic/../textures/warm.png").as_deref(),
            Some("art/world/textures/warm.png")
        );
        assert_eq!(named("./art/a.png").as_deref(), Some("art/a.png"));
        assert_eq!(named("art/../../elsewhere.png"), None);
        assert_eq!(named("../elsewhere.png"), None);
    }
}
