//! An export's .NET load, kept. An export of a game in C# loads it as `frost run` does: each
//! script compiled and loaded under .NET and its `OnScene` run, which a game of 300 scripts
//! pays some ten seconds of a processor for. What the export then asks of the scripts is
//! what they are (their texts, for the walk) and what the load said (its warnings): nothing
//! it exports comes from the world a script's `OnScene` left (`frost_remote`'s
//! `session/recall.rs` holds that by test). So an export that succeeded keeps a record of
//! those answers under a key of everything the load is made from, and the next export with
//! the same key holds its scripts as text ([`CsharpHost::defer`]) and takes its answers
//! from the record: no script is compiled, loaded or run. An export that takes the scripts
//! to Fusion then starts no .NET at all; one that has .NET compile them ahead of time
//! (`ship.rs`, `web.rs`, which read the scripts' names and texts alone) starts the SDK for
//! that, as it always did, and its compile is kept by `kept.rs`.
//!
//! WHY A HIT CANNOT TURN A REFUSAL INTO AN EXPORT. A load refuses a script that does not
//! compile, an `OnScene` that throws or writes what the engine refuses. A record is written
//! only after an export whose load did none of that, and its key covers every text and
//! file the load read, the folders it listed, the paths it found absent, the environment
//! and the SDK: the same key is the same load, which succeeded. `FROST_CSHARP_RECALL_CHECK=1`
//! loads for real beside every hit and fails on any difference, a refusal among them.
//!
//! THE SDK, without starting a process. The key has what decides which SDK a real start
//! takes: `DOTNET_*` and `PATH` by value, every folder of `PATH` looked in for `dotnet`
//! (absent, or the file's size and time), and every `global.json` from the game's folder
//! up (absent, or its bytes). The record has the SDK's own answer from the last real start
//! (the program, the compiler, the reference assemblies and the engine's compiled C# it
//! found, and the folders of SDKs, hosts, packs and runtimes it chose from), each path with
//! its size and time or its listing: a hit whose any one differs is a miss.
//!
//! WHAT IS KEPT: one file, `record`, in `FROST_CACHE/frost-csharp/loads/kept/KEY/`, written
//! whole or not at all and let go as `kept.rs` lets go. A record that is not whole, not of
//! this key, or names a walk no longer kept is a miss, never an error.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::{emitted, fusion, kept, sdk, CsharpHost, RUNTIME};
use crate::ScriptError;

/// What a host that holds its scripts as text says when .NET is asked of it.
pub(super) const UNRECORDED: &str = "this export's load was taken from its record, which has no answer for this: clear `FROST_CACHE/frost-csharp/loads` and export again (an engine's mistake: please report it)";

/// The first line of a record.
const HEADER: &str = "frost-recall 1";

/// A walk as a record names it: each script by name with the folder its walk is kept in.
type Named = Vec<(String, PathBuf)>;

/// A script loaded or held: its name, and its place in the host's versions.
pub(super) struct Loaded {
    pub(super) name: String,
    pub(super) version: u32,
}

/// A host's part in keeping its load.
#[derive(Default)]
pub(super) struct Recall {
    /// The scripts are held as text: nothing is compiled, loaded or run ([`CsharpHost::defer`]).
    pub(super) deferred: bool,
    /// The scripts held, by name with their place in the host's versions.
    held: Vec<(String, u32)>,
}

impl CsharpHost {
    /// Holds the scripts this host is given as text from now on: no SDK is found, nothing
    /// is compiled or loaded and no `OnScene` runs. Only an export does this, to see
    /// whether it can take its load from a record ([`CsharpHost::recall`]). Such a host
    /// walks nothing but from that record; it compiles ahead of time from the texts.
    pub fn defer(&mut self) {
        self.recall.deferred = true;
    }

    /// Whether the scripts are held as text ([`CsharpHost::defer`]).
    pub fn deferred(&self) -> bool {
        self.recall.deferred
    }

    /// The deferred `settle`: the scripts kept as versions, as a load would number them.
    pub(super) fn hold(&mut self) -> Result<(), ScriptError> {
        if !self.recall.held.is_empty() {
            return Ok(());
        }
        let named = self.waiting.iter().map(|(name, _)| name.clone());
        self.calls.files = named.chain(self.libraries.iter().map(|(name, _)| name.clone())).collect();
        for (name, source) in &self.waiting {
            self.versions.push((name.clone(), Rc::from(source.as_str()), 0));
            self.recall.held.push((name.clone(), (self.versions.len() - 1) as u32));
        }
        Ok(())
    }

