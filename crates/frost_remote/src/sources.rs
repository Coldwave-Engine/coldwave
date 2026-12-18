//! Source notes: where a file of the game came from, as the person who kept it said.
//!
//! A note is a TOML file beside the file it describes, `art/slime.png.from.toml` for
//! `art/slime.png`, and the terms a service gave are `art/slime.png.terms.txt` beside it.
//! The editor writes both when a person keeps a result from a service, and a note with
//! `by = "brought"` for every file brought in, so a file with no note was made by hand;
//! the engine never writes one and never calls a service. A note's fields, all optional:
//! `by` ("service", "brought" or "hand"), `service`, `through`, `model`, `asked`, `like`,
//! `try`, `seed`, `made`, `kept`, `terms` (the terms file's name beside the note, when it
//! is not the usual one), `licence`, `cost`, `from` (where a brought file came from),
//! `came` (`sha256:` and the file's hash as it arrived) and `changed` (the editor's list
//! of edits since).
//!
//! The engine reads the notes of the files the game loads, hashes each file as it is now,
//! and answers `assets.from` and `assets.sources` from that; `frost export` writes
//! `credits.txt` from it and warns with `W1410` of a file a service made or a person
//! brought with neither a licence in its note nor its terms saved, which `frost check` lists
//! too, with `W1411` for a note whose file is gone (renamed or deleted). A note, its lack or
//! a note that does not parse never stops a game from loading. Notes are read afresh on
//! every question, so a file edited a moment ago is `changed` at once. When the cook
//! cache exists (the asset pipeline, R5), this is its index of notes, keyed the same way.

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};
use toml::de::{DeTable, DeValue};

use crate::session::Session;
use crate::source::Source;
use frost_assets::sha256::sha256;

/// One file the game loads, with its note if it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct Sourced {
    /// The file's path from the project file's folder, with `/` between its parts.
    pub path: String,
    /// The note's path, the same way, when there is a note file.
    pub note_path: Option<String>,
    /// The note's fields as JSON, when it parsed.
    pub note: Option<Map<String, Value>>,
    /// Why the note could not be read: `FILE:LINE: what`.
    pub problem: Option<String>,
    /// The file's hash now, `sha256:…`; empty when it was not asked for or not read.
    pub hash: String,
    /// The terms file the service gave, the same way, when it is there: the one the
    /// note names beside itself, or else `NAME.EXT.terms.txt`.
    pub terms_file: Option<String>,
}

impl Sourced {
    fn text(&self, key: &str) -> String {
        let value = self.note.as_ref().and_then(|note| note.get(key));
        value.and_then(Value::as_str).unwrap_or_default().trim().to_owned()
    }

    /// The hash the note recorded of the file as it arrived, if it did.
    pub fn came(&self) -> Option<String> {
        Some(self.text("came")).filter(|came| !came.is_empty())
    }

    /// Whether the file is no longer what the note says it was when it came.
    pub fn changed(&self) -> bool {
        self.came().is_some_and(|came| !self.hash.is_empty() && came != self.hash)
    }

    /// How it was made: `service`, `brought` or `hand`. The note's own `by` when it says
    /// one; else a note that names a service is `service`, one that says where it came
    /// from `brought`; a file with no note, or a note that says neither, `hand`.
    pub fn by(&self) -> String {
        let said = self.text("by");
        if !said.is_empty() {
            return said;
        }
        match (self.text("service").is_empty(), self.text("from").is_empty()) {
            (false, _) => "service".to_owned(),
            (true, false) => "brought".to_owned(),
            (true, true) => "hand".to_owned(),
        }
    }

    /// The service that made it, as the person's connections name it; empty for none.
    pub fn service(&self) -> String {
        self.text("service")
    }

    /// The model, as the service names it; empty for none.
    pub fn model(&self) -> String {
        self.text("model")
    }

    /// The licence the note names, like "CC0-1.0"; empty for none.
    pub fn licence(&self) -> String {
        self.text("licence")
    }

    /// The terms file the service gave, as its path from the project file's folder;
    /// empty when none is there.
    pub fn terms(&self) -> String {
        self.terms_file.clone().unwrap_or_default()
    }

    /// A file a service made or a person brought with neither a licence named in its note
    /// nor the service's terms saved beside it. The engine cannot judge terms, so saved
    /// terms are enough; a file made by hand needs neither.
    pub fn unlicensed(&self) -> bool {
        self.note.is_some() && self.by() != "hand" && self.licence().is_empty() && self.terms_file.is_none()
    }

