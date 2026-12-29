//! A whole game's module: every script's trees in one, each under names of its own, with
//! the door a player calls; and beside it, for each script, what the player is given in
//! place of its source: which script of the module it is, the parts its step is lent, and
//! what it keeps.

use std::collections::HashMap;

pub use super::collect::Collecting;
use super::read;
use super::rewrite::{asks, casts};
use super::text;
use super::tree::{Module, Param, Type};
use super::{fold, Loop, PRELUDE, RANDOM, TEXT};
use crate::at_once::at_once;
use crate::fusion::emit::{self, door::Script};

/// A name of the project as C# has it: every run of letters and digits starts with a
/// capital and what is between runs goes; one that would start with a digit, or be
/// nothing, has `_` in front. The generator's own rule (`Bindings.Name`).
pub fn named(name: &str) -> String {
    let (mut out, mut start) = (String::new(), true);
    for letter in name.chars() {
        if !letter.is_alphanumeric() {
            start = true;
        } else if start {
            out.extend(letter.to_uppercase());
            start = false;
        } else {
            out.push(letter);
        }
    }
    if out.chars().next().is_none_or(|first| first.is_ascii_digit()) {
        out.insert(0, '_');
    }
    out
}

/// By a part's name in C#: its name in the project, and its fields in the game's own
/// order, named as the columns' structs name them, with the world's three lists after them.
fn schema(text: &str) -> HashMap<String, (String, Vec<String>)> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let part = words.next()?;
            let fields = words.map(|field| named(field.split(':').next().unwrap_or(field)));
            Some((
                named(part),
                (part.to_owned(), fields.chain(emit::door::LISTS.map(str::to_owned)).collect()),
            ))
        })
        .collect()
}

/// Compile the walk's trees for every script into one module. Nothing is written to disk.
/// `schema` is one part per line, followed by its `field:type` words in world order.
/// Each script is `(file name, tree text)`; descriptions are returned in the same order.
pub fn game(schema_text: &str, scripts: &[(&str, &str)]) -> Result<Game, String> {
    game_with(schema_text, scripts, super::passes::Passes::said())
}

/// The same for a page (`native` false: [`game`]'s module, byte for byte) or for machine
/// code (a desktop's or a phone's), whose module also has what only machine code can use
/// (`passes::Passes::machine`).
pub fn game_for(schema_text: &str, scripts: &[(&str, &str)], native: bool) -> Result<Game, String> {
    super::game_collecting(schema_text, scripts, native, super::Collecting::said())
}

/// The same, said which of the optimiser's passes run: a game's module has all of them.
pub fn game_with(
    schema_text: &str,
    scripts: &[(&str, &str)],
    passes: super::passes::Passes,
) -> Result<Game, String> {
    built(schema_text, scripts, passes, Collecting::said())
}

/// [`game_for`]'s, said when its persistent heap is collected: a test's, to hold that
/// when is not seen.
pub fn game_collecting(
    schema_text: &str,
    scripts: &[(&str, &str)],
    native: bool,
    collecting: Collecting,
) -> Result<Game, String> {
    built(
        schema_text,
        scripts,
        super::passes::Passes { machine: native, ..super::passes::Passes::said() },
        collecting,
    )
}

/// One script read, under names of its own: its trees, what a player is told of it, its
/// ways in, and what it keeps (its names' beginning, its static fields, the classes they
/// can hold, and their mark: `kept.rs`).
struct Read {
    module: Module,
    described: String,
    door: Script,
    kept: Kept,
}

type Kept = (String, Vec<(String, Type)>, Vec<(String, u32)>, (u32, Vec<(u32, usize)>));

