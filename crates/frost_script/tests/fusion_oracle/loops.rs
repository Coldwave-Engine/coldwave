//! Random loops over arrays, lists and small objects, written as C#, with indexes at and
//! past the edges: what the optimiser's proofs are about (docs/fusion-native.md, "The
//! optimiser"). One program is one static method of two `int`s that gives back an `int`,
//! every statement on a line of its own, so that a stop names where. A program is its
//! seed and nothing else: `program(seed)` writes the same text on every machine.
//!
//! Each compiled program, on every pair of `GIVEN`, gives in node what it gives under
//! .NET and stops on the line .NET throws on, with every pass of the optimiser, with
//! none, and with each left out. (Random arithmetic has a generator of its own on the
//! branch `netwasmoracle2`; this one stands beside it and shares nothing.)

/// A linear congruential generator: the same numbers everywhere, and no crate.
struct Dice(u64);
impl Dice {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % below
    }
    fn pick<'p>(&mut self, of: &[&'p str]) -> &'p str {
        of[self.next(of.len())]
    }
    fn one_in(&mut self, of: usize) -> bool {
        self.next(of) == 0
    }
}

/// What a program has to go over: arrays `x0`.., lists `l0`.., and whether it has a
/// `Crate` (an object with an array and a count of its own) and a `Cell` that may be none.
struct Has {
    arrays: usize,
    lists: usize,
    /// What each array was made as long as.
    sizes: Vec<&'static str>,
}

impl Has {
    fn array(&self, dice: &mut Dice) -> String {
        format!("x{}", dice.next(self.arrays))
    }
    fn list(&self, dice: &mut Dice) -> String {
        format!("l{}", dice.next(self.lists))
    }
    /// Something with elements, and how long it says it is.
    fn gone_over(&self, dice: &mut Dice) -> (String, String) {
        match dice.next(5) {
            0 | 1 => {
                let array = self.array(dice);
                (array.clone(), format!("{array}.Length"))
            }
            2 => {
                let list = self.list(dice);
                (list.clone(), format!("{list}.Count"))
            }
            3 => ("crate.Items".to_owned(), "crate.Count".to_owned()),
            _ => (self.array(dice), dice.pick(&["n", "m", "n + 1", "4", "n - 1"]).to_owned()),
        }
    }
    fn index(&self, dice: &mut Dice, counter: &str) -> String {
        match dice.next(16) {
            0..=11 => counter.to_owned(),
            12 => format!("{counter} + 1"),
            13 => format!("{counter} - 1"),
            14 => dice.pick(&["0", "3", "m", "n - 1"]).to_owned(),
            _ => format!("n - 1 - {counter}"),
        }
    }
    /// An element: of what the loop goes over, more often than not, or of something else.
    fn element(&self, dice: &mut Dice, counter: &str, own: &str) -> String {
        let over = if dice.one_in(3) { self.gone_over(dice).0 } else { own.to_owned() };
        format!("{over}[{}]", self.index(dice, counter))
    }
}

