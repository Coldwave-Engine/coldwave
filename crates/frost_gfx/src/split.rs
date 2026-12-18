//! One pass over many things, split among threads: the renderer's and the device's one way
//! of using more than a core. Each part is a range of its own that no other reads while it
//! is written, and what is put together after is put together in the order of the ranges,
//! so the bytes are the same for any number of workers, one included.
//!
//! The threads live for the call (`std::thread::scope`): that is what lets a part borrow
//! the world and the renderer with no `unsafe`. Starting three and joining them takes about
//! 45 µs on an Apple M4 Max, so a pass is split only where it is worth many times that:
//! each caller says how many things make it so, and a small game never starts a thread. On
//! the web there are none, and everything is one part on the caller.

/// The most parts a pass is split in, the caller's own among them.
#[cfg(not(target_family = "wasm"))]
const MOST: usize = 4;

/// How many parts `count` things are split in, when fewer than `least` a part are not
/// worth a thread.
pub fn parts(count: usize, least: usize) -> usize {
    #[cfg(target_family = "wasm")]
    {
        let _ = (count, least);
        1
    }
    #[cfg(not(target_family = "wasm"))]
    {
        static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from));
        (count / least.max(1)).clamp(1, cores.min(MOST))
    }
}

/// How many things each part but the last has, of `count` in `parts`: what `chunks` and
/// `chunks_mut` are given. Never 0.
pub fn size(count: usize, parts: usize) -> usize {
    count.div_ceil(parts.max(1)).max(1)
}

/// Does `work` on each of `parts`, all at once: the first on the caller, each other on a
/// thread of its own (or on the caller after it, where none can be started). Returns when
/// every one is done. One part starts no thread.
pub fn each<P: Send>(parts: impl IntoIterator<Item = P>, work: impl Fn(P) + Sync) {
    let mut parts = parts.into_iter();
    let Some(first) = parts.next() else { return };
    #[cfg(target_family = "wasm")]
    {
        work(first);
        parts.for_each(work);
    }
    #[cfg(not(target_family = "wasm"))]
    {
        let Some(second) = parts.next() else { return work(first) };
        let work = &work;
        std::thread::scope(|scope| {
            for part in std::iter::once(second).chain(parts) {
                // A part is in a slot both sides can take it from: a thread that cannot be
                // started leaves it there.
                let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(part)));
                let theirs = std::sync::Arc::clone(&slot);
                let take = |slot: &std::sync::Mutex<Option<P>>| {
                    slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
                };
                let thread = std::thread::Builder::new().name("frost draw".to_owned());
                let started = thread.spawn_scoped(scope, move || take(&theirs).into_iter().for_each(work));
                if started.is_err() {
                    take(&slot).into_iter().for_each(work);
                }
            }
            work(first);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_done_once_and_the_result_is_the_same_for_any_number_of_them() {
        let source: Vec<u64> = (0..10_000).collect();
        let expected: Vec<u64> = source.iter().map(|n| n * n + 1).collect();
        for count in [1, 2, 3, 4, 7, 16] {
            let size = size(source.len(), count);
            let mut out = vec![0; source.len()];
            each(source.chunks(size).zip(out.chunks_mut(size)), |(from, to)| {
                for (from, to) in from.iter().zip(to) {
                    *to += from * from + 1;
                }
            });
            assert_eq!(out, expected, "{count} parts");
        }
        each(Vec::<u8>::new(), |_| panic!("no part, no work"));
    }

    #[test]
    fn a_small_pass_is_one_part_and_a_large_one_never_more_than_the_machine_has() {
        assert_eq!((parts(0, 100), parts(99, 100), parts(199, 100)), (1, 1, 1));
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        assert!(parts(1 << 30, 1) <= cores);
        assert_eq!((size(0, 4), size(10, 4), size(10, 1)), (1, 3, 10));
    }
}
