//! `project.add` and `frost add`: a new scene or script for a game, written from the
//! engine's own stub and named in the project file; `project.remove` and `frost remove`, the
//! same taken back while the file is still the stub. A new scene can start as a copy of a
//! scene of the game instead ([`Start::Copy`]: that scene's file, byte for byte), and a new
//! script with nothing in it ([`Start::Empty`]).
//!
//! The project file is edited where it says what it says, not written out again: the new
//! name is put after the last one in `scenes` or `scripts` (or a new line under `scene`
//! starts the list), so every comment, blank line and order the author wrote stays as it
//! was. The stub is written first and the project file last, each whole (the project file
//! by a temporary file and a rename), and the stub is taken away again if the project
//! file cannot be written, so a refusal leaves the folder as it was.

use std::fs;
use std::io::Write as _;
use std::path::{Component, Path};

use toml::de::{DeTable, DeValue};

use crate::error::RemoteError;
use crate::project::{self, Project};
use frost_platform::slashed;

/// What was added: the new file and the project file, each named as the protocol names
/// files, by its path from the project file's folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// The new scene or script.
    pub file: String,
    /// The project file that now names it.
    pub project: String,
}

/// A scene with nothing in it: what a scene file holds, said once.
const SCENE: &str = "\
# A scene: each entity is a table named by its name, holding its components.
#
# [hero]
# Transform = { x = 160, y = 90 }
# Rect = { w = 12, h = 24, color = 0xffec27 }
";

/// A script with nothing to do yet: the two functions the engine calls.
const SCRIPT: &str = "\
-- Called when a scene starts, with its name: spawn and set what the scene needs.
function on_scene(name)
end

-- Called once per fixed step; dt is the step in seconds.
function step(dt)
end
";

/// What a new scene or script starts as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start<'a> {
    /// The engine's stub: a scene with nothing in it, a script with an empty `on_scene`
    /// and `step`.
    Stub,
    /// For a scene: a copy of this scene of the game, its file byte for byte.
    Copy(&'a str),
    /// For a script: a file with nothing in it.
    Empty,
}

/// What an add will write, worked out before anything is written.
struct Plan {
    /// The new file, by its path from the project file's folder.
    file: String,
    /// What the new file holds.
    body: Vec<u8>,
    /// The project file's text as it is, and with the new name in it.
    text: String,
    edited: String,
    /// The scene it copies, as the project file names it; empty for none.
    from: String,
}

/// Adds a scene (`kind` \"scene\") or a script (\"script\") called `name` to the game whose
/// project file is `project`: writes the file as `start` says and names it in the project
/// file's `scenes` or `scripts`. `name` is a path from the project file's folder, with or
/// without its `.toml` or `.luau`. Refused with `E0446` when the name is taken, is not a
/// plain path, or is outside the project; when the scene to copy is not one the project
/// file names; and for a script to copy or a scene to leave empty.
pub fn add(project: &Path, kind: &str, name: &str, start: Start<'_>) -> Result<Added, RemoteError> {
    let Plan { file, body, edited, .. } = plan(project, kind, name, start)?;
    let path = project.parent().unwrap_or(Path::new("")).join(&file);
    write_new(&path, &body)?;
    if let Err(error) = write_whole(project, &edited) {
        let _ = fs::remove_file(&path);
        return Err(error);
    }
    Ok(Added { file, project: shown(project) })
}

/// Brings a set of libraries the engine has ready into the game whose project file is
/// `project` (`frost add kit`): each of `files`, a path from the project file's folder
/// and its text, is written there and named under the project file's `libraries`, every
/// other line and comment kept. A file that is there already is left as it is, since it
/// is the game's own from the moment it was written, and one the project file names
/// already is not named twice; what was written is answered, each by its path. Refused
/// with `E0446`, nothing written, for a text that is no project file.
pub fn add_libraries(project: &Path, files: &[(&str, &str)]) -> Result<Vec<String>, RemoteError> {
    let refuse = |problem: String| RemoteError::Add { problem };
    let text = fs::read_to_string(project)
        .map_err(|error| RemoteError::Read { path: project.to_owned(), reason: error.to_string() })?;
    let parsed =
        project::parse(&text).map_err(|error| RemoteError::Project { path: project.to_owned(), error })?;
    let Some(parsed) = parsed else {
        return Err(refuse(format!(
            "{} is a bare scene, not a project file: a game made with `frost new` has one to add to.",
            slashed(project)
        )));
    };
    let mut edited = text.clone();
    for (file, _) in files.iter().filter(|(file, _)| !parsed.libraries.iter().any(|named| named == file)) {
        edited = edit(&edited, "libraries", file)
            .map_err(|why| refuse(format!("{} could not be changed: {why}.", shown(project))))?;
    }
    let folder = project.parent().unwrap_or(Path::new(""));
    let mut wrote = Vec::new();
    for (file, body) in files {
        let path = folder.join(file);
        if !path.exists() {
            write_new(&path, body.as_bytes())?;
            wrote.push((*file).to_owned());
        }
    }
    if edited != text {
        write_whole(project, &edited)?;
    }
    Ok(wrote)
}

