//! The game as it was last accepted: what `frost test --write` keeps beside a project, so
//! that a test failing later can say the first step where the game went another way
//! than the one a person accepted, with or without git.
//!
//! ```text
//! .frost/accepted/game/manifest.json  every file the game loaded, by name and hash
//! .frost/accepted/game/files/0-game.toml, 1-room1.toml, 2-main.luau, ...
//! ```
//!
//! `game` is the project file's name without `.toml`, so a second recording of one game
//! (`game-pad.toml`) keeps its own. Every file the game read is listed: the project file
//! (with the checksum just written), its scenes and the scenes they include, its scripts,
//! libraries and data files, the recording it played when that is a file of its own
//! (`recording = "run.toml"`), its pictures, sounds and fonts, and its models with what each
//! names beside itself. The text files are kept whole, the recording among them: it is what
//! the game is played again on. Pictures, sounds, fonts and binary models (`.glb`, `.bin`)
//! are kept by their hash only: what is drawn and heard is not what the world is, and a
//! picture can be large. A model cooked when the game loads is cooked again from the
//! model; nothing cooked is kept. A failing test plays the kept game, with the pictures and sounds
//! of the disk, beside the game on disk (`differs.rs`).
//!
//! The manifest also names the engine that accepted the game and, for a game with C#, the
//! major version of .NET it ran on (`"dotnet": "10"`): two major versions do not promise a
//! script the same numbers, so a test that fails on another one says that first. It is
//! written here and not in the project's `replay`, because an engine from before it
//! refuses a key of `replay` that it does not know.

use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;
use frost_remote::{accepted_folder as folder, accepted_hash as hash, accepted_name as named};
use serde_json::{json, Value};

/// The files kept by hash only, by what their names end with.
const BYTES: [&str; 11] =
    [".png", ".jpg", ".jpeg", ".ktx2", ".wav", ".ogg", ".mp3", ".ttf", ".otf", ".bin", ".glb"];

/// Keeps the game at `game` as accepted, with the files it loaded: the project file's
/// text as it is on disk now (`then` as it was before the Accept wrote it). Returns
/// where, or why it could not.
///
/// The manifest says what the Accept was made over (`over`), for `--unaccept` to take it
/// back to the byte: `{kept: true}` when it set the copy kept before aside (in
/// `NAME.before`), and for the game's first Accept `{kept: false, project, made}`, the
/// hash of the project file before it and the folders it made (`.frost`, `.frost/accepted`),
/// which `--unaccept` takes away with the copy. An Accept of the same files keeps the
/// manifest's `over` as it was, so it writes the bytes it found.
pub(crate) fn keep(game: &Path, files: &[PathBuf], then: Option<&[u8]>) -> Result<PathBuf, String> {
    let kept = folder(game);
    let made: Vec<String> = kept
        .ancestors()
        .skip(1)
        .take(2)
        .filter(|place| !place.exists())
        .map(|place| named(game, place))
        .collect();
    let gone = |error: std::io::Error| format!("{} could not be written ({error})", slashed(&kept));
    let mut read = Vec::new();
    let mut all: Vec<&Path> = vec![game];
    all.extend(files.iter().map(PathBuf::as_path).filter(|file| *file != game));
    for (at, file) in all.into_iter().enumerate() {
        let bytes =
            fs::read(file).map_err(|error| format!("{} could not be read ({error})", slashed(file)))?;
        let name = named(game, file);
        let only_hash = BYTES.iter().any(|end| name.to_ascii_lowercase().ends_with(end));
        let copy = (!only_hash).then(|| {
            let base = Path::new(&name).file_name().and_then(|base| base.to_str()).unwrap_or("file");
            format!("files/{at}-{base}")
        });
        read.push((json!({"name": name, "hash": hash(&bytes), "kept": copy}), bytes));
    }
    let listed: Vec<Value> = read.iter().map(|(file, _)| file.clone()).collect();
    // The copy kept before is kept once more, beside it, for `--unaccept`: one level, so a
    // second Accept replaces it. An Accept of the same files keeps what was before.
    let was = manifest(&kept);
    let over = match &was {
        None => json!({"kept": false, "project": then.map(hash), "made": made}),
        Some(was) if was["files"].as_array() != Some(&listed) => json!({"kept": true}),
        Some(was) => was["over"].clone(),
    };
    if was.as_ref().is_some_and(|was| was["files"].as_array() != Some(&listed)) {
        let before = previous(game);
        let _ = fs::remove_dir_all(&before);
        fs::rename(&kept, &before).map_err(gone)?;
    } else if let Some(was) = was {
        // What was kept before, and only that, goes.
        for file in was["files"].as_array().into_iter().flatten() {
            if let Some(copy) = file["kept"].as_str() {
                let _ = fs::remove_file(kept.join(copy));
            }
        }
    }
    fs::create_dir_all(kept.join("files")).map_err(gone)?;
    for (file, bytes) in &read {
        if let Some(copy) = file["kept"].as_str() {
            fs::write(kept.join(copy), bytes).map_err(gone)?;
        }
    }
    let mut manifest = json!({
        "about": "What `frost test --write` accepted: every file the game loaded, by its name from the project file's folder and a hash (FNV-1a, 64 bits) of its bytes, and where a text file is kept whole. A failing `frost test` plays this game beside the one on disk to say where they part. Written by frost; kept with the game.",
        "engine": crate::changes::engine(),
        "files": listed,
    });
    if !over.is_null() {
        manifest["over"] = over;
    }
    // Beside the engine, for a game with C#: two major versions of .NET do not promise a
    // script the same numbers.
    if let Some(dotnet) =
        runtime().filter(|_| files.iter().any(|file| file.extension().is_some_and(|end| end == "cs")))
    {
        manifest["dotnet"] = json!(dotnet.to_string());
    }
    let text = serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n";
    fs::write(kept.join("manifest.json"), text).map_err(gone)?;
    Ok(kept)
}

