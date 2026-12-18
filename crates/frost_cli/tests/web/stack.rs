//! Every web player has a megabyte of stack, 2D and 3D alike (`frost_platform`'s build
//! script asks for it at link time). Emscripten's own is 64 kB, and a 2D player built with
//! it ran out in WebGL2 as the physics template loaded ("memory access out of bounds").
//!
//! Read from the built module, not its link line: wasm-ld lays out the data, then the
//! zero-filled data, then the stack, and starts the stack pointer (the module's first
//! global) at the stack's top. So the stack pointer less the end of the last data segment
//! is the zero-filled data and the stack together: at least the stack. A 64 kB stack would
//! need over 960 kB of zero-filled data to pass (both players have about 260 kB).

use super::browser::*;
use std::fs;

const STACK: u64 = 1024 * 1024;

#[test]
fn every_web_player_has_a_megabyte_of_stack() {
    if !web_allowed("every_web_player_has_a_megabyte_of_stack") {
        return;
    }
    for (name, game) in
        [("2d", fixture("empty").join("scene.toml")), ("3d", fixture("shade").join("game.toml"))]
    {
        let out = scratch(&format!("web_stack_{name}"));
        let export = frost().args(["export", "web"]).arg(&game).arg("--out").arg(&out).output().unwrap();
        assert!(export.status.success(), "{}", String::from_utf8_lossy(&export.stderr));
        for backend in ["gl", "gpu"] {
            let module = fs::read(out.join(backend).join("frost_player.wasm")).unwrap();
            let (top, data_end) = stack_top_and_data_end(&module);
            println!("{name} {backend}: stack pointer {top}, data ends at {data_end}");
            assert!(top - data_end >= STACK, "the {name} {backend} player has under a megabyte of stack");
        }
    }
}

/// The first global's starting value (the stack pointer) and where the last active data
/// segment ends, from a WebAssembly module's bytes.
fn stack_top_and_data_end(module: &[u8]) -> (u64, u64) {
    assert_eq!(&module[..4], b"\0asm", "a WebAssembly module");
    let (mut at, mut top, mut data_end) = (8, None, 0);
    while at < module.len() {
        let id = module[at];
        let (size, start) = uleb(module, at + 1);
        let end = start + size as usize;
        let mut i = start;
        match id {
            // Globals: a type, mutability, then a constant expression; the first is the
            // stack pointer, an `i32.const` (0x41).
            6 if top.is_none() => {
                let (_, next) = uleb(module, i);
                i = next + 2;
                assert_eq!(module[i], 0x41, "the stack pointer starts at a constant");
                top = Some(sleb(module, i + 1).0 as u64);
            }
            // Data: each active segment's offset (`i32.const`) and length.
            11 => {
                let (count, next) = uleb(module, i);
                i = next;
                for _ in 0..count {
                    let (flags, next) = uleb(module, i);
                    i = next;
                    if flags == 2 {
                        i = uleb(module, i).1;
                    }
                    let mut offset = 0;
                    if flags != 1 {
                        assert_eq!(module[i], 0x41, "a data segment at a constant");
                        let (value, next) = sleb(module, i + 1);
                        offset = value as u64;
                        i = next + 1;
                    }
                    let (length, next) = uleb(module, i);
                    i = next + length as usize;
                    if flags != 1 {
                        data_end = data_end.max(offset + length);
                    }
                }
            }
            _ => {}
        }
        at = end;
    }
    (top.expect("a module with a stack pointer"), data_end)
}

/// An unsigned LEB128 number at `at`, and where the next thing starts.
fn uleb(bytes: &[u8], mut at: usize) -> (u64, usize) {
    let (mut value, mut shift) = (0u64, 0);
    loop {
        let byte = bytes[at];
        at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        shift += 7;
        if byte < 0x80 {
            return (value, at);
        }
    }
}

/// A signed LEB128 number at `at`, and where the next thing starts.
fn sleb(bytes: &[u8], mut at: usize) -> (i64, usize) {
    let (mut value, mut shift) = (0i64, 0);
    loop {
        let byte = bytes[at];
        at += 1;
        value |= i64::from(byte & 0x7f) << shift;
        shift += 7;
        if byte < 0x80 {
            if shift < 64 && byte & 0x40 != 0 {
                value |= -1 << shift;
            }
            return (value, at);
        }
    }
}
