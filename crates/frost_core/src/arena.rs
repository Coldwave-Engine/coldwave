//! The one buffer a world keeps its columns of numbers in (docs/design/world-arena.md).
//!
//! A component's numeric columns sit together in a block of the arena, with room for so
//! many rows each. A block that is full is left for one twice as large at the arena's
//! end; when over half of the arena is blocks left behind, the world packs it. Room
//! nothing is kept in is zero, always: a block left behind and a row removed are zeroed,
//! so nothing reads back what was once there.
//!
//! A `Vec<u8>` promises no alignment, and a host hands addresses into the arena to code
//! that reads numbers at them. So what is kept starts `pad` bytes in, where the address
//! is a multiple of [`ALIGN`], looked at again whenever the buffer may have moved.
//!
//! Below the blocks the arena may have a **head**: room that is no part of what is kept,
//! for a host whose code takes addresses into one buffer (Fusion's machine code,
//! `frost_script`'s `fusion_room.rs`) and needs its own memory in the buffer the columns
//! are in. Nothing here reads it, a copy has none, and what it holds is whatever the host
//! last left there. While a host **holds** the arena (its code is running over the
//! buffer) nothing may move it: a block that would have to grow panics instead.

/// What the first byte kept, and every column's first row, is aligned to.
pub(crate) const ALIGN: usize = 16;

#[derive(Debug, Default)]
pub(crate) struct Arena {
    /// `pad` bytes nothing is kept in, the head, then the blocks; at least `ALIGN - 1`
    /// bytes longer than all three, so that another pad always fits, and zero from the
    /// blocks' end on.
    bytes: Vec<u8>,
    /// Where the blocks start: the pad and the head.
    base: usize,
    /// How many bytes of `base` are the head.
    head: usize,
    /// Whether a host's code is running over the buffer.
    held: bool,
    /// What the host that last wrote the head says of it, to know its own writing again:
    /// 0 for a head nobody marked, which every head made anew is.
    mark: u64,
    /// How many bytes the blocks take, those left behind among them.
    used: usize,
    /// How many of them are blocks left behind.
    left: usize,
}

/// A copy keeps the blocks where they are, so that every place in it holds.
impl Clone for Arena {
    fn clone(&self) -> Self {
        let mut copy = Self::default();
        copy.take(self.used);
        copy.bytes_mut(0, self.used).copy_from_slice(self.bytes(0, self.used));
        copy.left = self.left;
        copy
    }
}

impl Arena {
    /// `bytes` bytes at `at`, counted from the first byte kept.
    #[inline]
    pub(crate) fn bytes(&self, at: usize, bytes: usize) -> &[u8] {
        &self.bytes[self.base + at..self.base + at + bytes]
    }

    /// `bytes` bytes at `at`, to write.
    #[inline]
    pub(crate) fn bytes_mut(&mut self, at: usize, bytes: usize) -> &mut [u8] {
        &mut self.bytes[self.base + at..self.base + at + bytes]
    }

    /// The `N` bytes of one row at `at`.
    #[inline(always)]
    pub(crate) fn row<const N: usize>(&self, at: usize) -> [u8; N] {
        *self.bytes[self.base + at..].first_chunk().expect("a row is inside its block")
    }

    /// The `N` bytes of one row at `at`, to write.
    #[inline(always)]
    pub(crate) fn row_mut<const N: usize>(&mut self, at: usize) -> &mut [u8; N] {
        self.bytes[self.base + at..].first_chunk_mut().expect("a row is inside its block")
    }

    /// Moves the `N` bytes of the row at `from` to the row at `to`, and leaves zeros
    /// where they were: zeros alone when the two are one row.
    #[inline(always)]
    pub(crate) fn move_row<const N: usize>(&mut self, from: usize, to: usize) {
        let row = std::mem::replace(self.row_mut::<N>(from), [0; N]);
        if from != to {
            *self.row_mut(to) = row;
        }
    }

    /// A new block of `bytes` zeros at the arena's end: where it starts.
    pub(crate) fn take(&mut self, bytes: usize) -> usize {
        assert!(!self.held, "a part's rows cannot grow while a step's code runs over the world's columns");
        let at = self.used;
        self.used += bytes.next_multiple_of(ALIGN);
        let least = self.base + self.used + ALIGN - 1;
        if self.bytes.len() < least {
            self.bytes.resize(least, 0);
            let pad = self.bytes.as_ptr().align_offset(ALIGN);
            self.settle(pad);
        }
        at
    }

    /// Moves the head and what is kept so that they start `pad` bytes in.
    fn settle(&mut self, pad: usize) {
        let (old, bytes) = (self.base - self.head, self.head + self.used);
        if pad != old {
            self.bytes.copy_within(old..old + bytes, pad);
            // What the move uncovered, before or after, is nothing kept: zero again.
            self.bytes[pad.min(old)..pad].fill(0);
            self.bytes[pad + bytes..(old + bytes).max(pad + bytes)].fill(0);
            self.base = pad + self.head;
        }
    }

    /// An arena with a head of `head` bytes (a multiple of [`ALIGN`]) and room for
    /// `room` bytes of blocks, taken zeroed from the system, so that what is never
    /// written of it is never touched.
    fn with(head: usize, room: usize) -> Self {
        let bytes = vec![0; head + room + 2 * ALIGN];
        let pad = bytes.as_ptr().align_offset(ALIGN);
        Self { bytes, base: pad + head, head, ..Self::default() }
    }

    /// An empty arena with this one's head (what the head holds is not kept) and room for
    /// as many bytes of blocks: what the world packs its blocks into.
    pub(crate) fn emptied(&self) -> Self {
        Self::with(self.head, self.used - self.left)
    }