/// Names `file` as the script of the game's web page (`[web] script`) in the project file at
/// `project`, every other line and comment kept, and answers the script the page has then:
/// `file`, or the one the project named already, which stays. Refused with `E0446`, nothing
/// written, for a text with no place for the line.
pub fn add_page_script(project: &Path, file: &str) -> Result<String, RemoteError> {
    let refuse = |problem: String| RemoteError::Add { problem };
    let text = fs::read_to_string(project)
        .map_err(|error| RemoteError::Read { path: project.to_owned(), reason: error.to_string() })?;
    let script = |text: &str| {
        project::parse(text)
            .map(|project| project.and_then(|project| project.web.script))
            .map(|script| script.map(|(file, _)| file))
    };
    if let Some(named) =
        script(&text).map_err(|error| RemoteError::Project { path: project.to_owned(), error })?
    {
        return Ok(named);
    }
    let root = DeTable::parse(&text).map_err(|error| refuse(error.message().to_owned()))?;
    let line = format!("script = \"{file}\"\n");
    let edited = match root.get_ref().iter().find(|(name, _)| name.get_ref() == "web") {
        Some((web, _)) => {
            let end = text[web.span().end..].find('\n').map_or(text.len(), |at| web.span().end + at + 1);
            format!("{}{line}{}", &text[..end], &text[end..])
        }
        None => format!("{}\n\n[web]\n{line}", text.trim_end()),
    };
    // The edit must read back as the page with that script.
    if script(&edited).ok().flatten().is_none_or(|named| named != file) {
        return Err(refuse(format!(
            "{} could not be edited in place. Write `script = \"{file}\"` under `[web]` by hand.",
            slashed(project)
        )));
    }
    write_whole(project, &edited)?;
    Ok(file.to_owned())
}

/// The project file as an answer names it: its file name.
fn shown(project: &Path) -> String {
    project.file_name().map_or_else(|| slashed(project), |name| name.to_string_lossy().into_owned())
}

/// What [`add`] would write, or why it is refused: nothing is written here.
fn plan(project: &Path, kind: &str, name: &str, start: Start<'_>) -> Result<Plan, RemoteError> {
    let refuse = |problem: String| RemoteError::Add { problem };
    let (key, extension, stub, other) = match kind {
        "scene" => ("scenes", "toml", SCENE, "luau"),
        "script" => ("scripts", "luau", SCRIPT, "toml"),
        _ => return Err(refuse(format!("`kind` is \"{kind}\": it is \"scene\" or \"script\"."))),
    };
    let file = plain(name, extension, other).map_err(refuse)?;
    let text = fs::read_to_string(project)
        .map_err(|error| RemoteError::Read { path: project.to_owned(), reason: error.to_string() })?;
    let parsed =
        project::parse(&text).map_err(|error| RemoteError::Project { path: project.to_owned(), error })?;
    let Some(parsed) = parsed else {
        return Err(refuse(format!(
            "{} is a bare scene, not a project file: a game made with `frost new` has one to add to.",
            slashed(project)
        )));
    };
    let folder = project.parent().unwrap_or(Path::new(""));
    let path = folder.join(&file);
    if named(&parsed, &file) {
        return Err(refuse(format!(
            "the name `{file}` is taken: the project file already names it. Choose another."
        )));
    }
    if path.exists() {
        return Err(refuse(format!("the name `{file}` is taken: a file is there already. Choose another, or add the file to `{key}` yourself.")));
    }
    let mut copied = String::new();
    let body = match (start, kind) {
        (Start::Stub, _) => stub.as_bytes().to_vec(),
        (Start::Empty, "script") => Vec::new(),
        (Start::Empty, _) => {
            return Err(refuse(
                "`empty` is for a script: a new scene has nothing in it as it is. Leave `empty` out."
                    .to_owned(),
            ))
        }
        (Start::Copy(from), "scene") => {
            let from = plain(from, extension, other).map_err(refuse)?;
            if parsed.scene != from && !parsed.scenes.contains(&from) {
                let scenes: Vec<&str> =
                    [&parsed.scene].into_iter().chain(&parsed.scenes).map(String::as_str).collect();
                return Err(refuse(format!(
                    "`{from}` is not a scene of the game to copy: the project file names {}.",
                    scenes.join(", ")
                )));
            }
            let body = fs::read(folder.join(&from))
                .map_err(|error| refuse(format!("`{from}` could not be read to copy: {error}.")))?;
            copied = from;
            body
        }
        (Start::Copy(_), _) => {
            return Err(refuse(
                "`from` copies a scene: a script is not copied. Leave `from` out, or add a scene.".to_owned(),
            ))
        }
    };
    let edited = edit(&text, key, &file).map_err(refuse)?;
    // The edit must read back as the same project with the one name more.
    let check = project::parse(&edited).ok().flatten();
    if !check.is_some_and(|check| named(&check, &file)) {
        return Err(refuse(format!(
            "{} could not be edited in place. Add `\"{file}\"` to `{key}` by hand.",
            slashed(project)
        )));
    }
    Ok(Plan { file, body, text, edited, from: copied })
}

