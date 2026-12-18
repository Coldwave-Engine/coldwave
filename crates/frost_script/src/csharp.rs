//! Gameplay written in C#, for tools: a script whose name ends in `.cs` is compiled by
//! the .NET SDK on the machine, loaded into the .NET runtime inside this process, and
//! stepped over spans of the world's own columns. Built only with the `dotnet` feature,
//! which `frost` may have and a shipped game never does.
//!
//! A script is one static class with `public static void Step(float dt, ...)`, where each
//! further parameter is a component's columns (`TransformColumns transform`) or, taken by
//! `ref`, the one struct the script keeps between steps (`ref Game game`, a struct marked
//! `[State]` with public `bool`, `int`, `uint`, `float`, `double` and `Thing` fields, and a
//! `List<>` of any of the first five, which the world keeps as a Luau script's list, and a
//! struct of public fields of those five, which it keeps as a Luau script's table). The columns'
//! structs, the state's reader and writer, and the function the engine calls are written
//! into the script as it is compiled (`dotnet/Generator.cs`), from the world's schema and
//! the script's own struct.
//!
//! Nothing calls back into the engine while a step runs: everything a step is lent is
//! columns and numbers (`lent.rs`). Which thing has what is among them, as the world's own
//! lists of which thing is at which row, so what Luau asks with `each`, `has`, `get` and
//! `set` is here a read of memory:
//!
//! - `shot.Thing(row)` is the thing at a row of a component: what Luau's `each` gives.
//! - `transform.Row(thing)` is that thing's row in another component, or -1 when it has
//!   none or is gone: Luau's `has`, and then `transform.X[row]` is its `get` and `set`.
//! - `shot.Slot(row)` and `transform.Row(slot)` are the same two for a join inside one
//!   step, where the thing was not kept and so cannot be gone.
//! - `Thing.None` is no thing, and `a.Is(b)` whether two are the same. A `Thing` in the
//!   struct a script keeps is in the world as the number a Luau script has for that
//!   thing, and -1 for none.
//!
//! A column of `f32` is a `Span<float>`, of `i32` a `Span<int>`, of `u32` a `Span<uint>`,
//! of `f64` a `Span<double>`, of `bool` a `Span<bool>`,
//! each a row long for each thing that has the component, in no order a script may count
//! on: row 3 of one component is not row 3 of another. (Things made with the same
//! components in the same order, and removed whole, do keep their rows side by side, and a
//! game that makes what it steps most that way reads memory in order when it joins.)
//!
//! A component and a field are named as C# names things: each run of letters and digits
//! of the project's name starts with a capital and what is between the runs goes (`src_x`
//! is `SrcX`, `layer_2` is `Layer2`), and a name that would start with a digit has `_`
//! before it (`2d` is `_2d`). Two names of the project that come to one name in C# are an
//! error that names both. A field cannot be named as one of the lists is (`SlotOfRow`,
//! `RowOfSlot`, `UsesOfSlot`), nor `Rows`.
//!
//! What a game is lives in the world, so saving a script swaps its code and the game goes
//! on. The state struct is kept there too, under the script's name and field by field
//! ([`World::set_state`]), exactly where a Luau script's `state` is: the checksum, a
//! snapshot and `script.state` cover it with nothing of theirs changed, and a script saved
//! with a field more or a field fewer keeps the others.
//!
//! The rest of the script API Luau has is the engine's library for C# (`dotnet/lib/`):
//! `World` (find, has, get, set, spawn, despawn, send, tween, place, placed, random,
//! print), `Input`, `Events`, `Sound`, `Music`, `Scene`, `Frame`, `Tuning`, `Quat` and `Ui`,
//! each a call into the engine while the step runs (`csharp/calls.rs`). A call reads the
//! world and writes nothing of it: what changes the world is done when the script's step
//! returns, in the order asked. `OnScene(string scene)` is Luau's `on_scene`.
//!
//! What this does not do yet: text columns are not lent (`World.GetText` and `World.Set`
//! read and write text); every column of a component the step takes is marked written
//! each step, read or not; a script keeps no text, list or struct of its own inside its
//! struct; and C# scripts step after the Luau ones whatever the order they are listed in.
//!
//! A static class marked `[FusionCompile]` is held, as it is compiled, to what Fusion (the
//! engine's compiler for the web) compiles: the part of C# that runs with no .NET under it
//! (`dotnet/Fusion.Walk.cs`). What is outside it is an error on its own line. `[Fifth]`, its
//! old name, marks a class the same way for one release and is warned of (`W0314`,
//! `csharp/renamed.rs`). Desktop execution remains .NET; `CsharpHost::fusion` walks the same
//! source and uses the engine's emitter to make the web export's module.
//!
//! Every script is given the engine's library for C# as it compiles, `Maths` and `Hash`
//! (`dotnet/lib/`). It is written in what Fusion compiles, so what a script computes with it
//! is the same number on every machine, in a marked class and outside one. A script's own
//! type may not take the name of one of its classes, of one of the engine's marks or of a
//! component's columns, nor may a method of its own take the name of the engine's on one of
//! the engine's types (CW102): C# would let each hide the engine's silently.
//!
//! Sixteen of `Maths` are not arithmetic written out but the engine's own routines, the ones
//! Luau's `math` has (`math.rs`) and the cube root: `Sin` to `Cbrt` of a `double`, marked
//! `[Engine]`. The same on every machine, Luau's bits, a call into the engine each
//! (`dotnet.rs`). In a `[FusionCompile]` class each is the module's own call of the engine
//! (`dotnet/Fusion.Engine.cs`), and only the engine's own files may carry the mark (CW103). A file that says a tool wrote it is checked like
//! any other, and a script's name cannot end in `.g.cs`, which is how the engine's own
//! writing is told from a script's.
//!
//! And the system's own of those sixteen is refused in any script, marked or not (CW104):
//! `Math.Sin` gives different answers on different machines (measured, Linux against
//! macOS: one number in twenty), under each of its names (`Math`, `MathF`, `double`,
//! `float`) and through a type parameter (`T.Sin(x)` where `T` is a number), and the
//! sentence names the engine's. What every machine computes alike stays
//! the system's: `Sqrt`, `Abs`, `Floor`, `Ceiling`, `Round`, `Min`, `Max` and their like.
//! Not yet checked, and so not yet the same everywhere: what calls them inside (a rotation
//! made by `System.Numerics`), and the system's maths that have no engine's own yet
//! (`Asinh`, `SinCos`, `Hypot` and their like). Each waits for its measurement.
//!
//! A number is read from text and printed one way on every machine (`float.Parse("0.5")` is
//! a half, `$"{x}"` writes a point), whatever region the machine is set to: the host says
//! so once for every thread (`dotnet/Host.cs`). A script that wants a region's way names it.
//! And what the compiler says of a script that does not compile (`E0309`) is always in
//! English, whatever language the machine speaks: `frost` names the language with each compile.
//!
//! Sessions compile scripts with the optimiser (Release); the debugger recompiles them
//! without it (Debug) for precise sequence points. Portable symbols are kept in both.
//! The compiler's server is left
//! running when `frost` exits: it is the SDK's own, one for a person and an SDK, the same
//! one their `dotnet build` and their editor use (measured: a build after ours found ours
//! and started no second), so stopping it would stop it under them, and the next save
//! within ten minutes would wait seconds for a new one instead of a fraction of one. It
//! leaves by itself after ten idle minutes; `dotnet build-server shutdown` ends it sooner.
//! A test that must own its server names one: with `FROST_CSHARP_SERVER` set to a name
//! (letters, digits, `-` and `_`), `frost` asks for the server of that name, which no other
//! program finds and which answers no other. It is a test's tool and not a setting of a
//! game's: unset, the server is the person's, as above.