fn built(
    schema_text: &str,
    scripts: &[(&str, &str)],
    passes: super::passes::Passes,
    collecting: Collecting,
) -> Result<Game, String> {
    let reading = frost_profile::span("compile.emit.read");
    let parts = schema(schema_text);
    let mut options = emit::Options { vectors: true, exports: HashMap::new(), door: None, passes };
    let mut engine = Module::empty();
    engines(&mut engine)?;
    // Each script alone, at once with the others: none knows another's names.
    let one = |(at, (file, source)): (usize, &(&str, &str))| -> Result<Read, String> {
        let forms = text::parse(source).map_err(|error| format!("{file}: {error}"))?;
        let mut module = read::read(&forms).map_err(|error| format!("{file}: {error}"))?;
        // A game's own code never has the bits of a float as a whole number: only the
        // engine's remainder does (`emit/held.rs` says what rests on this).
        if let Some(line) = module.functions.iter().find_map(|function| casts(&function.body)) {
            return Err(format!("{file}: line {line}: the trees cast a number's bits, which no game's code may; this is a fault of the engine's"));
        }
        let last = super::methods::own_lines(&module).into_values().map(|(_, last)| last).max();
        let held = super::kept::held(&module);
        let mark = (super::kept::mark(&held), super::kept::before(&held));
        fold::named(&mut module, &format!("s{at}."));
        // The lists the script keeps are made as a way in begins and handed back as it ends.
        super::lists::wrap(&mut module, &format!("s{at}.")).map_err(|error| format!("{file}: {error}"))?;
        let [step] = &module.steps[..] else {
            return Err(format!("{file}: a player with no .NET in it runs only compiled code, and this script has no `Step` in a class marked `[FusionCompile]`; Fusion is the web route: mark every C# Step class [FusionCompile] and export again"));
        };
        let function = module
            .functions
            .iter()
            .find(|f| f.name == step.function)
            .ok_or_else(|| format!("{file}: no method is called `{}`", step.function))?;
        // And what the engine calls as a scene starts and after a put back: `OnScene`, `OnRestore`.
        let ways = [module.scenes.first().cloned(), module.restores.first().cloned()];
        // What the step is lent, in the order of its parameters, and what it keeps.
        let mut lent = HashMap::new();
        let mut wants = Vec::new();
        let mut keeps = Vec::new();
        let mut writes = Vec::new();
        let mut uses = Vec::new();
        for param in &function.params {
            match param {
                Param::Columns(name, columns) => {
                    let part = &step
                        .lent
                        .iter()
                        .find(|(param, _)| param == name)
                        .ok_or_else(|| format!("{file}: nothing says which part `{name}` is"))?
                        .1;
                    let (part, fields) = parts
                        .get(part)
                        .ok_or_else(|| format!("{file}: the game has no part called `{part}`"))?;
                    lent.insert(
                        name.clone(),
                        (
                            wants.len() as u32,
                            fields
                                .iter()
                                .enumerate()
                                .map(|(place, field)| (field.clone(), place as u32))
                                .collect(),
                        ),
                    );
                    // What the script may write of the part, as its compiler found it for
                    // every host. It errs towards writing, so it has every column these
                    // trees write; one it has not would be left with the processor's own
                    // not-a-number, so that is refused here and never shipped.
                    if let Some(may) = module.writes.iter().flatten().find(|(of, _)| of == part) {
                        let missed = columns.iter().find(|column| {
                            column.written && !may.1.iter().any(|field| named(field) == column.name)
                        });
                        if let Some(column) = missed {
                            return Err(format!("{file}: the step writes `{name}.{}`, which is not among the columns it is said to write; this is a fault of the engine's", column.name));
                        }
                        writes.push(part.clone());
                        writes.extend(may.1.iter().map(|field| format!("{part}.{field}")));
                    }
                    // Which of the part's columns (its fields in the world's order, then
                    // the three lists) the step takes at all: a player that copies them
                    // copies no other.
                    uses.push(part.clone());
                    uses.extend(
                        columns
                            .iter()
                            .filter_map(|column| fields.iter().position(|field| *field == column.name))
                            .map(|at| at.to_string()),
                    );
                    wants.push(part.clone());
                }
                Param::State(_, of) => {
                    for (field, kept) in
                        emit::door::kept_fields(&module, of).map_err(|error| format!("{file}: {error}"))?
                    {
                        keeps.push(format!("{field}:{}", kept.word()));
                    }
                }
                Param::Value(..) => {}
            }
        }
        // A stop names the script's own line. The player this was tried in expects a line
        // of some other text and a list to trace it back by, so the list says each line
        // is itself.
        let lines: Vec<String> = (0..=last.unwrap_or(0)).map(|line| line.to_string()).collect();
        // Trees that do not say what the script may write (older ones) give no such line,
        // and the player then takes every column for written.
        let writes = match module.writes {
            Some(_) => format!("writes {}\n", writes.join(" ")),
            None => String::new(),
        };
        // A script that reads the world's checksum (call 75) says the word, as its C# would: the
        // session works the checksum out for a game whose scripts name it (`checksum.rs`).
        let sums = module.functions.iter().any(|function| asks(&function.body, 75));
        let described = format!(
            "compiled {at}\nwants {}\nkeeps {}\n{writes}uses {}\nstops 0 {}\n{}{}",
            wants.join(" "),
            keeps.join(" "),
            uses.join(" "),
            lines.join(" "),
            if ways[0].is_some() { "scene\n" } else { "" },
            if ways[1].is_some() { "restore\n" } else { "" }
        ) + if sums { "checksum\n" } else { "" };
        // Only the step, the `OnScene` and the `OnRestore` are ways in: what else a script
        // has is there if one of them calls it.
        for function in &mut module.functions {
            function.entry = function.name == step.function || ways.contains(&Some(function.name.clone()));
        }
        let door = Script { step: step.function.clone(), ways, lent };
        // A script names the engine's classes as it names a struct: they are objects too.
        fold::objects_of(&mut module, &engine);
        let kept = (format!("s{at}."), super::kept::held(&module), std::mem::take(&mut module.kinds), mark);
        Ok(Read { module, described, door, kept })
    };
    let mut whole = Module::empty();
    let (mut door, mut described) = (Vec::new(), Vec::new());
    // Each script's static fields, as the module names them, and the classes they can hold.
    let mut kept = Vec::new();
    for read in at_once(scripts.iter().enumerate().collect(), one) {
        let Read { mut module, described: says, door: way, kept: held } = read?;
        door.push(way);
        described.push(says);
        kept.push(held);
        whole.structs.append(&mut module.structs);
        whole.functions.append(&mut module.functions);
        whole.statics.append(&mut module.statics);
        whole.inits.append(&mut module.inits);
    }
    whole.structs.append(&mut engine.structs);
    whole.functions.append(&mut engine.functions);
    drop(reading);
    let folding = frost_profile::span("compile.emit.fold");
    super::lasting::settle(&mut whole);
    whole.reached = super::kept::reaches(&whole);
    let own = super::methods::own_lines(&whole);
    fold::fold(&mut whole, true);
    if passes.scalars {
        super::scalars::replace(&mut whole);
    }
    if passes.once {
        super::once::hoist(&mut whole);
    }
    // What hands each script's static fields out by value and takes them back, for the
    // world to keep them (`kept.rs`).
    for (at, (prefix, statics, kinds, mark)) in kept.iter().enumerate() {
        let saves = super::kept::add(&mut whole, prefix, statics, kinds, (mark.0, &mark.1))?;
        if saves.is_some() {
            described[at].push_str("saves\n");
        }
        whole.saves.push(saves);
    }
    // And what lets go of what the static fields no longer reach (`collect.rs`).
    let kinds: Vec<_> = kept.iter().map(|(prefix, _, kinds, _)| (prefix.clone(), kinds.clone())).collect();
    whole.collects = collecting.add(&mut whole, &kinds)?;
    // Folding may have taken every one of its methods into its callers: what was asked is
    // in the scripts' trees.
    let random = scripts.iter().any(|(_, source)| source.contains("(call frost.random."));
    // And .NET's sort, which the walk writes into a script's own trees when it sorts.
    let sorts = scripts.iter().any(|(_, source)| {
        ["(fn fusedsort_", "(fn fusedorder<", "(fn fusedfloats<"].iter().any(|made| source.contains(made))
    });
    // And musl's maths (`dotnet/lib/Musl.cs`), in the trees of a script that asks a sine.
    let maths = scripts.iter().any(|(_, source)| source.contains("(fn musl_"));
    options.door = Some(door);
    drop(folding);
    let writing = frost_profile::span("compile.emit.write");
    let emitted = emit::emit(&whole, &options)?;
    drop(writing);
    let _span = frost_profile::span("compile.emit.say");
    if emitted.arena {
        // A player lends the step above the arena (`fusion_room.rs`).
        for description in &mut described {
            description.push_str(&format!("arena {}\n", super::ARENA_SIZE));
        }
    }
    if emitted.statics > 0 {
        // And the statics area after the arena, which it keeps from step to step.
        for description in &mut described {
            description.push_str(&format!("statics {}\n", emitted.statics));
        }
        // And where each script's counters are in it (`kept.rs`, `COUNTERS`).
        let laid = emit::laid(&whole)?;
        for (at, (prefix, statics, ..)) in kept.iter().enumerate() {
            for name in super::kept::counters(prefix, statics) {
                let place = laid.get(&name).ok_or_else(|| format!("the counter `{name}` has no place"))?;
                described[at].push_str(&format!("counter {place}\n"));
            }
        }
    }
    // Each loop over a part's rows, by its script: a function is `sN.` and its name, and
    // one a `try` calls has a second copy of it (`copies.rs`), said once. A loop written
    // by hand with vectors goes four rows at a time as written.
    let mut loops: Vec<Loop> = Vec::new();
    let (cut, looked) = (emitted.cut, emitted.looked);
    let hand = emitted.hand.into_iter().map(|(function, line)| (function, line, None, true));
    for (function, line, why, hand) in emitted.loops.into_iter().map(|(f, l, w)| (f, l, w, false)).chain(hand)
    {
        let Some((script, method)) = function.strip_prefix('s').and_then(|rest| rest.split_once('.')) else {
            continue;
        };
        let Some((file, _)) = script.parse::<usize>().ok().and_then(|at| scripts.get(at)) else { continue };
        // Not the engine's own methods (`#...`), nor a loop with no line of the script's.
        if method.starts_with('#') || line == 0 {
            continue;
        }
        let threads = cut.iter().any(|(cut, at)| *cut == function && *at == line);
        let looks =
            looked.iter().find(|(of, at, _)| *of == function && *at == line).map(|(.., into)| into.clone());
        let method = method.strip_suffix(super::copies::CAUGHT).unwrap_or(method);
        let (script, method, why) = ((*file).to_owned(), method.to_owned(), why.map(super::methods::tidied));
        let one = Loop { script, method, line, why, hand, threads, looks };
        if !loops.contains(&one) {
            loops.push(one);
        }
    }
    loops.sort_by(|a, b| (&a.script, a.line, &a.method).cmp(&(&b.script, b.line, &b.method)));
    // Each call of the engine by its script, said as the loops are; a copy a `try` reaches
    // and a method written twice say each call once.
    let mut calls: Vec<super::Call> = Vec::new();
    for (function, line, op, how) in emitted.called {
        let Some((script, method)) = function.strip_prefix('s').and_then(|rest| rest.split_once('.')) else {
            continue;
        };
        let Some((file, _)) = script.parse::<usize>().ok().and_then(|at| scripts.get(at)) else { continue };
        if method.starts_with('#') || line == 0 {
            continue;
        }
        let method = method.strip_suffix(super::copies::CAUGHT).unwrap_or(method).to_owned();
        let one = super::Call { script: (*file).to_owned(), method, line, op, how };
        if !calls.contains(&one) {
            calls.push(one);
        }
    }
    calls.sort_by(|a, b| (&a.script, a.line, &a.method, a.op).cmp(&(&b.script, b.line, &b.method, b.op)));
    let owners = super::methods::owners(&emitted.functions, scripts);
    let functions = super::methods::named(emitted.functions, &own, scripts);
    Ok(Game {
        functions,
        owners,
        bytes: emitted.bytes,
        descriptions: described,
        widened: emitted.widened,
        loops,
        calls,
        random,
        sorts,
        maths,
        engine: emitted.engine,
    })
}

