//! What a script keeps, owed to the world: the host leaves a script's `[State]` struct and
//! what its static fields hold where the step left them, and writes them down as the world
//! keeps them only when something reads the script's state (`frost_core`'s `World::owe_state`):
//! a checksum, a snapshot, a save, a seek, the protocol. A shipped game that nobody asks
//! never walks its static fields; one asked in every step walks them in every step.
//!
//! So the module is shared: by the host, which steps it, and by each state the world is
//! owed ([`Owing`]), which walks it when it is read. What is read is what the script's last
//! step that ended left, because:
//!
//! - every step that changed anything the script keeps owes its state anew;
//! - a step that stops leaves the static fields as they were before it, and so does one that
//!   ended and then has a change it asked for refused: they are put back at once, so what the
//!   world was owed before the step it is still owed, whether anything read it or not;
//! - no script's step changes another's static fields, and a collection or a larger area
//!   moves what they hold and changes none of it (the walk reads values, never addresses);
//! - before the static fields are put back for another world, or an `OnRestore` runs, which
//!   may write them and hands nothing out, what is still owed is written down.
//!
//! **When it cannot be written down.** A static field of a type that cannot be handed out is
//! refused when the script is compiled (`fusion/kept.rs`). What is left depends on what the
//! fields hold while the game plays: more numbers than there is memory for. Then the state
//! reads as the words of why, and the next step, having played, stops with the same words. They
//! name the step the state is owed from ([`LeftBy`]), which may be long before the one that stops.
//!
//! Nothing reads a script's state while a step runs: the module is locked then, and a read
//! stops with words that say so instead of waiting for ever.
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};

use frost_core::{Data, Owed, World};

use super::{Module, Way};
use crate::{csharp::calls::Calls, lent::Lent, ScriptError};

/// What of a script's static fields changed since their run was last read out of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Since {
    /// Nothing: the run is what they hold.
    Same,
    /// Only the library's counters (`fusion/kept.rs`, `COUNTERS`): the run is what they hold
    /// once the counters' numbers are written into it. A page does not look for it.
    #[cfg_attr(not(feature = "fusion-native"), allow(dead_code))]
    Counted,
    /// Anything else: they are to be walked.
    #[default]
    Changed,
}

/// What last changed a script's static fields, in words for an error that is met later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum LeftBy {
    /// The classes, as they began.
    #[default]
    Classes,
    /// This step of the game, counted from 1.
    Step(u32),
    /// An `OnScene`, at this step.
    Scene(u32),
    /// The world, put back to another moment, before this step played.
    Back(u32),
}

impl LeftBy {
    /// This way in, in the step the world is at: the first step moves its tick to 2.
    pub(super) fn of(way: Way, world: &World) -> Self {
        let step = world.change_tick().saturating_sub(1);
        match way {
            Way::Step(_) => Self::Step(step),
            Way::Scene => Self::Scene(step),
            Way::Restore => Self::Back(step),
        }
    }
}

impl std::fmt::Display for LeftBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Classes => f.write_str("as they were before the first step"),
            Self::Step(step) => write!(f, "as step {step} left them"),
            Self::Scene(step) => write!(f, "as `OnScene` left them at step {step}"),
            Self::Back(step) => write!(f, "as they were put back before step {step}"),
        }
    }
}

/// One script's state as the world is owed it.
pub(super) struct Owing {
    written: OnceLock<Data>,
    module: Arc<Mutex<Module>>,
    at: usize,
}

impl Owed for Owing {
    fn data(&self) -> &Data {
        self.written.get_or_init(|| match self.module.try_lock() {
            Ok(mut module) => module.written(self.at),
            Err(TryLockError::Poisoned(module)) => module.into_inner().written(self.at),
            Err(TryLockError::WouldBlock) => {
                panic!("what a script Fusion compiled keeps was read while a step ran; this is a fault of the engine's")
            }
        })
    }
}

/// What is owed of a script, to be written anew: the one the world had, when the world has
/// let go of it, with what was written down of it; and another when something else still
/// holds that.
pub(super) fn anew(owing: &mut Arc<Owing>) -> (Arc<dyn Owed>, Option<Data>) {
    let last = match Arc::get_mut(owing) {
        Some(own) => own.written.take(),
        None => {
            let (module, at) = (owing.module.clone(), owing.at);
            *owing = Arc::new(Owing { written: OnceLock::new(), module, at });
            None
        }
    };
    (owing.clone(), last)
}

/// Fusion scripts loaded from the descriptions an export writes in place of the game's C#.
/// On a page the door is the page's (`web/fusion.js`); in a player on a desktop or a phone
/// it is the game's own library (`fusion_room.rs`). The door is synchronous: it retains
/// no address it is lent.
pub struct FusionHost {
    module: Arc<Mutex<Module>>,
    /// What the world is owed of each script, in the order loaded.
    owing: Vec<Arc<Owing>>,
    names: Vec<String>,
    /// A page's loan of the world's columns; natively they are lent where they are.
    lent: Lent,
}

