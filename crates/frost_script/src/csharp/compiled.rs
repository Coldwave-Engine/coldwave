//! A C# script compiled now, with the .NET SDK on the machine, and loaded into the .NET
//! runtime inside this process: what `frost` does with the `dotnet` feature. See the top of
//! `csharp.rs`.
//!
//! ONCE FOR EACH TEXT. What a compile leaves is kept by everything it was made from
//! (`kept.rs`, `frost-csharp/scripts/kept/KEY`), and found there with no lock: two versions
//! of a game, two copies of it and two versions of `frost` lie side by side in one cache, and
//! each script of each is compiled once. Only who wants the very same compile while it is
//! made waits for it ([`made`]).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::kept::{self, Key};
use super::sdk::{alone, arguments, defined, errors, left_behind, start, work, Started};
use super::server::served;
use super::{slashed, CsharpHost, RUNTIME};
use crate::ScriptError;

/// Where the library `library` is written to be compiled with the script `name`, whose copy
/// is in `copied`: where it is from the script's folder when it is under it, and in a
/// folder of the copy's own otherwise.
fn placed(name: &str, library: &str, copied: &Path) -> PathBuf {
    let home = Path::new(name).parent().unwrap_or(Path::new(""));
    match Path::new(library).strip_prefix(home).ok().filter(|under| !under.starts_with("..")) {
        Some(under) => copied.join(under),
        None => copied.join("_libraries").join(library.replace(['/', '\\', ':'], "_")),
    }
}

/// What a compile is made from, as 16 hex digits: each part, and where one ends.
pub(super) fn compile_key(parts: &[&[u8]]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in parts.iter().flat_map(|part| part.iter().copied().chain([0])) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    format!("{hash:016x}")
}

/// Where scripts are kept (`kept.rs`), and in `making` the folder each key is compiled in,
/// which leaves the copy its symbols name there where they name no file of a game.
fn scripts() -> PathBuf {
    work().join("scripts")
}

/// The library of `libraries` that `file` is, as the script `name` of the game in `folder`
/// was compiled with it and its symbols name it: the copy, or the game's own file where
/// the compiler was told its folder ([`named`]). None for the script's own.
pub(super) fn library_of(
    folder: Option<&Path>,
    libraries: &[(String, String)],
    name: &str,
    file: &str,
) -> Option<String> {
    let file = file.replace('\\', "/");
    // From the script's folder in the game, or from the copy in whichever folder it was made.
    let real = folder.and_then(|folder| Some(format!("{}/", slashed(folder.join(name).parent()?))));
    let copies = format!("{}/", slashed(&scripts().join("making")));
    let copied = || Some(file.strip_prefix(&copies)?.split_once("/source/")?.1);
    let from = real.as_ref().and_then(|real| file.strip_prefix(real)).or_else(copied)?;
    let is = |library: &&String| slashed(&placed(name, library, Path::new(""))) == from;
    libraries.iter().map(|(library, _)| library).find(is).cloned()
}

/// What this process compiled each script with last (its [`Job`], the source left out): what
/// [`CsharpHost::compile_saved`] compiles it with when it is saved.
static GAME: Mutex<Vec<Job>> = Mutex::new(Vec::new());
/// The scripts compiled as they were saved, before the game asked for them: each one's
/// name, source and how long its compile took, which the game's compile that finds it made
/// says as its own.
static SAVED: Mutex<Vec<(String, String, Duration)>> = Mutex::new(Vec::new());

impl CsharpHost {
    /// Compiles a script the moment it is saved, on the caller's thread (`frost dev`'s
    /// watch, [`frost_platform::Watcher`]), as the game's next frame will ask for it: that
    /// compile then finds it made (a compile is a function of what it reads: see `made`),
    /// and the frame is not held up by it; the game plays on meanwhile. With what this
    /// process compiled that script with last; nothing before it compiled it. It is
    /// only a head start: what the game compiles is keyed by everything it is made from, so
    /// one made from other libraries, components or settings is never taken. How long it
    /// took, when it compiled.
    pub fn compile_saved(name: &str, source: &str) -> Option<Duration> {
        let Some(Ok(started)) = RUNTIME.get() else { return None };
        let game = GAME.lock().unwrap_or_else(PoisonError::into_inner);
        let game = game.iter().find(|job| job.name == name).cloned()?;
        super::warm::stop();
        let began = Instant::now();
        made(started, &Job { source: source.to_owned(), ..game }).ok()?.whole.ok()?;
        let took = began.elapsed();
        let mut saved = SAVED.lock().unwrap_or_else(PoisonError::into_inner);
        saved.retain(|(known, _, _)| known != name);
        saved.push((name.to_owned(), source.to_owned(), took));
        Some(took)
    }

