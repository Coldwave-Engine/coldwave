//! `project.rename {from, to}`: a file of the game moved, with every place that names it
//! written again, as one change that `project.undo` takes back and `project.redo` makes
//! again.
//!
//! The places are the ones `project.refs` lists (`refs.rs`): strings in the project file,
//! the saved tests beside it, the scenes and the files of values, and plain strings in
//! the scripts. Each is written over where it stands, between its quotes and nowhere
//! else, in the spelling it had (`./art/hero.png` stays `./`), so every comment, blank
//! line and order stays as written. An atlas's `sheet` is a name too. What names the
//! file but cannot be written over is listed and refuses the rename (`E0467`) unless
//! `force` is given, which renames and answers those places as `left`: a script's call
//! whose argument is made as it runs, a string written with an escape, an atlas's
//! pattern (a frame is named by its file), a model's `uri`, a line of C#.
//!
//! A change is kept by the session, not by the game: the texts before and after of each
//! file written, and the moves. Undoing one puts every file back byte for byte, and is
//! refused (`E0470`), with nothing changed, when a file is no longer as the change left
//! it. The session then loads the game again from its files, as `game.reset` does.

use std::fs;
use std::path::Path;

use frost_platform::slashed;
use serde_json::{json, Value};
use toml::de::{DeTable, DeValue};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::refs::{names, on_disk, plain_of};
use crate::session::Session;

mod runs;

/// How many changes a session keeps to undo: the latest.
const KEPT: usize = 64;

/// The endings the engine reads a file by: a file keeps its own.
const KINDS: [&str; 14] =
    ["toml", "luau", "png", "jpg", "jpeg", "ktx2", "wav", "ogg", "glb", "gltf", "ttf", "otf", "wgsl", "cs"];

/// The endings of more than one part that say what a file is.
const WHOLE: [&str; 3] = [".atlas.toml", ".from.toml", ".terms.txt"];

/// One file's text before and after a change, by its path before the change's moves.
struct Rewrite {
    path: String,
    before: String,
    after: String,
}

/// One file's bytes before and after a change, by its path before the change's moves:
/// `None` where there is no file (one the change makes, or takes away).
#[derive(Clone)]
pub(crate) struct Written {
    pub(crate) path: String,
    pub(crate) before: Option<Vec<u8>>,
    pub(crate) after: Option<Vec<u8>>,
}

impl From<Rewrite> for Written {
    fn from(Rewrite { path, before, after }: Rewrite) -> Self {
        Written { path, before: Some(before.into_bytes()), after: Some(after.into_bytes()) }
    }
}

/// One change of the project's files, kept to be undone and made again.
pub(crate) struct Change {
    number: u64,
    from: String,
    to: String,
    rewrites: Vec<Written>,
    moves: Vec<(String, String)>,
    /// The folders the moves made, outermost first: an undo takes them away again.
    made: Vec<String>,
    undone: bool,
    /// A selective landing undo is a new change reversing this earlier change.
    reverses: Option<u64>,
}

/// The changes a session made to its project's files, oldest first: those undone are
/// last, and go when another change is made.
#[derive(Default)]
pub(crate) struct Journal {
    made: u64,
    changes: Vec<Change>,
}

impl Journal {
    /// Keeps a change just made, and answers its number.
    fn keep(&mut self, change: Change) -> u64 {
        // What was undone and not made again can be made again no longer.
        self.changes.retain(|kept| !kept.undone);
        self.made += 1;
        let number = change.number;
        self.changes.push(change);
        let over = self.changes.len().saturating_sub(KEPT);
        self.changes.drain(..over);
        number
    }
}

/// Removes `file` from the game as one change, with the project file rewritten
/// (`rewrite`: its path, its text before and after) when it named it: the file is moved
/// out of the game into `.frost/removed/N/`, a folder of this change's own, so that undoing
/// the change brings it back byte for byte whatever it holds. Answers the change's number
/// and where the file is kept; all of it or none.
pub(crate) fn removed(
    session: &mut Session,
    file: &str,
    rewrite: Option<(String, String, String)>,
) -> Result<(u64, String), String> {
    let folder = session.folder().to_owned();
    let free = (1u32..).find(|at| !folder.join(format!(".frost/removed/{at}")).exists()).unwrap_or(0);
    let kept = format!(".frost/removed/{free}/{file}");
    let journal = &mut session.renames;
    let mut change = Change {
        number: journal.made + 1,
        from: file.to_owned(),
        to: kept.clone(),
        rewrites: rewrite
            .into_iter()
            .map(|(path, before, after)| Rewrite { path, before, after }.into())
            .collect(),
        moves: vec![(file.to_owned(), kept.clone())],
        made: Vec::new(),
        undone: false,
        reverses: None,
    };
    change.carry(&folder, true)?;
    Ok((journal.keep(change), kept))
}

