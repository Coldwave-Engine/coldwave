//! Keys that go down and are bound to no action: the game never hears of them, so the
//! session is told, for `blame.input` to say where a press went. Only a program with the
//! protocol keeps them; a player has none of this.

use frost_platform::{Binding, Key, Keys};

use super::{binding, Play};
use crate::error::RemoteError;
use crate::session::Session;

/// Every key and button the project binds to an action, for any player.
pub(super) fn bound(session: &Session) -> Result<Vec<Key>, RemoteError> {
    let mut keys = Vec::new();
    for bound in session.keys() {
        match binding(session.path(), bound)? {
            Binding::Button(key) => keys.push(key),
            Binding::Axis { negative, positive } => keys.extend([negative, positive]),
            Binding::Stick(_) | Binding::Relative(_) => {}
        }
    }
    Ok(keys)
}

impl Play {
    /// Tells the session of each key down in `keys` that was not before and is bound to
    /// nothing, as of the step that reads these keys next. Looked at only when the keys
    /// changed.
    pub(super) fn tell_loose(&self, session: &mut Session, keys: Keys) {
        let before = self.previous.keys;
        if keys == before {
            return;
        }
        let step = session.steps() + 1;
        let went = |key: &Key| keys.down(*key) && !before.down(*key) && !self.bound.contains(key);
        for key in Key::all().filter(went) {
            session.game.log.went.loose(step, key);
        }
    }
}
