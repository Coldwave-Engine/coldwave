//! The view ring's ledger: which levels of which pictures are on the graphics device, which
//! a view wants there, and which are to come or go next. Nothing here reads a file, makes a
//! thread or touches a device; `parts/arriving.rs` does what the ledger says.
//!
//! A **chunk** is one level of one picture. A picture is on the device as a run of its
//! levels from some level to its smallest, a complete smaller picture, so the ledger keeps
//! one number a picture, the finest level it has ([`Entry::have`]), and a chunk's state
//! follows: on the device from that level down, on its way from [`Entry::going`] down,
//! else not there. Every picture's **floor** (its levels of 128 pixels and smaller) is
//! always wanted; finer levels come and go.
//!
//! [`Ledger::decide`] is the whole policy, a function of what the frame asks, the budget and
//! (live only) what is there now:
//!
//! 1. Each picture asks for a level: the one the frame reads it at (`frost_render`'s
//!    `wants.rs`), its floor when nothing draws it, level 0 when it is always whole.
//! 2. Live, a picture keeps the finer levels it has until their room is needed, as long as
//!    something draws it within `keep` times the reach, and [`STAY`] turns longer: a view
//!    that goes back and forth over a boundary loads once.
//! 3. The floors, and the pictures always whole, are charged to the device's budget first;
//!    one that is whole only because an export packs it ([`Entry::packed`]) is outside it.
//!    The levels asked for above the floors are then taken most important first, a level
//!    after the coarser one of its picture, while they fit. A level's importance is its
//!    picture's size on the screen, doubled for each level it is coarser than the one asked
//!    (a coarse level is a little memory for much of the picture), halved for each level
//!    finer (kept, not needed), and live doubled for one that is there: what is as
//!    important does not take its room, so two pictures do not take turns. Ties go by the
//!    pictures' names, not by the order they were named in, which is the game's history.
//!
//! A picture whose file a page still fetches (`later.rs`) is never decided finer than what
//! is here of it ([`Entry::here`]); once its file is here it is like any other.
//!
//! For a picture a tool takes the second rule is left out: what is on the device then is a
//! function of the world, the view and the budget alone, whatever was there before. A
//! picture's bytes are guessed until it is first read ([`Ledger::learn`]), so whoever takes
//! such a picture decides again while something was learnt.

pub(crate) use crate::project::stream::View;

/// No level: nothing of the picture is on the device, or nothing is on its way.
pub(crate) const NONE: u8 = u8::MAX;

/// How many turns a picture keeps its levels after it was last drawn within `keep` times
/// the reach, while there is room.
pub(crate) const STAY: u32 = 120;

/// The longer side, in pixels, of the largest level that is always there.
pub(crate) const FLOOR: u32 = 128;

/// One picture in the ledger.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    /// What the renderer knows it by.
    pub name: String,
    /// Level 0's size, and how many levels there are to load.
    pub size: (u32, u32),
    pub count: u8,
    /// The coarsest level that may be its finest on the device.
    pub floor: u8,
    /// Whether its levels are counted as blocks of 4 by 4 (16 bytes each), not RGBA.
    pub blocks: bool,
    /// Always whole: something reads its pixels, or its levels cannot be told apart.
    pub whole: bool,
    /// Whole because a web or phone export packs it, a picture inside its model as one PNG:
    /// the budget is not charged for it, so a game plays there with the one it has here.
    pub packed: bool,
    /// The finest level whose bytes are here: 0, but for a picture whose file a page still
    /// fetches (`later.rs`), which has the small levels its model carries until then.
    pub here: u8,
    /// The finest level on the device, the one on its way, and the one decided.
    pub have: u8,
    pub going: u8,
    pub want: u8,
    /// The turn it was last asked for in, and how large the frame last drew it.
    since: u32,
    size_drawn: f32,
    asked: u8,
    /// Its place among the pictures by their names.
    rank: u32,
}

