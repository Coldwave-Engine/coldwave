//! `frost fusion inspect --functions --json`: each method Fusion compiled, as its function in
//! the module and as the machine code this computer makes of it (docs/fusion-native.md, "The
//! inspector"). Each method's function index and its lines (the emitter's), its size in the
//! module (read from the module's code section, so it is the module's own), its WebAssembly as
//! text (printed from the module's bytes by `wasmprinter`), and the machine code
//! of the native route itself: the module through `wasm2c` and the C compiler, as an export
//! makes it, then the system's disassembler (`otool`, or `objdump` where there is none). A method
//! the C compiler took into its caller has no code of its own there: it says so, and which
//! functions call it. The time each stage took is measured here.

use std::collections::HashMap;
use std::process::Command;
use std::time::Instant;

use serde_json::{json, Value};

/// What `--functions` adds to the inspector's JSON: `functions`, `exports`, `machine` and
/// `took_ms`. `module_ms` is what compiling the C# to the module took.
pub(super) fn said(game: &frost_script::fusion::Game, module_ms: u128) -> Value {
    let (imported, sizes, exports) = sections(&game.bytes);
    let wat = wasm_text(&game.bytes);
    let started = Instant::now();
    let machine = machine_code(&game.bytes);
    let machine_ms = started.elapsed().as_millis();
    let (code, why) = match &machine {
        Ok((code, _)) => (Some(code), None),
        Err(why) => (None, Some(why.clone())),
    };
    let exported: HashMap<u32, &str> = exports.iter().map(|(name, at)| (*at, name.as_str())).collect();
    // Twins (`fusion/emit/twins.rs`): methods the module writes once are one function, said
    // by the first of them; each other names it, so its size is not counted twice.
    let mut first: HashMap<u32, &frost_script::fusion::Method> = HashMap::new();
    for method in &game.functions {
        first.entry(method.function).or_insert(method);
    }
    let functions: Vec<Value> = game
        .functions
        .iter()
        .map(|method| {
            let index = method.function;
            let symbol = code.and_then(|code| symbol_of(code, index, exported.get(&index).copied()));
            let callers = wat.as_ref().map(|(_, text)| callers_of(text, index)).unwrap_or_default();
            json!({
                "script": method.script,
                "method": method.method,
                "function": index,
                "first": method.lines.0,
                "last": method.lines.1,
                "caught": method.caught,
                "bytes": index.checked_sub(imported).and_then(|at| sizes.get(at as usize)).copied(),
                "wasm": wat.as_ref().and_then(|(by, _)| by.get(&index)),
                "machine": symbol.and_then(|symbol| code.and_then(|code| code.get(symbol))),
                "symbol": symbol,
                "inlined": code.is_some() && symbol.is_none(),
                "called_by": callers,
                "twin_of": first.get(&index).filter(|one| !std::ptr::eq(**one, method)).map(|one| {
                    json!({"script": one.script, "method": one.method})
                }),
            })
        })
        .collect();
    let exports: Vec<Value> = exports
        .iter()
        .map(|(name, at)| {
            let symbol = code.and_then(|code| symbol_of(code, *at, Some(name)));
            json!({
                "name": name,
                "function": at,
                "symbol": symbol,
                "machine": symbol.and_then(|symbol| code.and_then(|code| code.get(symbol))),
            })
        })
        .collect();
    json!({
        "functions": functions,
        "exports": exports,
        "machine": {
            "arch": std::env::consts::ARCH,
            "compiler": machine.as_ref().ok().map(|(_, compiler)| compiler),
            "why_none": why,
        },
        "wasm_text": wat.is_some(),
        "took_ms": {"module": module_ms as u64, "machine": machine_ms as u64},
    })
}

fn uleb(bytes: &[u8], at: &mut usize) -> u64 {
    let (mut value, mut shift) = (0u64, 0);
    while let Some(byte) = bytes.get(*at) {
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
    }
    value
}

fn name(bytes: &[u8], at: &mut usize) -> String {
    let len = uleb(bytes, at) as usize;
    let text = bytes.get(*at..*at + len).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    *at += len;
    text
}