    /// [`CsharpHost::loaded`], each script owning its name.
    pub(super) fn loaded_by_name(&self) -> Vec<Loaded> {
        let loaded = self.loaded().into_iter();
        loaded.map(|(name, version)| Loaded { name: name.to_owned(), version }).collect()
    }

    /// The scripts loaded, or held, by name with their version, in load order.
    pub(super) fn loaded(&self) -> Vec<(&str, u32)> {
        let scripts = self.scripts.iter().map(|script| (script.name.as_str(), script.version));
        scripts.chain(self.recall.held.iter().map(|(name, version)| (name.as_str(), *version))).collect()
    }

    /// What this host adds to the key of a kept load: this `frost`, each script and library
    /// with its text, the schema, the library compiled ahead of time a load would look for
    /// beside the game, the environment, and what decides the SDK. Each part a name and bytes.
    pub fn recall_parts(&self) -> Vec<(String, Vec<u8>)> {
        let mut parts = vec![("frost".to_owned(), emitted::engine().as_bytes().to_vec())];
        for (name, version) in self.loaded() {
            parts.push((format!("script {name}"), self.versions[version as usize].1.as_bytes().to_vec()));
        }
        for (name, text) in &self.libraries {
            parts.push((format!("library {name}"), text.as_bytes().to_vec()));
        }
        parts.push(("schema".to_owned(), self.schema.as_bytes().to_vec()));
        if let Some(folder) = &self.folder {
            let beside = folder.join(super::native_name());
            parts
                .push((format!("probed {}", super::slashed(&beside)), fs::read(&beside).unwrap_or_default()));
            parts.push(("there".to_owned(), vec![u8::from(beside.exists())]));
            // `global.json` from the game's folder up: which SDK `dotnet` takes there.
            for above in folder.ancestors() {
                let file = above.join("global.json");
                parts.push((format!("probed {}", super::slashed(&file)), probed(&file)));
            }
        }
        let mut said: Vec<(String, String)> = std::env::vars_os()
            .filter_map(|(name, value)| {
                Some((name.into_string().ok()?, value.to_string_lossy().into_owned()))
            })
            .filter(|(name, _)| read_by_load(name))
            .collect();
        said.sort();
        for (name, value) in &said {
            parts.push((format!("env {name}"), value.as_bytes().to_vec()));
        }
        // The `dotnet` a load's `dotnet --list-runtimes` would run: each folder of the path
        // looked in, up to the first that has one.
        for folder in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            let dotnet = folder.join(format!("dotnet{}", std::env::consts::EXE_SUFFIX));
            let stamp = stamp(&dotnet);
            parts.push((format!("probed {}", super::slashed(&dotnet)), stamp.clone().into_bytes()));
            if stamp != "absent" {
                break;
            }
        }
        parts
    }

    /// The record of this host's load after an export that succeeded: none when the
    /// scripts were held or no SDK was started.
    pub fn record(&self) -> Option<String> {
        if self.recall.deferred || self.loaded().is_empty() {
            return None;
        }
        let started = RUNTIME.get()?.as_ref().ok()?;
        let mut lines = vec![HEADER.to_owned()];
        for path in sdk_answer(started) {
            lines.push(format!("sdk\t{}\t{}", escaped(&path.to_string_lossy()), stamp(&path)));
        }
        for warning in self.warnings() {
            lines.push(format!("warning\t{}", escaped(&warning)));
        }
        for walk in self.walks.borrow().iter() {
            lines.push(format!("walk\t{}", u8::from(walk.marked())));
            for ((name, _), folder) in walk.scripts.iter().zip(&walk.folders) {
                lines.push(format!("in\t{}\t{}", escaped(name), escaped(&folder.to_string_lossy())));
            }
        }
        Some(lines.join("\n") + "\n")
    }

    /// Takes the load from `record`: its warnings, and each walk read back from the
    /// folders it names. False, with the host as it was, when the record is not whole, the
    /// SDK is not what it was, or a walk is no longer kept.
    pub fn recall(&mut self, record: &str) -> bool {
        let Some(rest) = record.strip_prefix(HEADER).and_then(|rest| rest.strip_prefix('\n')) else {
            return false;
        };
        if !record.ends_with('\n') {
            return false;
        }
        let (mut warnings, mut walks): (Vec<String>, Vec<(bool, Named)>) = Default::default();
        for line in rest.lines() {
            let fields: Vec<String> = line.split('\t').map(unescaped).collect();
            match fields.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                ["sdk", path, was] if stamp(Path::new(path)) == was => {}
                ["warning", warning] => warnings.push(warning.to_owned()),
                ["walk", marked @ ("0" | "1")] => walks.push((marked == "1", Vec::new())),
                ["in", name, folder] if !walks.is_empty() => {
                    walks.last_mut().expect("a walk").1.push((name.to_owned(), PathBuf::from(folder)))
                }
                _ => return false,
            }
        }
        let mut made = Vec::new();
        for (marked, named) in walks {
            let mut walked = Vec::new();
            for (name, folder) in &named {
                match fusion::read(folder, name) {
                    Ok(trees) if folder.join("used").is_file() => walked.push(trees),
                    _ => return false,
                }
                let used = fs::File::options().write(true).open(folder.join("used"));
                let _ = used.and_then(|file| file.set_modified(std::time::SystemTime::now()));
            }
            let folders = named.iter().map(|(_, folder)| folder.clone()).collect();
            let walk = fusion::Walk::of(self, marked, walked, folders);
            let names = walk.scripts.iter().map(|(name, _)| name);
            if !names.eq(named.iter().map(|(name, _)| name)) {
                return false;
            }
            made.push(walk);
        }
        self.warnings = warnings;
        self.calls.renamed.clear();
        self.walks.borrow_mut().extend(made);
        true
    }

    /// What this host, which took its load from a record, answers otherwise than `real`,
    /// the same game loaded for real: the scripts and their texts, the schema, the
    /// warnings and every walk the record holds. One line each; none when they agree.
    pub fn recall_differs(&self, real: &CsharpHost) -> Vec<String> {
        let mut differs = Vec::new();
        let texts = |host: &CsharpHost| -> Vec<(String, String)> {
            let loaded = host.loaded().into_iter();
            loaded
                .map(|(name, version)| (name.to_owned(), host.versions[version as usize].1.to_string()))
                .collect()
        };
        if texts(self) != texts(real) {
            differs.push("the scripts, or their texts".to_owned());
        }
        if self.schema != real.schema {
            differs.push("the schema".to_owned());
        }
        if self.fusion_marked() != real.fusion_marked() {
            differs.push("the scripts marked for Fusion".to_owned());
        }
        if self.absent() != real.absent() {
            differs.push("what the scripts name that a page has not (W0316)".to_owned());
        }
        if [true, false].map(|fusion| self.web_beside(fusion))
            != [true, false].map(|fusion| real.web_beside(fusion))
        {
            differs.push("whether .NET goes beside a web player".to_owned());
        }
        if self.warnings() != real.warnings() {
            differs.push(format!(
                "the warnings: {:?} where a load says {:?}",
                self.warnings(),
                real.warnings()
            ));
        }
        for walk in self.walks.borrow().iter() {
            let recalled =
                walk.scripts.iter().map(|(name, _)| name.as_str()).zip(walk.walked.iter().cloned());
            let recalled: Vec<(&str, Result<String, String>)> = recalled.collect();
            match real.walked(walk.marked()) {
                Ok(walked) if walked == recalled => {}
                Ok(_) => differs.push(format!("the walk (marked: {})", walk.marked())),
                Err(error) => differs.push(format!("the walk, which a load refuses: {error}")),
            }
        }
        differs
    }

    /// The record kept under `key`, read: none when there is none.
    pub fn recalled(key: &str) -> Option<String> {
        let kept = loads().join("kept").join(key);
        let record = fs::read_to_string(kept.join("record")).ok()?;
        let used = fs::File::options().write(true).open(kept.join("used"));
        let _ = used.and_then(|file| file.set_modified(std::time::SystemTime::now()));
        Some(record)
    }

    /// Keeps `record` under `key`, whole or not at all, and lets go of the oldest as `kept.rs`
    /// does.
    pub fn keep_recalled(key: &str, record: &str) {
        let at = loads().join("kept");
        let kept = at.join(key);
        let making = frost_platform::beside(&kept);
        let written = fs::create_dir_all(&making)
            .and_then(|()| fs::write(making.join("record"), record))
            .and_then(|()| fs::write(making.join("used"), ""));
        // A record kept under the key was not taken: it is not whole, or not this load's.
        let _ = frost_platform::take_away(&kept);
        match written {
            Ok(()) => drop(frost_platform::put_whole(&making, &kept)),
            Err(_) => drop(fs::remove_dir_all(&making)),
        }
        kept::prune(&at, 128);
    }

    /// The key of a kept load: 128 bits of FNV-1a over every part, by name and bytes.
    pub fn recall_key(parts: &[(String, Vec<u8>)]) -> String {
        let mut key: u128 = 0x6C62_272E_07BB_0142_62B8_2175_6295_C58D;
        for (name, bytes) in parts {
            for bytes in [name.as_bytes(), bytes] {
                for &byte in bytes.iter().chain(&(bytes.len() as u64).to_le_bytes()) {
                    key = (key ^ u128::from(byte)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013B);
                }
            }
        }
        format!("{key:032x}")
    }
}

