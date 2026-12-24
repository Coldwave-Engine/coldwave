//! A C# script compiled now, with the .NET SDK on the machine, and loaded into the .NET
//! runtime inside this process: what `frost` does with the `dotnet` feature. See the top of
//! `csharp.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::sdk::{alone, defined, errors, left_behind, start, work, Started};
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
fn compile_key(parts: &[&[u8]]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in parts.iter().flat_map(|part| part.iter().copied().chain([0])) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    format!("{hash:016x}")
}

/// The folder the script `name` is copied into to be compiled.
fn copy_of(name: &str) -> PathBuf {
    copy_for(name, false)
}

/// The same, for a page's runtime when `web` (`frost dev --web`): a folder of its own.
fn copy_for(name: &str, web: bool) -> PathBuf {
    let scripts = if web { "scripts-web" } else { "scripts" };
    work().join(scripts).join(name.replace(['/', '\\', ':'], "_")).join("source")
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
    let (copied, file) = (copy_of(name), file.replace('\\', "/"));
    let real = folder.and_then(|folder| folder.join(name).parent().map(Path::to_owned));
    let is = |library: &&String| {
        let at = placed(name, library, &copied);
        let named = real.as_ref().and_then(|real| Some(real.join(at.strip_prefix(&copied).ok()?)));
        slashed(&at) == file || named.is_some_and(|named| slashed(&named) == file)
    };
    libraries.iter().map(|(library, _)| library).find(is).cloned()
}

/// What this process compiled each script with last (its [`Job`], the source left out), and
/// its game's folder: what [`CsharpHost::compile_saved`] compiles it with when it is saved.
static GAME: Mutex<Vec<(Job, Option<PathBuf>)>> = Mutex::new(Vec::new());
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
        let (game, folder) = GAME
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .find(|(job, _)| job.name == name)
            .cloned()?;
        super::warm::stop();
        let began = Instant::now();
        let named = named(folder.as_deref(), name, &copy_of(name));
        let job = Job { source: source.to_owned(), named, ..game };
        made(started, &job).ok()?.printed.ok()?;
        let took = began.elapsed();
        let mut saved = SAVED.lock().unwrap_or_else(PoisonError::into_inner);
        saved.retain(|(known, _, _)| known != name);
        saved.push((name.to_owned(), source.to_owned(), took));
        Some(took)
    }

    /// Keeps what the script `name` is compiled with now, for [`CsharpHost::compile_saved`].
    fn compiling_with(&self, name: &str) {
        let mut game = GAME.lock().unwrap_or_else(PoisonError::into_inner);
        game.retain(|(job, _)| job.name != name);
        game.push((Job { named: None, ..self.job(name, "") }, self.folder.clone()));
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
            named: named(self.folder.as_deref(), name, &copy_of(name)),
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
        let job = Job { web: true, optimised: true, named: None, ..self.job(name, source) };
        let made = made(started, &job).map_err(failed)?;
        if let Err(printed) = made.printed {
            return Err(failed(printed));
        }
        let assembly = fs::read(&made.assembly)
            .map_err(|error| failed(format!("`{}` could not be read: {error}", slashed(&made.assembly))))?;
        Ok((super::stamp(name, source, &self.libraries, &self.schema), assembly))
    }

    /// Compiles each script for a page's .NET beside each compile for this process from now
    /// on, at once (`frost dev --web`, whose tabs are sent each saved script): the save then
    /// costs the slower of the two compiles, not both.
    pub fn compile_for_page(&mut self, on: bool) {
        self.for_page = on;
    }

    /// Compiles every script of `scripts` that is not compiled already, at once through the
    /// compiler's server, each into its own folder as [`CsharpHost::compiled`] would: that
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
        let page = Job { web: true, optimised: true, named: None, ..self.job(name, source) };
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
        let Made { file, libraries, assembly, symbols, extra, printed, alone, unit, .. } = made;
        if let Err(output) = &printed {
            // Every error the compiler found, the script's own first and then each
            // library's in the project's order; in a file the engine's own refusals (`CW`,
            // which say what to write) before the compiler's, which often follow from
            // one, then by line: the same list every run, where the compiler writes them
            // in whichever order its threads end.
            let (own, mut said) = (slashed(&file), errors(output));
            let library =
                |file: &Option<String>| libraries.iter().position(|(at, _)| Some(at) == file.as_ref());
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
            return Err(match also.is_empty() {
                true => first,
                false => ScriptError::CsharpSeveral { first: Box::new(first), also, unshown },
            });
        }
        let read = |file: &Path| {
            fs::read(file)
                .map_err(|error| missing(&format!("`{}` could not be read: {error}", slashed(file))))
        };
        let (code, lines) = (read(&assembly)?, read(&symbols)?);
        drop(alone);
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
            started.runtime.load(&code, &lines, unit).map_err(refused)?
        };
        // Kept for what warms the compiler: the next compile of this game is this one's like.
        super::warm::like(&file, extra);
        let warned = left_behind(name, &slashed(&file), &libraries, &printed.unwrap_or_default());
        Ok((&started.runtime, number, warned))
    }
}

