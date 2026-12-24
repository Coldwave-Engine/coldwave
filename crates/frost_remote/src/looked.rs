//! `MouseLook` ([`frost_core::mouse_look_schema`]) in a session: which looks of the player at
//! this machine are given and not yet played. And whether what it and `AtOnce`
//! (`net/at_once.rs`) name is the project's.

use frost_core::{InputMap, World, MOUSE_LOOK};

use crate::error::RemoteError;

/// Each `MouseLook` and each `AtOnce` names an action, and only actions and sounds the project
/// has.
pub(crate) fn checked(
    world: &World,
    map: &InputMap,
    sounds: &[String],
    path: &std::path::Path,
) -> Result<(), RemoteError> {
    let refused = |reason| Err(RemoteError::Material { code: "E0617", path: path.to_owned(), reason });
    for shown in world.at_once(None) {
        let (action, sound) = (shown.action, shown.sound);
        if map.action(action).is_none() {
            return refused(format!("AtOnce names the action `{action}`, which is not in `[input] actions`; write the one whose press it shows, as `action = \"fire\"`"));
        }
        if !sound.is_empty() && !sounds.iter().any(|known| known == sound) {
            return refused(format!("AtOnce names the sound `{sound}`, which is not in the project's `sounds`; list it there, or leave `sound` out"));
        }
    }
    let Some(part) = world.component(MOUSE_LOOK).filter(|part| !world.is_empty(*part)) else { return Ok(()) };
    let wrong = world.entities(part).filter_map(|camera| world.looks_by(camera)).find_map(|by| {
        let unknown = by.iter().find(|name| !name.is_empty() && map.action(name).is_none());
        let none = by.iter().all(|name| name.is_empty());
        unknown.map(|name| format!("MouseLook names the action `{name}`, which is not in `[input] actions`; list it there, or name one that is")).or_else(|| {
            none.then(|| "a MouseLook names no action; write the ones the camera turns by, as `right = \"look_x\", up = \"look_y\"`".to_owned())
        })
    });
    wrong.map_or(Ok(()), refused)
}

#[cfg(all(feature = "net", feature = "3d"))]
impl crate::Session {
    /// The camera the player at this machine sees by, and its own place turned by what they
    /// looked and no step has played yet, where it has a `MouseLook`: what the window's next
    /// picture is drawn from. None in a game with nothing given ahead.
    pub(crate) fn looked(&self) -> Option<(frost_core::Entity, frost_core::Place)> {
        let (net, player) = (self.net.as_ref()?, self.shown_player());
        let rollback = net.rollback.as_ref().filter(|_| net.me == player.0)?;
        let world = &self.game.world;
        let camera = world.eyes(player).camera()?;
        let by =
            world.looks_by(camera)?.map(|name| self.game.map.names().iter().position(|known| known == name));
        let looks = rollback.given_ahead(player).map(|values| {
            by.map(|action| action.and_then(|action| values.get(action).copied()).unwrap_or(0.0))
        });
        Some((camera, world.looked(camera, looks, self.game.physics.queries().as_deref())?))
    }
}
