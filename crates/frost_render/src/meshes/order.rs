//! Preserve the original material/mesh/slot order for opaque geometry, far-to-near
//! order for all blending, and authored order for tiles and specks that add their light,
//! far-to-near for specks once one covers what is behind it. Equal depth is
//! order-sensitive even for opaque geometry; addition rounds after every fragment.
use crate::lods::{Model, Part};
use frost_gfx::{split, MeshDraw, View3};

#[cfg(feature = "fur")]
mod beside;

type Draw = (u32, u32, MeshDraw);

/// The places of the frame's draws among `source`, kept while none of their keys moves:
/// opaque, then blended, then specks and tiles. Each list is in source order, so a key
/// is kept beside its place and ties keep the source's order.
#[derive(Debug, Default)]
pub(super) struct Order {
    opaque: Keys<u64>,
    through: Keys<[u64; 3]>,
    last: Keys<[u64; 2]>,
    /// The pieces of what is drawn in two beside fur (`order/beside.rs`): which part each is of, and
    /// from how far ahead to how far. A place past the parts is one of these.
    pieces: Vec<(u32, [f32; 2])>,
    #[cfg(feature = "fur")]
    coats: beside::Coats,
    room: Vec<(u64, u32)>,
    places: Vec<u32>,
    /// By slot, the least mesh its thing is drawn with: what its parts are numbered from.
    least: Vec<u32>,
}

/// What a frame's draws are put together into: each one's key and slot, its stable
/// identity (`Batch::instance_ids`), and the draws.
pub(super) type Out<'a> = (&'a mut Vec<(u32, u32)>, &'a mut Vec<(u32, u32)>, &'a mut Vec<MeshDraw>);

/// In a draw's number, beside its part's: the far one of its two pieces.
const FAR_PIECE: u32 = 1 << 28;

/// Fewer draws than this a part are not worth a thread to put together.
const LEAST: usize = 8_192;

/// The keys of one list in source order, as they were, and the list in drawing order.
#[derive(Debug)]
struct Keys<K> {
    now: Vec<(K, u32)>,
    was: Vec<(K, u32)>,
    order: Vec<(K, u32)>,
}

impl<K> Default for Keys<K> {
    fn default() -> Self {
        Self { now: Vec::new(), was: Vec::new(), order: Vec::new() }
    }
}

impl<K: Copy + PartialEq> Keys<K> {
    /// Whether the keys differ from the last frame's: then `order` holds them unsorted.
    fn changed(&mut self) -> bool {
        let changed = self.now != self.was;
        if changed {
            std::mem::swap(&mut self.now, &mut self.was);
            self.order.clear();
            self.order.extend_from_slice(&self.was);
        }
        changed
    }
}

