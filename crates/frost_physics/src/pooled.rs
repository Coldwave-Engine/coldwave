//! How many threads a step's work is shared among (`frost_platform::workers`): as many as
//! its work fills, by an estimate of it from the step before (its awake bodies and the
//! contacts between them), up to the threads the simulation was given. A small step runs
//! on its own thread, as waking the pool would cost it more than workers save. The choice
//! changes how long a step takes, never what it comes to: Box2D and Jolt come to the same
//! bits whichever thread runs which part, on any number of threads.

/// How much work, in awake bodies and their contacts, fills one more thread of a 2D step.
/// Measured (`examples/workers2d.rs`, M4 Max, 11 Dec): the pile of 400 crates comes to at
/// most 1,515 as it falls and gains nothing on more threads, so it keeps to one; 1,600 come
/// to about 7,400 and gain most on 2 to 4 threads (and lose on 8), so they take 2; 6,400
/// come to about 36,800 and gain to 8.
#[cfg(feature = "workers")]
pub(crate) const PER_2D: usize = 2500;

/// The same for a 3D step and Jolt's jobs (`examples/workers.rs`, the same machine): a bowl
/// of 200 boxes comes to at most about 400 and gains nothing, so it keeps to one thread; the
/// pit of 250 comes to about 550 and gains most on 2; a bowl of 400 to about 800, best on 3
/// to 4; a bowl of 800 to about 1,800, still gaining at 8.
#[cfg(feature = "3d")]
pub(crate) const PER_3D: usize = 220;

#[cfg(feature = "workers")]
thread_local! {
    /// Whether the step this thread is in runs Box2D's parts as they are handed over.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    pub(crate) static HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// How many threads a simulation's steps use: as many as their work fills, one more for
/// each `per` units of it, at most those it was given.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Split {
    given: usize,
    now: usize,
}

impl Split {
    /// For a simulation given `given` threads, the stepping one among them.
    pub(crate) fn new(given: usize) -> Self {
        Self { given: given.max(1), now: 1 }
    }

    /// The threads the next step of `work` units uses: `work / per` of them, at least one.
    /// It moves by a thread only once the work is a quarter of a thread past the line, so
    /// a step whose work hovers at one does not take turns between two.
    pub(crate) fn next(&mut self, work: usize, per: usize) -> usize {
        let fills = |work: usize| (work / per).clamp(1, self.given);
        let (up, down) = (fills(work.saturating_sub(per / 4)), fills(work + per / 4));
        self.now = if up > self.now { up } else { down.min(self.now) };
        self.now
    }
}

/// The pool held awake for a step on `threads` threads (the stepping one among them), or
/// `None` for a step that runs on its own.
pub(crate) fn hold(threads: usize) -> Option<frost_platform::workers::Awake> {
    (threads > 1).then(|| frost_platform::workers::awake(threads - 1))
}

#[cfg(test)]
mod tests {
    use super::Split;

    #[test]
    fn the_threads_follow_the_work_and_do_not_take_turns_at_a_line() {
        let mut split = Split::new(8);
        assert_eq!(split.next(0, 100), 1, "no work, one thread");
        assert_eq!(split.next(199, 100), 1, "short of two threads' work");
        assert_eq!(split.next(225, 100), 2, "a quarter past the line of two");
        // Back and forth across the line of three: no turn while within a quarter of it.
        for work in [290, 310, 290, 320, 280] {
            assert_eq!(split.next(work, 100), 2, "{work}");
        }
        assert_eq!(split.next(330, 100), 3);
        assert_eq!(split.next(280, 100), 3, "within a quarter below the line of three");
        assert_eq!(split.next(270, 100), 2, "a quarter below it");
        assert_eq!(split.next(10_000, 100), 8, "at most the threads given");
        assert_eq!(split.next(0, 100), 1, "and down again when the work goes");
    }
}
