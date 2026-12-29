//! Grounds: the height fields a 3D game's `Ground` parts name (`.ground.toml`, cooked by
//! `frost_assets::ground`), read when the game loads, kept for `ground.at` and the physics,
//! and handed to the renderer as the mesh it draws. A player has no cook: it reads the
//! ground `frost export` cooked for it, `NAME.vgrd`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use frost_core::World;

/// The grounds a game loaded, by name, as cooked: shared by the painter, the scripts'
/// `ground.at`, the protocol's, which answer through it alike, and the renderer, where a
/// scatter grows on one.
#[derive(Debug, Default, Clone)]
pub(crate) struct Kept(pub(crate) Rc<RefCell<Vec<Named>>>);

/// A ground and its name.
type Named = (String, Arc<frost_assets::Ground>);

impl frost_core::Grounds for Kept {
    fn at(&self, world: &World, x: f64, z: f64) -> Option<frost_core::GroundAt> {
        let part = world.component("Ground")?;
        let files = world.column_str(part, "file")?;
        let grounds = self.0.borrow();
        // The lowest slot whose ground is under the point, its heights placed by its Transform.
        for (entity, file) in world.entities(part).zip(files) {
            let Some((_, ground)) = grounds.iter().find(|(known, _)| known == file) else { continue };
            let Some(place) = world.own_place(entity) else { continue };
            let [ax, ay, az] = place.at;
            let Some((height, normal)) = ground.at((x - ax) as f32, (z - az) as f32) else { continue };
            let (lx, lz) = ((x - ax) as f32, (z - az) as f32);
            let layers = ground.weights(lx, lz, (f64::from(height) + ay) as f32);
            return Some(frost_core::GroundAt { entity, height: f64::from(height) + ay, normal, layers });
        }
        None
    }
}

use crate::RemoteError;

impl super::Painter {
    /// The ground files the world's `Ground` parts name, each once, in entity order.
    pub(crate) fn ground_names(world: &World) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let Some(ground) = world.component("Ground") else { return names };
        for name in world.column_str(ground, "file").into_iter().flatten() {
            if !name.is_empty() && !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    /// Reads every ground the world names that is not kept yet, from `folder`, keeping
    /// each; the files read go in `files`.
    pub(crate) fn load_grounds(
        &mut self,
        world: &World,
        (source, folder): (&crate::source::Source, &Path),
        files: &mut Vec<PathBuf>,
        keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        for name in Self::ground_names(world) {
            if self.grounds.0.borrow().iter().any(|(known, _)| *known == name) {
                continue;
            }
            let (read, loaded) = ground_from(&name, folder, source);
            files.extend(read.into_iter().filter(|file| !files.contains(file)).collect::<Vec<_>>());
            match loaded {
                Ok(ground) => {
                    #[cfg(feature = "render")]
                    keep(self.draw_ground(&name, &ground))?;
                    self.grounds.0.borrow_mut().push((name, Arc::new(ground)));
                }
                Err(error) => keep(Err(error))?,
            }
        }
        Ok(())
    }

    /// Hands a ground to the renderer: its mesh, and its layers' pictures with every level.
    #[cfg(feature = "render")]
    pub(crate) fn draw_ground(
        &mut self,
        name: &str,
        ground: &frost_assets::Ground,
    ) -> Result<(), RemoteError> {
        let bad =
            |error: frost_gfx::GfxError| RemoteError::Ground { path: name.into(), reason: error.to_string() };
        let heights = (ground.side, ground.size, &ground.heights[..]);
        if ground.painted.is_some() {
            return self.renderer.set_painted_ground(name, ground).map_err(bad);
        }
        let layers = ground
            .layers
            .iter()
            .map(|layer| {
                let (by_slope, from, to) = match layer.rule {
                    frost_assets::ground::Rule::None => (false, 0.0, 0.0),
                    frost_assets::ground::Rule::Height(from, to) => (false, from, to),
                    frost_assets::ground::Rule::Steep(from, to) => (true, from, to),
                };
                let picture = &layer.picture;
                let levels =
                    std::iter::once(picture.rgba.clone()).chain(picture.mips.iter().cloned()).collect();
                let (width, height) = (picture.width, picture.height);
                frost_render::GroundLayer { tile: layer.tile, by_slope, from, to, width, height, levels }
            })
            .collect();
        self.renderer.set_ground(name, heights, layers).map_err(bad)
    }

    /// Hands every ground to the renderer again: after the device changed, the layers'
    /// pictures are not on it any more.
    #[cfg(feature = "render")]
    pub(crate) fn grounds_again(&mut self) {
        let grounds = self.grounds.0.borrow().clone();
        for (name, ground) in &grounds {
            let _ = self.draw_ground(name, ground);
        }
    }
}

/// Reads the ground `name` (a path from `folder`): cooked from its file by a program with
/// the cook, else the `NAME.vgrd` beside it. Says which files were read.
fn ground_from(
    name: &str,
    folder: &Path,
    source: &crate::source::Source,
) -> (Vec<PathBuf>, Result<frost_assets::Ground, RemoteError>) {
    let file = folder.join(name);
    let cooked = folder.join(format!("{name}.vgrd"));
    let bad = |path: &Path| {
        let path = path.to_owned();
        move |reason: String| RemoteError::Ground { path, reason }
    };
    #[cfg(all(feature = "protocol", feature = "render"))]
    if let Ok(bytes) = source.read_bytes(&file) {
        let near = file.parent().unwrap_or(folder).to_owned();
        let read = std::cell::RefCell::new(vec![file.clone()]);
        let beside = |other: &str| {
            let path = near.join(other);
            read.borrow_mut().push(path.clone());
            source.read_bytes(&path).map(|bytes| bytes.into_owned()).map_err(|error| error.to_string())
        };
        let ground = crate::cooking::cooked_ground(&file, &bytes, &beside).map_err(bad(&file));
        return (read.into_inner(), ground);
    }
    match source.read_bytes(&cooked) {
        Ok(blob) => (vec![cooked.clone()], frost_assets::Ground::from_bytes(&blob).map_err(bad(&cooked))),
        Err(_) => {
            let reason = format!(
                "it cannot be read, nor the `{}.vgrd` that `frost export` cooks beside it",
                file.file_name().unwrap_or_default().to_string_lossy()
            );
            (vec![file.clone()], Err(RemoteError::Ground { path: file, reason }))
        }
    }
}
