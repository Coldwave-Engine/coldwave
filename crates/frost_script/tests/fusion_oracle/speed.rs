//! What Fusion's code costs (`speed.cs`), for a person to read: docs/fusion-native.md, "The
//! optimiser", has what it gave. Each method is held to .NET's answer first, in node and
//! as machine code, and then counted both ways a game ships: the module in node (V8, as a
//! browser runs it) and as machine code through wasm2c and this machine's C compiler with
//! the export's flags. What is counted is the instructions the processor retired and its
//! cycles (`/usr/bin/time -l`), a long run less a short one, so that starting the program
//! is not in it; the least of three, and how far the three were apart. Time is not
//! printed: on a busy machine it says little, and instructions say the same every run.
//!
//! `cargo test -p frost_script --features dotnet --test fusion the_cost_of_loops -- --ignored --nocapture`

/// How many calls the long run and the short one make.
#[cfg(feature = "dotnet")]
const CALLS: (u32, u32) = (210, 10);

/// The instructions retired and the cycles of one run, as `/usr/bin/time -l` says them.
#[cfg(feature = "dotnet")]
fn counted(program: &std::path::Path, given: &[String]) -> (String, f64, f64) {
    let output =
        std::process::Command::new("/usr/bin/time").arg("-l").arg(program).args(given).output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    let number = |what: &str| -> f64 {
        let line = said.lines().find(|line| line.contains(what)).unwrap_or_else(|| panic!("{said}"));
        line.split_whitespace().next().unwrap().parse().unwrap()
    };
    assert!(output.status.success(), "{said}");
    (
        String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        number("instructions retired"),
        number("cycles elapsed"),
    )
}

/// For one turn of the innermost loop: instructions (the least of three, and the spread
/// of the three in percent) and cycles (the least).
#[cfg(feature = "dotnet")]
fn a_turn(
    program: &std::path::Path,
    before: &[String],
    name: &str,
    reps: u32,
    turns: f64,
) -> (f64, f64, f64) {
    let run = |calls: u32| {
        let mut given = before.to_vec();
        given.extend([name.to_owned(), "1000".to_owned(), reps.to_string(), calls.to_string()]);
        counted(program, &given)
    };
    let (mut instructions, mut cycles) = (Vec::new(), Vec::new());
    for _ in 0..3 {
        let (long, short) = (run(CALLS.0), run(CALLS.1));
        let by = f64::from(CALLS.0 - CALLS.1) * turns;
        instructions.push((long.1 - short.1) / by);
        cycles.push((long.2 - short.2) / by);
    }
    let least = |all: &[f64]| all.iter().copied().fold(f64::INFINITY, f64::min);
    let most = instructions.iter().copied().fold(0.0, f64::max);
    (least(&instructions), (most / least(&instructions) - 1.0) * 100.0, least(&cycles))
}

