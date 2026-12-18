//! `credits.txt` beside an exported game, from the source notes of its files
//! (`frost_remote::Sourced`): for each file a service made or a person brought, the
//! service, the model, the words it was asked with and the licence, or the terms file
//! when the note names no licence. A game with no notes gets no file. A file with neither
//! a licence nor terms is warned of (`W1410`); the export goes on. The notes and terms files
//! themselves are not copied into the exported game, which loads neither, unless the
//! project says `[export] credits = "full"`: then each goes beside its file in `game/`.

use std::fs;
use std::path::Path;

use frost_remote::Session;

use crate::run::RunError;

/// Writes `credits.txt` into `out` when a file of the game has a note, and warns of each
/// file with neither a licence nor terms. With `[export] credits = "full"` each note and
/// terms file is copied too, beside its file under `out/game/`. Returns the files written,
/// as paths inside `out`.
pub(crate) fn write(session: &Session, title: &str, out: &Path) -> Result<Vec<String>, RunError> {
    let sources = session.sources();
    let failed = |path: &Path, error: std::io::Error| RunError::Write {
        path: path.to_owned(),
        reason: error.to_string(),
    };
    let mut written = Vec::new();
    if session.credits_full() {
        let beside = sources.iter().flat_map(|sourced| sourced.note_path.iter().chain(&sourced.terms_file));
        for path in beside {
            let to = out.join("game").join(path);
            // Beside its file, whose folder a sealed pack did not make.
            let folder = to.parent().unwrap_or(out);
            fs::create_dir_all(folder).map_err(|error| failed(folder, error))?;
            fs::copy(session.folder().join(path), &to).map_err(|error| failed(&to, error))?;
            written.push(format!("game/{path}"));
        }
    }
    for sourced in sources.iter().filter(|sourced| sourced.unlicensed()) {
        eprintln!("frost export: warning: {}", sourced.warning());
    }
    if let Some(text) = frost_remote::credits(title, &sources) {
        let file = out.join("credits.txt");
        fs::write(&file, text).map_err(|error| failed(&file, error))?;
        written.insert(0, "credits.txt".to_owned());
    }
    Ok(written)
}