use std::path::{Path, PathBuf};
#[cfg(feature = "dotnet")]
use std::sync::OnceLock;

use frost_core::{InputFrame, InputMap, World};

use crate::dotnet::{Kept, Runtime};
use crate::lent::{schema, written, Keeping, Lending, Lent, Written};
use crate::ScriptError;

#[cfg(feature = "dotnet")]
mod ahead;
mod blame;
pub(crate) mod calls;
#[cfg(feature = "dotnet")]
mod compiled;
#[cfg(any(feature = "csweb", feature = "fusion-native"))]
mod maths;
#[cfg(any(feature = "csweb", feature = "fusion-native"))]
pub(crate) use maths::maths;
#[cfg(feature = "dotnet")]
pub(crate) use sdk::members;
#[cfg(feature = "dotnet")]
mod constants;
#[cfg(feature = "dotnet")]
mod covered;
#[cfg(feature = "dotnet")]
mod editor;
#[cfg(feature = "dotnet")]
mod emitted;
#[cfg(feature = "dotnet")]
mod fusion;
#[cfg(feature = "dotnet")]
mod kept;
#[cfg(feature = "dotnet")]
mod machine;
mod mixed;
mod names;
pub use names::native_name;
pub(crate) use names::PHONE;
#[cfg(feature = "dotnet")]
mod phone;
mod physics;
#[cfg(feature = "dotnet")]
mod recall;
mod renamed;
mod reshape;
#[cfg(feature = "dotnet")]
mod scaled;
#[cfg(feature = "dotnet")]
mod sdk;
#[cfg(feature = "dotnet")]
mod ship;
#[cfg(not(feature = "csweb"))]
pub(crate) mod threads;
#[cfg(feature = "dotnet")]
mod units;
#[cfg(not(feature = "csweb"))]
pub use threads::{script_threads, MOST_SCRIPT_THREADS};
mod values;
#[cfg(feature = "dotnet")]
mod warm;
#[cfg(feature = "dotnet")]
mod web;
#[cfg(feature = "dotnet")]
pub use ahead::web_tools;
#[cfg(feature = "dotnet")]
pub use machine::{Built as MachineBuilt, Machine, Target as MachineTarget};
#[cfg(feature = "dotnet")]
pub use machine::{CUTS as MACHINE_CUTS, FLAGS as MACHINE_FLAGS, SIMDE_LICENCE, WASM2C, WASM2C_LICENCE};
#[cfg(feature = "dotnet")]
pub use phone::Phone;
#[cfg(feature = "dotnet")]
pub use ship::Shipped;
#[cfg(feature = "dotnet")]
pub use web::{Web, WEB_FOLDER};
mod spatial;
mod statics;
mod tables;
mod told;

use blame::{blame_spans, columns};
use calls::Calls;

#[cfg(feature = "dotnet")]
pub use editor::Project;
#[cfg(feature = "dotnet")]
use sdk::{start, Started};

/// The runtime, started at most once for the process: .NET allows one, and no stopping it.
#[cfg(feature = "dotnet")]
static RUNTIME: OnceLock<Result<Started, String>> = OnceLock::new();

