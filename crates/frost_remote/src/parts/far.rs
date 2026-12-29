//! The models' far pictures (`frost_render`'s `far.rs`): for each model the renderer finds
//! worth them, `NAME.vfar`, cooked of the model's own file (`frost_assets::far`) once the
//! game's scatters and models are read, or read cooked in a player. A model with bones has
//! none, and one that cannot be drawn into pictures is drawn as itself however far it is
//! and said (`W0471`), unless a scatter's kind asked for them by name: that is an error.

use std::path::Path;
#[cfg(feature = "protocol")]
use std::path::PathBuf;

use frost_core::World;

use crate::error::RemoteError;
use crate::source::Source;

/// The name `model`'s far pictures have beside it, cooked.
fn cooked_name(model: &str) -> String {
    format!("{model}.vfar")
}

impl super::Painter {
    /// Hands the renderer the far pictures of every model of `world` that is worth them and
    /// has none yet.
    pub(crate) fn load_far(
        &mut self,
        world: &World,
        (source, folder): (&Source, &Path),
        keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        self.far_refused.clear();
        for (name, asked) in self.renderer.far_wanted(world) {
            let bones = self.rigged.iter().any(|rigged| rigged.name == name);
            let there = self.renderer.far_models().any(|known| known == name);
            if there || bones || !frost_assets::is_model(&name) {
                continue;
            }
            match self.far_from(&name, (source, folder)) {
                Err(error) if asked => keep(Err(error))?,
                Err(error) => self.far_refused.push(format!(
                    "W0471 {name}: no far pictures could be made of it, so it is drawn with all its triangles however far off it is: {error} Mend that, or say `impostor = 0` where it is strewn, or in `[lods]` for every model (`frost reference ground`, Far pictures)."
                )),
                Ok(()) => {}
            }
        }
        Ok(())
    }

    /// Reads the far pictures of `name` again for each of `models` that has them: the model
    /// changed.
    pub(super) fn far_again(&mut self, models: &[String], read: (&Source, &Path)) -> Result<(), RemoteError> {
        let far: Vec<String> = self.renderer.far_models().map(str::to_owned).collect();
        far.iter().filter(|name| models.contains(name)).try_for_each(|name| self.far_from(name, read))
    }

    /// Cooks the far pictures of the model `name`, or takes them from the cook's cache, or
    /// reads them cooked where the model's own file is not there, and hands them over.
    fn far_from(&mut self, name: &str, (source, folder): (&Source, &Path)) -> Result<(), RemoteError> {
        let bad = |path: &Path| {
            let path = path.to_owned();
            move |reason: String| RemoteError::Model { path, reason: format!("its far pictures: {reason}") }
        };
        #[cfg(feature = "protocol")]
        if source.raw(&folder.join(name)).is_ok() {
            let file = folder.join(name);
            let bytes = source.read_bytes(&file)?;
            let near = file.parent().unwrap_or(folder);
            let beside = |other: &str| {
                source
                    .read_bytes(&near.join(other))
                    .map(|bytes| bytes.into_owned())
                    .map_err(|e| e.to_string())
            };
            let blob = crate::cooking::model_shipped(&file, &bytes, &beside, &frost_assets::profile_far());
            let made = blob.and_then(|blob| frost_assets::far::Impostor::from_bytes(&blob));
            made.map(|made| self.keep_far(name, &made)).map_err(bad(&file))?;
            return Ok(());
        }
        let cooked = folder.join(cooked_name(name));
        let blob = source.read_shared(&cooked)?;
        let made = frost_assets::far::Impostor::from_bytes(&blob).map_err(bad(&cooked))?;
        self.keep_far(name, &made);
        Ok(())
    }

    fn keep_far(&mut self, name: &str, made: &frost_assets::far::Impostor) {
        self.renderer.set_far(name, made);
        self.far_pictures(name, made);
    }

    /// The cooked far pictures the game is drawn with, each by its model's file and its own
    /// name from the project's folder: what an export ships beside the cooked models.
    #[cfg(feature = "protocol")]
    pub(crate) fn far_files(&self, folder: &Path) -> Vec<(PathBuf, String)> {
        self.renderer.far_models().map(|name| (folder.join(name), cooked_name(name))).collect()
    }

    /// `W0472` for each name a material's `on` gives that no model loaded has a material of.
    #[cfg(feature = "protocol")]
    pub(crate) fn worn_warnings(&self) -> Vec<String> {
        let said = |(part, material): (&str, &str)| {
            format!("W0472 `render.materials.{material}.on` names \"{part}\", and no model of the game's first second has a material of that name, so nothing is drawn with it for that. It is the name the material has in the model's file, letter for letter: `frost cook MODEL.glb` lists them.")
        };
        self.renderer.worn_by_none().into_iter().map(said).collect()
    }

    /// `W0471` for each model no far pictures could be made of, and `W0466` for each kind of a
    /// scatter that asks for them where they cannot show all its model does: with a material
    /// that reads what a square has not (`impostor::lost`), or of a model that glows. With
    /// nothing asked such a model has none (`frost_render`'s `far.rs`), and nothing is said.
    #[cfg(feature = "protocol")]
    pub(crate) fn far_warnings(&self) -> Vec<String> {
        // The models of each scatter's file and what they lose.
        let mut lost: std::collections::BTreeMap<(&str, String), Vec<&str>> = Default::default();
        for (file, model, named) in self.renderer.far_asked() {
            let material = self.graph().materials.iter().find(|material| Some(&*material.name) == named);
            let read = material.and_then(frost_gfx::impostor::lost).map(|(file, what)| {
                format!("material `{}` reads {what} ({file}), which a far place has not as its model has. It is one square there: a uv is the square's, `base_picture` is white, an alpha is the mean of the model's, and `color` and `corner_color` are the model's own colour with its pictures in it, so what multiplies them comes out right", named.unwrap_or_default())
            });
            let own = self.renderer.far_loses(model);
            let own = own.map(|loses| format!("model {loses}, which its far pictures do not show"));
            let parts = named.is_none().then(|| "parts are drawn with materials of their own (`on`), and its far pictures, of the whole model, with none of them".to_owned());
            for what in read.into_iter().chain(own).chain(parts) {
                let models = lost.entry((file, what)).or_default();
                if !models.contains(&model) {
                    models.push(model);
                }
            }
        }
        let told = lost.into_iter().map(|((file, what), models)| {
            format!("W0466 {file}: `impostor` has {} drawn from far pictures, and its {what}. Look at a far one beside its model, or take that `impostor` out: with none said the model is drawn as itself however far (`frost reference ground`, Far pictures).", models.join(", "))
        });
        self.far_refused.iter().cloned().chain(told).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::Session;

    /// A graphics device that is lost takes the far pictures with it: they are put on the
    /// next one from the model as it was cooked.
    #[test]
    fn far_places_are_drawn_the_same_on_a_new_device() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/copse/far.toml");
        let mut session = Session::load(&path).unwrap();
        session.step().unwrap();
        let before = match session.pixels() {
            Ok(pixels) => pixels,
            Err(error) if error.to_string().starts_with("E0201") => {
                println!("SKIPPED: this machine has no graphics adapter");
                return;
            }
            Err(error) => panic!("{error}"),
        };
        let folder = path.parent().unwrap().to_owned();
        session.game.painter.device_changed(&session.source, &folder, &session.game.images);
        assert!(session.pixels().unwrap() == before);
    }
}
