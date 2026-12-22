//! A clip of keys: a 2D skeleton's motion. Its bones are things under the one that plays
//! it (`Parent`), each with a `Transform` and a `Rotation` of its own, so where a bone is
//! comes from its parent's place as any thing's does, and what a clip writes is the world:
//! the checksum, a snapshot and a recording hold every pose. A clip of keys moves number
//! fields of those bones (`Rotation.angle`, `Transform.x`) from key to key, in a straight
//! line, as its time passes, and steps whole numbers and texts from key to key: which
//! picture a slot shows (`Sprite.frame`), and in what order (`Sprite.layer`). `[acts]` and
//! scripts choose it as they choose a sprite's.
//!
//! A key names its bone by the bone's own name: the thing called `PLAYER/BONE`, where
//! `PLAYER` is the name of the thing playing the clip (or of a thing it is under), or else
//! the one called `BONE` ([`World::bone`], which a 2D skin finds its bones by too). So one
//! clip moves every skeleton built with the same bones (`hero/arm`, `goblin/arm`).

use frost_core::{Entity, FieldType, Handle, Value, World};

use crate::AnimError;

/// The keys of one field of one bone, in the order of their times.
#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    /// The bone, as the key names it (see the top of this file).
    pub bone: String,
    /// The component of the field.
    pub component: String,
    /// The field: a number, a whole number or a text.
    pub field: String,
    /// Each key: its time in the clip, in seconds from its start, and the field's value
    /// then, `Value::F32` for a number or a whole number and `Value::Str` for a text. The
    /// first is at 0; the times grow.
    pub keys: Vec<(f32, Value)>,
}

/// A key's number: 0 for a text.
fn number(value: &Value) -> f32 {
    match value {
        Value::F32(number) => *number,
        _ => 0.0,
    }
}

impl Keys {
    /// The number at `time`: a key's at its time, a straight line between two, and the
    /// last past the last.
    pub fn at(&self, time: f32) -> f32 {
        let next = self.keys.partition_point(|(at, _)| *at <= time);
        match (next.checked_sub(1).map(|at| &self.keys[at]), self.keys.get(next)) {
            (Some((from, a)), Some((to, b))) => {
                let (a, b) = (number(a), number(b));
                a + (b - a) * ((time - from) / (to - from))
            }
            (Some((_, a)), None) => number(a),
            (None, Some((_, b))) => number(b),
            (None, None) => 0.0,
        }
    }

    /// The key that holds at `time`: the last at or before it (the first before the first).
    /// A whole number or a text goes from key to key so, with no line between: a slot's
    /// picture, a draw order.
    pub fn held(&self, time: f32) -> &Value {
        let next = self.keys.partition_point(|(at, _)| *at <= time);
        &self.keys[next.saturating_sub(1).min(self.keys.len() - 1)].1
    }

    /// When its last key is.
    pub fn seconds(&self) -> f32 {
        self.keys.last().map_or(0.0, |(at, _)| *at)
    }

    /// Whether its keys are texts.
    fn texts(&self) -> bool {
        matches!(self.keys.first(), Some((_, Value::Str(_))))
    }
}

/// The bone and field `keys` moves for `player`, and the field's type, or why it cannot:
/// no bone of that name, a field that holds neither a number nor a text (or not the kind
/// the keys are), or a bone without the component.
pub(crate) fn aim(
    world: &World,
    player: Entity,
    clip: &str,
    keys: &Keys,
) -> Result<(Entity, Handle, FieldType), AnimError> {
    let no_bone = |problem: &'static str| AnimError::NoBone {
        entity: crate::called(world, player),
        clip: clip.to_owned(),
        bone: keys.bone.clone(),
        problem,
    };
    let entity = world.bone(player, &keys.bone).ok_or_else(|| no_bone("and no thing has that name"))?;
    let (field, kind) = match keys.texts() {
        false => crate::number_field(world, &keys.component, &keys.field)?,
        true => crate::text_field(world, &keys.component, &keys.field)?,
    };
    let component = world.component(&keys.component).expect("the field was found");
    if !world.has(entity, component) {
        return Err(no_bone("and that thing has no such component"));
    }
    Ok((entity, field, kind))
}

/// Writes every key of the clip `keys` at `time` for `player`: a number in a straight line
/// from key to key, a whole number and a text as the key that holds. A key whose bone or
/// field is not there writes nothing: the game's load said so ([`crate::Animator::check`]).
pub(crate) fn pose(world: &mut World, player: Entity, clip: &str, keys: &[Keys], time: f32) {
    for track in keys {
        let Ok((bone, field, kind)) = aim(world, player, clip, track) else { continue };
        let value = match kind {
            FieldType::F32 => Value::F32(track.at(time)),
            FieldType::F64 => Value::F64(f64::from(track.at(time))),
            FieldType::I32 => Value::I32(number(track.held(time)).round() as i32),
            FieldType::U32 => Value::U32(number(track.held(time)).round() as u32),
            _ => {
                // A text is written only when it is another, so a step asks no memory.
                let Value::Str(text) = track.held(time) else { continue };
                let component = field.component();
                let row = world.row(bone, component);
                let now =
                    row.and_then(|row| world.column_str(component, &track.field).map(|texts| &texts[row]));
                if now == Some(text) {
                    continue;
                }
                Value::Str(text.clone())
            }
        };
        crate::put(world, bone, field, value);
    }
}

#[cfg(test)]
mod tests {
    use super::Keys;
    use frost_core::Value;

    #[test]
    fn a_key_s_value_is_held_at_its_time_and_lines_run_between() {
        let numbers = |pairs: &[(f32, f32)]| pairs.iter().map(|&(at, to)| (at, Value::F32(to))).collect();
        let keys = Keys {
            bone: "arm".into(),
            component: "Rotation".into(),
            field: "angle".into(),
            keys: numbers(&[(0.0, 0.0), (0.5, 40.0), (1.0, -20.0)]),
        };
        assert_eq!([keys.at(0.0), keys.at(0.25), keys.at(0.5), keys.at(0.75)], [0.0, 20.0, 40.0, 10.0]);
        assert_eq!((keys.at(1.0), keys.at(3.0), keys.seconds()), (-20.0, -20.0, 1.0));
        assert_eq!(
            [keys.held(0.25), keys.held(0.5), keys.held(9.0)],
            [&Value::F32(0.0), &Value::F32(40.0), &Value::F32(-20.0)]
        );
    }
}