/// A place that names the file and is not written over.
struct Left {
    file: String,
    line: u32,
    text: String,
    why: &'static str,
}

/// A name to write over: in `file`, the bytes `span`, which hold `was`, become `now`.
struct Edit {
    file: String,
    line: u32,
    span: std::ops::Range<usize>,
    was: String,
    now: String,
}

/// What a rename would do, worked out with nothing changed.
struct Plan {
    from: String,
    to: String,
    edits: Vec<Edit>,
    rewrites: Vec<Rewrite>,
    moves: Vec<(String, String)>,
    left: Vec<Left>,
}

fn refuse(code: &'static str, problem: String) -> RemoteError {
    RemoteError::Rename { code, problem }
}

/// The folder a file of the game is in, from the game's folder: "" at its top.
fn folder_of(file: &str) -> &str {
    file.rfind('/').map_or("", |at| &file[..at])
}

/// `spelled`, which names `from`, as it names `to`: what it wrote before the folders
/// the two share is kept as written (`./`, its own letters' cases), the rest is `to`'s.
fn respell(spelled: &str, from: &str, to: &str) -> String {
    let lead = spelled.len() - spelled.trim_start_matches("./").len();
    let (lead, body) = spelled.split_at(lead);
    let (was, old, new): (Vec<&str>, Vec<&str>, Vec<&str>) =
        (body.split('/').collect(), from.split('/').collect(), to.split('/').collect());
    let part_for_part = was.len() == old.len()
        && was.iter().zip(&old).all(|(was, old)| was.to_lowercase() == old.to_lowercase());
    if !part_for_part {
        return format!("{lead}{to}");
    }
    let same = old.iter().zip(&new).take_while(|(old, new)| old == new).count().min(new.len() - 1);
    let parts: Vec<&str> = was[..same].iter().chain(&new[same..]).copied().collect();
    format!("{lead}{}", parts.join("/"))
}

/// `named` as a path from the game's folder with `/` between its parts, each a name: the
/// problem with it otherwise, as the end of a sentence.
fn parts_of(named: &str) -> Result<Vec<&str>, &'static str> {
    if named.is_empty() {
        return Err("is empty");
    }
    if named.starts_with('/') || named.contains(':') || named.contains('\\') || Path::new(named).is_absolute()
    {
        return Err("is not a path from the project file's folder with `/` between folders");
    }
    let parts: Vec<&str> = named.split('/').collect();
    if parts.contains(&"..") {
        return Err("leaves the project's folder (`..`)");
    }
    if parts.iter().any(|part| part.is_empty() || *part == ".") {
        return Err("is not a plain path: write it from the project file's folder, `art/hero.png`");
    }
    if matches!(parts[0], ".frost" | "export") {
        return Err("is in .frost or export, which are the engine's own");
    }
    Ok(parts)
}

/// The line (from 1) of byte `at` of `text`, and that line trimmed.
fn line_at(text: &str, at: usize) -> (u32, String) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() as u32 + 1;
    (line, text.lines().nth(line as usize - 1).unwrap_or_default().trim().to_owned())
}

/// Where `needle` is first written in `text`: its line and that line's text; line 1
/// when it is not there as written.
fn found_at(text: &str, needle: &str) -> (u32, String) {
    line_at(text, text.find(needle).unwrap_or(0))
}

