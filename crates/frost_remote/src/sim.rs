//! Many worlds of one game at once: `frost sim` and the protocol's `sim.*`.
//!
//! A batch is N worlds of the game at `path`, each its own whole game (its world, its
//! scripts' interpreter, its physics), each from its own seed, all played on the
//! project's recording with no window, no sound device and no picture. World `i` starts
//! from seed `first + i`, where `first` is the project's seed unless one is given, so
//! world 0 of a batch is the game `frost run` plays, and world `i` is the game
//! `game.reset {seed: first + i}` makes: the same checksum after every step.
//!
//! # Where each world runs
//!
//! A game's scripts live in a Luau machine that may not leave the thread that made it,
//! so a world cannot be handed from thread to thread, and the program's pool of workers
//! (which hands any piece of work to any thread) cannot step one. The batch has lanes
//! instead: threads of its own, each of which loads a run of worlds next to each other
//! (lane `L` of `T` the worlds from `L * N / T` up to `(L + 1) * N / T`) and steps only
//! them, every world on one thread from its first step to its last. A lane steps each of
//! its worlds the steps asked, one world after another, and answers where they stand in
//! one message; the batch waits for every lane. Nothing is shared between worlds that
//! one of them writes, and nothing is locked while they step: the files are the disk's,
//! the cooked assets the cache's, and the rest each world's own, so a world's steps are
//! the same bits on any lane, at any number of lanes, and alone in `frost run`. A lane
//! measures nothing for the profiler unless asked ([`Plan::profile`]): its spans would
//! mix every world it steps.
//!
//! # What a world sums
//!
//! A world's checksum is a pass over its whole world, a third of a small game's step, so
//! a batch sums what [`Checksum`] says: every step (the run checksum `frost run` prints,
//! the proof a run is the same), every N steps, only the world as each stretch of steps
//! ends (the default), or nothing. What is summed changes no world; a learner that sums
//! nothing loses only the proof.
//!
//! # What the next issues add
//!
//! A world's start ([`Born`]) is its seed now; a recording of its own, a snapshot to
//! start from and a flag to start again (a masked reset) are more fields of it. A lane's
//! ask ([`Ask`]) is "step k". The learner's loop adds each world's actions and answers
//! its observations: those cross as flat arrays a lane owns, one row a world, which go to
//! the lane with its ask and come back with its answer (moved, not copied, and never one
//! message a world), and since a lane's worlds are next to each other, its rows are one
//! stretch of the batch's.

use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::catalogue::Args;
use crate::error::RemoteError;
use crate::game::Source;
use crate::project::RunSum;
use crate::session::Session;

/// The most worlds one batch holds.
pub const MOST_WORLDS: u32 = 1 << 16;

/// The most lanes one batch steps on.
pub const MOST_THREADS: usize = 256;

/// What each world of a batch sums of itself: see the top of this file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Checksum {
    /// The world after every step, folded into the run checksum `frost run` prints.
    Step,
    /// The world at step 0 and every N steps after, folded the same way.
    Every(u64),
    /// Only the world as each stretch of steps ends: no run checksum.
    #[default]
    End,
    /// Nothing.
    Off,
}

impl Checksum {
    /// Reads `step`, `end`, `off` or `every N` (N above 0).
    pub fn parse(text: &str) -> Option<Checksum> {
        match text.trim() {
            "step" => Some(Checksum::Step),
            "end" => Some(Checksum::End),
            "off" => Some(Checksum::Off),
            text => match text.strip_prefix("every")?.trim().parse() {
                Ok(0) | Err(_) => None,
                Ok(every) => Some(Checksum::Every(every)),
            },
        }
    }

    /// Whether the world after step `step` is folded into the run.
    fn folds(self, step: u64) -> bool {
        match self {
            Checksum::Step => true,
            Checksum::Every(every) => step.is_multiple_of(every),
            Checksum::End | Checksum::Off => false,
        }
    }
}

/// How a batch is made: see [`Batch::start`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// How many worlds.
    pub worlds: u32,
    /// World 0's seed; world `i`'s is this plus `i`. None: the project's seed.
    pub seed_from: Option<u64>,
    /// How many lanes: 0 for one a core of the machine. Never more than worlds.
    pub threads: usize,
    /// What each world sums of itself.
    pub checksum: Checksum,
    /// Whether the lanes measure their steps for the profiler (`frost_profile`).
    pub profile: bool,
}

