//! Importers are data: one TOML file each in `importers/`, which says the importer's
//! name, its version and the file names it takes. The cook function behind each name is
//! Rust, in `cook.rs`; the file is what `frost check`, the editor and the reference read.

use toml::de::{DeTable, DeValue};

/// The importers' files, built into the program.
const FILES: &[(&str, &str)] = &[
    ("importers/image.toml", include_str!("../importers/image.toml")),
    ("importers/model.toml", include_str!("../importers/model.toml")),
    ("importers/atlas.toml", include_str!("../importers/atlas.toml")),
    ("importers/ground.toml", include_str!("../importers/ground.toml")),
    ("importers/scatter.toml", include_str!("../importers/scatter.toml")),
    ("importers/aseprite.toml", include_str!("../importers/aseprite.toml")),
    ("importers/shape.toml", include_str!("../importers/shape.toml")),
];

/// One importer, as its file describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Importer {
    /// Its name, which names the cook function too.
    pub name: String,
    /// Raised by hand whenever its cooked bytes for any source would change: for people,
    /// who read it, and for the cache, whose `importers` file names it.
    pub version: u32,
    /// The number of the code that cooks with it, as this program was built (`build.rs`):
    /// every importer's is the whole cook's. A blob's key holds it beside `version`, so a
    /// cook whose code differs never takes another's blob, whether or not a version was
    /// raised.
    pub code: &'static str,
    /// The file name endings it takes, without the dot, in lower case.
    pub extensions: Vec<String>,
}

impl Importer {
    /// Every importer, in the order of their files.
    pub fn all() -> Vec<Importer> {
        FILES
            .iter()
            .map(|(file, text)| read(text).unwrap_or_else(|problem| panic!("{file}: {problem}")))
            .collect()
    }

    /// The importer that takes a file of this path, by its ending, if one does: the
    /// longest ending that fits (`.atlas.toml` before `.toml`).
    pub fn of(path: &str) -> Option<Importer> {
        let lower = path.to_ascii_lowercase();
        let fits = |end: &String| lower.len() > end.len() + 1 && lower.ends_with(&format!(".{end}"));
        Self::all()
            .into_iter()
            .filter_map(|importer| {
                let longest = importer.extensions.iter().filter(|end| fits(end)).map(String::len).max()?;
                Some((longest, importer))
            })
            .max_by_key(|(longest, _)| *longest)
            .map(|(_, importer)| importer)
    }
}

fn read(text: &str) -> Result<Importer, String> {
    let table = DeTable::parse(text).map_err(|error| error.message().to_owned())?;
    let table = table.get_ref();
    let get =
        |key: &str| table.iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value.get_ref());
    let name = match get("name") {
        Some(DeValue::String(name)) => name.to_string(),
        _ => return Err("`name` must be a string".to_owned()),
    };
    let version = match get("version") {
        Some(DeValue::Integer(number)) => {
            number.as_str().parse::<u32>().map_err(|error| error.to_string())?
        }
        _ => return Err("`version` must be a whole number".to_owned()),
    };
    let extensions = match get("extensions") {
        Some(DeValue::Array(list)) => list
            .iter()
            .map(|item| match item.get_ref() {
                DeValue::String(end) => Ok(end.to_string()),
                _ => Err("`extensions` must be a list of strings".to_owned()),
            })
            .collect::<Result<_, _>>()?,
        _ => return Err("`extensions` must be a list of strings".to_owned()),
    };
    Ok(Importer { name, version, code: code(), extensions })
}

#[cfg(not(test))]
fn code() -> &'static str {
    env!("FROST_COOK_SOURCE")
}

#[cfg(test)]
thread_local! {
    /// What a test says the cook's code is: another build of it, in one program.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    pub(crate) static CODE: std::cell::Cell<&'static str> =
        const { std::cell::Cell::new(env!("FROST_COOK_SOURCE")) };
}

#[cfg(test)]
fn code() -> &'static str {
    CODE.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_importer_file_reads_and_names_a_cook_function() {
        let all = Importer::all();
        assert_eq!(
            all.iter().map(|importer| importer.name.as_str()).collect::<Vec<_>>(),
            ["image", "model", "atlas", "ground", "scatter", "aseprite", "shape"]
        );
        assert_eq!(Importer::of("art/Hero.ASE").map(|importer| importer.name), Some("aseprite".to_owned()));
        assert_eq!(
            Importer::of("art/hero.aseprite").map(|importer| importer.name),
            Some("aseprite".to_owned())
        );
        assert_eq!(Importer::of("rooms/hall.glb").map(|importer| importer.name), Some("model".to_owned()));
        assert_eq!(Importer::of("art/Hero.PNG").map(|importer| importer.name), Some("image".to_owned()));
        assert_eq!(
            Importer::of("art/hero.atlas.toml").map(|importer| importer.name),
            Some("atlas".to_owned())
        );
        assert_eq!(
            Importer::of("art/lantern.shape.toml").map(|importer| importer.name),
            Some("shape".to_owned())
        );
        assert_eq!(Importer::of("level.toml"), None, "a scene is read as written");
        assert_eq!(Importer::of(".png"), None, "an ending is not a name");
        assert_eq!(Importer::of("main.luau"), None);
        assert_eq!(Importer::of("README"), None);
    }
}
