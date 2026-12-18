//! Lanes that look up their row (`looked.cs`; docs/fusion-native.md, "Lanes that look up
//! their row"): a loop four rows at a time that finds another part's row for each of its
//! own, by a slot or a thing, or its own part's under another name. On worlds made the same
//! way under .NET (`RunLooked.cs`), in node (`looked.mjs`) and as machine code (`looked.c`),
//! each with one thing out of place in turn (a critter with no transform at each lane of a
//! turn and at the last row, a slot past the lists, a row past the transforms, two
//! critters of one slot, a thing used again, two critters each other's own row), and with
//! the other part's rows the loop's own moved on (`aligned.rs`, with and without such a
//! fault), every entry leaves every column as .NET
//! does and stops on .NET's line: four rows at a time, one at a time and with nothing
//! folded, and as machine code with every covered access held to what was reached.

/// What .NET leaves of `looked.cs`, an entry a line.
#[cfg(feature = "dotnet")]
const LOOKED: &str = "looked_slots: 40a5865502395fc2 stops=80 lines=69ee8900
looked_things: 696afb31af724e6c stops=100 lines=edc576f6
looked_same: 48841f7078669891 stops=10 lines=145d8940
looked_held: e5c0c5484b387263 stops=0 lines=00000000
looked_boids: 543ce62b753e2842 stops=0 lines=00000000
looked_spoilt: 41b838c3f5545be4 stops=32 lines=1ddde400
";

/// The entries whose loops have loops inside, which go one row at a time.
#[cfg(feature = "dotnet")]
const OTHERS: [&str; 3] = ["looked_held", "looked_boids", "looked_spoilt"];

