//! What the host does differently on each route: natively the memory the library is lent
//! (`fusion_room.rs`), on a page the player's own memory, with the statics area, its room and
//! the step's arena taken from it (`fusion_host.rs` is the rest).
#[cfg(not(feature = "fusion-native"))]
use super::{error, stopped};
use super::{Module, Since};
use crate::ScriptError;
use frost_core::World;

impl Module {
    /// What of the static fields of the script at `at` the step that just ended changed; a
    /// page, whose step writes them where they are, does not look.
    #[cfg(feature = "fusion-native")]
    pub(super) fn left(&self, at: usize) -> Since {
        self.room.left(&self.scripts[at].counters)
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn left(&self, _: usize) -> Since {
        Since::Changed
    }

    /// Puts the static fields and the persistent heap back as they were before the last step.
    #[cfg(feature = "fusion-native")]
    pub(super) fn undo(&mut self) {
        self.room.undo();
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn undo(&mut self) {
        let first = self.lent_bytes.0 / 8;
        if let Some(all) = self.arena.as_mut() {
            all[first..first + self.before.len()].copy_from_slice(&self.before);
        }
    }

    /// The number of the library's counter at `at` in the statics area.
    #[cfg(feature = "fusion-native")]
    pub(super) fn counter(&self, at: usize) -> Option<i32> {
        self.room.counter(at)
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn counter(&self, _: usize) -> Option<i32> {
        None
    }

    /// Takes the arena and the statics area from the player's own memory, as many bytes
    /// as each says, all zeros, and the area's room apart.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn lent(&mut self, bytes: (usize, usize, usize)) {
        self.lent_bytes = bytes;
        self.arena = Some(vec![0; (bytes.0 + bytes.1).div_ceil(8)].into_boxed_slice());
        self.roomed(bytes.2);
    }

    /// A room of `bytes` for the statics area, in place of the one it had.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn roomed(&mut self, bytes: usize) {
        self.lent_bytes.2 = bytes;
        self.room = (bytes > 0).then(|| vec![0; bytes.div_ceil(8)].into_boxed_slice());
    }

    /// The loan's words 8 and 9 on a page: where the arena starts and where it ends, which
    /// is where the statics area starts; and words 11 and 12, where the area's room starts
    /// and ends. The area's own word of how many bytes it is is written here, before every
    /// call.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn lent_at(&mut self) -> [usize; 4] {
        lent_at(&mut self.arena, &mut self.room, self.lent_bytes)
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn heap(&self) -> bool {
        self.room.heap()
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn area(&self) -> usize {
        self.room.area()
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn asked(&mut self, world: &mut World, at: usize) -> Option<u64> {
        self.room.asked(world, &self.scripts[at].components)
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn wants_more(&mut self) -> bool {
        self.room.wants_more()
    }

    /// Natively the area grows where it is: nothing in it moves.
    #[cfg(feature = "fusion-native")]
    pub(super) fn grow(&mut self, bytes: usize) -> Result<(), ScriptError> {
        self.room.grow(bytes);
        Ok(())
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn heap(&self) -> bool {
        self.heap
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn area(&self) -> usize {
        self.lent_bytes.1
    }

    /// What a step stopped on a full heap asked the area to reach, with the world's columns
    /// it may have written put back as they were before it.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn asked(&mut self, world: &mut World, at: usize) -> Option<u64> {
        let asked = self.asked.take()?;
        self.columns.put_back(world, &self.scripts[at].components);
        Some(asked)
    }

    /// Whether the last collection left more than half of the heap in use (the area's word
    /// 12), which it then forgets.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn wants_more(&mut self) -> bool {
        let at = self.lent_bytes.0 / 8 + 1;
        let Some(word) = self.arena.as_mut().filter(|_| self.heap).and_then(|all| all.get_mut(at)) else {
            return false;
        };
        let wants = *word >> 32 != 0;
        *word &= 0xFFFF_FFFF;
        wants
    }

    /// On a page the area cannot grow where it is (the player's memory is its allocator's):
    /// every script's static fields are handed out, a larger area is taken, and they are put
    /// back in it, as after a seek; what the world keeps of them is not changed.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn grow(&mut self, bytes: usize) -> Result<(), ScriptError> {
        let name = self.scripts[0].name.clone();
        let failed = |message: String| error(&name, &message);
        let mut runs = Vec::new();
        for at in 0..self.scripts.len() {
            if self.scripts[at].saves {
                let mut numbers = Vec::new();
                self.save(self.scripts[at].entry, &mut numbers).map_err(failed)?;
                numbers.truncate(numbers.len().saturating_sub(self.scripts[at].counters.len()));
                runs.push((self.scripts[at].entry, numbers));
            }
        }
        self.lent((self.lent_bytes.0, bytes, self.lent_bytes.2.max(2 * bytes)));
        // The classes have begun: the area is emptied and the fields put back, as kept.
        if let Some(all) = self.arena.as_mut() {
            all[self.lent_bytes.0 / 8] = 1;
        }
        let answer = self.emptied().map_err(failed)?;
        if answer != 0 {
            return Err(stopped(&name, answer));
        }
        for (entry, numbers) in runs {
            let answer = self.put_back(entry, &numbers).map_err(failed)?;
            if answer != 0 {
                return Err(stopped(&name, answer));
            }
        }
        Ok(())
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn save(&mut self, entry: usize, into: &mut Vec<f64>) -> Result<(), String> {
        self.room.save(self.count, entry, into)
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn emptied(&mut self) -> Result<i32, String> {
        self.room.emptied(self.count)
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn unbegun(&mut self) {
        self.room.unbegun();
    }

    #[cfg(feature = "fusion-native")]
    pub(super) fn put_back(&mut self, entry: usize, numbers: &[f64]) -> Result<i32, String> {
        self.room.put_back(self.count, entry, numbers)
    }

    /// On a page: a step of the script `count + 1 + entry`, which leaves the numbers in
    /// the step's arena and says where in the loan's words 1 and 2.
    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn save(&mut self, entry: usize, into: &mut Vec<f64>) -> Result<(), String> {
        // In the area's room: a larger room, while one is too small for the run.
        let loan = loop {
            let [start, end, room, room_end] = self.lent_at();
            let mut loan =
                [self.count + 1 + entry, 0, 0, 0, 0, 0, 2, usize::MAX, start, end, 0, room, room_end];
            (self.door)(&mut loan);
            let answer = loan[7] as i32;
            let more = self.lent_bytes.2 * 2;
            let full = answer < 0 && answer.unsigned_abs() & crate::fusion::ARENA_FULL != 0;
            if !full || more > 1 << 31 || !crate::fusion_again::may_grow(self.lent_bytes.2) {
                break loan;
            }
            self.roomed(more);
        };
        let start = self.lent_at()[2];
        let (at, many) = (loan[1], loan[2]);
        let all = self.room.as_ref().filter(|_| loan[7] as i32 == 0 && at >= start && at % 8 == 0);
        let held = all.and_then(|all| all.get((at - start) / 8..(at - start) / 8 + many));
        let held = held.ok_or_else(|| super::unwritten(loan[7] as i32))?;
        into.clear();
        into.extend(held.iter().map(|bits| f64::from_bits(*bits)));
        Ok(())
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn emptied(&mut self) -> Result<i32, String> {
        let [start, end, room, room_end] = self.lent_at();
        let mut loan = [2 * self.count + 1, 0, 0, 0, 0, 0, 2, usize::MAX, start, end, 0, room, room_end];
        (self.door)(&mut loan);
        Ok(loan[7] as i32)
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn unbegun(&mut self) {
        let first = self.lent_bytes.0 / 8;
        if let Some(all) = self.arena.as_mut() {
            all[first..].fill(0);
        }
    }

    #[cfg(not(feature = "fusion-native"))]
    pub(super) fn put_back(&mut self, entry: usize, numbers: &[f64]) -> Result<i32, String> {
        // At the top of the area's room, large enough for them and what is made below them.
        let wanted = crate::fusion_again::room_for(numbers);
        if wanted > self.lent_bytes.2 {
            self.roomed(wanted);
        }
        let [start, end, room, room_end] = self.lent_at();
        let all = self.room.as_mut().ok_or("no room to put the static fields back from")?;
        let words = all.len();
        let first = words - numbers.len();
        for (word, number) in all[first..words].iter_mut().zip(numbers) {
            *word = number.to_bits();
        }
        let mut loan = [
            2 * self.count + 2 + entry,
            room + first * 8,
            numbers.len(),
            0,
            0,
            0,
            2,
            usize::MAX,
            start,
            end,
            0,
            room,
            room_end,
        ];
        (self.door)(&mut loan);
        Ok(loan[7] as i32)
    }
}

/// [`Module::lent_at`], of its fields.
#[cfg(not(feature = "fusion-native"))]
pub(super) fn lent_at(
    lent: &mut Option<Box<[u64]>>,
    room: &mut Option<Box<[u64]>>,
    (arena, area, _): (usize, usize, usize),
) -> [usize; 4] {
    let Some(lent) = lent.as_mut() else { return [0; 4] };
    if area > 0 {
        let size = &mut lent[arena / 8 + 1];
        *size = (*size & !0xFFFF_FFFF) | area as u64;
    }
    let start = lent.as_mut_ptr() as usize;
    let room = room
        .as_mut()
        .map_or((0, 0), |room| (room.as_mut_ptr() as usize, room.as_mut_ptr() as usize + room.len() * 8));
    [start, start + arena, room.0, room.1]
}