    /// Makes the head at least `bytes` large. What it held is not kept.
    pub(crate) fn head(&mut self, bytes: usize) {
        assert!(!self.held, "the world's columns cannot move while a step's code runs over them");
        if bytes > self.head {
            // Half as large again as asked, so that a head that grows a little is made anew seldom.
            let head = (bytes + bytes / 2).next_multiple_of(ALIGN);
            let mut larger = Self::with(head, self.used);
            larger.bytes[larger.base..larger.base + self.used].copy_from_slice(self.bytes(0, self.used));
            (larger.used, larger.left) = (self.used, self.left);
            *self = larger;
        }
    }

    /// The head and the blocks, from the first aligned byte: the one buffer a host's code
    /// runs over. A block's place in it is its place here and [`Arena::first`].
    pub(crate) fn memory(&self) -> &[u8] {
        &self.bytes[self.base - self.head..self.base + self.used]
    }

    /// [`Arena::memory`], to write.
    pub(crate) fn memory_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[self.base - self.head..self.base + self.used]
    }

    /// Where the blocks start in [`Arena::memory`]: how many bytes the head is.
    pub(crate) fn first(&self) -> usize {
        self.head
    }

    /// The head's mark: what [`Arena::mark`] last said, and 0 for a head made since.
    pub(crate) fn marked(&self) -> u64 {
        self.mark
    }

    /// Marks the head.
    pub(crate) fn mark(&mut self, mark: u64) {
        self.mark = mark;
    }

    /// Says whether a host's code is running over the buffer.
    pub(crate) fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// Copies `bytes` bytes from `from` to `to` (two places that do not overlap).
    pub(crate) fn copy(&mut self, from: usize, to: usize, bytes: usize) {
        self.bytes.copy_within(self.base + from..self.base + from + bytes, self.base + to);
    }

    /// Leaves the block of `bytes` at `at` behind, zeroed.
    pub(crate) fn leave(&mut self, at: usize, bytes: usize) {
        let bytes = bytes.next_multiple_of(ALIGN);
        self.bytes_mut(at, bytes).fill(0);
        self.left += bytes;
    }

    /// Whether over half of the arena is blocks left behind.
    pub(crate) fn sparse(&self) -> bool {
        self.left * 2 > self.used
    }

    /// How many bytes the blocks take.
    #[cfg(test)]
    pub(crate) fn used(&self) -> usize {
        self.used
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_starts_on_the_boundary_and_moves_whole_when_the_pad_changes() {
        let mut arena = Arena::default();
        let (a, b) = (arena.take(24), arena.take(8));
        assert_eq!((a, b, arena.used()), (0, 32, 48));
        arena.bytes_mut(a, 24).copy_from_slice(&[7; 24]);
        arena.bytes_mut(b, 8).copy_from_slice(&[9; 8]);
        assert_eq!(arena.bytes(0, 1).as_ptr().align_offset(ALIGN), 0);
        // Every pad a buffer could ask for, there and back: the same bytes at the same
        // places, and zeros wherever nothing is kept.
        for pad in (0..ALIGN).chain((0..ALIGN).rev()) {
            arena.settle(pad);
            assert_eq!(arena.bytes(a, 24), [7; 24]);
            assert_eq!(arena.bytes(24, 8), [0; 8]);
            assert_eq!(arena.bytes(b, 8), [9; 8]);
            assert!(arena.bytes[..pad].iter().chain(&arena.bytes[pad + 48..]).all(|byte| *byte == 0));
        }
        let pad = arena.bytes.as_ptr().align_offset(ALIGN);
        arena.settle(pad);
        arena.leave(a, 24);
        assert_eq!(arena.bytes(a, 32), [0; 32]);
        assert!(arena.sparse());
        let copy = arena.clone();
        assert_eq!(copy.bytes(0, 48), arena.bytes(0, 48));
        assert_eq!(copy.bytes(0, 1).as_ptr().align_offset(ALIGN), 0);
    }

    #[test]
    fn a_head_is_below_the_blocks_moves_none_of_them_and_is_not_copied() {
        let mut arena = Arena::default();
        let a = arena.take(24);
        arena.bytes_mut(a, 24).copy_from_slice(&[7; 24]);
        arena.head(100);
        assert!(arena.first() >= 100 && arena.first() % ALIGN == 0);
        assert_eq!(arena.memory().as_ptr().align_offset(ALIGN), 0);
        assert_eq!(arena.memory().len(), arena.first() + 32);
        assert_eq!(&arena.memory()[arena.first()..][..24], [7; 24]);
        let first = arena.first();
        arena.memory_mut()[..first].fill(0xEE);
        arena.mark(7);
        // A smaller head asked for changes nothing; more blocks keep the head and the rows.
        arena.head(50);
        let b = arena.take(4096);
        assert_eq!(
            (arena.first(), arena.bytes(a, 24), arena.bytes(b, 8)),
            (first, &[7; 24][..], &[0; 8][..])
        );
        assert!(arena.memory()[..first].iter().all(|byte| *byte == 0xEE));
        // A copy has the blocks and no head; packing keeps the head's size.
        let copy = arena.clone();
        assert_eq!((copy.first(), copy.bytes(a, 24), copy.marked()), (0, &[7; 24][..], 0));
        assert_eq!((arena.emptied().first(), arena.emptied().marked(), arena.marked()), (first, 0, 7));
        arena.head(2 * first);
        assert_eq!(arena.marked(), 0);
        arena.hold(true);
        assert!(std::panic::catch_unwind(move || arena.take(1 << 20)).is_err());
    }
}
