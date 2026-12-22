//! The threads a step's work is shared among: one pool for the whole program, made as the
//! first work that wants threads asks for them, and shared by everyone who hands work to
//! it (the 2D physics' parts of a step, a compiled script's chunks of rows).
//!
//! Work handed over is queued and taken in the order it came. Whoever waits for work it
//! handed over runs queued work itself meanwhile, so everything handed over is done even
//! when no thread of the pool is free, or when the system makes none: a web build has no
//! threads, and there the waiting thread runs it all.
//!
//! Work nobody waits for (a picture's level decoded for a later frame) is handed over
//! [`behind`] all other and asked about with [`Handed::done`], which never waits: a frame
//! looks, and takes what is done. It may take many times a step's own work, so it never
//! stands in a step's way: a thread takes it only when nothing else is queued, at most half
//! the pool's threads have it at once, and whoever waits for other work never runs it. Once
//! somebody does wait for it (a picture a tool takes) every thread may take it. Where there
//! are no threads it runs when its `finish` is called, which is then the frame's own turn.
//!
//! A step that hands work over holds the pool [`awake`] while it does: its threads are woken
//! once as the step begins and look for work without parking until no step holds them, so
//! a step pays one wake and not one for each piece of work (a parked thread takes tens of
//! microseconds to wake, more than a piece of a small step is worth). Between steps they
//! park, and spend nothing.

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// One piece of work handed over, and whether it has run.
struct Job {
    work: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    done: AtomicBool,
    /// What a thread that waits for it parks on, outside a step held [`awake`].
    parked: Mutex<()>,
    finished: Condvar,
}

impl Job {
    /// Runs the work, once: whoever takes it second finds nothing to do.
    fn run(&self) {
        let work = self.work.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(work) = work {
            work();
            self.done.store(true, Ordering::Release);
            let _parked = self.parked.lock().unwrap_or_else(PoisonError::into_inner);
            self.finished.notify_all();
        }
    }
}

/// How many steps hold the pool [`awake`] now.
static AWAKE: AtomicUsize = AtomicUsize::new(0);

/// The most threads of the pool any step that holds it awake asked for: those of a higher
/// number stay parked, so a pool another user grew does not spin for a step that wants few.
static WANTED: AtomicUsize = AtomicUsize::new(0);

/// How many times the pool was held awake from none: a thread parked in one stretch is
/// woken for the next.
static STRETCH: AtomicUsize = AtomicUsize::new(0);

/// How many of the pool's threads are parked: work handed over wakes one only then.
static PARKED: AtomicUsize = AtomicUsize::new(0);

/// How many pieces of work are queued: what a thread that does not park reads, so that it
/// takes the queue's lock only when there is something to take.
static QUEUED: AtomicUsize = AtomicUsize::new(0);

/// How long a thread looks for work without parking in a step held [`awake`]: longer than
/// the gap between one part of a step and the next, short enough that a machine running
/// more threads than it has cores loses little to it.
const LOOK: Duration = Duration::from_micros(50);

/// The pool held awake by one step, from [`awake`] until this is dropped.
#[must_use = "the pool stays awake only while this is held"]
pub struct Awake(());

/// Holds `threads` of the pool awake for a step that is about to hand it work: they are
/// woken now, once, and look for work without parking (`LOOK` at a time) until no step
/// holds them; the pool's other threads stay parked. Hold it only while the step hands
/// work over.
pub fn awake(threads: usize) -> Awake {
    WANTED.fetch_max(threads, Ordering::SeqCst);
    if AWAKE.fetch_add(1, Ordering::SeqCst) == 0 {
        STRETCH.fetch_add(1, Ordering::SeqCst);
        // Under the queue's lock, so that no thread is between looking and parking.
        let _queue = POOL.queue.lock().unwrap_or_else(PoisonError::into_inner);
        POOL.waiting.notify_all();
    }
    Awake(())
}

impl Drop for Awake {
    fn drop(&mut self) {
        if AWAKE.fetch_sub(1, Ordering::SeqCst) == 1 {
            WANTED.store(0, Ordering::SeqCst);
        }
    }
}

/// Whether the pool's thread `number` is held awake.
fn held(number: usize) -> bool {
    AWAKE.load(Ordering::SeqCst) > 0 && number <= WANTED.load(Ordering::SeqCst)
}

