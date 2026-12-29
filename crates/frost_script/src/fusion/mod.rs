//! Fusion trees compiled to WebAssembly, without .NET or a compiler at export time.
//! The only entry is [`game`]; no file is read or written here.
pub(super) mod collect;
pub(super) mod copies;
pub(super) mod emit;
pub(super) mod escape;
mod filled;
pub(super) mod fold;
pub(super) mod game;
pub(super) mod kept;
pub(super) mod lasting;
mod lists;
mod methods;
mod named;
pub(super) mod once;
pub(super) mod passes;
pub(super) mod read;
pub(super) mod resume;
mod rewrite;
mod rings;
pub(super) mod scalars;
pub(super) mod text;
pub(super) mod tree;
pub(super) mod wasm;
mod why;
pub use game::{game, game_collecting, game_for, island, reach, Collecting, Game};
pub use methods::Method;
pub use why::{Said, Why};
pub(super) const PRELUDE: &str = include_str!("prelude.ir");
/// .NET's seeded `Random`, as trees: added to every module, and left out again by folding
/// unless a script calls it.
pub(super) const RANDOM: &str = include_str!("../../dotnet-random/random.ir");
/// What Fusion does with text: `text/Text.cs`, as the walk compiles it (`text/text.ir`).
pub(super) const TEXT: &str = include_str!("text/text.ir");
/// Where the number of a call's site is in the first word a module hands the engine, above
/// the call's own number (`emit/engine.rs`; `csharp/calls/sites.rs` reads it).
pub const ENGINE_SITE: u32 = 16;
/// The call that reads a number by the field key a `World.Get`'s site resolved, which the
/// module was lent with its ring (`emit/engine.rs`, `csharp/calls/sites.rs`): no call of
/// .NET's library has it (theirs are numbered below `calls::COUNT`).
pub const ENGINE_READ: u32 = 0x7F00;
/// The call that hands the engine a list of 32-bit numbers, as one text of their bits, two
/// units a number, for the call after it to take (`Mesh.Make`: `csharp/calls/mesh.rs`). Its
/// text is the array itself, wherever it is in the module's memory, so a list as long as a
/// mesh needs no room in the call's buffer. No call of .NET's library has it.
pub const ENGINE_RUN: u32 = 0x7F01;
/// Beside a call's own number, marks a `World.Find` of a name written in the code, or an
/// `Input.Get` or `Input.Held` of an action written in the code, asked by a module that has
/// a ring: its answer holds for the whole step, and the host lends it with the ring from the
/// next step on, for the module to read in place of asking (`emit/engine.rs`, `steady_first`;
/// `csharp/calls/sites.rs`, `Steady`). No call of .NET's library has it.
pub const ENGINE_STEADY: u32 = 0x8000;
/// Its licence, for the list of what a game exported with it has in it.
pub const RANDOM_LICENCE: &str = include_str!("../../dotnet-random/LICENSE.TXT");
/// musl's sine and cosine two lanes at a time, as trees: added by the emitter to a module
/// with a loop four rows at a time that asks one, and to no other ([`lanes`]).
const LANES: &str = include_str!("lanes.ir");

/// A name as a script's trees have it in a game's module (`sN.` and the method) or alone:
/// what is before the method's own name, and the name.
fn prefixed(name: &str) -> (&str, &str) {
    let own = name.rsplit('.').next().unwrap_or(name);
    (&name[..name.len() - own.len()], own)
}

/// Of a method that is musl's sine or cosine of a `double` (`dotnet/lib/Musl.cs`), the
/// routine of `lanes.ir` that answers two lanes of both at once, as the same script names
/// it, and whether the method is the cosine.
pub(super) fn lanes_of(name: &str) -> Option<(String, bool)> {
    let (prefix, own) = prefixed(name);
    let cosine = match own {
        "musl_sin_2" => false,
        "musl_cos_2" => true,
        _ => return None,
    };
    Some((format!("{prefix}musl_turns"), cosine))
}

/// Whether a call of the method stays a call: musl's sine and cosine of a `double`, so that
/// a loop four rows at a time sees what it asks, `RemPio2`, which their routine of two
/// lanes asks of a lane beyond its own reduction, and that routine's way for lanes of any
/// size, which nearly no pair takes (`tree.rs`, `folds`).
pub(super) fn kept_a_call(name: &str) -> bool {
    lanes_of(name).is_some() || matches!(prefixed(name).1, "musl_rempio2" | "musl_turns_any")
}

/// The routines named (each as [`lanes_of`] names it), as a module's methods and structs:
/// each with its script's name before it, so that a lane beyond its reduction is that
/// script's `RemPio2`'s.
pub(super) fn lanes(wanted: &[String]) -> Result<tree::Module, String> {
    let mut out = tree::Module::empty();
    for name in wanted {
        let mut module = read::read(&text::parse(LANES)?)?;
        fold::named(&mut module, prefixed(name).0);
        out.functions.append(&mut module.functions);
        out.structs.append(&mut module.structs);
    }
    Ok(out)
}

