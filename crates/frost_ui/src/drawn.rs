//! The boxes worked out, written into what the renderer reads of a node.

use frost_core::{ComponentId, Value, World};

use crate::layout::Placed;
use crate::Ids;

/// Every field the boxes are written into that the renderer reads, by handle, found once: a
/// write compares and writes in one look.
pub(crate) struct Drawn {
    /// `Transform`'s x and y.
    pub(crate) places: [Option<frost_core::Handle>; 2],
    /// `Rect`'s and `Sprite`'s w and h.
    pub(crate) sizes: [[Option<frost_core::Handle>; 2]; 2],
    /// `Inherit`'s, in the order of [`Placed::takes`].
    pub(crate) takes: [Option<frost_core::Handle>; 9],
}

impl Drawn {
    pub(crate) fn of(ids: &Ids, world: &World) -> Self {
        let handle = |name, field| world.component(name).and_then(|c| world.field(c, field));
        let takes = ["alpha", "x", "y", "turn", "clip_x", "clip_y", "clip_w", "clip_h", "clip_r"];
        Self {
            places: ["x", "y"].map(|field| handle("Transform", field)),
            sizes: ["Rect", "Sprite"].map(|name| ["w", "h"].map(|field| handle(name, field))),
            takes: takes.map(|field| world.field(ids.inherit, field)),
        }
    }
}

/// Writes what the boxes say into what the renderer reads, by name: a node's place into
/// its `Transform`, its size into its `Rect` and `Sprite`, and what it takes from the
/// nodes it is in (nothing at all of a hidden one) and how far it is turned into its
/// `Inherit`, which a node is given when it first needs one. A node's own `Opacity`
/// and `Scale` are never written.
///
/// `only`, the rows of the nodes to write, in rising order: those whose boxes changed or
/// whose written fields somebody else wrote since the last `apply` (every other node's
/// fields hold what its box says already, so writing it would change nothing). None: all.
pub(crate) fn apply(ids: &Ids, world: &mut World, placed: &[Placed], only: Option<&[usize]>) {
    let [transform, rect, sprite] = ["Transform", "Rect", "Sprite"].map(|name| world.component(name));
    let inherit = ids.inherit;
    let Drawn { places, sizes, takes: takes_fields } = Drawn::of(ids, world);
    let scrolls = ["x", "y"].map(|field| world.field(ids.scroll, field));
    let put = |world: &mut World, entity, field: Option<frost_core::Handle>, value: f32| {
        if let Some(field) = field {
            world.put_changed(entity, field, &Value::F32(value));
        }
    };
    let all = 0..placed.len() * usize::from(only.is_none());
    let rows = only.unwrap_or_default().iter().copied().chain(all);
    frost_profile::work("ui.written", rows.clone().count() as u64);
    for node in rows.filter_map(|at| placed.get(at)) {
        let has = |world: &World, component: Option<ComponentId>| {
            component.filter(|component| world.has(node.entity, *component))
        };
        if has(world, transform).is_some() && node.moved {
            for (field, value) in places.into_iter().zip(node.place()) {
                put(world, node.entity, field, value);
            }
        }
        for (sized, [w, h]) in [rect, sprite].into_iter().zip(sizes) {
            if has(world, sized).is_some() && node.w > 0.0 && node.h > 0.0 {
                put(world, node.entity, w, node.w);
                put(world, node.entity, h, node.h);
            }
        }
        if let Some((x, y)) = node.scroll {
            put(world, node.entity, scrolls[0], x);
            put(world, node.entity, scrolls[1], y);
        }
        let takes = node.takes();
        if !world.has(node.entity, inherit) {
            if takes == [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, -1.0, -1.0, 0.0] {
                continue;
            }
            // The node is alive and the component declared: `place` found it this step.
            let _ = world.insert(node.entity, inherit);
        }
        for (field, value) in takes_fields.into_iter().zip(takes) {
            put(world, node.entity, field, value);
        }
    }
}