    /// Keeps what the script `name` is compiled with now, for [`CsharpHost::compile_saved`].
    fn compiling_with(&self, name: &str) {
        let mut game = GAME.lock().unwrap_or_else(PoisonError::into_inner);
        game.retain(|job| job.name != name);
        game.push(self.job(name, ""));
    }

    /// Rebuilds loaded scripts for a debugger, keeping world state and future reloads
    /// in Debug mode. The standalone host defaults to Debug; sessions choose Release.
    pub fn debug(&mut self) -> Result<(), ScriptError> {
        self.debugging = true;
        if !self.optimised && self.scripts.iter().all(|script| !script.ahead) {
            return Ok(());
        }
        self.optimised = false;
        let sources: Vec<_> = self
            .scripts
            .iter()
            .map(|script| {
                let (name, source, _) = &self.versions[script.version as usize];
                (name.clone(), source.clone())
            })
            .collect();
        for (name, source) in sources {
            self.reload(&name, &source)?;
        }
        Ok(())
    }

    /// What compiling the script `name` from `source` takes, as plain data another thread
    /// can be handed: [`made`] compiles it.
    fn job(&self, name: &str, source: &str) -> Job {
        Job {
            name: name.to_owned(),
            source: source.to_owned(),
            schema: self.schema.clone(),
            libraries: self.libraries.clone(),
            optimised: self.optimised,
            folder: self.folder.clone(),
            web: false,
        }
    }

    /// The script `name` saved as `source`, compiled for a page's .NET runtime as `frost export
    /// web` compiles it (`FROST_WEB`), for `frost dev --web` to send the open tabs: the stamp the
    /// page's engine finds it by, and the assembly. The script compiled for this process first,
    /// which says what is wrong with it.
    pub fn web_compiled(&self, name: &str, source: &str) -> Result<(String, Vec<u8>), ScriptError> {
        // Made already when the host compiles for pages ([`CsharpHost::compile_for_page`]): found again.
        super::warm::stop();
        let failed = |message: String| ScriptError::Dotnet { script: name.to_owned(), message };
        let started = RUNTIME.get_or_init(start).as_ref().map_err(|message| failed(message.clone()))?;
        let job = Job { web: true, optimised: true, folder: None, ..self.job(name, source) };
        let made = made(started, &job).map_err(failed)?.whole.map_err(failed)?;
        Ok((super::stamp(name, source, &self.libraries, &self.schema), made.code))
    }

    /// Compiles each script for a page's .NET beside each compile for this process from now
    /// on, at once (`frost dev --web`, whose tabs are sent each saved script): the save then
    /// costs the slower of the two compiles, not both.
    pub fn compile_for_page(&mut self, on: bool) {
        self.for_page = on;
    }

    /// Compiles every script of `scripts` that is not compiled already, at once through the
    /// compiler's server, each kept as [`CsharpHost::compiled`] would: that
    /// then finds each compiled, and loads them one by one in the game's order. A game of
    /// many scripts starts in the time of its slowest compile, not of all of them added up
    /// (measured: 24 scripts, 9.6 s one after another). The same arguments make the same
    /// bytes (`-deterministic+`), and each script keeps its own cache key. What does not
    /// compile here is compiled again there, which says why.
    pub(super) fn compile_all(&self, scripts: &[(String, String)]) {
        let Some(Ok(started)) = RUNTIME.get() else { return };
        let _span = frost_profile::span("compile.dotnet");
        scripts.iter().for_each(|(name, _)| self.compiling_with(name));
        let jobs: Vec<Job> = scripts.iter().map(|(name, source)| self.job(name, source)).collect();
        // The engine's library first, once: every script is compiled against it.
        let _ = unit(started);
        // The server compiles each on a thread of its own; this many at once is what a
        // laptop's cores take without the compiles slowing each other.
        let at_once = std::thread::available_parallelism().map_or(4, |cores| cores.get()).clamp(2, 8);
        for some in jobs.chunks(at_once) {
            std::thread::scope(|scope| {
                for job in some {
                    scope.spawn(move || made(started, job));
                }
            });
        }
    }

