//! A model's levels of detail (`frost_render`'s `lods.rs`): `x.lod1.glb` and `x.lod2.glb`
//! beside `x.glb`, loaded with it (or their cooked `.vmsh` in a player) and the game's files
//! like it, so an export takes them. A level that is not there is drawn by the nearest that
//! is. A rigged level must have its model's joints (`E0491`), so a posed thing's joints bend
//! it as they bend the model; one painted with other materials than the model is said by
//! `frost check` (`W0462`). A shape file's model has its levels in it, made by its cook, and
//! is kept under a name for each ([`level_name`]).

use std::path::Path;

use crate::error::RemoteError;

/// The file of level `level` of the model `name`, when `name` is a model's own file: the
/// same name with `.lod1` or `.lod2` before its ending.
pub(crate) fn level_file(name: &str, level: u8) -> Option<String> {
    let (stem, ending) = name.rsplit_once('.')?;
    let model = matches!(ending, "glb" | "gltf") && !stem.ends_with(".lod1") && !stem.ends_with(".lod2");
    model.then(|| format!("{stem}.lod{level}.{ending}"))
}

/// How the names of the levels a model was cooked with begin: no file's name.
pub(crate) const WITHIN: &str = "level ";

/// The name level `level` of the model `name` is kept by, when the model was cooked with its
/// levels in it (a shape, `frost_assets::Model::level`).
pub(crate) fn level_name(name: &str, level: usize) -> String {
    format!("{WITHIN}{level} of {name}")
}

impl super::Painter {
    /// Loads the levels of the model `name` (kept already) that are beside it, puts them
    /// among `files`, and has the renderer draw them; `project` is the project file, for an
    /// error, which goes through `keep`.
    pub(crate) fn load_levels(
        &mut self,
        name: &str,
        (folder, source, project): (&Path, &crate::source::Source, &Path),
        files: &mut Vec<std::path::PathBuf>,
        keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        let mut found = [None, None];
        for level in [1, 2] {
            let Some(file) = level_file(name, level) else { return Ok(()) };
            let there = |path: std::path::PathBuf| source.head(&path, 4).is_ok();
            if !there(folder.join(&file)) && !there(folder.join(format!("{file}.vmsh"))) {
                continue;
            }
            let (read, beside, loaded) = self.mesh_from(&file, folder, source);
            keep(loaded)?;
            for path in std::iter::once(read).chain(beside) {
                if !files.contains(&path) {
                    files.push(path);
                }
            }
            keep(self.same_joints(name, &file).map_err(|reason| RemoteError::Material {
                code: "E0491",
                path: project.to_owned(),
                reason,
            }))?;
            found[usize::from(level - 1)] = Some(file);
        }
        if found.iter().any(Option::is_some) {
            self.renderer.set_levels(name, found);
        }
        Ok(())
    }

    /// `W0462` for each level of a model painted with other materials than the model: a
    /// thing changes colour as it goes from one to the other.
    #[cfg(feature = "protocol")]
    pub(crate) fn level_warnings(&self) -> Vec<String> {
        let materials = |name: &str| -> Option<Vec<String>> {
            let (_, parts) = self.named.iter().find(|(known, _)| known == name)?;
            let mut names: Vec<String> = parts.iter().filter_map(|part| part.material()).collect();
            names.sort();
            names.dedup();
            Some(names)
        };
        let mut out = Vec::new();
        for (model, _) in &self.named {
            for level in [1, 2] {
                let Some(file) = level_file(model, level) else { continue };
                let (Some(own), Some(other)) = (materials(model), materials(&file)) else { continue };
                if own != other {
                    out.push(format!(
                        "W0462 {file}: level {level} of {model} is painted with {}, and {model} with {}: a thing changes colour as it goes from one to the other. Give the level the model's materials.",
                        list(&other),
                        list(&own)
                    ));
                }
            }
        }
        out
    }
}

#[cfg(feature = "protocol")]
fn list(names: &[String]) -> String {
    match names.is_empty() {
        true => "no material".to_owned(),
        false => names.join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::level_file;

    #[test]
    fn a_model_s_levels_are_its_name_with_lod1_and_lod2_before_its_ending() {
        assert_eq!(level_file("art/palm.glb", 1).as_deref(), Some("art/palm.lod1.glb"));
        assert_eq!(level_file("art/palm.gltf", 2).as_deref(), Some("art/palm.lod2.gltf"));
        assert_eq!(level_file("art/palm.lod1.glb", 2), None, "a level has no levels");
        assert_eq!(level_file("box", 1), None);
        assert_eq!(level_file("art/hero.png", 1), None);
    }
}