/// The work queued: what somebody waits for, and what is done [`behind`] it, each taken in
/// the order it came; and how many threads have work of the second kind now, and how many
/// wait for some.
struct Queue {
    first: VecDeque<Arc<Job>>,
    behind: VecDeque<Arc<Job>>,
    running: usize,
    waited: usize,
}

impl Queue {
    /// Whether a thread of a pool of `threads` may take work from behind now.
    fn lets(&self, threads: usize) -> bool {
        !self.behind.is_empty() && (self.waited > 0 || self.running < threads.div_ceil(2))
    }
}

/// The program's threads and their work.
struct Pool {
    queue: Mutex<Queue>,
    waiting: Condvar,
    threads: Mutex<usize>,
    /// How many threads there are: `threads`, read with no lock.
    count: AtomicUsize,
}

static POOL: Pool = Pool {
    queue: Mutex::new(Queue { first: VecDeque::new(), behind: VecDeque::new(), running: 0, waited: 0 }),
    waiting: Condvar::new(),
    threads: Mutex::new(0),
    count: AtomicUsize::new(0),
};

impl Pool {
    /// The next work for the pool's thread `number`, waiting for some: looking without
    /// parking for a while in a step that holds it [`awake`], parked otherwise. With it,
    /// whether it is work from [`behind`]: [`Pool::ended`] is told when it has run.
    fn take(&self, number: usize) -> (Arc<Job>, bool) {
        let mut looking: Option<Instant> = None;
        loop {
            if QUEUED.load(Ordering::Acquire) > 0 {
                if let Some(job) = self.try_take() {
                    return (job, false);
                }
            }
            let since = *looking.get_or_insert_with(Instant::now);
            if held(number) && since.elapsed() < LOOK {
                std::hint::spin_loop();
                continue;
            }
            // Parked until work is handed over, or until the next stretch the pool is held
            // awake in (not this one, which it has looked through).
            let stretch = STRETCH.load(Ordering::SeqCst).wrapping_sub(usize::from(!held(number)));
            let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
            let threads = self.count.load(Ordering::Relaxed);
            PARKED.fetch_add(1, Ordering::SeqCst);
            while queue.first.is_empty()
                && !queue.lets(threads)
                && !(held(number) && STRETCH.load(Ordering::SeqCst) != stretch)
            {
                queue = self.waiting.wait(queue).unwrap_or_else(PoisonError::into_inner);
            }
            PARKED.fetch_sub(1, Ordering::SeqCst);
            if queue.first.is_empty() && queue.lets(threads) {
                if let Some(job) = queue.behind.pop_front() {
                    queue.running += 1;
                    return (job, true);
                }
            }
            looking = None;
        }
    }

    fn try_take(&self) -> Option<Arc<Job>> {
        let job = self.queue.lock().unwrap_or_else(PoisonError::into_inner).first.pop_front();
        if job.is_some() {
            QUEUED.fetch_sub(1, Ordering::AcqRel);
        }
        job
    }

    /// Work from [`behind`] has run.
    fn ended(&self) {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner).running -= 1;
    }
}

thread_local! {
    /// This thread's number in the pool, from 1; 0 on a thread the pool did not make.
    // Already `const { }`: clippy 1.99 flags it on the Android target all the same.
    #[allow(clippy::missing_const_for_thread_local)]
    static NUMBER: Cell<usize> = const { Cell::new(0) };
}

/// The number of the pool's thread this is called on, from 1 in the order the pool made
/// them; 0 on any other thread. Work that keeps something for each thread that runs it
/// (the 3D physics' contacts) keeps it under this number, which no two threads share.
pub fn number() -> usize {
    NUMBER.with(Cell::get)
}

