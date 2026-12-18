//! The walk's count held to the emitter. With `--auto` the walk says of every method of a
//! game whether it compiled; that is a count of trees written, and trees are not a module.
//! Here every method the walk says it compiled is put through the emitter into one module
//! (`fusion::reach`), each "compiled alone" given out under its own name and every other
//! kept in whether or not anything calls it, and the module is one a WebAssembly engine
//! takes (node's, when node is here). `camp.cs` is the gate's game for it, shaped like the
//! files of the open world (a 3D game in C#) the count was last wrong for; a game outside the repository is counted
//! by hand with the test at the end (README.md, "The count, held to the emitter").
use std::collections::HashMap;
use std::process::Command;

/// What the walk said of a game and what the emitter made of it.
pub struct Counted {
    /// The methods of the game's own files, and how many the walk says it compiled.
    pub methods: usize,
    pub compiled: usize,
    /// How many of those are in the one module made of them all, and its bytes.
    pub held: usize,
    pub module: Vec<u8>,
    /// Each one that is not, with what the emitter said of it.
    pub lost: Vec<(String, String)>,
}

/// `verdicts` is what `Walk.dll --auto --functions` printed: a file, a line, a method, its
/// verdict and its function's name, with tabs between. A method of a file the engine
/// wrote (`.g.cs`) is not the game's and is not counted.
/// `valid` says whether a WebAssembly engine takes a module, and why not when it does not.
pub fn counted(trees: &str, verdicts: &str, valid: &dyn Fn(&[u8]) -> Result<(), String>) -> Counted {
    let rows: Vec<Vec<&str>> = verdicts
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|row| row.len() == 5 && !row[0].ends_with(".g.cs"))
        .collect();
    let compiled: Vec<&Vec<&str>> = rows.iter().filter(|row| row[3].starts_with("compiled")).collect();
    // An abstract method compiled and has no function: nothing of it is in any module.
    let written = |name: &str| trees.contains(&format!("(fn {name} "));
    let mut kept: Vec<&str> = compiled.iter().map(|row| row[4]).filter(|name| written(name)).collect();
    kept.sort_unstable();
    kept.dedup();
    let alone = |kept: &[&str]| -> Vec<&str> {
        let mut alone: Vec<&str> = compiled
            .iter()
            .filter(|row| row[3] == "compiled alone" && kept.contains(&row[4]))
            .map(|row| row[4])
            .collect();
        alone.sort_unstable();
        alone.dedup();
        alone
    };
    let mut lost: HashMap<&str, String> = HashMap::new();
    let whole = |kept: &[&str]| {
        crate::fusion::reach(trees, &alone(kept), kept).and_then(|module| valid(&module).map(|()| module))
    };
    let module = match whole(&kept) {
        Ok(module) => module,
        Err(_) => {
            // Which ones the emitter does not take, or writes as what no engine takes: found by
            // halves, each half with what it calls, down to the method alone. A large game
            // has a few such among a thousand, and a module of it costs seconds to make: one
            // module a method (as this was) took hours on a game of 1,651.
            let mut halves: Vec<Vec<&str>> = vec![kept.clone()];
            while let Some(some) = halves.pop() {
                let started = std::time::Instant::now();
                let made = whole(&some);
                eprintln!(
                    "{} methods in one module: {} in {:.1?}",
                    some.len(),
                    if made.is_ok() { "taken" } else { "not taken" },
                    started.elapsed()
                );
                match made {
                    Ok(_) => {}
                    Err(why) if some.len() == 1 => drop(lost.insert(some[0], why)),
                    Err(_) => {
                        let (first, second) = some.split_at(some.len() / 2);
                        halves.extend([first.to_vec(), second.to_vec()]);
                    }
                }
            }
            kept.retain(|name| !lost.contains_key(name));
            whole(&kept).unwrap_or_else(|why| {
                lost.extend(kept.iter().map(|name| (*name, why.clone())));
                Vec::new()
            })
        }
    };
    let held = compiled.iter().filter(|row| !lost.contains_key(row[4])).count();
    let mut lost: Vec<(String, String)> = compiled
        .iter()
        .filter_map(|row| {
            lost.get(row[4]).map(|why| (format!("{} ({}:{})", row[2], row[0], row[1]), why.clone()))
        })
        .collect();
    lost.sort();
    Counted {
        methods: rows.len(),
        compiled: compiled.len(),
        held: if module.is_empty() { 0 } else { held },
        module,
        lost,
    }
}

