//! `project.refs {file}`: every place in a game that names one of its files, so that a
//! file is never renamed or removed from under what names it. The project file's lists,
//! a scene's fields (a picture, a sound, a font by its path), a saved test's `scene`
//! and `test_of`, and a script's `library`, `data`, `scene.load`, `sound.play` and
//! `music.play`, and any other plain string a script or a data file writes that is the
//! file's path. A script's call whose argument is not a literal string cannot be
//! followed without running it: it is listed as such, never guessed at.
//!
//! A name is the file however it is spelled: `./art/hero.png`, `art//hero.png`, and on a
//! disk that takes `Art/Hero.png` for the same file, that too ([`names`]).

use std::path::{Component, Path};

use frost_platform::slashed;
use serde_json::{json, Value};
use toml::de::{DeTable, DeValue};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// One place that names the file: its file and line (from 1), the line's text, and the
/// column the name begins at; `followed` false for a script's call that names a file the
/// script makes as it runs.
pub(crate) struct Ref {
    pub(crate) path: String,
    pub(crate) line: u32,
    pub(crate) column: u32,
    pub(crate) text: String,
    pub(crate) followed: bool,
    /// The name as it is written there; empty for a call that is not followed.
    pub(crate) spelled: String,
    /// The bytes of its file that are the name's text, inside its quotes, when it is
    /// written with no escape: what `project.rename` writes the new name over.
    pub(crate) span: Option<std::ops::Range<usize>>,
}

/// `spelled` as a plain path from the game's folder: `.` and empty parts dropped, `..`
/// taken with the part before it. `None` for a path that leaves the folder or starts at
/// a root.
pub(crate) fn plain_of(spelled: &str) -> Option<String> {
    if spelled.starts_with('/') || spelled.contains('\\') || spelled.contains(':') {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in spelled.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// What a folder holds, read from the disk. A game served by a bare file name (`frost serve
/// game.toml`) has the empty path for its folder, which is the folder the program runs in.
pub(crate) fn listed(folder: &Path) -> std::io::Result<std::fs::ReadDir> {
    std::fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { folder })
}

/// The file in `folder` that the plain path `named` is on this disk, by the names the
/// folders hold: `named` itself where each part is there as written, and on a disk that
/// does not tell letters' cases apart the file it opens. `None` when nothing is there.
pub(crate) fn on_disk(folder: &Path, named: &str) -> Option<String> {
    let (mut at, mut real) = (folder.to_owned(), Vec::new());
    for part in named.split('/') {
        let held: Vec<String> = listed(&at)
            .ok()?
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
            .collect();
        let name = match held.iter().find(|name| name.as_str() == part) {
            Some(name) => name.clone(),
            None => {
                // Another case of one name there, which this disk opens by this one.
                let mut alike = held.iter().filter(|name| name.to_lowercase() == part.to_lowercase());
                let (one, more) = (alike.next()?, alike.next());
                if more.is_some() || std::fs::metadata(at.join(part)).is_err() {
                    return None;
                }
                one.clone()
            }
        };
        at.push(&name);
        real.push(name);
    }
    Some(real.join("/"))
}

/// Whether `spelled`, a name as a file of the game writes it, is `file`.
pub(crate) fn names(folder: &Path, spelled: &str, file: &str) -> bool {
    if spelled == file {
        return true;
    }
    let Some(plain) = plain_of(spelled) else { return false };
    plain == file
        || (plain.to_lowercase() == file.to_lowercase() && on_disk(folder, &plain).as_deref() == Some(file))
}

/// The byte of `text` at `line` and the UTF-16 `column`, both from 1.
#[cfg(feature = "script")]
fn byte_at(text: &str, line: u32, column: u32) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let mut units = 1;
    for (at, letter) in text[start..].char_indices() {
        if units >= column {
            return Some(start + at);
        }
        units += letter.len_utf16() as u32;
    }
    (units >= column).then_some(text.len())
}

