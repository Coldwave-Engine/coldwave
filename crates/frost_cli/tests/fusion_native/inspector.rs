//! The inspector (`frost fusion inspect`, docs/fusion-native.md, "The inspector"): what it
//! says of the benchmark game's loops and methods, of a game with no script marked, and of
//! the machine code of a loop written four rows at a time.

use std::fs;
use std::process::Command;

use super::{frost, root, text, ONE};

/// `frost fusion inspect` says of the benchmark game what `benches/fusion/inspect.txt`
/// keeps: each loop of its scripts, four rows at a time or the first thing in the way.
/// The same words twice, so two runs diff clean, and the same facts as JSON.
#[test]
fn the_inspector_says_each_loop_of_the_benchmark_game_as_kept() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let game = root().join("benches/fusion/game.toml");
    let inspect = |more: &[&str]| {
        let mut args = vec!["fusion", "inspect"];
        args.extend(more);
        args.push(game.to_str().unwrap());
        let output = frost(&args, &[]);
        assert!(output.status.success(), "{}{}", text(&output.stdout), text(&output.stderr));
        text(&output.stdout)
    };
    let said = inspect(&[]);
    let kept = fs::read_to_string(root().join("benches/fusion/inspect.txt")).unwrap();
    // The module's size is the emitter's to change: every other word is held.
    let sized = |text: &str| {
        let (before, after) = text.split_once("a module of ").unwrap();
        format!("{before}a module of N{}", after.trim_start_matches(|c: char| c.is_ascii_digit() || c == ','))
    };
    assert_eq!(sized(&said), sized(&kept), "{said}");
    assert_eq!(inspect(&[]), said);
    let json = inspect(&["--json"]);
    let wide =
        said.lines().filter(|line| line.starts_with("  ") && line.contains("four rows at a time")).count();
    assert_eq!(json.matches("\"rows_at_a_time\":4").count(), wide, "{json}");
    assert!(json.contains("\"fast_math\":false"), "{json}");
    // No switch lets a loop's numbers differ.
    let refused = frost(&["fusion", "inspect", "--fast-math", game.to_str().unwrap()], &[]);
    assert!(!refused.status.success());
    assert!(text(&refused.stderr).contains("is not an option"), "{}", text(&refused.stderr));
}

/// A game Fusion compiles whole with no script marked `[FusionCompile]` is inspected as its
/// export compiles it: every script, its module and its loops (it said "a module of 168
/// bytes" and no loop, of nothing).
#[test]
fn the_inspector_says_what_the_export_compiles_of_a_game_no_script_of_which_is_marked() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let game = root().join("fixtures/csharp/churn/game.toml");
    let output = frost(&["fusion", "inspect", game.to_str().unwrap()], &[]);
    let said = text(&output.stdout);
    assert!(output.status.success(), "{said}{}", text(&output.stderr));
    assert!(said.starts_with("Fusion compiles churn.cs, tide.cs: a module of "), "{said}");
    assert!(said.contains("2 of 3 loops over rows go four rows at a time"), "{said}");
    // Divided by a number written, which cannot stop: four rows at a time (16 Dec 2026).
    assert!(said.contains("tide.cs:48"), "{said}");
    // A row found by a thing is looked up four rows at a time; what is in the way now is
    // said as the author wrote it, not by the library's local.
    let found = said.lines().find(|line| line.contains("churn.cs:162")).unwrap_or_default();
    assert!(found.contains("it reads a length that may change"), "{said}");
    assert!(!said.contains("`thing`"), "{said}");
}