/// How many functions the module brings in (they come first and have no body), the size of
/// each of its own functions' bodies in order, and what it gives out by name.
pub(super) fn sections(module: &[u8]) -> (u32, Vec<u64>, Vec<(String, u32)>) {
    let (mut imported, mut sizes, mut exports) = (0, Vec::new(), Vec::new());
    let mut at = 8;
    while at < module.len() {
        let id = module[at];
        at += 1;
        let size = uleb(module, &mut at) as usize;
        let (mut inner, end) = (at, at + size);
        match id {
            2 => {
                for _ in 0..uleb(module, &mut inner) {
                    let (_, _) = (name(module, &mut inner), name(module, &mut inner));
                    let kind = module.get(inner).copied().unwrap_or(0xff);
                    inner += 1;
                    match kind {
                        0x00 => {
                            imported += 1;
                            uleb(module, &mut inner);
                        }
                        0x02 => {
                            let flags = module.get(inner).copied().unwrap_or(0);
                            inner += 1;
                            uleb(module, &mut inner);
                            if flags & 1 == 1 {
                                uleb(module, &mut inner);
                            }
                        }
                        _ => break,
                    }
                }
            }
            7 => {
                for _ in 0..uleb(module, &mut inner) {
                    let export = name(module, &mut inner);
                    let kind = module.get(inner).copied().unwrap_or(0xff);
                    inner += 1;
                    let index = uleb(module, &mut inner) as u32;
                    if kind == 0x00 {
                        exports.push((export, index));
                    }
                }
            }
            10 => {
                for _ in 0..uleb(module, &mut inner) {
                    let body = uleb(module, &mut inner);
                    sizes.push(body);
                    inner += body as usize;
                }
            }
            _ => {}
        }
        at = end;
    }
    (imported, sizes, exports)
}

/// The module as WebAssembly's text (`wasmprinter`, of the module's own bytes), each function's
/// own by its index, and the whole text; none for bytes it cannot read.
fn wasm_text(module: &[u8]) -> Option<(HashMap<u32, String>, String)> {
    let text = wasmprinter::print_bytes(module).ok()?;
    Some((split_functions(&text), text))
}

/// Each `(func (;N;) ...)` of a module's text, by N, as its lines.
pub(super) fn split_functions(text: &str) -> HashMap<u32, String> {
    let mut out: HashMap<u32, String> = HashMap::new();
    let mut current: Option<u32> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("  (func (;") {
            current = rest.split(';').next().and_then(|n| n.parse().ok());
        } else if line.starts_with("  (") {
            current = None;
        }
        if let Some(index) = current {
            let lines = out.entry(index).or_default();
            lines.push_str(line);
            lines.push('\n');
        }
    }
    out
}

/// The functions whose text calls function `index`.
pub(super) fn callers_of(text: &str, index: u32) -> Vec<u32> {
    let called = format!("call {index}");
    let mut callers: Vec<u32> = split_functions(text)
        .into_iter()
        .filter(|(_, body)| {
            body.lines().any(|line| {
                let line = line.trim().trim_end_matches(')');
                line == called || line.starts_with(&format!("{called} "))
            })
        })
        .map(|(at, _)| at)
        .collect();
    callers.sort_unstable();
    callers
}

/// The symbol wasm2c gives function `index` in the machine code, if it has code of its own:
/// `w2c_game_f<index>`, or for one given out its name's `w2c_game_<name>_0` (the body) or
/// `w2c_game_<name>`.
fn symbol_of<'a>(code: &'a HashMap<String, String>, index: u32, export: Option<&str>) -> Option<&'a str> {
    let mut names = vec![format!("w2c_game_f{index}")];
    if let Some(export) = export {
        names.push(format!("w2c_game_{export}_0"));
        names.push(format!("w2c_game_{export}"));
    }
    names.iter().find_map(|wanted| code.get_key_value(wanted.as_str()).map(|(symbol, _)| symbol.as_str()))
}