/// A file of the game named as a client names it: from the project file's folder, `/`
/// between parts, inside the folder and outside `.frost` and `export`, and there.
pub(crate) fn file_of(session: &Session, command: &str, named: &str) -> Result<String, RemoteError> {
    let refuse = |problem: String| RemoteError::BadParams { command: command.to_owned(), problem };
    let path = Path::new(named);
    let plain = !named.is_empty() && path.components().all(|part| matches!(part, Component::Normal(_)));
    let first = path.components().next().and_then(|part| part.as_os_str().to_str()).unwrap_or_default();
    if !plain || first == ".frost" || first == "export" {
        return Err(refuse(format!(
            "\"{named}\" is no file of the game: name one from the project file's folder, with `/` between folders, outside .frost and export."
        )));
    }
    if session.source.read_bytes(&session.folder().join(path)).is_err() {
        return Err(refuse(format!("there is no file \"{named}\" in the game's folder.")));
    }
    Ok(slashed(path))
}

/// The line `line` (from 1) of `text`, trimmed.
fn line_text(text: &str, line: u32) -> String {
    text.lines().nth(line.saturating_sub(1) as usize).unwrap_or_default().trim().to_owned()
}

/// Every place in the game that names `file`, the project file's first.
pub(crate) fn refs(session: &Session, file: &str) -> Vec<Ref> {
    let folder = session.folder().to_owned();
    let mut found = Vec::new();
    // The project files at the top of the folder (the game's and its saved tests), then
    // the scenes the game loads.
    let mut tomls: Vec<std::path::PathBuf> = vec![session.path().to_owned()];
    let mut beside: Vec<_> =
        listed(&folder).into_iter().flatten().flatten().map(|entry| folder.join(entry.file_name())).collect();
    beside.sort();
    for other in beside {
        let project = other.extension().is_some_and(|end| end == "toml")
            && session.source.read(&other).ok().as_deref().and_then(crate::project::outline).is_some();
        if project && !tomls.contains(&other) {
            tomls.push(other);
        }
    }
    // Then the files of values the scripts read (`data`), which may hold a name as well.
    let data = session.source.read(session.path()).ok().and_then(|text| crate::project::parse(&text).ok());
    let data = data.flatten().map(|project| project.data).unwrap_or_default();
    for scene in session.game.scene_files.iter().cloned().chain(data.iter().map(|name| folder.join(name))) {
        if !tomls.contains(&scene) {
            tomls.push(scene);
        }
    }
    for toml in &tomls {
        let Ok(text) = session.source.read(toml) else { continue };
        let path = slashed(toml.strip_prefix(&folder).unwrap_or(toml));
        in_toml(&folder, &path, &text, file, &mut found);
    }
    #[cfg(feature = "script")]
    for script in session.files().iter().filter(|file| file.extension().is_some_and(|end| end == "luau")) {
        let Ok(text) = session.source.read(script) else { continue };
        in_script(&folder, slashed(script.strip_prefix(&folder).unwrap_or(script)), &text, file, &mut found);
    }
    found
}

/// Where a Luau script names `file`: the calls that take a file, then every other plain string
/// that is its name.
#[cfg(feature = "script")]
fn in_script(folder: &Path, path: String, text: &str, file: &str, found: &mut Vec<Ref>) {
    let mut written = frost_script::syntax::files_named(text);
    for other in frost_script::syntax::texts(text) {
        if !written.iter().any(|one| (one.line, one.column) == (other.line, other.column)) {
            written.push(other);
        }
    }
    written.sort_by_key(|one| (one.line, one.column));
    for named in written {
        let (is, followed) = match &named.name {
            Some(name) => (names(folder, name, file), true),
            None => (could_name(named.how, file), false),
        };
        if is {
            let spelled = named.name.clone().unwrap_or_default();
            // Its text is the name itself between two quotes of one kind, or it is
            // written some other way (an escape, a long bracket) and is not written over.
            let span = byte_at(text, named.line, named.column).filter(|_| followed).and_then(|at| {
                let (end, quote) = (at + spelled.len(), text[..at].chars().next_back()?);
                let plain = matches!(quote, '"' | '\'')
                    && text.get(at..end) == Some(spelled.as_str())
                    && text[end..].starts_with(quote);
                plain.then_some(at..end)
            });
            found.push(Ref {
                path: path.clone(),
                line: named.line,
                column: named.column,
                text: line_text(text, named.line),
                followed,
                spelled,
                span,
            });
        }
    }
}