/// One statement of a loop's body (or a few lines of one), with `counter` its counter.
fn statement(
    dice: &mut Dice,
    has: &Has,
    (counter, own): (&str, &str),
    deep: usize,
    made: &mut usize,
) -> Vec<String> {
    let at = dice.next(8).to_string();
    match dice.next(26) {
        0..=3 => vec![format!("t += {};", has.element(dice, counter, own))],
        4 | 5 => vec![format!("{} = t + {counter};", has.element(dice, counter, own))],
        6 => vec![format!("{} += {};", has.element(dice, counter, own), has.element(dice, counter, own))],
        7 => vec![format!("t = t * 31 + {};", has.element(dice, counter, own))],
        // The bound, the array or the list changed under the loop.
        8 => vec![format!("if ({counter} == {at}) {};", dice.pick(&["n++", "n--", "m++", "m = n"]))],
        9 => {
            let size = dice.pick(&["1", "n", "m + 1", "2"]);
            vec![format!("if ({counter} == {at}) {} = new int[{size}];", has.array(dice))]
        }
        10 => {
            let list = has.list(dice);
            let change = dice.pick(&["Add(t)", "RemoveAt(0)", "Clear()", "Add(7)"]);
            vec![format!("if ({counter} == {at}) {list}.{change};")]
        }
        11 => vec![format!("if ({counter} == {at}) crate.Count{};", dice.pick(&["++", "--", " = m"]))],
        12 => vec![format!("if ({counter} == {at}) crate.Items = {};", has.array(dice))],
        // An object that may be none, and one that takes another's place.
        13 => vec![format!("t += cell.A + {counter};")],
        14 => vec![format!(
            "if ({counter} == {at}) cell = {};",
            dice.pick(&["null", "cell.Next", "new Cell(t, 2)", "new Cell(1, t)", "new Cell(n, m)"])
        )],
        15 => vec!["cell.B += t;".to_owned()],
        // A small object made and dropped in the turn, by one name or by two.
        16 | 17 => {
            *made += 1;
            let name = if dice.one_in(4) { "c".to_owned() } else { format!("c{made}") };
            // In a block of its own, so that two in one body may have one name.
            let mut lines = vec!["{".to_owned(), format!("var {name} = new Cell({counter}, t);")];
            if dice.one_in(2) {
                lines.push(format!("{name}.Bump({counter});"));
            }
            if dice.one_in(3) {
                lines.push(format!("var d{made} = {name};"));
                lines.push(format!("d{made}.A += 2;"));
            }
            if dice.one_in(5) {
                lines.push(format!("{name}.Next = cell;"));
            }
            if dice.one_in(6) {
                lines.push(format!("if ({counter} == {at}) cell = {name};"));
            }
            lines.push(format!("t += {name}.Sum();"));
            lines.push("}".to_owned());
            lines
        }
        18 => vec![format!("t += Deep({}, {counter} & 3);", has.array(dice))],
        19 => vec!["if (t > 100000) break;".to_owned(), format!("t += {counter};")],
        // None found out in an arm that may not run, and a use after it.
        20 => vec![format!("if ({counter} == {at}) t += cell.A;"), "t += cell.B;".to_owned()],
        // A use, another object in its place, a use.
        21 => vec![
            "t += cell.A;".to_owned(),
            format!("if ({counter} == {at}) cell = cell.Next;"),
            "t += cell.B;".to_owned(),
        ],
        // A loop up to the local an array was made with, and the local written after it.
        22 | 23 if deep < 2 => {
            let array = dice.next(has.arrays);
            let (size, inner) = (has.sizes[array], ["j", "k"][deep]);
            let mut lines =
                vec![format!("for (int {inner} = 0; {inner} < {size}; {inner}++) t += x{array}[{inner}];")];
            if size == "n" || size == "m" {
                lines.push(format!("if ({counter} == {at}) {size}{};", dice.pick(&["++", "++", "--"])));
            } else {
                lines.push(format!(
                    "if ({counter} == {at}) x{array} = new int[{}];",
                    dice.pick(&["1", "n", "m"])
                ));
            }
            lines
        }
        // A loop inside.
        _ if deep < 2 => looped(dice, has, deep + 1, made),
        _ => vec![format!("t ^= {counter};")],
    }
}