impl Entry {
    /// The bytes of level `level` on the device.
    pub(crate) fn level_bytes(&self, level: u8) -> u64 {
        let (w, h) = frost_assets::level_size(self.size.0, self.size.1, u32::from(level));
        match self.blocks {
            true => u64::from(w.div_ceil(4)) * u64::from(h.div_ceil(4)) * 16,
            false => u64::from(w) * u64::from(h) * 4,
        }
    }

    /// The bytes on the device of its levels from `level` down; none for [`NONE`].
    pub(crate) fn bytes(&self, level: u8) -> u64 {
        (level..self.count).map(|level| self.level_bytes(level)).sum()
    }

    /// The bytes the budget is charged for its levels from `level` down.
    fn charged(&self, level: u8) -> u64 {
        if self.packed {
            0
        } else {
            self.bytes(level)
        }
    }

    /// The level it is never coarser than once loaded.
    fn least(&self) -> u8 {
        if self.whole {
            0
        } else {
            self.floor
        }
    }
}

/// What a frame asks of one picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ask {
    /// The picture, by its place in the ledger.
    pub entry: u32,
    /// The texels of its level 0 a pixel covers at its nearest use.
    pub fine: f32,
    /// How many pixels across its largest use is.
    pub size: f32,
    /// Whether its nearest use is past the reach (and inside `keep` times it).
    pub kept: bool,
}

/// The ledger: every picture named, and the budget of the device.
#[derive(Debug)]
pub(crate) struct Ledger {
    pub entries: Vec<Entry>,
    /// The bytes of pictures the device may hold: `u64::MAX` for no limit.
    pub device: u64,
    /// Whether nothing asks: every picture whole, as a game with no view ring has them.
    pub all: bool,
    turn: u32,
    /// The levels asked above the floors, most important first: made anew each turn in place.
    order: Vec<(f32, u32, u8)>,
    /// The places by name, for the ranks; and whether a picture was named since they were given.
    by_name: Vec<u32>,
    named: bool,
    /// Whether a picture's size, levels or texels were found to be others than was thought.
    learnt: bool,
    /// How many levels were put on the device since the ledger was made, and their bytes.
    pub loads: u64,
    pub loaded_bytes: u64,
}

impl Ledger {
    pub(crate) fn new(device: u64, all: bool) -> Self {
        Self {
            entries: Vec::new(),
            device,
            all,
            turn: 0,
            order: Vec::new(),
            by_name: Vec::new(),
            named: false,
            learnt: false,
            loads: 0,
            loaded_bytes: 0,
        }
    }

    /// Names a picture, or names it again (its file was read anew): nothing of it is on the
    /// device. A size with no levels to tell apart, `whole` or `packed`, is always whole.
    pub(crate) fn name(
        &mut self,
        name: &str,
        size: (u32, u32),
        count: u8,
        whole: bool,
        packed: bool,
    ) -> usize {
        let count = count.max(1);
        let past = |level: &u8| size.0.max(size.1) >> level <= FLOOR;
        let floor = (0..count).find(past).unwrap_or(count - 1);
        let entry = Entry {
            name: name.to_owned(),
            size,
            count,
            floor,
            blocks: false,
            whole: whole || packed || self.all || floor == 0,
            packed,
            here: 0,
            have: NONE,
            going: NONE,
            want: NONE,
            since: 0,
            size_drawn: 0.0,
            asked: floor,
            rank: 0,
        };
        self.named = true;
        let at = match self.entries.iter().position(|known| known.name == name) {
            Some(at) => {
                self.entries[at] = entry;
                at
            }
            None => {
                self.entries.push(entry);
                self.entries.len() - 1
            }
        };
        // Room for every level above a floor, so a turn sorts them where they are.
        let above = self.entries.iter().map(|entry| usize::from(entry.floor)).sum::<usize>();
        self.order.reserve(above.saturating_sub(self.order.len()));
        at
    }

    /// What the picture `at` was found to be when it was read: its size, how many levels it
    /// has, and whether the device holds it in blocks. Until then its bytes were a guess.
    pub(crate) fn learn(&mut self, at: usize, size: (u32, u32), count: u8, blocks: bool) {
        let entry = &mut self.entries[at];
        self.learnt |= (entry.size, entry.count, entry.blocks) != (size, count, blocks);
        (entry.size, entry.count, entry.blocks) = (size, count, blocks);
        entry.floor = entry.floor.min(count.max(1) - 1);
    }