/// Whether node takes the bytes as a module: its own validation, the one a browser runs,
/// and what it says when it does not. With no node on PATH every module is taken, and the
/// caller says that nothing was validated.
pub fn valid(module: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::process::Stdio;
    if !super::has_node() {
        return Ok(());
    }
    let read = "let all = []; process.stdin.on('data', part => all.push(part)); process.stdin.on('end', () => new WebAssembly.Module(Buffer.concat(all)));";
    let mut node = Command::new("node")
        .args(["-e", read])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    node.stdin.take().unwrap().write_all(module).map_err(|error| error.to_string())?;
    let output = node.wait_with_output().map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(said.lines().find(|line| line.contains("Error")).unwrap_or(&said).to_owned())
}

/// The gate's game: every method the walk says compiles of `camp.cs` is in one module node
/// takes, the ones that compile alone are its exports, and what the walk refuses of it is
/// refused for the reason the file gives on that method's line (`// refused: WORDS`).
#[cfg(feature = "dotnet")]
#[test]
fn every_method_the_walk_says_compiles_of_a_game_is_in_one_module_that_validates() {
    use super::{folder, here, run};
    let out = folder("reach-count");
    run(Command::new("bash").arg(here().join("walk.sh")).arg(&out));
    let compiler = std::fs::read_to_string(out.join("compiler.txt")).unwrap();
    let walked = Command::new("dotnet")
        .arg(out.join("Walk.dll"))
        .arg(compiler.trim())
        .arg(out.join("references.rsp"))
        .arg(out.join("Coldwave.Generator.dll"))
        .arg(here().join("bundle-schema.txt"))
        .arg("camp.cs")
        .arg(out.join("camp.ir"))
        .args(["--auto", "--functions"])
        .current_dir(here())
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&walked.stdout).into_owned() + &String::from_utf8_lossy(&walked.stderr);
    assert!(walked.status.success(), "{said}");
    let trees = std::fs::read_to_string(out.join("camp.ir")).unwrap();
    let count = counted(&trees, &said, &valid);
    assert!(
        count.lost.is_empty(),
        "the walk says these compiled and the emitter does not take them: {:#?}",
        count.lost
    );
    assert_eq!((count.methods, count.compiled, count.held), CAMP, "{said}");
    // What is refused is refused for the reason its line gives.
    let source = include_str!("camp.cs");
    let mut refused = 0;
    for row in said
        .lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|row| row.len() == 5 && row[0] == "camp.cs")
    {
        let line = source.lines().nth(row[1].parse::<usize>().unwrap() - 1).unwrap();
        match line.split_once("// refused: ") {
            Some((_, why)) => {
                assert!(row[3].contains(why), "{} should be refused for `{why}`: {}", row[2], row[3]);
                refused += 1;
            }
            None => assert!(row[3].starts_with("compiled"), "{}: {}", row[2], row[3]),
        }
    }
    assert_eq!(refused, count.methods - count.compiled);
    std::fs::remove_dir_all(out).unwrap();
}

/// How many methods `camp.cs` has, how many the walk says it compiled, and how many of
/// those are in the module.
#[cfg(feature = "dotnet")]
const CAMP: (usize, usize, usize) = (29, 25, 25);

/// By hand, for a game that is not in this repository (README.md): `FROST_REACH_TREES` is
/// the trees `Walk.dll --auto --functions` wrote and `FROST_REACH_VERDICTS` what it
/// printed. It prints the count, and each method the walk says compiled that no module has.
#[test]
#[ignore = "by hand: a game outside the repository (README.md, The count, held to the emitter)"]
fn a_game_s_count_by_the_walk_is_held_to_the_emitter() {
    let (Ok(trees), Ok(verdicts)) =
        (std::env::var("FROST_REACH_TREES"), std::env::var("FROST_REACH_VERDICTS"))
    else {
        panic!("name the trees in FROST_REACH_TREES and the verdicts in FROST_REACH_VERDICTS");
    };
    let count = counted(
        &std::fs::read_to_string(trees).unwrap(),
        &std::fs::read_to_string(verdicts).unwrap(),
        &valid,
    );
    for (method, why) in &count.lost {
        println!("not in the module: {method}: {why}");
    }
    let said = if count.module.is_empty() {
        "no module was made".to_owned()
    } else if super::has_node() {
        format!("a module of {} bytes that node takes", count.module.len())
    } else {
        format!("a module of {} bytes, not validated: node is not on PATH", count.module.len())
    };
    println!(
        "{} methods; the walk says {} compiled; {} of those are in {said}",
        count.methods, count.compiled, count.held
    );
    assert!(!count.module.is_empty());
    // And the module itself, for what its machine code costs (wasm2c, then the export's flags).
    if let Ok(path) = std::env::var("FROST_REACH_MODULE") {
        std::fs::write(path, &count.module).unwrap();
    }
}

