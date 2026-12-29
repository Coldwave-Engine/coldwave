//! The SDK's side of C# scripts: where .NET is on this machine, the engine's own C#
//! compiled with it once into a folder of the cache, the runtime started on that, and the
//! compiler run on one file.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use super::{server, slashed};
use crate::dotnet::Runtime;

/// The engine's own C#: what loads scripts, and what is written into each as it compiles.
const HOST: &str = include_str!("../../dotnet/Host.cs");
const GENERATOR: &str = include_str!("../../dotnet/Generator.cs");
/// What is compiled into one library with the generator: what every script is refused, and
/// Fusion, a file for each job: the walk, what is in it, what is said of what is not, the trees.
const BESIDE: [(&str, &str); 39] = [
    ("Owned.cs", include_str!("../../dotnet/Owned.cs")),
    ("Handles.cs", include_str!("../../dotnet/Handles.cs")),
    ("Written.cs", include_str!("../../dotnet/Written.cs")),
    ("Scripts.Refusals.cs", include_str!("../../dotnet/Scripts.Refusals.cs")),
    ("Rules.Unreplayable.cs", include_str!("../../dotnet/Rules.Unreplayable.cs")),
    ("Scripts.Threads.cs", include_str!("../../dotnet/Scripts.Threads.cs")),
    ("Fusion.Walk.cs", include_str!("../../dotnet/Fusion.Walk.cs")),
    ("Fusion.Allowed.cs", include_str!("../../dotnet/Fusion.Allowed.cs")),
    ("Fusion.Refusals.cs", include_str!("../../dotnet/Fusion.Refusals.cs")),
    ("Fusion.Trees.cs", include_str!("../../dotnet/Fusion.Trees.cs")),
    ("Fusion.More.cs", include_str!("../../dotnet/Fusion.More.cs")),
    ("Fusion.Patterns.cs", include_str!("../../dotnet/Fusion.Patterns.cs")),
    ("Fusion.Reach.cs", include_str!("../../dotnet/Fusion.Reach.cs")),
    ("Fusion.Heap.cs", include_str!("../../dotnet/Fusion.Heap.cs")),
    ("Fusion.Stack.cs", include_str!("../../dotnet/Fusion.Stack.cs")),
    ("Fusion.Grid.cs", include_str!("../../dotnet/Fusion.Grid.cs")),
    ("Fusion.ReadOnly.cs", include_str!("../../dotnet/Fusion.ReadOnly.cs")),
    ("Fusion.Builder.cs", include_str!("../../dotnet/Fusion.Builder.cs")),
    ("Fusion.Text.cs", include_str!("../../dotnet/Fusion.Text.cs")),
    ("Fusion.Bundle.cs", include_str!("../../dotnet/Fusion.Bundle.cs")),
    ("Fusion.Virtual.cs", include_str!("../../dotnet/Fusion.Virtual.cs")),
    ("Fusion.Statics.cs", include_str!("../../dotnet/Fusion.Statics.cs")),
    ("Fusion.Kept.cs", include_str!("../../dotnet/Fusion.Kept.cs")),
    ("Fusion.KeptRuntime.cs", include_str!("../../dotnet/Fusion.KeptRuntime.cs")),
    ("Fusion.KeptWalk.cs", include_str!("../../dotnet/Fusion.KeptWalk.cs")),
    ("Fusion.Generic.cs", include_str!("../../dotnet/Fusion.Generic.cs")),
    ("Fusion.Dictionary.cs", include_str!("../../dotnet/Fusion.Dictionary.cs")),
    ("Fusion.Engine.cs", include_str!("../../dotnet/Fusion.Engine.cs")),
    ("Fusion.Sound.cs", include_str!("../../dotnet/Fusion.Sound.cs")),
    ("Fusion.Further.cs", include_str!("../../dotnet/Fusion.Further.cs")),
    ("Fusion.Library.cs", include_str!("../../dotnet/Fusion.Library.cs")),
    ("Fusion.Flow.cs", include_str!("../../dotnet/Fusion.Flow.cs")),
    ("Fusion.Delegate.cs", include_str!("../../dotnet/Fusion.Delegate.cs")),
    ("Fusion.Parallel.cs", include_str!("../../dotnet/Fusion.Parallel.cs")),
    ("Fusion.Linq.cs", include_str!("../../dotnet/Fusion.Linq.cs")),
    ("Fusion.Data.cs", include_str!("../../dotnet/Fusion.Data.cs")),
    ("Fusion.Chosen.cs", include_str!("../../dotnet/Fusion.Chosen.cs")),
    ("Fusion.Lanes.cs", include_str!("../../dotnet/Fusion.Lanes.cs")),
    ("Fusion.Coroutines.cs", include_str!("../../dotnet/Fusion.Coroutines.cs")),
];
/// The engine's library for C#, which the generator carries as text and adds to every script:
/// the maths, and the script API (`Calls` and the classes that ask through it).
const LIBRARY: [(&str, &str); 39] = [
    ("Writes.cs", include_str!("../../dotnet/lib/Writes.cs")),
    ("FieldSite.cs", include_str!("../../dotnet/lib/FieldSite.cs")),
    ("Maths.cs", include_str!("../../dotnet/lib/Maths.cs")),
    ("Musl.cs", include_str!("../../dotnet/lib/Musl.cs")),
    ("Coroutine.cs", include_str!("../../dotnet/lib/Coroutine.cs")),
    ("Wait.cs", include_str!("../../dotnet/lib/Wait.cs")),
    ("Job.cs", include_str!("../../dotnet/lib/Job.cs")),
    ("Hash.cs", include_str!("../../dotnet/lib/Hash.cs")),
    ("NumberBits.cs", include_str!("../../dotnet/lib/NumberBits.cs")),
    ("Exact.cs", include_str!("../../dotnet/lib/Exact.cs")),
    ("NumberBytes.cs", include_str!("../../dotnet/lib/NumberBytes.cs")),
    ("Calls.cs", include_str!("../../dotnet/lib/Calls.cs")),
    ("World.cs", include_str!("../../dotnet/lib/World.cs")),
    ("Input.cs", include_str!("../../dotnet/lib/Input.cs")),
    ("Events.cs", include_str!("../../dotnet/lib/Events.cs")),
    ("Sound.cs", include_str!("../../dotnet/lib/Sound.cs")),
    ("Net.cs", include_str!("../../dotnet/lib/Net.cs")),
    ("Music.cs", include_str!("../../dotnet/lib/Music.cs")),
    ("Scene.cs", include_str!("../../dotnet/lib/Scene.cs")),
    ("Frame.cs", include_str!("../../dotnet/lib/Frame.cs")),
    ("Tuning.cs", include_str!("../../dotnet/lib/Tuning.cs")),
    ("Quat.cs", include_str!("../../dotnet/lib/Quat.cs")),
    ("Ui.cs", include_str!("../../dotnet/lib/Ui.cs")),
    ("Physics.cs", include_str!("../../dotnet/lib/Physics.cs")),
    ("Table.cs", include_str!("../../dotnet/lib/Table.cs")),
    ("Save.cs", include_str!("../../dotnet/lib/Save.cs")),
    ("Data.cs", include_str!("../../dotnet/lib/Data.cs")),
    ("Ground.cs", include_str!("../../dotnet/lib/Ground.cs")),
    ("FusedDictionary.cs", include_str!("../../dotnet/lib/FusedDictionary.cs")),
    ("FusedList.cs", include_str!("../../dotnet/lib/FusedList.cs")),
    ("FusedSet.cs", include_str!("../../dotnet/lib/FusedSet.cs")),
    ("FusedSort.cs", include_str!("../../dotnet/lib/FusedSort.cs")),
    ("FusedTable.cs", include_str!("../../dotnet/lib/FusedTable.cs")),
    ("FusedSorted.cs", include_str!("../../dotnet/lib/FusedSorted.cs")),
    ("FusedStrings.cs", include_str!("../../dotnet/lib/FusedStrings.cs")),
    ("Nav.cs", include_str!("../../dotnet/lib/Nav.cs")),
    ("Mesh.cs", include_str!("../../dotnet/lib/Mesh.cs")),
    ("Parallel.cs", include_str!("../../dotnet/lib/Parallel.cs")),
    ("ScriptOwn.cs", include_str!("../../dotnet/lib/ScriptOwn.cs")),
];