/// `frost fusion inspect --functions --json` says each method Fusion compiled as the module
/// has it: its function's index, its body's size in the module, its own statements' lines,
/// its WebAssembly as text when `wasm2wat` is here, and its machine code as the native route
/// makes it here, or that the C compiler took it into its caller.
#[test]
fn the_inspector_says_each_method_as_the_module_and_the_machine_code_have_it() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let game = root().join("benches/fusion/game.toml");
    let output = frost(&["fusion", "inspect", "--json", "--functions", game.to_str().unwrap()], &[]);
    assert!(output.status.success(), "{}{}", text(&output.stdout), text(&output.stderr));
    let said: serde_json::Value = serde_json::from_str(text(&output.stdout).trim()).unwrap();
    let functions = said["functions"].as_array().expect("functions");
    let module = said["module_bytes"].as_u64().unwrap();
    // One function a method, but for twins (`fusion/emit/twins.rs`): a method the module
    // writes once with another names the first of them, which has the same function, text,
    // size and machine code; its size is counted once.
    let mut first: std::collections::HashMap<u64, &serde_json::Value> = std::collections::HashMap::new();
    for f in functions {
        let index = f["function"].as_u64().unwrap();
        match first.get(&index) {
            None => {
                assert!(f["twin_of"].is_null(), "{f}");
                first.insert(index, f);
            }
            Some(was) => {
                assert_eq!(
                    f["twin_of"],
                    serde_json::json!({"script": was["script"], "method": was["method"]}),
                    "{f}"
                );
                for field in ["wasm", "bytes", "machine", "symbol"] {
                    assert_eq!(was[field], f[field], "twins: {was} {f}");
                }
            }
        }
    }
    assert!(first.len() < functions.len(), "the benchmark's game has twins: {said}");
    let bytes: u64 = first.values().map(|f| f["bytes"].as_u64().expect("a body in the code section")).sum();
    assert!(bytes > 0 && bytes < module, "{bytes} of {module}");
    // Each method's lines are its own statements' in its own file: not those of a method of
    // the engine's library folded into it (`text.cs`'s step said 11 to 196 of 27 lines), nor
    // of another method of the file (`fill.cs`'s said 14, `Bag.Fill`'s loop, for 23 to 25).
    for f in functions.iter().filter(|f| f["first"].as_u64() != Some(0)) {
        let file =
            fs::read_to_string(root().join("benches/fusion").join(f["script"].as_str().unwrap())).unwrap();
        let (first, last) = (f["first"].as_u64().unwrap(), f["last"].as_u64().unwrap());
        assert!(1 <= first && first <= last && last as usize <= file.lines().count(), "{f}");
    }
    let lines = |method: &str| {
        let f = functions.iter().find(|f| f["method"] == method).unwrap();
        (f["first"].as_u64().unwrap(), f["last"].as_u64().unwrap())
    };
    assert_eq!(lines("fill_step"), (23, 25));
    assert_eq!(lines("lines_step"), (11, 25));
    // The text is printed from the module's own bytes: every function has its own.
    assert_eq!(said["wasm_text"], true, "{said}");
    {
        for f in functions {
            let wat = f["wasm"].as_str().expect("its text");
            assert!(wat.starts_with(&format!("  (func (;{};)", f["function"])), "{wat}");
        }
    }
    // Made here, each method has its own machine code, or was taken into a caller.
    if said["machine"]["why_none"].is_null() {
        assert!(said["took_ms"]["machine"].as_u64().is_some());
        for f in functions {
            let own = f["machine"].as_str().is_some_and(|code| code.lines().count() > 1);
            assert!(own != f["inlined"].as_bool().unwrap(), "{f}");
        }
        assert!(said["exports"].as_array().unwrap().iter().any(|e| e["machine"].is_string()), "{said}");
    }
}

/// The loops of a method's machine code, as the inspector prints it (`ADDRESS\tOP\tOPERANDS`
/// a line): each run of instructions from a branch's target up to the branch back to it.
fn loops_of(machine: &str) -> Vec<Vec<String>> {
    let rows: Vec<Vec<&str>> = machine.lines().map(|line| line.split('\t').collect()).collect();
    let at = |row: &[&str]| u64::from_str_radix(row[0].trim(), 16).ok();
    let mut found = Vec::new();
    for (end, row) in rows.iter().enumerate() {
        let back = row.len() >= 3
            && (row[1] == "b"
                || row[1].starts_with("b.")
                || row[1].starts_with("cb")
                || row[1].starts_with("tb"));
        let target = row
            .get(2)
            .and_then(|operands| operands.rsplit("0x").next())
            .and_then(|t| u64::from_str_radix(t, 16).ok());
        if let (true, Some(here), Some(target)) = (back, at(row), target) {
            if let Some(start) =
                (target < here).then(|| rows.iter().position(|r| at(r) == Some(target))).flatten()
            {
                found.push(rows[start..=end].iter().map(|r| r[1..].join(" ")).collect());
            }
        }
    }
    found
}

/// A list written four rows at a time counts its writes once after the turns (a load, an
/// add and a store with its check were in every turn): the benchmark's `Scale` loop, a list
/// of floats times a number in place, is five instructions a turn of machine code here, a
/// load, a multiply, a store that moves its address on, the count of turns taken down and
/// the branch back while any is left (`emit/wide/down.rs`: it was six, with the counter
/// and a compare).
#[test]
fn a_list_written_four_rows_at_a_time_turns_in_five_instructions() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let game = root().join("benches/fusion/game.toml");
    let output = frost(&["fusion", "inspect", "--json", "--functions", game.to_str().unwrap()], &[]);
    assert!(output.status.success(), "{}{}", text(&output.stdout), text(&output.stderr));
    let said: serde_json::Value = serde_json::from_str(text(&output.stdout).trim()).unwrap();
    if !said["machine"]["why_none"].is_null() || said["machine"]["arch"] != "aarch64" {
        return eprintln!("SKIPPED: no arm64 machine code here: {}", said["machine"]);
    }
    let step = said["functions"].as_array().unwrap().iter().find(|f| f["method"] == "arrays_step").unwrap();
    // The innermost loop that multiplies four lanes and stores them: the loops around it
    // hold it too.
    let scaled = loops_of(step["machine"].as_str().unwrap())
        .into_iter()
        .filter(|turn| {
            turn.iter().any(|op| op.starts_with("fmul.4s")) && turn.iter().any(|op| op.starts_with("str q"))
        })
        .min_by_key(Vec::len)
        .expect("a wide loop that multiplies");
    assert_eq!(scaled.len(), 5, "{scaled:?}");
}