/// The files beside models and atlases that name `from` by a path from their own folder,
/// which `project.refs` does not read: an atlas's `sheet` is written over, the rest left.
fn beside(folder: &Path, from: &str, to: &str, edits: &mut Vec<Edit>, left: &mut Vec<Left>) {
    let listed: Vec<String> =
        crate::source::listed(folder).into_iter().filter(|name| !name.starts_with("export/")).collect();
    let moves_folder = folder_of(from) != folder_of(to);
    for file in &listed {
        let (home, atlas, model) = (folder_of(file), file.ends_with(".atlas.toml"), file.ends_with(".gltf"));
        if !atlas && !model {
            continue;
        }
        let Ok(text) = fs::read_to_string(folder.join(file)) else { continue };
        // A name from this file's folder, as a path from the game's.
        let from_home =
            |name: &str| plain_of(&if home.is_empty() { name.to_owned() } else { format!("{home}/{name}") });
        let mut leave = |text_of: (u32, String), why| {
            left.push(Left { file: file.clone(), line: text_of.0, text: text_of.1, why });
        };
        if model {
            let Ok(Value::Object(root)) = serde_json::from_str::<Value>(&text) else { continue };
            let uris: Vec<&str> = ["buffers", "images"]
                .iter()
                .filter_map(|key| root.get(*key)?.as_array())
                .flatten()
                .filter_map(|one| one.get("uri")?.as_str())
                .filter(|uri| !uri.starts_with("data:"))
                .collect();
            if file == from && moves_folder && !uris.is_empty() {
                leave(
                    found_at(&text, uris[0]),
                    "a model reads its `uri`s from its own folder, which this changes",
                );
            }
            for uri in uris {
                if from_home(uri).is_some_and(|named| names(folder, &named, from)) {
                    leave(found_at(&text, uri), "a model's `uri`, which is not written over");
                }
            }
            continue;
        }
        let Ok(table) = DeTable::parse(&text) else { continue };
        let key =
            |name: &str| table.get_ref().iter().find(|(key, _)| key.get_ref() == name).map(|(_, item)| item);
        if file == from && moves_folder {
            leave((1, String::new()), "an atlas reads its pictures from its own folder, which this changes");
        }
        if let Some(sheet) = key("sheet") {
            let DeValue::String(spelled) = sheet.get_ref() else { continue };
            if !from_home(spelled).is_some_and(|named| names(folder, &named, from)) {
                continue;
            }
            let (line, shown) = line_at(&text, sheet.span().start);
            // Written over when the new place is under the atlas's folder still.
            let lead = if home.is_empty() { String::new() } else { format!("{home}/") };
            let plain = text[sheet.span()] == format!("\"{spelled}\"")
                || text[sheet.span()] == format!("'{spelled}'");
            match to.strip_prefix(lead.as_str()).filter(|_| plain) {
                Some(under) => edits.push(Edit {
                    file: file.clone(),
                    line,
                    span: sheet.span().start + 1..sheet.span().end - 1,
                    was: spelled.to_string(),
                    now: respell(spelled, &from[lead.len()..], under),
                }),
                None => leave(
                    (line, shown),
                    "an atlas names its sheet from its own folder, which the new place is not under",
                ),
            }
        }
        let Some(DeValue::Array(patterns)) = key("pictures").map(|item| item.get_ref()) else { continue };
        let under: Vec<&str> = listed
            .iter()
            .filter_map(|name| {
                if home.is_empty() {
                    Some(name.as_str())
                } else {
                    name.strip_prefix(home)?.strip_prefix('/')
                }
            })
            .collect();
        for pattern in patterns {
            let DeValue::String(written) = pattern.get_ref() else { continue };
            let matched = frost_assets::pattern::matching(written, under.iter().copied()).unwrap_or_default();
            if matched.iter().any(|name| from_home(name).as_deref() == Some(from)) {
                leave(
                    line_at(&text, pattern.span().start),
                    "an atlas's pattern takes it, and its frame is named by its file",
                );
            }
        }
    }
}