#[cfg(feature = "dotnet")]
#[test]
#[ignore = "a measurement, not a check: it prints a table"]
fn the_cost_of_loops_in_node_and_as_machine_code() {
    use super::{has_node, here, run, walk};
    use crate::fusion::passes::Passes;
    use frost_script::fusion_machine::{Machine, Target, CUTS, FLAGS};
    use std::process::Command;
    let Some((out, walked)) = walk("speed-walk") else { return };
    let (finished, said) = walked("speed.cs", &out.join("speed.ir"), &["--auto"]);
    assert!(finished, "{said}");
    let trees = std::fs::read_to_string(out.join("speed.ir")).unwrap();
    let (finished, dotnet) = walked("speed.cs+RunSpeed.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("speed_")).collect();
    // Each method, how many times over it is asked to go, and how many turns of its
    // innermost loop one call of it then makes over 1,000 elements.
    let methods: [(&str, u32, f64); 11] = [
        ("speed_sum", 100, 100_000.0),
        ("speed_fill", 100, 100_000.0),
        ("speed_listed", 100, 100_000.0),
        ("speed_each", 100, 100_000.0),
        ("speed_pairs", 100, 100_000.0),
        ("speed_grid", 6, 96_000.0),
        ("speed_fields", 100, 100_000.0),
        ("speed_vectors", 100, 100_000.0),
        ("speed_divided", 100, 100_000.0),
        ("speed_tabled", 100, 100_000.0),
        ("speed_marked", 100, 100_000.0),
    ];
    let alone: Vec<&str> = methods.iter().map(|(name, ..)| *name).collect();
    assert!(has_node(), "node is what this measures in");
    let machine = Machine::find(Target::Desktop, None).unwrap();
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let load = run(&mut Command::new("uptime"));
    eprintln!("the machine: {}", load.trim());
    let mut table = String::new();
    for (label, passes) in Passes::each() {
        let (module, checks) = made(&trees, &alone, passes).unwrap();
        let wasm = out.join(format!("{label}.wasm"));
        std::fs::write(&wasm, &module).unwrap();
        let c = out.join(format!("{label}-c"));
        machine.c_of(&module, &c).unwrap();
        let mut glue = "static u32 call(const char* name, w2c_game* game, u32 n, u32 reps) {\n".to_owned();
        for name in &alone {
            glue += &format!("  if (!strcmp(name, \"{name}\")) return w2c_game_{name}(game, n, reps);\n");
        }
        std::fs::write(c.join("methods.h"), glue + "  exit(2);\n}\n").unwrap();
        std::fs::copy(here().join("speed.c"), c.join("speed.c")).unwrap();
        let cuts = std::fs::read_to_string(c.join("game.h")).unwrap().contains("w2c_env_chunks");
        run(Command::new(&cc)
            .args(FLAGS)
            .args(cuts.then_some(CUTS))
            .args(["-I.", "speed.c", "game.c", "-lm", "-o", "speed"])
            .current_dir(&c));
        let library = std::fs::metadata(c.join("speed")).unwrap().len();
        // Held to .NET before anything is counted: a fast wrong answer is no answer.
        let node = std::path::PathBuf::from(run(Command::new("which").arg("node")).trim());
        let mjs = vec![
            here().join("speed.mjs").to_string_lossy().into_owned(),
            wasm.to_string_lossy().into_owned(),
        ];
        for line in &dotnet {
            let (call, value) = line.split_once(" = ").unwrap();
            let [name, n, reps] = call.split(',').collect::<Vec<_>>()[..] else { panic!("{line}") };
            let given = [name, n, reps, "1"].map(str::to_owned);
            let mut all = mjs.clone();
            all.extend(given.clone());
            assert_eq!(counted(&node, &all).0, value, "{label}: {line} in node");
            assert_eq!(counted(&c.join("speed"), &given).0, value, "{label}: {line} as machine code");
        }
        table += &format!(
            "\n{label}: the module {} bytes, the program of its machine code {library}; {}\n",
            module.len(),
            counts(checks)
        );
        table += "| method | node: instructions a turn | spread | cycles | machine code: instructions a turn | spread | cycles |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: |\n";
        for (name, reps, turns) in methods {
            let in_node = a_turn(&node, &mjs, name, reps, turns);
            let native = a_turn(&c.join("speed"), &[], name, reps, turns);
            table += &format!(
                "| `{name}` | {:.2} | {:.1}% | {:.2} | {:.2} | {:.1}% | {:.2} |\n",
                in_node.0, in_node.1, in_node.2, native.0, native.1, native.2
            );
        }
    }
    eprintln!("{table}");
    std::fs::remove_dir_all(out).unwrap();
}

/// A module of these trees with these methods its ways in, and how many checks of each
/// kind were written into it and proved away (`emit/sure.rs`).
#[cfg(feature = "dotnet")]
fn made(
    trees: &str,
    alone: &[&str],
    passes: crate::fusion::passes::Passes,
) -> Result<(Vec<u8>, [u32; 5]), String> {
    use crate::fusion::emit::CHECKS;
    CHECKS.with(|checks| checks.set([0; 5]));
    let module =
        crate::fusion::game::island_with(trees, alone, crate::fusion::game::Collecting::Half, passes)?;
    Ok((module, CHECKS.with(std::cell::Cell::get)))
}

#[cfg(feature = "dotnet")]
fn counts(checks: [u32; 5]) -> String {
    format!(
        "checks written: {} of an index ({} proved away), {} of none ({} proved away), {} of a divisor",
        checks[0], checks[1], checks[2], checks[3], checks[4]
    )
}

/// The same count for any trees, a game's own: `FROST_SPEED_TREES` names a file the walk
/// wrote with `--auto` (a large game's, say), and every method of it that can be a way in is
/// one. Nothing is run: a game's methods ask the engine.
#[cfg(feature = "dotnet")]
#[test]
#[ignore = "a measurement, not a check: it prints counts"]
fn the_checks_in_a_game_s_trees() {
    use crate::fusion::passes::Passes;
    use crate::fusion::tree::{Param, Type};
    let Ok(file) = std::env::var("FROST_SPEED_TREES") else {
        return eprintln!("FROST_SPEED_TREES names no trees");
    };
    let trees = std::fs::read_to_string(file).unwrap();
    let module = crate::fusion::read::read(&crate::fusion::text::parse(&trees).unwrap()).unwrap();
    let plain = |of: &Type| matches!(of, Type::Scalar(_));
    let mut alone: Vec<&str> = module
        .functions
        .iter()
        .filter(|function| {
            function.params.iter().all(|param| matches!(param, Param::Value(_, of) if plain(of)))
                && function.returns.as_ref().is_none_or(plain)
        })
        .map(|function| function.name.as_str())
        .collect();
    // What the emitter will not take as a way in is left out, one at a time, by its name.
    let mut left = Vec::new();
    loop {
        match made(&trees, &alone, Passes::NONE) {
            Ok(_) => break,
            Err(why) => {
                let Some(at) = alone.iter().position(|name| {
                    why.starts_with(&format!("{name},")) || why.contains(&format!("`{name}`"))
                }) else {
                    panic!("{why}")
                };
                left.push(alone.remove(at));
            }
        }
    }
    eprintln!("{} methods are ways in; {} the emitter would not take", alone.len(), left.len());
    for (label, passes) in Passes::each() {
        let (module, checks) = made(&trees, &alone, passes).unwrap();
        eprintln!("{label}: the module {} bytes; {}", module.len(), counts(checks));
    }
}
