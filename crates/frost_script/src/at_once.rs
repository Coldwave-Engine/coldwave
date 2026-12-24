//! Work that falls into parts nothing shares, done on every core at once: a game's scripts
//! read and folded, its functions' C written again, its units compiled.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

/// `work` of each of `parts`, as many at once as the machine has cores, in the parts' order.
/// The threads live for the call. One part, or one core, is done where it was asked.
pub(crate) fn at_once<T: Send, R: Send>(parts: Vec<T>, work: impl Fn(T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get).min(parts.len());
    if cores < 2 {
        return parts.into_iter().map(work).collect();
    }
    let parts: Vec<Mutex<Option<T>>> = parts.into_iter().map(|part| Mutex::new(Some(part))).collect();
    let next = AtomicUsize::new(0);
    let share = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(part) = parts.get(at) else { return done };
            let taken = part.lock().unwrap_or_else(PoisonError::into_inner).take();
            done.extend(taken.map(|part| (at, work(part))));
        }
    };
    let mut done = std::thread::scope(|scope| {
        let others: Vec<_> = (1..cores).map(|_| scope.spawn(share)).collect();
        let mut done = share();
        for other in others {
            match other.join() {
                Ok(more) => done.extend(more),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        done
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, done)| done).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_part_is_done_once_and_answered_in_its_place() {
        for count in [0, 1, 2, 500] {
            let parts: Vec<String> = (0..count).map(|at: usize| at.to_string()).collect();
            let done = super::at_once(parts, |part| part.parse::<usize>().unwrap() * 2);
            assert_eq!(done, (0..count).map(|at| at * 2).collect::<Vec<_>>());
        }
    }
}