    /// Compiles `source` and loads it into the runtime: the runtime, the script's number
    /// in it, and what the compile warned of ([`left_behind`]).
    pub(super) fn compiled(&self, name: &str, source: &str) -> Result<super::Compiled, ScriptError> {
        let missing =
            |message: &String| ScriptError::Dotnet { script: name.to_owned(), message: message.clone() };
        let started = RUNTIME.get_or_init(start).as_ref().map_err(missing)?;
        // A save: what warms the compiler stops at once, so this compile has it alone.
        super::warm::stop();
        let began = std::time::Instant::now();
        // For `frost dev --web`, the page's compile beside this one, at once: what
        // [`CsharpHost::web_compiled`] then finds made.
        let job = self.job(name, source);
        let page = Job { web: true, optimised: true, folder: None, ..self.job(name, source) };
        let compiling = frost_profile::span("compile.dotnet");
        let made = std::thread::scope(|scope| {
            let _beside = self.for_page.then(|| scope.spawn(|| made(started, &page)));
            made(started, &job)
        });
        drop(compiling);
        let made = made.map_err(|message| missing(&message))?;
        self.compiling_with(name);
        // Compiled as it was saved, a moment ago: that compile's time is this one's.
        let saved = {
            let mut saved = SAVED.lock().unwrap_or_else(PoisonError::into_inner);
            let at = saved.iter().position(|(known, _, _)| known == name);
            at.map(|at| saved.remove(at)).filter(|(_, was, _)| made.reused && was == source)
        };
        self.compile_took.set(Some(saved.map_or_else(|| began.elapsed(), |(_, _, took)| took)));
        let Made { file, libraries, extra, whole, unit, .. } = made;
        let whole = match whole {
            Ok(whole) => whole,
            Err(output) => return Err(refusals(name, &file, &libraries, &output)),
        };
        let refused = |message: String| ScriptError::Csharp {
            script: name.to_owned(),
            line: None,
            column: None,
            message,
        };
        let unit = match &unit {
            Some(made) => self.loaded_unit(started, made).map_err(refused)?,
            None => -1,
        };
        let number = {
            let _span = frost_profile::span("compile.dotnet.load");
            started.runtime.load(&whole.code, &whole.symbols, unit).map_err(refused)?
        };
        // Kept for what warms the compiler: the next compile of this game is this one's like.
        super::warm::like(&file, extra);
        let warned = left_behind(name, &slashed(&file), &libraries, &whole.said);
        Ok((&started.runtime, number, warned))
    }
}

/// What the compiler refused the script `name` for, compiled as `file` with `libraries`: every
/// error it found, the script's own first and then each library's in the project's order; in a
/// file the engine's own refusals (`CW`, which say what to write) before the compiler's, which
/// often follow from one, then by line: the same list every run, where the compiler writes them
/// in whichever order its threads end.
fn refusals(name: &str, file: &Path, libraries: &[(String, String)], output: &str) -> ScriptError {
    let (own, mut said) = (slashed(file), errors(output));
    let library = |file: &Option<String>| libraries.iter().position(|(at, _)| Some(at) == file.as_ref());
    said.sort_by_key(|said| {
        let file = match (&said.file, library(&said.file)) {
            (Some(file), _) if *file == own => 0,
            (_, Some(at)) => 1 + at,
            (file, None) => usize::MAX - usize::from(file.is_some()),
        };
        (file, !said.message.starts_with("CW"), said.line, said.column)
    });
    let unshown = said.len().saturating_sub(crate::error::MOST_ERRORS);
    let mut each = said.into_iter().take(crate::error::MOST_ERRORS).map(|said| {
        let (line, column, message) = (said.line, said.column, said.message);
        // An error in a library is that file's, at its own line.
        match library(&said.file) {
            Some(at) => {
                let library = libraries[at].1.clone();
                let error = Box::new(crate::LibraryError { library, line, column, message });
                ScriptError::CsharpLibrary { script: name.to_owned(), error }
            }
            None => ScriptError::Csharp { script: name.to_owned(), line, column, message },
        }
    });
    let first = each.next().expect("a compile that failed says at least one thing");
    let also: Vec<ScriptError> = each.collect();
    match also.is_empty() {
        true => first,
        false => ScriptError::CsharpSeveral { first: Box::new(first), also, unshown },
    }
}