/// The methods of one script that can be called alone, compiled by themselves: a module
/// that gives each of `alone` out under its own name, and whatever they reach. Each takes
/// and gives its numbers one by one, a struct as its fields in order.
pub fn island(source: &str, alone: &[&str]) -> Result<Vec<u8>, String> {
    island_collecting(source, alone, Collecting::said())
}

/// The same, said when its persistent heap is collected.
pub fn island_collecting(source: &str, alone: &[&str], collecting: Collecting) -> Result<Vec<u8>, String> {
    island_with(source, alone, collecting, super::passes::Passes::said())
}

/// The same, said which of the optimiser's passes run.
pub fn island_with(
    source: &str,
    alone: &[&str],
    collecting: Collecting,
    passes: super::passes::Passes,
) -> Result<Vec<u8>, String> {
    Ok(island_emitted(source, alone, collecting, passes)?.bytes)
}

/// The same, with what the emitter says of the module beside its bytes: its loops.
pub fn island_emitted(
    source: &str,
    alone: &[&str],
    collecting: Collecting,
    passes: super::passes::Passes,
) -> Result<emit::Emitted, String> {
    let forms = text::parse(source)?;
    let mut module = read::read(&forms)?;
    for function in &mut module.functions {
        function.entry = alone.contains(&function.name.as_str());
    }
    engines(&mut module)?;
    super::lasting::settle(&mut module);
    fold::fold(&mut module, true);
    if passes.scalars {
        super::scalars::replace(&mut module);
    }
    if passes.once {
        super::once::hoist(&mut module);
    }
    let kinds = [(String::new(), module.kinds.clone())];
    module.collects = collecting.add(&mut module, &kinds)?;
    let options = emit::Options { vectors: true, exports: HashMap::new(), door: None, passes };
    emit::emit(&module, &options)
}

