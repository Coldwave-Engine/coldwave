//! Scatters: the tables of placements a 3D game's `Scatter` parts name (`.scatter.toml`,
//! cooked by `frost_assets::scatter`), read when the game loads, after its grounds and
//! before its models, and handed to the renderer, which draws them and names their kinds'
//! models among the game's. A player has no cook: it reads the scatter `frost export`
//! cooked for it, `NAME.vsct`.

use std::path::{Path, PathBuf};

use frost_core::World;

use crate::RemoteError;

impl super::Painter {
    /// Reads every scatter the world names that the renderer does not keep yet, from
    /// `folder`; the files read go in `files`.
    pub(crate) fn load_scatters(
        &mut self,
        world: &World,
        (source, folder): (&crate::source::Source, &Path),
        files: &mut Vec<PathBuf>,
        keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        let names: Vec<String> = self.renderer.scatter_names(world).into_iter().map(str::to_owned).collect();
        for name in names {
            if self.renderer.has_scatter(&name) {
                continue;
            }
            let (read, loaded) = scatter_from(&name, folder, source);
            files.extend(read.into_iter().filter(|file| !files.contains(file)).collect::<Vec<_>>());
            match loaded {
                Ok(scatter) => {
                    self.renderer.set_scatter(&name, &scatter);
                }
                Err(error) => keep(Err(error))?,
            }
        }
        Ok(())
    }
}

/// Reads the scatter `name` (a path from `folder`): cooked from its file by a program with
/// the cook, else the `NAME.vsct` beside it. Says which files were read.
fn scatter_from(
    name: &str,
    folder: &Path,
    source: &crate::source::Source,
) -> (Vec<PathBuf>, Result<frost_assets::Scatter, RemoteError>) {
    let file = folder.join(name);
    let cooked = folder.join(format!("{name}.vsct"));
    let bad = |path: &Path| {
        let path = path.to_owned();
        move |reason: String| RemoteError::Scatter { path, reason }
    };
    #[cfg(feature = "protocol")]
    if let Ok(bytes) = source.read_bytes(&file) {
        let near = file.parent().unwrap_or(folder).to_owned();
        let read = std::cell::RefCell::new(vec![file.clone()]);
        let beside = |other: &str| {
            let path = near.join(other);
            read.borrow_mut().push(path.clone());
            source.read_bytes(&path).map(|bytes| bytes.into_owned()).map_err(|error| error.to_string())
        };
        let scatter = crate::cooking::cooked_scatter(&file, &bytes, &beside).map_err(bad(&file));
        return (read.into_inner(), scatter);
    }
    match source.read_bytes(&cooked) {
        Ok(blob) => (vec![cooked.clone()], frost_assets::Scatter::from_bytes(&blob).map_err(bad(&cooked))),
        Err(_) => {
            let reason = format!(
                "it cannot be read, nor the `{}.vsct` that `frost export` cooks beside it",
                file.file_name().unwrap_or_default().to_string_lossy()
            );
            (vec![file.clone()], Err(RemoteError::Scatter { path: file, reason }))
        }
    }
}