/// Whether a call to `how` whose argument is made as the script runs could name `file`:
/// a library is Luau, a scene and a file of values TOML, a sound a sound.
#[cfg(feature = "script")]
fn could_name(how: &str, file: &str) -> bool {
    let end = Path::new(file).extension().and_then(|end| end.to_str()).unwrap_or_default();
    match how {
        "library" => end == "luau",
        "scene.load" | "data" => end == "toml",
        "sound.play" | "music.play" => matches!(end, "wav" | "ogg" | "mp3" | "flac"),
        _ => true,
    }
}

/// Every string in the TOML `text` (the file `path`) that names `file`.
pub(crate) fn in_toml(folder: &Path, path: &str, text: &str, file: &str, found: &mut Vec<Ref>) {
    let Ok(table) = DeTable::parse(text) else { return };
    let mut at = Vec::new();
    strings(&DeValue::Table(table.get_ref().clone()), &|spelled| names(folder, spelled, file), &mut at);
    for (span, spelled) in at {
        // Past the opening quote, where the name's text begins.
        let (line, column) = place_of(text, span.start + 1);
        // Written over only as one line between two quotes with no escape in it.
        let inside = span.start + 1..span.end.saturating_sub(1);
        let quoted = |quote: &str| text[span.clone()] == format!("{quote}{spelled}{quote}");
        let span = (quoted("\"") || quoted("'")).then_some(inside);
        found.push(Ref {
            path: path.to_owned(),
            line,
            column,
            text: line_text(text, line),
            followed: true,
            spelled,
            span,
        });
    }
}

/// Every string in `value` that `wanted` takes, each with the bytes it is written in,
/// quotes and all.
fn strings(value: &DeValue, wanted: &dyn Fn(&str) -> bool, at: &mut Vec<(std::ops::Range<usize>, String)>) {
    let items: Vec<_> = match value {
        DeValue::Table(table) => table.iter().map(|(_, item)| item).collect(),
        DeValue::Array(items) => items.iter().collect(),
        _ => return,
    };
    for item in items {
        match item.get_ref() {
            DeValue::String(text) if wanted(text) => at.push((item.span(), text.to_string())),
            DeValue::String(_) => {}
            other => strings(other, wanted, at),
        }
    }
}

/// The line and the UTF-16 column, both from 1, of byte `at` of `text`.
fn place_of(text: &str, at: usize) -> (u32, u32) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() as u32 + 1;
    let start = before.rfind('\n').map_or(0, |newline| newline + 1);
    (line, before[start..].encode_utf16().count() as u32 + 1)
}

/// `project.refs`.
pub(crate) fn project_refs(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let file = file_of(session, "project.refs", args.text("file"))?;
    let refs: Vec<Value> = refs(session, &file).into_iter().map(|one| place(&one)).collect();
    Ok(json!({"file": file, "refs": refs, "read": "text", "columns": "utf16"}))
}

/// A place as a client reads it: `why` says in a word why one is not followed (`made`: a
/// name the script makes as it runs), and is null for one that is.
fn place(one: &Ref) -> Value {
    let why = (!one.followed).then_some("made");
    json!({"path": one.path, "line": one.line, "column": one.column, "text": one.text, "followed": one.followed, "why": why})
}

/// The project file's lists a file can be named in, which `project.remove {file}` takes it
/// out of.
const LISTS: [&str; 8] = ["scenes", "scripts", "libraries", "data", "images", "sounds", "fonts", "models"];

type Span = std::ops::Range<usize>;

/// Where a project file names a file outside [`LISTS`].
enum Named {
    /// As the whole value of a key: the key by its path (`input.recording`), and where
    /// the key and the value are written.
    Key(String, Span, Span),
    /// As an item of a list: the list's key by its path, where the list and each of its
    /// items are written, and which item.
    Item(String, Span, Vec<Span>, usize),
}