/// The public members the engine's library gives its type `name`, each with how it is
/// written: `("Find", "Find(name)")`, `("Count", "Count")`. Read from the library's text: a
/// type at the top of its file, each member a line inside it. For a name mistyped
/// (`guesses::csharp_hint`).
pub(crate) fn members(name: &str) -> Vec<(&'static str, String)> {
    let mut members = Vec::new();
    for (_, text) in LIBRARY {
        let mut inside = false;
        for line in text.lines() {
            if let Some(declared) = line.strip_prefix("    public ") {
                let mut words = declared.split([' ', '<', '(', ':']);
                inside = words.by_ref().skip_while(|word| !matches!(*word, "class" | "struct")).nth(1)
                    == Some(name);
            } else if line.starts_with("    }") {
                inside = false;
            } else if inside && line.starts_with("        public ") {
                let cut = line.find(['(', '{', '=', ';']).unwrap_or(line.len());
                let member = line[..cut].split_whitespace().last().unwrap_or_default();
                let member = member.split('<').next().unwrap_or_default();
                // A method with each parameter by its name, the last word before its `,`, but
                // one the compiler fills in (`[CallerLineNumber] int line = 0`).
                let written = match line[cut..].strip_prefix('(') {
                    Some(rest) => {
                        let given = rest.split(')').next().unwrap_or_default().split(',');
                        let named = |one: &'static str| one.split('=').next()?.split_whitespace().last();
                        let names: Vec<&str> = given
                            .filter(|one| !one.trim_start().starts_with('['))
                            .filter_map(named)
                            .collect();
                        format!("{member}({})", names.join(", "))
                    }
                    None => member.to_owned(),
                };
                members.push((member, written));
            }
        }
    }
    members
}

/// How the .NET that `frost` starts treats text, as a `runtimeconfig.json` says it: as a
/// shipped game's does (`InvariantGlobalization` in `ship.rs`'s `COMMON`). With no
/// `StringComparison` named a string is compared by its code units, case is .NET's own table
/// and no ICU is loaded; a number is written and read one way, whatever region the machine is
/// set to; and no culture but the invariant one can be made. So a game's text has one rule
/// under `frost run`, in a desktop or a phone export and in a browser.
const GLOBALIZATION: &str =
    r#""System.Globalization.Invariant":true,"System.Globalization.PredefinedCulturesOnly":true"#;

/// The `runtimeconfig.json` of the engine's own C#, for the .NET of version `major`, with
/// `more` of its properties (`,"NAME":VALUE` each).
pub(super) fn settings(major: u32, more: &str) -> String {
    format!(
        "{{\"runtimeOptions\":{{\"tfm\":\"net{major}.0\",\"framework\":{{\"name\":\"Microsoft.NETCore.App\",\"version\":\"{major}.0.0\"}},\"configProperties\":{{{GLOBALIZATION}{more}}}}}}}\n"
    )
}

/// What the SDK defines for a script's project (`ship::script_project`, `<TargetFramework>`
/// `net{major}.0`) built as every export builds it, `-c Release`: `TRACE` and `RELEASE`, and
/// what it adds for the framework (its `AddImplicitDefineConstants`): `NET`, `NET{major}_0`,
/// `NETCOREAPP`, `NET5_0_OR_GREATER` up to `NET{major}_0_OR_GREATER`, and
/// `NETCOREAPP1_0_OR_GREATER` up to `NETCOREAPP3_1_OR_GREATER`, the versions before 5. A
/// script `frost` compiles now is given the same, and so is Fusion's walk: code under `#if`
/// on any of them plays one way in development and shipped. `RELEASE` and never
/// `DEBUG`, a debugger's compile too, since no shipped game is built otherwise. A test holds
/// the list to the SDK's own.
pub(super) fn defined(major: u32) -> String {
    let mut symbols = vec!["TRACE".to_owned(), "RELEASE".to_owned(), "NET".to_owned()];
    symbols.push(format!("NET{major}_0"));
    symbols.push("NETCOREAPP".to_owned());
    symbols.extend((5..=major).map(|version| format!("NET{version}_0_OR_GREATER")));
    let before = ["1_0", "1_1", "2_0", "2_1", "2_2", "3_0", "3_1"];
    symbols.extend(before.map(|version| format!("NETCOREAPP{version}_OR_GREATER")));
    symbols.join(";")
}

