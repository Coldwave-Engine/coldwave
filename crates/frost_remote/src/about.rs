//! What a component and its fields are, in a sentence: for an editor's completion and
//! hover. The engine's components have theirs in the tables of each crate's reference;
//! a game's own have them in the comment lines above their declarations:
//!
//! ```toml
//! # Something the hero can pick up.
//! [components.Coin]
//! # How many points it is worth.
//! worth = 1
//! ```
//!
//! A comment is documentation and nothing else: it is read from the text after the
//! project has loaded, it is never checked, and none or an odd one is no error and no
//! warning. A field has a line of its own only in this form: a component written on
//! one line (`Coin = { worth = 1 }` under `[components]`) has a sentence for itself and
//! none for its fields.

use toml::de::{DeTable, DeValue};

/// The sentences a project file's comments give its own components.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// Each component a comment says anything of.
    components: Vec<Said>,
}

/// What the comments say of one component.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Said {
    /// The component's name.
    name: String,
    /// What the comment above it says.
    own: Option<String>,
    /// What the comment above each field says, by the field's name.
    fields: Vec<(String, String)>,
}

/// The comment lines right above the line `byte` is on, as one sentence: each without
/// its `#`, joined by a space. A line that is not a comment ends them, a blank one too.
fn above(text: &str, byte: usize) -> Option<String> {
    let start = text[..byte.min(text.len())].rfind('\n').map_or(0, |at| at + 1);
    let mut lines: Vec<&str> = Vec::new();
    for line in text[..start].lines().rev() {
        let Some(words) = line.trim().strip_prefix('#') else { break };
        lines.push(words.trim());
    }
    lines.reverse();
    let said = lines.join(" ").trim().to_owned();
    (!said.is_empty()).then_some(said)
}

/// Whether the key at `byte` is the first thing on its line.
fn leads(text: &str, byte: usize) -> bool {
    let start = text[..byte.min(text.len())].rfind('\n').map_or(0, |at| at + 1);
    text[start..byte].trim_matches(|letter: char| letter == '[' || letter.is_whitespace()).is_empty()
}

impl About {
    /// Reads the comments above the components a project file declares. A text that
    /// is not a project file, or declares none, has none.
    pub fn of_project(text: &str) -> Self {
        let Ok(root) = DeTable::parse(text) else { return Self::default() };
        let root = root.get_ref();
        let find = |key: &str| root.iter().find(|(name, _)| name.get_ref() == key).map(|(_, value)| value);
        // A scene may name an entity `components`; only a project file has a `scene`.
        let project = find("scene").is_some_and(|scene| scene.get_ref().is_str());
        let Some(DeValue::Table(declared)) =
            find("components").filter(|_| project).map(|item| item.get_ref())
        else {
            return Self::default();
        };
        let mut components = Vec::new();
        for (name, fields) in declared {
            // `[components.Coin]` names it inside the header; `Coin = {}` leads its line.
            let own = above(text, name.span().start);
            let mut said = Vec::new();
            for (field, _) in fields.get_ref().as_table().into_iter().flatten() {
                let at = field.span().start;
                // A field on its component's line has no comment of its own.
                if let Some(sentence) = above(text, at).filter(|_| leads(text, at)) {
                    said.push((field.get_ref().to_string(), sentence));
                }
            }
            if own.is_some() || !said.is_empty() {
                components.push(Said { name: name.get_ref().to_string(), own, fields: said });
            }
        }
        Self { components }
    }

    /// What a component is (`field` is `None`) or what one of its fields is: the
    /// project's comment, or else what the engine's reference says of its own. `None`
    /// when nothing says.
    pub fn of(&self, component: &str, field: Option<&str>) -> Option<&str> {
        let written = self.components.iter().find(|said| said.name == component);
        let said = match (written, field) {
            (Some(said), None) => said.own.as_deref(),
            (Some(said), Some(field)) => {
                said.fields.iter().find(|(name, _)| name == field).map(|(_, sentence)| sentence.as_str())
            }
            (None, _) => None,
        };
        said.or_else(|| engine(component, field))
    }
}

impl crate::Session {
    /// The sentences the game's project file gives its own components, read from the
    /// file as it is now.
    pub fn about(&self) -> About {
        self.source().read(self.path()).map_or_else(|_| About::default(), |text| About::of_project(&text))
    }
}

/// The references whose tables describe the engine's components: a row for what each
/// component is, with its Field cell empty, then a row a field:
/// `| Component | Field | Type | Default | Meaning |`. Each crate's tests hold its table
/// to the components it declares, a row for each among them, so what the reference
/// says and what an editor is told are one text.
const TABLES: &[&str] = &[
    #[cfg(feature = "render")]
    frost_render::REFERENCE,
    crate::REFERENCE,
    #[cfg(feature = "anim")]
    frost_anim::REFERENCE,
    #[cfg(feature = "physics")]
    frost_physics::REFERENCE,
    #[cfg(feature = "ui")]
    frost_ui::REFERENCE,
];

