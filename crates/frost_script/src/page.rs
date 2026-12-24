//! `page.say`, and what `events("page")` answers: a game and the web page it runs in
//! (`frost_core`'s `page.rs`). A request is written down here and handed to the page by the
//! program, as a sound is to the mixer; without a page it is nothing.

use std::cell::RefCell;
use std::rc::Rc;

use frost_core::{Data, DataKey, PageSaid, PageWord};
use mlua::{Lua, Result, Table, Value as LuaValue};

use crate::api::Context;
use crate::net::Asked;
use crate::sound::{only, player_of};
use crate::state::{capture, fill};

/// The most words a step says, and the most bytes one is as JSON.
const MOST: usize = 16;
const LONGEST: usize = 4096;

/// Installs the `page` table into `globals`.
pub(crate) fn install(
    lua: &Lua,
    globals: &Table,
    context: &Rc<RefCell<Context>>,
    out: &Rc<RefCell<Asked>>,
) -> Result<()> {
    let page = lua.create_table()?;
    let (ctx, out) = (Rc::clone(context), Rc::clone(out));
    let say =
        lua.create_function(move |lua, (name, value, options): (LuaValue, LuaValue, Option<Table>)| {
            let refused = |problem: &str| mlua::Error::runtime(format!("`page.say` {problem}"));
            let name = match &name {
                LuaValue::String(name) if (1..=64).contains(&name.as_bytes().len()) => {
                    name.to_str()?.to_owned()
                }
                _ => {
                    return Err(refused(
                        "needs the word's name first, 1 to 64 letters: page.say(\"won\", { score = 3 }).",
                    ))
                }
            };
            only("page.say", &options, &["player"])?;
            let ctx = ctx.borrow();
            let player = player_of("page.say", &ctx, &options)?;
            if ctx.looks {
                return Err(mlua::Error::runtime(crate::Pilot::refusal("page")));
            }
            // Held as a script's `state` would hold it, so what cannot be is refused with its place.
            let held = lua.create_table()?;
            held.raw_set("said", value)?;
            let held = capture(&held, &|| "page".to_owned()).map_err(|no| {
                refused(&format!("was given what a page cannot be: `{}` {}.", no.path, no.problem))
            })?;
            if !finite(&held) {
                return Err(refused("was given a number that is not one (0/0, or without end)."));
            }
            let mut json = String::new();
            match &held {
                Data::Table(entries) if !entries.is_empty() => write(&entries[0].1, &mut json),
                _ => json.push_str("null"),
            }
            if json.len() > LONGEST {
                return Err(refused(&format!(
                    "was given {} bytes, and a word is at most {LONGEST}: say less, or in parts.",
                    json.len()
                )));
            }
            let said = &mut out.borrow_mut().page;
            if said.len() >= MOST {
                return Err(refused(&format!(
                    "was called more than {MOST} times in one step: say what changed, once."
                )));
            }
            said.push(PageSaid { player: player.map(|player| player.0), name, json });
            Ok(())
        })?;
    page.raw_set("say", say)?;
    globals.raw_set("page", page)
}

/// Puts what a page said in its row of `events("page")`.
pub(crate) fn row(lua: &Lua, row: &Table, word: Option<&PageWord>) -> Result<()> {
    let Some(word) = word else { return Ok(()) };
    row.raw_set("player", word.player)?;
    row.raw_set("name", word.name.as_str())?;
    let held = lua.create_table()?;
    fill(lua, &held, &Data::table(vec![(DataKey::Text("said".into()), word.said.clone())]))?;
    row.raw_set("said", held.raw_get::<LuaValue>("said")?)
}

impl crate::ScriptHost {
    /// Takes what scripts said to the page since the last call, in order.
    pub fn take_page(&mut self) -> Vec<PageSaid> {
        std::mem::take(&mut self.net.borrow_mut().page)
    }
}

/// Whether every number in it is one JSON has.
fn finite(data: &Data) -> bool {
    match data {
        Data::Number(number) => number.is_finite(),
        Data::Table(entries) => entries.iter().all(|(_, value)| finite(value)),
        _ => true,
    }
}

/// Writes data as JSON: a table with keys 1 to n as a list, any other as an object.
fn write(data: &Data, out: &mut String) {
    match data {
        Data::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        // Rust writes the fewest digits that read back the same, and no exponent.
        Data::Number(value) => out.push_str(&value.to_string()),
        Data::Text(text) => quoted(text, out),
        Data::Numbers(_) => quoted(&data.text().unwrap_or_default(), out),
        Data::Table(entries) => {
            let in_place =
                |(at, (key, _)): (usize, &(DataKey, Data))| *key == DataKey::Number((at + 1) as f64);
            let list = !entries.is_empty() && entries.iter().enumerate().all(in_place);
            out.push(if list { '[' } else { '{' });
            for (at, (key, value)) in entries.iter().enumerate() {
                if at > 0 {
                    out.push(',');
                }
                if !list {
                    match key {
                        DataKey::Text(key) => quoted(key, out),
                        DataKey::Number(key) => quoted(&key.to_string(), out),
                    }
                    out.push(':');
                }
                write(value, out);
            }
            out.push(if list { ']' } else { '}' });
        }
    }
}

fn quoted(text: &str, out: &mut String) {
    out.push('"');
    for letter in text.chars() {
        match letter {
            '"' | '\\' => out.extend(['\\', letter]),
            letter if letter < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(letter))),
            letter => out.push(letter),
        }
    }
    out.push('"');
}