    /// Whether something was learnt since this was last asked.
    pub(crate) fn learnt(&mut self) -> bool {
        std::mem::take(&mut self.learnt)
    }

    /// The device is another: nothing is on it.
    pub(crate) fn lost(&mut self) {
        for entry in &mut self.entries {
            (entry.have, entry.going) = (NONE, NONE);
        }
    }

    /// The bytes of the budget the floors, and the pictures always whole, take.
    pub(crate) fn floors(&self) -> u64 {
        self.entries.iter().map(|entry| entry.charged(entry.least())).sum()
    }

    /// The largest floor: the picture and its bytes of the budget.
    pub(crate) fn largest_floor(&self) -> Option<(&str, u64)> {
        let floors = self.entries.iter().map(|entry| (entry.name.as_str(), entry.charged(entry.least())));
        floors.max_by_key(|(_, bytes)| *bytes)
    }

    /// The bytes on the device now, with what is on its way there.
    pub(crate) fn device_bytes(&self) -> u64 {
        self.entries.iter().map(|entry| entry.bytes(entry.have) + entry.bytes(entry.going)).sum()
    }

    /// Decides each picture's level from what the frame `asks` (see the top of this file).
    /// `live` keeps what is there by the second rule; a tool's picture passes false.
    pub(crate) fn decide(&mut self, asks: &[Ask], live: bool) {
        self.turn = self.turn.wrapping_add(1);
        if std::mem::take(&mut self.named) {
            let entries = &mut self.entries;
            self.by_name.clear();
            self.by_name.extend(0..entries.len() as u32);
            self.by_name.sort_unstable_by(|a, b| entries[*a as usize].name.cmp(&entries[*b as usize].name));
            for (rank, at) in self.by_name.iter().enumerate() {
                entries[*at as usize].rank = rank as u32;
            }
        }
        for entry in &mut self.entries {
            (entry.asked, entry.size_drawn) = (entry.least(), 0.0);
        }
        for ask in asks {
            let Some(entry) = self.entries.get_mut(ask.entry as usize) else { continue };
            let level = if ask.fine >= 2.0 { ask.fine.log2().floor().min(250.0) as u8 } else { 0 };
            entry.size_drawn = ask.size.max(0.0);
            entry.asked = level.min(entry.least());
            entry.since = self.turn;
            // Past the reach nothing finer is asked for; what is there is kept (live).
            if ask.kept {
                entry.asked = entry.least();
            }
        }
        let turn = self.turn;
        self.order.clear();
        let mut used = 0u64;
        for (at, entry) in self.entries.iter_mut().enumerate() {
            // With nothing asking, all of what is here.
            let asked = if self.all { 0 } else { entry.asked };
            // What it is asked for, or live what it keeps: finer than asked by the second rule.
            let stays = live && turn.wrapping_sub(entry.since) < STAY;
            let from = if stays { entry.have.min(asked) } else { asked }.max(entry.here);
            entry.want = entry.least().max(entry.here);
            used += entry.charged(entry.want);
            for level in from..entry.want {
                let there = live && level >= entry.have;
                let steps = i32::from(level) - i32::from(asked) + i32::from(there);
                self.order.push((
                    entry.size_drawn.max(f32::MIN_POSITIVE) * 2f32.powi(steps),
                    at as u32,
                    level,
                ));
            }
        }
        // Most important first; of one picture the coarser first, which is more important
        // by the rule and comes first when its size drawn is nothing too.
        let rank = |at: u32| self.entries[at as usize].rank;
        self.order.sort_unstable_by(|a, b| {
            b.0.total_cmp(&a.0).then_with(|| rank(a.1).cmp(&rank(b.1))).then(b.2.cmp(&a.2))
        });
        for &(_, at, level) in &self.order {
            let entry = &mut self.entries[at as usize];
            // Only the next finer level of a picture: one that did not fit closes those after.
            if entry.want != level + 1 {
                continue;
            }
            let bytes = entry.level_bytes(level);
            if used.saturating_add(bytes) <= self.device {
                (entry.want, used) = (level, used + bytes);
            }
        }
    }