/// How `project.add`'s `from` and `empty` say the new file starts.
fn start_of<'a>(args: &crate::catalogue::Args<'a>) -> Result<Start<'a>, RemoteError> {
    let empty = args.get("empty").and_then(serde_json::Value::as_bool).unwrap_or(false);
    match (args.get("from").and_then(serde_json::Value::as_str), empty) {
        (Some(_), true) => Err(RemoteError::Add {
            problem: "`from` and `empty` are two ways to start: send one of them.".to_owned(),
        }),
        (Some(from), false) => Ok(Start::Copy(from)),
        (None, true) => Ok(Start::Empty),
        (None, false) => Ok(Start::Stub),
    }
}

/// `project.add`: [`add`] to the game the session loaded from disk. The running game is
/// not changed: a reset loads it with the new file, and `frost dev`, which watches the
/// project file, does that by itself.
pub(crate) fn project_add(
    session: &mut crate::session::Session,
    args: &crate::catalogue::Args,
) -> Result<serde_json::Value, RemoteError> {
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        return Err(RemoteError::Add {
            problem: "this game was handed to the server in memory (a web page), so there are no files to write. Add it in a game served from its folder (`frost serve`, `frost dev`).".to_owned(),
        });
    }
    let (kind, name, start) = (args.text("kind"), args.text("name"), start_of(args)?);
    // One change of the session's journal, the new file and the project file together,
    // so that one project.undo takes both back.
    #[cfg(feature = "script")]
    {
        let plan = plan(&session.path, kind, name, start)?;
        let project = shown(&session.path);
        let files = vec![
            crate::rename::Written { path: plan.file.clone(), before: None, after: Some(plan.body) },
            crate::rename::Written {
                path: project.clone(),
                before: Some(plan.text.into_bytes()),
                after: Some(plan.edited.into_bytes()),
            },
        ];
        let change = crate::rename::landed(session, plan.from, plan.file.clone(), files)
            .map_err(|problem| RemoteError::Add { problem: format!("{problem}.") })?;
        Ok(serde_json::json!({"file": plan.file, "project": project, "change": change}))
    }
    #[cfg(not(feature = "script"))]
    {
        let added = add(&session.path, kind, name, start)?;
        Ok(serde_json::json!({"file": added.file, "project": added.project, "change": null}))
    }
}

/// What was taken back: the file deleted and the project file that no longer names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    /// The scene or script that was deleted.
    pub file: String,
    /// The project file that named it.
    pub project: String,
}