/// What the engine's reference says one of its components is (`field` is `None`), or a
/// field of one: the tables' rows read once a program, each by its component and field
/// cells (the first row of a pair that says something).
fn engine(component: &str, field: Option<&str>) -> Option<&'static str> {
    static ROWS: std::sync::OnceLock<std::collections::HashMap<String, &'static str>> =
        std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| {
        let mut rows = std::collections::HashMap::new();
        for row in TABLES.iter().flat_map(|table| table.lines()).filter(|line| line.starts_with("| `")) {
            // The first four cells hold no `|`; the meaning may (`\|`), so it is the rest.
            let mut cells = row.splitn(6, '|').skip(1).map(str::trim);
            let (Some(component), Some(field), Some(meaning)) = (cells.next(), cells.next(), cells.nth(2))
            else {
                continue;
            };
            let meaning = meaning.trim_end_matches('|').trim_end();
            if !meaning.is_empty() {
                rows.entry(format!("{component}|{field}")).or_insert(meaning);
            }
        }
        rows
    });
    let field = field.map_or_else(String::new, |field| format!("`{field}`"));
    rows.get(&format!("`{component}`|{field}")).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = "scene = \"s.toml\"\n\n# The game's own.\n[components]\n# A thing to pick up.\n#   Worth points.\nCoin = { worth = 1 }\nPlain = {}\n\n# Whoever is played.\n[components.Hero]\n# How fast it falls,\n# in units a second.\nvy = 0.0\n\n# Not this field's: a blank line is between.\n\ngrounded = false\nlives = { value = 3, min = 0, max = 5 } # after it, not above\n";

    #[test]
    fn a_comment_above_a_component_or_a_field_is_its_sentence() {
        let about = About::of_project(PROJECT);
        assert_eq!(about.of("Coin", None), Some("A thing to pick up. Worth points."));
        assert_eq!(about.of("Coin", Some("worth")), None, "a field on its component's line has none");
        assert_eq!(about.of("Plain", None), None, "the comment above is Coin's");
        assert_eq!(about.of("Hero", None), Some("Whoever is played."));
        assert_eq!(about.of("Hero", Some("vy")), Some("How fast it falls, in units a second."));
        assert_eq!(about.of("Hero", Some("grounded")), None);
        assert_eq!(about.of("Hero", Some("lives")), None);
        assert_eq!(about.of("Nobody", Some("x")), None);
    }

    #[test]
    fn comments_are_never_what_a_game_loads_by() {
        // The same project with every comment gone, or turned to nonsense, is the same
        // project: nothing but these sentences reads them.
        let bare: String =
            PROJECT.lines().filter(|line| !line.starts_with('#')).map(|line| format!("{line}\n")).collect();
        let parsed = |text: &str| crate::project::parse(text).unwrap().unwrap().components;
        assert_eq!(parsed(PROJECT), parsed(&bare));
        assert_eq!(About::of_project(&bare), About::default());
        // What is not a project file has no sentences, whatever it names `components`.
        assert_eq!(About::of_project("# A pile.\n[components]\n# One.\nSprite = {}\n"), About::default());
        assert_eq!(About::of_project("not toml ["), About::default());
    }

    #[test]
    fn the_engine_s_fields_have_the_sentences_of_its_reference() {
        let about = About::default();
        #[cfg(feature = "render")]
        assert_eq!(
            about.of("Transform", Some("x")),
            Some("The centre of what is drawn, in world units from the left edge")
        );
        #[cfg(feature = "ui")]
        assert!(about.of("Node", Some("parent")).unwrap().starts_with("The node this one is in"));
        #[cfg(feature = "render")]
        assert_eq!(about.of("Rotation", None), Some("Turns the entity's rectangle and sprite"));
        #[cfg(feature = "render")]
        assert_eq!(
            about.of("Screen", None),
            Some("Keeps the entity in place on the frame: the camera does not move it")
        );
        #[cfg(feature = "ui")]
        assert_eq!(
            about.of("Choice", Some("options")),
            Some("What can be chosen, `\\|` between: `\"Low\\|Medium\\|High\"`")
        );
        assert_eq!(about.of("Transform", Some("nothing")), None);
        assert_eq!(about.of("Nothing", None), None);
    }

    #[test]
    fn every_component_of_the_engine_says_what_it_is() {
        // A scene with a node, a text in a style, a collider and an emitter has every
        // component the engine declares; a game's own are the project's to describe.
        let scene = "[menu]\nTransform = {}\nScreen = {}\nNode = {}\nText = {}\nFont = {}\n\n[wall]\nTransform = {}\nCollider = {}\n\n[fire]\nTransform = {}\nEmitter = {}\n";
        let session = crate::Session::from_files(
            std::path::Path::new("scene.toml"),
            [("scene.toml".to_owned(), scene)],
        )
        .unwrap();
        let about = session.about();
        let names: Vec<String> = session.components().map(|schema| schema.name().to_owned()).collect();
        #[cfg(all(feature = "render", feature = "anim", feature = "physics", feature = "ui"))]
        assert_eq!(names.len(), 57, "{names:?}");
        for name in &names {
            assert!(about.of(name, None).is_some_and(|said| !said.contains('|')), "{name} says nothing");
        }
    }
}