/// The first string in `value`, written at `span` under the key path `path`, that
/// `wanted` takes.
fn named_in(value: &DeValue, span: Span, path: &str, wanted: &dyn Fn(&str) -> bool) -> Option<Named> {
    let is = |item: &DeValue| matches!(item, DeValue::String(text) if wanted(text));
    match value {
        DeValue::Table(table) => table.iter().find_map(|(key, item)| {
            let under = match path {
                "" => key.get_ref().to_string(),
                path => format!("{path}.{}", key.get_ref()),
            };
            match is(item.get_ref()) {
                true => Some(Named::Key(under, key.span(), item.span())),
                false => named_in(item.get_ref(), item.span(), &under, wanted),
            }
        }),
        DeValue::Array(items) => items.iter().enumerate().find_map(|(at, item)| match is(item.get_ref()) {
            true => {
                Some(Named::Item(path.to_owned(), span.clone(), items.iter().map(|i| i.span()).collect(), at))
            }
            false => named_in(item.get_ref(), item.span(), path, wanted),
        }),
        _ => None,
    }
}

/// The project file `text` (the file `own`) with the first place that names `file`
/// taken out, and the key it was under: a key's whole line, or a list's item as
/// [`crate::add::unlist`] takes one. `Ok(None)` when no place names it; refused in
/// words for the scene the game starts in, and for a place that is no line of its own.
fn taken_out(folder: &Path, own: &str, text: &str, file: &str) -> Result<Option<(String, String)>, String> {
    let Ok(table) = DeTable::parse(text) else { return Ok(None) };
    let root = DeValue::Table(table.get_ref().clone());
    let wanted = |spelled: &str| names(folder, spelled, file);
    let Some(found) = named_in(&root, 0..text.len(), "", &wanted) else { return Ok(None) };
    match found {
        Named::Key(path, _, _) if path == "scene" => Err(format!(
            "`{file}` is the scene the game starts in (`scene` in {own}), and the game would not load without one. Name another scene there first."
        )),
        Named::Key(path, key, value) => {
            let start = text[..key.start].rfind('\n').map_or(0, |at| at + 1);
            let end = text[value.end..].find('\n').map_or(text.len(), |at| value.end + at + 1);
            let after = text[value.end..end].trim();
            if !text[start..key.start].trim().is_empty() || !(after.is_empty() || after.starts_with('#')) {
                let line = place_of(text, key.start).0;
                return Err(format!(
                    "`{file}` is named by `{path}` at {own}:{line}, which is not a line of its own (a table written on one line, or a dotted key): take it out there by hand."
                ));
            }
            Ok(Some((format!("{}{}", &text[..start], &text[end..]), path)))
        }
        Named::Item(path, list, items, at) => {
            let key = path.rsplit('.').next().unwrap_or_default();
            Ok(Some((crate::add::without_item(text, key, list, &items, at), path)))
        }
    }
}