/// Every method of one trees file in one module: each of `alone` given out under its own
/// name, as [`island`] gives it, and every one of `kept` in the module whether or not
/// anything in it calls it. It is how a count of the methods the walk says it compiled is
/// held to the emitter: a method is counted when its function is written into a module.
pub fn reach(source: &str, alone: &[&str], kept: &[&str]) -> Result<Vec<u8>, String> {
    let forms = text::parse(source)?;
    let mut module = read::read(&forms)?;
    for function in &mut module.functions {
        function.entry = alone.contains(&function.name.as_str());
    }
    engines(&mut module)?;
    super::lasting::settle(&mut module);
    let named: std::collections::HashSet<&str> = module.functions.iter().map(|f| f.name.as_str()).collect();
    if let Some(missing) = kept.iter().find(|name| !named.contains(**name)) {
        return Err(format!("the trees have no function called `{missing}`"));
    }
    module.reached = kept.iter().map(|name| (*name).to_owned()).collect();
    fold::fold(&mut module, true);
    // The same passes a game's module has, so the count is of what a game is given.
    let passes = super::passes::Passes::said();
    if passes.scalars {
        super::scalars::replace(&mut module);
    }
    if passes.once {
        super::once::hoist(&mut module);
    }
    let kinds = [(String::new(), module.kinds.clone())];
    module.collects = Collecting::Half.add(&mut module, &kinds)?;
    let options = emit::Options { vectors: true, exports: HashMap::new(), door: None, passes };
    Ok(emit::emit(&module, &options)?.bytes)
}