/// Where the step's arena is for a method a module gives out alone (a test's, a tool's):
/// right after the module's own 64 KiB. In a game the player says where it is, in the
/// loan's words 8 and 9: a web player takes it from its own memory when a module needs one
/// (`fusion_host.rs`), a desktop's lends the step above it (`fusion_room.rs`).
pub const ARENA_BASE: u32 = 65_536;
/// How many bytes everything a step makes with `new`, `stackalloc` and a `List` may take
/// together: the arena is emptied when the step begins.
pub const ARENA_SIZE: u32 = 8 << 20;
/// Added to a stop's line when the arena was full.
pub const ARENA_FULL: u32 = 1 << 29;
/// How many bytes the persistent heap of the statics area begins with: everything the
/// script's static fields hold, for as long as the game runs. The player makes the area
/// larger between steps (`fusion_room.rs`, `fusion_host.rs`): twice as large when a
/// collection leaves more than half of the heap in use, and large enough for what a step
/// that stopped on a full heap asked for, which then runs again. A collection makes its
/// copies in the room past the area, not in the step's arena. 4 MiB since 9 Dec 2026; a
/// fixed size, which a collection's copies in the arena held to under 5.3 MiB, until 16
/// Dec 2026.
pub const LASTING_SIZE: u32 = 4 << 20;
/// The most bytes the statics area may come to: past it the player refuses in words. With
/// its room (twice it) and the arena it stays inside the 4 GiB a module addresses.
pub const LASTING_MOST: u32 = 1 << 30;
/// Added to a stop's line when the persistent heap was full.
pub const LASTING_FULL: u32 = 1 << 28;
/// Added to a stop's line when the texts one call handed the engine were longer together
/// than the call's buffer (`tree::ENGINE_UNITS` code units).
pub const ENGINE_FULL: u32 = 1 << 26;
/// Added to the line of a stop that is the engine's refusal (`EngineError`), which nothing
/// caught: the host then says the engine's sentence, and the line of the change refused.
pub const ENGINE_REFUSED: u32 = 1 << 25;
/// Added to a stop's line (which is then none) when calls nested deeper than [`DEEPEST`].
pub const DEEP: u32 = 1 << 24;
/// How many calls may be nested, counted by the module itself on every route
/// (`emit/depth.rs`), so a method that calls itself without end stops the step the same
/// way natively and on a page.
pub const DEEPEST: u32 = 500;
/// Added to a stop's line when the stop says something (a `throw` with a message): the
/// address of its words, a `str`, is then in the module's memory at [`SAID_AT`].
pub const SAID: u32 = 1 << 27;
/// Where in the module's own memory that address is (`emit/caught.rs`).
pub const SAID_AT: u32 = 40;

/// A loop over a part's rows, as Fusion compiled it: the script and the method it is
/// written in (a method folded into another is said under the one it is folded into, at
/// its own line), and none when it goes four rows at a time, or the first thing in the
/// way of that, in a game author's words (`emit/wide/names.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loop {
    /// The script's file, as the game names it.
    pub script: String,
    /// The method it is compiled in, as the trees name it (`class_method`).
    pub method: String,
    /// Its line in the file it is written in.
    pub line: u32,
    /// None when it goes four rows at a time; else the first thing in the way.
    pub why: Option<String>,
    /// Written by hand with .NET's vectors (`Vector128<T>`, `Vector4`).
    pub hand: bool,
    /// Its rows cut into chunks a desktop's or a phone's player runs on several threads
    /// (`emit/wide/chunks.rs`).
    pub threads: bool,
    /// The part whose rows it looks up for each of its own, four at a time
    /// (`emit/wide/looked.rs`).
    pub looks: Option<String>,
}

/// A call of the engine a script's method makes, as Fusion wrote it (`emit/engine.rs`): the
/// script and the method as [`Loop`] says them, the line of the statement it is written in,
/// its number in the engine's library for C# (`dotnet/lib/Calls.cs`), and how the module
/// asks it. Said for whoever asks what a step pays for; nothing compiled depends on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The script's file, as the game names it.
    pub script: String,
    /// The method it is compiled in, as the trees name it (`class_method`).
    pub method: String,
    /// The line of the statement it is written in, in the file that statement is in.
    pub line: u32,
    /// Its number in `dotnet/lib/Calls.cs`; for `"maths"`, its place among the engine's
    /// maths (`Maths.Sin` to `Cbrt`, as `dotnet/Fusion.Engine.cs`'s `Carried`).
    pub op: u32,
    /// How it is asked: `"maths"`, one of the engine's maths (`engine.math`); `"key"`, a `World.Get` of a number read by the key its site
    /// resolved; `"number"`, `"truth"` or `"text"`, a `World.Set` of one the module writes
    /// down itself; `"written"`, by its names, every text written in the code; `"made"`,
    /// by its names with a text the step made.
    pub how: &'static str,
}
