//! What a copy changed, or what a landing wrote, line by line (`copy.diff`), for an
//! editor's Landing panel: a copy's files against its base, the same files `copy.list`'s
//! `files` counts; a landing's against the files just before it, read from the texts the
//! landing log keeps (`.frost/copies/.texts`, by hash, as copies' bases are kept), so it is
//! answered after the game is served again too. One whose texts are gone is refused in
//! words (`E0551`), never guessed. Bounded: 400 lines in all, 400 characters a line, a cut
//! line marked and `truncated` said; a file that is not text gives its sizes only. Nothing
//! is written but the texts a landing keeps.

use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use super::{files, keep, refused};
use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::rename::Written;
use crate::session::Session;

/// The most lines a diff gives in all, and characters a line.
const LINES: usize = 400;
const WIDE: usize = 400;

/// The landings whose texts are kept, the most recent first: older ones are let go as each
/// lands (their log entries stay, with counts and stages), and their diff is refused. A
/// chosen number, from what it holds: about 27 KB of texts a landing of Ballast, so 256 is
/// about 7 MB in the game's `.frost`.
const LANDING_TEXTS: u64 = 256;

/// [`LANDING_TEXTS`], or in a build for measuring a party (`party-test`) what
/// `FROST_LANDING_TEXTS` says.
pub(super) fn landing_texts() -> u64 {
    #[cfg(feature = "party-test")]
    if let Some(most) = std::env::var("FROST_LANDING_TEXTS").ok().and_then(|most| most.parse().ok()) {
        return most;
    }
    LANDING_TEXTS
}

/// How many landings' texts this session keeps: [`landing_texts`], or what a test of this
/// crate set (`Copies::texts_kept`).
fn kept_landings(session: &Session) -> u64 {
    session.copies.texts_kept.unwrap_or_else(landing_texts)
}

/// Lets go of the texts of every landing but the most recent [`landing_texts`]: their log
/// entries are marked `pruned`, the log written again, and the store swept.
pub(super) fn prune(session: &mut Session) {
    let most = kept_landings(session);
    let log = &mut session.copies.log;
    let oldest = log.landed.saturating_sub(most);
    let mut pruned = false;
    for entry in log.entries.iter_mut() {
        if entry.landing.is_some_and(|landing| landing <= oldest) && entry.texts.is_array() {
            entry.texts = json!("pruned");
            pruned = true;
        }
    }
    if !pruned {
        return;
    }
    let home = session.folder().to_owned();
    session.copies.log.save(&home.join(keep::LOG));
    if let Some(kept) = session.copies.kept.clone() {
        files::sweep(&kept, &kept.join(keep::TEXTS));
    }
}

/// Past this many pairs of lines a file is one change, not matched line by line.
const PAIRS: usize = 1 << 22;

fn text(bytes: Option<&[u8]>) -> Option<&str> {
    match bytes {
        None => Some(""),
        Some(bytes) => std::str::from_utf8(bytes).ok().filter(|text| !text.contains('\0')),
    }
}