/// The major version of the .NET that C# scripts run on in this process, when one was started.
fn runtime() -> Option<u32> {
    #[cfg(feature = "dotnet")]
    return frost_script::CsharpHost::runtime();
    #[cfg(not(feature = "dotnet"))]
    None
}

/// The major version of .NET the game was accepted on and the one it runs on here, when
/// they are two.
pub(crate) fn runtimes(game: &Path, kept: Option<&Path>) -> Option<(String, String)> {
    let own = folder(game);
    let then = manifest(kept.unwrap_or(&own))?["dotnet"].as_str()?.to_owned();
    let now = runtime()?.to_string();
    (then != now).then_some((then, now))
}

/// What a checksum that no longer holds is told first, when the game was accepted on one
/// major version of .NET and runs on another here: that alone can move it.
pub(crate) fn other_runtime(game: &Path, kept: Option<&Path>) -> Option<String> {
    let (then, now) = runtimes(game, kept)?;
    Some(format!(
        "it was accepted on .NET {then} and this is .NET {now}, which may give a C# script other numbers outside `[FusionCompile]`: play it on .NET {then} (`DOTNET_ROOT`) to tell that from a change of the game. Then: "
    ))
}

/// Where the copy kept before the last Accept is: `.frost/accepted/NAME.before`. It is the
/// engine's own, as the accepted copy is, and never goes with an export.
fn previous(game: &Path) -> PathBuf {
    let kept = folder(game);
    let name = kept.file_name().and_then(|name| name.to_str()).unwrap_or("game");
    kept.with_file_name(format!("{name}.before"))
}

