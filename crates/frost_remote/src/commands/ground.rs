//! `ground.at`: the height and the slope of the ground under a point, read from the
//! cooked heights the world's `Ground` parts name (`parts/grounds.rs`).

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::session::Session;

pub(crate) fn ground_at(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let number = |name: &str| {
        args.get(name).and_then(Value::as_f64).ok_or_else(|| RemoteError::BadParams {
            command: "ground.at".to_owned(),
            problem: format!("`{name}` is a number of metres, and it was not given as one"),
        })
    };
    let (x, z) = (number("x")?, number("z")?);
    let none = json!({"step": session.steps(), "entity": null, "height": null, "normal": null, "layers": []});
    let world = &session.game.world;
    let Some(found) = frost_core::Grounds::at(&session.game.painter.grounds, world, x, z) else {
        return Ok(none);
    };
    let name = world.name_of(found.entity).map_or_else(|| crate::commands::id(found.entity), str::to_owned);
    Ok(json!({
        "step": session.steps(),
        "entity": name,
        "height": found.height,
        "normal": found.normal,
        "layers": found.layers,
    }))
}