/// Where one world of a batch stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    /// The seed its random source started from.
    pub seed: u64,
    /// How many steps it has run.
    pub step: u64,
    /// Its world checksum as the last stretch of steps ended (what `frost run` prints as
    /// `world checksum`); None when the batch sums nothing.
    pub checksum: Option<u64>,
    /// The checksum of its whole run so far, as the batch's [`Checksum`] sums it: with
    /// [`Checksum::Step`], what `frost run` prints as `run checksum`. None when the batch
    /// folds no step.
    pub run: Option<u64>,
    /// Why its last step failed, with the code: it steps no more.
    pub error: Option<String>,
}

/// How one world starts: see the top of this file.
struct Born {
    seed: u64,
}

/// What a lane is asked: step each of its worlds this many steps.
struct Ask(u64);

/// A lane's answer: where each of its worlds stands, in order; or why one did not load.
type Answer = Result<Vec<World>, RemoteError>;

/// One lane: a thread that holds a run of worlds, from `first`.
struct Lane {
    first: usize,
    asks: Option<Sender<Ask>>,
    answers: Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

/// N worlds of one game: see the top of this file.
pub struct Batch {
    lanes: Vec<Lane>,
    worlds: Vec<World>,
    checksum: Checksum,
    /// How long the batch took to start, and how long stepping has taken.
    started: Duration,
    stepped: Duration,
}

impl Batch {
    /// Loads the worlds `plan` asks for of the game at `path`, world `i` from seed
    /// `seed_from + i`, spread over its lanes.
    ///
    /// Refused: a count of worlds or threads out of range, more worlds of a game with 2D
    /// physics than the program has room for, or a world that does not load (`E0484`); a
    /// game in C# (`E0485`); and every error loading the game raises.
    pub fn start(path: &Path, plan: &Plan) -> Result<Batch, RemoteError> {
        let worlds = plan.worlds;
        if !(1..=MOST_WORLDS).contains(&worlds) {
            return Err(refused(format!(
                "a batch has from 1 to {MOST_WORLDS} worlds, and {worlds} were asked for. Ask for fewer, or run another batch beside it."
            )));
        }
        if plan.threads > MOST_THREADS {
            return Err(refused(format!(
                "a batch steps on at most {MOST_THREADS} threads, and {} were asked for. Leave the number out to have one for each core.",
                plan.threads
            )));
        }
        let started = Instant::now();
        // Loaded once here: what does not load is said once, and anything cooked is in the
        // cache before the lanes look for it.
        let probe = Session::load(path)?;
        if let Some(script) = probe.scripts().iter().find(|script| script.ends_with(".cs")) {
            return Err(RemoteError::Sim {
                code: "E0485",
                problem: format!(
                    "the game's script {script} is C#, and many worlds at once are played only for a game in Luau: the .NET runtime is one for the program, with one context for the game's scripts, and a world needs a context of its own. Play its worlds one at a time with `frost run`, or write the game's scripts in Luau."
                ),
            });
        }
        #[cfg(feature = "physics")]
        if probe.uses_physics() && !probe.uses_3d_physics() {
            // Room for the served game and one more beside the batch.
            let most = frost_physics::MOST_WORLDS_2D.saturating_sub(2);
            if worlds as usize > most {
                return Err(refused(format!(
                    "the game has 2D physics, and one program holds at most {most} worlds of it beside the game it serves ({worlds} were asked for). Ask for fewer, or run more programs."
                )));
            }
        }
        let first = plan.seed_from.unwrap_or(probe.seed());
        drop(probe);
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let count = if plan.threads == 0 { cores } else { plan.threads }.min(worlds as usize);
        let mut lanes = Vec::with_capacity(count);
        for lane in 0..count {
            let (from, to) = (lane * worlds as usize / count, (lane + 1) * worlds as usize / count);
            let born: Vec<Born> = (from..to).map(|at| Born { seed: first.wrapping_add(at as u64) }).collect();
            let (asks, taken) = mpsc::channel();
            let (answer, answers) = mpsc::channel();
            let (project, checksum, profile) = (path.to_owned(), plan.checksum, plan.profile);
            let thread = std::thread::Builder::new()
                .name(format!("sim lane {lane}"))
                .spawn(move || {
                    frost_profile::silence(!profile);
                    run(&project, born, checksum, &taken, &answer);
                })
                .map_err(|error| refused(format!("no thread could be started for its worlds ({error}).")))?;
            lanes.push(Lane { first: from, asks: Some(asks), answers, thread: Some(thread) });
        }
        let none = World { seed: 0, step: 0, checksum: None, run: None, error: None };
        let mut batch = Batch {
            lanes,
            worlds: vec![none; worlds as usize],
            checksum: plan.checksum,
            started: Duration::ZERO,
            stepped: Duration::ZERO,
        };
        batch.gather()?;
        batch.started = started.elapsed();
        Ok(batch)
    }

