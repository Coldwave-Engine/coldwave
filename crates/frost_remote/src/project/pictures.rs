//! The `[pictures]` table of a project file: which picture is used where there are two of
//! one, a KTX2 picture and a plain one (PNG or JPEG), and whether a sprite's pictures and
//! atlases are made into the device's blocks (`sprites = "blocks"`, `frost_assets::blocks`).

use super::{find, Item, ProjectError, Reader};

/// What `use` may say.
const USES: [&str; 2] = ["ktx2", "plain"];

/// Which pictures a game is shown with: the project's `[pictures]` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pictures {
    /// `use = "plain"`: the plain picture where a texture names two, and no KTX2 picture
    /// anywhere but in the files of `ktx2`. Left out, or "ktx2": a KTX2 picture that is
    /// there is used.
    pub plain: bool,
    /// The files (a model, or a sprite's picture) shown with plain pictures, whatever `use` says.
    pub plain_files: Vec<String>,
    /// The files shown with their KTX2 pictures, whatever `use` says; a sprite's picture or
    /// an atlas named here is made into blocks whatever `sprites` says, even where blocks
    /// change it more than the cook would let them.
    pub ktx2_files: Vec<String>,
    /// `sprites = "blocks"`: every sprite's or tilemap's picture and every atlas made into
    /// blocks where they draw it faithfully. Left out, or "plain": their pixels, as before.
    pub sprites_in_blocks: bool,
    /// `models = "blocks"`: every PNG or JPEG picture inside a model made into blocks with
    /// every level where they hold it faithfully (`Faithful::Linear`); `"small"`, its colour
    /// pictures in ETC1S (`Faithful::Small`); `"plain"` (None), their pixels. Left out:
    /// `MODELS_IN_BLOCKS`. The names are settled; the default awaits the maintainers'
    /// word.
    pub models: Option<Faithful>,
    /// Whether the game samples its pictures by the nearest pixel (`[window] filter`), which
    /// shows a picture's blocks magnified: the cook is stricter then.
    pub nearest: bool,
}

/// How a model's pictures are cooked when `[pictures] models` is left out: None, their
/// pixels, for now; `Some(Faithful::Linear)` is "blocks". On, the shots of every fixture with
/// a picture inside a model change by up to a few levels; the maintainers decide.
pub const MODELS_IN_BLOCKS: Option<Faithful> = None;

/// How strictly the cook holds a sprite's picture made into blocks to its pixels, as the
/// game asks for it ([`Pictures::blocks_for`]): `frost_assets::Faithful`.
pub use frost_assets::Faithful;

impl Default for Pictures {
    /// As a project with no `[pictures]` table has them.
    fn default() -> Self {
        Pictures {
            plain: false,
            plain_files: Vec::new(),
            ktx2_files: Vec::new(),
            sprites_in_blocks: false,
            models: MODELS_IN_BLOCKS,
            nearest: false,
        }
    }
}

impl Pictures {
    /// Whether the file the game calls `name` (a model, or a sprite's picture) is shown
    /// with plain pictures.
    pub fn plain_for(&self, name: &str) -> bool {
        let listed = |files: &[String]| files.iter().any(|file| file.replace('\\', "/") == name);
        match self.plain {
            true => !listed(&self.ktx2_files),
            false => listed(&self.plain_files),
        }
    }

    /// Whether the sprite's picture or atlas the game calls `name` is made into blocks, and
    /// how strictly: None for its pixels. A file `plain` names never is, one `ktx2` names
    /// always is; else every one is when `sprites = "blocks"` and `use` is not "plain".
    pub fn blocks_for(&self, name: &str) -> Option<Faithful> {
        let listed = |files: &[String]| files.iter().any(|file| file.replace('\\', "/") == name);
        if listed(&self.plain_files) {
            return None;
        }
        if listed(&self.ktx2_files) {
            return Some(Faithful::Any);
        }
        (self.sprites_in_blocks && !self.plain).then_some(match self.nearest {
            true => Faithful::Nearest,
            false => Faithful::Linear,
        })
    }

