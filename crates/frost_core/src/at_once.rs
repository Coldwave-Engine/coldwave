//! `AtOnce`: a thing its player sees, and a sound they hear, as they press, in a game played
//! over the net. A press counts in a step a little ahead (`[net] delay`, and what a slow
//! machine or a long way to a relay adds), and there the script shows the flash and asks for
//! the sound, as in a game alone. The component says which press it is and whether it would
//! do anything now, so the engine shows the flash and starts the sound with the hand, and lets
//! the script's own go by when their step comes: seen and heard once.
//!
//! Only the picture and the ear are given it. The shot, and all that others see of it, stay in
//! their step, and the thing's `Opacity` is lent to the drawing and put back, as a
//! [`MouseLook`](crate::MOUSE_LOOK)'s place is: no step, checksum or script ever sees it.

use crate::{Entity, PlayerId, Schema, Value, World};

/// The component's name.
pub const AT_ONCE: &str = "AtOnce";

/// The `AtOnce` component: declared in a game that names it.
pub fn at_once_schema() -> Schema {
    Schema::new(AT_ONCE)
        .field("player", Value::I32(0))
        .field("action", Value::Str(String::new()))
        .field("sound", Value::Str(String::new()))
        .field("volume", Value::F32(1.0))
        .field("steps", Value::I32(3))
        .field("ready", Value::Bool(false))
}

/// What a thing's `AtOnce` says.
#[derive(Clone, Copy, Debug)]
pub struct AtOnce<'a> {
    /// The thing it is on.
    pub thing: Entity,
    /// The action whose press shows it.
    pub action: &'a str,
    /// The sound played with it, empty for none.
    pub sound: &'a str,
    /// That sound's gain.
    pub volume: f32,
    /// How many steps it is shown.
    pub steps: u64,
    /// Whether a press would do now what it shows.
    pub ready: bool,
}

impl World {
    /// Every thing with an `AtOnce` for `player`'s presses, or with None for anybody's.
    pub fn at_once(&self, player: Option<PlayerId>) -> impl Iterator<Item = AtOnce<'_>> {
        let part = self.component(AT_ONCE);
        let things = part.into_iter().flat_map(|part| self.entities(part));
        things.enumerate().filter_map(move |(row, thing)| {
            let part = part?;
            let whose = self.column_i32(part, "player")?.at(row);
            player.is_none_or(|player| whose == i32::from(player.0)).then_some(())?;
            Some(AtOnce {
                thing,
                action: self.column_str(part, "action")?[row].as_str(),
                sound: self.column_str(part, "sound")?[row].as_str(),
                volume: self.column_f32(part, "volume")?.at(row),
                steps: self.column_i32(part, "steps")?.at(row).max(1) as u64,
                ready: self.column_bool(part, "ready")?.at(row),
            })
        })
    }

    /// Lends the world to `draw` with each of `lent` at an `Opacity` that is not its own, and
    /// puts its own back.
    pub fn drawn_faded<R>(&mut self, lent: &mut [(Entity, f32)], draw: impl FnOnce(&mut World) -> R) -> R {
        self.swap_opacity(lent.iter_mut());
        let drawn = draw(self);
        // From the last: a thing named twice has its first again.
        self.swap_opacity(lent.iter_mut().rev());
        drawn
    }

    fn swap_opacity<'a>(&mut self, lent: impl Iterator<Item = &'a mut (Entity, f32)>) {
        let Some(opacity) = self.component("Opacity") else { return };
        for (thing, alpha) in lent {
            if let Some(Value::F32(held)) = self.lend(*thing, opacity, "alpha", &Value::F32(*alpha)) {
                *alpha = held;
            }
        }
    }
}
