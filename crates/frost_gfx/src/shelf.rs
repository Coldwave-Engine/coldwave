//! Shelves: the pictures quads are filled with, each a layer of a 2D array texture, so
//! that quads whose pictures share a shelf are one draw call whatever picture each shows;
//! and short runs on up to [`SLOTS`] shelves are one draw call too ([`Seen`], [`mix`]).
//! Both backends keep them by the rules here; what is on the device is theirs
//! (`gfx/shelves.rs`, `browser_shelf.h`).
//!
//! A shelf holds pictures of one class: their size, how their texels are held, how many
//! levels they have and how they are sampled. Sizes are never rounded: a picture fills its
//! layer, so it is read by the same arithmetic, to the bit, as on a texture of its own (a
//! picture in the corner of a larger layer needs its uv scaled, and a scale that is no
//! power of two moves a texel where a pixel's middle falls on a texel's edge). Pictures of
//! one size share a shelf: an atlas's pages, a game's sprites drawn to one size. Nothing
//! reads across layers: the layer is never filtered (WebGPU's `textureSample` with an
//! array index, GLSL ES 3.00's `texture(sampler2DArray)`, Metal's `texture2d_array`).
//!
//! A shelf has room for the pictures of its class handed over with it, exactly
//! ([`capacity`]): a game that loads its pictures together has no spare layer. A class whose
//! shelves are full gets another with twice the layers of its largest, as far as 64 KiB of
//! spare layers go, up to the device's most (a second draw call, never a failure): nothing
//! is copied on the device, which a player would pay for in code (some 11 KB of WebGL2's)
//! and a game in a stall. The worst case is a class whose N pictures arrive one at a time:
//! its shelves hold 1, 2, 4, ..., up to S, the layers 64 KiB holds (at least 1), so they
//! are at most ceil(log2(min(N, S) + 1)) + (N - min(N, S)) / S of them, and its quads cost
//! at most that many draw calls where they follow each other (N = 1,000 of 16 by 16, S = 64:
//! 22), never more than one a picture, as each picture's own texture did; its spare layers
//! hold under 64 KiB.

use crate::batch::{FIELD, PIXEL, WRAPPED};
use crate::{Filter, Texels};

/// What a picture handed to [`crate::Gfx::images`] is: its size, its levels (the first the
/// whole picture, each after it half the one before) in `texels`, and how it is sampled.
#[derive(Clone, Copy, Debug)]
pub struct Pixels<'a> {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Its levels, as [`crate::Gfx::texture`] takes them.
    pub levels: &'a [&'a [u8]],
    /// What the levels are made of.
    pub texels: Texels,
    /// How it is sampled.
    pub filter: Filter,
}

/// What a shelf holds: its layers' size, their texels, levels and filter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Class {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) texels: Texels,
    pub(crate) levels: u32,
    pub(crate) filter: Filter,
    /// A shelf of pairs (2D normal maps, `lit2d::normals`): each picture at an even layer and
    /// its normal map at the next.
    #[cfg(feature = "normals2d")]
    pub(crate) paired: bool,
}

impl Class {
    /// The class of `pixels`.
    pub(crate) fn of(pixels: &Pixels<'_>) -> Self {
        let (width, height, texels, filter) = (pixels.width, pixels.height, pixels.texels, pixels.filter);
        Self {
            width,
            height,
            texels,
            levels: pixels.levels.len() as u32,
            filter,
            #[cfg(feature = "normals2d")]
            paired: false,
        }
    }
}

/// The most bytes of spare layers a later shelf of a class is made with
/// ([`capacity`]): room to come for small pictures, none for a large one.
const SPARE_BYTES: u64 = 64 * 1024;

/// The layers a new shelf of `class` has room for: the `count` pictures of its class handed
/// over with it, exactly, so a game loading its pictures together has no spare layer; and
/// when the largest shelf of its class before it, of `had` layers, is full, twice that, as
/// far as [`SPARE_BYTES`] of a first level each go. At least `least` (2 on WebGL2, where a
/// texture of one layer is no array) and at most `most`, the device's. `browser_shelf.h`
/// keeps the same rule.
pub(crate) fn capacity(class: &Class, count: u32, had: u32, (least, most): (u32, u32)) -> u32 {
    let spare = SPARE_BYTES / class.texels.bytes(class.width, class.height).max(1);
    let later = u64::from(had * 2).min(spare.max(1)) as u32;
    count.max(later).max(least).min(most)
}