/// Takes back what [`add`] did: the scene or script `name` leaves the project file's
/// `scenes` or `scripts` (its line, when the list was only it) and its file is deleted. Only
/// while the file is exactly the stub `add` wrote, and nothing else in the game names it,
/// so nothing a person wrote is ever lost: an editor's undo of "add", not a delete. Refused
/// with `E0446` otherwise, with nothing changed.
pub fn remove(project: &Path, kind: &str, name: &str) -> Result<Removed, RemoteError> {
    let refuse = |problem: String| RemoteError::Remove { problem };
    let (key, extension, stub, other) = match kind {
        "scene" => ("scenes", "toml", SCENE, "luau"),
        "script" => ("scripts", "luau", SCRIPT, "toml"),
        _ => return Err(refuse(format!("`kind` is \"{kind}\": it is \"scene\" or \"script\"."))),
    };
    let file = plain(name, extension, other).map_err(refuse)?;
    let text = fs::read_to_string(project)
        .map_err(|error| RemoteError::Read { path: project.to_owned(), reason: error.to_string() })?;
    let parsed =
        project::parse(&text).map_err(|error| RemoteError::Project { path: project.to_owned(), error })?;
    let Some(parsed) = parsed else {
        return Err(refuse(format!("{} is a bare scene, not a project file.", slashed(project))));
    };
    let listed = if kind == "scene" { &parsed.scenes } else { &parsed.scripts };
    if parsed.scene == file {
        return Err(refuse(format!(
            "`{file}` is the scene the game starts in (`scene`). Name another there first."
        )));
    }
    if !listed.contains(&file) {
        return Err(refuse(format!("the project file does not name `{file}` in `{key}`.")));
    }
    let folder = project.parent().unwrap_or(Path::new(""));
    let path = folder.join(&file);
    match fs::read(&path) {
        Ok(bytes) if bytes == stub.as_bytes() => {}
        // A script added empty and still empty.
        Ok(bytes) if bytes.is_empty() && kind == "script" => {}
        Ok(_) => {
            return Err(refuse(format!(
                "`{file}` has changed since it was added: it is no longer the engine's stub, and taking it back would lose what was written in it. Delete it yourself if that is meant, and take it out of `{key}`."
            )))
        }
        Err(error) => return Err(refuse(format!("`{file}` could not be read: {error}."))),
    }
    // What else would be left naming it: another scene's `include`, a script or a library
    // that loads it by name.
    let others = parsed.scenes.iter().chain([&parsed.scene]).chain(&parsed.scripts).chain(&parsed.libraries);
    let quoted = format!("\"{file}\"");
    if let Some(user) = others.filter(|other| **other != file).find(|other| {
        fs::read_to_string(folder.join(other.as_str())).is_ok_and(|text| text.contains(&quoted))
    }) {
        return Err(refuse(format!(
            "`{user}` names `{file}`: taking it back would leave that name pointing at nothing."
        )));
    }
    let edited = unlist(&text, key, &file).map_err(refuse)?;
    // The edit must read back as the same project with the one name less.
    let check = project::parse(&edited).ok().flatten();
    let gone = check.is_some_and(|check| {
        let now = if kind == "scene" { &check.scenes } else { &check.scripts };
        !now.contains(&file) && now.len() + 1 == listed.len()
    });
    if !gone {
        return Err(refuse(format!(
            "{} could not be edited in place. Take `\"{file}\"` out of `{key}` by hand.",
            slashed(project)
        )));
    }
    // The project file first: a game whose project names a missing file is refused at
    // load, one with a stray stub is not. Put back if the file cannot go.
    write_whole(project, &edited)?;
    if let Err(error) = fs::remove_file(&path) {
        let _ = write_whole(project, &text);
        return Err(refuse(format!("`{file}` could not be deleted: {error}.")));
    }
    Ok(Removed { file, project: shown(project) })
}

/// `project.remove`: [`remove`] in the game the session loaded from disk. The running game
/// is not changed, as with `project.add`.
pub(crate) fn project_remove(
    session: &mut crate::session::Session,
    args: &crate::catalogue::Args,
) -> Result<serde_json::Value, RemoteError> {
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        return Err(RemoteError::Remove {
            problem:
                "this game was handed to the server in memory (a web page), so there are no files to change."
                    .to_owned(),
        });
    }
    // Any file, by its path: refused while anything but the project file's lists names it.
    #[cfg(feature = "script")]
    if args.get("file").is_some() {
        return crate::refs::remove_file(session, args);
    }
    let removed = remove(&session.path, args.text("kind"), args.text("name"))?;
    // The add it took back is no longer a change to undo.
    #[cfg(feature = "script")]
    session.renames.forget_added(&removed.file);
    let key = if args.text("kind") == "scene" { "scenes" } else { "scripts" };
    let written = fs::read(&session.path).unwrap_or_default();
    let sha256 = frost_assets::sha256::sha256(&written).trim_start_matches("sha256:").to_owned();
    Ok(serde_json::json!({
        "file": removed.file,
        "project": removed.project,
        "unlisted": [key],
        "wrote": [{"path": removed.project, "sha256": sha256}],
    }))
}

