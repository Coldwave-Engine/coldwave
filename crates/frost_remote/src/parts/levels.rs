//! A model's levels of detail (`frost_render`'s `lods.rs`): `x.lod1.glb` and `x.lod2.glb`
//! beside `x.glb`, loaded with it (or their cooked `.vmsh` in a player) and the game's files
//! like it, so an export takes them. A level that is not there is drawn by the nearest that
//! is. A rigged level must have its model's joints (`E0491`), so a posed thing's joints bend
//! it as they bend the model; one with other shape keys is drawn with none (`W0460`), and one
//! painted with other materials than the model is said by `frost check` (`W0462`). A shape file's
//! model has its levels in it, made by its cook, and is kept under a name for each
//! ([`level_name`]).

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
        before: Option<&Self>,
        files: &mut Vec<std::path::PathBuf>,
        keep: &mut dyn FnMut(Result<(), RemoteError>) -> Result<(), RemoteError>,
    ) -> Result<(), RemoteError> {
        for level in [1, 2] {
            let Some(file) = level_file(name, level) else { return Ok(()) };
            let there = |path: &Path| source.head(path, 4).is_ok();
            let cooked = folder.join(format!("{file}.vmsh"));
            let known = before.is_some_and(|before| before.renderer.model(&file).is_some());
            if !known && !there(&folder.join(&file)) && !there(&cooked) {
                // One a page still fetches is a file of the game's: `level_here` takes it in.
                if source.later().head(&format!("{file}.vmsh")).is_some() && !files.contains(&cooked) {
                    files.push(cooked);
                }
                continue;
            }
            let (read, beside, loaded) = self.mesh_again(&file, (folder, source), before);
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
        }
        self.draw_levels(name);
        Ok(())
    }

    /// Whether the model kept as `level` is bent by the joints of the one kept as `model`
    /// (a level of detail of it): the same skins, joint by joint by name, and the same list
    /// of joints on the device (`skins.rs`). One with no rig matches a model with none. A level
    /// has the model's shapes, in the same order, or is drawn far off with no face.
    fn same_joints(&mut self, model: &str, level: &str) -> Result<(), String> {
        let rigged = |name: &str| self.rigged.iter().find(|rigged| rigged.name == name);
        let shapes = |rigged: &super::posing::Rigged| -> Vec<String> {
            let rig = rigged.rig.as_deref();
            rig.map_or(Vec::new(), |rig| rig.shapes.iter().map(|shape| shape.name.clone()).collect())
        };
        let joints = |rigged: &super::posing::Rigged| -> Vec<Vec<String>> {
            let Some(rig) = rigged.rig.as_deref() else { return Vec::new() };
            let named = |at: &usize| rig.nodes.get(*at).map_or(String::new(), |node| node.name.clone());
            rig.skins.iter().map(|skin| skin.joints.iter().map(named).collect()).collect()
        };
        let other = match (rigged(model), rigged(level)) {
            (None, None) => return Ok(()),
            (Some(a), Some(b)) if joints(a) == joints(b) && a.plan.joints == b.plan.joints => {
                let own = shapes(b);
                !own.is_empty() && own != shapes(a)
            }
            _ => {
                return Err(format!(
                    "{level} is a level of detail of {model}, and is not bent by the same joints: give it {model}'s skin, joint for joint, or none if {model} has none"
                ))
            }
        };
        if other {
            self.leave_shapes(level, format!("its shape keys are not those of {model}, whose level of detail it is, so none is drawn: give it {model}'s, in the same order, or none"));
        }
        Ok(())
    }

    /// Has the renderer draw the model `name` by those of its level files that are loaded, with
    /// their pictures.
    fn draw_levels(&mut self, name: &str) {
        let unpainted = |file: &String| self.arriving.unpainted.iter().any(|(_, level, _)| level == file);
        let loaded = |file: &String| self.renderer.model(file).is_some() && !unpainted(file);
        let found = [1, 2].map(|level| level_file(name, level).filter(loaded));
        if found.iter().any(Option::is_some) {
            self.renderer.set_levels(name, found);
        }
    }

    /// Takes in `file` when it is a level of a model of the game that a page has fetched
    /// while the game plays: drawn once its pictures are on the device, which go there one a
    /// frame, for the model is drawn meanwhile. None for any other file.
    pub(crate) fn level_here(
        &mut self,
        file: &Path,
        (project, folder, source): (&Path, &Path, &crate::source::Source),
    ) -> super::swap::Swapped {
        let named = frost_platform::slashed(file.strip_prefix(folder).ok()?);
        let level = named.strip_suffix(".vmsh")?;
        source.later().head(&named)?;
        let models = self.renderer.model_names();
        let ours = |name: &&String| [1, 2].iter().any(|at| level_file(name, *at).as_deref() == Some(level));
        let (name, level) = (models.iter().find(ours)?.clone(), level.to_owned());
        let (_, _, loaded) = self.mesh_from(&level, folder, source);
        Some(loaded.and_then(|()| {
            self.same_joints(&name, &level).map_err(|reason| RemoteError::Material {
                code: "E0491",
                path: project.to_owned(),
                reason,
            })?;
            // A view ring has the floors of all of them there first, which are small.
            let bare = match (self.arriving.view, self.renderer.model(&level)) {
                (None, Some(parts)) => self.arriving.bare(parts),
                _ => Vec::new(),
            };
            self.arriving.unpainted.retain(|(_, known, _)| *known != level);
            if !bare.is_empty() {
                self.arriving.unpainted.push((name.clone(), level, bare));
            }
            self.draw_levels(&name);
            Ok(())
        }))
    }

    /// Has each level of detail whose pictures are all on the device by now drawn.
    pub(super) fn draw_painted_levels(&mut self) {
        let levels = &mut self.arriving;
        let entries = &levels.ledger.entries;
        let bare = |of: &[usize]| of.iter().any(|at| entries[*at].have == crate::ring::NONE);
        let mut painted = Vec::new();
        levels.unpainted.retain_mut(|(model, _, of)| {
            let waits = bare(of);
            if !waits {
                painted.push(std::mem::take(model));
            }
            waits
        });
        for name in painted {
            self.draw_levels(&name);
        }
    }

    /// The level files loaded of the game's models, but for one a `Mesh` of `world` names as a
    /// model of its own: those a web page can fetch while the game plays.
    #[cfg(feature = "protocol")]
    pub(crate) fn level_files(&self, world: &frost_core::World) -> Vec<String> {
        let (models, own) = (self.renderer.model_names(), self.renderer.mesh_names(world));
        let levels = models.iter().flat_map(|name| [1, 2].map(|level| level_file(name, level)));
        let ours = |file: &String| models.contains(file) && !own.contains(&file.as_str());
        levels.flatten().filter(ours).collect()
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

    /// `W0469` for each file beside a model of `files` that is called like a level of it and is
    /// not one the game reads (`gun-far.glb`, `gun.lod3.glb`), with its path.
    #[cfg(feature = "protocol")]
    pub(crate) fn never_read(
        &self,
        files: &[std::path::PathBuf],
        source: &crate::source::Source,
    ) -> Vec<(std::path::PathBuf, String)> {
        let read = |path: &Path| files.iter().any(|file| file.as_os_str().eq_ignore_ascii_case(path));
        let mut out = Vec::new();
        for file in files {
            let (Some(folder), Some(name)) = (file.parent(), file.file_name().and_then(|name| name.to_str()))
            else {
                continue;
            };
            let (Some(one), Some(two)) = (level_file(name, 1), level_file(name, 2)) else { continue };
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
            for beside in source.list(folder) {
                if called_a_level(&beside, stem) && !read(&folder.join(&beside)) {
                    let path = folder.join(&beside);
                    let said = format!(
                        "W0469 {}: never read, though it is called like a smaller {name} for far away: a model's levels are called {one} and {two}. Give it one of those names, or take it out of the folder.",
                        frost_platform::slashed(&path)
                    );
                    out.push((path, said));
                }
            }
        }
        out
    }
}

