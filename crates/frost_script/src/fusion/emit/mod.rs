//! From the walk's trees to WebAssembly. One function of the script is one function of
//! the module; a struct held as a value is its fields side by side; what the script keeps
//! is reached through an address; a column is an address and its part's row count.
//!
//! Three things can stop a step: an index out of its column, a whole number divided by
//! zero, or the smallest signed whole number divided by -1. Each first writes the script's line into the module's one
//! kept number and then traps, so the player can say where.

use std::collections::HashMap;

use crate::fusion::tree::{
    vectors, Arg, Binary, Expr, Function, Module, Param, Scalar, Stmt, Type, Unary, Vector,
};
use crate::fusion::wasm::{self, sleb, uleb, EMPTY, F32, F64, I32, I64, V128};

mod again;
mod append;
mod binary;
mod caught;
mod code;
mod depth;
pub(super) mod door;
mod engine;
mod expr;
mod heap;
mod held;
mod keeps;
mod layout;
mod made;
mod places;
mod ranged;
mod sized;
mod statics;
mod stmt;
mod stops;
mod sure;
mod twins;
mod vector;
mod written;
#[cfg(test)]
pub use sure::CHECKS;
mod wide {
    mod aligned;
    mod arrays;
    mod body;
    pub(super) mod chunks;
    pub(super) mod codes;
    mod counted;
    mod down;
    pub(super) mod looked;
    mod musl;
    mod names;
    pub(super) mod shape;
    mod turns;
    pub(super) mod write;
    pub(super) use arrays::Rows;
    pub(super) use musl::Turns;
    pub(super) use names::{columned, held, indexed, rowed};
    pub(super) use shape::{Frame, Lane, Step, Truth};
}
pub use again::{emit, laid};
use layout::{field, kind, leaves, object_size, shift, stride, structure};
pub use made::{Emitted, Options};
use places::{Columns, Place};
use stmt::Loop;

struct Writer<'a> {
    module: &'a Module,
    index: &'a HashMap<String, usize>,
    code: Vec<u8>,
    params: Vec<u8>,
    locals: Vec<u8>,
    values: HashMap<String, (u32, Type)>,
    kept: HashMap<String, (u32, String)>,
    columns: HashMap<String, Columns>,
    depth: u32,
    loops: Vec<Loop>,
    /// Counters known to stay inside a part's rows: the counter, the part.
    /// And how many rows from the counter on are: one, or as many as a loop written by
    /// hand goes up a turn (`sure.rs`, `strided`).
    inside: Vec<(String, String, u32)>,
    line: u32,
    vectors: bool,
    /// How many loops were written four rows at a time.
    widened: usize,
    /// While a loop is being read for that: its body's locals, each one's lanes and the
    /// locals that hold four rows of it; and the steps read so far.
    wide: HashMap<String, (wide::Lane, u32, u32)>,
    steps: Vec<wide::Step>,
    /// And: the rows the statement being read is for (none: every row), the methods
    /// folded into the loop that are being read, how often the body uses and writes each
    /// name, what each local of the method that only holds another holds, the
    /// whole-number sums it adds up, and why it is not of the shape.
    under: Option<wide::Truth>,
    frames: Vec<wide::Frame>,
    used: HashMap<String, usize>,
    assigned: HashMap<String, usize>,
    held: HashMap<String, String>,
    sums: Vec<(String, u32)>,
    arrays: Vec<wide::Rows>,
    /// In a four-row loop whose end is reached before it: the locals of the addresses it
    /// goes up from (`wide/write.rs`).
    reached: Option<Vec<u32>>,
    /// In a turn of several vectors: the rows this one is past the counter; what it holds apart.
    ahead: u32,
    apart: Vec<(u32, u32)>,
    /// In the turns of a loop counted down (`wide/down.rs`, machine code's module): the
    /// counter and its twin in 64 bits, which a row's address is summed from.
    walked: Option<(u32, u32)>,
    why: Option<String>,
    /// Each loop over a part's rows, by its line: none for four rows at a time, or why not.
    said: Vec<(u32, Option<String>)>,
    /// The lines of the loops written by hand with vectors (`vector.rs`), and whether what
    /// is being written has used one.
    hand: Vec<u32>,
    vectored: bool,
    /// Its loops whose rows were cut into chunks (`wide/chunks.rs`).
    cut: wide::chunks::Cutting,
    /// The folded methods being written: where each one's end is, and its value's locals.
    returns: Vec<(u32, u32, u32)>,
    /// Whether anything was taken from the step's arena.
    allocates: bool,
    /// How far the module's own functions are from the first: its imports come before them.
    base: u32,
    /// Whether anything was asked of the engine (`engine.rs`).
    asks: bool,
    /// Each call of the engine written: its statement's line, its number and how it is
    /// asked (`crate::fusion::Call`).
    called: Vec<(u32, u32, &'static str)>,
    /// The routines of musl's sine and cosine two lanes at a time (`lanes.ir`) that a loop
    /// four rows at a time asked for and the module does not have yet.
    routines: Vec<String>,
    /// The sines and cosines a loop four rows at a time has worked out (`wide/musl.rs`).
    turns: wide::Turns,
    /// A loop's row looked up by a thing or a slot (`wide/looked.rs`).
    looks: wide::looked::Looks,
    /// Where each static field is in the statics area (`statics.rs`), and its type.
    statics: &'a HashMap<String, (u32, Type)>,
    /// Whether the statics area has a persistent heap: a static field holds an address.
    heap: bool,
    /// Whether what is being made lasts: it is then taken from that heap (`heap.rs`).
    lasting: bool,
    /// A list that is growing: its new array is made where the list is.
    beside: Option<u32>,
    /// The `try`s being written, the outermost first (`caught.rs`), and by its name the
    /// line and the words of what each `try` written so far caught, and its body's block.
    tries: Vec<caught::Try>,
    caught: HashMap<String, (u32, u32, u32)>,
    /// Set by `places.rs` just before it writes a call that gives back a `ref`: the call
    /// leaves the address, not the value there. Taken by that call before its arguments.
    addressing: bool,
    /// Whether this is a copy that gives a stop back to its caller, and what it returns.
    copy: bool,
    results: Vec<u8>,
    /// Whether the stop being written is the engine refusing a call.
    refusing: bool,
    /// Which of the optimiser's passes run.
    passes: crate::fusion::passes::Passes,
    /// What is known of the locals at the place being written (`sure.rs`).
    sure: sure::Sure,
    /// The method's arrays whose every element is -1 or below a local (`ranged.rs`).
    family: Vec<(String, String)>,
    /// The method's first accesses of things, and which ones read the thing's end first.
    firsts: sure::Firsts,
    /// The module's data segment, carried from each function written to the next.
    data: heap::Data,
    /// Whether this function counts how deep calls are nested (`depth.rs`).
    counted: bool,
    /// How many `while` bodies the code being written is in (`binary.rs`'s `held_bits`).
    walking: u32,
}