    /// The picture to load next, and to which level: one with nothing on the device first,
    /// then one that gives levels up (which makes room), then the largest drawn that takes
    /// levels on and fits beside what is there. None when nothing is to do, or nothing fits yet.
    pub(crate) fn next(&self) -> Option<(usize, u8)> {
        let waiting = || {
            self.entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.going == NONE && entry.want != entry.have)
        };
        let found = waiting()
            .find(|(_, entry)| entry.have == NONE)
            .or_else(|| waiting().find(|(_, entry)| entry.want > entry.have))
            .or_else(|| {
                // With nothing on its way no room will come: the old picture and the new
                // are on the device together until the new is drawn with, over the budget
                // by the old one's bytes for that long.
                let idle = self.entries.iter().all(|entry| entry.going == NONE);
                let taken =
                    self.entries.iter().map(|entry| entry.charged(entry.have) + entry.charged(entry.going));
                let room = if idle { u64::MAX } else { self.device.saturating_sub(taken.sum()) };
                let fits = waiting().filter(|(_, entry)| entry.bytes(entry.want) <= room);
                fits.max_by(|a, b| a.1.size_drawn.total_cmp(&b.1.size_drawn).then(b.0.cmp(&a.0)))
            });
        found.map(|(at, entry)| (at, entry.want))
    }

    /// A load of the picture `at` to `level` began.
    pub(crate) fn begun(&mut self, at: usize, level: u8) {
        self.entries[at].going = level;
    }

    /// The load of the picture `at` is on the device and drawn with (`landed`), or failed.
    pub(crate) fn ended(&mut self, at: usize, landed: bool) {
        let entry = &mut self.entries[at];
        let to = std::mem::replace(&mut entry.going, NONE);
        if !landed || to == NONE {
            return;
        }
        // What came: the levels it did not have, or all of them the first time.
        let came = if entry.have == NONE { to..entry.count } else { to..entry.have.max(to) };
        self.loads += u64::from(came.end - came.start);
        self.loaded_bytes += came.map(|level| entry.level_bytes(level)).sum::<u64>();
        entry.have = to;
    }

    /// Whether each picture is on the device as fine as its bytes here are, and nothing is
    /// on its way there.
    pub(crate) fn all_here(&self) -> bool {
        self.entries.iter().all(|entry| entry.going == NONE && entry.have == entry.here)
    }

    /// Whether every picture is as decided and nothing is on its way.
    #[cfg(test)]
    pub(crate) fn settled(&self) -> bool {
        self.entries.iter().all(|entry| entry.going == NONE && entry.want == entry.have)
    }

    /// How many pictures are not as decided yet.
    pub(crate) fn pending(&self) -> usize {
        self.entries.iter().filter(|entry| entry.going != NONE || entry.want != entry.have).count()
    }

    /// Whether every picture has every level on the device.
    #[cfg(any(feature = "protocol", test))]
    pub(crate) fn whole(&self) -> bool {
        self.entries.iter().all(|entry| entry.have == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Does what the ledger says until nothing is left, and says how many loads that took.
    fn run(ledger: &mut Ledger) -> usize {
        let mut loads = 0;
        while let Some((at, level)) = ledger.next() {
            ledger.begun(at, level);
            ledger.ended(at, true);
            loads += 1;
        }
        loads
    }

    fn ledger(device: u64, sides: &[u32]) -> Ledger {
        let mut ledger = Ledger::new(device, false);
        for (at, side) in sides.iter().enumerate() {
            let count = frost_assets::levels(*side, *side) as u8;
            ledger.name(&format!("p{at}"), (*side, *side), count, false, false);
        }
        ledger
    }

    fn ask(entry: u32, fine: f32, size: f32) -> Ask {
        Ask { entry, fine, size, kept: false }
    }

    #[test]
    fn a_floor_is_the_levels_of_128_pixels_and_smaller_and_a_small_picture_is_whole() {
        let ledger = ledger(u64::MAX, &[4096, 128, 64]);
        let floors: Vec<(u8, bool)> = ledger.entries.iter().map(|entry| (entry.floor, entry.whole)).collect();
        assert_eq!(floors, [(5, false), (0, true), (0, true)]);
        // 128² + 64² + … + 1, four bytes a pixel.
        assert_eq!(ledger.entries[0].bytes(5), 4 * (16384 + 4096 + 1024 + 256 + 64 + 16 + 4 + 1));
        assert_eq!(ledger.entries[0].bytes(NONE), 0);
    }

    #[test]
    fn with_nothing_asked_every_picture_settles_on_its_floor_and_asked_on_its_level() {
        let mut ledger = ledger(u64::MAX, &[4096, 2048]);
        ledger.decide(&[], false);
        run(&mut ledger);
        assert_eq!((ledger.entries[0].have, ledger.entries[1].have), (5, 4));
        // 1 texel a pixel reads level 0; 2.0 to under 4 reads level 1; a far one stays a floor.
        ledger.decide(&[ask(0, 1.9, 100.0), ask(1, 3.9, 50.0)], false);
        run(&mut ledger);
        assert_eq!((ledger.entries[0].have, ledger.entries[1].have), (0, 1));
        ledger.decide(&[ask(0, 1000.0, 1.0)], false);
        run(&mut ledger);
        assert_eq!((ledger.entries[0].have, ledger.entries[1].have), (5, 4));
        assert!(ledger.settled() && ledger.pending() == 0);
    }

    #[test]
    fn a_picture_on_its_way_is_as_fine_as_what_is_here_of_it_with_a_view_and_without() {
        for all in [false, true] {
            let mut ledger = Ledger::new(u64::MAX, all);
            for name in ["here", "on its way"] {
                let at = ledger.name(name, (2048, 2048), 12, false, false);
                ledger.entries[at].whole = false;
            }
            ledger.entries[1].here = 5;
            let asks = [ask(0, 1.0, 9.0), ask(1, 1.0, 9.0)];
            ledger.decide(&asks, true);
            run(&mut ledger);
            assert_eq!((ledger.entries[0].have, ledger.entries[1].have), (0, 5), "all: {all}");
            assert!(ledger.settled() && ledger.all_here());
            ledger.entries[1].here = 0;
            assert!(!ledger.all_here());
            ledger.decide(&asks, true);
            run(&mut ledger);
            assert_eq!(ledger.entries[1].have, 0, "all: {all}");
        }
    }

    #[test]
    fn what_is_decided_fits_the_budget_and_the_larger_on_screen_goes_first() {
        // Room for the floors and one 1024 level, not two.
        let floors = ledger(u64::MAX, &[1024, 1024]).floors();
        let mut ledger =
            ledger(floors + 4 * (1024 * 1024 + 512 * 512 + 256 * 256) + 4 * 256 * 256, &[1024, 1024]);
        ledger.decide(&[ask(0, 1.0, 10.0), ask(1, 1.0, 200.0)], false);
        assert_eq!((ledger.entries[0].want, ledger.entries[1].want), (2, 0));
        let wanted: u64 = ledger.entries.iter().map(|entry| entry.bytes(entry.want)).sum();
        assert!(wanted <= ledger.device);
        // The other way round on the screen, the other picture.
        ledger.decide(&[ask(0, 1.0, 200.0), ask(1, 1.0, 10.0)], false);
        assert_eq!((ledger.entries[0].want, ledger.entries[1].want), (0, 2));
    }

    #[test]
    fn a_tools_picture_is_decided_by_what_is_asked_alone_whatever_was_there() {
        let asks = [ask(0, 2.5, 80.0), ask(1, 1.0, 40.0), ask(2, 9.0, 300.0)];
        let fresh = {
            let mut ledger = ledger(40 << 20, &[4096, 2048, 2048]);
            ledger.decide(&asks, false);
            run(&mut ledger);
            ledger.entries.iter().map(|entry| entry.have).collect::<Vec<_>>()
        };
        // Three histories: everything whole before, everything on its floor, and a live
        // flight that left levels behind.
        let befores: [&[Ask]; 3] = [
            &[ask(0, 1.0, 1.0), ask(1, 1.0, 1.0), ask(2, 1.0, 1.0)],
            &[],
            &[ask(2, 1.0, 900.0), ask(0, 600.0, 2.0)],
        ];
        for (history, before) in befores.iter().enumerate() {
            let mut ledger = ledger(40 << 20, &[4096, 2048, 2048]);
            ledger.decide(before, true);
            run(&mut ledger);
            ledger.decide(&asks, false);
            run(&mut ledger);
            let have: Vec<u8> = ledger.entries.iter().map(|entry| entry.have).collect();
            assert_eq!(have, fresh, "history {history}");
        }
    }

    #[test]
    fn a_tie_goes_by_name_whatever_order_the_pictures_were_named_in() {
        // Two pictures of one part, as large on the screen, and room for one of them.
        let wanted = |names: [&str; 2]| {
            let one = 4 * (1024 * 1024 + 512 * 512 + 256 * 256);
            let mut ledger = Ledger::new(ledger(u64::MAX, &[1024, 1024]).floors() + one, false);
            for name in names {
                ledger.name(name, (1024, 1024), 11, false, false);
            }
            ledger.decide(&[ask(0, 1.0, 50.0), ask(1, 1.0, 50.0)], false);
            let mut had: Vec<(String, u8)> =
                ledger.entries.iter().map(|entry| (entry.name.clone(), entry.want)).collect();
            had.sort();
            had
        };
        assert_eq!(wanted(["a", "b"]), wanted(["b", "a"]));
    }

    #[test]
    fn what_was_learnt_of_a_picture_is_said_once_and_only_when_it_is_news() {
        let mut ledger = ledger(u64::MAX, &[1024]);
        let guessed = ledger.floors();
        assert!(!ledger.learnt());
        ledger.learn(0, (1024, 1024), 11, true);
        assert!(ledger.learnt() && !ledger.learnt());
        assert!(ledger.floors() < guessed / 3, "blocks are a quarter of the bytes");
        ledger.learn(0, (1024, 1024), 11, true);
        assert!(!ledger.learnt());
    }

    #[test]
    fn a_view_crossing_a_boundary_a_hundred_times_loads_nothing_after_the_second_crossing() {
        let mut ledger = ledger(u64::MAX, &[4096, 2048]);
        // On one side the pictures are read a level finer than on the other.
        let sides = [[ask(0, 3.9, 60.0), ask(1, 7.9, 30.0)], [ask(0, 4.1, 59.0), ask(1, 8.1, 29.0)]];
        let mut after_second = 0;
        for crossing in 0..100 {
            // Long enough on each side for the stay to have passed.
            for _ in 0..STAY + 5 {
                ledger.decide(&sides[crossing % 2], true);
                let loads = run(&mut ledger);
                if crossing >= 2 {
                    after_second += loads;
                }
            }
        }
        assert_eq!(after_second, 0);
        assert_eq!((ledger.entries[0].have, ledger.entries[1].have), (1, 2), "the finer side's levels");
    }

    #[test]
    fn live_a_picture_keeps_its_levels_while_it_is_drawn_within_keep_and_a_stay_longer() {
        let mut ledger = ledger(u64::MAX, &[4096]);
        ledger.decide(&[ask(0, 1.0, 100.0)], true);
        run(&mut ledger);
        // Three levels coarser asked, and then past the reach, inside keep: as it is.
        for ask in [ask(0, 8.5, 100.0), Ask { entry: 0, fine: 300.0, size: 1.0, kept: true }] {
            for _ in 0..STAY * 2 {
                ledger.decide(&[ask], true);
                assert_eq!(run(&mut ledger), 0);
            }
        }
        // No longer drawn at all: its floor, after its stay.
        for _ in 0..STAY - 1 {
            ledger.decide(&[], true);
            assert_eq!(run(&mut ledger), 0);
        }
        ledger.decide(&[], true);
        assert_eq!((run(&mut ledger), ledger.entries[0].have), (1, 5));
    }

    #[test]
    fn live_what_is_kept_gives_way_to_what_is_asked_and_two_alike_do_not_take_turns() {
        let floors = ledger(u64::MAX, &[2048, 2048]).floors();
        let one = 4 * (2048 * 2048 + 1024 * 1024 + 512 * 512 + 256 * 256);
        let mut ledger = ledger(floors + one, &[2048, 2048]);
        ledger.decide(&[ask(0, 1.0, 100.0), ask(1, 1.0, 90.0)], true);
        run(&mut ledger);
        // The two are nearly as large, now one and now the other the larger: nothing moves.
        for turn in 0..100 {
            let sizes = if turn % 2 == 0 { [100.0, 110.0] } else { [110.0, 100.0] };
            ledger.decide(&[ask(0, 1.0, sizes[0]), ask(1, 1.0, sizes[1])], true);
            assert_eq!(run(&mut ledger), 0, "turn {turn}");
        }
        // The first is far now, its finer levels kept and not needed: the other has the room.
        ledger.decide(&[ask(0, 16.0, 6.0), ask(1, 1.0, 100.0)], true);
        run(&mut ledger);
        assert_eq!((ledger.entries[0].have, ledger.entries[1].have), (4, 0));
        assert!(ledger.device_bytes() <= ledger.device);
        // And that is where it stays.
        ledger.decide(&[ask(0, 16.0, 6.0), ask(1, 1.0, 100.0)], true);
        assert_eq!(run(&mut ledger), 0);
    }

    #[test]
    fn a_load_that_takes_levels_on_waits_for_room_and_one_that_gives_them_up_goes_first() {
        let floors = ledger(u64::MAX, &[2048, 2048]).floors();
        let one = 4 * (2048 * 2048 + 1024 * 1024 + 512 * 512 + 256 * 256);
        let mut ledger = ledger(floors + one, &[2048, 2048]);
        ledger.decide(&[ask(0, 1.0, 100.0)], false);
        run(&mut ledger);
        assert_eq!(ledger.entries[0].have, 0);
        // The other is now the one drawn: it cannot come before the first has gone.
        ledger.decide(&[ask(1, 1.0, 100.0)], false);
        assert_eq!(ledger.next(), Some((0, 4)));
        ledger.begun(0, 4);
        assert_eq!(ledger.next(), None, "the old picture is still on the device beside the new");
        ledger.ended(0, true);
        assert_eq!(ledger.next(), Some((1, 0)));
        run(&mut ledger);
        assert!(ledger.settled() && ledger.device_bytes() <= ledger.device);
    }

    #[test]
    fn a_packed_picture_is_whole_and_takes_no_room_from_the_others() {
        // Room for two pictures whole beside their floors, and for nothing more.
        let floors = ledger(u64::MAX, &[1024, 1024]).floors();
        let finer = 4 * (1024 * 1024 + 512 * 512 + 256 * 256);
        let mut ledger = ledger(2 * (floors + finer), &[1024, 1024]);
        let packed = ledger.name("packed", (4096, 4096), 13, false, true);
        assert_eq!(ledger.floors(), floors);
        ledger.decide(&[], false);
        run(&mut ledger);
        assert_eq!(ledger.entries[packed].have, 0);
        // Both are taken whole, and the second is on its way beside the first.
        ledger.decide(&[ask(0, 1.0, 20.0), ask(1, 1.0, 10.0)], false);
        for at in 0..2 {
            assert_eq!(ledger.next(), Some((at, 0)));
            ledger.begun(at, 0);
        }
        assert!(ledger.device_bytes() > ledger.device);
    }

    #[test]
    fn a_ledger_that_asks_for_all_has_every_picture_whole() {
        let mut ledger = Ledger::new(u64::MAX, true);
        ledger.name("a", (4096, 4096), 13, false, false);
        ledger.name("b", (300, 200), 1, false, false);
        ledger.decide(&[], true);
        run(&mut ledger);
        assert!(ledger.whole() && ledger.loads == 14);
        ledger.lost();
        assert!(!ledger.settled() && ledger.device_bytes() == 0);
    }
}