    /// `W1410`, for a file that is [`Sourced::unlicensed`].
    pub fn warning(&self) -> String {
        let how = match self.by().as_str() {
            "service" => match self.model().is_empty() {
                true => format!("was made by {}", self.service()),
                false => format!("was made by {} ({})", self.service(), self.model()),
            },
            "brought" if !self.text("from").is_empty() => {
                format!("was brought from \"{}\"", self.text("from"))
            }
            "brought" => "was brought in".to_owned(),
            _ => "came from elsewhere".to_owned(),
        };
        let note = self.note_path.as_deref().unwrap_or_default();
        format!(
            "W1410 {}: its note says it {how}, and names no licence and no terms are saved beside it. Find what the licence is before the game ships and write it in {note}, like licence = \"CC0-1.0\". The game loads and exports all the same.",
            self.path
        )
    }

    /// What `assets.from` answers.
    pub fn answer(&self) -> Value {
        json!({
            "path": self.path,
            "note": self.note.clone().map_or(Value::Null, Value::Object),
            "note_file": self.note_path,
            "hash": self.hash,
            "came": self.came(),
            "changed": self.changed(),
            "by": self.by(),
            "problem": self.problem,
        })
    }

    /// One line of `assets.sources`.
    pub fn listed(&self) -> Value {
        json!({
            "path": self.path,
            "by": self.by(),
            "service": self.service(),
            "model": self.model(),
            "licence": self.licence(),
            "terms": self.terms(),
            "noted": self.note.is_some(),
            "changed": self.changed(),
            "problem": self.problem,
        })
    }

    /// The file's lines in `credits.txt`, for a file with a note.
    fn credit(&self) -> Option<String> {
        self.note.as_ref()?;
        let mut lines = vec![self.path.clone()];
        match self.by().as_str() {
            "service" => {
                let model = Some(self.model()).filter(|model| !model.is_empty());
                let through = Some(self.text("through")).filter(|through| !through.is_empty());
                lines.push(format!(
                    "  made with {}{}{}",
                    self.service(),
                    model.map(|model| format!(", model {model}")).unwrap_or_default(),
                    through
                        .map(|through| match through.as_str() {
                            "mcp" => ", through MCP".to_owned(),
                            "connector" => ", through a connector".to_owned(),
                            other => format!(", through {other}"),
                        })
                        .unwrap_or_default(),
                ));
                let asked = self.text("asked");
                if !asked.is_empty() {
                    lines.push(format!("  asked: \"{asked}\""));
                }
            }
            "brought" => {
                let from = self.text("from");
                let brought = if from.is_empty() {
                    "  brought in".to_owned()
                } else {
                    format!("  brought from \"{from}\"")
                };
                if self.licence().is_empty() && self.terms_file.is_none() {
                    lines.push(format!("{brought}; no licence given"));
                    return Some(lines.join("\n") + "\n");
                }
                lines.push(brought);
            }
            _ => {}
        }
        match (self.licence().is_empty(), self.terms().is_empty()) {
            (false, _) => lines.push(format!("  licence: {}", self.licence())),
            (true, false) => lines.push(format!("  terms: {} (no licence named)", self.terms())),
            (true, true) if self.by() == "hand" => {}
            (true, true) => lines.push("  licence: none named".to_owned()),
        }
        Some(lines.join("\n") + "\n")
    }
}

/// `credits.txt` for an export: one entry for each file with a note, in the order the
/// game's files are listed, or nothing when no file has one.
pub fn credits(title: &str, sourced: &[Sourced]) -> Option<String> {
    let entries: Vec<String> = sourced.iter().filter_map(Sourced::credit).collect();
    if entries.is_empty() {
        return None;
    }
    Some(format!("Where the files of {title} came from, as their notes say.\n\n{}", entries.join("\n")))
}

/// The file `file` has beside it with `end` after its whole name: `NAME.EXT.from.toml`.
fn beside(file: &Path, end: &str) -> Option<PathBuf> {
    let name = file.file_name()?.to_str()?;
    Some(file.with_file_name(format!("{name}{end}")))
}

/// The note of `file`, `NAME.EXT.from.toml`, and its bytes, when there is one.
fn note_of(file: &Path, source: &Source) -> Option<(PathBuf, Vec<u8>)> {
    let note = beside(file, ".from.toml")?;
    source.raw(&note).ok().map(|bytes| (note, bytes.into_owned()))
}