/// What renaming `from` to `to` would do, or why it is refused.
fn plan(session: &Session, from: &str, to: &str) -> Result<Plan, RemoteError> {
    if !matches!(session.source(), crate::source::Source::Disk(..)) {
        return Err(refuse(
            "E0469",
            "this game was handed to the server in memory (a web page), so there are no files to rename. Rename it in a game served from its folder (`frost serve`, `frost dev`).".to_owned(),
        ));
    }
    let folder = session.folder().to_owned();
    let unsafe_name = |which: &str, named: &str, problem: &str| {
        refuse("E0465", format!("`{which}` \"{named}\" {problem}. Name a file inside the game's folder by its path from the project file, like \"art/hero.png\"."))
    };
    parts_of(from).map_err(|problem| unsafe_name("from", from, problem))?;
    let new = parts_of(to).map_err(|problem| unsafe_name("to", to, problem))?;
    let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    if new.iter().any(|part| part.starts_with('.') || !part.chars().all(fits)) {
        return Err(unsafe_name("to", to, "is not a name every system and every file of the game can write: each part is letters, digits, `-`, `_` and `.`, and does not start with `.`"));
    }
    // The file as the disk names it: on a disk that does not tell cases apart, `from`
    // may be written in another.
    let Some(from) = on_disk(&folder, from) else {
        return Err(refuse("E0464", format!("there is no file \"{from}\" in the game's folder. project.refs and assets.sources name the files there are.")));
    };
    if fs::metadata(folder.join(&from)).is_ok_and(|file| file.is_dir()) {
        return Err(refuse("E0464", format!("\"{from}\" is a folder, and project.rename moves one file: rename each file in it, giving `to` in the new folder.")));
    }
    let own = slashed(session.path().strip_prefix(&folder).unwrap_or(session.path()));
    if from == own {
        return Err(refuse("E0468", format!("\"{from}\" is the game's project file, which the session and every saved test are read by: it is not renamed from inside the game. Close the game, rename it and its `.frost/accepted` folder by hand, and write the new name in each saved test's `test_of`.")));
    }
    let test = !from.contains('/')
        && from.ends_with(".toml")
        && fs::read_to_string(folder.join(&from)).ok().as_deref().and_then(crate::project::outline).is_some();
    if test && to.contains('/') {
        return Err(refuse("E0468", format!("\"{from}\" is a project file (a saved test), and every path in it is read from its own folder: it stays beside the game. Give `to` with no folder, like \"{}\".", new[new.len() - 1])));
    }
    // A file keeps its kind: the engine reads it by its ending.
    let ending = |name: &str| {
        name.rsplit('/').next().and_then(|name| name.rsplit_once('.')).map_or("", |(_, end)| end).to_owned()
    };
    let (was, now) = (ending(&from), ending(to));
    let known = |end: &str| KINDS.contains(&end.to_lowercase().as_str());
    let whole = WHOLE.iter().find(|end| from.ends_with(**end) != to.ends_with(**end));
    if let Some(end) = whole {
        let (has, lacks) = if from.ends_with(end) { (from.as_str(), to) } else { (to, from.as_str()) };
        return Err(refuse("E0466", format!("\"{has}\" ends in `{end}` and \"{lacks}\" does not: the ending says what the file is, and a rename keeps it. Give `to` the same ending.")));
    }
    if was != now && (known(&was) || known(&now)) {
        return Err(refuse("E0466", format!("\"{from}\" ends in `.{was}` and \"{to}\" in `.{now}`: the engine reads a file by its ending, and a rename changes no file's contents. Give `to` the ending `.{was}`; to make another kind of file, convert it and use project.remove on the old one.")));
    }
    if to == from {
        return Err(refuse("E0463", format!("\"{to}\" is the name the file has. Give `to` another.")));
    }
    // Free, but for the file itself in another case on a disk that takes both for one.
    let taken = |name: &str| on_disk(&folder, name).filter(|there| *there != from);
    if let Some(there) = taken(to) {
        return Err(refuse("E0463", format!("a file \"{there}\" is there already, and a rename writes over nothing. Choose another name, or take that file away first (project.remove).")));
    }
    for depth in 1..new.len() {
        let above = new[..depth].join("/");
        if fs::metadata(folder.join(&above)).is_ok_and(|file| file.is_file()) {
            return Err(refuse(
                "E0463",
                format!(
                    "\"{above}\" is a file, so nothing can be put in it as a folder. Choose another place."
                ),
            ));
        }
    }
    // What is kept beside the file under its name goes with it: its source note, and the
    // terms a service gave.
    let mut moves = vec![(from.clone(), to.to_owned())];
    let mut left = Vec::new();
    let note = format!("{from}.from.toml");
    let note_text = fs::read_to_string(folder.join(&note)).ok();
    let terms_named = note_text.as_deref().and_then(|text| {
        let table = DeTable::parse(text).ok()?;
        let (_, item) = table.get_ref().iter().find(|(key, _)| key.get_ref() == "terms")?;
        let named = item.get_ref().as_str().filter(|named| !named.trim().is_empty())?.to_owned();
        Some((line_at(text, item.span().start), named))
    });
    for end in [".from.toml", ".terms.txt"] {
        let (old, new) = (format!("{from}{end}"), format!("{to}{end}"));
        // Terms the note names by a name of its own stay where the note says.
        let stays = end == ".terms.txt" && terms_named.is_some();
        if stays || on_disk(&folder, &old).as_deref() != Some(old.as_str()) {
            continue;
        }
        if let Some(there) = taken(&new).filter(|there| *there != old) {
            return Err(refuse("E0463", format!("\"{old}\" goes with the file, and a file \"{there}\" is there already. Take that file away first.")));
        }
        moves.push((old, new));
    }
    if let Some(((line, text), _)) = terms_named.filter(|_| folder_of(&from) != folder_of(to)) {
        left.push(Left {
            file: note,
            line,
            text,
            why: "the note names its terms beside itself, and the file moves to another folder",
        });
    }
    // Every place that names it.
    let mut edits = Vec::new();
    for one in crate::refs::refs(session, &from) {
        let why = match (one.followed, &one.span) {
            (true, Some(span)) => {
                edits.push(Edit {
                    file: one.path,
                    line: one.line,
                    span: span.clone(),
                    now: respell(&one.spelled, &from, to),
                    was: one.spelled,
                });
                continue;
            }
            (true, None) => "written with an escape or over several lines",
            (false, _) => "a name made as the script runs",
        };
        left.push(Left { file: one.path, line: one.line, text: one.text, why });
    }
    beside(&folder, &from, to, &mut edits, &mut left);
    for file in session.files().iter().filter(|file| file.extension().is_some_and(|end| end == "cs")) {
        let Ok(text) = fs::read_to_string(file) else { continue };
        let name = from.rsplit('/').next().unwrap_or(&from);
        for (at, line) in text.lines().enumerate().filter(|(_, line)| line.contains(name)) {
            left.push(Left {
                file: slashed(file.strip_prefix(&folder).unwrap_or(file)),
                line: at as u32 + 1,
                text: line.trim().to_owned(),
                why: "a line of C# that writes its name, which is not read for names",
            });
        }
    }
    // Each file's text with its names written over, last first so the places hold.
    let mut rewrites: Vec<Rewrite> = Vec::new();
    edits.sort_by(|a, b| (&a.file, a.span.start).cmp(&(&b.file, b.span.start)));
    edits.dedup_by(|a, b| a.file == b.file && a.span == b.span);
    for edit in edits.iter().rev() {
        let at = match rewrites.iter().position(|one| one.path == edit.file) {
            Some(at) => at,
            None => {
                let text = fs::read_to_string(folder.join(&edit.file)).map_err(|error| {
                    RemoteError::Read { path: folder.join(&edit.file), reason: error.to_string() }
                })?;
                rewrites.push(Rewrite { path: edit.file.clone(), before: text.clone(), after: text });
                rewrites.len() - 1
            }
        };
        let text = &mut rewrites[at].after;
        if text.get(edit.span.clone()) != Some(edit.was.as_str()) {
            return Err(refuse(
                "E0467",
                format!("{} changed while its names were read: nothing was renamed. Ask again.", edit.file),
            ));
        }
        text.replace_range(edit.span.clone(), &edit.now);
    }
    rewrites.reverse();
    // What was written must read as what it was: a TOML file as TOML, the project as one.
    for one in rewrites.iter().filter(|one| one.path.ends_with(".toml")) {
        let reads = match one.path == own {
            true => crate::project::parse(&one.after).ok().flatten().is_some(),
            false => DeTable::parse(&one.after).is_ok(),
        };
        if !reads {
            return Err(refuse("E0467", format!("{} could not be edited in place: nothing was renamed. Write \"{to}\" for \"{from}\" in it by hand, then rename the file.", one.path)));
        }
    }
    Ok(Plan { from, to: to.to_owned(), edits, rewrites, moves, left })
}

