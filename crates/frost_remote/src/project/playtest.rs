//! The `[playtest]` table: what winning, losing and getting on are in this game, and who
//! plays it for `game.playtest` (`crate::playtest`). What the text alone can say is held
//! here. That a condition names what the game has is held to a loaded one
//! (`crate::playtest::verdict`).

use serde_json::{json, Value};
use toml::de::DeValue;

use super::{find, keys, line_at, Item, ProjectError, Reader};
use crate::commands::MAX_STEPS;

/// In how many steps nothing of `progress` changes before a play is stuck, when the table
/// does not say: half a minute.
const STUCK: u64 = 1_800;

/// The most reads of `progress`: each is a line of the answer.
const MOST_READS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Playtest {
    pub(crate) win: Written,
    pub(crate) lose: Option<Written>,
    pub(crate) progress: Vec<Written>,
    pub(crate) stuck: u64,
    /// The most steps of a play.
    pub(crate) steps: u64,
    /// The pilot's file and the line it is named on; `None`: the project's recording plays.
    pub(crate) pilot: Option<(String, usize)>,
    /// The table's own line.
    pub(crate) line: usize,
}

/// A condition or a read as the table has it: the JSON `goal.rs` reads, and its place.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Written {
    /// `playtest.win`, `playtest.progress[1]`.
    pub(crate) key: String,
    pub(crate) value: Value,
    pub(crate) line: usize,
}

impl Reader<'_> {
    pub(super) fn playtest(&self, item: Item<'_, '_>) -> Result<Playtest, ProjectError> {
        let table = self.table("playtest", item)?;
        self.only(table, "playtest.", &keys::names(keys::PLAYTEST))?;
        let refused = |key: &str, item: Item<'_, '_>, problem: &str| ProjectError::BadValue {
            path: key.to_owned(),
            problem: problem.to_owned(),
            line: self.line(item.span().start),
        };
        let condition = |name: &str| {
            find(table, name)
                .map(|item| self.written(format!("playtest.{name}"), item, keys::GOAL))
                .transpose()
        };
        let win = condition("win")?.ok_or_else(|| {
            refused("playtest", item, "does not say what winning is. Write it as a condition the game holds when it is won, such as `win = { field = \"Game.mode\", value = \"win\" }` or `win = { state = \"won\", value = true }`.")
        })?;
        let mut progress = Vec::new();
        if let Some(item) = find(table, "progress") {
            let path = "playtest.progress";
            let reads =
                item.get_ref().as_array().ok_or_else(|| self.wrong(path, "a list of tables", item))?;
            if reads.len() > MOST_READS {
                return Err(refused(path, item, &format!("lists {} reads, and it takes {MOST_READS} at most: the few that move only when the game gets on, such as its score or its level.", reads.len())));
            }
            for (at, read) in reads.iter().enumerate() {
                progress.push(self.written(format!("{path}[{at}]"), read, keys::READ)?);
            }
        }
        let steps = |name: &str, or: u64| match find(table, name) {
            Some(item) => self.whole(&format!("playtest.{name}"), item, 1, MAX_STEPS, "a number of steps"),
            None => Ok(or),
        };
        if let (Some(item), true) = (find(table, "stuck"), progress.is_empty()) {
            return Err(refused("playtest.stuck", item, "says when a game that does not get on is stuck, and the table does not say what getting on is. Name it as `progress = [{ field = \"Game.score\" }]`, or take `stuck` out."));
        }
        let pilot = find(table, "pilot")
            .map(|item| {
                let file = self.string("playtest.pilot", item)?;
                match file.ends_with(".luau") {
                    true => Ok((file, line_at(self.text, item.span().start))),
                    false => Err(refused("playtest.pilot", item, &format!("is \"{file}\", and a pilot is a Luau script (\"pilot.luau\"), for a game in C# too: it reads the game from outside."))),
                }
            })
            .transpose()?;
        Ok(Playtest {
            win,
            lose: condition("lose")?,
            progress,
            stuck: steps("stuck", STUCK)?,
            steps: steps("steps", MAX_STEPS)?,
            pilot,
            line: line_at(self.text, item.span().start),
        })
    }

    /// A table of plain values at `key`, with no key but those of `allowed`.
    fn written(
        &self,
        key: String,
        item: Item<'_, '_>,
        allowed: &[keys::Key],
    ) -> Result<Written, ProjectError> {
        let table = self.table(&key, item)?;
        self.only(table, &format!("{key}."), &keys::names(allowed))?;
        let mut value = serde_json::Map::new();
        for (name, item) in table.iter() {
            let plain = match item.get_ref() {
                DeValue::String(text) => Some(json!(text)),
                DeValue::Boolean(held) => Some(json!(held)),
                DeValue::Integer(number) => {
                    i64::from_str_radix(number.as_str(), number.radix()).ok().map(Value::from)
                }
                DeValue::Float(number) => {
                    number.as_str().parse::<f64>().ok().filter(|number| number.is_finite()).map(Value::from)
                }
                _ => None,
            };
            let plain = plain.ok_or_else(|| {
                self.wrong(&format!("{key}.{}", name.get_ref()), "a number, a string, true or false", item)
            })?;
            value.insert(name.get_ref().to_string(), plain);
        }
        Ok(Written { key, value: Value::Object(value), line: line_at(self.text, item.span().start) })
    }
}
