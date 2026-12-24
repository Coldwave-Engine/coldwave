//! Fusion native: a game's Fusion module made into machine code at export, for a player
//! on a desktop or a phone (docs/fusion-native.md has the whole of it).
//!
//! ```text
//! the game's C#  --Fusion (fusion.rs)-->  game.wasm, one WebAssembly module
//!                --wasm2c 1.0.42-->       game.c, game.h: plain C, no runtime beside it
//!                --the target's C compiler, with door.c, wasm-rt.h and simde's header-->
//!                csharp/fusion.dylib      which the player opens (`fusion_native.rs`)
//! ```
//!
//! Three things are needed that a machine may not have: `wasm2c` (it comes with the
//! download, or `FROST_WASM2C` names it, or it is on the `PATH`), held to one version
//! because the C it writes is what is compiled; a C compiler for the target; and nothing
//! else: the two headers and the door are built into `frost`. [`Machine::find`] says in one
//! sentence which is missing, and the export then compiles the game's C# with .NET as it
//! always did.
//!
//! **The flags are the same-result rule.** `-O2` with nothing that lets the compiler
//! change a result: no fast-math, and `-ffp-contract=off` so that a multiplication and an
//! addition are never fused into one instruction (a processor with that instruction would
//! round once where another rounds twice). No `-march`: the code is for the target's
//! baseline, so it does not depend on the machine that exported it. What is still open
//! after that, the sign and payload of a not-a-number, the player closes
//! (`lent.rs`'s `one_nan32`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{sdk, slashed};

/// The version of wasm2c the C is made with: WABT's, which the download carries.
pub const WASM2C: &str = "1.0.42";

/// The door, compiled beside the generated C.
pub(super) const DOOR: &str = include_str!("../fusion/door.c");
/// wasm2c's header for the C it writes (WABT, Apache-2.0).
const RUNTIME_H: &str = include_str!("../../wasm2c/wasm-rt.h");
/// simde's header for WebAssembly's four-row instructions (MIT), which Fusion's widened
/// loops are made of.
const SIMD_H: &str = include_str!("../../simde/simde/wasm/simd128.h");
/// The licences of both, for an export's `licences.txt`.
pub const WASM2C_LICENCE: &str = include_str!("../../wasm2c/LICENSE");
/// simde's licence (its `COPYING`).
pub const SIMDE_LICENCE: &str = include_str!("../../simde/LICENSE");

/// What every target's compile has: see the top of this file. `WASM_RT_MEMCHECK_BOUNDS_CHECK`
/// is a compare against the memory's size before every load and store. wasm2c does not
/// count calls (`WASM_RT_NONCONFORMING_UNCHECKED_STACK_EXHAUSTION`): the module counts its
/// own and stops past 500 deep, on every route (`fusion/emit/depth.rs`), where wasm2c's
/// count was a thread-local looked up on entering and leaving every function.
///
/// `-Wl,-x` leaves the module's own symbols out of the library (every function wasm2c
/// writes, and each of the C compiler's cold paths, has one): 43% of the open world's library
/// was its symbol table. Only global symbols stay, which is the door alone; a crash still
/// names the library and an address.
pub const FLAGS: [&str; 11] = [
    "-std=c11",
    "-O2",
    "-DNDEBUG",
    "-DWASM_RT_MEMCHECK_BOUNDS_CHECK=1",
    "-DWASM_RT_NONCONFORMING_UNCHECKED_STACK_EXHAUSTION=1",
    "-ffp-contract=off",
    "-fno-fast-math",
    "-fvisibility=hidden",
    "-fPIC",
    "-w",
    "-Wl,-x",
];

/// Apple's clang alone: a function is kept whole. Left to itself it moves every place a
/// step may stop (each check before a load or a store) out into a function of its own,
/// each with a name and an entry in the table the system unwinds by: for a game of 832
/// methods, 44,000 of them and a third of the library.
const WHOLE: [&str; 2] = ["-Xclang", "-fno-split-cold-code"];

/// The headers every unit of the C includes beside its own, by the path it names each by.
pub(super) const HEADERS: [(&str, &str); 2] = [("wasm-rt.h", RUNTIME_H), ("simde/wasm/simd128.h", SIMD_H)];

/// What wasm2c writes after every call: the memory's size, read again in case the call
/// made the memory longer. See [`once`].
const AGAIN: &str = "wasm_rt_local_memory_size = (instance->w2c_env_memory)->size;";

/// Whether a module asks for more memory anywhere: see [`once`].
fn grows(c: &str) -> bool {
    c.contains("wasm_rt_grow_memory(")
}

/// The C of a module that never makes its memory longer, with the memory's size read once
/// a function instead of after every call. The proof is in the text: wasm2c writes
/// `wasm_rt_grow_memory` wherever a module asks for more, the door (`door.c`) never changes
/// what it lent while a call runs, and no store can reach the size, which is on the door's
/// stack, outside the memory every store is checked against. With the size one value for
/// the whole function, the C compiler drops a check an earlier one already covers.
fn once(c: &str, grows: bool) -> String {
    if grows {
        return c.to_owned();
    }
    c.split_inclusive('\n').filter(|line| line.trim() != AGAIN).collect()
}