/// Makes sure the pool has `count` threads. A system that will not make a thread (a web
/// build has none) leaves the work to whoever waits for it.
pub fn grow(count: usize) {
    // A web player has threads only when built with WebAssembly's atomics (the threaded
    // player a cross-origin isolated page loads); the plain one has none.
    if cfg!(all(target_os = "emscripten", not(target_feature = "atomics"))) {
        return;
    }
    let mut threads = POOL.threads.lock().unwrap_or_else(PoisonError::into_inner);
    while *threads < count {
        let number = *threads + 1;
        let made = std::thread::Builder::new().name(format!("worker {number}")).spawn(move || {
            NUMBER.with(|cell| cell.set(number));
            loop {
                let (job, behind) = POOL.take(number);
                job.run();
                if behind {
                    POOL.ended();
                }
            }
        });
        if made.is_err() {
            return;
        }
        *threads += 1;
        POOL.count.store(*threads, Ordering::Relaxed);
    }
}

/// Work handed to the pool, which [`Handed::finish`] waits for.
#[must_use = "work handed over is waited for with `finish`"]
pub struct Handed {
    job: Arc<Job>,
    behind: bool,
}

/// Work that has not run yet.
fn job(work: Box<dyn FnOnce() + Send>) -> Arc<Job> {
    Arc::new(Job {
        work: Mutex::new(Some(work)),
        done: AtomicBool::new(false),
        parked: Mutex::new(()),
        finished: Condvar::new(),
    })
}

/// Queues `work` for the pool's threads behind all that is waited for: long work for a later
/// frame, which no step waits for and none runs (see the top of this file).
pub fn behind(work: Box<dyn FnOnce() + Send>) -> Handed {
    let job = job(work);
    POOL.queue.lock().unwrap_or_else(PoisonError::into_inner).behind.push_back(Arc::clone(&job));
    if PARKED.load(Ordering::SeqCst) > 0 {
        POOL.waiting.notify_one();
    }
    Handed { job, behind: true }
}

/// Queues `work` for the pool's threads.
pub fn hand(work: Box<dyn FnOnce() + Send>) -> Handed {
    let job = job(work);
    POOL.queue.lock().unwrap_or_else(PoisonError::into_inner).first.push_back(Arc::clone(&job));
    QUEUED.fetch_add(1, Ordering::AcqRel);
    // A thread that looks for work takes it: one is woken only when some are parked.
    if PARKED.load(Ordering::SeqCst) > 0 {
        POOL.waiting.notify_one();
    }
    Handed { job, behind: false }
}

impl Handed {
    /// Whether the work has run, without waiting for it and without running anything: what
    /// a frame asks of work it handed over for a later one.
    pub fn done(&self) -> bool {
        self.job.done.load(Ordering::Acquire)
    }

    /// Waits until the work has run. Meanwhile this thread runs queued work itself, its own
    /// among it, so the wait ends whether or not a thread of the pool is free. Of work
    /// [`behind`] it runs its own alone, and until it is done every thread may take some.
    pub fn finish(self) {
        let job = self.job;
        if self.behind {
            if job.done.load(Ordering::Acquire) {
                return;
            }
            let waited = |more: bool| {
                let mut queue = POOL.queue.lock().unwrap_or_else(PoisonError::into_inner);
                queue.waited = if more { queue.waited + 1 } else { queue.waited - 1 };
            };
            waited(true);
            POOL.waiting.notify_all();
            job.run();
            let mut parked = job.parked.lock().unwrap_or_else(PoisonError::into_inner);
            while !job.done.load(Ordering::Acquire) {
                parked = job.finished.wait(parked).unwrap_or_else(PoisonError::into_inner);
            }
            drop(parked);
            waited(false);
            return;
        }
        let mut looking: Option<Instant> = None;
        loop {
            if job.done.load(Ordering::Acquire) {
                return;
            }
            match POOL.try_take() {
                Some(other) => {
                    other.run();
                    looking = None;
                }
                // In a step held awake, the thread that has it is about to end it.
                None if AWAKE.load(Ordering::SeqCst) > 0
                    && looking.get_or_insert_with(Instant::now).elapsed() < LOOK =>
                {
                    std::hint::spin_loop()
                }
                None => {
                    let parked = job.parked.lock().unwrap_or_else(PoisonError::into_inner);
                    if !job.done.load(Ordering::Acquire) {
                        drop(job.finished.wait(parked).unwrap_or_else(PoisonError::into_inner));
                    }
                }
            }
        }
    }
}