/// What tells the compiler to name the game's own file in a script's symbols, in
/// place of the copy in `copied` it compiles: nothing when the game's folder (`folder`)
/// is not known, or is one the compiler's option cannot spell (a `,` or a `=` in its name).
/// Only the copy's folder is given this name: the symbols' own file has another ([`renamed`]).
fn named(folder: Option<&Path>, name: &str, copied: &Path) -> Option<String> {
    let real = folder?.join(name);
    let (real, copied) = (slashed(real.parent()?), slashed(copied));
    if [&real, &copied].iter().any(|path| path.contains([',', '='])) {
        return None;
    }
    Some(format!("-pathmap:{copied}/={real}/"))
}

/// What tells the compiler to write `to` wherever it would name what is under `from`; of two
/// that a file is under, the longer is taken. A `,` and a `=` are spelled twice.
fn renamed(from: &Path, to: &Path) -> String {
    let spelled = |folder: &Path| slashed(folder).replace(',', ",,").replace('=', "==");
    format!("-pathmap:{}/={}/", spelled(from), spelled(to))
}

/// What compiling one script takes: see [`CsharpHost::job`].
#[derive(Clone)]
struct Job {
    name: String,
    source: String,
    schema: String,
    libraries: Vec<(String, String)>,
    optimised: bool,
    /// The game's folder, for the symbols to name its own files ([`named`]).
    folder: Option<PathBuf>,
    /// For a page's runtime, not this process's: see [`CsharpHost::web_compiled`].
    web: bool,
}

/// What a compile leaves.
struct Whole {
    code: Vec<u8>,
    symbols: Vec<u8>,
    /// What the compiler printed though it compiled: warnings, or nothing.
    said: String,
}

impl Whole {
    /// The files [`Whole::read`] reads, by their names in the folder compiled in and kept.
    const FILES: [&str; 3] = ["script.dll", "script.pdb", "script.txt"];

    fn read(folder: &Path) -> Option<Self> {
        let [code, symbols, said] = Self::FILES.map(|file| fs::read(folder.join(file)).ok());
        Some(Self { code: code?, symbols: symbols?, said: String::from_utf8(said?).ok()? })
    }
}

/// One script compiled, or refused.
struct Made {
    /// The copy compiled, as the compiler names it.
    file: PathBuf,
    /// Each library, as the compiler names its copy, with its name in the project.
    libraries: Vec<(String, String)>,
    /// What the compiler is told besides the file and where to write.
    extra: Vec<String>,
    /// What the compile left, or what the compiler printed of a script that did not compile.
    whole: Result<Whole, String>,
    /// Found made already, from the same of everything.
    reused: bool,
    /// The engine's library it was compiled against (none for a page's: see [`Job::web`]).
    unit: Option<Unit>,
}

/// The engine's library for C#, compiled once for this engine and SDK (the generator's
/// `FROST_UNIT`): every script this process runs is compiled against it (`FROST_USES_UNIT`)
/// and loaded against one load of it for its world (`Host.cs`'s `LoadUnit`), so the library
/// is compiled and JIT-compiled once, not once a script. The game's own libraries and the
/// columns of its schema are still compiled into each script, so a library's static field is
/// still one a script. A page's compile (`frost dev --web`) and every export compile the
/// library into each script as before.
#[derive(Clone)]
pub(super) struct Unit {
    /// What it is made from, as [`compile_key`] says: the same key is the same library.
    key: String,
    pub(super) assembly: PathBuf,
    symbols: PathBuf,
}