/// The free layers of a shelf and how many it has room for (the C side keeps its own).
#[cfg(feature = "wgpu")]
#[derive(Debug, Default)]
pub(crate) struct Layers {
    /// Layers given out and let go of, to be given out again first.
    free: Vec<u32>,
    /// How many layers were ever given out: the rest, up to the capacity, are new.
    used: u32,
    /// How many layers the shelf has.
    pub(crate) capacity: u32,
}

#[cfg(feature = "wgpu")]
impl Layers {
    pub(crate) fn new(capacity: u32) -> Self {
        Self { free: Vec::new(), used: 0, capacity }
    }

    /// A layer to put a picture on, when the shelf has one free.
    pub(crate) fn take(&mut self) -> Option<u32> {
        if let Some(layer) = self.free.pop() {
            return Some(layer);
        }
        (self.used < self.capacity).then(|| {
            self.used += 1;
            self.used - 1
        })
    }

    /// Gives `layer` back.
    pub(crate) fn give(&mut self, layer: u32) {
        self.free.push(layer);
    }

    /// The first of two layers, an even one and the next, on a shelf of pairs: two given back,
    /// or two new.
    #[cfg(feature = "normals2d")]
    pub(crate) fn take_pair(&mut self) -> Option<u32> {
        let pair = self.free.iter().position(|layer| layer % 2 == 0 && self.free.contains(&(layer + 1)));
        if let Some(at) = pair {
            let first = self.free.swap_remove(at);
            self.free.retain(|layer| *layer != first + 1);
            return Some(first);
        }
        (self.used + 2 <= self.capacity).then(|| {
            self.used += 2;
            self.used - 2
        })
    }
}

/// How many shelves a run of quads binds at once: `quad.wgsl`'s slots, `browser_shelf.h`'s
/// `SLOTS`. A quad's word is its slot in the top bits ([`SLOT`]) and its layer below them.
pub(crate) const SLOTS: usize = 8;

/// Where a quad's slot begins in its word: the layer has the 29 bits below, far past any
/// device's most layers (`max_texture_array_layers`: 256 on WebGL2, 2,048 on Metal).
pub(crate) const SLOT: u32 = 29;

/// A frame's pictures as its quads see them: each one's word (its slot and layer), the first
/// of the pictures on its shelf, by which a run of quads of one shelf names what it binds,
/// and the set of shelves it is in, which a run that mixes shelves binds whole ([`NONE`]:
/// on no shelf, drawn as a flat colour). The frame's shelves go into sets in the order of
/// their first picture, [`SLOTS`] to a set; a shelf with levels is never in a set with
/// another (the twin reads one level). Which runs mix is `batch::mix`'s.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    pub(crate) words: Vec<u32>,
    pub(crate) firsts: Vec<u32>,
    pub(crate) set_of: Vec<u32>,
    /// Each set's shelves, by slot: the first picture on the shelf plus one (0: none).
    pub(crate) sets: Vec<[u32; SLOTS]>,
    /// Each shelf seen, by number, with its set and slot.
    shelves: Vec<(u32, u32, u32)>,
}

impl Seen {
    /// Takes each picture's layer, shelf's number (0: none) and whether that shelf has
    /// levels, in the frame's order.
    pub(crate) fn see(&mut self, placed: impl Iterator<Item = (u32, u32, bool)>) {
        self.words.clear();
        self.firsts.clear();
        self.set_of.clear();
        self.sets.clear();
        self.shelves.clear();
        // The set one-level shelves go into while it has room; a shelf with levels is a set
        // alone, and the shelves after it go on filling this one.
        let mut open: Option<usize> = None;
        for (at, (layer, shelf, levels)) in placed.enumerate() {
            if shelf == 0 {
                self.words.push(layer);
                self.firsts.push(NONE);
                self.set_of.push(NONE);
                continue;
            }
            let (set, slot) = match self.shelves.iter().find(|(id, ..)| *id == shelf) {
                Some((_, set, slot)) => (*set, *slot),
                None => {
                    let free = open.and_then(|set| self.sets[set].iter().position(|first| *first == 0));
                    let (set, slot) = match (levels, open, free) {
                        (false, Some(set), Some(slot)) => (set, slot),
                        _ => {
                            self.sets.push([0; SLOTS]);
                            (self.sets.len() - 1, 0)
                        }
                    };
                    if !levels {
                        open = Some(set);
                    }
                    self.sets[set][slot] = at as u32 + 1;
                    let (set, slot) = (set as u32, slot as u32);
                    self.shelves.push((shelf, set, slot));
                    (set, slot)
                }
            };
            self.words.push(layer | slot << SLOT);
            self.firsts.push(self.sets[set as usize][slot as usize] - 1);
            self.set_of.push(set);
        }
    }
}