/// What of the environment would start .NET otherwise:.NET takes these two variables over
/// what the settings say when one is `0` or `false` (measured on .NET 11), and a game
/// compiled ahead of time takes neither. Refused, since the game would then play by other
/// rules here than exported.
fn overruled(value: impl Fn(&str) -> Option<String>) -> Result<(), String> {
    for name in
        ["DOTNET_SYSTEM_GLOBALIZATION_INVARIANT", "DOTNET_SYSTEM_GLOBALIZATION_PREDEFINED_CULTURES_ONLY"]
    {
        if let Some(set) = value(name).filter(|set| set == "0" || set.eq_ignore_ascii_case("false")) {
            return Err(format!(
                "`{name}={set}` is set in this environment, and .NET would then treat a game's text by a culture's rules, which an exported game never does: unset it."
            ));
        }
    }
    Ok(())
}

/// What keeps .NET from opening its socket for diagnostic tools, when it is `0`.
const NO_DIAGNOSTIC_SOCKET: &str = "DOTNET_EnableDiagnostics_IPC";

/// Where the SDK's parts are, and the engine's own C# compiled with them.
pub(super) struct Started {
    pub(super) runtime: Runtime,
    /// The program that runs the compiler: `dotnet`.
    pub(super) dotnet: PathBuf,
    /// The C# compiler.
    pub(super) compiler: PathBuf,
    /// A file that names every assembly a script may use.
    pub(super) references: PathBuf,
    /// The compiled `Generator.cs`.
    pub(super) generator: PathBuf,
    /// `Rules.Unreplayable.cs` alone, the analyzer a game's unit tests are built with.
    pub(super) rules: PathBuf,
    /// The major version of the .NET that was started.
    pub(super) major: u32,
    /// The folder of the assemblies a script is compiled against.
    pub(super) framework: PathBuf,
    /// The compiler's version as it says it, to its third number: `5.12.0`.
    pub(super) version: String,
    /// The commit the compiler was built from, as it says it: what its server asks of a
    /// request ([`served`]).
    pub(super) commit: String,
}

/// Where compiled C# is kept: `FROST_CACHE` when it is set, the system's folder for
/// temporary files otherwise.
pub(super) fn work() -> PathBuf {
    let base = std::env::var_os("FROST_CACHE").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join("frost-csharp")
}

/// Semver precedence: the release follows all its prereleases; numeric identifiers
/// compare numerically and precede text. Build metadata does not affect precedence.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Version {
    core: Vec<u32>,
    release: bool,
    pre: Vec<Identifier>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Identifier {
    // Compare length then digits, so even identifiers beyond u64 order numerically.
    Number(usize, String),
    Text(String),
}

pub(super) fn version(name: &str) -> Version {
    let name = name.split('+').next().unwrap_or_default();
    let (core, pre) = name.split_once('-').map_or((name, None), |(core, pre)| (core, Some(pre)));
    let identifiers = pre
        .into_iter()
        .flat_map(|pre| pre.split('.'))
        .map(|part| {
            if !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()) {
                let number = part.trim_start_matches('0');
                Identifier::Number(number.len(), number.to_owned())
            } else {
                Identifier::Text(part.to_owned())
            }
        })
        .collect();
    Version {
        core: core.split('.').map_while(|part| part.parse().ok()).collect(),
        release: pre.is_none(),
        pre: identifiers,
    }
}

/// The folder in `parent` with the highest version for a name, that `holds` what is asked.
fn newest(parent: &Path, holds: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let folders = fs::read_dir(parent).ok()?.filter_map(|entry| Some(entry.ok()?.path()));
    // Two names of one version (build metadata apart) by name, never by the order the
    // file system lists them in.
    let named = |folder: &PathBuf| folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    folders
        .filter(|folder| holds(folder))
        .max_by(|a, b| version(&named(a)).cmp(&version(&named(b))).then_with(|| named(a).cmp(&named(b))))
}

/// How long a wait for a compile is said nothing of.
const QUIET: Duration = Duration::from_secs(2);

/// Whether this process has said that it waits for its C# ([`telling`]).
pub(super) static COMPILING: AtomicBool = AtomicBool::new(false);

/// What `work` gives. When that takes longer than [`QUIET`], what this process is `doing` is
/// said on standard error, once for each `said`: somebody waits, and is told for what.
pub(super) fn telling<T>(
    said: &'static AtomicBool,
    doing: impl Fn() -> String + Send,
    work: impl FnOnce() -> T,
) -> T {
    let (done, waited) = std::sync::mpsc::channel::<()>();
    std::thread::scope(|scope| {
        scope.spawn(move || {
            let long = waited.recv_timeout(QUIET) == Err(RecvTimeoutError::Timeout);
            if long && !said.swap(true, Ordering::Relaxed) {
                eprintln!("frost: {}", doing());
            }
        });
        let given = work();
        drop(done);
        given
    })
}

/// The only one writing in a folder of the cache, until what it returns is dropped: who
/// else asks waits, in this process or another. A wait is said ([`telling`]), with `what` it
/// is that another compiles.
pub(super) fn alone(folder: &Path, what: &str) -> Result<fs::File, String> {
    static SAID: AtomicBool = AtomicBool::new(false);
    let file = folder.join("lock");
    let locked = fs::File::create(&file).and_then(|lock| {
        if lock.try_lock().is_ok() {
            return Ok(lock);
        }
        let at = slashed(&file);
        let doing = || format!("waiting for another `frost` that compiles {what} in the same cache (`{at}`)");
        telling(&SAID, doing, || lock.lock())?;
        Ok(lock)
    });
    locked.map_err(|error| format!("`{}` could not be locked: {error}", slashed(&file)))
}

