//! The names scripts say, resolved once. `get(unit, "Unit", "speed")` names a component
//! and a field every time it runs; Luau keeps one copy of each string, so the two are
//! known by where they are, and looked up as text only the first time.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use frost_core::{ComponentId, Handle, World};
use mlua::LuaString;

use crate::rules::TWEEN;

/// A hash for keys that are already well spread: where a string is, and a small number.
#[derive(Default)]
pub(crate) struct Spread(u64);

impl Hasher for Spread {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(5) ^ number).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }

    fn write_u32(&mut self, number: u32) {
        self.write_u64(u64::from(number));
    }

    fn write_usize(&mut self, number: usize) {
        self.write_u64(number as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type Map<K, V> = HashMap<K, V, BuildHasherDefault<Spread>>;

/// What the strings a script named stand for in the world a step is lent. Each string
/// is held beside its answer, so Luau cannot let it go and give its place to another.
#[derive(Default)]
pub(crate) struct Names {
    /// The world the answers are of ([`World::lineage`]): another world has other answers.
    of: Option<u64>,
    components: Map<usize, (LuaString, ComponentId)>,
    fields: Map<(usize, ComponentId), (LuaString, Handle)>,
    tween: Option<(ComponentId, [Handle; 10])>,
    place: Option<(ComponentId, [Handle; 7])>,
}

impl Names {
    /// Forgets everything when `world` is not the world the answers are of.
    pub(crate) fn fit(&mut self, world: &World) {
        let lineage = world.lineage();
        if self.of != Some(lineage) {
            *self = Self { of: Some(lineage), ..Self::default() };
        }
    }

    /// The component a string names, when one does.
    pub(crate) fn component(&mut self, world: &World, name: &LuaString) -> Option<ComponentId> {
        let at = name.to_pointer() as usize;
        if let Some((_, component)) = self.components.get(&at) {
            return Some(*component);
        }
        let component = world.component(&name.to_str().ok()?)?;
        self.components.insert(at, (name.clone(), component));
        Some(component)
    }

    /// The field of a component a string names, when one does.
    pub(crate) fn field(
        &mut self,
        world: &World,
        component: ComponentId,
        name: &LuaString,
    ) -> Option<Handle> {
        let at = (name.to_pointer() as usize, component);
        if let Some((_, handle)) = self.fields.get(&at) {
            return Some(*handle);
        }
        let handle = world.field(component, &name.to_str().ok()?)?;
        self.fields.insert(at, (name.clone(), handle));
        Some(handle)
    }

    /// `Transform` and its place and turn (`x`, `y`, `z`, `qx`, `qy`, `qz`, `qw`), in a 3D
    /// game; None in a 2D one, whose Transform has no `z`.
    pub(crate) fn place(&mut self, world: &World) -> Option<(ComponentId, [Handle; 7])> {
        if self.place.is_none() {
            let transform = world.component("Transform")?;
            let names = ["x", "y", "z", "qx", "qy", "qz", "qw"];
            let mut handles = [world.field(transform, names[0])?; 7];
            for (handle, name) in handles.iter_mut().zip(names) {
                *handle = world.field(transform, name)?;
            }
            self.place = Some((transform, handles));
        }
        self.place
    }

    /// The `Tween` component and its fields ([`TWEEN`]), in a game that has animation.
    pub(crate) fn tween(&mut self, world: &World) -> Option<(ComponentId, [Handle; 10])> {
        if self.tween.is_none() {
            let kind = world.component("Tween")?;
            let mut handles = [world.field(kind, TWEEN[0])?; 10];
            for (handle, name) in handles.iter_mut().zip(TWEEN) {
                *handle = world.field(kind, name)?;
            }
            self.tween = Some((kind, handles));
        }
        self.tween
    }
}
