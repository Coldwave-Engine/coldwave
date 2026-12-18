//! The `[terrains]` table of a project file: for a tileset picture, which of its cells
//! draws a terrain character for each arrangement of its neighbours (`frost_render`'s
//! `terrain.rs` reads the keys and has the rule).

use super::{find, Item, ProjectError, Reader};

/// One terrain set as the project file writes it, its keys read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TerrainSpec {
    /// Its name under `[terrains]`.
    pub(crate) name: String,
    /// The picture it is drawn on, as a map's `image` names it.
    pub(crate) image: String,
    pub(crate) set: frost_render::Terrain,
}

impl Reader<'_> {
    pub(super) fn terrains(&self, item: Item<'_, '_>) -> Result<Vec<TerrainSpec>, ProjectError> {
        let mut sets: Vec<TerrainSpec> = Vec::new();
        for (name, item) in self.table("terrains", item)? {
            let path = format!("terrains.{}", name.get_ref());
            let table = self.table(&path, item)?;
            self.only(table, &format!("{path}."), &super::keys::names(super::keys::TERRAIN))?;
            let bad = |key: &str, problem: String, at: usize| ProjectError::BadValue {
                path: format!("{path}{key}"),
                problem,
                line: self.line(at),
            };
            let text = |key: &str, what: &str| match find(table, key) {
                Some(item) => Ok((self.string(&format!("{path}.{key}"), item)?, item.span().start)),
                None => Err(bad("", format!("has no `{key}`: {what}"), item.span().start)),
            };
            let (image, at) =
                text("image", "the tileset picture the set is drawn on, as maps name it in `image`.")?;
            if let Some(other) = sets.iter().find(|set| set.image == image) {
                let problem = format!(
                    "is \"{image}\", which the set `{}` is drawn on: a picture has one set. Make them one set, its keys naming every terrain.",
                    other.name
                );
                return Err(bad(".image", problem, at));
            }
            let (matching, matched_at) = text(
                "match",
                "\"corners\", \"sides\" or \"both\": how a tile is matched to the cells round it.",
            )?;
            let (keys, keys_at) = text("keys", "the picture drawn again in characters, a block a cell.")?;
            let set = frost_render::Terrain::read(&matching, &keys).map_err(|error| match error.line {
                None if error.problem.starts_with("is ") => bad(".match", error.problem, matched_at),
                None => bad(".keys", error.problem, keys_at),
                Some(line) => ProjectError::BadValue {
                    path: format!("{path}.keys"),
                    problem: error.problem,
                    line: self
                        .line(keys_at)
                        .map(|first| first + line + usize::from(self.opens_a_line(keys_at))),
                },
            })?;
            sets.push(TerrainSpec { name: name.get_ref().to_string(), image, set });
        }
        Ok(sets)
    }

    /// Whether the string at `at` is written over lines with its text starting on the
    /// next (`"""` and a line break, which TOML leaves out of the string).
    fn opens_a_line(&self, at: usize) -> bool {
        let rest = &self.text[at..];
        (rest.starts_with("\"\"\"") || rest.starts_with("'''"))
            && (rest[3..].starts_with('\n') || rest[3..].starts_with("\r\n"))
    }
}