/// Writes `files` (each `{path, before, after}`) as one change of the session's journal,
/// all of them or none, `from` and `to` saying where they came from: a landing of a
/// copy (`copies/land.rs`), or a `project.add` (`add.rs`: the new file, then the project
/// file). Each must be `before` on disk, or none is written. Answers
/// the change's number, or what stopped it.
pub(crate) fn landed(
    session: &mut Session,
    from: String,
    to: String,
    files: Vec<Written>,
) -> Result<u64, String> {
    let folder = session.folder().to_owned();
    let journal = &mut session.renames;
    let mut change = Change {
        number: journal.made + 1,
        from,
        to,
        rewrites: files,
        moves: Vec::new(),
        made: Vec::new(),
        undone: false,
        reverses: None,
    };
    change.carry(&folder, true)?;
    Ok(journal.keep(change))
}

impl Journal {
    /// Forgets the change that added `file` (a `project.add`: the file made and the
    /// project file naming it), once a `project.remove` took the add back by itself:
    /// there is nothing left of it to undo.
    pub(crate) fn forget_added(&mut self, file: &str) {
        let added = |change: &Change| {
            change.to == file
                && change.moves.is_empty()
                && change.rewrites.first().is_some_and(|new| new.path == file && new.before.is_none())
        };
        self.changes.retain(|change| !added(change));
    }