/// `frost test --unaccept RUN.toml`: puts back the game as accepted before the last Accept,
/// once the person has put the run's project file back to its bytes then; after the
/// game's first Accept, takes the copy away with the folders it made (`over`), so the
/// folder is as it was to the byte. One level: an Accept over a copy already set aside
/// lets that one go, and its undo leaves none set aside. Refused, with
/// nothing changed, when nothing is kept from before or the project file is not as the
/// kept copy has it. Returns the files written, `{path, sha256}`, as `--write`'s `wrote`.
pub(crate) fn unaccept(game: &Path) -> Result<Vec<Value>, String> {
    let (kept, before) = (folder(game), previous(game));
    let name = named(game, game);
    // The game's first Accept: the copy goes, and the folders it made.
    if let Some(over) = manifest(&kept).map(|now| now["over"].clone()).filter(|over| over["kept"] == false) {
        let now = fs::read(game).map_err(|error| format!("{name} could not be read ({error})"))?;
        if over["project"].as_str() != Some(hash(&now).as_str()) {
            return Err(format!(
                "{name} is not as it was before the last Accept, the game's first: put its bytes back first (the Accept's own write is undone by the editor), then --unaccept takes away what it accepted"
            ));
        }
        let gone = |error: std::io::Error| format!("{} could not be taken away ({error})", slashed(&kept));
        fs::remove_dir_all(&kept).map_err(gone)?;
        let home = crate::differs::folder_of(game);
        for made in over["made"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            // Only while empty: what else came to be kept there since stays.
            let _ = fs::remove_dir(home.join(made));
        }
        return Ok(vec![json!({"path": slashed(&kept.join("manifest.json")), "sha256": null})]);
    }
    let Some(then) = manifest(&before) else {
        return Err(format!(
            "nothing is kept from before the last Accept of {name}: an Accept keeps the one before it, and an --unaccept puts that back once"
        ));
    };
    let listed = then["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    let hash_then =
        listed.iter().find(|file| file["name"] == name.as_str()).and_then(|file| file["hash"].as_str());
    let now = fs::read(game).map_err(|error| format!("{name} could not be read ({error})"))?;
    if hash_then != Some(hash(&now).as_str()) {
        return Err(format!(
            "{name} is not as it was before the last Accept: put its bytes back first (the Accept's own write is undone by the editor), then --unaccept puts back what was accepted then"
        ));
    }
    let gone = |error: std::io::Error| format!("{} could not be put back ({error})", slashed(&kept));
    let _ = fs::remove_dir_all(&kept);
    fs::rename(&before, &kept).map_err(gone)?;
    let written = fs::read(kept.join("manifest.json")).map_err(gone)?;
    Ok(vec![crate::test::written(&slashed(&kept.join("manifest.json")), &written)])
}

fn manifest(kept: &Path) -> Option<Value> {
    serde_json::from_str(&fs::read_to_string(kept.join("manifest.json")).ok()?).ok()
}

/// The files of the game as accepted, as [`frost_remote::accepted_files`] reads them, when
/// any file the game loaded is not as it was accepted: else there is nothing for the
/// accepted game to say.
pub(crate) fn files(game: &Path, kept: Option<&Path>) -> Option<Vec<(String, Vec<u8>)>> {
    frost_remote::accepted_files(game, kept).filter(|(_, changed)| *changed).map(|(files, _)| files)
}

/// The files the game loaded when it was accepted (in `kept`, its own folder when `None`)
/// that are not as they were then, by name from the project file's folder; one that is
/// gone is said so. Empty when nothing was accepted or nothing changed.
pub(crate) fn changed(game: &Path, kept: Option<&Path>) -> Vec<String> {
    let own = folder(game);
    let Some(manifest) = manifest(kept.unwrap_or(&own)) else { return Vec::new() };
    let base = crate::differs::folder_of(game);
    let files = manifest["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    files
        .iter()
        .filter_map(|file| {
            let name = file["name"].as_str()?;
            match fs::read(base.join(name)) {
                Ok(bytes) if file["hash"].as_str() == Some(hash(&bytes).as_str()) => None,
                Ok(_) => Some(name.to_owned()),
                Err(_) => Some(format!("{name} (gone)")),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_game_is_named_by_its_project_file_and_a_hash_tells_a_change() {
        assert_eq!(
            folder(Path::new("games/pong/game-pad.toml")),
            Path::new("games/pong/.frost/accepted/game-pad")
        );
        assert_eq!(folder(Path::new("game.toml")), Path::new("./.frost/accepted/game"));
        assert_eq!(hash(b""), "cbf29ce484222325");
        assert_ne!(hash(b"x = 1"), hash(b"x = 2"));
        assert_eq!(named(Path::new("a/game.toml"), Path::new("a/../b/art.png")), "../b/art.png");
    }
}
