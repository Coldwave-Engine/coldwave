//! The order a 2D batch is drawn in: by layer, then by depth, then by entity slot, and
//! things alike in all three in the order they were made. A total order, so the same
//! world always gives the same batch.

use crate::meshes::order::radix;

/// From how many quads the order is found by the radix sort: under it, setting that
/// sort's tables up costs more than comparing does.
const MANY: usize = 2048;

/// The lists the order is worked out in, kept between frames so a frame does not allocate.
#[derive(Debug, Default)]
pub(crate) struct Order {
    /// A few quads: each one's layer, depth, slot and place as one number, and its place.
    few: Vec<(u128, u32)>,
    /// Many: a half of that number at a time, and what the radix sort moves them through.
    keys: Vec<(u64, u32)>,
    room: Vec<(u64, u32)>,
    places: Vec<u32>,
    /// Each quad's slot and its place, by slot and then place: found the first time one
    /// thing's places are asked for ([`Order::places_of`]), until the order is found again.
    #[cfg(feature = "asks")]
    slots: Option<Vec<(u32, u32)>>,
}

/// A layer and a depth as one number that orders as they do: the layer as a signed
/// number, then the depth as `f32::total_cmp` has it.
fn above(layer: i32, depth: f32) -> u64 {
    let bits = depth.to_bits() as i32;
    let depth = ((bits ^ (((bits >> 31) as u32) >> 1) as i32) as u32) ^ 0x8000_0000;
    u64::from((layer as u32) ^ 0x8000_0000) << 32 | u64::from(depth)
}

impl Order {
    /// The places the last [`Order::of`] gave.
    #[cfg(feature = "asks")]
    pub(crate) fn places(&self) -> &[u32] {
        &self.places
    }

    /// The places of `count` quads in the order they are drawn: `of` gives the layer,
    /// depth and slot of the quad made at a place.
    pub(crate) fn of(&mut self, count: usize, of: impl Fn(usize) -> (i32, f32, u32)) -> &[u32] {
        self.sort(count, of, MANY)
    }

    fn sort(&mut self, count: usize, of: impl Fn(usize) -> (i32, f32, u32), many: usize) -> &[u32] {
        self.places.clear();
        #[cfg(feature = "asks")]
        {
            self.slots = None;
        }
        if count < many {
            let few = &mut self.few;
            few.clear();
            few.extend((0..count).map(|at| {
                let (layer, depth, slot) = of(at);
                (u128::from(above(layer, depth)) << 64 | u128::from(slot) << 32 | at as u128, at as u32)
            }));
            few.sort_unstable_by_key(|(key, _)| *key);
            self.places.extend(few.iter().map(|(_, at)| *at));
            return &self.places;
        }
        // Equal keys stay in the order they came, so sorting by slot and then by layer
        // and depth is sorting by all of them and the order made: no number is as wide
        // as the four together, and most games' quads differ in a few bits of each.
        let keys = &mut self.keys;
        keys.clear();
        keys.extend((0..count).map(|at| (u64::from(of(at).2), at as u32)));
        radix(keys, &mut self.room);
        for (key, at) in keys.iter_mut() {
            let (layer, depth, _) = of(*at as usize);
            *key = above(layer, depth);
        }
        radix(keys, &mut self.room);
        self.places.extend(keys.iter().map(|(_, at)| *at));
        &self.places
    }

    /// The places, in the order drawn, of the quads of the thing in `slot`, each with its
    /// slot; `slot_at` gives the slot of the quad made at a place. Every thing's are found
    /// at once, the first time any is asked for: an ask then looks at its own thing's
    /// quads alone, however many there are of others. What only the protocol asks.
    #[cfg(feature = "asks")]
    pub(crate) fn places_of(&mut self, slot: u32, slot_at: impl Fn(u32) -> u32) -> &[(u32, u32)] {
        let places = &self.places;
        let slots = self.slots.get_or_insert_with(|| {
            let mut slots: Vec<(u32, u32)> =
                places.iter().enumerate().map(|(at, made)| (slot_at(*made), at as u32)).collect();
            slots.sort_unstable();
            slots
        });
        let from = slots.partition_point(|(of, _)| *of < slot);
        let to = from + slots[from..].partition_point(|(of, _)| *of == slot);
        &slots[from..to]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_quads_are_ordered_as_a_few_are() {
        // Layers below and above 0, depths of both signs with the unsorted's own (the
        // least there is) and a not-a-number, slots that repeat (a sliced sprite's nine,
        // a text's letters) and that do not ascend.
        let depths = [f32::NEG_INFINITY, -3.5, -0.0, 0.0, 2.25, f32::INFINITY, f32::NAN, -f32::NAN];
        for count in [0u32, 1, 2, 7, 3_000] {
            let made: Vec<(i32, f32, u32)> = (0..count)
                .map(|i| {
                    let layer = (i.wrapping_mul(7_919) % 9) as i32 - 4;
                    let depth = depths[(i.wrapping_mul(104_729) % 8) as usize];
                    let depth = if i % 3 == 0 { f32::NEG_INFINITY } else { depth };
                    (layer, depth, i.wrapping_mul(2_654_435_761) % 700)
                })
                .collect();
            let mut expected: Vec<u32> = (0..count).collect();
            expected.sort_by(|a, b| {
                let ((la, da, sa), (lb, db, sb)) = (made[*a as usize], made[*b as usize]);
                la.cmp(&lb).then(da.total_cmp(&db)).then(sa.cmp(&sb)).then(a.cmp(b))
            });
            let mut order = Order::default();
            let of = |at: usize| made[at];
            assert_eq!(order.sort(made.len(), of, usize::MAX), expected, "{count} compared");
            assert_eq!(order.sort(made.len(), of, 0), expected, "{count} by radix");
        }
    }
}