    /// Whether change `number` is undone now.
    pub(crate) fn undone(&self, number: u64) -> bool {
        self.changes.iter().any(|change| {
            (change.number == number && change.undone) || (change.reverses == Some(number) && !change.undone)
        })
    }

    /// The original bytes of a landing still kept and not already taken back.
    pub(crate) fn to_reverse(&self, number: u64) -> Option<Vec<Written>> {
        if self.undone(number) {
            return None;
        }
        self.changes.iter().find(|change| change.number == number).map(|change| change.rewrites.clone())
    }

    /// Connects a newly written inverse with the landing it takes back. Undoing or
    /// redoing this new change then changes the landing's reported state as well.
    pub(crate) fn reversed(&mut self, number: u64, original: u64) {
        if let Some(change) = self.changes.iter_mut().find(|change| change.number == number) {
            change.reverses = Some(original);
        }
    }
}

/// One thing done to the folder, which can be taken back.
enum Op<'a> {
    /// A file's bytes replaced, made or (with no bytes) taken away: the path, what to
    /// write, what was there.
    Write(&'a str, Option<&'a [u8]>, Option<&'a [u8]>),
    /// A file moved, from and to.
    Move(&'a str, &'a str),
}

/// Replaces a file whole or not at all: a temporary file beside it, then a rename. With
/// no bytes, takes the file away.
fn write(path: &Path, bytes: Option<&[u8]>) -> std::io::Result<()> {
    let Some(text) = bytes else {
        return match fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
    };
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".renaming");
    let temporary = Path::new(&temporary);
    fs::write(temporary, text)?;
    fs::rename(temporary, path).inspect_err(|_| {
        let _ = fs::remove_file(temporary);
    })
}

/// Does `ops` in order, all or none: one that fails takes back those before it. Answers
/// the folders it made for the moves, outermost first.
fn carry(folder: &Path, ops: &[Op]) -> Result<Vec<String>, String> {
    let mut made = Vec::new();
    let one = |op: &Op, made: &mut Vec<String>| -> Result<(), String> {
        match op {
            Op::Write(path, text, _) => {
                let parts: Vec<&str> = path.split('/').collect();
                for depth in 1..parts.len() {
                    let above = parts[..depth].join("/");
                    if text.is_some() && !folder.join(&above).is_dir() {
                        fs::create_dir(folder.join(&above))
                            .map_err(|error| format!("the folder {above} could not be made: {error}"))?;
                        made.push(above);
                    }
                }
                write(&folder.join(path), *text)
                    .map_err(|error| format!("{path} could not be written: {error}"))
            }
            Op::Move(from, to) => {
                let parts: Vec<&str> = to.split('/').collect();
                for depth in 1..parts.len() {
                    let above = parts[..depth].join("/");
                    if !folder.join(&above).is_dir() {
                        fs::create_dir(folder.join(&above))
                            .map_err(|error| format!("the folder {above} could not be made: {error}"))?;
                        made.push(above);
                    }
                }
                fs::rename(folder.join(from), folder.join(to))
                    .map_err(|error| format!("{from} could not be moved to {to}: {error}"))
            }
        }
    };
    for (done, op) in ops.iter().enumerate() {
        if let Err(problem) = one(op, &mut made) {
            for op in ops[..done].iter().rev() {
                let _ = match op {
                    Op::Write(path, _, was) => write(&folder.join(path), *was),
                    Op::Move(from, to) => fs::rename(folder.join(to), folder.join(from)),
                };
            }
            unmake(folder, &made);
            return Err(problem);
        }
    }
    Ok(made)
}

/// Takes away the folders a change made, innermost first, each only if it is empty.
fn unmake(folder: &Path, made: &[String]) {
    for above in made.iter().rev() {
        let _ = fs::remove_dir(folder.join(above));
    }
}

impl Change {
    /// Where a file of the change is once its moves are made.
    fn moved<'a>(&'a self, path: &'a str) -> &'a str {
        self.moves.iter().find(|(from, _)| from == path).map_or(path, |(_, to)| to.as_str())
    }

