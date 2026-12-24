//! Pipelines built beside the caller. A graph asks for every pipeline it can draw with
//! before its first frame, a hundred and more for a 3D game, and the system's compiler
//! takes about a tenth of a second for each it has not seen: 17 s for Night City on a
//! first start, on the thread that also answers the door. The compiler does many at
//! once when asked from many threads, so each pipeline is a job: it has its number at
//! once, a few threads build what was asked, and whoever needs them (the first pass
//! drawn) waits for the rest, building too.
//!
//! On the web there are no threads, and the compiler's wait is the page's: 10 s of a
//! frozen tab for a 3D game, most of it for pipelines its first frames never draw with.
//! So a pipeline asked for is kept as its job, and built when a pass first draws with it,
//! one or more a frame, within a share of the frame's time ([`Later::get`]); a frame that
//! draws with one not built yet leaves out what it draws and is not shown
//! ([`Later::end_frame`]), so the canvas keeps the last picture and the first picture is
//! the first frame whose pipelines are all built. Nothing of the game is changed by any
//! of it.
//!
//! The rest are not built ahead, as the browser's WebGPU builds them (`browser_later.h`):
//! WebGL2 links a program on the page's thread, a tenth of a second for a lit one on a
//! first visit, and two hundred of them built after the first picture, one a frame, were
//! seconds of a game at a few frames a second. One a frame first draws with is built then,
//! and that frame keeps the last picture.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A pipeline for targets and, in a window, the same for the window's format.
pub(super) type Pair = (wgpu::RenderPipeline, Option<wgpu::RenderPipeline>);
/// What builds one, on whichever thread takes it.
#[cfg(not(target_family = "wasm"))]
pub(super) type Job = Box<dyn FnOnce() -> Pair + Send>;
#[cfg(target_family = "wasm")]
pub(super) type Job = Box<dyn FnOnce() -> Pair>;
/// What builds a pipeline for one format: a job calls it for a target and for the window.
#[cfg(not(target_family = "wasm"))]
pub(super) type Make = Box<dyn Fn(wgpu::TextureFormat) -> wgpu::RenderPipeline + Send>;
#[cfg(target_family = "wasm")]
pub(super) type Make = Box<dyn Fn(wgpu::TextureFormat) -> wgpu::RenderPipeline>;

/// The most threads building at once, beside the caller.
#[cfg(not(target_family = "wasm"))]
const MOST: usize = 4;

#[derive(Default)]
struct Queue {
    /// Asked for and not begun, with the number each was given.
    waiting: VecDeque<(usize, Job)>,
    /// Built and not yet taken by the device.
    made: Vec<(usize, Pair)>,
    /// How many threads are alive. None on the web, which builds on the caller's.
    #[cfg(not(target_family = "wasm"))]
    threads: usize,
    /// How many jobs are being built now.
    building: usize,
    /// A job ended without its pipeline (the device's refusal is a panic of its thread).
    #[cfg(not(target_family = "wasm"))]
    lost: bool,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    /// Told whenever a job ends.
    #[cfg(not(target_family = "wasm"))]
    ended: std::sync::Condvar,
}
impl Shared {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Builds the next job waiting, if one is. Returns whether there was one.
    #[cfg(not(target_family = "wasm"))]
    fn build_one(&self) -> bool {
        let Some((at, job)) = ({
            let mut queue = self.queue();
            let next = queue.waiting.pop_front();
            queue.building += usize::from(next.is_some());
            next
        }) else {
            return false;
        };
        // Counted as ended whether it returns or its thread unwinds.
        struct Ends<'a>(&'a Shared, Option<(usize, Pair)>);
        impl Drop for Ends<'_> {
            fn drop(&mut self) {
                let mut queue = self.0.queue();
                queue.building -= 1;
                match self.1.take() {
                    Some(made) => queue.made.push(made),
                    None => queue.lost = true,
                }
                self.0.ended.notify_all();
            }
        }
        let mut ends = Ends(self, None);
        ends.1 = Some((at, job()));
        true
    }
}

/// The device's pipelines by their numbers, and those still being built.
#[derive(Default)]
pub(super) struct Later {
    pipelines: Vec<Option<Pair>>,
    shared: Arc<Shared>,
    /// Whether any asked for is not in `pipelines` yet.
    owed: bool,
    /// On the web: what builds each pipeline not built yet, and the frame being drawn.
    #[cfg(target_family = "wasm")]
    web: Web,
}

/// The share of a frame's time the web builds pipelines a frame draws with in, beyond the
/// first, which is always built, counted from the frame's start.
#[cfg(target_family = "wasm")]
const NEEDED: std::time::Duration = std::time::Duration::from_millis(12);