pub(super) fn written(
    module: &Module,
    options: &Options,
    engine: bool,
    chunked: bool,
) -> Result<Emitted, String> {
    let base = if engine { engine::IMPORTS } else { 0 } + u32::from(chunked);
    let index: HashMap<String, usize> =
        module.functions.iter().enumerate().map(|(at, f)| (f.name.clone(), at)).collect();
    let (statics, fields, heap) = statics::layout(module)?;
    let area = fields + if heap { statics::LIMIT_BYTES + crate::fusion::LASTING_SIZE } else { 0 };
    let mut written = Vec::new();
    let mut widened = 0;
    let mut loops = Vec::new();
    let mut hand = Vec::new();
    let mut cut = Vec::new();
    let mut looked = Vec::new();
    let mut called = Vec::new();
    let mut functions = Vec::new();
    let mut allocates = false;
    let mut asks = false;
    let mut lanes: Vec<String> = Vec::new();
    let mut data = heap::Data::default();
    let counted = depth::counted(module);
    let mut chunks = Vec::new();
    #[cfg(test)]
    let mut entries = Vec::new();
    for function in &module.functions {
        // A method in which an access wanted its thing reached by a first access before it
        // is written again, each of those first accesses reading its thing's last byte
        // first (`sure.rs`); what the first writing counted is not counted twice.
        let mut reading = Vec::new();
        #[cfg(test)]
        let checks = CHECKS.with(std::cell::Cell::get);
        let (mut writer, takes, results) = loop {
            let mut writer = Writer {
                module,
                index: &index,
                code: Vec::new(),
                params: Vec::new(),
                locals: Vec::new(),
                values: HashMap::new(),
                kept: HashMap::new(),
                columns: HashMap::new(),
                depth: 0,
                loops: Vec::new(),
                inside: Vec::new(),
                line: 0,
                vectors: options.vectors,
                widened: 0,
                wide: HashMap::new(),
                steps: Vec::new(),
                under: None,
                frames: Vec::new(),
                used: HashMap::new(),
                assigned: HashMap::new(),
                held: HashMap::new(),
                sums: Vec::new(),
                arrays: Vec::new(),
                reached: None,
                ahead: 0,
                apart: Vec::new(),
                walked: None,
                why: None,
                said: Vec::new(),
                hand: Vec::new(),
                cut: wide::chunks::Cutting { before: chunks.len() as u32, ..Default::default() },
                vectored: false,
                returns: Vec::new(),
                allocates: false,
                base,
                asks: false,
                called: Vec::new(),
                routines: Vec::new(),
                turns: wide::Turns::default(),
                looks: wide::looked::Looks::default(),
                statics: &statics,
                heap,
                lasting: false,
                beside: None,
                tries: Vec::new(),
                caught: HashMap::new(),
                addressing: false,
                copy: function.name.ends_with(crate::fusion::copies::CAUGHT),
                results: Vec::new(),
                refusing: false,
                passes: options.passes,
                sure: sure::Sure::sized(
                    if options.passes.checks { sized::family(function) } else { Vec::new() },
                    options.passes.covered && options.passes.machine,
                ),
                family: if options.passes.checks {
                    ranged::family(module, &function.body)
                } else {
                    Vec::new()
                },
                firsts: sure::Firsts { reading: reading.clone(), ..sure::Firsts::default() },
                data: std::mem::take(&mut data).owned(&function.name, options),
                counted: counted.contains(&function.name),
                walking: 0,
            };
            let mut takes = Vec::new();
            for param in &function.params {
                let first = writer.params.len() as u32;
                match param {
                    Param::Value(name, of) => {
                        takes.extend(
                            leaves(module, of)?
                                .into_iter()
                                .map(|(_, scalar)| format!("value {scalar:?}").to_lowercase()),
                        );
                        writer.params.extend(leaves(module, of)?.into_iter().map(|(_, scalar)| kind(scalar)));
                        writer.values.insert(name.clone(), (first, of.clone()));
                    }
                    Param::State(name, of) => {
                        takes.push("state".to_owned());
                        writer.params.push(I32);
                        writer.kept.insert(name.clone(), (first, of.clone()));
                    }
                    Param::Columns(name, fields) => {
                        let (mut held, mut lengths) = (HashMap::new(), HashMap::new());
                        for column in fields {
                            takes.push(
                                format!("column {name} {} {:?}", column.name, column.element).to_lowercase(),
                            );
                            held.insert(column.name.clone(), (writer.params.len() as u32, column.element));
                            writer.params.push(I32);
                            if column.own {
                                takes.push(format!("length {name} {}", column.name).to_lowercase());
                                lengths.insert(column.name.clone(), writer.params.len() as u32);
                                writer.params.push(I32);
                            }
                        }
                        takes.push(format!("rows {name}"));
                        writer.columns.insert(
                            name.clone(),
                            Columns { rows: writer.params.len() as u32, fields: held, lengths },
                        );
                        writer.params.push(I32);
                    }
                }
            }
            let results: Vec<u8> = match &function.returns {
                Some(of) => leaves(module, of)?.into_iter().map(|(_, scalar)| kind(scalar)).collect(),
                None => Vec::new(),
            };
            writer.results.clone_from(&results);
            if writer.counted {
                writer.deeper();
            }
            writer.held = wide::held(&function.body);
            writer
                .block(&function.body)
                .map_err(|error| format!("{}, line {}: {error}", function.name, writer.line))?;
            if !results.is_empty() {
                // A method that returns a value has returned by here; this is never reached.
                writer.op(0x00);
            } else {
                writer.shallower();
            }
            let mut wanted = std::mem::take(&mut writer.firsts.wanted);
            if !reading.is_empty() || wanted.is_empty() {
                break (writer, takes, results);
            }
            wanted.sort_unstable();
            wanted.dedup();
            reading = wanted;
            data = std::mem::take(&mut writer.data);
            #[cfg(test)]
            CHECKS.with(|counted| counted.set(checks));
        };
        widened += writer.widened;
        chunks.append(&mut writer.cut.chunks);
        loops.extend(writer.said.drain(..).map(|(line, why)| (function.name.clone(), line, why)));
        hand.extend(writer.hand.drain(..).map(|line| (function.name.clone(), line)));
        cut.extend(writer.cut.lines.drain(..).map(|line| (function.name.clone(), line)));
        looked.extend(writer.looks.lines.drain(..).map(|(line, into)| (function.name.clone(), line, into)));
        called.extend(writer.called.drain(..).map(|(line, op, how)| (function.name.clone(), line, op, how)));
        functions.push((function.name.clone(), written.len() as u32 + base));
        allocates |= writer.allocates;
        asks |= writer.asks;
        lanes.append(&mut writer.routines);
        data = std::mem::take(&mut writer.data);
        // What the method takes, for a test that reads the module's entries.
        #[cfg(not(test))]
        let _ = takes;
        let export = options
            .exports
            .get(&function.name)
            .cloned()
            .or_else(|| function.entry.then(|| function.name.clone()))
            .filter(|_| options.door.is_none());
        #[cfg(test)]
        if let Some(export) = &export {
            entries.push((export.clone(), takes));
        }
        written.push(wasm::Function {
            params: writer.params,
            results,
            locals: writer.locals,
            code: writer.code,
            export,
        });
    }
    // A module with a persistent heap has the arena's allocator before the heap's own,
    // where every call to either was written to go.
    allocates |= heap;
    written.extend(engine.then(written::function));
    if allocates {
        // The allocator comes right after the module's own functions (and the one that
        // writes a set down), where every call to it was written to go; every way in
        // empties the arena first.
        written.push(heap::allocator());
    }
    if heap {
        written.push(statics::allocator());
    }
    // The module's beginning comes after it: every way in begins the classes first.
    let starter = (area > 0).then(|| written.len() as u32 + base);
    let collector = module.collects.filter(|_| heap).and_then(|ahead| {
        let at = index.get(crate::fusion::collect::COLLECT)?;
        Some((*at as u32 + base, ahead))
    });
    if let Some(inits) = starter.map(|_| &module.inits) {
        let inits: Result<Vec<u32>, String> = inits
            .iter()
            .map(|name| {
                let at = index.get(name).ok_or_else(|| format!("no function is called `{name}`"))?;
                Ok(*at as u32 + base)
            })
            .collect();
        written.push(statics::starter(&inits?, heap.then_some(fields)));
    }
    // And what collects the persistent heap after that: every step begins by asking it.
    let collector = collector.map(|(collect, ahead)| {
        written.push(statics::collector(fields, collect, ahead));
        written.len() as u32 - 1 + base
    });
    let deep = !counted.is_empty();
    if (allocates || starter.is_some() || deep) && options.door.is_none() {
        let inner: Vec<(usize, String)> = written
            .iter_mut()
            .enumerate()
            .filter_map(|(at, function)| function.export.take().map(|export| (at, export)))
            .collect();
        for (at, export) in inner {
            let mut code = Vec::new();
            if deep {
                depth::begin(&mut code);
            }
            if allocates {
                heap::empty(&mut code);
            }
            if let Some(starter) = starter {
                statics::alone(&mut code, area, starter);
            }
            if let Some(collector) = collector {
                statics::alone_room(&mut code, area);
                code.push(0x10);
                uleb(&mut code, u64::from(collector));
                heap::empty(&mut code);
            }
            for param in 0..written[at].params.len() {
                code.push(0x20);
                uleb(&mut code, param as u64);
            }
            code.push(0x10);
            uleb(&mut code, at as u64 + u64::from(base));
            let (params, results) = (written[at].params.clone(), written[at].results.clone());
            written.push(wasm::Function { params, results, locals: Vec::new(), code, export: Some(export) });
        }
    }
    if let Some(scripts) = &options.door {
        let mut ways = door::door(
            module,
            &index,
            scripts,
            allocates,
            base,
            starter.map(|at| (area, at, collector)),
            (fields, heap),
        )?;
        // A step begins with no call nested, whatever a step that stopped left (`depth.rs`).
        for way in ways.iter_mut().filter(|way| deep && way.export.as_deref() == Some("frost_step")) {
            let mut code = Vec::new();
            depth::begin(&mut code);
            way.code.splice(0..0, code);
        }
        written.extend(ways);
    }
    wide::chunks::appended(&mut written, chunks, base);
    // Every function is held to the list of what Fusion writes: nothing that could tell
    // one not-a-number from another leaves here (`held.rs`).
    held::every(module, &written)?;
    // Twins are written once, each method said with the function it now is (`twins.rs`).
    twins::fold(&mut written, base, &mut functions)?;
    Ok(Emitted {
        bytes: wasm::module(
            &written,
            allocates,
            engine,
            !cut.is_empty(),
            starter.map(|_| (area, options.door.is_none())),
            &data.segments,
            deep,
        ),
        widened,
        loops,
        hand,
        cut,
        looked,
        called,
        functions,
        arena: allocates,
        engine: asks,
        statics: area,
        lanes: {
            lanes.sort();
            lanes.dedup();
            lanes
        },
        #[cfg(test)]
        entries,
    })
}

#[cfg(test)]
mod tests;