    /// The change made (`forward`) or taken back, all of it or none. Before anything is
    /// written every file must be as the change's other side left it, so nothing written
    /// since is lost: the first that is not is named.
    fn carry(&mut self, folder: &Path, forward: bool) -> Result<(), String> {
        let there = |name: &str| on_disk(folder, name).as_deref() == Some(name);
        for (from, to) in &self.moves {
            let (has, lacks) = if forward { (from, to) } else { (to, from) };
            // A change of case alone is one file under either name.
            let one_file = from.to_lowercase() == to.to_lowercase();
            if !there(has) {
                return Err(format!("{has} is not there any more"));
            }
            if there(lacks) || (!one_file && on_disk(folder, lacks).is_some()) {
                return Err(format!("a file {lacks} is there now"));
            }
        }
        for one in &self.rewrites {
            let (path, held) =
                if forward { (one.path.as_str(), &one.before) } else { (self.moved(&one.path), &one.after) };
            if fs::read(folder.join(path)).ok().as_ref() != held.as_ref() {
                return Err(format!("{path} has changed since"));
            }
        }
        if forward {
            let writes = self
                .rewrites
                .iter()
                .map(|one| Op::Write(&one.path, one.after.as_deref(), one.before.as_deref()));
            let moves = self.moves.iter().map(|(from, to)| Op::Move(from, to));
            self.made = carry(folder, &writes.chain(moves).collect::<Vec<_>>())?;
        } else {
            let moves = self.moves.iter().rev().map(|(from, to)| Op::Move(to, from));
            let writes = self
                .rewrites
                .iter()
                .map(|one| Op::Write(&one.path, one.before.as_deref(), one.after.as_deref()));
            carry(folder, &moves.chain(writes).collect::<Vec<_>>())?;
            unmake(folder, &self.made);
        }
        self.undone = !forward;
        Ok(())
    }
}

/// Loads the game again from its files, as they are now: what `reloaded` and `problem`
/// answer. A game that no longer loads keeps running as it was.
fn reload(session: &mut Session, answer: &mut Value) {
    let problem = session.reset().err().map(|error| error.to_string());
    answer["reloaded"] = json!(problem.is_none());
    answer["problem"] = json!(problem);
}

/// `project.rename`.
pub(crate) fn project_rename(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let flag = |name: &str| args.get(name).is_some_and(|value| value == &json!(true));
    let (dry, force) = (flag("dry"), flag("force"));
    let mut plan = plan(session, args.text("from"), args.text("to"))?;
    if !plan.left.is_empty() && !force {
        let mut places: Vec<String> =
            plan.left.iter().take(8).map(|one| format!("{}:{} ({})", one.file, one.line, one.why)).collect();
        if plan.left.len() > 8 {
            places.push(format!("and {} more", plan.left.len() - 8));
        }
        return Err(refuse(
            "E0467",
            format!(
                "nothing was renamed: \"{}\" is named where the name cannot be written over: {}. Write the name there so that it can be (a plain string), or send `force: true` to rename the file and have these answered as `left`, for you to change by hand.",
                plan.from,
                places.join(", ")
            ),
        ));
    }
    let rewrote: Vec<Value> = plan
        .edits
        .iter()
        .map(|one| json!({"file": one.file, "line": one.line, "was": one.was, "now": one.now}))
        .collect();
    let left: Vec<Value> = plan
        .left
        .iter()
        .map(|one| json!({"file": one.file, "line": one.line, "text": one.text, "why": one.why}))
        .collect();
    let moved: Vec<Value> = plan.moves.iter().map(|(from, to)| json!({"from": from, "to": to})).collect();
    // A script's or a picture's recorded runs go with its name (`rename/runs.rs`); a dry
    // run plays none, nor does a scene, whose name no checksum holds.
    let mut texts: Vec<(&str, &str)> =
        plan.edits.iter().map(|one| (one.was.as_str(), one.now.as_str())).collect();
    texts.sort_unstable();
    texts.dedup();
    // A script or a library: what keeps a `state` is a script, and the rest keep none.
    let script = plan.from.ends_with(".luau") || session.scripts().contains(&plan.from);
    let runs = match (dry, script, plan.from.ends_with(".toml") || !plan.left.is_empty()) {
        (true, _, _) | (false, false, true) => Vec::new(),
        (false, true, _) => runs::carried(session, &plan.from, &plan.to, None, &mut plan.rewrites),
        (false, false, false) => {
            runs::carried(session, &plan.from, &plan.to, Some(&texts), &mut plan.rewrites)
        }
    };
    let mut answer = json!({
        "from": plan.from, "to": plan.to, "rewrote": rewrote, "left": left, "moved": moved,
        "runs": runs, "change": null, "dry": dry, "reloaded": false, "problem": null,
    });
    if dry {
        return Ok(answer);
    }
    let folder = session.folder().to_owned();
    let journal = &mut session.renames;
    let mut change = Change {
        number: journal.made + 1,
        from: plan.from,
        to: plan.to,
        rewrites: plan.rewrites.into_iter().map(Written::from).collect(),
        moves: plan.moves,
        made: Vec::new(),
        undone: false,
        reverses: None,
    };
    change
        .carry(&folder, true)
        .map_err(|problem| refuse("E0467", format!("nothing was renamed: {problem}.")))?;
    answer["change"] = json!(journal.keep(change));
    reload(session, &mut answer);
    Ok(answer)
}