/// Where kept loads are.
fn loads() -> PathBuf {
    sdk::work().join("loads")
}

/// Whether a load reads the variable `name`: `sdk.rs`, `ahead.rs`, `web.rs`, `machine.rs`,
/// `phone.rs` and `kept.rs` read `FROST_*`, `DOTNET_*`, `PATH`, `HOME`, `USERPROFILE`,
/// `NUGET_PACKAGES`, `CC` and the temporary folder's `TMPDIR`; .NET itself reads `DOTNET_*`
/// and `COMPlus_*`, and runs with invariant culture (the locale's are kept all the same).
/// The checking mode's own variable is not: a check is of the same load.
fn read_by_load(name: &str) -> bool {
    let named = ["PATH", "HOME", "USERPROFILE", "NUGET_PACKAGES", "CC", "TMPDIR", "LANG"];
    // .NET's diagnostic socket is turned off by the start itself (`sdk.rs`).
    !["FROST_CSHARP_RECALL_CHECK", "DOTNET_EnableDiagnostics_IPC"].contains(&name)
        && (name.starts_with("FROST_")
            || name.starts_with("DOTNET_")
            || name.starts_with("COMPlus_")
            || name.starts_with("LC_")
            || named.contains(&name))
}

/// The SDK as a real start found it: each path whose size and time, or listing, a record
/// holds.
fn sdk_answer(started: &sdk::Started) -> Vec<PathBuf> {
    let root = started.dotnet.parent().unwrap_or(Path::new("")).to_owned();
    let engine = started.generator.parent().unwrap_or(Path::new("")).to_owned();
    vec![
        started.dotnet.clone(),
        started.compiler.clone(),
        started.references.clone(),
        started.generator.clone(),
        started.framework.clone(),
        engine.join("Coldwave.Host.dll"),
        engine.join("Coldwave.Host.runtimeconfig.json"),
        engine.join("compiler.txt"),
        engine.join("fusion/Export.dll"),
        engine.join("fusion/driver.txt"),
        root.join("sdk"),
        root.join("host/fxr"),
        root.join("packs/Microsoft.NETCore.App.Ref"),
        root.join("shared/Microsoft.NETCore.App"),
    ]
}

/// A path as it stands: `absent`; a file's size and time; a folder's time and names.
fn stamp(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else { return "absent".to_owned() };
    let time = meta.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
    let time = time.map_or(0, |time| time.as_nanos());
    if !meta.is_dir() {
        return format!("file {} {time}", meta.len());
    }
    let mut names: Vec<String> = fs::read_dir(path)
        .map(|entries| {
            entries.filter_map(|entry| Some(entry.ok()?.file_name().to_string_lossy().into_owned()))
        })
        .map(Iterator::collect)
        .unwrap_or_default();
    names.sort();
    format!("folder {time} {}", CsharpHost::recall_key(&[(names.join("/"), Vec::new())]))
}

/// A file a load would read if it were there: its bytes, or that it is absent.
fn probed(file: &Path) -> Vec<u8> {
    fs::read(file).map_or_else(|_| b"\0absent".to_vec(), |bytes| [b"there\0".to_vec(), bytes].concat())
}

fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t")
}

fn unescaped(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(char) = chars.next() {
        match (char, char == '\\') {
            (_, true) => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => {}
            },
            (char, false) => out.push(char),
        }
    }
    out
}