#[cfg(target_family = "wasm")]
#[derive(Default)]
struct Web {
    jobs: Vec<Option<Job>>,
    /// When the frame began, and how many it built.
    began: Option<std::time::Instant>,
    built: usize,
    /// Whether the frame drew with a pipeline not built.
    missing: bool,
}
impl std::fmt::Debug for Later {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Later").field("pipelines", &self.pipelines.len()).field("owed", &self.owed).finish()
    }
}

impl Later {
    /// Gives `job`'s pipeline its number, and has it built: by a thread beside the caller,
    /// or now where there are none.
    pub(super) fn ask(&mut self, job: Job) -> u32 {
        let at = self.pipelines.len();
        #[cfg(target_family = "wasm")]
        {
            self.pipelines.push(None);
            self.web.jobs.push(Some(job));
        }
        #[cfg(not(target_family = "wasm"))]
        {
            self.pipelines.push(None);
            self.owed = true;
            let mut queue = self.shared.queue();
            queue.waiting.push_back((at, job));
            static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
            let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, usize::from));
            if queue.threads < MOST.min(cores.saturating_sub(1)) {
                let shared = Arc::clone(&self.shared);
                // A thread ends when nothing waits: a game that is playing has none.
                let work = move || loop {
                    if !shared.build_one() {
                        let mut queue = shared.queue();
                        if queue.waiting.is_empty() {
                            queue.threads -= 1;
                            return;
                        }
                    }
                };
                // One that cannot be started leaves its jobs to the others and the caller.
                if std::thread::Builder::new().name("frost pipelines".into()).spawn(work).is_ok() {
                    queue.threads += 1;
                }
            }
        }
        at as u32
    }

    /// How many pipelines are built, and how many were asked for.
    pub(super) fn ready(&mut self) -> (usize, usize) {
        self.take();
        (self.pipelines.iter().flatten().count(), self.pipelines.len())
    }

    /// Takes what the threads have built.
    fn take(&mut self) {
        if self.owed {
            let mut queue = self.shared.queue();
            for (at, pair) in queue.made.drain(..) {
                self.pipelines[at] = Some(pair);
            }
            self.owed = !queue.waiting.is_empty() || queue.building > 0;
        }
    }

    /// Waits until every pipeline asked for is built, building those not begun. Not on the
    /// web, whose frames build what they draw with ([`Later::get`]).
    #[cfg(not(target_family = "wasm"))]
    pub(super) fn settle(&mut self) {
        if !self.owed {
            return;
        }
        while self.shared.build_one() {}
        let mut queue = self.shared.queue();
        while queue.building > 0 {
            queue = self.shared.ended.wait(queue).unwrap_or_else(PoisonError::into_inner);
        }
        assert!(!queue.lost, "a pipeline could not be built: what the device said of it is above");
        drop(queue);
        self.take();
    }

    /// Pipeline `at`, built: [`Later::settle`] comes before the first of a pass. On the web
    /// it is built now if the frame has time for it (any time, out of a frame shown in the
    /// canvas), else the frame is not shown and None is returned.
    pub(super) fn get(&mut self, at: u32) -> Option<&Pair> {
        let at = at as usize;
        #[cfg(target_family = "wasm")]
        if self.pipelines[at].is_none() {
            let web = &mut self.web;
            let time = web.built == 0 || web.began.is_none_or(|began| began.elapsed() < NEEDED);
            match web.jobs[at].take_if(|_| time) {
                Some(job) => {
                    self.pipelines[at] = Some(job());
                    web.built += 1;
                }
                None => web.missing = true,
            }
        }
        #[cfg(not(target_family = "wasm"))]
        assert!(self.pipelines[at].is_some(), "settled before a pass draws");
        self.pipelines[at].as_ref()
    }

    /// Begins a frame on the web: its clock for building.
    #[cfg(target_family = "wasm")]
    pub(super) fn begin_frame(&mut self) {
        self.web.began = Some(std::time::Instant::now());
        self.web.built = 0;
        self.web.missing = false;
    }

    /// Ends a frame on the web: whether it drew with every pipeline it needed and is shown.
    /// Out of a frame shown in the canvas (a picture drawn to be read) all are built at once.
    #[cfg(target_family = "wasm")]
    pub(super) fn end_frame(&mut self) -> bool {
        self.web.began = None;
        !self.web.missing
    }
}

/// A frame into the window on the web, begun and ended (`surface.rs`): see [`Later::end_frame`].
#[cfg(target_family = "wasm")]
impl super::Wgpu {
    /// Begins a frame into the window: its clock for building, now.
    pub(crate) fn begin_frame(&mut self) -> std::time::Instant {
        self.pipelines.begin_frame();
        std::time::Instant::now()
    }

    /// Ends it: whether it is shown.
    pub(crate) fn end_frame(&mut self) -> bool {
        self.pipelines.end_frame()
    }
}