    /// Steps every world `steps` steps on its recording, each lane its own worlds at
    /// once. A world whose step fails keeps its error and steps no more.
    pub fn step(&mut self, steps: u64) -> Result<(), RemoteError> {
        let stepping = Instant::now();
        for lane in &self.lanes {
            lane.asks.as_ref().ok_or_else(gone)?.send(Ask(steps)).map_err(|_| gone())?;
        }
        self.gather()?;
        self.stepped += stepping.elapsed();
        Ok(())
    }

    /// Takes each lane's answer into where its worlds stand.
    fn gather(&mut self) -> Result<(), RemoteError> {
        for lane in &self.lanes {
            let worlds = lane.answers.recv().map_err(|_| gone())??;
            let place = lane.first..lane.first + worlds.len();
            self.worlds[place].clone_from_slice(&worlds);
        }
        Ok(())
    }

    /// Where each world stands, in the order of their seeds.
    pub fn worlds(&self) -> &[World] {
        &self.worlds
    }

    /// How many lanes the worlds are stepped on.
    pub fn threads(&self) -> usize {
        self.lanes.len()
    }

    /// What each world sums of itself.
    pub fn checksum(&self) -> Checksum {
        self.checksum
    }

    /// How long the batch took to start, its first load of the game included.
    pub fn start_time(&self) -> Duration {
        self.started
    }

    /// How long every step asked of it has taken, all worlds together.
    pub fn step_time(&self) -> Duration {
        self.stepped
    }