/// The unit for a game of this schema, compiled now or found compiled, in its folder of the
/// cache (`units/KEY`). An error is what the compiler printed, or what could not be written.
pub(super) fn unit(started: &Started) -> Result<Unit, String> {
    let defines = format!("-define:{};FROST_JIT;FROST_UNIT", defined(started.major));
    let extra = [
        "-unsafe+".to_owned(),
        defines,
        "-features:InterceptorsNamespaces=Coldwave.Generated".to_owned(),
        "-optimize+".to_owned(),
        format!("-analyzer:{}", slashed(&started.generator)),
    ];
    let nowhere = Path::new("");
    let key = compile_key(&[
        &kept::known(&started.references),
        slashed(&started.compiler).as_bytes(),
        slashed(&started.generator).as_bytes(),
        arguments(&started.references, nowhere, nowhere, &extra).join("\n").as_bytes(),
    ]);
    let folder = work().join("units").join(&key);
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
    let (assembly, symbols) = (folder.join("Coldwave.Unit.dll"), folder.join("Coldwave.Unit.pdb"));
    let made = Unit { key, assembly: assembly.clone(), symbols: symbols.clone() };
    // Written last, whole: its presence says the folder is, and nothing in it changes then.
    let stamp = folder.join("stamp.txt");
    let whole = || stamp.is_file() && assembly.is_file() && symbols.is_file();
    if whole() {
        return Ok(made);
    }
    fs::create_dir_all(&folder).map_err(wrote)?;
    let _alone = alone(&folder, "the engine's library for C#")?;
    if whole() {
        return Ok(made);
    }
    let source = folder.join("unit.cs");
    fs::write(&source, "// The engine's library for C#, compiled once: the generator writes it.\n")
        .map_err(wrote)?;
    served(started, &assembly, &source, &extra)?;
    fs::write(&stamp, &made.key).map_err(wrote)?;
    Ok(made)
}

/// Lets a world's units go, once its scripts have been ([`super::CsharpHost`]'s drop): how
/// many collections each took, -1 for one still held (by an object kept outside its world).
pub(super) fn let_go(units: Vec<(String, i32)>) -> Vec<i32> {
    let Some(Ok(started)) = RUNTIME.get() else { return Vec::new() };
    units.into_iter().map(|(_, unit)| started.runtime.unload(unit)).collect()
}

impl CsharpHost {
    /// The number this world loaded the unit `made` by, loading it the first time.
    fn loaded_unit(&self, started: &Started, made: &Unit) -> Result<i32, String> {
        if let Some((_, number)) = self.units.borrow().iter().find(|(key, _)| *key == made.key) {
            return Ok(*number);
        }
        let read = |file: &Path| {
            fs::read(file).map_err(|error| format!("`{}` could not be read: {error}", slashed(file)))
        };
        // `Host.cs`'s `Unit`: loaded as the unit, not as a script.
        let number = started.runtime.load(&read(&made.assembly)?, &read(&made.symbols)?, -2)?;
        self.units.borrow_mut().push((made.key.clone(), number));
        Ok(number)
    }
}

/// What the compiler is told to compile a [`Job`] in one folder.
struct Told {
    /// The folder the script and its libraries are copied into, to itself, so that it alone can
    /// be given the name of the game's own ([`named`]).
    copied: PathBuf,
    file: PathBuf,
    /// The script is the game's own writing whatever it says of itself: a first line of
    /// `// <auto-generated/>` is otherwise believed, and then nothing checks the file.
    own: PathBuf,
    schema: PathBuf,
    /// Which of the files are libraries, for what the engine writes into the script: a
    /// `Step` of one is not the script's (`Generator.cs`).
    brought: PathBuf,
    /// Where each library is copied, and its name in the project.
    libraries: Vec<(String, String)>,
    extra: Vec<String>,
}

