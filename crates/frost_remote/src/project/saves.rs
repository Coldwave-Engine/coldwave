//! The parts of a project file that are about saves: the game's `id`, which names
//! where a shipped game keeps them, and the `saves` a recording starts from. Also a
//! recording that is a file of its own, which may declare the same.

use toml::de::DeTable;

use super::{find, line_at, Item, ProjectError, Reader, Stretch};
use crate::saves::{self, Slots};

impl Reader<'_> {
    /// The game's id.
    pub(super) fn id(&self, item: Item<'_, '_>) -> Result<String, ProjectError> {
        let id = self.string("id", item)?;
        let problem = format!(
            "is \"{id}\", which cannot be an id. An id is 1 to 64 of the letters a to z, the digits, `-`, `_` and `.`, starting with a letter or a digit, like \"cinder\" or \"com.example.cinder\": it names the folder a player's saves are kept in."
        );
        let bad =
            ProjectError::BadValue { path: "id".to_owned(), problem, line: self.line(item.span().start) };
        saves::is_id(&id).then_some(id).ok_or(bad)
    }

    /// The frame a recording was made in: `[width, height]`, each from 1 to 4096.
    pub(super) fn frame(&self, path: &str, item: Item<'_, '_>) -> Result<(u32, u32), ProjectError> {
        let expected = "the frame the recording was made in, a list of two whole numbers: [width, height]";
        let sides = item.get_ref().as_array().filter(|sides| sides.len() == 2);
        let sides = sides.ok_or_else(|| self.wrong(path, expected, item))?;
        let side =
            |at: usize| self.whole(&format!("{path}[{at}]"), &sides[at], 1, 4096, "a side of the frame");
        Ok((side(0)? as u32, side(1)? as u32))
    }

    /// The saves a recording starts from: a table of slots, each a table.
    pub(super) fn saves(&self, path: &str, item: Item<'_, '_>) -> Result<Slots, ProjectError> {
        let mut slots = Slots::new();
        for (slot, held) in self.table(path, item)?.iter() {
            let slot_path = format!("{path}.{}", slot.get_ref());
            let bad = |problem: String| ProjectError::BadValue {
                path: slot_path.clone(),
                problem: format!("cannot be a save: {problem}"),
                line: self.line(slot.span().start),
            };
            let data = saves::table(self.table(&slot_path, held)?, self.text, "data")
                .map_err(|unfit| bad(format!("`{}` {}.", unfit.path, unfit.problem)))?;
            saves::written(slot.get_ref(), &data).map_err(bad)?;
            slots.push((slot.get_ref().to_string(), data));
        }
        if slots.len() > saves::MOST_SLOTS {
            return Err(ProjectError::BadValue {
                path: path.to_owned(),
                problem: format!("has {} slots, and a game has at most {}.", slots.len(), saves::MOST_SLOTS),
                line: self.line(item.span().start),
            });
        }
        slots.sort_by(|(a, _), (b, _)| a.cmp(b));
        Ok(slots)
    }
}

/// What a recording that is a file of its own says: its stretches, the saves it starts
/// from and the frame it was made in, each `None` when it does not say.
pub(crate) type Recorded = (
    Vec<Stretch>,
    Option<Slots>,
    Option<(u32, u32)>,
    Option<[f32; 4]>,
    crate::activity::Changes,
    Vec<crate::reloaded::Reload>,
);

/// Reads a recording that is a file of its own: the `recording` key as a project file
/// writes it under `[input]`, with the `saves` it starts from when it starts from any
/// and the `frame` it was made in when that is not `[window] size`, and nothing else.
/// This is what `input.history` returns.
pub(crate) fn parse_recording(
    text: &str,
    actions: &[String],
    players: u8,
    free: &[bool],
) -> Result<Recorded, ProjectError> {
    let root = DeTable::parse(text).map_err(|error| ProjectError::Syntax {
        message: error.message().to_owned(),
        line: error.span().map(|span| line_at(text, span.start)),
    })?;
    let reader = Reader { text };
    reader.only(root.get_ref(), "", &super::keys::names(super::keys::RECORDED))?;
    let stretches = match find(root.get_ref(), "recording") {
        Some(item) => reader.recording(item, actions, players, free)?,
        None => Vec::new(),
    };
    let start = find(root.get_ref(), "saves").map(|item| reader.saves("saves", item)).transpose()?;
    let frame = find(root.get_ref(), "frame").map(|item| reader.frame("frame", item)).transpose()?;
    let safe = find(root.get_ref(), "safe").map(|item| reader.insets("safe", item)).transpose()?;
    let activity = find(root.get_ref(), "activity")
        .map(|item| reader.activity("activity", item))
        .transpose()?
        .unwrap_or_default();
    let reloads = find(root.get_ref(), "reloads").map(|item| reader.reloads("reloads", item)).transpose()?;
    Ok((stretches, start, frame, safe, activity, reloads.unwrap_or_default()))
}