/// Before this line of wasm2c's C its saturating conversions are defined: what [`saturating`]
/// puts in comes there.
const CONVERSIONS_DONE: &str = "#define DEFINE_REINTERPRET(";

/// On arm64, each of WebAssembly's saturating conversions of a float to a whole number as
/// the one instruction that is it: `fcvtzs` and `fcvtzu` round toward zero, give the
/// least or the most there is for a number past either end and 0 for a not-a-number, which
/// is what WebAssembly (and .NET's casts since .NET 9) ask. wasm2c writes each as three
/// comparisons around a C cast, which the C compiler cannot see is that instruction: seven
/// where one does (the `table` kernel: 11% of its instructions). Written as `asm` so that
/// no C rule about a cast past the ends comes in. Every other machine keeps wasm2c's.
const SATURATED: &str = r#"#if defined(__aarch64__)
#define FROST_SAT(name, to, from, op, reg, in) \
  static inline to name(from x) { to r; __asm__(op " %" reg "0, %" in "1" : "=r"(r) : "w"(x)); return r; }
FROST_SAT(frost_sat_s32_f32, s32, f32, "fcvtzs", "w", "s")
FROST_SAT(frost_sat_u32_f32, u32, f32, "fcvtzu", "w", "s")
FROST_SAT(frost_sat_s64_f32, s64, f32, "fcvtzs", "x", "s")
FROST_SAT(frost_sat_u64_f32, u64, f32, "fcvtzu", "x", "s")
FROST_SAT(frost_sat_s32_f64, s32, f64, "fcvtzs", "w", "d")
FROST_SAT(frost_sat_u32_f64, u32, f64, "fcvtzu", "w", "d")
FROST_SAT(frost_sat_s64_f64, s64, f64, "fcvtzs", "x", "d")
FROST_SAT(frost_sat_u64_f64, u64, f64, "fcvtzu", "x", "d")
#undef I32_TRUNC_SAT_S_F32
#undef I32_TRUNC_SAT_U_F32
#undef I64_TRUNC_SAT_S_F32
#undef I64_TRUNC_SAT_U_F32
#undef I32_TRUNC_SAT_S_F64
#undef I32_TRUNC_SAT_U_F64
#undef I64_TRUNC_SAT_S_F64
#undef I64_TRUNC_SAT_U_F64
#define I32_TRUNC_SAT_S_F32(x) ((u32)frost_sat_s32_f32(x))
#define I32_TRUNC_SAT_U_F32(x) frost_sat_u32_f32(x)
#define I64_TRUNC_SAT_S_F32(x) ((u64)frost_sat_s64_f32(x))
#define I64_TRUNC_SAT_U_F32(x) frost_sat_u64_f32(x)
#define I32_TRUNC_SAT_S_F64(x) ((u32)frost_sat_s32_f64(x))
#define I32_TRUNC_SAT_U_F64(x) frost_sat_u32_f64(x)
#define I64_TRUNC_SAT_S_F64(x) ((u64)frost_sat_s64_f64(x))
#define I64_TRUNC_SAT_U_F64(x) frost_sat_u64_f64(x)
#endif

"#;

/// wasm2c's C with [`SATURATED`] after its own saturating conversions.
fn saturating(c: &str) -> String {
    match c.find(CONVERSIONS_DONE) {
        Some(at) => format!("{}{SATURATED}{}", &c[..at], &c[at..]),
        None => c.to_owned(),
    }
}

/// Before this line of wasm2c's C its `wasm_quiet` and `wasm_quietf` are defined: what
/// [`widening`] puts in comes there.
const QUIETS_DONE: &str = "static double wasm_floor(double x) {";

/// On arm64, a float made a double and a double made a float as the one instruction each is
/// (`fcvt`). wasm2c writes `(f64)wasm_quietf(x)` and `(f32)wasm_quiet(x)` (and uses those
/// two nowhere else): a not-a-number has its quiet bit set first, then the C cast, five
/// instructions and a branch where one does, on every load of a float column into a double
/// (the sprite scene: 20 of 106 instructions a sprite). The quieting changes no bit: IEEE
/// 754 has a conversion give a quiet not-a-number, and `fcvt` makes it by setting that same
/// bit and keeping the payload (or, in the mode that gives the default one, gives that
/// whatever was quieted), which is the instruction .NET's conversions are on arm64. Written
/// as `asm` so that no C compiler folds a conversion there and back away (LLVM may, keeping
/// a signalling not-a-number as it was). Every other machine keeps wasm2c's.
const WIDENED: &str = r#"#if defined(__aarch64__)
static inline f64 frost_widened(f32 x) { f64 r; __asm__("fcvt %d0, %s1" : "=w"(r) : "w"(x)); return r; }
static inline f32 frost_narrowed(f64 x) { f32 r; __asm__("fcvt %s0, %d1" : "=w"(r) : "w"(x)); return r; }
#define wasm_quietf(x) frost_widened(x)
#define wasm_quiet(x) frost_narrowed(x)
#endif

"#;

