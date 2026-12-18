//! WebAssembly's binary form, as much of it as a Fusion module uses: one memory brought in
//! from the player, one whole number the module keeps (the line it stopped on), functions.

pub const I32: u8 = 0x7F;
pub const I64: u8 = 0x7E;
pub const F32: u8 = 0x7D;
pub const F64: u8 = 0x7C;
pub const V128: u8 = 0x7B;
pub const EMPTY: u8 = 0x40;

pub fn uleb(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7F) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

pub fn sleb(out: &mut Vec<u8>, mut value: i64) {
    loop {
        let byte = (value & 0x7F) as u8;
        value >>= 7;
        if (value == 0 && byte & 0x40 == 0) || (value == -1 && byte & 0x40 != 0) {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn name(out: &mut Vec<u8>, text: &str) {
    uleb(out, text.len() as u64);
    out.extend_from_slice(text.as_bytes());
}

fn section(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    uleb(out, body.len() as u64);
    out.extend_from_slice(body);
}

/// One function: what it takes and gives, its locals after the parameters, its code
/// without the closing `end`.
pub struct Function {
    pub params: Vec<u8>,
    pub results: Vec<u8>,
    pub locals: Vec<u8>,
    pub code: Vec<u8>,
    pub export: Option<String>,
}

/// The bytes of a module of these functions. It brings in `env.memory`, keeps one
/// changing whole number (global 0, the line a stop names), and gives out the functions
/// that have a name, and `frost_stopped`, which returns that number. A module that takes
/// from the step's arena keeps two more (global 1, the arena's next free address; global 2,
/// its end) and wants memory to the end of the arena a method given out alone has. A module
/// with static fields keeps two more after those (global 3, where its statics area starts;
/// global 4, where it ends: `emit/statics.rs`). A module that counts how deep its calls
/// are nested (`emit/depth.rs`) keeps that in global 5, with the four before it whether or
/// not it uses them. A module
/// that asks the engine brings in two functions after the memory, `engine.call` and
/// `engine.math` (`emit/engine.rs`), which are then functions 0 and 1, before its own.
/// A module with `data` has each as a passive segment, which `memory.init` copies texts
/// from (`emit/heap.rs`, `Data`); one with none in any has no data sections. A module whose
/// loops are cut into chunks brings in `env.chunks` after the engine's two
/// (`emit/wide/chunks.rs`).
pub fn module(
    functions: &[Function],
    arena: bool,
    engine: bool,
    chunks: bool,
    statics: Option<(u32, bool)>,
    data: &[Vec<u8>],
    depth: bool,
) -> Vec<u8> {
    let mut types: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut type_of = |params: &[u8], results: &[u8]| -> u64 {
        let wanted = (params.to_vec(), results.to_vec());
        match types.iter().position(|known| *known == wanted) {
            Some(at) => at as u64,
            None => {
                types.push(wanted);
                types.len() as u64 - 1
            }
        }
    };
    let mut indices: Vec<u64> = functions.iter().map(|f| type_of(&f.params, &f.results)).collect();
    indices.push(type_of(&[], &[I32]));
    // Only a module that asks the engine has their types: any other is as it ever was.
    let mut brought: Vec<u64> =
        if engine { vec![type_of(&[I32; 8], &[I32]), type_of(&[I32, F64, F64], &[F64])] } else { Vec::new() };
    if chunks {
        brought.push(type_of(&[I32, I32], &[]));
    }
    let base = brought.len() as u64;

    let mut out = b"\0asm\x01\0\0\0".to_vec();
    let mut body = Vec::new();
    uleb(&mut body, types.len() as u64);
    for (params, results) in &types {
        body.push(0x60);
        uleb(&mut body, params.len() as u64);
        body.extend_from_slice(params);
        uleb(&mut body, results.len() as u64);
        body.extend_from_slice(results);
    }
    section(&mut out, 1, &body);

    // The player's memory: at least one page of it, with no upper limit said.
    let mut body = vec![1 + base as u8];
    name(&mut body, "env");
    name(&mut body, "memory");
    body.extend_from_slice(&[0x02, 0x00]);
    let pages = match statics {
        // A method given out alone has its statics area after its own arena, and the
        // area's room, twice it, after that.
        Some((bytes, true)) => {
            u64::from((super::ARENA_BASE + super::ARENA_SIZE + 3 * bytes).div_ceil(65_536))
        }
        _ if arena => u64::from((super::ARENA_BASE + super::ARENA_SIZE) >> 16),
        _ => 1,
    };
    uleb(&mut body, pages);
    let names = if engine { [("engine", "call"), ("engine", "math")].as_slice() } else { &[] };
    for ((from, function), kind) in names.iter().chain(chunks.then_some(&("env", "chunks"))).zip(&brought) {
        name(&mut body, from);
        name(&mut body, function);
        body.push(0x00);
        uleb(&mut body, *kind);
    }
    section(&mut out, 2, &body);

    let mut body = Vec::new();
    uleb(&mut body, indices.len() as u64);
    for index in &indices {
        uleb(&mut body, *index);
    }
    section(&mut out, 3, &body);

    if arena || statics.is_some() || depth {
        // With static fields, two more: where the statics area starts, and where it ends.
        let end = super::ARENA_BASE + super::ARENA_SIZE;
        let area = statics.map(|(bytes, _)| [end, end + bytes]).unwrap_or([end, end]);
        let values: Vec<u32> = [super::ARENA_BASE, end]
            .into_iter()
            .chain((statics.is_some() || depth).then_some(area).into_iter().flatten())
            .chain(depth.then_some(0))
            .collect();
        let mut body = vec![1 + values.len() as u8, I32, 0x01, 0x41, 0x00, 0x0B];
        for value in values {
            body.extend_from_slice(&[I32, 0x01, 0x41]);
            sleb(&mut body, i64::from(value as i32));
            body.push(0x0B);
        }
        section(&mut out, 6, &body);
    } else {
        section(&mut out, 6, &[1, I32, 0x01, 0x41, 0x00, 0x0B]);
    }

    let mut body = Vec::new();
    let named: Vec<(u64, &str)> = functions
        .iter()
        .enumerate()
        .filter_map(|(at, f)| f.export.as_deref().map(|export| (at as u64 + base, export)))
        .chain(std::iter::once((functions.len() as u64 + base, "frost_stopped")))
        .collect();
    uleb(&mut body, named.len() as u64);
    for (index, export) in named {
        name(&mut body, export);
        body.push(0x00);
        uleb(&mut body, index);
    }
    section(&mut out, 7, &body);

    // A module with data has passive segments, which `memory.init` copies from: they are
    // counted before the code and written after it.
    let data = if data.iter().all(Vec::is_empty) { &[][..] } else { data };
    if !data.is_empty() {
        let mut count = Vec::new();
        uleb(&mut count, data.len() as u64);
        section(&mut out, 12, &count);
    }
    let mut body = Vec::new();
    uleb(&mut body, indices.len() as u64);
    let mut one = |locals: &[u8], code: &[u8]| {
        let mut function = Vec::new();
        // Locals are written as runs of one type.
        let mut runs: Vec<(u64, u8)> = Vec::new();
        for local in locals {
            match runs.last_mut() {
                Some((count, kind)) if kind == local => *count += 1,
                _ => runs.push((1, *local)),
            }
        }
        uleb(&mut function, runs.len() as u64);
        for (count, kind) in runs {
            uleb(&mut function, count);
            function.push(kind);
        }
        function.extend_from_slice(code);
        function.push(0x0B);
        uleb(&mut body, function.len() as u64);
        body.extend_from_slice(&function);
    };
    for function in functions {
        one(&function.locals, &function.code);
    }
    one(&[], &[0x23, 0x00]);
    section(&mut out, 10, &body);
    if !data.is_empty() {
        let mut body = Vec::new();
        uleb(&mut body, data.len() as u64);
        for segment in data {
            body.push(0x01);
            uleb(&mut body, segment.len() as u64);
            body.extend_from_slice(segment);
        }
        section(&mut out, 11, &body);
    }
    out
}