/// The engine's own methods added to a module: the remainder of floats, .NET's seeded
/// `Random` with its class, and text. Folding leaves out again what nothing calls.
fn engines(module: &mut Module) -> Result<(), String> {
    for text in [PRELUDE, RANDOM, TEXT] {
        let mut more = text::parse(text).and_then(|forms| read::read(&forms))?;
        module.functions.append(&mut more.functions);
        module.structs.append(&mut more.structs);
    }
    // A script names the engine's classes as it names a struct: they are objects too.
    fold::objects(module);
    Ok(())
}

/// The compiled module and the text a player receives for each script.
pub struct Game {
    /// One WebAssembly module, shared by the game's scripts.
    pub bytes: Vec<u8>,
    /// How many counted loops were emitted four rows at a time.
    pub widened: usize,
    /// Every loop over a part's rows, in the order of its script and line.
    pub loops: Vec<Loop>,
    /// Every call of the engine a script's method makes, in the order of its script and line.
    pub calls: Vec<super::Call>,
    /// Each function of the module that is a method of a script or of the engine's library,
    /// in the module's order: what `frost fusion inspect --functions` says of each.
    pub functions: Vec<super::Method>,
    /// Whose each function is, for the C it is compiled from (`methods.rs`, `owners`).
    pub owners: String,
    /// Script descriptions, in the order of the trees passed to [`game`].
    pub descriptions: Vec<String>,
    /// Whether it has .NET's seeded `Random` in it ([`super::RANDOM_LICENCE`] is its licence).
    pub random: bool,
    /// Whether it has .NET's sort in it (`dotnet/lib/FusedSort.cs`, adapted from .NET's
    /// runtime: [`super::RANDOM_LICENCE`] is its licence too).
    pub sorts: bool,
    /// Whether it has musl's maths in it (`dotnet/lib/Musl.cs`, musl's routines in C#; MIT).
    pub maths: bool,
    /// Whether it asks the engine: it then brings in `engine.call` and `engine.math`, which
    /// whoever runs it answers (the page's glue, or the native door's host).
    pub engine: bool,
}
