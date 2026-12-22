//! Models and atlases in an exported game: a player has no cook, so `frost export` ships
//! each model the game names (`.glb` or `.gltf`) as the model cooked from it, `NAME.vmsh`
//! beside where the model was (`frost_assets::Model`), and each atlas (`.atlas.toml`) as
//! the atlas cooked from it, `NAME.vatl` (`frost_assets::Atlas`), and each ground
//! (`.ground.toml`) as the ground cooked from it, `NAME.vgrd` (`frost_assets::Ground`), and
//! neither the file itself nor the pictures it names; each scatter (`.scatter.toml`) as the
//! scatter cooked from it, `NAME.vsct` (`frost_assets::Scatter`);
//! an atlas's pictures go only inside it. The player reads that file in its place
//! (`frost_remote`'s `Painter::mesh_from` and `Painter::picture_from`).
//!
//! A sprite's picture the project asks for in blocks (`[pictures] sprites = "blocks"`) is
//! shipped as the KTX2 file of its blocks under its own name, where the cook found them
//! faithful to it, and an atlas's page so inside its `.vatl` (`frost_assets::blocks`).
//!
//! And JPEG pictures: a player reads PNG alone (a JPEG reader is a tool's, so that no
//! player carries one), so a picture that is a JPEG file (a sprite's, or one beside a
//! model) is shipped as the PNG of its pixels, under the name the game calls it by. A
//! picture is told by its first bytes in every program, so the name misleads no reader
//! of ours; `frost check --costs` and the export's own list say what it weighs so.

use std::fs;
use std::path::{Path, PathBuf};

use frost_platform::slashed;

use crate::run::RunError;

/// Whether a file of the game is a model, by its name.
fn is_model(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".glb") || lower.ends_with(".gltf")
}

/// Whether a file of the game is an atlas, by its name: an `.atlas.toml` file, or an
/// Aseprite file, which the cook makes into one.
fn is_atlas(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".atlas.toml") || frost_assets::aseprite::is(name)
}

/// Each Aseprite file among the game's files as shipped (`NAME.vatl`), by its name in the
/// game, with its tags as the cook makes them clips: what the shipped project's `[clips]`
/// is given (`frost_remote::with_tag_clips`).
pub(crate) fn tagged(
    names: &[(PathBuf, String)],
) -> Result<Vec<(String, Vec<frost_assets::aseprite::TagClip>)>, RunError> {
    let mut tagged = Vec::new();
    for (file, name) in names {
        let Some(image) = name.strip_suffix(".vatl").filter(|image| frost_assets::aseprite::is(image)) else {
            continue;
        };
        let refused = |reason: String| RunError::Cook { path: file.to_owned(), reason };
        let source = fs::read(file).map_err(|error| refused(error.to_string()))?;
        let made = frost_remote::cooked_aseprite(file, &source, None).map_err(refused)?;
        tagged.push((image.to_owned(), made.clips));
    }
    Ok(tagged)
}

/// Whether a file of the game is a picture, by its name: a PNG, a JPEG or a KTX2 file.
pub(crate) fn is_picture(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".ktx2"].iter().any(|end| lower.ends_with(end))
}

/// A picture file's bytes as an exported game holds them: a JPEG file (by its first
/// bytes) as the PNG of its pixels, any other as it is. The error is the reader's.
pub(crate) fn shipped_picture(source: Vec<u8>) -> Result<Vec<u8>, String> {
    if !frost_assets::jpeg::is(&source) {
        return Ok(source);
    }
    let (width, height, rgba) = frost_assets::jpeg::decode(&source)?;
    Ok(frost_assets::image::encode(width, height, &rgba))
}

/// The game's files with each model's name made the cooked model's, `NAME.vmsh`, and
/// each atlas's the cooked atlas's, `NAME.vatl`.
pub(crate) fn cooked_names(names: &mut Vec<(PathBuf, String)>) {
    // A ground's pictures (its heights, its layers') go only inside the cooked ground.
    let heights: Vec<PathBuf> = names
        .iter()
        .filter(|(_, name)| name.to_ascii_lowercase().ends_with(".ground.toml"))
        .flat_map(|(file, _)| {
            let named =
                fs::read(file).map(|bytes| frost_assets::ground::pictures_of(&bytes)).unwrap_or_default();
            named.into_iter().map(|named| file.parent().unwrap_or(Path::new("")).join(named))
        })
        .collect();
    names.retain(|(file, _)| !heights.contains(file));
    // A scatter's places (the files its kinds name) go only inside the cooked scatter.
    let places: Vec<PathBuf> = names
        .iter()
        .filter(|(_, name)| name.to_ascii_lowercase().ends_with(".scatter.toml"))
        .flat_map(|(file, _)| {
            let named =
                fs::read(file).map(|bytes| frost_assets::scatter::places_of(&bytes)).unwrap_or_default();
            named.into_iter().map(|named| file.parent().unwrap_or(Path::new("")).join(named))
        })
        .collect();
    names.retain(|(file, _)| !places.contains(file));
    for (_, name) in names.iter_mut() {
        if is_model(name) {
            name.push_str(".vmsh");
        } else if is_atlas(name) {
            name.push_str(".vatl");
        } else if name.to_ascii_lowercase().ends_with(".ground.toml") {
            name.push_str(".vgrd");
        } else if name.to_ascii_lowercase().ends_with(".scatter.toml") {
            name.push_str(".vsct");
        }
    }
}