/// In [`Seen::set_of`]: a picture on no shelf.
pub(crate) const NONE: u32 = u32::MAX;

/// Set in a run's image number when its quads' pictures are on several shelves of one set
/// (`shelf::Seen`): the number is the set's plus one, drawn by the quads' twin that reads
/// each quad's shelf by its slot (`quad.wgsl`'s `mixed_fragment`).
pub(crate) const MIXED: u32 = 1 << 27;

/// The most quads a run of one shelf may have to be merged into a mixed run, and the most pixels of the
/// target any one of them may cover. The twin's switch costs every pixel it draws: measured, 0.36 ms more
/// over 20,000 quads of 32 by 32 (`demos/sprites`, Apple M4 Max, Metal timestamps, load 15 to 22), about 17.6
/// ps a pixel; a draw call costs the processor about 5,100 instructions, some 1.3 µs. So a draw saved is
/// worth the switch over about 74,000 pixels, and a run merged covers at most 16 × 4,096 = 65,536: merging
/// never costs the card more than the draw it saves costs the processor. A background, a large layer or a run
/// of more quads is drawn alone, as ever. Only runs this short are looked at quad by quad, so a scene of long
/// runs pays nothing for the rule.
pub(crate) const MERGED_MOST: u32 = 16;
/// See [`MERGED_MOST`].
pub(crate) const BIG_PIXELS: f32 = 4096.0;