/// The notes in the folders the game's `files` are in whose own file is not there: one
/// renamed or deleted without its note (`W1411`). Only on disk; a game handed over in
/// memory has no notes.
pub(crate) fn orphans(files: &[PathBuf], source: &Source) -> Vec<(PathBuf, PathBuf)> {
    if !matches!(source, Source::Disk(..)) {
        return Vec::new();
    }
    let mut folders: Vec<&Path> = files.iter().filter_map(|file| file.parent()).collect();
    folders.sort();
    folders.dedup();
    let mut orphans = Vec::new();
    for folder in folders {
        let Ok(entries) =
            std::fs::read_dir(if folder.as_os_str().is_empty() { Path::new(".") } else { folder })
        else {
            continue;
        };
        let mut notes: Vec<PathBuf> = entries.flatten().map(|entry| folder.join(entry.file_name())).collect();
        notes.sort();
        for note in notes {
            let Some(file) =
                note.to_str().and_then(|note| note.strip_suffix(".from.toml")).map(PathBuf::from)
            else {
                continue;
            };
            if !file.exists() {
                orphans.push((note, file));
            }
        }
    }
    orphans
}

/// A note's TOML as JSON: text stays text, a date and time becomes its text.
fn as_json(value: &DeValue) -> Value {
    match value {
        DeValue::String(text) => json!(text.to_string()),
        DeValue::Integer(number) => {
            i64::from_str_radix(number.as_str(), number.radix()).map_or(Value::Null, |number| json!(number))
        }
        DeValue::Float(number) => number.as_str().parse::<f64>().map_or(Value::Null, |number| json!(number)),
        DeValue::Boolean(yes) => json!(yes),
        DeValue::Datetime(when) => json!(when.to_string()),
        DeValue::Array(list) => Value::Array(list.iter().map(|item| as_json(item.get_ref())).collect()),
        DeValue::Table(table) => Value::Object(
            table.iter().map(|(key, item)| (key.get_ref().to_string(), as_json(item.get_ref()))).collect(),
        ),
    }
}

/// Reads a note, or says why it cannot be read.
fn read_note(text: &[u8], shown: &str) -> Result<Map<String, Value>, String> {
    let text = std::str::from_utf8(text).map_err(|_| format!("{shown}: the note is not text (UTF-8)"))?;
    let table = DeTable::parse(text).map_err(|error| {
        let line = error.span().map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
        format!("{shown}:{}: {}", line.unwrap_or(1), error.message())
    })?;
    let fields = table.get_ref().iter();
    Ok(fields.map(|(key, item)| (key.get_ref().to_string(), as_json(item.get_ref()))).collect())
}

/// The files of a game, each with its note: `files` as a load lists them, from `folder`.
/// Each file `hashed` says, once its note is read, is hashed as it is now: hashing every
/// picture and scene of a large game is most of an answer that holds one hash or none.
pub(crate) fn sourced(
    folder: &Path,
    files: &[PathBuf],
    source: &Source,
    hashed: &dyn Fn(&Sourced) -> bool,
) -> Vec<Sourced> {
    let shown = |path: &Path| frost_platform::slashed(path.strip_prefix(folder).unwrap_or(path));
    files
        .iter()
        .map(|file| {
            let mut sourced = Sourced {
                path: shown(file),
                note_path: None,
                note: None,
                problem: None,
                hash: String::new(),
                terms_file: None,
            };
            if let Some((note_file, bytes)) = note_of(file, source) {
                let note_path = shown(&note_file);
                match read_note(&bytes, &note_path) {
                    Ok(note) => sourced.note = Some(note),
                    Err(problem) => sourced.problem = Some(problem),
                }
                sourced.note_path = Some(note_path);
                // The terms the note names beside itself, or else the usual name.
                let named = sourced.text("terms");
                let terms = match named.is_empty() {
                    true => beside(file, ".terms.txt"),
                    false => Some(note_file.with_file_name(named)),
                };
                sourced.terms_file =
                    terms.filter(|terms| source.raw(terms).is_ok()).map(|terms| shown(&terms));
            }
            if hashed(&sourced) {
                sourced.hash = source.raw(file).map(|bytes| sha256(&bytes)).unwrap_or_default();
            }
            sourced
        })
        .collect()
}

impl Session {
    /// Every file the game loads, in the order a load lists them, with its note and its
    /// hash now: `frost export`'s credits.
    pub fn sources(&self) -> Vec<Sourced> {
        self.sources_hashing(&|_| true)
    }

    /// [`Session::sources`] with only the files `hashed` says hashed.
    pub(crate) fn sources_hashing(&self, hashed: &dyn Fn(&Sourced) -> bool) -> Vec<Sourced> {
        sourced(self.folder(), self.files(), self.source(), hashed)
    }