/// The machine code of the module as an export makes it for this computer, each function's
/// by its symbol, and the compiler that made it; or why there is none here. The library an
/// export places keeps none of the module's own names (`-Wl,-x`), so its C is compiled once
/// more as an object, by the same compiler with the same flags but that one, which keeps them:
/// the same code, with its names.
fn machine_code(module: &[u8]) -> Result<(HashMap<String, String>, String), String> {
    use frost_script::fusion_machine::{Machine, Target, FLAGS};
    let machine = Machine::find(Target::Desktop, crate::players::beside("fusion"))?;
    let into = std::env::temp_dir().join(format!("frost-fusion-inspect-{}", std::process::id()));
    let built = machine.build(module, None, &into);
    let _ = std::fs::remove_dir_all(&into);
    let built = built?;
    let mut words = built.compiler.split_whitespace();
    let mut compile = Command::new(words.next().ok_or("no C compiler was named")?);
    compile.args(words).args(FLAGS.iter().filter(|flag| !flag.starts_with("-Wl,")));
    compile.args(["-I.", "-c", "game.c", "-o", "inspected.o"]).current_dir(&built.kept);
    let compiled = compile.output().map_err(|error| format!("the C compiler did not start ({error})"))?;
    let object = built.kept.join("inspected.o");
    if !compiled.status.success() || !object.is_file() {
        return Err(format!(
            "the C compiler did not compile the module's C again: {}",
            String::from_utf8_lossy(&compiled.stderr).trim()
        ));
    }
    // `otool` where the C compiler is Apple's, `objdump` elsewhere: whichever reads it.
    let listed = Command::new("otool")
        .arg("-tV")
        .arg(&object)
        .output()
        .ok()
        .filter(|said| said.status.success())
        .or_else(|| Command::new("objdump").args(["-d", "--no-show-raw-insn"]).arg(&object).output().ok())
        .ok_or("there is no disassembler here (`otool` or `objdump`)")?;
    let _ = std::fs::remove_file(&object);
    Ok((disassembled(&String::from_utf8_lossy(&listed.stdout)), built.compiler))
}

/// A disassembler's listing as each `w2c_game_` symbol's instructions: `otool -tV`'s
/// `_symbol:` heads or `objdump -d`'s `<symbol>:` heads. A `.cold` part stays its own.
pub(super) fn disassembled(listing: &str) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut current: Option<String> = None;
    for line in listing.lines() {
        let head = line.strip_suffix(':').and_then(|head| {
            head.strip_prefix('_')
                .or_else(|| head.split_once(" <").map(|(_, rest)| rest.trim_end_matches('>')))
        });
        if let Some(symbol) = head.filter(|symbol| !symbol.contains(char::is_whitespace)) {
            current = symbol.starts_with("w2c_game_").then(|| symbol.to_owned());
            continue;
        }
        if let Some(symbol) = &current {
            let lines = out.entry(symbol.clone()).or_default();
            lines.push_str(line.trim_end());
            lines.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_listing_is_cut_at_each_symbol_of_the_module() {
        let otool = "made:\n(__TEXT,__text) section\n_w2c_game_f4:\n0000000000002d74\tsub\tsp, sp, #0x20\n0000000000002d78\tret\n_w2c_game_frost_step_0:\n0000000000000744\tldr\tq1, [x22, x11]\n_door_x:\n0000000000003000\tret\n";
        let got = disassembled(otool);
        assert_eq!(got.len(), 2);
        assert!(got["w2c_game_f4"].contains("sub\tsp, sp, #0x20") && got["w2c_game_f4"].contains("ret"));
        assert!(got["w2c_game_frost_step_0"].contains("ldr\tq1"));
        let objdump = "\n0000000000001130 <w2c_game_f2>:\n    1130:\tpush   %rbp\n\n0000000000001140 <other>:\n    1140:\tret\n";
        let got = disassembled(objdump);
        assert_eq!(got.keys().collect::<Vec<_>>(), ["w2c_game_f2"]);
        assert!(got["w2c_game_f2"].contains("push   %rbp"));
    }

    #[test]
    fn the_text_is_cut_at_each_function_and_a_call_names_its_caller() {
        let text = "(module\n  (type (;0;) (func))\n  (func (;2;) (type 0)\n    i32.const 1\n    drop)\n  (func (;3;) (type 0)\n    call 2)\n  (export \"x\" (func 3)))\n";
        let by = split_functions(text);
        assert!(by[&2].contains("i32.const 1") && by[&3].contains("call 2"));
        assert!(!by[&3].contains("export"));
        assert_eq!(callers_of(text, 2), [3]);
        assert!(callers_of(text, 3).is_empty());
    }
}