/// `project.remove {file}`: removes a file of the game and takes it out of the project
/// file's lists, as one change `project.undo` takes back. With `unlist`, it is taken out
/// of the project file's other keys and lists too, where the game still loads without
/// it. Refused, with nothing changed, while anything else names it: another key of the
/// project file (its `scene`), a saved test, a scene, a script; and, unless `maybe` is
/// given, while a script's call that cannot be followed may name it.
pub(crate) fn remove_file(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let flag = |name: &str| args.get(name).is_some_and(|value| value == &json!(true));
    let (maybe, unlist) = (flag("maybe"), flag("unlist"));
    let file = file_of(session, "project.remove", args.text("file"))?;
    let refuse = |problem: String| RemoteError::Remove { problem };
    let project = session.path().to_owned();
    let folder = session.folder().to_owned();
    let own = slashed(project.strip_prefix(&folder).unwrap_or(&project));
    if file == own {
        return Err(refuse(format!(
            "`{file}` is the game's project file: it is not removed from inside it."
        )));
    }
    let text = std::fs::read_to_string(&project)
        .map_err(|error| RemoteError::Read { path: project.clone(), reason: error.to_string() })?;
    // Take it out of every list that names it; what names it then is what blocks.
    let mut edited = text.clone();
    let mut unlisted: Vec<String> = Vec::new();
    for key in LISTS {
        while let Ok(next) = crate::add::unlist(&edited, key, &file) {
            edited = next;
            unlisted.push(key.to_owned());
        }
    }
    // And, when that is asked, out of every other place of the project file.
    if unlist {
        while let Some((next, key)) = taken_out(&folder, &own, &edited, &file).map_err(refuse)? {
            if next == edited {
                break;
            }
            edited = next;
            unlisted.push(key);
        }
    }
    // What names it once the project file no longer does: the project file as edited,
    // then the rest.
    let mut left = Vec::new();
    in_toml(&folder, &own, &edited, &file, &mut left);
    let in_project = !left.is_empty();
    left.extend(refs(session, &file).into_iter().filter(|one| one.path != own));
    let said = |one: &Ref| match one.followed {
        true => format!("{}:{}", one.path, one.line),
        false => format!("{}:{} (a name made as the script runs)", one.path, one.line),
    };
    let places = left.iter().map(said).collect::<Vec<String>>().join(", ");
    if left.iter().any(|one| one.followed) {
        let way = match in_project && !unlist {
            true => format!(
                " `unlist: true` takes it out of {own} in the same change, where the game loads without it."
            ),
            false => String::new(),
        };
        return Err(refuse(format!(
            "`{file}` is named by {places}: removing it would leave that pointing at nothing. project.refs lists each place.{way}"
        )));
    }
    if !left.is_empty() && !maybe {
        return Err(refuse(format!(
            "`{file}` may be named by {places}: what a script names there is not known without running it. If none of them makes this name, send `maybe: true` to remove the file; the answer lists them."
        )));
    }
    // The edit must read back as a project file: a game that would not load is not left.
    if let Err(error) = crate::project::parse(&edited) {
        let error = RemoteError::Project { path: project.clone(), error };
        return Err(refuse(format!(
            "taking `{file}` out of {own} ({}) would leave the game unable to load: {error}",
            unlisted.join(", ")
        )));
    }
    let rewrite = (edited != text).then(|| (own.clone(), text, edited.clone()));
    let wrote: Vec<Value> = rewrite
        .iter()
        .map(|_| json!({"path": own, "sha256": frost_assets_hash(edited.as_bytes())}))
        .collect();
    let (change, kept) = crate::rename::removed(session, &file, rewrite).map_err(refuse)?;
    let maybe: Vec<Value> = left.iter().map(place).collect();
    Ok(json!({
        "file": file, "project": own, "unlisted": unlisted, "wrote": wrote,
        "maybe": maybe, "change": change, "kept": kept,
    }))
}

/// The SHA-256 of `bytes` as 64 hex digits, as `wrote` gives it everywhere.
fn frost_assets_hash(bytes: &[u8]) -> String {
    frost_assets::sha256::sha256(bytes).trim_start_matches("sha256:").to_owned()
}

#[cfg(test)]
mod tests {
    use super::taken_out;
    use std::path::Path;

    #[test]
    fn a_name_leaves_a_project_file_by_its_key_s_line_or_its_list_s_item_and_nothing_else_moves() {
        let out = |text: &str, file: &str| taken_out(Path::new("."), "game.toml", text, file);
        let text = "scene = \"a.toml\"\n\n[input]\n# The run.\nrecording = \"run.toml\" # kept by a bot\nplayers = 1\n";
        let (now, key) = out(text, "run.toml").unwrap().unwrap();
        assert_eq!(
            (now.as_str(), key.as_str()),
            ("scene = \"a.toml\"\n\n[input]\n# The run.\nplayers = 1\n", "input.recording")
        );
        assert_eq!(out(&now, "run.toml"), Ok(None));
        // An item of a list that is not one of the eight.
        let text = "scene = \"a.toml\"\n\n[extra]\nfiles = [\"x.bin\", \"y.bin\"]\n";
        let (now, key) = out(text, "x.bin").unwrap().unwrap();
        assert_eq!(
            (now.as_str(), key.as_str()),
            ("scene = \"a.toml\"\n\n[extra]\nfiles = [\"y.bin\"]\n", "extra.files")
        );
        // Refused in words: the start scene, and a place that is no line of its own.
        assert!(out(text, "a.toml").unwrap_err().contains("starts in"));
        for text in [
            "scene = \"a.toml\"\ninput = { recording = \"run.toml\" }\n",
            "scene = \"a.toml\"\ninput.recording = \"run.toml\"\n",
        ] {
            let said = out(text, "run.toml").unwrap_err();
            assert!(said.contains("game.toml:2") && said.contains("by hand"), "{said}");
        }
    }
}