/// What tells the compiler to name the game's own file in a script's symbols, in
/// place of the copy in `copied` it compiles: nothing when the game's folder (`folder`)
/// is not known, or is one the compiler's option cannot spell (a `,` or a `=` in its name).
/// Only the copy's folder is renamed. What the engine writes into a script, and the
/// symbols' own file, keep the names of where they really are: a debugger finds the
/// symbols by the name the compiled script holds for them (measured: with that name
/// changed too, a breakpoint never bound).
fn named(folder: Option<&Path>, name: &str, copied: &Path) -> Option<String> {
    let real = folder?.join(name);
    let (real, copied) = (slashed(real.parent()?), slashed(copied));
    if [&real, &copied].iter().any(|path| path.contains([',', '='])) {
        return None;
    }
    Some(format!("-pathmap:{copied}/={real}/"))
}

/// What compiling one script takes: see [`CsharpHost::job`].
#[derive(Clone)]
struct Job {
    name: String,
    source: String,
    schema: String,
    libraries: Vec<(String, String)>,
    optimised: bool,
    /// What names the game's own file in the symbols ([`named`]).
    named: Option<String>,
    /// For a page's runtime, not this process's: see [`CsharpHost::web_compiled`].
    web: bool,
}

/// One script compiled, or refused, in its folder of the cache, which stays locked as long
/// as this is kept.
struct Made {
    /// The copy compiled, as the compiler names it.
    file: PathBuf,
    /// Each library, as the compiler names its copy, with its name in the project.
    libraries: Vec<(String, String)>,
    pub(super) assembly: PathBuf,
    symbols: PathBuf,
    /// What the compiler is told besides the file and where to write.
    extra: Vec<String>,
    /// What the compiler printed: an error when the script did not compile.
    printed: Result<String, String>,
    alone: fs::File,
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
    let key = compile_key(&[
        &fs::read(&started.references).unwrap_or_default(),
        slashed(&started.compiler).as_bytes(),
        slashed(&started.generator).as_bytes(),
        extra.join("\n").as_bytes(),
    ]);
    let folder = work().join("units").join(&key);
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
    fs::create_dir_all(&folder).map_err(wrote)?;
    let _alone = alone(&folder, "the engine's library for C#")?;
    let (assembly, symbols) = (folder.join("Coldwave.Unit.dll"), folder.join("Coldwave.Unit.pdb"));
    let made = Unit { key, assembly: assembly.clone(), symbols: symbols.clone() };
    // Written last, whole: its presence says the folder is.
    let stamp = folder.join("stamp.txt");
    if stamp.is_file() && assembly.is_file() && symbols.is_file() {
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

/// Compiles `job` into its script's folder of the cache, or finds it compiled there from
/// the same of everything. An error is what could not be written.
fn made(started: &Started, job: &Job) -> Result<Made, String> {
    let name = job.name.as_str();
    // The copy has a folder to itself, so that it alone can be given the name of the
    // game's own file: see `named`.
    let copied = copy_for(name, job.web);
    let folder = copied.parent().expect("the copy's folder is in the script's").to_owned();
    let file = copied.join(Path::new(name).file_name().unwrap_or(name.as_ref()));
    let (assembly, symbols, schema) =
        (folder.join("script.dll"), folder.join("script.pdb"), folder.join("schema.txt"));
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
    fs::create_dir_all(&copied).map_err(wrote)?;
    // From the source written to the compiled bytes read: another `frost`, or another
    // world of this one, may be compiling a script of the same name into this folder.
    let alone = alone(&folder, &format!("`{name}`"))?;
    // The script is the game's own writing whatever it says of itself: a first line of
    // `// <auto-generated/>` is otherwise believed, and then nothing checks the file.
    let own = copied.join(".editorconfig");
    fs::write(&file, &job.source)
        .and_then(|()| fs::write(&schema, &job.schema))
        .and_then(|()| fs::write(&own, "root = true\n[*.cs]\ngenerated_code = false\n"))
        .map_err(wrote)?;
    // Against the unit, but a page's compile, which has the library in it.
    let unit = if job.web { None } else { Some(unit(started)?) };
    let extra = [
        "-unsafe+".to_owned(),
        // What the SDK defines for a shipped build of this .NET, so that code under `#if`
        // plays here as exported (`sdk::defined`), and the engine's own symbol.
        format!(
            "-define:{};{}",
            defined(started.major),
            match (job.web, &unit) {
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
    let mut extra = extra.into_iter().chain(job.named.clone()).collect::<Vec<_>>();
    extra.extend(unit.iter().map(|unit| format!("-r:{}", slashed(&unit.assembly))));
    // The project's C# libraries, compiled into the script beside it: each where it is
    // from the script's folder when it is under it, so that its symbols name the game's
    // own file too, and in a folder of the copy's own otherwise.
    let mut libraries = Vec::new();
    for (library, text) in &job.libraries {
        let at = placed(name, library, &copied);
        if let Some(parent) = at.parent() {
            fs::create_dir_all(parent).map_err(wrote)?;
        }
        fs::write(&at, text).map_err(wrote)?;
        libraries.push((slashed(&at), library.clone()));
    }
    // In the order every route compiles them (`ship::compile_order`): the script is the
    // compiler's source, which it is handed last.
    let order = super::ship::compile_order(slashed(&file), libraries.iter().map(|(at, _)| at.clone()));
    extra.extend(order.iter().take(order.len() - 1).cloned());
    // Which of the files are libraries, for what the engine writes into the script: a
    // `Step` of one is not the script's (`Generator.cs`).
    let brought = folder.join("libraries.txt");
    let list: Vec<&str> = libraries.iter().map(|(at, _)| at.as_str()).collect();
    fs::write(&brought, list.join("\n")).map_err(wrote)?;
    extra.push(format!("-additionalfile:{}", slashed(&brought)));
    // A compile is a function of what it reads: the same again is the library already
    // here, so a game started again, or a script saved unchanged, does not wait for it.
    // The stamp names the library it vouches for by its bytes too: another program that
    // compiles a script of this name (a `frost` of another version) writes the library
    // and leaves the stamp, which then names other bytes.
    let (stamp, said) = (folder.join("stamp.txt"), assembly.with_extension("txt"));
    let key = compile_key(&[
        job.source.as_bytes(),
        job.schema.as_bytes(),
        &fs::read(&started.references).unwrap_or_default(),
        slashed(&started.compiler).as_bytes(),
        slashed(&started.generator).as_bytes(),
        extra.join("\n").as_bytes(),
        unit.as_ref().map_or(&[][..], |unit| unit.key.as_bytes()),
        job.libraries
            .iter()
            .map(|(library, text)| format!("{library}\n{text}\n"))
            .collect::<String>()
            .as_bytes(),
    ]);
    let made = || -> Option<String> {
        let files = [&assembly, &symbols, &said].map(|file| fs::read(file).ok());
        let [Some(code), Some(lines), Some(printed)] = files else { return None };
        Some(format!("{key} {}", compile_key(&[&code, &lines, &printed])))
    };
    let reused = made().is_some_and(|made| fs::read_to_string(&stamp).is_ok_and(|was| was == made));
    let printed = match reused {
        true => Ok(fs::read_to_string(&said).unwrap_or_default()),
        false => {
            // Gone while the library is written: a compile cut short keeps no stamp.
            let _ = fs::remove_file(&stamp);
            let printed = served(started, &assembly, &file, &extra);
            if let (Ok(_), Some(made)) = (&printed, made()) {
                fs::write(&stamp, made).map_err(wrote)?;
            }
            printed
        }
    };
    Ok(Made { file, libraries, assembly, symbols, extra, printed, alone, reused, unit })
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
}
