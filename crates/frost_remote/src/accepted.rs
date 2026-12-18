//! The game as it was last accepted, read back: what `frost test --write` keeps in
//! `.frost/accepted/NAME/` beside a project file (written by `frost_cli`'s `accepted.rs`).
//! `frost test` plays it beside the game on disk to tell a failure; `world.series
//! {against: "accepted"}` plays it to draw what was accepted beside what is.

use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

/// FNV-1a, 64 bits, as 16 hex digits: enough to tell a file that changed, which is all
/// it is asked.
pub fn accepted_hash(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The folder a project file's name puts a game's file in: `.` for one with none.
fn folder_of(game: &Path) -> &Path {
    match game.parent() {
        Some(folder) if folder != Path::new("") => folder,
        _ => Path::new("."),
    }
}

/// Where the game at `game` keeps what was accepted: `.frost/accepted/NAME` beside it,
/// NAME the project file's name without `.toml`.
pub fn accepted_folder(game: &Path) -> PathBuf {
    let stem = game.file_stem().and_then(|stem| stem.to_str()).unwrap_or("game");
    folder_of(game).join(".frost").join("accepted").join(stem)
}

/// A file the game loaded, named as the project names it: from the project file's
/// folder, with `/` between parts.
pub fn accepted_name(game: &Path, file: &Path) -> String {
    slashed(file.strip_prefix(folder_of(game)).unwrap_or(file))
}

/// One file of the game as accepted: its name, as a game made from files names it, and
/// its bytes.
pub type AcceptedFile = (String, Vec<u8>);

/// The files of the game as accepted, from `kept` (its own folder when `None`), named as
/// a game made from files names them (the project file as `game` names it): the text
/// files kept, and the pictures and sounds the disk has now. With them, whether any file
/// the game loaded is not as it was accepted. `None` when nothing was accepted there.
pub fn accepted_files(game: &Path, kept: Option<&Path>) -> Option<(Vec<AcceptedFile>, bool)> {
    let own = accepted_folder(game);
    let kept = kept.unwrap_or(&own);
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(kept.join("manifest.json")).ok()?).ok()?;
    let folder = folder_of(game);
    let project = accepted_name(game, game);
    let (mut files, mut changed) = (Vec::new(), false);
    for file in manifest["files"].as_array()? {
        let name = file["name"].as_str()?;
        let now = fs::read(folder.join(name)).ok();
        changed |= now.as_deref().map(accepted_hash).as_deref() != file["hash"].as_str();
        let bytes = match file["kept"].as_str() {
            Some(copy) => fs::read(kept.join(copy)).ok()?,
            // Kept by its hash only: as the disk has it, or left out when it is gone.
            None => match now {
                Some(now) => now,
                None => continue,
            },
        };
        let name = if name == project { game.to_str()?.to_owned() } else { name.to_owned() };
        files.push((name, bytes));
    }
    Some((files, changed))
}

/// The game a read is asked of instead of the one served, played aside from step 0: one
/// of the game's other recorded runs (`run`, a project file with a `replay` in the game's
/// folder, as `frost test` finds them), and with `against: "accepted"` that run, or the
/// game, as `frost test --write` accepted it. `None` when neither is asked: the game served.
/// The game served is not touched.
pub(crate) struct Witness {
    pub(crate) session: crate::session::Session,
    /// The run asked, as it was named.
    pub(crate) run: Option<String>,
    pub(crate) accepted: bool,
}

pub(crate) fn witness(
    session: &crate::session::Session,
    command: &str,
    args: &crate::catalogue::Args,
) -> Result<Option<Witness>, crate::error::RemoteError> {
    use serde_json::Value;
    let bad = |problem: String| crate::error::RemoteError::BadParams { command: command.to_owned(), problem };
    let run = args.get("run").and_then(Value::as_str).filter(|run| !run.is_empty());
    let accepted = match args.get("against").and_then(Value::as_str) {
        None => false,
        Some("accepted") => true,
        Some(other) => {
            return Err(bad(format!(
                "\"against\" is \"{other}\": the one game read against is \"accepted\", the game `frost test --write` kept."
            )))
        }
    };
    if run.is_none() && !accepted {
        return Ok(None);
    }
    let game = match run {
        None => session.path().to_owned(),
        Some(run) => {
            let named = Path::new(run);
            let inside = named.components().all(|part| matches!(part, std::path::Component::Normal(_)));
            let path = session.folder().join(named);
            let text = fs::read_to_string(&path).ok().filter(|_| inside && run.ends_with(".toml"));
            if !text.as_deref().is_some_and(crate::session::Session::replayed) {
                return Err(bad(format!(
                    "\"run\" is \"{run}\": a run is a project file with a `replay` in the game's folder, named from it with `/`, as `frost test` lists them (tests/jump.toml)."
                )));
            }
            path
        }
    };
    let played = match accepted {
        false => crate::session::Session::load(&game)?,
        true => {
            let (files, _) = accepted_files(&game, None).ok_or_else(|| {
                bad(format!(
                    "\"against\" is \"accepted\", and nothing is accepted for {}: `frost test --write` keeps it, in .frost/accepted beside the project file.",
                    run.unwrap_or("this game")
                ))
            })?;
            crate::session::Session::from_files(&game, files)?
        }
    };
    Ok(Some(Witness { session: played, run: run.map(str::to_owned), accepted }))
}