    /// One number for every world: their run checksums (or, where the batch folds no
    /// step, their world checksums) folded in their order, as a run's checksum folds its
    /// steps. Two batches with equal digests ran equal worlds. None when it sums nothing.
    pub fn digest(&self) -> Option<u64> {
        let mut sum = RunSum::new();
        for world in &self.worlds {
            sum.add(world.run.or(world.checksum)?);
        }
        Some(sum.get())
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        // Its asks closed, each lane ends and lets its worlds go on its own thread, all
        // at once; then each is waited for.
        self.lanes.iter_mut().for_each(|lane| drop(lane.asks.take()));
        for lane in &mut self.lanes {
            if let Some(thread) = lane.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

/// One world on its lane: the game, and its run's checksum so far.
struct Held {
    game: Session,
    sum: RunSum,
    error: Option<String>,
}

impl Held {
    fn now(&self, checksum: Checksum) -> World {
        let game = &self.game;
        World {
            seed: game.seed(),
            step: game.steps(),
            checksum: (checksum != Checksum::Off).then(|| game.checksum()),
            run: matches!(checksum, Checksum::Step | Checksum::Every(_)).then(|| self.sum.get()),
            error: self.error.clone(),
        }
    }

    /// Steps the world `steps` times on its recording, folding the steps `checksum` says
    /// into its run, unless a step fails: then it keeps why.
    fn step(&mut self, steps: u64, checksum: Checksum) {
        for _ in 0..steps {
            if self.error.is_some() {
                return;
            }
            let game = &mut self.game;
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| game.step_recorded())) {
                Ok(Ok(())) if checksum.folds(self.game.steps()) => self.sum.add(self.game.checksum()),
                Ok(Ok(())) => {}
                Ok(Err(error)) => self.error = Some(error.to_string()),
                Err(_) => {
                    self.error = Some(format!("E0419: the engine stopped in step {}.", self.game.steps() + 1))
                }
            }
        }
    }
}

/// A lane's thread: loads its worlds, says where they stand (or why one did not load),
/// then steps them as asked until the batch lets go.
fn run(path: &Path, born: Vec<Born>, checksum: Checksum, asks: &Receiver<Ask>, answers: &Sender<Answer>) {
    let mut held = Vec::with_capacity(born.len());
    for Born { seed } in born {
        match Session::from_source(path, Source::disk(), None, &[], Some(seed)) {
            Ok(mut game) => {
                game.game.painter.never_drawn();
                let mut sum = RunSum::new();
                if checksum.folds(0) {
                    sum.add(game.checksum());
                }
                held.push(Held { game, sum, error: None });
            }
            Err(error) => {
                let _ =
                    answers.send(Err(refused(format!("the world of seed {seed} does not load: {error}"))));
                return;
            }
        }
    }
    let now = |held: &[Held]| held.iter().map(|world| world.now(checksum)).collect();
    if answers.send(Ok(now(&held))).is_err() {
        return;
    }
    for Ask(steps) in asks {
        held.iter_mut().for_each(|world| world.step(steps, checksum));
        if answers.send(Ok(now(&held))).is_err() {
            return;
        }
    }
}

fn refused(problem: String) -> RemoteError {
    RemoteError::Sim { code: "E0484", problem }
}

fn gone() -> RemoteError {
    RemoteError::Internal { reason: "a thread of the batch's worlds ended before it was let go.".into() }
}

/// `sim.start`.
pub(crate) fn sim_start(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let number = |name: &str| args.get(name).and_then(Value::as_u64);
    let checksum = match args.get("checksum").and_then(Value::as_str) {
        None => Checksum::End,
        Some(text) => Checksum::parse(text).ok_or_else(|| RemoteError::BadParams {
            command: "sim.start".into(),
            problem: format!("\"checksum\" is \"{text}\", and must be \"step\", \"end\", \"off\" or \"every N\" with N above 0."),
        })?,
    };
    let plan = Plan {
        worlds: u32::try_from(number("worlds").unwrap_or_default()).unwrap_or(u32::MAX),
        seed_from: number("seed_from"),
        threads: usize::try_from(number("threads").unwrap_or_default()).unwrap_or(usize::MAX),
        checksum,
        profile: false,
    };
    // The batch before goes first, so two are never held at once.
    session.sim = None;
    let batch = Batch::start(&session.path, &plan)?;
    let answer = json!({
        "worlds": batch.worlds.len(),
        "threads": batch.threads(),
        "seed_from": batch.worlds[0].seed,
        "start_ms": ms(batch.started),
    });
    session.sim = Some(batch);
    Ok(answer)
}

/// `sim.step`.
pub(crate) fn sim_step(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let steps = args.get("steps").and_then(Value::as_u64).unwrap_or(1);
    let batch = started(session)?;
    let stepping = Instant::now();
    batch.step(steps)?;
    let took = stepping.elapsed();
    let done = steps * batch.worlds.len() as u64;
    Ok(json!({
        "steps": steps,
        "ms": ms(took),
        "steps_per_second": (done as f64 / took.as_secs_f64().max(1e-9)).round(),
        "failed": batch.worlds.iter().filter(|world| world.error.is_some()).count(),
    }))
}

/// `sim.read`.
pub(crate) fn sim_read(session: &mut Session, args: &Args) -> Result<Value, RemoteError> {
    let from = args.get("from").and_then(Value::as_u64).unwrap_or(0) as usize;
    let count = args.get("count").and_then(Value::as_u64).map_or(usize::MAX, |count| count as usize);
    let batch = started(session)?;
    let hex = |sum: Option<u64>| sum.map(|sum| format!("{sum:016x}"));
    let worlds: Vec<Value> = batch
        .worlds
        .iter()
        .enumerate()
        .skip(from)
        .take(count)
        .map(|(at, world)| {
            json!({
                "world": at,
                "seed": world.seed,
                "step": world.step,
                "checksum": hex(world.checksum),
                "run_checksum": hex(world.run),
                "error": world.error,
            })
        })
        .collect();
    Ok(json!({"worlds": worlds, "count": batch.worlds.len(), "digest": hex(batch.digest())}))
}

/// `sim.drop`.
pub(crate) fn sim_drop(session: &mut Session, _: &Args) -> Result<Value, RemoteError> {
    let dropped = session.sim.take().map_or(0, |batch| batch.worlds.len());
    Ok(json!({"dropped": dropped}))
}

fn started(session: &mut Session) -> Result<&mut Batch, RemoteError> {
    session.sim.as_mut().ok_or_else(|| RemoteError::Sim {
        code: "E0487",
        problem: "no batch of worlds is started. Start one with sim.start {worlds}.".into(),
    })
}

fn ms(time: Duration) -> f64 {
    (time.as_secs_f64() * 1e6).round() / 1e3
}
