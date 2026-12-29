//! Scatters: the tables of placements a 3D game's `Scatter` parts name (`.scatter.toml`,
//! cooked by `frost_assets::scatter`), read when the game loads, after its grounds and
//! before its models, and handed to the renderer, which draws them and names their kinds'
//! models among the game's. A player has no cook: it reads the scatter `frost export`
//! cooked for it, `NAME.vsct`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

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
            match loaded.and_then(|scatter| Ok((self.grows_on(&name, folder, &scatter)?, scatter))) {
                Ok((ground, scatter)) => self.renderer.set_scatter(&name, &scatter, ground),
                Err(error) => keep(Err(error))?,
            }
        }
        #[cfg(feature = "3d")]
        if self.renderer.grows() {
            self.drawing.grow();
        }
        Ok(())
    }

    /// The ground, with its name, the scatter `name` of `folder` grows its grown kinds on, among those the
    /// world loads; None for one that grows nothing.
    fn grows_on(
        &self,
        name: &str,
        folder: &Path,
        scatter: &frost_assets::Scatter,
    ) -> Result<Option<(String, Arc<frost_assets::Ground>)>, RemoteError> {
        if !scatter.kinds.iter().any(|kind| kind.grown.is_some()) {
            return Ok(None);
        }
        // Named from the scatter's folder, as the world's `Ground` names it from the game's.
        let mut path: Vec<&str> = name.split('/').collect();
        path.pop();
        for part in scatter.cover.ground.split('/') {
            match part {
                "." => {}
                ".." if path.last().is_some_and(|last| *last != "..") => drop(path.pop()),
                part => path.push(part),
            }
        }
        let path = path.join("/");
        let grounds = self.grounds.0.borrow();
        let ground = grounds.iter().find(|(known, _)| *known == path).map(|(_, ground)| ground.clone());
        ground.map(|ground| Some((path.clone(), ground))).ok_or_else(|| RemoteError::Scatter {
            path: folder.join(name),
            reason: format!(
                "it has kinds with `grown = true`, which grow on the ground `{path}` while the game is played, and no thing of the scene has that ground: give one `Ground.file = \"{path}\"`"
            ),
        })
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