/// Runs `work(worker, k)` once for each `k` of `0..count`, on this thread and at most
/// `threads - 1` of the pool's, and returns when every one has run. Which thread runs which
/// `k` is free, so each must do the same whichever runs it; everything they did is seen by
/// this thread once this returns. `worker` is below `threads` and no two run at once with
/// the same one (0 is this thread's): a place of each worker's own may be added to with no
/// lock.
pub fn each(threads: usize, count: u32, work: Arc<dyn Fn(u32, u32) + Send + Sync>) {
    let next = Arc::new(AtomicU32::new(0));
    let taking = move |worker: u32| loop {
        let at = next.fetch_add(1, Ordering::Relaxed);
        if at >= count {
            return;
        }
        work(worker, at);
    };
    let helpers = threads.min(count as usize).saturating_sub(1);
    grow(helpers);
    let _awake = (helpers > 0).then(|| awake(helpers));
    let handed: Vec<Handed> = (1..=helpers as u32)
        .map(|worker| {
            let taking = taking.clone();
            hand(Box::new(move || taking(worker)))
        })
        .collect();
    taking(0);
    for handed in handed {
        handed.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    #[test]
    fn each_runs_every_one_once_on_any_number_of_threads() {
        for threads in [1, 2, 4, 8] {
            for count in [0, 1, 7, 100] {
                let runs: Arc<Vec<AtomicU64>> = Arc::new((0..count).map(|_| AtomicU64::new(0)).collect());
                let seen = Arc::clone(&runs);
                each(
                    threads,
                    count,
                    Arc::new(move |worker, at| {
                        assert!((worker as usize) < threads);
                        seen[at as usize].fetch_add(1, Ordering::Relaxed);
                    }),
                );
                assert!(
                    runs.iter().all(|run| run.load(Ordering::Relaxed) == 1),
                    "{threads} threads, {count}"
                );
            }
        }
    }

    #[test]
    fn each_thread_of_the_pool_has_a_number_of_its_own() {
        grow(4);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let numbers = Arc::clone(&seen);
        each(
            4,
            64,
            Arc::new(move |_, _| numbers.lock().unwrap_or_else(PoisonError::into_inner).push(number())),
        );
        assert_eq!(number(), 0, "a thread the pool did not make");
        let seen = seen.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(seen
            .iter()
            .all(|&number| number == 0 || (1..=*POOL.threads.lock().unwrap()).contains(&number)));
    }

    #[test]
    fn who_waits_for_a_step_s_work_never_runs_what_is_behind_it() {
        // More of it than the pool has threads for, each held until the step's is done.
        let (release, held) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        let here = std::thread::current().id();
        let later: Vec<Handed> = (0..64)
            .map(|_| {
                let (release, held) = (Arc::clone(&release), Arc::clone(&held));
                behind(Box::new(move || {
                    if !release.load(Ordering::SeqCst) {
                        assert_ne!(std::thread::current().id(), here, "run by who waits for other work");
                    }
                    let started = Instant::now();
                    while !release.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(20) {
                        std::thread::yield_now();
                    }
                    held.fetch_add(1, Ordering::SeqCst);
                }))
            })
            .collect();
        for _ in 0..50 {
            hand(Box::new(|| {})).finish();
        }
        assert_eq!(held.load(Ordering::SeqCst), 0, "a step waited for none of it");
        release.store(true, Ordering::SeqCst);
        for handed in later {
            handed.finish();
        }
        assert_eq!(held.load(Ordering::SeqCst), 64, "and every one runs once it is waited for");
    }

    #[test]
    fn work_nobody_waits_for_is_done_by_the_pool_and_seen_by_a_poll() {
        grow(2);
        let handed = behind(Box::new(|| {}));
        let started = Instant::now();
        while !handed.done() {
            assert!(started.elapsed() < Duration::from_secs(30), "the pool never ran it");
            std::thread::yield_now();
        }
        handed.finish();
    }

    #[test]
    fn work_handed_over_is_done_when_its_finish_returns() {
        let done = Arc::new(AtomicU64::new(0));
        let handed: Vec<Handed> = (0..16)
            .map(|_| {
                let done = Arc::clone(&done);
                hand(Box::new(move || {
                    done.fetch_add(1, Ordering::Relaxed);
                }))
            })
            .collect();
        for handed in handed {
            handed.finish();
        }
        assert_eq!(done.load(Ordering::Relaxed), 16);
    }
}