/// Where .NET is installed: `DOTNET_ROOT`, or what the `dotnet` on the path says.
fn root() -> Result<PathBuf, String> {
    if let Some(root) = std::env::var_os("DOTNET_ROOT") {
        return Ok(PathBuf::from(root));
    }
    let advice =
        "C# scripts need the .NET SDK, version 10 or later: install it, or set `DOTNET_ROOT` to where it is.";
    let listed = Command::new("dotnet").arg("--list-runtimes").output();
    let listed = listed.map_err(|_| format!("no `dotnet` was found on the path. {advice}"))?;
    // A line is `Microsoft.NETCore.App 10.0.12 [/usr/share/dotnet/shared/Microsoft.NETCore.App]`.
    let text = String::from_utf8_lossy(&listed.stdout).into_owned();
    let folders = text.lines().filter(|line| line.starts_with("Microsoft.NETCore.App "));
    let folder = folders.filter_map(|line| Some(line.split_once('[')?.1.trim_end_matches(']'))).next_back();
    let root = folder.and_then(|folder| Some(Path::new(folder).parent()?.parent()?.to_owned()));
    root.ok_or_else(|| format!("`dotnet --list-runtimes` names no runtime. {advice}"))
}

/// Finds the SDK, compiles the engine's own C# when it is not there from an earlier run,
/// and starts the runtime.
pub(super) fn start() -> Result<Started, String> {
    overruled(|name| std::env::var(name).ok())?;
    let root = root()?;
    let lacks = |what: &str| {
        format!("`{}` has no {what}. C# scripts need the .NET SDK, not only its runtime.", slashed(&root))
    };
    let named = |folder: &Path, start: &str| {
        let files = fs::read_dir(folder).ok()?.filter_map(|entry| Some(entry.ok()?.path()));
        files
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name.to_string_lossy().starts_with(start)))
    };
    // `libhostfxr.so`, `libhostfxr.dylib` or `hostfxr.dll`.
    let library = format!("{}hostfxr.", std::env::consts::DLL_PREFIX);
    let fxr = newest(&root.join("host/fxr"), |folder| named(folder, &library).is_some())
        .and_then(|folder| named(&folder, &library))
        .ok_or_else(|| lacks("hosting library (`host/fxr`)"))?;
    let sdk = newest(&root.join("sdk"), |folder| folder.join("Roslyn/bincore/csc.dll").is_file())
        .ok_or_else(|| lacks("C# compiler (`sdk/*/Roslyn/bincore/csc.dll`)"))?;
    let pack = newest(&root.join("packs/Microsoft.NETCore.App.Ref"), |folder| folder.join("ref").is_dir())
        .ok_or_else(|| lacks("reference assemblies (`packs/Microsoft.NETCore.App.Ref`)"))?;
    let framework =
        newest(&pack.join("ref"), |folder| folder.is_dir()).ok_or_else(|| lacks("reference assemblies"))?;
    let major =
        version(&pack.file_name().unwrap_or_default().to_string_lossy()).core.first().copied().unwrap_or(10);
    let dotnet = root.join(format!("dotnet{}", std::env::consts::EXE_SUFFIX));
    let compiler = sdk.join("Roslyn/bincore/csc.dll");

    // The engine's own C#, compiled once for this text of it and this SDK.
    let mut key = 0xcbf2_9ce4_8422_2325_u64;
    let beside = BESIDE.iter().chain(&LIBRARY).flat_map(|(_, text)| text.bytes());
    // And for how it is started: a folder made before the runtime's settings changed is not this one.
    let texts = HOST.bytes().chain(GENERATOR.bytes()).chain(beside).chain(GLOBALIZATION.bytes());
    for byte in texts.chain(sdk.to_string_lossy().bytes()) {
        key = (key ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    let folder = work().join(format!("host-{key:016x}"));
    let wrote = |error: std::io::Error| format!("`{}` could not be written: {error}", slashed(&folder));
    let references = folder.join("references.rsp");
    let (host, generator, config) = (
        folder.join("Coldwave.Host.dll"),
        folder.join("Coldwave.Generator.dll"),
        folder.join("Coldwave.Host.runtimeconfig.json"),
    );
    let rules = folder.join("Coldwave.Rules.dll");
    // What the compiler says its version is, asked once for this SDK and kept beside what
    // it compiled: an editor's own compiler must be no older (`editor.rs`).
    let told = folder.join("compiler.txt");
    // Two `frost`s that start together find the folder empty together: the second waits
    // here, and then finds it whole. One already whole is never written again.
    let whole = config.is_file() && told.is_file();
    let alone = if whole {
        None
    } else {
        fs::create_dir_all(&folder).map_err(wrote)?;
        Some(alone(&folder, "the engine's own C#")?)
    };
    if !config.is_file() {
        let mut list = String::new();
        for file in fs::read_dir(&framework).map_err(wrote)?.filter_map(|entry| Some(entry.ok()?.path())) {
            if file.extension().is_some_and(|extension| extension == "dll") {
                list.push_str(&format!("-r:\"{}\"\n", slashed(&file)));
            }
        }
        fs::write(&references, list).map_err(wrote)?;
        let (host_source, generator_source) = (folder.join("Host.cs"), folder.join("Generator.cs"));
        fs::write(&host_source, HOST)
            .and_then(|()| fs::write(&generator_source, GENERATOR))
            .map_err(wrote)?;
        for (name, text) in BESIDE {
            fs::write(folder.join(name), text).map_err(wrote)?;
        }
        let roslyn = |name: &str| format!("-r:{}", slashed(&sdk.join("Roslyn/bincore").join(name)));
        let own = |out: &Path, source: &Path, extra: &[String]| {
            let doing = || "compiling the engine's own C#, once on this machine for its .NET SDK".to_owned();
            telling(&COMPILING, doing, || compile(&dotnet, &compiler, &references, out, source, extra))
                .map_err(|output| format!("the engine's own C# did not compile with this SDK:\n{output}"))
        };
        own(&host, &host_source, &["-unsafe+".to_owned(), "-nullable+".to_owned()])?;
        let mut extra = vec![
            roslyn("Microsoft.CodeAnalysis.dll"),
            roslyn("Microsoft.CodeAnalysis.CSharp.dll"),
            "-nullable+".to_owned(),
        ];
        extra.extend(BESIDE.iter().map(|(name, _)| slashed(&folder.join(name))));
        for (name, text) in LIBRARY {
            let file = folder.join(format!("lib-{name}"));
            fs::write(&file, text).map_err(wrote)?;
            extra.push(format!("-resource:{},Coldwave.Lib.{name}", slashed(&file)));
        }
        own(&generator, &generator_source, &extra)?;
        let rule = [roslyn("Microsoft.CodeAnalysis.dll"), roslyn("Microsoft.CodeAnalysis.CSharp.dll")];
        own(&rules, &folder.join("Rules.Unreplayable.cs"), &rule)?;
        // Written last: its presence says the folder is whole.
        fs::write(&config, settings(major, "")).map_err(wrote)?;
    }
    if !told.is_file() {
        let asked = Command::new(&dotnet).arg(&compiler).arg("-version").env("DOTNET_ROOT", &root).output();
        let said = asked.map_err(|error| format!("`{}` did not run: {error}", slashed(&compiler)))?;
        // Whole at once: it is read with no lock.
        let making = frost_platform::beside(&told);
        fs::write(&making, said.stdout).and_then(|()| fs::rename(&making, &told)).map_err(wrote)?;
    }
    // `5.12.0-1.26529.118 (b6ff9ff4)` is `5.12.0`.
    let said = fs::read_to_string(&told).map_err(wrote)?;
    let version = said.trim().split(['-', '+', ' ']).next().unwrap_or_default().to_owned();
    let commit =
        said.split_once('(').and_then(|(_, rest)| rest.split_once(')')).map(|(commit, _)| commit.to_owned());
    drop(alone);
    // As it starts, .NET opens a socket for diagnostic tools and, to make it its owner's
    // alone, sets the umask to 0177 around the `bind` (`ds_ipc_alloc` in libcoreclr, measured
    // on .NET 11). The umask is the whole process's: a folder another thread makes in that
    // moment comes out 0600, which not even its owner can enter (the gate's `csharp::kept`
    // test on 14 Dec 2026; a game's folder in the exports' cache beside a C# fixture's start
    // in `frost test --exported`, 13 Dec). No tool of the engine's attaches to that socket,
    // so it is not opened, unless the variable is already set. No `runtimeconfig.json`
    // property can say this instead (measured).
    if std::env::var_os(NO_DIAGNOSTIC_SOCKET).is_none() {
        std::env::set_var(NO_DIAGNOSTIC_SOCKET, "0");
    }
    let runtime = Runtime::start(&fxr, &config, &host)?;
    let commit = commit.unwrap_or_default();
    Ok(Started { runtime, dotnet, compiler, references, generator, rules, major, framework, version, commit })
}

/// Compiles one C# file to a library, through the compiler's server where there may be one
/// (`server.rs`), so that the next compile does not start the compiler again. An error is
/// what the compiler printed; so is what comes back from one that compiled: nothing, or the
/// one warning it is let say ([`left_behind`]). One the server keeps waiting for longer than
/// [`server::MOST`] is ended and made alone.
pub(super) fn compile(
    dotnet: &Path,
    compiler: &Path,
    references: &Path,
    out: &Path,
    source: &Path,
    extra: &[String],
) -> Result<String, String> {
    let shared = server::shared().is_some();
    let ran = |error: std::io::Error| format!("`{}`: {error}", slashed(dotnet));
    let mut client = compiling(dotnet, compiler, references, out, source, extra)?.spawn().map_err(ran)?;
    let since = Instant::now();
    let status = loop {
        match client.try_wait().map_err(ran)? {
            Some(status) => break status,
            None if shared && since.elapsed() > server::MOST => {
                let _ = client.kill().and_then(|()| client.wait());
                server::gave_up("the C# compiler's server has not answered its client for 180 seconds");
                return compile(dotnet, compiler, references, out, source, extra);
            }
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    };
    let printed = fs::read_to_string(out.with_extension("txt")).unwrap_or_default();
    if status.success() {
        return Ok(printed);
    }
    Err(printed)
}

/// The command [`compile`] runs, what it prints going to `out` with the extension `txt`. In a
/// group of its own, so that ending `frost` at a terminal does not end a client in the middle
/// of a compile, and its server with it (`server.rs`).
fn compiling(
    dotnet: &Path,
    compiler: &Path,
    references: &Path,
    out: &Path,
    source: &Path,
    extra: &[String],
) -> Result<Command, String> {
    let mut command = Command::new(dotnet);
    // Without these the compiler cannot start its server, waits twenty seconds for one,
    // and then compiles on its own: every time.
    command.env("DOTNET_HOST_PATH", dotnet).env("DOTNET_ROOT", dotnet.parent().unwrap_or(Path::new("")));
    command.arg(compiler).args(server::shared()).args(arguments(references, out, source, extra));
    // What it prints goes to a file, not a pipe: the server the first compile starts
    // inherits what the compiler was given, and a pipe would stay open as long as it lives.
    let said = out.with_extension("txt");
    let file = || fs::File::create(&said).map_err(|error| format!("`{}`: {error}", slashed(&said)));
    command.stdin(Stdio::null()).stdout(file()?).stderr(file()?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    Ok(command)
}

/// What the compiler is told for [`compile`], but which server compiles it.
pub(super) fn arguments(references: &Path, out: &Path, source: &Path, extra: &[String]) -> Vec<String> {
    let mut arguments: Vec<String> = ["-nologo", "-target:library", "-optimize+", "-debug:portable"]
        .into_iter()
        .chain(["-deterministic+", "-langversion:latest", "-warn:0"])
        // The compiler's own words are English whatever this machine speaks: left to itself
        // it answers in the language of the environment its server was started in, which is
        // whichever program of this person's started one first (measured: `; erwartet` in a
        // process that never asked for German). An error's text is then the same everywhere.
        .chain(["-preferreduilang:en-US"])
        .map(str::to_owned)
        .collect();
    arguments.push(format!("@{}", slashed(references)));
    arguments.push(format!("-out:{}", slashed(out)));
    arguments.extend(extra.iter().cloned());
    arguments.push(source.to_string_lossy().into_owned());
    arguments
}

/// The `W0317` warnings in what a compile that succeeded printed, for the script `name`:
/// each static field of the script's own file `own`, or of a library of `libraries` (where
/// it was compiled, and its name in the project), that a game loaded again in a shipped
/// player finds as the game before left it (`LeftBehind` in `Scripts.Refusals.cs`, CW109:
/// the one warning `-warn:0` does not hide, since no script can turn it off). By file and
/// line, so the same list every run.
pub(super) fn left_behind(
    name: &str,
    own: &str,
    libraries: &[(String, String)],
    printed: &str,
) -> Vec<String> {
    let mut found = Vec::new();
    for line in printed.lines() {
        let Some((place, message)) = line.split_once(": warning CW109: ") else { continue };
        let Some((file, at)) = place.rsplit_once('(') else { continue };
        let file = file.replace('\\', "/");
        let row: usize = at.split([',', ')']).next().and_then(|row| row.trim().parse().ok()).unwrap_or(0);
        let library = libraries.iter().position(|(at, _)| *at == file);
        if file != own && library.is_none() {
            continue;
        }
        let of = library.map_or(String::new(), |at| format!("{}: ", libraries[at].1));
        // The compiler names the file once more after the message, in square brackets.
        let message = message.split(" [").next().unwrap_or(message).trim().trim_end_matches('.');
        let said = format!("W0317 {name}: {of}line {row}: {message}.");
        if !found.iter().any(|(_, _, known)| *known == said) {
            found.push((library.map_or(0, |at| at + 1), row, said));
        }
    }
    found.sort();
    found.into_iter().map(|(_, _, said)| said).collect()
}

/// One error of the compiler's output: its file as the compiler names it, its line and
/// column from 1, and what it says with its code.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Said {
    pub(super) file: Option<String>,
    pub(super) line: Option<usize>,
    pub(super) column: Option<u32>,
    pub(super) message: String,
}

/// Every error of the compiler's output, each once, in the order it wrote them (which is
/// not the same from run to run: the caller puts them in one). `/folder/step.cs(7,13):
/// error CS1002: ; expected` is line 7, column 13 of `/folder/step.cs`, and `CS1002: ;
/// expected`. An error that is no line's has no place before it. One placed in what the
/// engine wrote into the script (`Coldwave.Entry.g.cs(7,13)`) is left out when the game's
/// own files have any, and has no file or line: line 7 there is not line 7 of the script.
/// Output with no error in it is one, whole.
pub(super) fn errors(output: &str) -> Vec<Said> {
    let mut found: Vec<(bool, Said)> = Vec::new();
    for line in output.lines() {
        let Some((place, message)) =
            line.split_once(": error ").or_else(|| Some(("", line.strip_prefix("error ")?)))
        else {
            continue;
        };
        let engines = place.contains(".g.cs(");
        let at = place.rsplit_once('(').filter(|_| !engines);
        let mut numbers = at.map(|(_, at)| at.trim_end_matches(')').split(',')).into_iter().flatten();
        let said = Said {
            file: at.map(|(file, _)| file.replace('\\', "/")),
            line: numbers.next().and_then(|line| line.trim().parse().ok()),
            column: numbers.next().and_then(|column| column.trim().parse().ok()),
            // The compiler ends some messages with a full stop and some not; the error's
            // own sentence adds one.
            message: message.trim().trim_end_matches('.').to_owned(),
        };
        if !found.iter().any(|(_, known)| *known == said) {
            found.push((engines, said));
        }
    }
    if found.iter().any(|(engines, _)| !engines) {
        found.retain(|(engines, _)| !engines);
    }
    if found.is_empty() {
        return vec![Said { file: None, line: None, column: None, message: output.trim().to_owned() }];
    }
    found.into_iter().map(|(_, said)| said).collect()
}

#[cfg(test)]
#[path = "inventory_tests.rs"]
mod inventory_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_follow_semver_prerelease_precedence() {
        let ordered = [
            "11.0.0-alpha",
            "11.0.0-alpha.2",
            "11.0.0-alpha.10",
            "11.0.0-alpha.beta",
            "11.0.0-beta",
            "11.0.0-rc.2",
            "11.0.0-rc.10",
            "11.0.0",
            "11.0.1-alpha",
        ];
        for pair in ordered.windows(2) {
            assert!(version(pair[0]) < version(pair[1]), "{} must precede {}", pair[0], pair[1]);
        }
        assert_eq!(version("11.0.0+build.1"), version("11.0.0+build.2"));
        let root = frost_platform::test_folder().join(format!("frost-sdk-semver-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for name in ordered.iter().rev() {
            fs::create_dir_all(root.join(name)).unwrap();
        }
        assert_eq!(newest(&root, |path| path.is_dir()), Some(root.join("11.0.1-alpha")));
        fs::remove_dir_all(root.join("11.0.1-alpha")).unwrap();
        assert_eq!(newest(&root, |path| path.is_dir()), Some(root.join("11.0.0")));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_runtime_is_started_as_a_shipped_game_s_is_with_invariant_globalization() {
        assert_eq!(
            settings(11, ""),
            "{\"runtimeOptions\":{\"tfm\":\"net11.0\",\"framework\":{\"name\":\"Microsoft.NETCore.App\",\"version\":\"11.0.0\"},\"configProperties\":{\"System.Globalization.Invariant\":true,\"System.Globalization.PredefinedCulturesOnly\":true}}}\n"
        );
        // The environment cannot say otherwise: what .NET would obey is refused.
        let set = |to: &'static str| move |name: &str| name.ends_with("_INVARIANT").then(|| to.to_owned());
        assert!(overruled(|_| None).is_ok() && overruled(set("1")).is_ok() && overruled(set("true")).is_ok());
        for to in ["0", "false", "False"] {
            let refused = overruled(set(to)).unwrap_err();
            assert!(refused.contains(&format!("`DOTNET_SYSTEM_GLOBALIZATION_INVARIANT={to}`")), "{refused}");
        }
        // What every export's project sets, by its name in a project file.
        assert!(super::super::ship::COMMON.contains("<InvariantGlobalization>true</InvariantGlobalization>"));
    }

    /// A compile asked of the compiler's server from this process is the compile its own
    /// client makes: the same library, byte for byte, and the same printed errors; and it is
    /// done by the server, with no client started.
    #[test]
    fn a_compile_asked_from_this_process_is_the_client_s_byte_for_byte() {
        let Ok(started) = super::super::RUNTIME.get_or_init(start).as_ref() else {
            println!("SKIPPED a_compile_asked_from_this_process_is_the_client_s_byte_for_byte: no .NET SDK");
            return;
        };
        let folder = frost_platform::test_folder().join(format!("frost-sdk-served-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (good, bad) = (folder.join("good.cs"), folder.join("bad.cs"));
        fs::write(&good, "public static class Good { public static int Twice(int x) => x * 2; }\n").unwrap();
        fs::write(&bad, "public static class Bad { public static int Twice(int x) => y * 2 }\n").unwrap();
        let extra = ["-unsafe+".to_owned()];
        for (source, compiles) in [(&good, true), (&bad, false)] {
            // One file for both: its name is in the library (the assembly's, its symbols').
            let out = folder.join("out.dll");
            let client =
                compile(&started.dotnet, &started.compiler, &started.references, &out, source, &extra);
            let by_client = fs::read(&out).ok();
            let _ = fs::remove_file(&out);
            // The client's compile has started a server if none ran, so this one is the server's.
            let mut request = vec![server::named().unwrap_or_default()];
            request.push(started.compiler.parent().unwrap().to_string_lossy().into_owned());
            request.push(started.commit.clone());
            request.push(out.with_extension("txt").to_string_lossy().into_owned());
            request.extend(arguments(&started.references, &out, source, &extra));
            let code = started.runtime.compile(&request.join("\n")).expect("the server compiled it");
            let printed = fs::read_to_string(out.with_extension("txt")).unwrap();
            assert_eq!(client.is_ok(), compiles, "{client:?}");
            assert_eq!(
                (code == 0, printed.as_str()),
                (compiles, client.as_ref().unwrap_or_else(|said| said).as_str())
            );
            if compiles {
                assert_eq!(by_client, fs::read(&out).ok(), "the two libraries");
                assert_eq!(server::served(started, &out, source, &extra), client);
            } else {
                assert!(printed.contains("error CS1002"), "{printed}");
            }
        }
        fs::remove_dir_all(folder).unwrap();
    }

    /// A socket a crashed server left behind is a file with no server: the compile is left to
    /// the client at once, not after the connect gives up. Bound here and closed, never
    /// listened on again, under a name of this run's that no server holds a mutex for.
    #[cfg(unix)]
    #[test]
    fn a_socket_a_crashed_server_left_is_no_server_and_costs_no_wait() {
        let Ok(started) = super::super::RUNTIME.get_or_init(start).as_ref() else {
            println!("SKIPPED a_socket_a_crashed_server_left_is_no_server_and_costs_no_wait: no .NET SDK");
            return;
        };
        let name = format!("frost-test-left-{}", std::process::id());
        let socket = Path::new("/tmp").join(&name);
        let _ = fs::remove_file(&socket);
        drop(std::os::unix::net::UnixListener::bind(&socket).expect("a socket is made"));
        assert!(socket.exists(), "the socket stays a file after its listener is gone");
        let folder = started.compiler.parent().unwrap().to_string_lossy().into_owned();
        let said = frost_platform::test_folder().join(format!("frost-sdk-left-{}.txt", std::process::id()));
        let request =
            [name.as_str(), &folder, &started.commit, &said.to_string_lossy(), "-nologo"].join("\n");
        let asked = std::time::Instant::now();
        let answer = started.runtime.compile(&request);
        let took = asked.elapsed();
        let _ = fs::remove_file(&socket);
        assert_eq!(answer, Err("no compiler's server is running".to_owned()));
        assert!(took < std::time::Duration::from_millis(500), "it waited {took:?}");
    }

    /// What Fusion refuses in a library's file is kept between compiles of the same script
    /// (`Verdicts` in `Fusion.Refusals.cs`), and walked again when the script declares a name
    /// the library's file says: here an extension method nearer to the library's call than
    /// the library's own, which makes the call another method's. Saved as `a`, `b`, `a`, `b`:
    /// every compile says what a compile with nothing kept says.
    #[test]
    fn a_library_s_refusals_are_kept_until_the_script_changes_what_its_names_mean() {
        let Ok(started) = super::super::RUNTIME.get_or_init(start).as_ref() else {
            println!("SKIPPED a_library_s_refusals_are_kept_until_the_script_changes_what_its_names_mean: no .NET SDK");
            return;
        };
        let folder = frost_platform::test_folder().join(format!("frost-sdk-verdicts-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let tools = "using Coldwave;\nnamespace Outer { [FusionCompile] public static class Picks { public static int Pick(this int x) => x * 2; } }\nnamespace Outer.Inner { [FusionCompile] public static class Tools { public static int Use(int x) => x.Pick(); } }\n";
        let bad = "using Coldwave;\n[FusionCompile] public static class Bad { public static int Cores() => System.Environment.ProcessorCount; }\n";
        let step = "using Coldwave;\n[FusionCompile] public static class Script { public static void Step(float dt, TransformColumns transform) { if (transform.X.Length > 0) transform.X[0] = Outer.Inner.Tools.Use(3) + Bad.Cores(); } }\n";
        let nearer = "namespace Outer.Inner { public static class Mine { public static int Pick(this int x) => x + 1; } }\n";
        let (script, out) = (folder.join("script.cs"), folder.join("script.dll"));
        fs::write(folder.join("tools.cs"), tools).unwrap();
        fs::write(folder.join("bad.cs"), bad).unwrap();
        fs::write(folder.join("schema.txt"), "Transform x:f32 y:f32\n").unwrap();
        let libraries = [folder.join("tools.cs"), folder.join("bad.cs")].map(|file| slashed(&file));
        fs::write(folder.join("libraries.txt"), libraries.join("\n")).unwrap();
        let mut extra = vec![
            "-unsafe+".to_owned(),
            "-features:InterceptorsNamespaces=Coldwave.Generated".to_owned(),
            format!("-analyzer:{}", slashed(&started.generator)),
            format!("-additionalfile:{}", slashed(&folder.join("schema.txt"))),
            format!("-additionalfile:{}", slashed(&folder.join("libraries.txt"))),
        ];
        extra.extend(libraries.iter().cloned());
        let refusals = |printed: &str| {
            let mut said: Vec<String> =
                printed.lines().filter(|line| line.contains("error CW100")).map(str::to_owned).collect();
            said.sort();
            said
        };
        for (round, own) in ["a", "b", "a", "b"].into_iter().enumerate() {
            fs::write(&script, if own == "a" { step.to_owned() } else { format!("{step}{nearer}") }).unwrap();
            let said = refusals(&server::served(started, &out, &script, &extra).unwrap_err());
            let at = |file: &str| said.iter().filter(|line| line.contains(file)).count();
            assert_eq!(at("bad.cs(2,"), 1, "round {round}: {said:?}");
            assert_eq!(at("tools.cs(3,"), usize::from(own == "b"), "round {round}: {said:?}");
            assert!(
                own == "a" || said.iter().any(|line| line.contains("`Outer.Inner.Mine.Pick`")),
                "{said:?}"
            );
        }
        fs::remove_dir_all(folder).unwrap();
    }

    /// .NET is started without its socket for diagnostic tools, around whose making it sets
    /// the whole process's umask to 0177: a folder another thread made in that moment came
    /// out 0600 and could not be entered (`Runtime::start`). The socket is the witness, in
    /// the folder for temporary files, named by the process.
    #[test]
    fn the_runtime_starts_without_the_socket_that_makes_another_thread_s_folders_0600() {
        if super::super::RUNTIME.get_or_init(start).is_err() {
            println!("SKIPPED the_runtime_starts_without_the_socket_that_makes_another_thread_s_folders_0600: no .NET SDK");
            return;
        }
        let ours = format!("dotnet-diagnostic-{}-", std::process::id());
        let sockets: Vec<String> = fs::read_dir(std::env::temp_dir())
            .map(|entries| {
                entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
            })
            .unwrap_or_default();
        let sockets: Vec<&String> = sockets.iter().filter(|name| name.starts_with(&ours)).collect();
        assert!(sockets.is_empty(), "the runtime opened {sockets:?} in {}", slashed(&std::env::temp_dir()));
        assert_eq!(std::env::var(NO_DIAGNOSTIC_SOCKET).as_deref(), Ok("0"));
    }

    /// What `frost` compiles a script with is what the SDK itself defines for the
    /// shipped build of the same .NET (a script's project of every export, `-c Release`), as
    /// MSBuild says, and so is the editor's project for a language server, in any
    /// configuration it is read in.
    #[test]
    fn a_script_is_compiled_with_what_the_sdk_defines_for_its_shipped_build() {
        let Ok(started) = super::super::RUNTIME.get_or_init(start).as_ref() else {
            println!(
                "SKIPPED a_script_is_compiled_with_what_the_sdk_defines_for_its_shipped_build: no .NET SDK"
            );
            return;
        };
        let asked = |project: &Path, configuration: &str| {
            let said = Command::new(&started.dotnet)
                .arg("msbuild")
                .arg(project)
                .args(["-nologo", "-nodeReuse:false", "-t:AddImplicitDefineConstants"])
                .args(["-getProperty:DefineConstants", &format!("-p:Configuration={configuration}")])
                .env("DOTNET_ROOT", started.dotnet.parent().unwrap())
                .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
                .env("DOTNET_NOLOGO", "1")
                .output()
                .unwrap();
            assert!(said.status.success(), "{}", String::from_utf8_lossy(&said.stdout));
            String::from_utf8(said.stdout).unwrap().trim().to_owned()
        };
        let folder = frost_platform::test_folder().join(format!("frost-sdk-defined-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let script = folder.join("Script0.csproj");
        fs::write(&script, super::super::ship::script_project(started.major, &started.generator, "", &[]))
            .unwrap();
        let shipped = asked(&script, "Release");
        assert_eq!(
            defined(started.major),
            shipped,
            "what `frost` defines and what the SDK does for an export"
        );
        assert!(
            shipped.contains(&format!("NET{}_0_OR_GREATER", started.major)) && !shipped.contains("DEBUG")
        );

        let sorted = |text: &str| {
            let mut each: Vec<String> = text.split(';').map(str::to_owned).collect();
            each.sort();
            each
        };
        let game = folder.join("game");
        fs::create_dir_all(&game).unwrap();
        super::super::editor::write(started, &game, (&[], &[]), "").unwrap();
        let project =
            super::super::editor::written(started, &game).unwrap().solution.with_file_name("script.csproj");
        for configuration in ["Debug", "Release"] {
            assert_eq!(
                sorted(&asked(&project, configuration)),
                sorted(&format!("{shipped};FROST_JIT")),
                "the editor's project in {configuration}"
            );
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_error_of_the_compiler_is_a_file_a_line_and_a_message() {
        let said = |file: Option<&str>, line, column, message: &str| Said {
            file: file.map(str::to_owned),
            line,
            column,
            message: message.to_owned(),
        };
        let output = "/tmp/a/step.cs(7,13): error CS1002: ; expected\n/tmp/a/lib/kit.cs(9,1): error CS1513: } expected\n/tmp/a/step.cs(7,13): error CS1002: ; expected\n";
        // Each once, with the compiler's own column, from 1.
        assert_eq!(
            errors(output),
            [
                said(Some("/tmp/a/step.cs"), Some(7), Some(13), "CS1002: ; expected"),
                said(Some("/tmp/a/lib/kit.cs"), Some(9), Some(1), "CS1513: } expected"),
            ]
        );
        // One in what the engine wrote waits for one in the game's own files, and alone has no line.
        let written = "Coldwave.Generator/Bindings/Coldwave.Entry.g.cs(7,71): error CS8757: No overload\n";
        let both = format!("{written}/tmp/a/step.cs(3,19): error CW102: a name of the engine's\n");
        assert_eq!(
            errors(&both),
            [said(Some("/tmp/a/step.cs"), Some(3), Some(19), "CW102: a name of the engine's")]
        );
        assert_eq!(errors(written), [said(None, None, None, "CS8757: No overload")]);
        assert_eq!(
            errors("a.cs(6,15): error CS8983: A 'struct' must include a constructor.")[0].message,
            "CS8983: A 'struct' must include a constructor"
        );
        assert_eq!(
            errors("error CS2001: Source file 'x.cs' could not be found."),
            [said(None, None, None, "CS2001: Source file 'x.cs' could not be found")]
        );
        assert_eq!(
            errors("the compiler did not start\n"),
            [said(None, None, None, "the compiler did not start")]
        );
        assert_eq!(version("10.0.12").core, [10, 0, 12]);
        assert!(version("10.0.401") > version("9.0.900"));
    }
}