/// `text` without `file` in the list under `key`, everything else as it was: [`edit`]'s
/// inverse. The list's only name takes its whole line with it (as `add` writes a list it
/// starts); a name on a line of its own takes that line, and the comma `add` put after the
/// name before it; a name among others on one line takes its comma and space.
pub(crate) fn unlist(text: &str, key: &str, file: &str) -> Result<String, String> {
    let root = DeTable::parse(text).map_err(|error| error.message().to_owned())?;
    let root = root.get_ref();
    let Some((_, list)) = root.iter().find(|(name, _)| name.get_ref() == key) else {
        return Err(format!("it has no `{key}`"));
    };
    let DeValue::Array(names) = list.get_ref() else { return Err(format!("its `{key}` is not a list")) };
    let at = names
        .iter()
        .position(|name| matches!(name.get_ref(), DeValue::String(named) if named.as_ref() == file))
        .ok_or_else(|| format!("its `{key}` does not name `{file}`"))?;
    let items: Vec<_> = names.iter().map(|name| name.span()).collect();
    Ok(without_item(text, key, list.span(), &items, at))
}

/// `text` without the item `at` of a list written at `list` under `key`, whose items are
/// written at `items`: what [`unlist`] takes out, for any list of a TOML file.
pub(crate) fn without_item(
    text: &str,
    key: &str,
    list: std::ops::Range<usize>,
    items: &[std::ops::Range<usize>],
    at: usize,
) -> String {
    let item = items[at].clone();
    let line_start = |byte: usize| text[..byte].rfind('\n').map_or(0, |at| at + 1);
    let line_end = |byte: usize| text[byte..].find('\n').map_or(text.len(), |at| byte + at + 1);
    if items.len() == 1 {
        // The whole `key = [...]` line, when it is a line of its own; else `[]`.
        let (start, end) = (line_start(list.start), line_end(list.end));
        let line = &text[start..end];
        if line.trim_start().starts_with(key) && text[list.end..end].trim().is_empty() {
            return format!("{}{}", &text[..start], &text[end..]);
        }
        return format!("{}[]{}", &text[..list.start], &text[list.end..]);
    }
    let own_line = text[line_start(item.start)..item.start].trim().is_empty()
        && text[item.end..line_end(item.end)].trim().trim_start_matches(',').trim().is_empty();
    if own_line {
        let (start, end) = (line_start(item.start), line_end(item.end));
        let had_comma = text[item.end..end].trim_start().starts_with(',');
        let mut out = format!("{}{}", &text[..start], &text[end..]);
        // `add` put a comma after the name before when that name had none: take it back.
        if !had_comma && at > 0 {
            let before = items[at - 1].end;
            if out[before..].starts_with(',') {
                out.replace_range(before..before + 1, "");
            }
        }
        return out;
    }
    // On one line with others: the name and the comma and space after it, or before it
    // when it is the last.
    if at + 1 < items.len() {
        format!("{}{}", &text[..item.start], &text[items[at + 1].start..])
    } else {
        format!("{}{}", &text[..items[at - 1].end], &text[item.end..])
    }
}

/// Whether the project names `file` as its scene, one of its scenes or a script.
fn named(project: &Project, file: &str) -> bool {
    project.scene == file || project.scenes.iter().chain(&project.scripts).any(|name| name == file)
}

/// The file `name` makes: a relative path inside the project's folder whose every part is
/// letters, digits, `-`, `_` and `.`, ending in `.EXTENSION` (added when left out).
fn plain(name: &str, extension: &str, other: &str) -> Result<String, String> {
    let kind = if extension == "toml" { "scene" } else { "script" };
    if name.is_empty() {
        return Err(format!("`name` is empty. Give the new {kind} a name, like \"level2\"."));
    }
    let not_plain = || {
        format!("`{name}` is not a plain path. Write it from the project file's folder with `/` between folders, of letters, digits, `-`, `_` and `.`: \"levels/cave\".")
    };
    let outside = || {
        format!("`{name}` is outside the project: the new {kind} goes in the project file's folder or one inside it.")
    };
    if name.starts_with('/') || name.contains(':') || Path::new(name).is_absolute() {
        return Err(outside());
    }
    for part in name.split('/') {
        if part == ".." {
            return Err(outside());
        }
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        if part.is_empty() || part.starts_with('.') || !part.chars().all(fits) {
            return Err(not_plain());
        }
    }
    if Path::new(name).components().any(|part| !matches!(part, Component::Normal(_))) {
        return Err(not_plain());
    }
    if name.ends_with(&format!(".{other}")) {
        return Err(format!("`{name}` is not a {kind}: a {kind} is a .{extension} file."));
    }
    Ok(if name.ends_with(&format!(".{extension}")) { name.to_owned() } else { format!("{name}.{extension}") })
}