/// A loop over something, with its body: a counted `for` up, one by twos or down, or a
/// `foreach`.
fn looped(dice: &mut Dice, has: &Has, deep: usize, made: &mut usize) -> Vec<String> {
    let counter = ["i", "j", "k"][deep];
    let (over, length) = has.gone_over(dice);
    let from = dice.pick(&["0", "0", "0", "0", "0", "0", "0", "1", "-1", "m & 1"]);
    let mut lines = match dice.next(12) {
        0 => vec![format!("for (int {counter} = {length} - 1; {counter} >= 0; {counter}--)")],
        1 => vec![format!("for (int {counter} = {from}; {counter} < {length}; {counter} += 2)")],
        2 => vec![format!("for (int {counter} = {from}; {counter} <= {length}; {counter}++)")],
        3 if deep == 0 => {
            let list = has.list(dice);
            let mut lines = vec![format!("foreach (int v in {list})"), "{".to_owned()];
            lines.push("    t += v;".to_owned());
            if dice.one_in(3) {
                lines.push(format!("    if (v == {}) {list}.Add(1);", dice.next(8)));
            }
            lines.push("}".to_owned());
            return lines;
        }
        _ => vec![format!("for (int {counter} = {from}; {counter} < {length}; {counter}++)")],
    };
    lines.push("{".to_owned());
    // Most loops read what they go over by their counter: what a proof is for.
    if !dice.one_in(4) {
        lines.push(format!("    t += {over}[{counter}];"));
    }
    for _ in 0..1 + dice.next(3) {
        lines.extend(
            statement(dice, has, (counter, &over), deep, made).into_iter().map(|line| format!("    {line}")),
        );
    }
    lines.push("}".to_owned());
    lines
}

/// One program: its method's name and its C# text, a static method of `Loops`.
fn program(seed: u64) -> (String, String) {
    let mut dice = Dice(seed.wrapping_mul(0x9e3779b97f4a7c15) ^ 0x100b5);
    let mut has = Has { arrays: 2 + dice.next(2), lists: 1 + dice.next(2), sizes: Vec::new() };
    let mut lines = vec!["int n = a & 7;".to_owned(), "int m = b & 7;".to_owned(), "int t = 0;".to_owned()];
    for at in 0..has.arrays {
        let size = dice.pick(&["n", "n", "n", "n", "m", "n + 1", "8", "8"]);
        lines.push(format!("var x{at} = new int[{size}];"));
        has.sizes.push(size);
    }
    for at in 0..has.lists {
        lines.push(format!("var l{at} = new List<int>();"));
        let count = dice.pick(&["n", "m", "3", "n + 2"]);
        lines.push(format!("for (int i = 0; i < {count}; i++) l{at}.Add(i * {} + 1);", 2 + at));
    }
    let count = dice.pick(&["n", "n", "n", "n", "m", "n + 1", "n - 1"]);
    lines.push(format!("var crate = new Crate(n, {count});"));
    lines.push(format!(
        "Cell? cell = {};",
        dice.pick(&[
            "new Cell(1, 2)",
            "new Cell(a, b)",
            "new Cell(3, 4)",
            "new Cell(b, 1)",
            "new Cell(5, a)",
            "null"
        ])
    ));
    lines.push("for (int i = 0; i < x0.Length; i++) x0[i] = i * 3 + 1;".to_owned());
    let mut made = 0;
    for _ in 0..2 + dice.next(3) {
        lines.extend(looped(&mut dice, &has, 0, &mut made));
    }
    lines.push("return t * 7 + x0.Length + l0.Count + crate.Count + n * 100;".to_owned());
    let method = format!("L{seed}");
    let mut text = format!("    public static int {method}(int a, int b)\n    {{\n");
    for line in lines {
        text += &format!("        {line}\n");
    }
    (method, text + "    }\n")
}

/// What every program is given: the two `int`s its sizes come from.
const GIVEN: [(i32, i32); 8] = [(0, 0), (1, 1), (3, 5), (7, 2), (4, 4), (2, 7), (-1, 3), (6, 0)];

