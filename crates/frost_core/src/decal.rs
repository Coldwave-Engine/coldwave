//! Decals: a `Decal` on a thing is a mark laid on whatever lies under it. It is a box about
//! the thing's place, `w` along the thing's own x and `h` along its z as they lie on the
//! level, `reach` up and down, and every surface inside the box shows the mark where it is
//! straight under or over the box's middle plane: a slope, a step, a rock (the renderer's
//! `decals.rs`). Its picture is laid `repeat` times along `w` and moved along it by `u`,
//! which `scroll` moves each step ([`decals`]): arrows running along a path. The offset is
//! world state, in the checksum and a snapshot, so a moment put back draws the same mark.

use crate::{Schema, Value, World};

/// The component's name.
pub const DECAL: &str = "Decal";

/// The `Decal` component: declared in a 3D game whose texts name it.
pub fn decal_schema() -> Schema {
    Schema::new(DECAL)
        .field("w", Value::F32(1.0))
        .field("h", Value::F32(1.0))
        .field("reach", Value::F32(0.5))
        .color("color", 0xff_ffff)
        .field("alpha", Value::F32(1.0))
        .field("add", Value::F32(0.0))
        .field("glow", Value::F32(1.0))
        .field("soft", Value::F32(0.0))
        .field("image", Value::Str(String::new()))
        .field("frame", Value::Str(String::new()))
        .field("repeat", Value::I32(1))
        .field("u", Value::F32(0.0))
        .field("scroll", Value::F32(0.0))
}

/// One step of `seconds`: every decal with a `scroll` has its `u` moved by that many
/// pictures a second, kept from 0 to 1 (a picture laid again is the same picture).
pub fn decals(world: &mut World, seconds: f32) {
    let Some(part) = world.component(DECAL).filter(|part| world.len(*part) > 0) else { return };
    let scrolls = world.column_f32(part, "scroll").unwrap_or_default();
    if scrolls.iter().all(|scroll| scroll == 0.0) {
        return;
    }
    let mut moved: Vec<_> = world.entities(part).zip(scrolls.iter()).collect();
    moved.retain(|(_, scroll)| *scroll != 0.0);
    moved.sort_unstable_by_key(|(entity, _)| entity.index());
    for (entity, scroll) in moved {
        let Ok(Value::F32(u)) = world.get(entity, part, "u") else { continue };
        let next = u + scroll * seconds;
        let _ = world.set(entity, part, "u", Value::F32(next - next.floor()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decal_s_picture_is_moved_by_its_scroll_and_stays_within_one_picture() {
        let mut world = World::new();
        let part = world.declare(decal_schema()).unwrap();
        let (still, moving) = (world.spawn(), world.spawn());
        for thing in [still, moving] {
            world.insert(thing, part).unwrap();
        }
        world.set(moving, part, "scroll", Value::F32(-2.0)).unwrap();
        let before = world.checksum();
        for _ in 0..3 {
            decals(&mut world, 0.125);
        }
        assert_eq!(world.get(moving, part, "u").unwrap(), Value::F32(0.25));
        assert_eq!(world.get(still, part, "u").unwrap(), Value::F32(0.0));
        assert_ne!(world.checksum(), before);
    }
}
