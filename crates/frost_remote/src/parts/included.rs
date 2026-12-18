//! A scene's parts: the scenes it includes, read before it, and its own text.

use std::path::Path;

use crate::error::RemoteError;
use crate::game::{Parts, Source};

/// Reads the scenes that the scene `text`, from `file`, includes. Their names are paths
/// from `folder`. An included scene includes nothing itself.
///
/// The lists are read from each text's root table alone (`frost_scene::includes`); a fault
/// met on the way is said after any fault of syntax in a text read before it, as when each
/// text was read whole for its list.
pub(super) fn parts(source: &Source, folder: &Path, file: &Path, text: String) -> Result<Parts, RemoteError> {
    let scene = |path: &Path, error| RemoteError::Scene { path: path.to_owned(), error: Box::new(error) };
    let said_first = |error: RemoteError, read: &Parts| {
        let syntax =
            read.iter().find_map(|(file, text)| frost_scene::lines(text).err().map(|e| scene(file, e)));
        syntax.unwrap_or(error)
    };
    let mut parts = vec![(file.to_owned(), text)];
    for name in frost_scene::includes(&parts[0].1).map_err(|error| scene(file, error))? {
        // A screen (UI 2): the nodes its compiler made.
        #[cfg(feature = "screens")]
        let name = crate::screens::part(&name);
        let included = folder.join(name);
        let text = source.read(&included).map_err(|error| said_first(error, &parts))?;
        let nested = frost_scene::includes(&text).map(|names| !names.is_empty());
        parts.push((included.clone(), text));
        match nested {
            Ok(false) => {}
            Ok(true) => {
                return Err(said_first(RemoteError::Nested { path: included, by: file.to_owned() }, &parts))
            }
            Err(error) => return Err(said_first(scene(&included, error), &parts)),
        }
    }
    // The scene's own text last.
    parts.rotate_left(1);
    Ok(parts)
}
