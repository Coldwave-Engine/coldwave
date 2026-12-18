//! One field sampled after a change test has found its first difference.

use serde_json::{json, Value};

use crate::commands::{entity, field_value};
use crate::session::Session;

impl Session {
    /// Reads only this field and its last writer at the current step, without seeking.
    /// An absent thing, component or field has `present: false`. Tracking must be on
    /// before stepping to know script writers. Used only on a failing test's replay.
    pub fn change_value(&self, thing: &str, part: &str, field: &str) -> Value {
        frost_profile::count("change.snapshots", 1);
        let world = self.world();
        let found = entity(self, thing).ok().and_then(|entity| {
            let component = world.component(part)?;
            let value = world.get(entity, component, field).ok()?;
            Some((field_value(&value), crate::blame::field_writer(self, entity, component, field)))
        });
        match found {
            Some((value, writer)) => {
                json!({"step": self.steps(), "present": true, "value": value, "writer": writer})
            }
            None => json!({"step": self.steps(), "present": false, "value": null, "writer": null}),
        }
    }
}