/// A loop of `wind.cs` before and after the change `fusion.inspect` hints at: the gust
/// asked of the engine inside the loop, and asked once before it.
const GUSTY: &str = "using Coldwave;

[FusionCompile]
public static class Wind
{
    public static void Step(float dt, DriftColumns drift)
    {
        for (int i = 0; i < drift.Rows; i++)
        {
            float gust = (float)Tuning.Get(\"gust\");
            drift.Vx[i] += gust * dt;
        }
    }
}
";

const ASKED_ONCE: &str = "using Coldwave;

[FusionCompile]
public static class Wind
{
    public static void Step(float dt, DriftColumns drift)
    {
        float gust = (float)Tuning.Get(\"gust\");
        for (int i = 0; i < drift.Rows; i++)
        {
            drift.Vx[i] += gust * dt;
        }
    }
}
";

/// `frost serve` of a game, asked one line at a time.
struct Served(std::process::Child, std::io::BufReader<std::process::ChildStdout>);

impl Served {
    fn of(game: &std::path::Path) -> Self {
        let cache = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_cache");
        let mut child = Command::new(env!("CARGO_BIN_EXE_frost"))
            .args(["serve", game.to_str().unwrap()])
            .env("FROST_CACHE", cache)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("frost serve runs");
        let out = std::io::BufReader::new(child.stdout.take().unwrap());
        Served(child, out)
    }

    fn ask(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        use std::io::{BufRead, Write};
        let line = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.0.stdin.as_mut().unwrap(), "{line}").unwrap();
        let mut answer = String::new();
        self.1.read_line(&mut answer).unwrap();
        serde_json::from_str(&answer).unwrap()
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        let _ = self.0.wait();
    }
}

/// The loop an agent runs: `fusion.inspect` says a loop goes one row at a time
/// because it asks the engine, and what to change; the change is made in the file; the
/// same ask, with nothing else done, says the loop goes four rows at a time, and the call
/// is said at its new line. A game with no C# answers empty lists.
#[test]
fn an_agent_asks_why_a_loop_is_one_row_at_a_time_changes_it_and_sees_it_go_wide() {
    let _one = ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("fusion_inspect_wind");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("game.toml"),
        "scene = \"scene.toml\"\nscripts = [\"wind.cs\"]\n[components]\nDrift = { vx = 0.0, vy = 0.0 }\n[tuning]\ngust = 2.0\n",
    )
    .unwrap();
    fs::write(folder.join("scene.toml"), "[leaf]\nDrift = { vx = 1.0, vy = 0.0 }\n").unwrap();
    fs::write(folder.join("wind.cs"), GUSTY).unwrap();
    let mut served = Served::of(&folder.join("game.toml"));
    let asked = serde_json::json!({"script": "wind.cs", "method": "Step"});
    let before = served.ask("fusion.inspect", asked.clone());
    let result = &before["result"];
    assert_eq!(result["scripts"], serde_json::json!(["wind.cs"]), "{before}");
    let lane = &result["loops"][0];
    assert_eq!((lane["line"].as_u64(), lane["rows_at_a_time"].as_u64()), (Some(8), Some(1)), "{before}");
    assert_eq!(lane["why"], "one row at a time: it asks the engine", "{before}");
    assert!(lane["next"].as_str().unwrap().contains("before the loop"), "{before}");
    let call = &result["calls"][0];
    assert_eq!((call["line"].as_u64(), call["call"].as_str()), (Some(10), Some("Tuning.Get")), "{before}");
    assert_eq!(
        (call["instructions"].is_null(), call["measured_on"].as_str()),
        (true, Some("not measured")),
        "{before}"
    );
    // The hint taken: the gust asked once, before the loop.
    fs::write(folder.join("wind.cs"), ASKED_ONCE).unwrap();
    let after = served.ask("fusion.inspect", asked);
    let result = &after["result"];
    let lane = &result["loops"][0];
    assert_eq!((lane["line"].as_u64(), lane["rows_at_a_time"].as_u64()), (Some(9), Some(4)), "{after}");
    // Machine code's module, as a desktop export makes it: its rows cut into chunks too.
    assert_eq!(lane["why"], "four rows at a time, on threads in chunks of 4,096 rows", "{after}");
    assert!(lane["next"].is_null(), "{after}");
    assert_eq!(result["calls"][0]["line"].as_u64(), Some(8), "{after}");
    // A script Fusion does not compile is refused with the code of a bad parameter.
    let wrong = served.ask("fusion.inspect", serde_json::json!({"script": "storm.cs"}));
    assert!(wrong["error"]["message"].as_str().unwrap_or_default().contains("E0413"), "{wrong}");
    drop(served);
    // A game in Luau: nothing for Fusion, said as empty lists.
    let mut luau = Served::of(&root().join("fixtures/2d/game.toml"));
    let none = luau.ask("fusion.inspect", serde_json::json!({}));
    assert_eq!(none["result"]["loops"], serde_json::json!([]), "{none}");
    assert_eq!(none["result"]["calls"], serde_json::json!([]), "{none}");
}
