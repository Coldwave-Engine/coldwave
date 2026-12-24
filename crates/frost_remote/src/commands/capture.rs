//! The pointer's capture and motion over the protocol: `input.capture` holds what a client
//! stands in for of the device (whether it holds a player's pointer captured), as
//! `input.set` holds an action's value; and an action bound to the pointer's motion takes
//! a value past -1 to 1. And `input.page`: what a client says in a player's page's stead.

use frost_core::PlayerId;
use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

/// Whether the action `name` is bound to the pointer's motion (`MouseWheel`,
/// `MouseWheelX`, `MouseDeltaX`, `MouseDeltaY`) for any player: its value has no end.
pub(crate) fn relative(session: &Session, name: &str) -> bool {
    session.keys().iter().any(|bound| {
        bound.action == name
            && bound.negative.is_none()
            && frost_platform::Relative::named(&bound.positive).is_some()
    })
}

pub(crate) fn input_capture(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let player = args.get("player").and_then(Value::as_u64).unwrap_or_default();
    if player >= u64::from(session.players()) {
        return Err(RemoteError::UnknownName {
            what: "player",
            name: player.to_string(),
            known: (0..session.players()).map(|player| player.to_string()).collect(),
        });
    }
    let granted = args.get("granted").and_then(Value::as_bool).unwrap_or_default();
    let player = PlayerId(player as u8);
    session.set_input_captured(player, granted);
    Ok(json!({"player": player.0, "granted": granted, "asked": session.capture_asked(player)}))
}

pub(crate) fn input_page(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let refused = |problem: String| RemoteError::BadParams { command: "input.page".into(), problem };
    let player = match args.get("player").and_then(Value::as_u64) {
        Some(player) => session.player(player)?,
        None => session.shown_player(),
    };
    let name = args.text("name").to_owned();
    let said = args.get("said").map(|value| crate::saves::protocol::data(value, "said"));
    let said = match said.transpose() {
        Err(RemoteError::Save { problem }) => return Err(refused(problem)),
        said => said?.unwrap_or(frost_core::Data::empty()),
    };
    session.say_page(player, &name, said)?;
    Ok(json!({"player": player.0, "name": name}))
}