/// What the open world asked for next (`reach.cs`): the engine's calls that give text back and
/// what C# writes that had no tree. Every method under .NET and as Fusion's module in node
/// gives the same number and hands the engine the same calls on the same lines (.NET's
/// library asks a stand-in in `RunReach.cs`, the module the same one in `reach.mjs`), and
/// stops on the line where .NET throws. `reach.ir` is held to the walk byte for byte.
#[cfg(feature = "dotnet")]
#[test]
fn what_the_open_world_asked_for_next_gives_what_dotnet_gives_and_asks_the_engine_the_same() {
    use super::{has_node, here, run, walk};
    let Some((out, walked)) = walk("reach-walk") else { return };
    let (finished, said) = walked("reach.cs", &out.join("reach.ir"), &["--auto"]);
    let verdicts: Vec<&str> = said.lines().filter(|line| line.starts_with("reach.cs\t")).collect();
    assert!(
        finished && verdicts.len() == REACH.0 && verdicts.iter().all(|line| line.contains("\tcompiled")),
        "{said}"
    );
    assert_eq!(
        std::fs::read_to_string(out.join("reach.ir")).unwrap(),
        include_str!("reach.ir"),
        "reach.ir is stale; inspect the walk's changes before updating it"
    );
    let (finished, dotnet) = walked("reach.cs+RunReach.cs", &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("reach_")).collect();
    assert_eq!(dotnet.len(), REACH.1, "{dotnet:?}");
    let mut alone: Vec<&str> = dotnet.iter().map(|line| line.split([',', ' ']).next().unwrap()).collect();
    alone.sort_unstable();
    alone.dedup();
    let module = crate::fusion::island(include_str!("reach.ir"), &alone).unwrap();
    if !has_node() {
        return;
    }
    let path = out.join("reach.wasm");
    std::fs::write(&path, module).unwrap();
    let calls = dotnet.iter().map(|line| line.split(' ').next().unwrap());
    let node = run(Command::new("node").arg(here().join("reach.mjs")).arg(&path).args(calls));
    // The lines .NET throws on, as reach.cs marks them: `// stop: NAME`, by the call's name.
    let at = |text: &str| 1 + include_str!("reach.cs").lines().position(|line| line.ends_with(text)).unwrap();
    let mut stops = 0;
    for (theirs, ours) in dotnet.iter().zip(node.lines()) {
        match theirs.strip_suffix(" stop") {
            Some(stopped) => {
                let mark = REACH_STOPS
                    .iter()
                    .find(|(call, _)| *call == stopped)
                    .unwrap_or_else(|| panic!("{stopped}"))
                    .1;
                assert_eq!(ours, format!("{stopped} stop {}", at(&format!("// stop: {mark}"))), "{theirs}");
                stops += 1;
            }
            None => assert_eq!(ours, *theirs),
        }
    }
    assert_eq!((stops, node.lines().count()), (REACH_STOPS.len(), dotnet.len()), "{node}");
    // A long answer was asked for twice, by both: the second time with room for all of it.
    let twice = dotnet.iter().find(|line| line.starts_with("reach_long,2000 ")).unwrap();
    assert_eq!(twice.matches("| 3:0 \"Long\" \"2000\"").count(), 2, "{twice}");
    // So was the seventh event of nine, whose text is longer: the same event, by both.
    let heard = dotnet.iter().find(|line| line.starts_with("reach_heard,9 ")).unwrap();
    assert_eq!(heard.matches(" \"hit9\"").count(), 1 + 9 + 1, "{heard}");
    std::fs::remove_dir_all(out).unwrap();
}

/// How many methods `reach.cs` has and how many calls `RunReach.cs` makes; and each call
/// .NET throws in, with the mark of its line in `reach.cs`.
#[cfg(feature = "dotnet")]
const REACH: (usize, usize) = (30, 257);
#[cfg(feature = "dotnet")]
const REACH_STOPS: [(&str, &str); 6] = [
    ("reach_nulled,0", "nulled"),
    ("reach_cloned,6", "cloned"),
    ("reach_stepped,7", "stepped"),
    ("reach_stepped,8", "stepped"),
    ("reach_fromend,3", "ended"),
    ("reach_fromend,5", "ended"),
];