/// Whether the file `name` is called as people call a level of the model `stem`: its name,
/// then `lod` with or without a number, `far`, `mid` or `low`.
#[cfg(feature = "protocol")]
fn called_a_level(name: &str, stem: &str) -> bool {
    let Some((own, "glb" | "gltf")) = name.rsplit_once('.') else { return false };
    let Some(rest) = own.strip_prefix(stem).filter(|rest| rest.starts_with(['.', '-', '_', ' '])) else {
        return false;
    };
    let word = rest[1..].to_ascii_lowercase();
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches(['.', '-', '_', ' ']);
    matches!(word, "lod" | "far" | "mid" | "low")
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
    use super::{called_a_level, level_file};

    #[test]
    fn a_model_s_levels_are_its_name_with_lod1_and_lod2_before_its_ending() {
        assert_eq!(level_file("art/palm.glb", 1).as_deref(), Some("art/palm.lod1.glb"));
        assert_eq!(level_file("art/palm.gltf", 2).as_deref(), Some("art/palm.lod2.gltf"));
        assert_eq!(level_file("art/palm.lod1.glb", 2), None, "a level has no levels");
        assert_eq!(level_file("box", 1), None);
        assert_eq!(level_file("art/hero.png", 1), None);
    }

    #[test]
    fn a_file_called_like_a_level_is_known_by_what_people_write() {
        for name in ["gun-far.glb", "gun.lod3.glb", "gun_LOD1.gltf", "gun low.glb", "gun_lod_2.glb"] {
            assert!(called_a_level(name, "gun"), "{name}");
        }
        for name in ["gun.glb", "gunfar.glb", "gun-farm.glb", "gun-far.png", "gun-2.glb", "guns-far.glb"] {
            assert!(!called_a_level(name, "gun"), "{name}");
        }
    }
}