impl Order {
    /// Puts `parts` of `source` in drawing order into `out`, with each draw's key and slot in
    /// `placed` (a scatter's, `source`'s from `numbered` on, numbered by `numbers`), when
    /// `changed` says a draw of it did or the order did: says whether. `eye` is where the view
    /// is seen from, with the frame's `models`.
    pub(super) fn apply(
        &mut self,
        (source, parts): (&[Draw], &[Part]),
        (numbers, numbered): (&[u32], usize),
        (eye, seen): ([f64; 3], (&[Model], &View3)),
        changed: bool,
        (placed, ids, out): Out<'_>,
    ) -> bool {
        let _span = frost_profile::span("render.order");
        self.opaque.now.clear();
        self.through.now.clear();
        self.last.now.clear();
        let mut covers = false;
        for (at, part) in parts.iter().enumerate() {
            let (at, &Part { key, slot, .. }) = (at as u32, part);
            if key == u32::MAX {
                // A speck: its alpha is how much it covers what is behind it; a dark halo
                // covers too, an effect sheet's (`look.x` 0 or more) where it is as bright
                // as white (`specks.wgsl`'s `effect`), and one lying on the ground is under
                // every other.
                let speck = &source[part.at as usize].2;
                covers |= part.color.a > 0 || speck.emission[2] > 0.0 || speck.look[0] >= 0.0 || lies(speck);
                self.last.now.push(([u64::from(slot), u64::from(at)], at));
            } else if part.through {
                let far = farthest_first(&source[part.at as usize].2, eye);
                self.through.now.push(([far, far, (u64::from(slot) << 32) | u64::from(part.mesh)], at));
            } else {
                self.opaque.now.push(((u64::from(key) << 32) | u64::from(slot), at));
            }
        }
        self.pieces.clear();
        #[cfg(feature = "fur")]
        self.beside(source, parts, numbered, seen);
        #[cfg(not(feature = "fur"))]
        let _ = seen;
        // Once a speck covers what is behind it, every speck is drawn farthest first, so a
        // puff of smoke hides the sparks behind it and not those before it.
        if covers {
            for (key, at) in &mut self.last.now {
                let speck = &source[parts[*at as usize].at as usize].2;
                key[0] = if lies(speck) { 0 } else { farthest_first(speck, eye) };
            }
        }
        // Camera movement only changes the blended keys, never the opaque order.
        // Each list is sorted alone, so a long blended one is sorted beside the opaque.
        let (mut opaque, mut through) = (false, false);
        let (solid, room) = (&mut self.opaque, &mut self.room);
        let mut sort_opaque = || {
            opaque = solid.changed();
            if opaque {
                radix(&mut solid.order, room);
            }
        };
        let glass = &mut self.through;
        let many = glass.now.len();
        let mut sort_through = || {
            through = glass.changed();
            if through {
                glass.order.sort_unstable();
            }
        };
        if split::parts(many, 2_048) > 1 {
            let both: [&mut (dyn FnMut() + Send); 2] = [&mut sort_opaque, &mut sort_through];
            split::each(both, |sort| sort());
        } else {
            sort_opaque();
            sort_through();
        }
        let last = self.last.changed();
        if last {
            self.last.order.sort_unstable();
        }
        let moved = opaque || through || last;
        frost_profile::count("mesh_order_rebuilt", u64::from(moved));
        frost_profile::count("mesh_opaque_order_rebuilt", u64::from(opaque));
        if !(moved || changed) {
            return false;
        }
        self.places.clear();
        self.places.extend(self.opaque.order.iter().map(|(_, at)| *at));
        self.places.extend(self.through.order.iter().map(|(_, at)| *at));
        self.places.extend(self.last.order.iter().map(|(_, at)| *at));
        self.least.fill(u32::MAX);
        for part in parts {
            let slot = part.slot as usize;
            if self.least.len() <= slot {
                self.least.resize(slot + 1, u32::MAX);
            }
            self.least[slot] = self.least[slot].min(part.mesh);
        }
        let count = self.places.len();
        let Some((_, _, any)) = source.first() else {
            placed.clear();
            ids.clear();
            out.clear();
            return true;
        };
        placed.resize(count, (0, 0));
        ids.resize(count, (0, 0));
        out.resize(count, *any);
        let size = split::size(count, split::parts(count, LEAST));
        let (least, places, pieces) = (&self.least, &self.places, &self.pieces);
        let work = places.chunks(size).zip(placed.chunks_mut(size));
        let work = work.zip(ids.chunks_mut(size)).zip(out.chunks_mut(size)).enumerate();
        split::each(work, |(chunk, (((places, placed), ids), out))| {
            let to = placed.iter_mut().zip(ids).zip(out).enumerate();
            for (&place, (at, ((placed, id), out))) in places.iter().zip(to) {
                let at = chunk * size + at;
                let piece = (place as usize).checked_sub(parts.len()).map(|at| pieces[at]);
                let part = &parts[piece.map_or(place, |(of, _)| of) as usize];
                *out = source[part.at as usize].2;
                (out.mesh, out.color, out.dither) = (part.mesh, part.color, part.dither);
                (out.impostors, out.solid) = (part.far, out.solid && !part.far);
                *placed = (part.key, part.slot);
                let number = if part.key == u32::MAX {
                    0x8000_0000 | at as u32
                } else if let Some(&number) =
                    (part.at as usize).checked_sub(numbered).and_then(|at| numbers.get(at))
                {
                    number
                } else if let Some(tile) = out.tile {
                    0x4000_0000 | (tile.level << 24) | tile.at
                } else {
                    part.mesh - least[part.slot as usize]
                };
                *id = (part.slot, number);
                if let Some((_, [near, far])) = piece {
                    out.outline = [near, far, 0.0, 0.0];
                    id.1 |= if near > 0.0 { FAR_PIECE } else { 0 };
                }
            }
        });
        true
    }
}