/// What an export ships of `file` under the name `to_name`: the file as it is, or, when
/// `to_name` is a picture's or a cooked model's or atlas's name, what is made of it for
/// `profile`, the files beside it that it names read from its folder.
pub(crate) fn shipped(file: &Path, to_name: &str, profile: &str) -> Result<Vec<u8>, RunError> {
    let refused = |reason: String| RunError::Cook { path: file.to_owned(), reason };
    if is_picture(to_name) {
        let source = fs::read(file).map_err(|error| refused(error.to_string()))?;
        // Asked for in blocks: the KTX2 file of them under the picture's own name (a picture
        // is told by its first bytes), or, where the cook keeps its pixels, as ever.
        let blocks = frost_remote::picture_in_blocks(file, &source, profile).map_err(refused)?;
        return match blocks {
            Some(made) => Ok(made),
            None => shipped_picture(source).map_err(refused),
        };
    }
    if ![".vmsh", ".vatl", ".vgrd", ".vsct"].iter().any(|end| to_name.ends_with(end)) {
        return fs::read(file)
            .map_err(|error| RunError::Write { path: file.to_owned(), reason: error.to_string() });
    }
    let source = fs::read(file).map_err(|error| refused(error.to_string()))?;
    let folder = file.parent().unwrap_or(Path::new("")).to_owned();
    let beside = |name: &str| {
        let path = folder.join(name);
        fs::read(&path)
            .map_err(|error| format!("it names {} beside it, which cannot be read ({error})", slashed(&path)))
    };
    let name = file.to_string_lossy();
    let listed = frost_remote::listed(&folder);
    // An atlas in blocks through the cache: its page is made into them once.
    let cached = match to_name {
        // An Aseprite file: the atlas the cook makes of it, as any atlas is shipped.
        atlas if atlas.ends_with(".vatl") && frost_assets::aseprite::is(&name) => {
            let blocks = frost_assets::in_blocks(profile).1;
            Some(frost_remote::cooked_aseprite(file, &source, blocks).map(|made| made.atlas.to_bytes()))
        }
        atlas if atlas.ends_with(".vatl") => {
            frost_remote::atlas_in_blocks(file, &source, &beside, &listed, profile)
        }
        model if model.ends_with(".vmsh") => {
            Some(frost_remote::model_shipped(file, &source, &beside, profile))
        }
        _ => None,
    };
    // No importer takes a file that is itself what a cook made (a game holding `NAME.vsct`
    // and no `NAME`): it plays, and there is nothing to cook it from.
    let cooked = cached
        .or_else(|| frost_assets::cook_uncached_listed(&name, &source, profile, &beside, &listed))
        .unwrap_or_else(|| {
            let end = to_name.rsplit('.').next().unwrap_or_default();
            let from = to_name.strip_suffix(&format!(".{end}")).unwrap_or(to_name);
            Err(format!(
                "{} ({from}): write that file, which the game is exported from (a scatter's places are text, a file a kind names with `places`)",
                frost_assets::NO_SOURCE
            ))
        });
    cooked.map_err(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Writes what an export ships of `file` to `to`.
    fn copy(file: &Path, to: &Path, profile: &str) -> Result<(), RunError> {
        let bytes = shipped(file, &to.to_string_lossy(), profile)?;
        fs::write(to, bytes)
            .map_err(|error| RunError::Write { path: to.to_owned(), reason: error.to_string() })
    }

    #[test]
    fn an_export_ships_a_jpeg_as_the_png_of_its_pixels_under_its_own_name() {
        let art = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/jpeg/art");
        let folder = frost_platform::test_folder().join(format!("frost_models_unit_{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        // A sprite's JPEG, and one a model names beside it: both by the name the game says.
        for name in ["sign.jpeg", "boards.jpg"] {
            let to = folder.join(name);
            copy(&art.join(name), &to, "desktop").unwrap();
            let shipped = fs::read(&to).unwrap();
            assert!(shipped.starts_with(b"\x89PNG"), "{name}: a player reads PNG alone");
            let source = fs::read(art.join(name)).unwrap();
            assert_eq!(
                frost_assets::image::decode(&shipped),
                frost_assets::jpeg::decode(&source),
                "{name}: the pixels a tool draws from the JPEG"
            );
        }
        // A PNG is shipped as it is, byte for byte, whatever it is called.
        let png = frost_assets::image::encode(1, 1, &[1, 2, 3, 4]);
        fs::write(folder.join("dot-source.jpg"), &png).unwrap();
        copy(&folder.join("dot-source.jpg"), &folder.join("dot.jpg"), "web").unwrap();
        assert_eq!(fs::read(folder.join("dot.jpg")).unwrap(), png);
        // One that cannot be read stops the export with the cook's refusal and its code.
        let whole = fs::read(art.join("boards.jpg")).unwrap();
        fs::write(folder.join("cut.jpg"), &whole[..whole.len() / 2]).unwrap();
        let refused = copy(&folder.join("cut.jpg"), &folder.join("out.jpg"), "desktop").unwrap_err();
        let said = refused.to_string();
        assert!(
            said.starts_with("E0534: ") && said.contains("cut.jpg cannot be cooked: it is a JPEG file "),
            "{said}"
        );
        let _ = fs::remove_dir_all(&folder);
    }
}