const CLASSES: &str = r#"using System;
using System.Collections.Generic;
public sealed class Cell
{
    public int A, B;
    public Cell? Next;
    public Cell(int a, int b) { A = a; B = b; }
    public void Bump(int by) { A += by; B ^= by; }
    public int Sum() => A * 3 + B;
}
public sealed class Crate
{
    public int[] Items;
    public int Count;
    public Crate(int n, int count) { Items = new int[n]; Count = count; }
}
public static class Loops
{
    // Calls itself, so it stays a call, and writes what it is given.
    static int Deep(int[] xs, int deep)
    {
        if (deep > 0) return Deep(xs, deep - 1) + 1;
        if (xs.Length > 0) xs[0] += 1;
        return xs.Length;
    }
"#;

const RUNNER: &str = r#"// Written by the test (`loops.rs`): each program on each pair, a line a call, and
// where .NET throws, the line of the program it threw on.
using System;
using System.Diagnostics;
public static class RunAll
{
    static readonly (int, int)[] Given = { GIVEN };
    static void Say(string call, Func<int> work)
    {
        try { Console.WriteLine($"{call} = {work()}"); }
        catch (Exception e)
        {
            int line = 0;
            foreach (StackFrame frame in new StackTrace(e, true).GetFrames())
                if (frame.GetFileLineNumber() > 0 && (frame.GetFileName() ?? "").EndsWith("loops.cs")) { line = frame.GetFileLineNumber(); break; }
            // Out of room: a loop that grows a list for ever. Fusion's step stops when its
            // arena is full, on the same line, with its own mark (`ARENA_FULL`).
            Console.WriteLine($"{call} {(e is OutOfMemoryException ? "full" : "stop")} {line}");
        }
    }
    public static int Main()
    {
"#;

/// The programs of `seeds` as one C# file and the runner that calls each on every pair.
fn sources(seeds: std::ops::Range<u64>) -> (Vec<String>, String, String) {
    let mut class = String::from(CLASSES);
    let mut runner = String::from(RUNNER);
    let mut methods = Vec::new();
    for seed in seeds {
        let (method, text) = program(seed);
        class += &text;
        runner += &format!(
            "        foreach (var (a, b) in Given) Say($\"loops_{},{{a}},{{b}}\", () => Loops.{method}(a, b));\n",
            method.to_lowercase()
        );
        methods.push(method);
    }
    class += "}\n";
    runner += "        return 0;\n    }\n}\n";
    let given: Vec<String> = GIVEN.iter().map(|(a, b)| format!("({a}, {b})")).collect();
    (methods, class, runner.replace("GIVEN", &given.join(", ")))
}

/// How many programs the gate runs: seeds 0 to this. More by hand:
/// `FROST_ORACLE_SEEDS=4000 cargo test -p frost_script --features dotnet --test fusion random_loops`.
#[cfg(feature = "dotnet")]
const SEEDS: u64 = 200;

/// Random loops: each program of the seeds is walked and compiled (one the walk refuses
/// fails the test: these are written inside what Fusion compiles); each, on every pair of
/// `GIVEN`, gives in node what it gives under .NET and stops on .NET's line, with every
/// pass of the optimiser, with none, and with each one left out. A failure names the
/// seed and the passes, and prints the program.
#[cfg(feature = "dotnet")]
#[test]
fn random_loops_give_what_dotnet_gives_and_stop_on_its_lines_with_each_pass_on_and_off() {
    use super::{has_node, here, run, walk};
    use crate::fusion::game::{island_with, Collecting};
    use crate::fusion::passes::Passes;
    use std::process::Command;
    let Some((out, walked)) = walk("loops") else { return };
    let seeds = std::env::var("FROST_ORACLE_SEEDS").ok().and_then(|text| text.parse().ok()).unwrap_or(SEEDS);
    let first = std::env::var("FROST_ORACLE_FIRST").ok().and_then(|text| text.parse().ok()).unwrap_or(0);
    let (methods, class, runner) = sources(first..first + seeds);
    let (source, running) = (out.join("loops.cs"), out.join("RunLoops.cs"));
    std::fs::write(&source, class).unwrap();
    std::fs::write(&running, runner).unwrap();
    let (finished, said) = walked(source.to_str().unwrap(), &out.join("loops.ir"), &["--auto"]);
    assert!(finished, "{said}");
    for method in &methods {
        let verdict = said
            .lines()
            .find_map(|line| {
                Some(line.strip_prefix("loops.cs\t")?.split_once(&format!("\tLoops.{method}\t"))?.1)
            })
            .unwrap_or_else(|| panic!("no verdict for {method}: {said}"));
        assert!(
            verdict.starts_with("compiled"),
            "{method}: {verdict}\n{}",
            program(method[1..].parse().unwrap()).1
        );
    }
    let sources = format!("{}+{}", source.to_string_lossy(), running.to_string_lossy());
    let (finished, dotnet) = walked(&sources, &out.join("run.ir"), &["--run", "--auto"]);
    assert!(finished, "{dotnet}");
    let dotnet: Vec<&str> = dotnet.lines().filter(|line| line.starts_with("loops_")).collect();
    assert_eq!(dotnet.len(), methods.len() * GIVEN.len());
    let stops = dotnet.iter().filter(|line| line.contains(" stop ")).count();
    // Many stop and many do not, or the programs hold little.
    assert!(
        stops * 10 >= dotnet.len() && stops * 10 <= dotnet.len() * 9,
        "{stops} of {} calls stop",
        dotnet.len()
    );
    let trees = std::fs::read_to_string(out.join("loops.ir")).unwrap();
    let alone: Vec<String> =
        methods.iter().map(|method| format!("loops_{}", method.to_lowercase())).collect();
    let alone: Vec<&str> = alone.iter().map(String::as_str).collect();
    if !has_node() {
        return;
    }
    // What the module with no pass gave: each pass gives the same, to the bit.
    let mut plain: Option<String> = None;
    for (label, passes) in Passes::each() {
        let module = island_with(&trees, &alone, Collecting::Half, passes).unwrap();
        let path = out.join(format!("{label}.wasm"));
        std::fs::write(&path, module).unwrap();
        // A command line holds only so much: a thousand calls a run.
        let node: String = dotnet
            .chunks(1000)
            .map(|some| {
                let calls = some.iter().map(|line| line.split(' ').next().unwrap());
                run(Command::new("node").arg(here().join("heap.mjs")).arg(&path).args(calls))
            })
            .collect();
        assert_eq!(node.lines().count(), dotnet.len());
        // Out of room: a loop that grows a list for ever. Where that happens is how much
        // room there is: .NET's memory, or Fusion's arena (its mark over the line), of
        // which `scalars` takes less. So a full arena is held to an `OutOfMemoryException`
        // of the same call, and to a full arena of the module with no pass, on any line.
        let full = |line: &str| -> Option<String> {
            if let Some((call, _)) = line.split_once(" full ") {
                return Some(call.to_owned());
            }
            let (call, at) = line.split_once(" stop ")?;
            (at.parse::<u32>().ok()? >= crate::fusion::ARENA_FULL).then(|| call.to_owned())
        };
        for (at, (theirs, ours)) in dotnet.iter().zip(node.lines()).enumerate() {
            let seed: u64 = theirs.split(',').next().unwrap()[7..].parse().unwrap();
            let plain = plain.as_ref().map(|plain| plain.lines().nth(at).unwrap());
            if let (Some(ours), Some(theirs)) = (full(ours), full(theirs)) {
                assert_eq!(ours, theirs, "seed {seed}, passes `{label}`: out of room");
                assert!(plain.is_none_or(|plain| full(plain) == Some(ours)), "seed {seed}");
                continue;
            }
            if let Some(plain) = plain {
                assert_eq!(ours, plain, "seed {seed}: passes `{label}`, then none\n{}", program(seed).1);
            }
            assert_eq!(
                ours,
                *theirs,
                "seed {seed}, passes `{label}`: Fusion, then .NET (a stop's line is of the whole file)\n{}",
                program(seed).1
            );
        }
        plain.get_or_insert(node);
    }
    eprintln!(
        "{} programs, {} calls, {stops} stops: as .NET, with {} ways of the passes",
        methods.len(),
        dotnet.len(),
        Passes::each().len()
    );
    std::fs::remove_dir_all(out).unwrap();
}