impl Told {
    /// To compile in `folder` what is then kept in `kept`. A debugger finds the symbols by the
    /// name the compiled script holds for them, so that is the name they have where they are
    /// kept: with the name they were compiled under, no breakpoint in a script ever bound.
    fn new(started: &Started, job: &Job, unit: Option<&Unit>, folder: &Path, kept: &Path) -> Self {
        let name = job.name.as_str();
        let copied = folder.join("source");
        let file = copied.join(Path::new(name).file_name().unwrap_or(name.as_ref()));
        let (own, schema, brought) =
            (copied.join(".editorconfig"), folder.join("schema.txt"), folder.join("libraries.txt"));
        let extra = [
            "-unsafe+".to_owned(),
            // What the SDK defines for a shipped build of this .NET, so that code under `#if`
            // plays here as exported (`sdk::defined`), and the engine's own symbol.
            format!(
                "-define:{};{}",
                defined(started.major),
                match (job.web, unit) {
                    (true, _) => "FROST_WEB",
                    (false, Some(_)) => "FROST_JIT;FROST_USES_UNIT",
                    (false, None) => "FROST_JIT",
                }
            ),
            "-features:InterceptorsNamespaces=Coldwave.Generated".to_owned(),
            format!("-analyzerconfig:{}", slashed(&own)),
            // Release for play; Debug for a debugger, whose sequence points must also
            // distinguish index-out-of-range throws within one function.
            if job.optimised { "-optimize+" } else { "-optimize-" }.to_owned(),
            format!("-analyzer:{}", slashed(&started.generator)),
            format!("-additionalfile:{}", slashed(&schema)),
        ];
        // The copy keeps its name where it has none of the game's: it stays where it is.
        let named = named(job.folder.as_deref(), name, &copied).unwrap_or_else(|| renamed(&copied, &copied));
        let mut extra: Vec<String> = extra.into_iter().chain([renamed(folder, kept), named]).collect();
        extra.extend(unit.map(|unit| format!("-r:{}", slashed(&unit.assembly))));
        // The project's C# libraries, compiled into the script beside it: each where it is
        // from the script's folder when it is under it, so that its symbols name the game's
        // own file too, and in a folder of the copy's own otherwise.
        let placed =
            |(library, _): &(String, String)| (slashed(&placed(name, library, &copied)), library.clone());
        let libraries: Vec<(String, String)> = job.libraries.iter().map(placed).collect();
        // In the order every route compiles them (`ship::compile_order`): the script is the
        // compiler's source, which it is handed last.
        let order = super::ship::compile_order(slashed(&file), libraries.iter().map(|(at, _)| at.clone()));
        extra.extend(order.iter().take(order.len() - 1).cloned());
        extra.push(format!("-additionalfile:{}", slashed(&brought)));
        Self { copied, file, own, schema, brought, libraries, extra }
    }

    /// Writes what the compiler reads in the folder.
    fn write(&self, job: &Job) -> std::io::Result<()> {
        fs::create_dir_all(&self.copied)?;
        fs::write(&self.file, &job.source)?;
        fs::write(&self.schema, &job.schema)?;
        fs::write(&self.own, "root = true\n[*.cs]\ngenerated_code = false\n")?;
        for ((at, _), (_, text)) in self.libraries.iter().zip(&job.libraries) {
            fs::create_dir_all(Path::new(at).parent().unwrap_or(&self.copied))?;
            fs::write(at, text)?;
        }
        let list: Vec<&str> = self.libraries.iter().map(|(at, _)| at.as_str()).collect();
        fs::write(&self.brought, list.join("\n"))
    }
}

/// Compiles `job`, or finds it compiled: a compile is a function of what it reads, so a game
/// started again, a script saved unchanged and one saved as it once was do not wait for one.
/// An error is what could not be written; what does not compile is not kept.
fn made(started: &Started, job: &Job) -> Result<Made, String> {
    // Against the unit, but a page's compile, which has the library in it.
    let unit = if job.web { None } else { Some(unit(started)?) };
    let told = |folder: &Path, kept: &Path| Told::new(started, job, unit.as_ref(), folder, kept);
    // All the compiler reads, and all it is told, as if it were compiled in no folder.
    let mut key = Key::new();
    for part in [&job.name, &job.source, &job.schema, &slashed(&started.compiler)] {
        key.add(part.as_bytes());
    }
    key.add(&kept::known(&started.references));
    key.add(unit.as_ref().map_or(&[][..], |unit| unit.key.as_bytes()));
    let nowhere = Path::new("");
    for said in arguments(&started.references, nowhere, nowhere, &told(nowhere, nowhere).extra) {
        key.add(said.as_bytes());
    }
    for (library, text) in &job.libraries {
        key.add(library.as_bytes()).add(text.as_bytes());
    }
    let (scripts, key) = (scripts(), key.text());
    let folder = scripts.join("making").join(&key);
    let told = told(&folder, &kept::place(&scripts, &key));
    let found = || kept::found(&scripts, &key).and_then(|kept| Whole::read(&kept));
    let (mut whole, mut reused) = (found().map(Ok), true);
    if whole.is_none() {
        let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
        fs::create_dir_all(&folder).map_err(wrote)?;
        // One at a time for the very same compile: the next finds what the first kept.
        let _alone = alone(&folder, &format!("`{}`", job.name))?;
        whole = found().map(Ok);
        if whole.is_none() {
            reused = false;
            told.write(job).map_err(wrote)?;
            let library = folder.join(Whole::FILES[0]);
            whole = Some(served(started, &library, &told.file, &told.extra).and_then(|_| {
                kept::store_up_to(kept::SCRIPTS, &scripts, &folder, &key, &library, &Whole::FILES);
                Whole::read(&folder)
                    .ok_or_else(|| format!("the compiler left nothing in `{}`", slashed(&folder)))
            }));
            Whole::FILES.iter().for_each(|file| drop(fs::remove_file(folder.join(file))));
        }
    }
    let whole = whole.expect("found or compiled");
    Ok(Made { file: told.file, libraries: told.libraries, extra: told.extra, whole, reused, unit })
}