    /// Whether the game loaded a model by this name (a file's path, or a shape's name).
    #[cfg(feature = "render")]
    pub(crate) fn names_model(&self, name: &str) -> bool {
        self.game.painter.renderer.model_names().iter().any(|known| known == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noted(note: &str) -> Sourced {
        Sourced {
            path: "art/slime.png".to_owned(),
            note_path: Some("art/slime.png.from.toml".to_owned()),
            note: Some(read_note(note.as_bytes(), "art/slime.png.from.toml").unwrap()),
            problem: None,
            hash: sha256(b"the slime as it is"),
            terms_file: None,
        }
    }

    #[test]
    fn a_note_says_how_a_file_was_made_and_whether_it_changed_since() {
        let came = sha256(b"the slime as it came");
        let note = format!(
            "service = \"fal\"\nthrough = \"connector\"\nmodel = \"pixel-sheet\"\nasked = \"a slime, 4 frames\"\nmade = 2026-11-24T14:02:20Z\nlicence = \"\"\ntry = 2\ncame = \"{came}\"\nchanged = [\"you, 3 pixels\"]\n"
        );
        let sourced = noted(&note);
        assert_eq!(sourced.by(), "service");
        assert!(sourced.changed(), "the file is not what came");
        assert!(sourced.unlicensed(), "no licence and no terms");
        let answer = sourced.answer();
        assert_eq!(answer["note"]["made"], "2026-11-24T14:02:20Z");
        assert_eq!(answer["note"]["try"], 2);
        assert_eq!(answer["note"]["changed"][0], "you, 3 pixels", "the editor's list comes back as it is");
        assert_eq!((answer["came"].as_str(), answer["changed"].as_bool()), (Some(came.as_str()), Some(true)));
        let warning = sourced.warning();
        assert!(
            warning.starts_with("W1410 art/slime.png: its note says it was made by fal (pixel-sheet), and names no licence and no terms are saved beside it."),
            "{warning}"
        );
        // Saved terms are enough: the engine cannot judge them.
        let termed = Sourced { terms_file: Some("art/slime.png.terms.txt".to_owned()), ..noted(&note) };
        assert!(!termed.unlicensed());

        let same = noted(&format!(
            "service = \"fal\"\nlicence = \"CC0-1.0\"\ncame = \"{}\"\n",
            sha256(b"the slime as it is")
        ));
        assert!(!same.changed() && !same.unlicensed());
        assert_eq!(noted("from = \"a jam's pack\"\n").by(), "brought");
        assert_eq!(noted("by = \"brought\"\n").by(), "brought");
        assert_eq!(noted("by = \"hand\"\n").by(), "hand");
        assert!(!noted("by = \"hand\"\n").unlicensed(), "a file made by hand needs no licence");
        assert!(!noted("service = \"fal\"\n").changed(), "a note that recorded no hash never says changed");
    }

    #[test]
    fn a_note_that_does_not_parse_says_where_and_why() {
        let problem = read_note(b"service = \"fal\"\nlicence = \n", "art/slime.png.from.toml").unwrap_err();
        assert!(problem.starts_with("art/slime.png.from.toml:2: "), "{problem}");
    }

    #[test]
    fn credits_name_each_noted_file_its_service_words_and_licence() {
        let at = |path: &str, sourced: Sourced| Sourced { path: path.to_owned(), ..sourced };
        let licensed = at(
            "art/a.png",
            noted("service = \"fal\"\nmodel = \"pixel-sheet\"\nthrough = \"connector\"\nasked = \"a slime\"\nlicence = \"CC0-1.0\"\n"),
        );
        let terms = Sourced {
            terms_file: Some("art/b.png.terms.txt".to_owned()),
            ..at("art/b.png", noted("service = \"meshy\"\n"))
        };
        let brought = at("art/c.png", noted("by = \"brought\"\nfrom = \"a jam's pack\"\n"));
        let found = at("art/d.png", noted("by = \"brought\"\n"));
        let kept = at("art/e.png", noted("from = \"my old game\"\nlicence = \"MIT\"\n"));
        let hand = Sourced { note: None, note_path: None, ..noted("") };
        let text = credits("Ballast", &[licensed, terms, brought, found, kept, hand]).unwrap();
        assert_eq!(
            text,
            "Where the files of Ballast came from, as their notes say.\n\n\
             art/a.png\n  made with fal, model pixel-sheet, through a connector\n  asked: \"a slime\"\n  licence: CC0-1.0\n\n\
             art/b.png\n  made with meshy\n  terms: art/b.png.terms.txt (no licence named)\n\n\
             art/c.png\n  brought from \"a jam's pack\"; no licence given\n\n\
             art/d.png\n  brought in; no licence given\n\n\
             art/e.png\n  brought from \"my old game\"\n  licence: MIT\n"
        );
        assert_eq!(credits("Ballast", &[Sourced { note: None, note_path: None, ..noted("") }]), None);
    }
}