/// wasm2c's C with [`WIDENED`] after its own quieting.
fn widening(c: &str) -> String {
    match c.find(QUIETS_DONE) {
        Some(at) => format!("{}{WIDENED}{}", &c[..at], &c[at..]),
        None => c.to_owned(),
    }
}

/// wasm2c's C of `module` as it is compiled: every rewrite here and of `covered.rs`,
/// `scaled.rs` and `constants.rs`. Each looks at one function at a time, or at the top of
/// the file, so the functions are shared out and written again at once.
fn rewritten(c: &str, module: &[u8], held: bool) -> String {
    let grows = grows(c);
    let (top, functions) = functions(c);
    // Which accesses the module marks: believed when the C has the module's functions.
    let marks = super::covered::accesses(module).filter(|marks| marks.len() == functions.len());
    let functions: Vec<_> = functions
        .into_iter()
        .enumerate()
        .map(|(at, function)| (function, marks.as_ref().map(|marks| &marks[at][..])))
        .collect();
    let top = super::constants::top(&widening(&saturating(&once(top, grows))));
    // A share is several functions: some are a line, some a script's whole step.
    let share = functions.len().div_ceil(64).max(1);
    let shares = crate::at_once::at_once(functions.chunks(share).collect(), |share| {
        let mut out = String::new();
        for (function, marks) in share {
            let c = once(function, grows);
            let c = super::covered::function(&c, marks.unwrap_or_default(), held);
            out += &super::constants::function(&super::scaled::c(&c, held));
        }
        out
    });
    top + &shares.concat()
}

/// wasm2c's C as its top and each function of the module's own, with what is between it and
/// the next.
fn functions(c: &str) -> (&str, Vec<&str>) {
    // Where each function starts: after the blank line or the `}` before its first line.
    let mut starts = Vec::new();
    let mut from = 0;
    while let Some(at) = c[from..].find(BEGUN).map(|at| from + at) {
        starts.push(c[..at].rfind("\n}\n").map_or(0, |end| end + 3).max(from));
        from = at + BEGUN.len();
    }
    let ends = starts.iter().skip(1).copied().chain([c.len()]);
    let functions = starts.iter().zip(ends).map(|(start, end)| &c[*start..end]).collect();
    (&c[..starts.first().copied().unwrap_or(c.len())], functions)
}

/// The first line of every function of the module's own in wasm2c's C.
pub(super) const BEGUN: &str = "\n  FUNC_PROLOGUE;\n";

/// What a game's module is compiled for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The system `frost` runs on: `csharp/fusion.dylib` (or `.so`) in the game's folder.
    Desktop,
    /// An iPhone or its simulator: a framework of the app's, `ColdwaveFusion`.
    Ios {
        /// For the simulator on this Mac, not a phone.
        simulator: bool,
    },
    /// Arm64 Android: `libvenfusion.so` beside the player in the apk. With the NDK's
    /// folder of compilers and the API level the app is for.
    Android {
        /// `toolchains/llvm/prebuilt/HOST/bin` of the NDK.
        tools: PathBuf,
        /// The least Android API the app runs on.
        api: u32,
    },
}

/// The tools one export compiles a game's module with.
#[derive(Clone, Debug)]
pub struct Machine {
    wasm2c: PathBuf,
    compiler: Vec<String>,
    target: Target,
    /// The oracle's C: every check kept, each mark held to what was reached (`covered.rs`).
    held: bool,
    /// The compiler's own words for its version (`xcrun clang` is asked as `xcrun clang
    /// --version`): what a kept library is kept by with the compiler's arguments.
    version: Vec<u8>,
}

/// What was made.
#[derive(Clone, Debug)]
pub struct Built {
    /// Each file written, as its path from the folder it was made into, with its size.
    pub files: Vec<(String, u64)>,
    /// The folder the generated C is kept in, for a person who wants to read it: a folder
    /// of its own under the key of what it was made from, never written again.
    pub kept: PathBuf,
    /// The compiler, as it was run.
    pub compiler: String,
}