    /// Whether the pictures inside the model the game calls `name` are made into blocks,
    /// and how: None for its pixels. Never for a model shown with plain pictures (`plain`,
    /// or `use = "plain"`); else as `models` says.
    pub fn model_blocks_for(&self, name: &str) -> Option<Faithful> {
        self.models.filter(|_| !self.plain_for(name))
    }

    /// What `use` says, as it is written.
    pub fn used(&self) -> &'static str {
        USES[usize::from(self.plain)]
    }
}

/// The `[pictures]` table of a project file's `text`; as left out for a file that is no
/// project, or does not read: `frost export` cooks each model as this says.
pub fn pictures_of(text: &str) -> Pictures {
    super::parse(text).ok().flatten().map(|project| project.pictures).unwrap_or_default()
}

/// [`pictures_of`] the project file a game's `files` start with, read with `read`.
pub fn pictures_in(
    files: &[std::path::PathBuf],
    read: impl Fn(&std::path::Path) -> Option<String>,
) -> Pictures {
    files.first().and_then(|project| read(project)).as_deref().map(pictures_of).unwrap_or_default()
}

impl Reader<'_> {
    /// Reads the `[pictures]` table.
    pub(super) fn pictures(&self, item: Item<'_, '_>) -> Result<Pictures, ProjectError> {
        let table = self.table("pictures", item)?;
        self.only(table, "pictures.", &super::keys::names(super::keys::PICTURES))?;
        let mut pictures = Pictures::default();
        if let Some(item) = find(table, "use") {
            pictures.plain = match self.string("pictures.use", item)?.as_str() {
                "ktx2" => false,
                "plain" => true,
                other => {
                    return Err(ProjectError::BadValue {
                        path: "pictures.use".to_owned(),
                        problem: format!(
                            "is \"{other}\", but must be \"ktx2\" (a KTX2 picture that is there is used: what leaving it out means) or \"plain\" (the PNG or JPEG is used, and no KTX2 file is exported)."
                        ),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        if let Some(item) = find(table, "sprites") {
            pictures.sprites_in_blocks = match self.string("pictures.sprites", item)?.as_str() {
                "plain" => false,
                "blocks" => true,
                other => {
                    return Err(ProjectError::BadValue {
                        path: "pictures.sprites".to_owned(),
                        problem: format!(
                            "is \"{other}\", but must be \"blocks\" (a sprite's pictures and atlases made into the device's blocks as the game is cooked, a quarter of the graphics memory, where they draw faithfully) or \"plain\" (their pixels: what leaving it out means)."
                        ),
                        line: self.line(item.span().start),
                    })
                }
            };
            if pictures.sprites_in_blocks && pictures.plain {
                return Err(ProjectError::BadValue {
                    path: "pictures.sprites".to_owned(),
                    problem: "is \"blocks\" where `use` is \"plain\", which asks for no KTX2 picture: take one of the two out, or name the pictures to make into blocks in `ktx2`.".to_owned(),
                    line: self.line(item.span().start),
                });
            }
        }
        if let Some(item) = find(table, "models") {
            pictures.models = match self.string("pictures.models", item)?.as_str() {
                "plain" => None,
                "blocks" => Some(Faithful::Linear),
                "small" => Some(Faithful::Small),
                other => {
                    return Err(ProjectError::BadValue {
                        path: "pictures.models".to_owned(),
                        problem: format!(
                            "is \"{other}\", but must be \"blocks\" (each PNG or JPEG picture inside a model made into the device's blocks with every level as the game is cooked, a quarter of the graphics memory, where they draw faithfully), \"small\" (the same, its colour pictures in ETC1S: a fifth of the bytes to download, and visibly blockier) or \"plain\" (their pixels)."
                        ),
                        line: self.line(item.span().start),
                    })
                }
            };
        }
        for (key, files) in [("plain", &mut pictures.plain_files), ("ktx2", &mut pictures.ktx2_files)] {
            if let Some(item) = find(table, key) {
                *files = self.strings(&format!("pictures.{key}"), item)?;
            }
        }
        if let Some(both) = pictures.plain_files.iter().find(|file| pictures.ktx2_files.contains(file)) {
            let item = find(table, "ktx2").unwrap_or(item);
            return Err(ProjectError::BadValue {
                path: "pictures.ktx2".to_owned(),
                problem: format!(
                    "names \"{both}\", which `plain` names too: a file is shown with one or the other. Take it out of one list."
                ),
                line: self.line(item.span().start),
            });
        }
        Ok(pictures)
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::Pictures;

    fn read(text: &str) -> Result<Pictures, String> {
        parse(&format!("scene = \"a.toml\"\n{text}"))
            .map(|project| project.unwrap().pictures)
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_ktx2_picture_is_used_unless_the_project_asks_for_plain_ones_for_the_game_or_a_file() {
        let none = read("").unwrap();
        assert_eq!((none.plain, none.used()), (false, "ktx2"));
        assert!(!none.plain_for("art/hero.glb"), "left out: as before the key was there");
        assert_eq!(read("[pictures]\nuse = \"ktx2\"\n").unwrap(), none);

        let one = read("[pictures]\nplain = [\"art/hero.glb\"]\n").unwrap();
        assert!(one.plain_for("art/hero.glb") && !one.plain_for("art/rock.glb"));

        let all =
            read("[pictures]\nuse = \"plain\"\nktx2 = [\"art/rock.glb\", \"art/sign.ktx2\"]\n").unwrap();
        assert_eq!(all.used(), "plain");
        assert!(
            all.plain_for("art/hero.glb")
                && !all.plain_for("art/rock.glb")
                && !all.plain_for("art/sign.ktx2")
        );
    }

    #[test]
    fn sprites_are_in_blocks_when_asked_held_as_the_game_samples_them_but_for_the_files_named() {
        use super::Faithful;
        let none = read("").unwrap();
        assert_eq!(none.blocks_for("art/sky.png"), None, "left out: their pixels, as before");
        let asked = read("[pictures]\nsprites = \"blocks\"\nplain = [\"art/hero.png\"]\n").unwrap();
        assert_eq!(
            asked.blocks_for("art/sky.png"),
            Some(Faithful::Nearest),
            "the filter left out is nearest"
        );
        assert_eq!(asked.blocks_for("art/hero.png"), None);
        let linear = read("[pictures]\nsprites = \"blocks\"\n[window]\nfilter = \"linear\"\n").unwrap();
        assert_eq!(linear.blocks_for("art/sky.png"), Some(Faithful::Linear));
        let one = read("[pictures]\nktx2 = [\"art/sky.png\"]\n").unwrap();
        assert_eq!(
            (one.blocks_for("art/sky.png"), one.blocks_for("art/hill.png")),
            (Some(Faithful::Any), None)
        );
        let both = read("[pictures]\nuse = \"plain\"\nsprites = \"blocks\"\n").unwrap_err();
        assert!(both.contains("pictures.sprites") && both.contains("`use` is \"plain\""), "{both}");
        let wrong = read("[pictures]\nsprites = \"astc\"\n").unwrap_err();
        assert!(wrong.contains("must be \"blocks\"") && wrong.contains("\"plain\""), "{wrong}");
    }

    #[test]
    fn a_wrong_value_says_the_right_ones_and_a_file_in_both_lists_is_refused() {
        let wrong = read("[pictures]\nuse = \"png\"\n").unwrap_err();
        assert!(wrong.contains("pictures.use") && wrong.contains("line 3"), "{wrong}");
        assert!(wrong.contains("must be \"ktx2\"") && wrong.contains("or \"plain\""), "{wrong}");
        let both = read("[pictures]\nplain = [\"a.glb\"]\nktx2 = [\"a.glb\"]\n").unwrap_err();
        assert!(both.contains("pictures.ktx2") && both.contains("\"a.glb\""), "{both}");
        let unknown = read("[pictures]\nprefer = \"plain\"\n").unwrap_err();
        assert!(unknown.contains("prefer"), "{unknown}");
        let list = read("[pictures]\nplain = \"a.glb\"\n").unwrap_err();
        assert!(list.contains("pictures.plain"), "{list}");
    }
}