/// `project.undo`.
pub(crate) fn project_undo(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    if args.get("landing").is_some() {
        return crate::copies::undo(session, args);
    }
    step(session, args, false)
}

/// `project.redo`.
pub(crate) fn project_redo(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    step(session, args, true)
}

/// `project.undo` (`forward` false) and `project.redo`: the latest change not undone
/// taken back, or the one undone last made again.
fn step(session: &mut Session, args: &Args, forward: bool) -> Result<Value, RemoteError> {
    let (command, done) = if forward { ("project.redo", "made again") } else { ("project.undo", "undone") };
    let folder = session.folder().to_owned();
    let journal = &mut session.renames;
    let at = match forward {
        true => journal.changes.iter().position(|change| change.undone),
        false => journal.changes.iter().rposition(|change| !change.undone),
    };
    let Some(change) = at.map(|at| &mut journal.changes[at]) else {
        let none = match forward {
            true => "nothing is undone: project.redo makes again a change project.undo took back, until another change is made",
            false => "this session has made no change of the project's files that is not undone already: project.rename makes one, and answers its number as `change`",
        };
        return Err(refuse("E0470", format!("{command} changed nothing: {none}.")));
    };
    if let Some(asked) = args.get("change").and_then(Value::as_u64).filter(|asked| *asked != change.number) {
        return Err(refuse(
            "E0470",
            format!("{command} changed nothing: change {asked} is not the next to be {done}; change {} is. Changes are {done} one at a time, the latest first: leave `change` out, or send {}.", change.number, change.number),
        ));
    }
    change.carry(&folder, forward).map_err(|problem| {
        refuse("E0470", format!("{command} changed nothing: {problem}, so change {} (\"{}\" to \"{}\") cannot be {done} without losing what was written since. Put that file as it was, or make the change by hand.", change.number, change.from, change.to))
    })?;
    let wrote: Vec<&str> = change
        .rewrites
        .iter()
        .map(|one| if forward { change.moved(&one.path) } else { one.path.as_str() })
        .collect();
    let moved: Vec<Value> = change
        .moves
        .iter()
        .map(
            |(from, to)| {
                if forward {
                    json!({"from": from, "to": to})
                } else {
                    json!({"from": to, "to": from})
                }
            },
        )
        .collect();
    let mut answer = json!({
        "change": change.number, "from": change.from, "to": change.to, "wrote": wrote, "moved": moved,
        "reloaded": false, "problem": null,
    });
    // The landing log outlives these 64 full changes. Record the effect while the
    // change's link is still available, including undo/redo of a selective inverse.
    let original = change.reverses.unwrap_or(change.number);
    let undone = if change.reverses.is_some() { forward } else { !forward };
    session.copies.landing_undone(original, undone);
    reload(session, &mut answer);
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_written_again_in_the_spelling_it_had() {
        assert_eq!(respell("art/hero.png", "art/hero.png", "art/knight.png"), "art/knight.png");
        assert_eq!(respell("./art/hero.png", "art/hero.png", "art/knight.png"), "./art/knight.png");
        assert_eq!(respell("Art/Hero.PNG", "art/hero.png", "art/knight.png"), "Art/knight.png");
        assert_eq!(respell("Art/Hero.png", "art/hero.png", "pictures/hero.png"), "pictures/hero.png");
        assert_eq!(respell("./a.png", "a.png", "b.png"), "./b.png");
        assert_eq!(respell("a.png", "a.png", "art/a.png"), "art/a.png");
        // Spelled the long way round, it is written plainly.
        assert_eq!(respell("art/../art/hero.png", "art/hero.png", "art/knight.png"), "art/knight.png");
        assert_eq!(respell("art//hero.png", "art/hero.png", "art/knight.png"), "art/knight.png");
    }

    #[test]
    fn a_path_is_plain_and_inside_the_game() {
        assert!(parts_of("art/hero.png").is_ok());
        for bad in ["", "/tmp/x", "C:/x", "../x", "a/../../x", "a//b", "./a", "a\\b", ".frost/x", "export/x"]
        {
            assert!(parts_of(bad).is_err(), "{bad}");
        }
    }
}