/// A script compiled now: the runtime, its number there, and its `W0317` warnings.
type Compiled = (&'static Runtime, i32, Vec<String>);

/// One loaded script.
struct Script {
    name: String,
    /// What runs it: the .NET runtime, or its own library compiled ahead of time.
    runtime: &'static Runtime,
    /// Its number in the runtime.
    number: i32,
    /// Whether it was compiled ahead of time.
    ahead: bool,
    /// The components its step takes, and which of their fields it may write.
    components: Vec<Lending>,
    written: Written,
    /// The struct it keeps, as the world has it.
    keeping: Keeping,
    /// The struct as numbers: the world's before a step, the script's after it.
    kept: Kept,
    /// Its place in [`CsharpHost::versions`]: the code that runs, for blame.
    version: u32,
}

/// What marks a writer of the script kind as a C# script's: the rest of its first number is
/// a place among the codes the host has built its scripts from (the code that wrote, which
/// [`CsharpHost::written_by`] reads), and its second is the line. A Luau writer's first
/// number is a place among far fewer.
pub const CSHARP: u32 = 1 << 31;

/// The C# scripts of one game.
#[derive(Default)]
pub struct CsharpHost {
    scripts: Vec<Script>,
    /// Scripts given to [`CsharpHost::load`] and not compiled yet: a name and its source.
    waiting: Vec<(String, String)>,
    /// The world's schema as the generator reads it, from the last [`CsharpHost::settle`].
    schema: String,
    /// The same schema by name: each component with its fields in order.
    known: Vec<(String, Lending)>,
    lent: Lent,
    /// What could not be unloaded, one line each.
    warnings: Vec<String>,
    /// Whether scripts are compiled with the optimiser: see [`CsharpHost::optimised`].
    #[cfg_attr(not(feature = "dotnet"), allow(dead_code))]
    optimised: bool,
    #[cfg(feature = "dotnet")]
    debugging: bool,
    /// The folder the scripts' names are relative to: see [`CsharpHost::at`].
    folder: Option<PathBuf>,
    /// What the scripts are given and ask for while they run: see `csharp/calls.rs`.
    calls: Calls,
    /// Each code a script was built from, in the order built: its name, its text and the
    /// line its `Step` is declared on. A writer names one by its place, so a write is told
    /// with the code that made it, not the code there is now.
    versions: Vec<(String, std::rc::Rc<str>, u32)>,
    /// The project's C# libraries, by name with their text: compiled into every script.
    libraries: Vec<(String, String)>,
    /// Whether the game was put back to another moment since the scripts last ran: each
    /// script's `OnRestore` is called before it next steps.
    restored: bool,
    /// The scripts Fusion compiled, and the order of all the game's C# (`csharp/mixed.rs`).
    #[cfg(feature = "fusion")]
    fused: mixed::Fused,
    /// How long the compiler took on the last script compiled now, whether or not it
    /// compiled: see [`CsharpHost::compile_took`].
    compile_took: std::cell::Cell<Option<std::time::Duration>>,
    /// What the last reload's `[State]` struct kept, converted, let go or started again:
    /// see [`CsharpHost::reshaped`].
    reshaped: Vec<String>,
    /// Whether each compile has the page's beside it: see [`CsharpHost::compile_for_page`].
    #[cfg(feature = "dotnet")]
    for_page: bool,
    /// The last walk of the scripts for Fusion, all and the marked alone, by what it was
    /// made from (`csharp/fusion.rs`, `Walk`): an export asks for it several times.
    #[cfg(feature = "dotnet")]
    walks: std::cell::RefCell<Vec<fusion::Walk>>,
    /// An export's load kept, or held to be: see `csharp/recall.rs`.
    #[cfg(feature = "dotnet")]
    recall: recall::Recall,
    /// The engine's library compiled once for the game, loaded once for this world: each
    /// unit's key and number (`csharp/compiled.rs`, [`compiled::Unit`]).
    #[cfg(feature = "dotnet")]
    units: std::cell::RefCell<Vec<(String, i32)>>,
}

impl CsharpHost {
    /// A host with no scripts. Nothing of .NET is touched until one is loaded.
    pub fn new() -> Self {
        Self::default()
    }

    /// The major version of the .NET that C# scripts run on in this process: `None` until
    /// the first script was compiled. Two major versions do not promise a script the same
    /// numbers outside `[FusionCompile]`, so what is recorded of a game says which one it was.
    #[cfg(feature = "dotnet")]
    pub fn runtime() -> Option<u32> {
        RUNTIME.get()?.as_ref().ok().map(|started| started.major)
    }

    /// The project a C# language server is started on for the game whose files are in
    /// `folder`, with the .NET and the compiler the engine uses: `None` when no game with
    /// a C# script was loaded from there by this process, or .NET could not be started.
    #[cfg(feature = "dotnet")]
    pub fn project(folder: &Path) -> Option<Project> {
        let folder =
            if folder.as_os_str().is_empty() { std::env::current_dir() } else { std::path::absolute(folder) };
        editor::written(RUNTIME.get()?.as_ref().ok()?, &folder.ok()?)
    }

    /// What `frost test` runs a game's unit tests with: the `dotnet` of the SDK the engine
    /// compiles C# with (`sdk.rs`: `DOTNET_ROOT`, or what the path's `dotnet` says), and the
    /// analyzer that refuses the machine's clock and chance (CW105), compiled for that .NET.
    #[cfg(feature = "dotnet")]
    pub fn test_tools() -> Result<(PathBuf, PathBuf), String> {
        let started = RUNTIME.get_or_init(start).as_ref().map_err(Clone::clone)?;
        Ok((started.dotnet.clone(), started.rules.clone()))
    }

    /// Compiles the scripts loaded after this with the compiler's optimiser, or without.
    /// Sessions enable it for play, benchmarks and export. A debugger disables it for
    /// precise sequence points, including index-out-of-range exceptions.
    pub fn optimised(&mut self, on: bool) {
        self.optimised = on;
    }

    /// Says where the game's own files are: the folder a script's name is relative to.
    /// A script is compiled from a copy the engine keeps (what it is handed is text, which
    /// may be newer than the file), and without this its symbols name that copy. With it
    /// they name the game's own file, so a debugger attached to this process (the one
    /// `debug.state` gives) stops at a breakpoint set in the file a person has open.
    pub fn at(&mut self, folder: &Path) {
        // A project file named with no folder is in the folder `frost` was started in.
        let here = || std::env::current_dir().ok();
        self.folder = if folder.as_os_str().is_empty() { here() } else { std::path::absolute(folder).ok() };
    }

    /// How long the compiler took on the script last built, compiled now or refused: none
    /// for a script compiled ahead of time, or before any. What a reload's line and
    /// `script.reloads` say beside the time to the screen, so the compile is not hidden in it.
    pub fn compile_took(&self) -> Option<std::time::Duration> {
        self.compile_took.get()
    }

    /// How the last reload's `[State]` struct differs from the one before, a sentence a
    /// field it did not keep as it was (`csharp/reshape.rs`): what a reload's line and
    /// `script.reloads` say, so no value is let go or started again unsaid.
    pub fn reshaped(&self) -> &[String] {
        &self.reshaped
    }

    /// Whether `name` is a C# script's: it ends in `.cs`.
    pub fn is_csharp(name: &str) -> bool {
        name.ends_with(".cs")
    }

    /// Whether no script was loaded.
    pub fn is_empty(&self) -> bool {
        self.scripts.is_empty() && self.waiting.is_empty()
    }

    /// What is probably wrong though nothing failed: one line each, starting with a code.
    pub fn warnings(&self) -> Vec<String> {
        self.warnings.iter().chain(&self.calls.renamed).cloned().collect()
    }

    /// What a value the script `name` keeps is, where it is more than the number it reads
    /// as: the field's name with its kind, in the order the kept table has its keys. The
    /// one kind is `thing`: a `Thing` field, whose number is a thing of the game as Luau
    /// has one (`generation * 2^32 + index`), or -1 for no thing. Nothing for a script
    /// that is not loaded, or keeps none.
    pub fn kinds(&self, name: &str) -> Vec<(&str, &'static str)> {
        let script = self.scripts.iter().find(|script| script.name == name);
        script.map_or_else(Vec::new, |script| {
            script.keeping.things().iter().map(|field| (field.as_str(), "thing")).collect()
        })
    }

    /// Takes a script's source. It is compiled by [`CsharpHost::settle`], which has the
    /// world the script's columns come from.
    pub fn load(&mut self, name: &str, source: &str) -> Result<(), ScriptError> {
        let known = |known: &str| known == name;
        if self.scripts.iter().any(|script| known(&script.name)) || self.waiting.iter().any(|(n, _)| known(n))
        {
            return Err(ScriptError::AlreadyLoaded { script: name.to_owned() });
        }
        // What an export wrote in place of a script Fusion compiled: Fusion's to step.
        #[cfg(feature = "fusion")]
        if source.starts_with("compiled ") {
            return self.load_fused(name, source);
        }
        #[cfg(feature = "fusion")]
        self.fused.listed.push(name.to_owned());
        // `.g.cs` is how what the engine writes into a script is told from the script: its
        // lines are not the script's, and nothing in it is held to a script's rules.
        if name.to_ascii_lowercase().ends_with(".g.cs") {
            let message = "a file whose name ends in `.g.cs` would be taken for one the engine wrote into a script, which nothing checks: give the script's file another name".to_owned();
            return Err(ScriptError::Csharp { script: name.to_owned(), line: None, column: None, message });
        }
        for stray in crate::guesses::csharp_strays(name, source) {
            if !self.warnings.contains(&stray) {
                self.warnings.push(stray);
            }
        }
        self.waiting.push((name.to_owned(), source.to_owned()));
        Ok(())
    }

    /// Compiles and loads what [`CsharpHost::load`] took, against `world`'s components,
    /// and keeps each one's state in the world as it is before any step, so that the
    /// world is whole before the first.
    pub fn settle(&mut self, world: &mut World) -> Result<(), ScriptError> {
        #[cfg(feature = "fusion")]
        self.settle_fused(world)?;
        if self.waiting.is_empty() {
            return Ok(());
        }
        self.schema = schema(world);
        self.known = world
            .components()
            .map(|component| {
                let schema = world.schema(component);
                let fields =
                    schema.fields().iter().map(|field| (field.name.clone(), field.default.field_type()));
                (schema.name().to_owned(), (component, fields.collect()))
            })
            .collect();
        #[cfg(feature = "dotnet")]
        if self.recall.deferred {
            return self.hold();
        }
        // The editor's project for this game, before anything is compiled: a script that
        // does not compile is the very one a person then opens. Not being able to write
        // it stops no game; the game then says of no project where it is.
        #[cfg(feature = "dotnet")]
        if let (Some(folder), Ok(started)) = (&self.folder, RUNTIME.get_or_init(start)) {
            let scripts: Vec<&str> = self
                .scripts
                .iter()
                .map(|script| script.name.as_str())
                .chain(self.waiting.iter().map(|(name, _)| name.as_str()))
                .collect();
            let libraries: Vec<&str> = self.libraries.iter().map(|(name, _)| name.as_str()).collect();
            let _ = editor::write(started, folder, (&scripts, &libraries), &self.schema);
        }
        let named = self.scripts.iter().map(|script| script.name.clone());
        let named = named.chain(self.waiting.iter().map(|(name, _)| name.clone()));
        self.calls.files = named.chain(self.libraries.iter().map(|(name, _)| name.clone())).collect();
        // Every script that is compiled now, compiled at once; then loaded in order.
        #[cfg(feature = "dotnet")]
        if self.waiting.len() > 1 {
            let now: Vec<(String, String)> = self
                .waiting
                .iter()
                .filter(|(name, source)| {
                    let stamp = stamp(name, source, &self.libraries, &self.schema);
                    matches!(self.native(name, &stamp), Ok(None))
                })
                .cloned()
                .collect();
            self.compile_all(&now);
        }
        for (name, source) in std::mem::take(&mut self.waiting) {
            let mut script = self.build(&name, &source)?;
            if !script.keeping.is_empty() && !script.keeping.read(world, script.kept.numbers()) {
                script.keeping.lend(&mut self.calls.kept);
                script.keeping.store(world, script.kept.numbers(), &self.calls.kept);
            }
            self.scripts.push(script);
        }
        Ok(())
    }

    /// Replaces a loaded script's code while the game runs. The world is untouched, and
    /// a script keeps nothing anywhere else, so play continues from where it was: the new
    /// code's state struct is filled from the world by its fields' names at its first
    /// step. If the new source does not compile, the old code keeps running and the
    /// error is returned.
    pub fn reload(&mut self, name: &str, new_source: &str) -> Result<(), ScriptError> {
        let Some(at) = self.scripts.iter().position(|script| script.name == name) else {
            return Err(ScriptError::NotLoaded { script: name.to_owned() });
        };
        let new = self.build(name, new_source)?;
        let was = &self.scripts[at];
        self.reshaped = reshape::reshaped(&was.runtime.keeps(was.number), &new.runtime.keeps(new.number));
        let old = std::mem::replace(&mut self.scripts[at], new);
        // The old code is let go only now, with the new code already in its place.
        {
            if old.runtime.unload(old.number) < 0 {
                self.warnings.push(format!(
                    "W0311 {name}: the code this script had before it was saved is still in memory: something of it is held outside the script, or a thread it started still runs. A script keeps nothing between steps and starts no thread."
                ));
            }
        }
        Ok(())
    }

    /// Where a writer of a C# script wrote from (see [`CSHARP`]): the script, the line and
    /// the code it was built from. Nothing for a writer that is not one.
    pub fn written_by(&self, writer: frost_core::Writer) -> Vec<crate::Written> {
        if writer.kind != frost_core::WriterKind::Script || writer.a & CSHARP == 0 {
            return Vec::new();
        }
        let Some((name, code, _)) = self.versions.get((writer.a & !CSHARP) as usize) else {
            return Vec::new();
        };
        vec![crate::Written { chunk: name.clone(), line: writer.b, defined: 0, code: Some(code.clone()) }]
    }

    /// Runs one fixed step with no input: see [`CsharpHost::play`].
    pub fn step(&mut self, world: &mut World, dt: f32) -> Result<(), ScriptError> {
        let map = InputMap::new();
        self.play(world, &InputFrame::new(0, &map), &map, dt)
    }

    /// Runs one fixed step on this step's input: calls `Step(dt, ...)` of every script,
    /// in load order, and after each does what it asked of the world (`calls.rs`). The
    /// first one that throws stops the step and is returned; what the scripts already
    /// wrote to the world, and asked of it before they threw, stays.
    pub fn play(
        &mut self,
        world: &mut World,
        input: &InputFrame,
        map: &InputMap,
        dt: f32,
    ) -> Result<(), ScriptError> {
        self.given(input, map);
        self.calls.seconds = dt;
        #[cfg(feature = "fusion")]
        {
            self.settle_fused(world)?;
            self.order_fused();
        }
        // Put back since they last ran: each script's `OnRestore`, in the order they step.
        if std::mem::take(&mut self.restored) {
            for turn in 0..self.turns() {
                let script = match self.turn(turn) {
                    mixed::Turn::Dotnet(at) => &self.scripts[at],
                    #[cfg(feature = "fusion")]
                    mixed::Turn::Fused(at) => {
                        self.run_fused(at, world, crate::fusion_host::Way::Restore)?;
                        continue;
                    }
                };
                script.runtime.restore(script.number).map_err(|thrown| {
                    threw(&script.name, thrown, (self.folder.as_deref(), &self.libraries))
                })?;
            }
        }
        for turn in 0..self.turns() {
            let script = match self.turn(turn) {
                mixed::Turn::Dotnet(at) => &mut self.scripts[at],
                #[cfg(feature = "fusion")]
                mixed::Turn::Fused(at) => {
                    self.run_fused(at, world, crate::fusion_host::Way::Step(dt))?;
                    continue;
                }
            };
            let _span = frost_profile::span("csharp");
            let whole = script.keeping.is_empty() || script.keeping.read(world, script.kept.numbers());
            script.keeping.lend(&mut self.calls.kept);
            self.calls.rng = Some(world.rng().clone());
            statics::before(&mut self.calls, &script.keeping, world);
            let before = world.tracking().then(|| columns(world, &script.components));
            let stepped = script.runtime.step(
                script.number,
                world,
                (&script.components, &script.written),
                &mut self.lent,
                (&mut script.kept, &mut self.calls),
                dt,
            );
            // Its work, the same on every machine, so a slow step is told from a busy one.
            let work = std::mem::take(&mut self.calls.work);
            if work > 0 && frost_profile::keeping() {
                frost_profile::count("csharp_work", work);
                frost_profile::count(crate::rules::csharp_work_counter(&script.name), work);
            }
            let step_line = self.versions.get(script.version as usize).map_or(0, |(_, _, line)| *line);
            if let Some(before) = before {
                world.writing(frost_core::Writer {
                    kind: frost_core::WriterKind::Script,
                    a: CSHARP | script.version,
                    b: step_line,
                });
                blame_spans(world, &script.components, before);
            }
            // What it used of the names before is said with the script's name (W0314).
            for said in self
                .calls
                .renamed
                .iter_mut()
                .filter(|said| said.starts_with("W0314 line ") || said.starts_with("W0314 a line"))
            {
                *said = said.replacen("W0314 ", &format!("W0314 {}: ", script.name), 1);
            }
            let done = done(world, &mut self.calls, &script.name, script.version);
            let handed =
                statics::after(&mut self.calls, &mut script.keeping, stepped.is_ok() && done.is_ok());
            let made = match (stepped, done) {
                (Err(thrown), _) => {
                    return Err(threw(&script.name, thrown, (self.folder.as_deref(), &self.libraries)))
                }
                (Ok(()), Err(error)) => return Err(error),
                (Ok(()), Ok(made)) => made,
            };
            script.keeping.arrived(script.kept.numbers(), &made);
            if !whole || script.keeping.changed(script.kept.numbers(), &self.calls.kept) {
                script.keeping.store(world, script.kept.numbers(), &self.calls.kept);
            }
            if let Some(handed) = handed {
                statics::keep(
                    &mut script.keeping,
                    world,
                    script.kept.numbers(),
                    &self.calls.kept,
                    handed,
                    &script.name,
                )?;
            }
        }
        Ok(())
    }

    /// Tells the scripts a scene has just started, as Luau's `on_scene`: each script's
    /// `OnScene(string scene, ...)`, in the order they step, with the scene's things in
    /// place. A script Fusion compiled asks the engine for the name (`Scene.Name`, the
    /// same text).
    pub fn scene_started(
        &mut self,
        world: &mut World,
        input: &InputFrame,
        map: &InputMap,
        name: &str,
    ) -> Result<(), ScriptError> {
        name.clone_into(&mut self.calls.current);
        self.given(input, map);
        #[cfg(feature = "fusion")]
        {
            self.settle_fused(world)?;
            self.order_fused();
        }
        for turn in 0..self.turns() {
            let script = match self.turn(turn) {
                mixed::Turn::Dotnet(at) => &mut self.scripts[at],
                #[cfg(feature = "fusion")]
                mixed::Turn::Fused(at) => {
                    self.run_fused(at, world, crate::fusion_host::Way::Scene)?;
                    continue;
                }
            };
            let whole = script.keeping.is_empty() || script.keeping.read(world, script.kept.numbers());
            script.keeping.lend(&mut self.calls.kept);
            self.calls.rng = Some(world.rng().clone());
            statics::before(&mut self.calls, &script.keeping, world);
            let called =
                script.runtime.scene(script.number, world, (&mut script.kept, &mut self.calls), name);
            for said in self
                .calls
                .renamed
                .iter_mut()
                .filter(|said| said.starts_with("W0314 line ") || said.starts_with("W0314 a line"))
            {
                *said = said.replacen("W0314 ", &format!("W0314 {}: ", script.name), 1);
            }
            let done = done(world, &mut self.calls, &script.name, script.version);
            let handed = statics::after(&mut self.calls, &mut script.keeping, called.is_ok() && done.is_ok());
            let made = match (called, done) {
                (Err(thrown), _) => {
                    return Err(threw(&script.name, thrown, (self.folder.as_deref(), &self.libraries)))
                }
                (Ok(_), Err(error)) => return Err(error),
                (Ok(_), Ok(made)) => made,
            };
            script.keeping.arrived(script.kept.numbers(), &made);
            if !whole || script.keeping.changed(script.kept.numbers(), &self.calls.kept) {
                script.keeping.store(world, script.kept.numbers(), &self.calls.kept);
            }
            if let Some(handed) = handed {
                statics::keep(
                    &mut script.keeping,
                    world,
                    script.kept.numbers(),
                    &self.calls.kept,
                    handed,
                    &script.name,
                )?;
            }
        }
        Ok(())
    }

    /// Loads a script: compiled ahead of time, when the game's library has it as it is now
    /// (`frost export desktop`), and else, with .NET's SDK, compiled now.
    fn build(&mut self, name: &str, source: &str) -> Result<Script, ScriptError> {
        // `[Fifth]`, the old name of `[FusionCompile]`, marks a class as ever and is warned of.
        for warning in renamed::old_marks(name, source) {
            if !self.warnings.contains(&warning) {
                self.warnings.push(warning);
            }
        }
        let stamp = stamp(name, source, &self.libraries, &self.schema);
        self.compile_took.set(None);
        let (runtime, number, ahead) = match self.native(name, &stamp)? {
            Some((runtime, number)) => (runtime, number, true),
            None => {
                let (runtime, number, warned) = self.compiled(name, source)?;
                // What the script as it was before a save was warned of is not this one's.
                let its = format!("W0317 {name}: ");
                self.warnings.retain(|warning| !warning.starts_with(&its));
                self.warnings.extend(warned);
                (runtime, number, false)
            }
        };
        self.adopt(name, source, (runtime, number), ahead)
    }

    /// The script `name` with this `stamp` in the game's library compiled ahead of time
    /// ([`native_name`]), with its number there: None when there is none, or one made from other
    /// code, and this host can compile the script itself; an error when it cannot.
    fn native(&self, name: &str, stamp: &str) -> Result<Option<(&'static Runtime, i32)>, ScriptError> {
        let refused = |message: String| ScriptError::Csharp {
            script: name.to_owned(),
            line: None,
            column: None,
            message,
        };
        #[cfg(feature = "dotnet")]
        if self.debugging {
            return Ok(None);
        }
        let compiles = cfg!(feature = "dotnet");
        // Beside a web player the scripts are in the .NET runtime the page loaded.
        #[cfg(feature = "csweb")]
        let runtime = Runtime::page().map_err(refused)?;
        #[cfg(not(feature = "csweb"))]
        let runtime = {
            let beside = self.folder.as_ref().map(|folder| folder.join(native_name()));
            static OPENED: std::sync::Mutex<Vec<(PathBuf, &'static Runtime)>> =
                std::sync::Mutex::new(Vec::new());
            let open = |library: &Path| -> Result<&'static Runtime, String> {
                let mut opened = OPENED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some((_, runtime)) = opened.iter().find(|(path, _)| path == library) {
                    return Ok(*runtime);
                }
                let runtime: &'static Runtime = Box::leak(Box::new(Runtime::native(library)?));
                opened.push((library.to_owned(), runtime));
                Ok(runtime)
            };
            match beside.filter(|library| library.is_file()) {
                Some(library) => open(&library).map_err(refused)?,
                None if compiles => return Ok(None),
                // A phone's player: the game's library is where the system loads an app's own
                // code from (`frost export ios` and `android`), opened by the name it has there.
                // Which name is this phone's is not asked: the other's fails, and only when
                // both do is it said why each did, in the loader's own words.
                None => {
                    let tried: Vec<_> = PHONE.iter().map(|library| open(Path::new(library))).collect();
                    match tried.iter().find_map(|opened| opened.as_ref().ok()) {
                        Some(runtime) => *runtime,
                        None => {
                            let why: Vec<_> = tried.into_iter().filter_map(Result::err).collect();
                            return Err(refused(format!(
                                "the game has no `{}`, its scripts compiled ahead of time, which a game in C# is played with here, nor an app's that opens (on a phone: {}): export it again with `frost export`",
                                native_name(),
                                why.join("; ")
                            )));
                        }
                    }
                }
            }
        };
        let number = runtime.numbered(name);
        let same = number.is_some_and(|number| runtime.stamp(number).as_deref() == Some(stamp));
        match (number, same, compiles) {
            (Some(number), true, _) => Ok(Some((runtime, number))),
            (_, _, true) => Ok(None),
            (None, _, false) => Err(refused(format!(
                "`{}` has no {name}: export the game again with `frost export`",
                native_name()
            ))),
            (Some(_), false, false) => Err(refused(format!(
                "`{}` was compiled from another {name}, other libraries or other components than the game has now: export it again with `frost export`",
                native_name()
            ))),
        }
    }

    #[cfg(not(feature = "dotnet"))]
    fn compiled(&self, name: &str, _: &str) -> Result<Compiled, ScriptError> {
        Err(ScriptError::Csharp {
            script: name.to_owned(),
            line: None,
            column: None,
            message: "this program runs C# compiled ahead of time and compiles none".to_owned(),
        })
    }

    /// A script loaded under `number` in `runtime`, as the host keeps it.
    fn adopt(
        &mut self,
        name: &str,
        source: &str,
        (runtime, number): (&'static Runtime, i32),
        ahead: bool,
    ) -> Result<Script, ScriptError> {
        let (mut components, mut may) = (Vec::new(), Written::new());
        for (wanted, writes) in runtime.wants(number) {
            let Some((_, lending)) = self.known.iter().find(|(known, _)| *known == wanted) else {
                runtime.unload(number);
                let message =
                    format!("`Step` takes `{wanted}Columns`, and the game has no component `{wanted}`");
                return Err(ScriptError::Csharp {
                    script: name.to_owned(),
                    line: None,
                    column: None,
                    message,
                });
            };
            may.push(writes.and_then(|writes| {
                written(&lending.1, &writes.iter().map(String::as_str).collect::<Vec<_>>())
            }));
            components.push(lending.clone());
        }
        let refused = |message: String| {
            runtime.unload(number);
            ScriptError::Csharp { script: name.to_owned(), line: None, column: None, message }
        };
        // Code compiled ahead of time is loaded once for the program (a library, the page's
        // .NET), so a game loaded again finds the script's static fields as the game before
        // left them, where code compiled now starts anew: to its caches that is a put back,
        // and its `OnRestore` is called before anything else of it. The static fields of
        // its `[FusionCompile]` classes, which the world keeps, are put back before it next
        // runs to what they were before any step, as a world that keeps none asks.
        let again = ahead && adopted_before(runtime, number);
        if again {
            if let Err(thrown) = runtime.restore(number) {
                runtime.unload(number);
                return Err(threw(name, thrown, (self.folder.as_deref(), &self.libraries)));
            }
        }
        let mut kept = runtime.fresh(number).map_err(refused)?;
        let mut keeping = Keeping::new(name, &runtime.keeps(number), kept.numbers());
        if again {
            keeping.statics_stale();
        }
        let step_line =
            source.lines().position(|line| line.contains("static void Step(")).map_or(0, |at| at as u32 + 1);
        let version = self.versions.len() as u32;
        self.versions.push((name.to_owned(), std::rc::Rc::from(source), step_line));
        let written = may;
        Ok(Script {
            name: name.to_owned(),
            runtime,
            number,
            components,
            written,
            keeping,
            kept,
            version,
            ahead,
        })
    }

    /// The scripts that run compiled ahead of time, by name.
    pub fn ahead(&self) -> Vec<&str> {
        self.scripts.iter().filter(|script| script.ahead).map(|script| script.name.as_str()).collect()
    }
}

impl Drop for CsharpHost {
    /// Lets the scripts' code go: a game that starts again loads its scripts anew, and
    /// the runtime outlives every game.
    fn drop(&mut self) {
        for script in &self.scripts {
            script.runtime.unload(script.number);
        }
        #[cfg(feature = "dotnet")]
        let _ = compiled::let_go(self.units.take());
    }
}

/// Puts the world's random source back and does what a script asked of the world while it
/// ran: what each thing to come became, in the order made.
pub(crate) fn done(
    world: &mut World,
    calls: &mut Calls,
    script: &str,
    version: u32,
) -> Result<Vec<frost_core::Entity>, ScriptError> {
    if let Some(rng) = calls.rng.take() {
        *world.rng() = rng;
    }
    calls.coming = 0;
    calls.ordered();
    let tracking = world.tracking();
    let writer = |line| {
        tracking.then_some(frost_core::Writer {
            kind: frost_core::WriterKind::Script,
            a: CSHARP | version,
            b: line,
        })
    };
    calls::apply(world, &mut calls.changes, writer).map_err(|(line, message)| ScriptError::Runtime {
        script: script.to_owned(),
        line: Some(line as usize).filter(|line| *line > 0),
        message,
        entity: None,
        fault: None,
        library: None,
    })
}

/// What a script threw: its line and column when known, the file they are in as the
/// compiled script names it (a script the engine compiled as the game loaded says), and the message.
pub(crate) struct Thrown {
    pub(crate) line: Option<usize>,
    pub(crate) column: Option<u32>,
    pub(crate) file: Option<String>,
    pub(crate) message: String,
}

/// What a script threw, as the error a step stops with: its line, and its column as the
/// place on the line it failed; and the library of the game (`libraries`, in a game at
/// `folder`) the line is in, when it is not the script's own.
fn threw(script: &str, thrown: Thrown, (folder, libraries): Game<'_>) -> ScriptError {
    let fault = thrown.column.map(|column| Box::new(crate::Fault { column, nil: None }));
    #[cfg(feature = "dotnet")]
    let library =
        thrown.file.as_deref().and_then(|file| compiled::library_of(folder, libraries, script, file));
    #[cfg(not(feature = "dotnet"))]
    let library: Option<String> = {
        let _ = (&thrown.file, folder, libraries);
        None
    };
    ScriptError::Runtime {
        script: script.to_owned(),
        line: thrown.line,
        message: thrown.message,
        entity: None,
        fault,
        library: library.map(Box::new),
    }
}

/// Where a game is, and its C# libraries: what tells a library's line from the script's.
type Game<'a> = (Option<&'a Path>, &'a [(String, String)]);

/// A path as C takes it, or why it cannot be: one with a zero byte in it.
#[cfg(not(feature = "csweb"))]
pub(crate) fn c_path(text: &Path) -> Result<std::ffi::CString, String> {
    std::ffi::CString::new(text.to_string_lossy().as_bytes())
        .map_err(|_| format!("`{}` has a zero byte in it", slashed(text)))
}

/// A path as text, with `/` between its parts on every system: `frost_platform::slashed`
/// in small, because this crate is below the one that has it.
pub(crate) fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/")
}

/// Whether this program adopted script `number` of `runtime` before, and notes that it
/// has now: such a script's static fields are not a fresh program's.
fn adopted_before(runtime: &'static Runtime, number: i32) -> bool {
    static ADOPTED: std::sync::Mutex<Vec<(usize, i32)>> = std::sync::Mutex::new(Vec::new());
    let script = (std::ptr::from_ref(runtime) as usize, number);
    let mut adopted = ADOPTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let before = adopted.contains(&script);
    if !before {
        adopted.push(script);
    }
    before
}

/// What a script compiled ahead of time is compiled from, as 16 hex digits: the engine's
/// calls, the script, the project's C# libraries and the world's components, whose columns
/// a step is lent in the order the library was compiled for. A library whose stamp is not
/// this is not loaded.
pub(crate) fn stamp(name: &str, source: &str, libraries: &[(String, String)], schema: &str) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |text: &str| {
        for byte in text.bytes().chain([0]) {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    add(&format!("frost csharp ABI {} {} calls, managed writes 96", calls::ABI, calls::COUNT));
    add(name);
    add(source);
    for (library, text) in libraries {
        add(library);
        add(text);
    }
    add(schema);
    format!("{hash:016x}")
}