fn locked(module: &Mutex<Module>) -> MutexGuard<'_, Module> {
    module.lock().unwrap_or_else(PoisonError::into_inner)
}

impl FusionHost {
    fn of(module: Module) -> Self {
        Self {
            module: Arc::new(Mutex::new(module)),
            owing: Vec::new(),
            names: Vec::new(),
            lent: Lent::default(),
        }
    }

    /// A host whose door runs in the page, with the loan exclusively borrowed for the
    /// call. Its six loan words match the emitter; word 6 is the operation (0 count,
    /// 1 fresh, 2 step), and word 7 the answer (0 success, or a negative source line).
    #[cfg(not(feature = "fusion-native"))]
    pub fn new(door: super::Door) -> Self {
        Self::of(Module::new(door))
    }

    /// A host whose door is the game's own library, compiled by `frost export` from the
    /// same module (`csharp/fusion.dylib` beside the game, or the app's own on a phone).
    /// It is opened at the first call, so a game with no Fusion script needs none.
    #[cfg(feature = "fusion-native")]
    pub fn native() -> Self {
        Self::of(Module::native())
    }

    /// Says where the game's own files are: its library is looked for from there.
    #[cfg(feature = "fusion-native")]
    pub fn at(&mut self, folder: &std::path::Path) {
        locked(&self.module).at(folder);
    }

    /// The scripts loaded, by name: each runs as Fusion compiled it.
    pub fn names(&self) -> Vec<&str> {
        self.names.iter().map(String::as_str).collect()
    }

    /// Loads an export's description, refusing source code with the web-route advice.
    pub fn load(&mut self, name: &str, text: &str) -> Result<(), ScriptError> {
        locked(&self.module).load(name, text)?;
        let (module, at) = (self.module.clone(), self.owing.len());
        self.owing.push(Arc::new(Owing { written: OnceLock::new(), module, at }));
        self.names.push(name.to_owned());
        Ok(())
    }

    /// Validates descriptions against the actual world and initializes kept state.
    pub fn settle(&mut self, world: &mut World) -> Result<(), ScriptError> {
        locked(&self.module).settle(world, &mut self.owing)
    }

    /// Runs every loaded script, in the order loaded, with nothing to answer what one
    /// asks of the engine but the world: what a game with only Fusion's scripts and no
    /// host of C# around them is stepped with (a test's). A game's own are stepped by
    /// the C# host, in the project's order (`run`).
    pub fn step(&mut self, world: &mut World, seconds: f32) -> Result<(), ScriptError> {
        self.settle(world)?;
        let mut calls = Calls { seconds, ..Calls::default() };
        for at in 0..self.names.len() {
            self.run(at, world, &mut calls, Way::Step(seconds), 0)?;
        }
        Ok(())
    }

    /// One step of the script at `at`, or its `OnScene` or `OnRestore` (nothing, for a script
    /// with none).
    /// State is the world's: what the world keeps otherwise than the module has it, after a
    /// restore, is taken from it first. What the script asks of the engine `calls` answers,
    /// and what it asked to change is done when it returns, whether it finished or stopped,
    /// as after a script .NET runs (`csharp::done`); a write is told with `version`, the
    /// script's place among the C# host's codes.
    pub(crate) fn run(
        &mut self,
        at: usize,
        world: &mut World,
        calls: &mut Calls,
        way: Way,
        version: u32,
    ) -> Result<(), ScriptError> {
        self.settle(world)?;
        if !locked(&self.module).has(at, way) {
            return Ok(());
        }
        // `OnRestore` runs before what the world keeps of the static fields is put back (at
        // the next step), and hands nothing out: what it writes of those is undone, and of the
        // module's own kept, as under .NET.
        match way {
            Way::Restore => self.write_down(at, world),
            _ => self.put_back(world)?,
        }
        let mut module = locked(&self.module);
        module.run(at, world, calls, (way, version), (&mut self.owing, &mut self.lent))?;
        // A state that could not be written down since the last step: said after this one, so
        // that the step plays as it does when nothing asked.
        module.failed.take().map_or(Ok(()), Err)
    }

    /// Takes from the world what it keeps otherwise than the module has it.
    fn put_back(&mut self, world: &World) -> Result<(), ScriptError> {
        let others = locked(&self.module).others(world);
        let Some(others) = others else { return Ok(()) };
        for at in others {
            self.write_down(at, world);
        }
        locked(&self.module).statics_back(world)
    }

    /// Writes down what is owed of a script to anyone, this world or one moved away, and what
    /// this world keeps of it: read here, before the module is locked, because the writing
    /// locks it.
    fn write_down(&self, at: usize, world: &World) {
        if Arc::strong_count(&self.owing[at]) > 1 {
            self.owing[at].data();
        }
        world.state(&self.names[at]);
    }
}