/// `text` with `file` added to the list under `key`, everything else as it was: after the
/// list's last name (on a line of its own when the list has one name a line), into an
/// empty list, or as a new line under `scripts` or `scene` when there is no list.
fn edit(text: &str, key: &str, file: &str) -> Result<String, String> {
    let quoted = format!("\"{file}\"");
    let root = DeTable::parse(text).map_err(|error| error.message().to_owned())?;
    let root = root.get_ref();
    let item = |name: &str| root.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value);
    let Some(list) = item(key) else {
        // No list: a new line after the line of `scripts`, else of `scene`.
        let after = item("scripts").filter(|_| key == "scenes").or_else(|| item("scene"));
        let Some(after) = after else { return Err("it has no `scene` to write the list under".to_owned()) };
        let end = text[after.span().end..].find('\n').map_or(text.len(), |at| after.span().end + at);
        let line = format!("{key} = [{quoted}]");
        return Ok(if end == text.len() {
            format!("{text}\n{line}\n")
        } else {
            format!("{}\n{line}{}", &text[..end], &text[end..])
        });
    };
    let DeValue::Array(names) = list.get_ref() else { return Err(format!("its `{key}` is not a list")) };
    let span = list.span();
    let Some(last) = names.last() else {
        // `[]`, or `[ ]` with room inside: the name goes in its place.
        return Ok(format!("{}[{quoted}]{}", &text[..span.start], &text[span.end..]));
    };
    let end = last.span().end;
    let rest = &text[end..span.end];
    if !rest.contains('\n') {
        return Ok(format!("{}, {quoted}{}", &text[..end], &text[end..]));
    }
    // One name a line: the new one on a line of its own after the last one's line (and
    // its comment), indented like it, with a comma after it when the last had one.
    let line_start = text[..last.span().start].rfind('\n').map_or(0, |at| at + 1);
    let indent: String =
        text[line_start..last.span().start].chars().take_while(|c| c.is_whitespace()).collect();
    let line_end = end + rest.find('\n').unwrap_or(rest.len());
    Ok(if text[end..line_end].trim_start().starts_with(',') {
        format!("{}\n{indent}{quoted},{}", &text[..line_end], &text[line_end..])
    } else {
        format!("{},{}\n{indent}{quoted}{}", &text[..end], &text[end..line_end], &text[line_end..])
    })
}

/// Writes a file that must not be there yet, and the folders it goes in.
fn write_new(path: &Path, text: &[u8]) -> Result<(), RemoteError> {
    let failed = |error: std::io::Error| RemoteError::Add {
        problem: format!("{} could not be written: {error}.", slashed(path)),
    };
    if let Some(folder) = path.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(failed)?;
    file.write_all(text).map_err(failed)
}