#[cfg(feature = "dotnet")]
#[test]
fn loops_that_look_up_their_rows_leave_what_dotnet_leaves_in_node_and_as_machine_code() {
    use super::{has_node, here, run, walk, write};
    use crate::{emit, emit_for};
    use frost_script::fusion_machine::{Machine, Target, FLAGS};
    use std::process::Command;
    let Some((out, _)) = walk("looked") else { return };
    let compiler = std::fs::read_to_string(out.join("compiler.txt")).unwrap();
    // Two parts, so a schema of its own, as `bundle.rs` has.
    let walked = |sources: String, written: &str, more: &[&str]| {
        run(Command::new("dotnet")
            .arg(out.join("Walk.dll"))
            .arg(compiler.trim())
            .arg(out.join("references.rsp"))
            .arg(out.join("Coldwave.Generator.dll"))
            .arg(here().join("looked-schema.txt"))
            .arg(sources)
            .arg(out.join(written))
            .args(more))
    };
    let source = here().join("looked.cs").to_string_lossy().into_owned();
    walked(source.clone(), "looked.ir", &[]);
    assert_eq!(
        std::fs::read_to_string(out.join("looked.ir")).unwrap(),
        include_str!("looked.ir"),
        "looked.ir is stale; inspect the walk's changes before updating it"
    );
    let dotnet =
        walked(format!("{source}+{}", here().join("RunLooked.cs").to_string_lossy()), "run.ir", &["--run"]);
    assert_eq!(dotnet, LOOKED, "the kept .NET hashes of `looked.cs` are stale");
    // Every loop goes four rows at a time, looking up its rows, but those of the entries
    // about loops inside loops.
    let emitted = emit(include_str!("looked.ir"), true, Some(true)).unwrap();
    let one: Vec<_> = emitted
        .loops
        .iter()
        .filter(|(function, _, why)| why.is_some() && !OTHERS.contains(&function.as_str()))
        .collect();
    assert!(one.is_empty(), "{one:?}");
    let looked: Vec<(&str, u32, &str)> = emitted
        .looked
        .iter()
        .map(|(function, line, part)| (function.as_str(), *line, part.as_str()))
        .collect();
    assert_eq!(
        looked,
        [
            ("looked_slots", 17, "transform"),
            ("looked_things", 44, "transform"),
            ("looked_same", 63, "critter")
        ]
    );
    if !has_node() {
        return;
    }
    for (vectors, folding) in [(true, true), (false, true), (false, false)] {
        let module = write(&out, "looked", include_str!("looked.ir"), vectors, folding);
        let node = run(Command::new("node").arg(here().join("looked.mjs")).arg(&module));
        // With nothing folded, a stop inside the engine's own `Thing` (a list's index past
        // its end) names a line of its own, not its caller's as .NET's frame does: every
        // word and every stop the same, the lines of that one entry not held. Folded, as
        // every export is, they are .NET's.
        let (node, dotnet) = match folding {
            true => (node, dotnet.clone()),
            false => (unlined(&node), unlined(&dotnet)),
        };
        assert_eq!(node, dotnet, "four rows at a time: {vectors}, folded: {folding}");
    }
    let machine = match Machine::find(Target::Desktop, None) {
        Ok(machine) => machine,
        Err(why) => return eprintln!("skipped `looked.cs` as machine code: {why}"),
    };
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    for vectors in [true, false] {
        let emitted = emit_for(include_str!("looked.ir"), vectors, Some(true), true).unwrap();
        // The C an export compiles, and the oracle's, where a marked access that ends beyond
        // what a checked one reached ends the run (`csharp/covered.rs`).
        for held in [false, true] {
            let c = out.join(format!("c-{vectors}-{held}"));
            let machine = if held { machine.clone().holding() } else { machine.clone() };
            machine.c_of(&emitted.bytes, &c).unwrap();
            let names = [
                "looked_slots",
                "looked_things",
                "looked_same",
                "looked_held",
                "looked_boids",
                "looked_spoilt",
            ];
            let mut glue = format!(
                "#define NENT 6\nstatic const char* NAMES[] = {{\"{}\"}};\n\
                 static void call_entry(int e, w2c_game* m, float dt, u32 count, u32 rows, u32 slots) {{\n  switch (e) {{\n",
                names.join("\", \"")
            );
            for (at, name) in names.iter().enumerate() {
                let takes = &emitted.entries.iter().find(|(entry, _)| entry == name).unwrap().1;
                let given: Vec<String> = takes
                    .iter()
                    .map(|take| match take.split(' ').collect::<Vec<_>>()[..] {
                        ["value", ..] => "dt".to_owned(),
                        ["rows", "critter"] => "count".to_owned(),
                        ["rows", _] => "rows".to_owned(),
                        ["length", ..] => "slots".to_owned(),
                        ["column", part, field, ..] => {
                            let fields: &[&str] = if part == "critter" {
                                &["vx", "vy", "seen", "slotofrow", "rowofslot", "usesofslot"]
                            } else {
                                &["x", "y", "hits", "slotofrow", "rowofslot", "usesofslot"]
                            };
                            let block = fields.iter().position(|one| *one == field).unwrap();
                            format!("A({})", block + if part == "critter" { 0 } else { 6 })
                        }
                        _ => panic!("{take}"),
                    })
                    .collect();
                glue += &format!("    case {at}: w2c_game_{name}(m, {}); break;\n", given.join(", "));
            }
            std::fs::write(c.join("entries.h"), glue + "  }\n}\n").unwrap();
            std::fs::copy(here().join("looked.c"), c.join("looked.c")).unwrap();
            let chunks: &[&str] =
                match std::fs::read_to_string(c.join("game.h")).unwrap().contains("w2c_env_chunks") {
                    true => &["-DFROST_CHUNKS"],
                    false => &[],
                };
            run(Command::new(&cc)
                .args(FLAGS)
                .args(chunks)
                .args(["-I.", "looked.c", "game.c", "-lm", "-o", "looked"])
                .current_dir(&c));
            let native = run(&mut Command::new(c.join("looked")));
            assert_eq!(
                native, dotnet,
                "four rows at a time: {vectors}, every mark held: {held}, as machine code"
            );
            // Every bit, not-a-numbers' payloads too, the same with a loop's numbers held in
            // registers (`csharp/constants.rs`) and without.
            let raw = |hold: &[&str], name: &str| {
                run(Command::new(&cc)
                    .args(FLAGS)
                    .args(hold)
                    .args(chunks)
                    .args(["-DRAW", "-I.", "looked.c", "game.c", "-lm", "-o", name])
                    .current_dir(&c));
                run(&mut Command::new(c.join(name)))
            };
            assert!(std::fs::read_to_string(c.join("game.c")).unwrap().contains("FROST_HELD(frost_k"));
            assert_eq!(
                raw(&[], "raw"),
                raw(&["-DFROST_HELD(x)=(void)0"], "unheld"),
                "held in registers or not"
            );
            // In Boids' walk no number is copied from a whole-number register into a
            // floating-point one inside a loop with the hold, and some are without it: a C
            // compiler that comes to lift them itself, or to undo the hold, shows here.
            if cfg!(target_arch = "aarch64") && !held && vectors {
                let copies = |hold: &[&str]| {
                    run(Command::new(&cc)
                        .args(FLAGS)
                        .args(hold)
                        .args(["-I.", "-S", "-o", "game.s", "game.c"])
                        .current_dir(&c));
                    copied_in_loops(&std::fs::read_to_string(c.join("game.s")).unwrap())
                };
                assert_eq!(copies(&[]), 0, "a number of Boids' walk copied into a register in its loop");
                assert!(
                    copies(&["-DFROST_HELD(x)=(void)0"]) > 0,
                    "the C compiler lifts Boids' numbers itself: the hold is not needed"
                );
                // And in the sprite step's loop four rows at a time no float written in the
                // code (944, 524, 0.85, 0.36) is spread over a vector register from a
                // whole-number one, `dup.2d`, with its lanes held; some are without.
                let assembly = |hold: &[&str]| {
                    copies(hold);
                    std::fs::read_to_string(c.join("game.s")).unwrap()
                };
                assert_eq!(
                    spread_in_loops(&assembly(&[]), "looked_slots"),
                    0,
                    "a float spread in the sprite loop"
                );
                assert!(
                    spread_in_loops(&assembly(&["-DFROST_HELD(x)=(void)0"]), "looked_slots") > 0,
                    "the C compiler spreads the sprite loop's floats once itself: the hold is not needed"
                );
            }
            if vectors {
                assert!(std::fs::read_to_string(c.join("game.c")).unwrap().contains("FROST_HELD(var_l"));
            }
        }
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// The lines of `looked_things` left out.
#[cfg(feature = "dotnet")]
fn unlined(said: &str) -> String {
    said.lines()
        .map(|line| match line.starts_with("looked_things") {
            true => line.split(" lines=").next().unwrap_or(line).to_owned() + "\n",
            false => format!("{line}\n"),
        })
        .collect()
}

/// In the assembly of the function that has Boids' 1600 (`looked_boids`), the `fmov`s from a
/// whole-number register into a floating-point one in blocks the compiler says are in a loop,
/// of a constant's bits: not one of a number just moved out of a floating-point register and
/// changed there (wasm2c's `wasm_floor` quiets a not-a-number so, `fmov x, d`, `orr`, `fmov d, x`).
#[cfg(feature = "dotnet")]
fn copied_in_loops(assembly: &str) -> usize {
    let words = |line: &str| -> Vec<String> {
        line.trim()
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect()
    };
    assembly
        .split(".cfi_startproc")
        .filter(|function| function.contains("0x4099000000000000"))
        .map(|function| {
            let lines: Vec<&str> = function.lines().collect();
            let mut looping = false;
            let mut copies = 0;
            for (at, line) in lines.iter().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with("; %bb.")
                    || trimmed.split(';').next().is_some_and(|label| label.trim_end().ends_with(':'))
                {
                    looping = trimmed.contains("Loop");
                }
                let said = words(line);
                let [op, to, from, ..] = &said[..] else { continue };
                if !(looping
                    && op == "fmov"
                    && (to.starts_with('d') || to.starts_with('s'))
                    && (from.starts_with('x') || from.starts_with('w')))
                {
                    continue;
                }
                // What wrote `from` last in the lines before, back to the block's start.
                let written = lines[..at]
                    .iter()
                    .rev()
                    .take_while(|line| !line.trim().ends_with(':') && !line.trim().starts_with("; %bb."))
                    .find(|line| words(line).get(1) == Some(from));
                if written.is_none_or(|line| {
                    matches!(words(line).first().map(String::as_str), Some("mov" | "movk" | "movz" | "movn"))
                }) {
                    copies += 1;
                }
            }
            copies
        })
        .sum()
}

/// In the assembly of `function` (`_w2c_game_NAME:` to the next function), the `dup.2d` of a
/// whole-number register into a vector one in blocks the compiler says are in a loop: a
/// double spread over two lanes inside the loop (no lane of the loop's own is a `long`, so
/// each is a float written in the code, made from its bits).
#[cfg(feature = "dotnet")]
fn spread_in_loops(assembly: &str, function: &str) -> usize {
    let start = format!("\n_w2c_game_{function}:");
    let Some(at) = assembly.find(&start) else { panic!("no {function} in the assembly") };
    let body = &assembly[at + start.len()..];
    let body = &body[..body.find("\n_").unwrap_or(body.len())];
    let mut looping = false;
    let mut spread = 0;
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("; %bb.")
            || trimmed.split(';').next().is_some_and(|label| label.trim_end().ends_with(':'))
        {
            looping = trimmed.contains("Loop");
        }
        let said: Vec<&str> =
            trimmed.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
        if looping
            && matches!(said[..], ["dup.2d", to, from, ..] if to.starts_with('v') && from.starts_with('x'))
        {
            spread += 1;
        }
    }
    spread
}
