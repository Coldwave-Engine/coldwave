//! An export's .NET load kept (`frost_script`'s `csharp/recall.rs` says what and why).
//!
//! [`Session::load_exported`] loads the game with its C# held as text: the engine's own
//! load whole (scenes, pictures, models, the project), and of the scripts nothing but their
//! texts. Its key is what the C# host adds (`CsharpHost::recall_parts`), the export's
//! arguments, every file that load read by its bytes, every folder it listed with the names
//! there, and every file it asked for that was not there. A record kept under that key is
//! the hit: that session is the export's. Anything else is a miss: the game is loaded as
//! every program loads it, and once its export succeeded [`KeptLoad::keep`] keeps the
//! record, when the key of that load is the same key.
//!
//! What an export reads of a session it takes from the engine's load, which ran in full;
//! what it reads of the scripts, from the record. Nothing it reads comes from the world a
//! script's `OnScene` left: [`Session::read_by_export`] is each such value, and the checking
//! mode holds a hit's to a real load's (`FROST_CSHARP_RECALL_CHECK=1`).

use std::path::Path;

use frost_script::CsharpHost;

use crate::{source::Source, RemoteError, Session};

/// What [`Session::load_exported`] found, for [`KeptLoad::keep`] after the export.
pub struct KeptLoad {
    /// The key a record is to be kept under: none for a hit or a game with no C#.
    key: Option<String>,
    /// Whether the load was taken from a record: the game unchanged since its last export.
    pub recalled: bool,
}

/// Whether every hit is checked against a real load as well.
fn checking() -> bool {
    std::env::var_os("FROST_CSHARP_RECALL_CHECK").is_some_and(|said| said != "0")
}

impl Session {
    /// Loads the game at `path` for an export with the arguments `args`: from the record of
    /// its last export's load when nothing it is made from changed, with no .NET started;
    /// else as [`Session::load`] does. See [`KeptLoad`].
    pub fn load_exported(path: &Path, args: &[String]) -> Result<(Self, KeptLoad), RemoteError> {
        // Kept under the key only when the load made for real reads the same files.
        let miss = |key: Option<String>| {
            let mut real = Self::load(path)?;
            let key = key.filter(|key| real.load_key(args) == *key);
            Ok((real, KeptLoad { key, recalled: false }))
        };
        // A load that fails here is loaded again to say its error as every load says it.
        let deferred = crate::game::Carried { deferred: true, ..Default::default() };
        let Ok(mut held) = Self::from_source_with(path, Source::disk(), None, None, deferred) else {
            return miss(None);
        };
        // A game with no C# is loaded whole by that load already.
        if !held.scripts().iter().any(|script| CsharpHost::is_csharp(script)) {
            return Ok((held, KeptLoad { key: None, recalled: false }));
        }
        let key = held.load_key(args);
        let record = CsharpHost::recalled(&key);
        if !record.is_some_and(|record| held.game.scripts.csharp_host().recall(&record)) {
            return miss(Some(key));
        }
        if checking() {
            held.checked_against_a_load(path)?;
        }
        Ok((held, KeptLoad { key: None, recalled: true }))
    }

    /// The key of this session's load (see the module's top).
    fn load_key(&mut self, args: &[String]) -> String {
        let mut parts = self.game.scripts.csharp_host().recall_parts();
        parts.push(("arguments".to_owned(), args.join("\0").into_bytes()));
        parts.push(("project".to_owned(), self.path.to_string_lossy().into_owned().into_bytes()));
        for (file, _) in self.source.reads().unwrap_or_default() {
            parts.push((
                format!("read {}", frost_platform::slashed(&file)),
                std::fs::read(&file).unwrap_or_default(),
            ));
        }
        for (looked, names) in self.source.looked() {
            let said = names.map_or_else(|| "absent".to_owned(), |names| names.join("\n"));
            parts.push((format!("looked {}", frost_platform::slashed(&looked)), said.into_bytes()));
        }
        CsharpHost::recall_key(&parts)
    }

    /// Fails, saying each difference, unless the game loaded for real answers what this
    /// session, whose load was taken from a record, answers an export: a load that refuses
    /// the game is a difference.
    fn checked_against_a_load(&mut self, path: &Path) -> Result<(), RemoteError> {
        let wrong = |message: String| {
            RemoteError::Script(frost_script::ScriptError::Csharp {
                script: "the export's kept load".to_owned(),
                line: None,
                column: None,
                message: format!("FROST_CSHARP_RECALL_CHECK: {message}: an engine's mistake, please report it; clear `FROST_CACHE/frost-csharp/loads` to export"),
            })
        };
        let mut real = Self::load(path)
            .map_err(|error| wrong(format!("a load refuses the game a record took: {error}")))?;
        let mut differs = self.game.scripts.csharp_host().recall_differs(real.game.scripts.csharp_host());
        for (mine, theirs) in self.read_by_export().into_iter().zip(real.read_by_export()) {
            if mine != theirs {
                differs.push(format!("{mine} where a load has {theirs}"));
            }
        }
        match differs.is_empty() {
            true => Ok(()),
            false => Err(wrong(format!("the record differs from a load: {}", differs.join("; ")))),
        }
    }

    /// What an export reads of a session besides the scripts' answers, each as a line
    /// with its name: what decides the player's features, the files and the saves'
    /// id. Read by an export from the engine's load, never from a script having run.
    pub fn read_by_export(&self) -> Vec<String> {
        vec![
            format!("scripts {:?}", self.scripts()),
            format!("files {:?}", self.files()),
            format!("images {:?}", self.game.images),
            format!("saves {} {:?}", self.uses_saves(), self.id()),
            format!(
                "physics {} {} {}",
                self.uses_physics(),
                self.uses_3d_physics(),
                self.uses_3d_navigation()
            ),
            format!("three {} styled {} pixel {}", self.three(), self.styled(), self.pixel()),
            format!(
                "ordered {} masked {} large {} terrained {}",
                self.ordered(),
                self.masked(),
                self.large_scenes(),
                self.terrained()
            ),
            format!(
                "animated {} interfaced {} scripted {}",
                self.animated(),
                self.interfaced(),
                self.scripted()
            ),
            format!("sounds {:?} ogg {}", self.sounds(), self.ogg()),
            format!("basis {} jpeg {}", self.basis(), self.jpeg()),
            format!("netted {} keys {}", self.netted(), self.keys().len()),
        ]
    }
}

impl KeptLoad {
    /// Keeps the record of `session`'s load, after the export that loaded it succeeded:
    /// when the load was not taken from a record and read what the load that held the
    /// scripts as text read (no file changed between the two).
    pub fn keep(&self, session: &mut Session) {
        let Some(key) = &self.key else { return };
        if let Some(record) = session.game.scripts.csharp_host().record() {
            CsharpHost::keep_recalled(key, &record);
        }
    }
}