#[cfg(test)]
mod tests {
    use super::{let_go, CsharpHost, RUNTIME};

    /// A script saved fifty times shares its world's one unit with every version of itself:
    /// each old script's code is let go (W0311 never said), the unit is loaded once, and it is
    /// let go with its world.
    #[test]
    fn a_world_s_unit_is_loaded_once_for_fifty_saves_and_let_go_with_it() {
        let step = |n: usize| {
            format!("using Coldwave;\npublic static class Go {{ public static void Step(float dt) {{ int x = {n}; }} }}\n")
        };
        let mut world = frost_core::World::new();
        let mut host = CsharpHost::new();
        let loaded = host.load("go.cs", &step(0)).and_then(|()| host.settle(&mut world));
        if loaded.is_err() && RUNTIME.get().is_none_or(Result::is_err) {
            return println!(
                "SKIPPED a_world_s_unit_is_loaded_once_for_fifty_saves_and_let_go_with_it: no .NET SDK"
            );
        }
        loaded.unwrap();
        for n in 1..=50 {
            host.reload("go.cs", &step(n)).unwrap();
            host.step(&mut world, 1.0 / 60.0).unwrap();
            assert!(host.warnings().iter().all(|said| !said.starts_with("W0311")), "{:?}", host.warnings());
        }
        let units = host.units.take();
        assert_eq!(units.len(), 1, "one unit for the world: {units:?}");
        drop(host);
        let collected = let_go(units);
        assert!(collected.iter().all(|took| *took >= 0), "the unit was held after its world: {collected:?}");
    }

    /// What a debugger goes by, asked of the compiled script itself: the file its symbols are
    /// in, whether it was compiled now or found kept, and in them the game's own file, of each
    /// of two copies of one game. A debugger's compile is not the one the game plays with.
    #[test]
    fn a_script_names_its_symbols_where_they_are_kept_and_they_name_its_own_game() {
        // The symbols' file as the code names it: after `RSDS`, an id of 16 bytes and an age of 4.
        let symbols_of = |code: &[u8]| {
            let at = code.windows(4).position(|four| four == b"RSDS").expect("it names its symbols") + 24;
            let long = code[at..].iter().position(|byte| *byte == 0).unwrap();
            std::path::PathBuf::from(String::from_utf8(code[at..at + long].to_vec()).unwrap())
        };
        let mut world = frost_core::World::new();
        let mut host = CsharpHost::new();
        let text =
            "using Coldwave;\npublic static class Go { public static void Step(float dt) { int x = 1; } }\n";
        let loaded = host.load("go.cs", text).and_then(|()| host.settle(&mut world));
        let Some(Ok(started)) = RUNTIME.get() else {
            return println!(
                "SKIPPED a_script_names_its_symbols_where_they_are_kept_and_they_name_its_own_game: no .NET SDK"
            );
        };
        loaded.unwrap();
        let games = ["one", "other"].map(|game| format!("{game}_copy_{}", std::process::id()));
        let mut places = std::collections::BTreeSet::new();
        for game in &games {
            for optimised in [false, true] {
                let folder = Some(std::env::temp_dir().join(game));
                let job = super::Job { folder, optimised, ..host.job("go.cs", text) };
                for reused in [false, true] {
                    let made = super::made(started, &job).unwrap();
                    assert_eq!(made.reused, reused, "{game}, optimised {optimised}");
                    let Ok(super::Whole { code, symbols, .. }) = made.whole else { panic!("it compiled") };
                    let place = symbols_of(&code);
                    assert!(std::fs::read(&place).is_ok_and(|kept| kept == symbols), "{place:?}");
                    let names =
                        |game: &String| symbols.windows(game.len()).any(|name| name == game.as_bytes());
                    assert_eq!(games.each_ref().map(names), games.each_ref().map(|other| other == game));
                    places.insert(place);
                }
            }
        }
        assert_eq!(places.len(), 4, "each copy's, for a debugger and for play: {places:?}");
    }
}