/// Merges each row of two or more runs of [`crate::batch::runs`] of `quads` that are pictures' quads (not
/// shapes, fields, pixel-perfect or lit ones), of [`MERGED_MOST`] quads or fewer each and none over `big` (in
/// the quads' units: [`BIG_PIXELS`] of the target), whose shelves are in one set and which all clamp or all
/// repeat, into one [`MIXED`] run of that set. Nothing moves: a run that cannot merge stays where it is,
/// between those around it. `set_of` is each picture's set.
pub(crate) fn mix(runs: &mut Vec<[u32; 2]>, set_of: &[u32], quads: &[crate::batch::Quad], big: f32) {
    if runs.len() < 2 {
        return;
    }
    let small = |quad: &crate::batch::Quad| (quad.w * quad.h).abs() <= big;
    let can = |[image, count]: [u32; 2], from: usize| {
        let plain = image != 0
            && image & (FIELD | PIXEL | MIXED | crate::batch::MATERIAL_BITS) == 0
            && count <= MERGED_MOST;
        #[cfg(feature = "lights2d")]
        let plain = plain && image & crate::LIT == 0;
        let plain = plain && quads[from..from + count as usize].iter().all(small);
        plain.then(|| (set_of[((image & !WRAPPED) - 1) as usize], image & WRAPPED))
    };
    let (mut kept, mut at, mut from) = (0, 0, 0);
    while at < runs.len() {
        let Some(set) = can(runs[at], from) else {
            from += runs[at][1] as usize;
            runs[kept] = runs[at];
            (kept, at) = (kept + 1, at + 1);
            continue;
        };
        let (mut end, mut count) = (at + 1, runs[at][1]);
        while end < runs.len() && can(runs[end], from + count as usize) == Some(set) {
            count += runs[end][1];
            end += 1;
        }
        runs[kept] = match end - at {
            1 => runs[at],
            _ => [(set.0 + 1) | MIXED | set.1, count],
        };
        (kept, at, from) = (kept + 1, end, from + count as usize);
    }
    runs.truncate(kept);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(width: u32, height: u32, levels: &[&[u8]]) -> Class {
        Class::of(&Pixels { width, height, levels, texels: Texels::Rgba8, filter: Filter::Nearest })
    }

    #[test]
    fn a_class_is_a_pictures_own_size() {
        let one: &[&[u8]] = &[&[]];
        assert_eq!((class(9, 9, one).width, class(12, 16, one).height), (9, 16));
        assert_ne!(class(9, 9, one), class(12, 16, one), "two sizes are two shelves");
        assert_eq!(class(64, 32, one), class(64, 32, one), "pages of one size share");
        assert_ne!(class(9, 9, one), class(9, 9, &[&[], &[]]), "and levels part them");
    }

    #[test]
    fn a_shelf_has_room_for_what_comes_with_it_and_no_more() {
        let one: &[&[u8]] = &[&[]];
        let (small, page) = (class(16, 16, one), class(512, 512, one));
        assert_eq!(capacity(&page, 3, 0, (1, 256)), 3, "room for those handed over together, exactly");
        assert_eq!(capacity(&page, 1, 0, (2, 256)), 2, "WebGL2: two at least");
        assert_eq!(capacity(&page, 300, 0, (1, 256)), 256, "the device's most at most");
        assert_eq!(capacity(&small, 1, 8, (1, 256)), 16, "after a full shelf, twice it");
        assert_eq!(capacity(&small, 1, 64, (1, 256)), 64, "as far as 64 KiB go");
        assert_eq!(capacity(&page, 1, 4, (1, 256)), 1, "which a large picture is past");
        let mut layers = Layers::new(2);
        assert_eq!((layers.take(), layers.take(), layers.take()), (Some(0), Some(1), None));
        layers.give(0);
        assert_eq!(layers.take(), Some(0));
    }

    #[cfg(feature = "normals2d")]
    #[test]
    fn a_shelf_of_pairs_gives_an_even_layer_and_the_next() {
        let mut layers = Layers::new(6);
        assert_eq!((layers.take_pair(), layers.take_pair()), (Some(0), Some(2)));
        layers.give(1);
        layers.give(0);
        assert_eq!(layers.take_pair(), Some(0), "a pair given back is taken again");
        layers.give(3);
        assert_eq!(layers.take_pair(), Some(4), "half a pair is not one");
        assert_eq!(layers.take_pair(), None);
    }

    #[test]
    fn short_runs_of_one_set_merge_in_place_and_nothing_else_does() {
        use crate::batch::{Color, Quad};
        let quads = [Quad::flat(0.0, 0.0, 1.0, 1.0, Color::rgb(0)); 40];
        // Pictures 0 to 3 on four shelves: 0, 1 and 3 in set 0, 2 alone in set 1.
        let set_of = [0, 0, 1, 0];
        let mut found = vec![[1, 2], [2, 3], [3, 1], [1, 1], [4, 1], [0, 5], [1, 17], [2, 1], [4, 2]];
        mix(&mut found, &set_of, &quads, 1.0);
        assert_eq!(
            found,
            [[1 | MIXED, 5], [3, 1], [1 | MIXED, 2], [0, 5], [1, 17], [1 | MIXED, 3]],
            "a run of another set, a flat one or one of more than 16 stays between, in its place"
        );
        let mut found = vec![[1, 1], [2, 1], [1, 1], [2 | WRAPPED, 1], [4 | WRAPPED, 1]];
        let mut large = quads;
        large[1].w = 2.0;
        mix(&mut found, &set_of, &large, 1.0);
        assert_eq!(
            found,
            [[1, 1], [2, 1], [1, 1], [1 | MIXED | WRAPPED, 2]],
            "a large quad's run stays alone"
        );
    }

    #[test]
    fn shelves_go_into_sets_of_eight_in_the_order_of_their_first_picture() {
        let mut seen = Seen::default();
        let slot = |slot: u32, layer: u32| layer | slot << SLOT;
        seen.see([(1, 7, false), (2, 9, false), (3, 7, false), (0, 0, false)].into_iter());
        assert_eq!((&seen.words, &seen.firsts), (&vec![1, slot(1, 2), 3, 0], &vec![0, 1, 0, NONE]));
        assert_eq!(seen.set_of, [0, 0, 0, NONE]);
        assert_eq!(seen.sets, [[1, 2, 0, 0, 0, 0, 0, 0]], "slot 0 shelf 7 by picture 0, slot 1 shelf 9");
        // Nine shelves: eight in the first set, the ninth in a second, in slot 0.
        seen.see((1..=9).map(|shelf| (0, shelf, false)));
        assert_eq!(seen.set_of, [0, 0, 0, 0, 0, 0, 0, 0, 1]);
        assert_eq!((seen.words[7], seen.words[8]), (slot(7, 0), 0));
        // A shelf with levels is a set alone, in slot 0; the shelves after it fill the first.
        seen.see([(0, 1, false), (0, 2, true), (0, 3, false), (0, 4, false)].into_iter());
        assert_eq!(seen.set_of, [0, 1, 0, 0]);
        assert_eq!(seen.words, [0, 0, slot(1, 0), slot(2, 0)]);
    }
}
