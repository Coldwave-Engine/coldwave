//! What a project file says at a glance, read without loading its game.

use toml::de::{DeTable, DeValue};

use super::parse;

/// One key at the top of the file.
fn field<'a, 'i>(root: &'a DeTable<'i>, name: &str) -> Option<&'a DeValue<'i>> {
    root.iter().find(|(key, _)| key.get_ref() == name).map(|(_, value)| value.get_ref())
}

/// What a project file is at a glance, read without the rest of it: its `space` ("2d"
/// when it names none) and how many scenes it lists (`scene` and `scenes`). `None` for a
/// text that is no project file, its `scene` not a string: a scene, a stray file, a text
/// that is not TOML. A project file with a mistake elsewhere is still one.
pub fn outline(text: &str) -> Option<(String, usize)> {
    let root = DeTable::parse(text).ok()?;
    let field = |name| field(root.get_ref(), name);
    field("scene")?.as_str()?;
    let space = field("space").and_then(|space| space.as_str()).unwrap_or("2d").to_owned();
    let scenes = 1 + field("scenes").and_then(|scenes| scenes.as_array()).map_or(0, |scenes| scenes.len());
    Some((space, scenes))
}

/// The `id` and the `title` of a project file, read without loading its game. `None` for a
/// text that is no project file or has a mistake.
pub fn named(text: &str) -> Option<(Option<String>, Option<String>)> {
    parse(text).ok()?.map(|project| (project.id, project.title))
}

/// What a project file asks of the display, read without loading its game: the cap and
/// the scale (`[window] fps`, `[render] scale`), and whether a picture waits for the
/// display (`[window] vsync`). `None` for a text that is no project file or has a mistake.
pub fn display_asked(text: &str) -> Option<(frost_core::Display, bool)> {
    let project = parse(text).ok()??;
    Some((project.display, project.vsync))
}

/// The project file a saved test is a test of, as its `test_of` names it from the folder
/// (`test_of = "game.toml"`): what an editor files the test under. `None` when the key is
/// left out (then the folder's game.toml, as before there was a key) or the text is no
/// project file. It plays nothing differently.
pub fn test_of(text: &str) -> Option<String> {
    let root = DeTable::parse(text).ok()?;
    let field = |name| field(root.get_ref(), name);
    field("scene")?.as_str()?;
    field("test_of")?.as_str().map(str::to_owned)
}

/// Whether a project file has a recorded run (a `replay` table), read without the rest of
/// it: a project file with a mistake elsewhere still says so. False for a text that is no
/// project file.
pub fn recorded(text: &str) -> bool {
    let Ok(root) = DeTable::parse(text) else { return false };
    let field = |name| field(root.get_ref(), name);
    field("scene").is_some_and(|scene| scene.as_str().is_some())
        && field("replay").is_some_and(|replay| replay.is_table())
}