/// Replaces a file whole or not at all: a temporary file beside it, then a rename.
pub(crate) fn write_whole(path: &Path, text: &str) -> Result<(), RemoteError> {
    let failed = |error: std::io::Error| RemoteError::Add {
        problem: format!("{} could not be written: {error}.", slashed(path)),
    };
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".adding");
    let temporary = Path::new(&temporary);
    fs::write(temporary, text).map_err(failed)?;
    fs::rename(temporary, path).map_err(|error| {
        let _ = fs::remove_file(temporary);
        failed(error)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_goes_after_the_last_keeping_comments_and_the_list_s_shape() {
        let one_line = "scene = \"a.toml\" # the start\nscripts = [\"main.luau\"] # rules\n";
        assert_eq!(
            edit(one_line, "scripts", "b.luau").unwrap(),
            "scene = \"a.toml\" # the start\nscripts = [\"main.luau\", \"b.luau\"] # rules\n"
        );
        let a_line_each =
            "scene = \"a.toml\"\nscripts = [\n    \"main.luau\", # rules\n    \"hud.luau\"\n]\n";
        assert_eq!(
            edit(a_line_each, "scripts", "b.luau").unwrap(),
            "scene = \"a.toml\"\nscripts = [\n    \"main.luau\", # rules\n    \"hud.luau\",\n    \"b.luau\"\n]\n"
        );
        let commented = "scene = \"a.toml\"\nscripts = [\n  \"main.luau\" # rules\n]\n";
        assert_eq!(
            edit(commented, "scripts", "b.luau").unwrap(),
            "scene = \"a.toml\"\nscripts = [\n  \"main.luau\", # rules\n  \"b.luau\"\n]\n"
        );
        let trailing = "scene = \"a.toml\"\nscenes = [\n  \"b.toml\",\n]\n";
        assert_eq!(
            edit(trailing, "scenes", "c.toml").unwrap(),
            "scene = \"a.toml\"\nscenes = [\n  \"b.toml\",\n  \"c.toml\",\n]\n"
        );
        assert_eq!(
            edit("scene = \"a.toml\"\nscenes = []\n", "scenes", "b.toml").unwrap(),
            "scene = \"a.toml\"\nscenes = [\"b.toml\"]\n"
        );
    }

    #[test]
    fn unlisting_is_listing_taken_back_byte_for_byte() {
        let texts = [
            "scene = \"a.toml\"\n",
            "scene = \"a.toml\"\nscripts = [\"x.luau\"]\n",
            "scene = \"a.toml\"\nscripts = [\"x.luau\", \"y.luau\"] # two\n",
            "scene = \"a.toml\"\nscripts = [\n  \"x.luau\", # first\n  \"y.luau\"\n]\n",
            "scene = \"a.toml\"\nscripts = [\n  \"x.luau\",\n  \"y.luau\",\n]\n",
        ];
        for text in texts {
            let added = edit(text, "scripts", "new.luau").unwrap();
            assert_eq!(unlist(&added, "scripts", "new.luau").unwrap(), text, "{added:?}");
        }
        // A name first or in the middle goes with its comma.
        let middle = "scene = \"a.toml\"\nscripts = [\"x.luau\", \"y.luau\", \"z.luau\"]\n";
        assert_eq!(unlist(middle, "scripts", "y.luau").unwrap(), middle.replace("\"y.luau\", ", ""));
        assert_eq!(unlist(middle, "scripts", "x.luau").unwrap(), middle.replace("\"x.luau\", ", ""));
    }

    #[test]
    fn a_missing_list_starts_under_scripts_or_the_scene() {
        let text = "# My game\nscene = \"a.toml\"   # where it starts\n\n[window]\nsize = [320, 180]\n";
        assert_eq!(
            edit(text, "scripts", "main.luau").unwrap(),
            "# My game\nscene = \"a.toml\"   # where it starts\nscripts = [\"main.luau\"]\n\n[window]\nsize = [320, 180]\n"
        );
        let with_scripts = "scene = \"a.toml\"\nscripts = [\"main.luau\"]\n";
        assert_eq!(
            edit(with_scripts, "scenes", "b.toml").unwrap(),
            "scene = \"a.toml\"\nscripts = [\"main.luau\"]\nscenes = [\"b.toml\"]\n"
        );
        assert_eq!(
            edit("scene = \"a.toml\"", "scripts", "m.luau").unwrap(),
            "scene = \"a.toml\"\nscripts = [\"m.luau\"]\n"
        );
    }

    #[test]
    fn a_name_is_a_plain_path_inside_the_project() {
        assert_eq!(plain("level2", "toml", "luau").unwrap(), "level2.toml");
        assert_eq!(plain("levels/cave.toml", "toml", "luau").unwrap(), "levels/cave.toml");
        assert_eq!(plain("ai/boss", "luau", "toml").unwrap(), "ai/boss.luau");
        for outside in ["../x", "a/../../x", "/tmp/x", "C:/x"] {
            assert!(plain(outside, "toml", "luau").unwrap_err().contains("outside the project"), "{outside}");
        }
        for odd in ["", "a b", "a//b", "a/", ".hidden", "a\\b", "ä"] {
            assert!(plain(odd, "toml", "luau").is_err(), "{odd}");
        }
        assert!(plain("main.luau", "toml", "luau").unwrap_err().contains("is not a scene"));
    }
}
