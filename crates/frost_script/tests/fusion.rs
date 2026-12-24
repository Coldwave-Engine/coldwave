//! The emitter's tests use its private modules without adding a second public entry.
#[path = "../src/at_once.rs"]
mod at_once;
#[path = "fusion/encoding.rs"]
mod encoding;
#[path = "fusion/expressions.rs"]
mod expressions;
#[path = "fusion/fixtures.rs"]
mod fixtures;
#[path = "fusion/folding.rs"]
mod folding;
#[path = "../src/fusion/mod.rs"]
mod fusion;
#[path = "fusion_oracle/harness.rs"]
mod harness;
#[path = "fusion/heap.rs"]
mod heap;
#[path = "fusion_oracle/rust.rs"]
mod oracle;
#[path = "fusion/reading.rs"]
mod reading;
#[path = "fusion_oracle/rowed.rs"]
mod rowed;
#[path = "fusion/statements.rs"]
mod statements;

use fusion::{emit, fold, read, text, tree};
use std::collections::HashMap;

fn trees(source: &str) -> tree::Module {
    read::read(&text::parse(source).unwrap()).unwrap()
}

fn emit(source: &str, vectors: bool, folding: Option<bool>) -> Result<emit::Emitted, String> {
    emit_for(source, vectors, folding, false)
}

/// The same for a page's module, or for machine code's (`machine`), whose loads and stores
/// may be marked covered (`passes::Passes::machine`).
fn emit_for(
    source: &str,
    vectors: bool,
    folding: Option<bool>,
    machine: bool,
) -> Result<emit::Emitted, String> {
    let mut module = trees(&format!("{source}\n{}", fusion::PRELUDE));
    if let Some(folding) = folding {
        fold::fold(&mut module, folding);
    } else {
        // Raw tests need no helper functions and inspect the first function's instructions.
        module.functions.retain(|f| !f.name.starts_with("frost_rem_"));
    }
    emit::emit(
        &module,
        &emit::Options {
            vectors,
            exports: HashMap::new(),
            door: None,
            passes: fusion::passes::Passes { machine, ..fusion::passes::Passes::said() },
        },
    )
}

fn unsigned(bytes: &[u8], at: &mut usize) -> usize {
    let mut value = 0;
    let mut shift = 0;
    loop {
        let byte = bytes[*at];
        *at += 1;
        value |= usize::from(byte & 127) << shift;
        if byte < 128 {
            return value;
        }
        shift += 7;
    }
}

/// Decode only the section framing, independently of the emitter's writer.
fn code(source: &str, vectors: bool) -> Vec<u8> {
    let emitted = emit(source, vectors, None).unwrap();
    let bytes = emitted.bytes;
    let mut at = 8;
    loop {
        let id = bytes[at];
        at += 1;
        let size = unsigned(&bytes, &mut at);
        if id != 10 {
            at += size;
            continue;
        }
        let _functions = unsigned(&bytes, &mut at);
        let size = unsigned(&bytes, &mut at);
        let end = at + size;
        let groups = unsigned(&bytes, &mut at);
        for _ in 0..groups {
            unsigned(&bytes, &mut at);
            at += 1;
        }
        assert_eq!(bytes[end - 1], 0x0b);
        return bytes[at..end - 1].to_vec();
    }
}

fn hash(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3))
}