/// Each line of `old` and `new` as kept (' '), taken away ('-') or put in ('+'), in order:
/// by the longest run of lines both keep.
fn ops<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(char, &'a str)> {
    let first = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let most = old.len().min(new.len()) - first;
    let last = old.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    let (was, is) = (&old[first..old.len() - last], &new[first..new.len() - last]);
    let mut found: Vec<(char, &str)> = old[..first].iter().map(|line| (' ', *line)).collect();
    if was.len().saturating_mul(is.len()) <= PAIRS && !was.is_empty() && !is.is_empty() {
        let width = is.len() + 1;
        let mut longest = vec![0u32; (was.len() + 1) * width];
        for i in (0..was.len()).rev() {
            for j in (0..is.len()).rev() {
                longest[i * width + j] = match was[i] == is[j] {
                    true => longest[(i + 1) * width + j + 1] + 1,
                    false => longest[(i + 1) * width + j].max(longest[i * width + j + 1]),
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < was.len() || j < is.len() {
            if i < was.len() && j < is.len() && was[i] == is[j] {
                found.push((' ', was[i]));
                (i, j) = (i + 1, j + 1);
            } else if j < is.len()
                && (i == was.len() || longest[i * width + j + 1] >= longest[(i + 1) * width + j])
            {
                found.push(('+', is[j]));
                j += 1;
            } else {
                found.push(('-', was[i]));
                i += 1;
            }
        }
    } else {
        found.extend(was.iter().map(|line| ('-', *line)));
        found.extend(is.iter().map(|line| ('+', *line)));
    }
    found.extend(old[old.len() - last..].iter().map(|line| (' ', *line)));
    found
}

/// The lines added and taken away between two texts.
pub(super) fn counts(old: &str, new: &str) -> (usize, usize) {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let all = ops(&old, &new);
    (all.iter().filter(|(op, _)| *op == '+').count(), all.iter().filter(|(op, _)| *op == '-').count())
}

/// One file of a diff, its lines taken from `left` (and `truncated` set) as they are given.
fn file(
    path: &str,
    before: Option<&[u8]>,
    after: Option<&[u8]>,
    context: usize,
    left: &mut usize,
    truncated: &mut bool,
) -> Value {
    let (Some(old), Some(new)) = (text(before), text(after)) else {
        let size = |bytes: Option<&[u8]>| bytes.map(<[u8]>::len);
        return json!({"path": path, "added": size(after), "removed": size(before), "binary": true, "hunks": []});
    };
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let all = ops(&old, &new);
    let added = all.iter().filter(|(op, _)| *op == '+').count();
    let removed = all.iter().filter(|(op, _)| *op == '-').count();
    // Which lines a hunk shows: each change and `context` lines either side.
    let shown: Vec<bool> = (0..all.len())
        .map(|at| {
            (at.saturating_sub(context)..(at + context + 1).min(all.len())).any(|near| all[near].0 != ' ')
        })
        .collect();
    let mut hunks = Vec::new();
    let (mut old_at, mut new_at) = (1, 1);
    let mut at = 0;
    while at < all.len() {
        if !shown[at] {
            match all[at].0 {
                ' ' => (old_at, new_at) = (old_at + 1, new_at + 1),
                '-' => old_at += 1,
                _ => new_at += 1,
            }
            at += 1;
            continue;
        }
        let (old_from, new_from) = (old_at, new_at);
        let mut lines = Vec::new();
        while at < all.len() && shown[at] {
            let (op, line) = all[at];
            match op {
                ' ' => (old_at, new_at) = (old_at + 1, new_at + 1),
                '-' => old_at += 1,
                _ => new_at += 1,
            }
            if *left == 0 {
                *truncated = true;
            } else {
                *left -= 1;
                let cut = line.chars().count() > WIDE;
                let text: String = line.chars().take(WIDE).collect();
                *truncated |= cut;
                let mut one = json!({"op": op.to_string(), "text": text});
                if cut {
                    one["cut"] = json!(true);
                }
                lines.push(one);
            }
            at += 1;
        }
        if !lines.is_empty() {
            hunks.push(json!({"old_from": old_from, "new_from": new_from, "lines": lines}));
        }
    }
    json!({"path": path, "added": added, "removed": removed, "binary": false, "hunks": hunks})
}

/// Keeps the texts of what a landing wrote, each once by hash in `store`, and answers what
/// the landing log keeps of each file: `{path, before, after}` (hashes, null for none) and,
/// for a file that is not text, `binary` with its sizes.
pub(super) fn keep_texts(store: &Path, writes: &[Written]) -> Value {
    let _ = fs::create_dir_all(store);
    let keep = |bytes: &Option<Vec<u8>>| -> Option<String> {
        let bytes = bytes.as_deref()?;
        let name = format!("{:016x}", files::hash(bytes));
        let file = store.join(&name);
        if !file.is_file() {
            let written = file.with_extension("new");
            if fs::write(&written, bytes).is_err() || fs::rename(&written, &file).is_err() {
                return Some("lost".to_owned());
            }
        }
        Some(name)
    };
    let found: Vec<Value> = writes
        .iter()
        .map(|one| match (text(one.before.as_deref()), text(one.after.as_deref())) {
            (Some(_), Some(_)) => json!({"path": one.path, "before": keep(&one.before), "after": keep(&one.after)}),
            _ => json!({"path": one.path, "binary": true, "before": one.before.as_ref().map(Vec::len), "after": one.after.as_ref().map(Vec::len)}),
        })
        .collect();
    json!(found)
}

/// The files of a log's entry with each one's lines added and taken away beside it.
pub(super) fn counted(files: &Value, counts: &[(String, Value, Value)]) -> Value {
    let found: Vec<Value> = files
        .as_array()
        .into_iter()
        .flatten()
        .map(|file| {
            let mut file = file.clone();
            if let Some((_, added, removed)) =
                counts.iter().find(|(path, ..)| file["path"].as_str() == Some(path))
            {
                file["added"] = added.clone();
                file["removed"] = removed.clone();
            }
            file
        })
        .collect();
    json!(found)
}

/// The stages a test answered, as the log keeps them: `{name, passes, line}` each.
pub(super) fn stages(test: &Value) -> Value {
    let found: Vec<Value> = test["stages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|stage| json!({"name": stage["name"], "passes": stage["passes"], "line": stage["line"]}))
        .collect();
    json!(found)
}

/// `copy.diff`.
pub(crate) fn diff(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    keep::look(session);
    let context = args.get("context").and_then(Value::as_u64).unwrap_or(0).min(3) as usize;
    let (mut left, mut truncated) = (LINES, false);
    let kept = session.copies.kept.clone().unwrap_or_default();
    let store = kept.join(keep::TEXTS);
    if let Some(landing) = args.get("landing").and_then(Value::as_u64) {
        let gone = |why: String| refused("E0551", format!("copy.diff of landing {landing}: {why}"));
        let entry =
            session.copies.log.entries.iter().find(|entry| entry.landing == Some(landing)).ok_or_else(
                || gone(format!("there is no such landing: the game has {}.", session.copies.log.landed)),
            )?;
        if entry.texts == json!("pruned") {
            return Err(gone(format!(
                "it is past what is kept: the texts of the most recent {} landings are kept, and this one's were let go as later ones landed. Its counts and stages stay in copy.landed.",
                kept_landings(session)
            )));
        }
        if entry.texts.is_null() {
            return Err(gone("its log entry keeps no texts (it landed before the engine kept them): what it wrote cannot be shown.".into()));
        }
        let read = |hash: &Value| -> Result<Option<Vec<u8>>, RemoteError> {
            match hash.as_str() {
                None => Ok(None),
                Some(hash) => fs::read(store.join(hash)).map(Some).map_err(|_| {
                    gone(format!(
                        "the text it kept ({hash}) is no longer in {}; what it wrote cannot be shown.",
                        frost_platform::slashed(&store)
                    ))
                }),
            }
        };
        let mut found = Vec::new();
        for one in entry.texts.as_array().into_iter().flatten() {
            let path = one["path"].as_str().unwrap_or_default();
            if one["binary"] == json!(true) {
                found.push(json!({"path": path, "added": one["after"], "removed": one["before"], "binary": true, "hunks": []}));
                continue;
            }
            let (before, after) = (read(&one["before"])?, read(&one["after"])?);
            found.push(file(path, before.as_deref(), after.as_deref(), context, &mut left, &mut truncated));
        }
        let undone = match entry.earlier {
            true => Value::Null,
            false => json!(entry.undone),
        };
        return Ok(
            json!({"landing": landing, "copy": entry.copy, "files": found, "truncated": truncated, "undone": undone}),
        );
    }
    let Some(name) = super::whose(session, args, "copy.diff")? else {
        return Err(RemoteError::BadParams {
            command: "copy.diff".into(),
            problem: "name a copy (copy) or a landing (landing): copy.list and copy.landed name them.".into(),
        });
    };
    super::stage::settle(session);
    keep::known(session, &name, "copy.diff")?;
    let copy = session.copies.all.iter().find(|copy| copy.name == name).expect("known");
    let Some(base) = keep::whole(&kept, copy) else {
        return Err(refused("E0551", format!("copy.diff of the copy \"{name}\": its base is not known.")));
    };
    let (changed, _) = base.changed(&copy.work());
    let mut found = Vec::new();
    for one in changed {
        let path = one["path"].as_str().unwrap_or_default().to_owned();
        let before = base.file(&path).and_then(|(_, text)| text.map(|text| text.as_bytes().to_vec()));
        let had = base.file(&path).is_some();
        let after = copy.work().read(&path);
        // A file of the base that is not text: only its hash is kept, so its sizes.
        if had && before.is_none() {
            found.push(json!({"path": path, "added": after.as_ref().map(Vec::len), "removed": null, "binary": true, "hunks": []}));
            continue;
        }
        found.push(file(&path, before.as_deref(), after.as_deref(), context, &mut left, &mut truncated));
    }
    Ok(json!({"copy": name, "files": found, "truncated": truncated}))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::{json, Map, Value};

    use super::super::land::Entry;
    use crate::catalogue::Args;
    use crate::session::Session;

    /// A landing of the log with one file's texts, kept in the store, as a landing keeps them.
    fn landed(session: &mut Session, number: u64, store: &Path) -> Entry {
        let (before, after) = (format!("a = {number}\n"), format!("a = {}\n", number + 1));
        let hash = |text: &str| format!("{:016x}", super::files::hash(text.as_bytes()));
        std::fs::create_dir_all(store).unwrap();
        for text in [&before, &after] {
            std::fs::write(store.join(hash(text)), text).unwrap();
        }
        session.copies.log.landed = number;
        Entry {
            n: number,
            landing: Some(number),
            copy: format!("c{number}"),
            who: None,
            about: String::new(),
            files: json!([{"path": "a.toml", "from": 1, "to": 1, "added": 1, "removed": 1}]),
            says: Vec::new(),
            first: json!([]),
            line: String::new(),
            by: "the person",
            at: 0,
            tests: (1, 0),
            change: None,
            earlier: false,
            undone: false,
            texts: json!([{"path": "a.toml", "before": hash(&before), "after": hash(&after)}]),
            stages: json!([{"name": "loads", "passes": true, "line": "the change loads"}]),
        }
    }

    fn diff(session: &mut Session, landing: u64) -> Result<Value, crate::error::RemoteError> {
        let params: Map<String, Value> = json!({"landing": landing}).as_object().unwrap().clone();
        super::diff(session, &Args::of(&params))
    }

    #[test]
    fn the_texts_of_the_most_recent_landings_are_kept_and_an_older_one_s_diff_says_so() {
        let root =
            frost_platform::test_folder().join(format!("frost_remote_texts_kept_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/2d");
        for name in ["game.toml", "demo.toml", "demo.luau"] {
            std::fs::copy(fixture.join(name), root.join(name)).unwrap();
        }
        let mut session = Session::load(&root.join("game.toml")).unwrap();
        super::keep::look(&mut session);
        let store = session.copies.kept.clone().unwrap().join(super::keep::TEXTS);
        session.copies.texts_kept = Some(2);
        for number in 1..=3 {
            let entry = landed(&mut session, number, &store);
            session.copies.log.entries.push(entry);
            super::prune(&mut session);
        }
        // The two most recent are answered; the first is past what is kept, said in words.
        assert_eq!(diff(&mut session, 3).unwrap()["files"][0]["added"], 1);
        assert_eq!(diff(&mut session, 2).unwrap()["files"][0]["removed"], 1);
        let refused = diff(&mut session, 1).unwrap_err().to_string();
        assert!(refused.starts_with("E0551") && refused.contains("the most recent 2 landings"), "{refused}");
        // Its entry stays with its counts and stages, its texts marked and gone from the store.
        let first = &session.copies.log.entries[0];
        assert_eq!((&first.texts, first.stages.as_array().unwrap().len()), (&json!("pruned"), 1));
        assert_eq!(first.files[0]["added"], 1);
        assert!(!store.join(format!("{:016x}", super::files::hash(b"a = 1\n"))).exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