fn said(output: &std::process::Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

fn runs(command: &mut Command) -> Option<String> {
    let output = command.output().ok().filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

impl Machine {
    /// Finds wasm2c and the target's C compiler, or says in one sentence what is missing
    /// and what to install. `beside` is where a downloaded `frost` has its `wasm2c`.
    pub fn find(target: Target, beside: Option<PathBuf>) -> Result<Self, String> {
        let exe = std::env::consts::EXE_SUFFIX;
        let named = std::env::var_os("FROST_WASM2C").map(PathBuf::from);
        let wasm2c = named
            .or(beside.map(|folder| folder.join(format!("wasm2c{exe}"))).filter(|file| file.is_file()))
            .unwrap_or_else(|| PathBuf::from(format!("wasm2c{exe}")));
        // Both tools are asked at once: each is a process.
        let (writer, compiler) = std::thread::scope(|scope| {
            let writer = scope.spawn(|| runs(Command::new(&wasm2c).arg("--version")));
            let compiler = Self::compiler(&target);
            (writer.join().unwrap_or_default(), compiler)
        });
        match writer {
            Some(version) if version == WASM2C => {}
            Some(version) => {
                return Err(format!(
                    "`{}` is wasm2c {version} and Fusion compiles a game's code with wasm2c {WASM2C}, the one the download with C# carries (or name one with FROST_WASM2C)",
                    slashed(&wasm2c)
                ))
            }
            None => {
                return Err(format!(
                    "there is no wasm2c {WASM2C} here (WABT's tool that writes a game's compiled module as C): it comes with the download with C#, or name one with FROST_WASM2C"
                ))
            }
        }
        let (compiler, version) = compiler?;
        // A test's `frost` makes the oracle's C when told: a released one reads nothing.
        let held = cfg!(debug_assertions) && std::env::var_os("FROST_FUSION_HELD").is_some();
        Ok(Self { wasm2c, compiler, target, held, version })
    }

    /// The target's C compiler with every argument that is the target's, and its own words
    /// for its version.
    fn compiler(target: &Target) -> Result<(Vec<String>, Vec<u8>), String> {
        let exe = std::env::consts::EXE_SUFFIX;
        let mac = std::env::consts::OS == "macos";
        let mut version = None;
        let compiler: Vec<String> = match target {
            Target::Desktop => {
                // On a Mac with no command line tools `cc` is a stub that opens a window.
                if mac && runs(Command::new("xcode-select").arg("-p")).is_none() {
                    return Err("there is no C compiler here: install Xcode's command line tools (`xcode-select --install`)".to_owned());
                }
                let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
                let Some(said) = runs(Command::new(&cc).arg("--version")) else {
                    return Err(format!("there is no C compiler here (`{cc}` did not run): install clang or gcc, or name one with CC"));
                };
                let mut compiler = vec![cc];
                if said.contains("Apple clang") {
                    compiler.extend(WHOLE.map(str::to_owned));
                }
                version = Some(said);
                if mac {
                    let arch = if std::env::consts::ARCH == "aarch64" { "arm64" } else { "x86_64" };
                    compiler.extend(
                        ["-arch", arch, "-mmacosx-version-min=11.0", "-dynamiclib"].map(str::to_owned),
                    );
                } else {
                    compiler.push("-shared".to_owned());
                }
                compiler
            }
            Target::Ios { simulator } => {
                let sdk = if *simulator { "iphonesimulator" } else { "iphoneos" };
                let Some(root) = runs(Command::new("xcrun").args(["--sdk", sdk, "--show-sdk-path"])) else {
                    return Err(format!("Xcode's {sdk} SDK is not here (`xcrun --sdk {sdk} --show-sdk-path` failed): install Xcode"));
                };
                let end = if *simulator { "-simulator" } else { "" };
                let triple = format!("arm64-apple-ios{}{end}", crate::IOS_VERSION);
                let name = format!("@rpath/{FRAMEWORK}.framework/{FRAMEWORK}");
                [
                    "xcrun",
                    "clang",
                    WHOLE[0],
                    WHOLE[1],
                    "-target",
                    &triple,
                    "-isysroot",
                    &root,
                    "-dynamiclib",
                    "-install_name",
                    &name,
                ]
                .map(str::to_owned)
                .to_vec()
            }
            Target::Android { tools, api } => {
                let clang = tools.join(format!("aarch64-linux-android{api}-clang{exe}"));
                if !clang.is_file() {
                    return Err(format!("the Android NDK's compiler is not at `{}`", slashed(&clang)));
                }
                vec![slashed(&clang), "-shared".to_owned(), "-Wl,-z,max-page-size=16384".to_owned()]
            }
        };
        let tool = if compiler[0] == "xcrun" { &compiler[..2] } else { &compiler[..1] };
        let version = version.or_else(|| runs(Command::new(&tool[0]).args(&tool[1..]).arg("--version")));
        Ok((compiler, version.unwrap_or_default().into_bytes()))
    }

    /// The same tools, making the oracle's C: for a test that holds the marks.
    pub fn holding(mut self) -> Self {
        self.held = true;
        self
    }

    /// Writes `module` into `folder` as the C it is compiled from: `game.wasm`, wasm2c's
    /// `game.c` and `game.h` of it (the module is named `game`, the names `door.c` calls),
    /// and beside them the door and the two headers. Everything a C compiler needs, and
    /// what a person reads to see what their C# became.
    /// Gives what `game.c` holds.
    pub fn c_of(&self, module: &[u8], folder: &Path) -> Result<String, String> {
        let wrote =
            |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", slashed(at));
        fs::create_dir_all(folder.join("simde/wasm")).map_err(|error| wrote(folder, error))?;
        let headers = HEADERS.map(|(name, text)| (name, text.as_bytes()));
        for (name, text) in [("game.wasm", module), ("door.c", DOOR.as_bytes())].into_iter().chain(headers) {
            let file = folder.join(name);
            fs::write(&file, text).map_err(|error| wrote(&file, error))?;
        }
        let running = frost_profile::span("compile.c.wasm2c");
        let made = Command::new(&self.wasm2c)
            .args(["game.wasm", "-n", "game", "-o", "game.c"])
            .current_dir(folder)
            .output()
            .map_err(|error| format!("wasm2c did not start: {error}"))?;
        if !made.status.success() {
            return Err(format!("wasm2c refused the game's module: {}", said(&made).trim()));
        }
        drop(running);
        let _span = frost_profile::span("compile.c.rewrite");
        let file = folder.join("game.c");
        let c = fs::read_to_string(&file).map_err(|error| wrote(&file, error))?;
        let c = rewritten(&c, module, self.held);
        fs::write(&file, &c).map_err(|error| wrote(&file, error))?;
        Ok(c)
    }

    /// Compiles `module` (Fusion's WebAssembly of the whole game) into the library the
    /// target's player opens, under `into`: the game's folder for a desktop, the app for
    /// iOS, the folder of the apk's libraries for Android. With `owners` (Fusion's map of
    /// whose each function is, `Game::owners`) the C is compiled in units by owner, each
    /// kept by its content (`units.rs`); with none, as one unit.
    pub fn build(&self, module: &[u8], owners: Option<&str>, into: &Path) -> Result<Built, String> {
        let wrote =
            |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", slashed(at));
        let _span = frost_profile::span("compile.c");
        let cache = sdk::work().join("fusion-native");
        let folders = cache.join("c");
        fs::create_dir_all(&folders).map_err(|error| wrote(&folders, error))?;
        // The C alone in a folder of this export's own: what the library is kept by
        // (`kept.rs`), with the compiler as it says it is. Once compiled it is kept under
        // that same key in `c/`, renamed into place whole and never written again, and that
        // folder is the one named to the person: another export at once, in this program
        // or another, has its own (before, one folder `c` was every export's, and the one
        // named was whichever wrote last). `FROST_FUSION_C` names a folder of the caller's
        // own, written in place.
        let own = std::env::var_os("FROST_FUSION_C").map(PathBuf::from);
        let work = own.clone().unwrap_or_else(|| frost_platform::beside(&folders.join("c")));
        let _ = fs::remove_dir_all(&work);
        // A module compiled before (`units::Before`): its library is the one made then.
        // One another program takes away meanwhile is made again.
        let looking = frost_profile::span("compile.c.look");
        let before =
            super::units::Before::of(&cache, module, owners, &self.compiler, &self.version, self.held);
        if let Some(place) = own.is_none().then(|| before.found(&folders)).flatten() {
            if let Ok(built) = self.placed(&place.join("made"), into, place) {
                return Ok(built);
            }
        }
        drop(looking);
        let built = self.compiled(module, owners, into, &cache, &work, &self.version);
        let _keeping = frost_profile::span("compile.c.keep");
        if own.is_some() {
            return built.map(|built| Built { kept: work, ..built });
        }
        let Ok(mut built) = built else {
            let _ = fs::remove_dir_all(&work);
            return built;
        };
        // Under the key of what it was made from (the kept result's own name).
        let key = built.kept.file_name().map(PathBuf::from).unwrap_or_default();
        let place = folders.join(key);
        let used = place.join("used");
        let _ = fs::write(work.join("used"), "");
        frost_platform::put_whole(&work, &place).map_err(|error| wrote(&place, error))?;
        before.made(&place);
        // Kept by another export first: used now, so it is the last to go.
        let _ = fs::File::options()
            .write(true)
            .open(&used)
            .and_then(|file| file.set_modified(std::time::SystemTime::now()));
        super::kept::prune(&folders, KEPT_C);
        built.kept = place;
        Ok(built)
    }

    /// `build`'s work in `work`: the C written, compiled (or its library kept from before),
    /// and the library put under `into`. `kept` is the kept result's folder.
    fn compiled(
        &self,
        module: &[u8],
        owners: Option<&str>,
        into: &Path,
        cache: &Path,
        work: &Path,
        version: &[u8],
    ) -> Result<Built, String> {
        let wrote =
            |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", slashed(at));
        let work = work.to_owned();
        let c = self.c_of(module, &work)?;
        fs::write(work.join("compiler.txt"), version).map_err(|error| wrote(&work, error))?;
        // A module that asks the engine: wasm2c then declares its two imports, which the
        // door defines only when told (`door.c`).
        // So with one whose loops are cut into chunks, and `env.chunks`.
        let header = fs::read_to_string(work.join("game.h")).unwrap_or_default();
        let (asks, cuts) = (header.contains(ENGINE), header.contains(CHUNKS));
        let said = work.join("said.txt");
        let log = fs::File::create(&said).map_err(|error| wrote(&said, error))?;
        let made = work.join("made");
        let mut compiler = self.compiler.clone();
        compiler.extend(
            FLAGS
                .iter()
                .chain(asks.then_some(&ASKS))
                .chain(cuts.then_some(&CUTS))
                .map(|flag| flag.to_string()),
        );
        let kept = super::units::made(&compiler, version, &c, &work, cache, owners, &log);
        let (kept, _, _) = kept.map_err(|error| format!("the C compiler did not start: {error}"))?;
        if !made.is_file() {
            return Err(format!(
                "the C compiler refused the game's code (it is kept in `{}`): {}",
                slashed(&work),
                fs::read_to_string(&said).unwrap_or_default().trim()
            ));
        }
        self.placed(&made, into, kept)
    }

    /// Puts the library `made` where the target's player opens it, under `into`, made
    /// from the C kept in `kept`.
    fn placed(&self, made: &Path, into: &Path, kept: PathBuf) -> Result<Built, String> {
        let wrote =
            |at: &Path, error: std::io::Error| format!("`{}` could not be written: {error}", slashed(at));
        let (name, more) = match &self.target {
            Target::Desktop => (format!("csharp/fusion.{}", std::env::consts::DLL_EXTENSION), None),
            Target::Ios { simulator } => {
                let platform = if *simulator { "iPhoneSimulator" } else { "iPhoneOS" };
                let plist =
                    super::phone::framework_plist(FRAMEWORK, "dev.coldwave.framework.fusion", platform);
                let folder = format!("Frameworks/{FRAMEWORK}.framework");
                (format!("{folder}/{FRAMEWORK}"), Some((format!("{folder}/Info.plist"), plist)))
            }
            Target::Android { .. } => ("libvenfusion.so".to_owned(), None),
        };
        let library = into.join(&name);
        fs::create_dir_all(library.parent().unwrap_or(into)).map_err(|error| wrote(&library, error))?;
        fs::copy(made, &library).map_err(|error| wrote(&library, error))?;
        let size =
            |file: &Path| fs::metadata(file).map(|file| file.len()).map_err(|error| wrote(file, error));
        let mut files = vec![(name, size(&library)?)];
        if let Some((name, text)) = more {
            let file = into.join(&name);
            fs::write(&file, &text).map_err(|error| wrote(&file, error))?;
            files.push((name, text.len() as u64));
        }
        Ok(Built { files, kept, compiler: self.compiler.join(" ") })
    }
}

/// What wasm2c names the import `engine.call` in the header it writes, and what the door
/// is then compiled with (`door.c`).
const ENGINE: &str = "w2c_engine_call";
/// The define a module that asks the engine is compiled with.
pub const ASKS: &str = "-DFROST_FUSION_ENGINE";
/// What wasm2c names the import `env.chunks`, and the define the door is then compiled
/// with: the module's loops are cut into chunks (`fusion/emit/wide/chunks.rs`).
const CHUNKS: &str = "w2c_env_chunks";
/// The define a module whose loops are cut into chunks is compiled with.
pub const CUTS: &str = "-DFROST_FUSION_CHUNKS";

/// How many folders of C the cache keeps (`c/`), the used last: each is a game's whole
/// module as C, about a megabyte for a fixture's.
const KEPT_C: usize = 16;

/// The framework a game's Fusion code is in, in an iOS app.
const FRAMEWORK: &str = "ColdwaveFusion";

#[cfg(test)]
mod tests {
    use super::super::constants;
    use super::*;

    #[test]
    fn the_flags_forbid_what_changes_a_result_and_ask_for_no_processor() {
        assert!(FLAGS.contains(&"-ffp-contract=off") && FLAGS.contains(&"-fno-fast-math"));
        assert!(FLAGS.contains(&"-DWASM_RT_MEMCHECK_BOUNDS_CHECK=1"));
        for flag in FLAGS {
            assert!(!flag.starts_with("-march") && !flag.starts_with("-mcpu") && !flag.starts_with("-mfma"));
            assert!(!flag.contains("fast") || flag == "-fno-fast-math", "{flag}");
            assert!(!matches!(flag, "-O3" | "-Ofast"), "{flag}");
        }
    }

    #[test]
    fn the_size_is_read_once_unless_the_module_makes_its_memory_longer() {
        let call = "  var_i0 = w2c_game_f2(instance, var_i0);\n";
        let c = format!("{call}  {AGAIN}\n  var_l5 = var_i0;\n");
        assert_eq!(once(&c, grows(&c)), format!("{call}  var_l5 = var_i0;\n"));
        let more = format!("{c}  var_i0 = wasm_rt_grow_memory(instance->w2c_env_memory, var_i0);\n");
        assert_eq!(once(&more, grows(&more)), more);
    }

    /// The C is cut where a function ends, whatever stands between two, and nothing is lost.
    #[test]
    fn the_c_is_its_top_and_each_function_of_the_module_s_own() {
        let one = |at: usize| {
            format!(
                "u32 w2c_game_f{at}(w2c_game* instance) {{\n  FUNC_PROLOGUE;\n  if (var_i0) {{\n  }}\n}}\n"
            )
        };
        let top = "static double wasm_floor(double x) {\n  return x;\n}\n";
        let between = "\nstatic const u8 data[] = {\n  0x61,\n};\n\n";
        let c = format!("{top}{between}{}{between}{}{}", one(0), one(1), one(2));
        let (first, all) = functions(&c);
        assert_eq!(first, top);
        assert_eq!(all, [format!("{between}{}", one(0)), format!("{between}{}", one(1)), one(2)]);
        assert_eq!(functions(top), (top, Vec::new()));
        // Written again by shares, as it is whole.
        assert_eq!(rewritten(&c, b"", false), constants::top(&widening(&c)));
    }

    /// Each saturating conversion as arm64 makes it is WebAssembly's (which Rust's `as`
    /// is too): every edge of every kind, compiled and run here on an arm64 machine.
    #[test]
    fn a_conversion_past_either_end_or_of_a_not_a_number_is_webassembly_s_on_arm64() {
        if !cfg!(target_arch = "aarch64") || Command::new("cc").arg("--version").output().is_err() {
            return eprintln!("skipping: not an arm64 machine with a C compiler");
        }
        let inputs = [
            0.0,
            -0.0,
            0.5,
            -0.5,
            0.999,
            -0.999,
            1.5,
            -1.5,
            2147483647.0,
            2147483648.0,
            -2147483648.0,
            -2147483649.0,
            4294967295.0,
            4294967296.0,
            9.3e18,
            9.3e19,
            1.9e19,
            -9.3e18,
            3.4e38,
            -3.4e38,
            1e300,
            -1e300,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            -f64::NAN,
            1e-45,
            -1e-300,
        ];
        let folder = std::env::temp_dir().join(format!("frost-saturated-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let listed: Vec<String> = inputs.iter().map(|x| format!("{:?}", x.to_bits())).collect();
        let program = format!(
            "#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n\
             typedef uint32_t u32; typedef int32_t s32; typedef uint64_t u64; typedef int64_t s64;\n\
             typedef float f32; typedef double f64;\n{SATURATED}\
             int main(void) {{ static const u64 bits[] = {{{}}};\n\
             for (unsigned i = 0; i < sizeof bits / sizeof bits[0]; i++) {{ f64 d; memcpy(&d, &bits[i], 8); f32 f = (f32)d;\n\
             printf(\"%u %u %llu %llu %u %u %llu %llu\\n\", I32_TRUNC_SAT_S_F32(f), I32_TRUNC_SAT_U_F32(f),\n\
             (unsigned long long)I64_TRUNC_SAT_S_F32(f), (unsigned long long)I64_TRUNC_SAT_U_F32(f),\n\
             I32_TRUNC_SAT_S_F64(d), I32_TRUNC_SAT_U_F64(d), (unsigned long long)I64_TRUNC_SAT_S_F64(d),\n\
             (unsigned long long)I64_TRUNC_SAT_U_F64(d)); }} return 0; }}\n",
            listed.iter().map(|bits| format!("{bits}ull")).collect::<Vec<_>>().join(", ")
        );
        fs::write(folder.join("sat.c"), program).unwrap();
        let built =
            Command::new("cc").args(["-O2", "sat.c", "-o", "sat"]).current_dir(&folder).output().unwrap();
        assert!(built.status.success(), "{}", said(&built));
        let ran = Command::new(folder.join("sat")).output().unwrap();
        let wanted: String = inputs
            .iter()
            .map(|&d| {
                let f = d as f32;
                format!(
                    "{} {} {} {} {} {} {} {}\n",
                    f as i32 as u32,
                    f as u32,
                    f as i64 as u64,
                    f as u64,
                    d as i32 as u32,
                    d as u32,
                    d as i64 as u64,
                    d as u64
                )
            })
            .collect();
        assert_eq!(String::from_utf8_lossy(&ran.stdout), wanted);
        fs::remove_dir_all(&folder).unwrap();
    }

    /// A float made a double and a double made a float as arm64's one instruction leave
    /// what wasm2c's quieting and cast leave, and what Rust's `as` (and .NET's conversion,
    /// the same instruction) leaves: every not-a-number of a float, of either sign, quiet
    /// and signalling with every payload, and of a double every payload's highest 23 bits
    /// (the quiet bit among them) with its lowest 4, the infinities among them.
    /// Compiled with the export's flags, run here on an arm64 machine. Each side folds the
    /// bits into one number; the folds are compared.
    #[test]
    fn widening_and_narrowing_leave_the_bits_quieting_first_leaves_on_arm64() {
        if !cfg!(target_arch = "aarch64") || Command::new("cc").arg("--version").output().is_err() {
            return eprintln!("skipping: not an arm64 machine with a C compiler");
        }
        // The doubles: the exponent all ones, the payload's highest 23 bits (the quiet bit
        // among them) and its lowest 4 from the index, and the sign.
        fn double(i: u64) -> u64 {
            (i >> 27 << 63) | (0x7FF << 52) | ((i >> 4) << 29 & ((1 << 52) - 1)) | (i & 15)
        }
        const DOUBLES: u64 = 1 << 28;
        let fold = |sum: u64, bits: u64| (sum ^ bits).wrapping_mul(0x100_0000_01b3);
        let mut wanted = [0xcbf2_9ce4_8422_2325u64; 2];
        for i in 0..1u64 << 24 {
            // Every float whose exponent is all ones (the infinities among them), each sign.
            let f = f32::from_bits(((i as u32 >> 23) << 31) | 0x7F80_0000 | (i as u32 & 0x7F_FFFF));
            wanted[0] = fold(wanted[0], (f as f64).to_bits());
        }
        for i in 0..DOUBLES {
            wanted[1] = fold(wanted[1], u64::from((f64::from_bits(double(i)) as f32).to_bits()));
        }
        let folder = std::env::temp_dir().join(format!("frost-widened-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        // wasm2c's own quieting, as its C writes it, beside ours.
        let program = format!(
            "#include <math.h>\n#include <stdint.h>\n#include <stdio.h>\n#include <string.h>\n\
             typedef uint32_t u32; typedef uint64_t u64; typedef float f32; typedef double f64;\n\
             static float quiet_nanf(float x) {{ uint32_t t; memcpy(&t, &x, 4); t |= 0x7fc00000lu; memcpy(&x, &t, 4); return x; }}\n\
             static double quiet_nan(double x) {{ uint64_t t; memcpy(&t, &x, 8); t |= 0x7ff8000000000000llu; memcpy(&x, &t, 8); return x; }}\n\
             static double wasm_quiet(double x) {{ return isnan(x) ? quiet_nan(x) : x; }}\n\
             static float wasm_quietf(float x) {{ return isnan(x) ? quiet_nanf(x) : x; }}\n\
             static u64 widened_by_wasm2c(f32 x) {{ f64 d = (f64)wasm_quietf(x); u64 b; memcpy(&b, &d, 8); return b; }}\n\
             static u32 narrowed_by_wasm2c(f64 x) {{ f32 f = (f32)wasm_quiet(x); u32 b; memcpy(&b, &f, 4); return b; }}\n\
             {WIDENED}\
             static u64 double_of(u64 i) {{\n\
               return (i >> 27 << 63) | (0x7FFull << 52) | ((i >> 4) << 29 & ((1ull << 52) - 1)) | (i & 15); }}\n\
             #define FOLD(s, b) (((s) ^ (b)) * 0x100000001b3ull)\n\
             int main(void) {{ u64 ours[2] = {{0xcbf29ce484222325ull, 0xcbf29ce484222325ull}}, theirs[2] = {{ours[0], ours[1]}};\n\
               for (u64 i = 0; i < (1ull << 24); i++) {{ u32 b = ((u32)(i >> 23) << 31) | 0x7f800000u | ((u32)i & 0x7fffffu);\n\
                 volatile f32 f; memcpy((void*)&f, &b, 4); f64 d = (f64)wasm_quietf(f); u64 w; memcpy(&w, &d, 8);\n\
                 ours[0] = FOLD(ours[0], w); theirs[0] = FOLD(theirs[0], widened_by_wasm2c(f)); }}\n\
               for (u64 i = 0; i < {DOUBLES}ull; i++) {{ u64 b = double_of(i); volatile f64 d; memcpy((void*)&d, &b, 8);\n\
                 f32 f = (f32)wasm_quiet(d); u32 n; memcpy(&n, &f, 4);\n\
                 ours[1] = FOLD(ours[1], (u64)n); theirs[1] = FOLD(theirs[1], (u64)narrowed_by_wasm2c(d)); }}\n\
               printf(\"%llu %llu %llu %llu\\n\", (unsigned long long)ours[0], (unsigned long long)ours[1],\n\
                 (unsigned long long)theirs[0], (unsigned long long)theirs[1]); return 0; }}\n"
        );
        fs::write(folder.join("widened.c"), program).unwrap();
        let built = Command::new("cc")
            .args(FLAGS.iter().filter(|flag| !flag.starts_with("-Wl")))
            .args(["widened.c", "-o", "widened"])
            .current_dir(&folder)
            .output()
            .unwrap();
        assert!(built.status.success(), "{}", said(&built));
        let ran = Command::new(folder.join("widened")).output().unwrap();
        let [w, n] = wanted;
        assert_eq!(String::from_utf8_lossy(&ran.stdout), format!("{w} {n} {w} {n}\n"));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn widening_is_put_in_after_wasm2c_s_quieting_and_not_where_there_is_none() {
        let c = "static float wasm_quietf(float x) {\n}\n\nstatic double wasm_floor(double x) {\n";
        let widened = widening(c);
        assert!(widened.find(WIDENED).unwrap() > c.find("wasm_quietf").unwrap());
        assert!(widened.ends_with(&format!("{WIDENED}{QUIETS_DONE}\n")));
        assert_eq!(widening("int x;\n"), "int x;\n");
    }

    #[test]
    fn the_headers_and_the_door_are_the_ones_the_door_s_names_expect() {
        assert!(DOOR.contains("frost_fusion_door") && DOOR.contains("#define FROST_FUSION_ABI 9"));
        assert!(
            RUNTIME_H.contains("WASM_RT_MEMCHECK_BOUNDS_CHECK") && SIMD_H.contains("simde/wasm/simd128.h")
        );
        assert!(WASM2C_LICENCE.contains("Apache License") && SIMDE_LICENCE.contains("Evan Nemerson"));
        // What the player answers to is what the door says.
        assert!(DOOR.contains("#define FROST_FUSION_OUT (-2147418114)"));
        assert_eq!(-0x7FFF_0002_i32, -2_147_418_114);
    }

    #[test]
    fn a_machine_with_no_wasm2c_is_told_where_one_comes_from() {
        let nowhere = frost_platform::test_folder().join("frost-no-wasm2c-here");
        // Only when this machine has none on its path and the test names none.
        if std::env::var_os("FROST_WASM2C").is_some()
            || runs(Command::new("wasm2c").arg("--version")).is_some()
        {
            return;
        }
        let said = Machine::find(Target::Desktop, Some(nowhere)).unwrap_err();
        assert!(said.contains("wasm2c 1.0.42") && said.contains("FROST_WASM2C"), "{said}");
    }
}