#[cfg(feature = "fur")]
impl Order {
    /// Puts each see-through thing that writes no depth where it goes beside the frame's coats,
    /// those from `numbered` on (a scatter's places) as they are.
    fn beside(&mut self, source: &[Draw], parts: &[Part], numbered: usize, seen: beside::Seen<'_>) {
        use beside::Goes;
        self.coats.clear();
        let of = |at: u32| &parts[at as usize];
        for ([far, ..], at) in &self.through.now {
            let draw = &source[of(*at).at as usize].2;
            if draw.material == frost_gfx::graph::FUR {
                self.coats.note(draw, (*far, of(*at).slot), seen);
            }
        }
        for at in 0..if self.coats.is_empty() { 0 } else { self.through.now.len() } {
            let ([own, _, last], place) = self.through.now[at];
            let part = of(place);
            let draw = &source[part.at as usize].2;
            if part.at as usize >= numbered || !draw.over() || draw.material == frost_gfx::graph::FUR {
                continue;
            }
            match self.coats.place(&MeshDraw { mesh: part.mesh, ..*draw }, own, seen) {
                Goes::Whole(key) => self.through.now[at].0[0] = key,
                Goes::Cut(far, near, cut) => {
                    let first = (parts.len() + self.pieces.len()) as u32;
                    self.pieces.extend([(place, [cut, f32::MAX]), (place, [0.0, cut])]);
                    self.through.now[at] = ([far, own, last], first);
                    self.through.now.push(([near, own, last], first + 1));
                }
            }
        }
    }
}

/// Whether a speck's draw lies on the ground: drawn first of the specks, as the ground is.
fn lies(draw: &MeshDraw) -> bool {
    #[cfg(feature = "specks")]
    return crate::specks::lies(draw);
    #[cfg(not(feature = "specks"))]
    {
        let _ = draw;
        false
    }
}

/// A key that puts `draw` the farther from `eye` (by its place) the sooner.
fn farthest_first(draw: &MeshDraw, eye: [f64; 3]) -> u64 {
    let d: [f64; 3] = std::array::from_fn(|a| f64::from(draw.rows[a][3]) - eye[a]);
    let far = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    // The unsigned spelling of total_cmp, inverted for farthest first.
    let bits = far.to_bits();
    !(if bits >> 63 != 0 { !bits } else { bits ^ (1 << 63) })
}

/// Sorts by key, equal keys in the order they came. A key's low half is a slot and its high
/// half a mesh in a material. Only the bits that differ somewhere are sorted by, eleven at
/// a time: a game's meshes and materials differ in a dozen bits of 32, so a list whose slots
/// already ascend, as the levels give it, is put in order in a pass or two.
pub(crate) fn radix(keys: &mut Vec<(u64, u32)>, room: &mut Vec<(u64, u32)>) {
    const BITS: usize = 11;
    const SIZE: usize = 1 << BITS;
    let Some(&(first, _)) = keys.first() else { return };
    let (mut differs, mut ascends, mut last) = (0, true, 0);
    for (key, _) in keys.iter() {
        differs |= key ^ first;
        ascends &= last <= *key as u32;
        last = *key as u32;
    }
    if ascends {
        differs &= !0 << 32;
    }
    if room.len() < keys.len() {
        room.resize(keys.len(), (0, 0));
    }
    room.truncate(keys.len());
    while differs != 0 {
        // The lowest eleven of the bits left, gathered together: what each eleven bits of
        // a key hold of them, looked up.
        let mut taken = 0u64;
        for _ in 0..BITS {
            let bit = differs.isolate_lowest_one();
            taken |= bit;
            differs ^= bit;
        }
        let mut tables = [[0u16; SIZE]; 64usize.div_ceil(BITS)];
        let mut used = Vec::with_capacity(tables.len());
        let mut place = 0;
        for (at, table) in tables.iter_mut().enumerate() {
            let mine = (taken >> (at * BITS)) as usize & (SIZE - 1);
            if mine == 0 {
                continue;
            }
            for bit in (0..BITS).filter(|bit| mine >> bit & 1 == 1) {
                for (value, entry) in table.iter_mut().enumerate() {
                    *entry |= ((value >> bit & 1) << place) as u16;
                }
                place += 1;
            }
            used.push(at);
        }
        let digit = |key: u64| {
            let of = |at: usize| tables[at][(key >> (at * BITS)) as usize & (SIZE - 1)];
            usize::from(used.iter().fold(0, |digit, at| digit | of(*at)))
        };
        let mut starts = [0u32; SIZE];
        for (key, _) in keys.iter() {
            starts[digit(*key)] += 1;
        }
        let mut start = 0;
        for count in &mut starts {
            start += std::mem::replace(count, start);
        }
        for &(key, place) in keys.iter() {
            let to = &mut starts[digit(key)];
            room[*to as usize] = (key, place);
            *to += 1;
        }
        std::mem::swap(keys, room);
    }
}

