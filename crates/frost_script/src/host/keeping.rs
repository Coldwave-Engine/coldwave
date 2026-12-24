//! What a script keeps in `state`, taken from the world before it runs and left there after.

use frost_core::{Data, Entries, World};
use mlua::{Lua, Table};

use super::Script;
use crate::error::ScriptError;
use crate::state;

impl Script {
    /// Takes `state` from the world when the world holds something else than this script
    /// last stored: the world was rolled back, or a client wrote to it. The script runs
    /// next, so what the table holds is known no longer.
    pub(super) fn restore(&mut self, lua: &Lua, globals: &Table, world: &World) {
        let known = self.held.take();
        let Some(held) = world.state(&self.name) else { return };
        let version = world.state_version(&self.name);
        if version == self.seen {
            return;
        }
        let turned = if let Data::Table(now) = held {
            // Where the version cannot say it is the write this table last matched (a copy put
            // back, a table that went on past the world's) the contents decide.
            let was = known.map_or_else(
                || state::changed(&self.state, now, &mut self.walk, &|| "state".to_owned(), 0),
                |known| Ok((known != *now).then_some(known)),
            );
            match was {
                Ok(None) => {
                    self.seen = version;
                    return;
                }
                Ok(Some(was)) => state::turn(lua, globals, &self.state, &was, now).is_ok(),
                Err(_) => false,
            }
        } else {
            false
        };
        // Filling a table only fails when memory runs out; the step that follows then
        // fails for the same reason and says so.
        if turned || state::fill(lua, &self.state, held).is_ok() {
            self.seen = version;
            self.put_back = true;
        }
    }

    /// The game is put back: a table that went on past what the world holds of it matches no
    /// version of it.
    pub(super) fn let_go(&mut self) {
        if std::mem::take(&mut self.ahead) {
            (self.seen, self.held) = (0, None);
        }
    }

    /// Writes `state` into the world when it changed since it was last stored. The
    /// world keeps the one copy, and what did not change in it stays the same memory.
    pub(super) fn store(&mut self, world: &mut World) -> Result<(), ScriptError> {
        let (none, whole) = (Entries::default(), || "state".to_owned());
        let was = match world.state(&self.name) {
            Some(Data::Table(was)) => Some(was),
            _ => None,
        };
        self.ahead = false;
        let now = state::changed(&self.state, was.unwrap_or(&none), &mut self.walk, &whole, 0).map_err(
            |refused| ScriptError::State {
                script: self.name.clone(),
                path: refused.path,
                problem: refused.problem,
            },
        )?;
        if let (None, Some(was)) = (&now, was) {
            self.held = Some(was.clone());
            return Ok(());
        }
        let now = now.unwrap_or_default();
        self.held = Some(now.clone());
        self.seen = world.set_state(&self.name, Data::Table(now));
        Ok(())
    }
}