#[cfg(test)]
fn order(draws: &mut [(u32, u32, MeshDraw)], see_through: &dyn Fn(u32) -> bool, eye: [f64; 3]) {
    // A thing's tiles stay in their order; see-through parts follow every opaque draw.
    let see_through = |draw: &MeshDraw| {
        draw.look[3] < 1.0 || draw.look[2] > 0.5 || (see_through(draw.mesh) && draw.look[2] > -0.5)
    };
    let blended = |key: u32, draw: &MeshDraw| key == u32::MAX || see_through(draw);
    draws.sort_by_key(|(key, slot, draw)| (*key == u32::MAX, blended(*key, draw), *key, *slot));
    // Specks stay after every mesh, including the see-through ones; once one covers what
    // is behind it, all of them the farthest first.
    let end = draws.partition_point(|(key, _, _)| *key != u32::MAX);
    let far = |draw: &MeshDraw| {
        let d: [f64; 3] = std::array::from_fn(|axis| f64::from(draw.rows[axis][3]) - eye[axis]);
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    };
    let (meshes, specks) = draws.split_at_mut(end);
    if specks.iter().any(|(_, _, draw)| draw.color.a > 0) {
        specks.sort_by(|(_, _, a), (_, _, b)| far(b).total_cmp(&far(a)));
    }
    // The see-through ones the farthest from the eye first (by their things' places), so
    // what is behind each is drawn before it; on a tie by slot.
    if let Some(first) = meshes.iter().position(|(_, _, draw)| see_through(draw)) {
        meshes[first..].sort_unstable_by(|(_, a_slot, a), (_, b_slot, b)| {
            far(b).total_cmp(&far(a)).then(a_slot.cmp(b_slot)).then(a.mesh.cmp(&b.mesh))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The first of [`draws`], where it is whole.
    #[cfg(feature = "fur")]
    pub(super) fn plain() -> MeshDraw {
        MeshDraw { look: MeshDraw::MODEL_S, ..draws()[0].2 }
    }
    fn draws() -> Vec<Draw> {
        (0..1024)
            .map(|i| {
                let mesh = (i * 13) % 17;
                (
                    mesh,
                    i,
                    MeshDraw {
                        mesh,
                        rows: [
                            [1., 0., 0., (i % 7) as f32],
                            [0., 1., 0., 0.],
                            [0., 0., 1., -((i % 11) as f32)],
                        ],
                        color: frost_gfx::Color::rgb(i),
                        material: 0,
                        own: [0.; 4],
                        look: [
                            -1.,
                            -1.,
                            if i % 3 == 0 { MeshDraw::ADD } else { 0. },
                            if i % 5 == 0 { 0.5 } else { 1. },
                        ],
                        emission: [0.; 4],
                        tile: None,
                        skin: 0,
                        dither: 0.,
                        outline: frost_gfx::MeshDraw::NO_OUTLINE,
                        uv: [0.0; 2],
                        solid: false,
                        impostors: false,
                    },
                )
            })
            .collect()
    }
    #[test]
    fn packed_order_matches_the_original_across_views_edits_and_repeated_frames() {
        let mut cache = Order::default();
        let (mut placed, mut out) = (Vec::new(), Vec::new());
        let mut source = draws();
        for step in 0..8 {
            if step == 3 {
                source.remove(50);
            }
            if step == 4 {
                source[9].2.look[3] = 0.4;
            }
            if step == 5 {
                source.reverse();
            }
            let eye = if step < 3 { [0.; 3] } else { [12., 3., -15.] };
            let mut reference = source.clone();
            order(&mut reference, &|mesh| mesh % 4 == 0, eye);
            let changed = [3, 4, 5].contains(&step);
            let parts = whole(&source, &|mesh| mesh % 4 == 0);
            cache.apply(
                (&source, &parts),
                (&[], usize::MAX),
                (eye, (&[], &View3::default())),
                changed,
                (&mut placed, &mut Vec::new(), &mut out),
            );
            assert_eq!(format!("{:?}", together(&placed, &out)), format!("{reference:?}"));
        }
    }
    #[test]
    fn coplanar_opaque_winners_and_additive_rounding_keep_the_original_order() {
        let mut draws = draws();
        draws.truncate(3);
        for draw in &mut draws {
            draw.2.look = MeshDraw::MODEL_S;
        }
        draws[0].0 = 8;
        draws[1].0 = 3;
        draws[2].0 = 1;
        let mut cache = Order::default();
        let (mut placed, mut out) = (Vec::new(), Vec::new());
        assert!(cache.apply(
            (&draws, &whole(&draws, &|_| false)),
            (&[], usize::MAX),
            ([0.; 3], (&[], &View3::default())),
            true,
            (&mut placed, &mut Vec::new(), &mut out)
        ));
        assert_eq!(placed.iter().map(|d| d.0).collect::<Vec<_>>(), [1, 3, 8]);
        assert!(
            !cache.apply(
                (&draws, &whole(&draws, &|_| false)),
                (&[], usize::MAX),
                ([1.; 3], (&[], &View3::default())),
                false,
                (&mut placed, &mut Vec::new(), &mut out)
            ),
            "kept"
        );
        for draw in &mut draws {
            draw.2.look[2] = MeshDraw::ADD;
        }
        let mut expected = draws.clone();
        order(&mut expected, &|_| false, [0.; 3]);
        cache.apply(
            (&draws, &whole(&draws, &|_| false)),
            (&[], usize::MAX),
            ([0.; 3], (&[], &View3::default())),
            true,
            (&mut placed, &mut Vec::new(), &mut out),
        );
        assert_eq!(format!("{:?}", together(&placed, &out)), format!("{expected:?}"));
    }
    fn whole(source: &[Draw], blended: crate::lods::Blended<'_>) -> Vec<Part> {
        source.iter().enumerate().map(|(at, one)| Part::whole(at, one, blended)).collect()
    }
    fn together(placed: &[(u32, u32)], out: &[MeshDraw]) -> Vec<Draw> {
        placed.iter().zip(out).map(|(&(key, slot), &draw)| (key, slot, draw)).collect()
    }
    #[test]
    fn a_radix_sort_is_the_stable_sort_by_key() {
        // Keys alike in most digits, many of them equal, and none at all.
        for count in [0u64, 1, 2, 5_000] {
            let mut keys: Vec<(u64, u32)> =
                (0..count).map(|i| ((i * 7_919 % 41) << 32 | (i * 104_729 % 1_500), i as u32)).collect();
            let mut expected = keys.clone();
            expected.sort_by_key(|(key, _)| *key);
            radix(&mut keys, &mut Vec::new());
            assert_eq!(keys, expected);
            // Slots that ascend already, under meshes that do not.
            let mut keys: Vec<(u64, u32)> =
                (0..count).map(|i| (((i * 7_919 % 5_000) << 32) | (i / 3), i as u32)).collect();
            let mut expected = keys.clone();
            expected.sort_by_key(|(key, _)| *key);
            radix(&mut keys, &mut Vec::new());
            assert_eq!(keys, expected);
        }
    }
}
