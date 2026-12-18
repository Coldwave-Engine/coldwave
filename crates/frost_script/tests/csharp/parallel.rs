//! The engine's `Parallel` under .NET (`dotnet/lib/Parallel.cs`): the same world at 1, 2, 4
//! and 8 threads as a plain `for`, the same stop at any number of them, and every way out of
//! a loop's own rows refused as the script compiles (CW111, `dotnet/Scripts.Threads.cs`).

use frost_core::{Schema, Value, World};
use frost_script::CsharpHost;

/// Rows of the body part: enough for every chunk of the most there are to hold several.
const ROWS: usize = 3_001;

fn bodies(rows: usize) -> World {
    let mut world = World::new();
    let body = world
        .declare(
            Schema::new("Body")
                .field("x", Value::F32(0.0))
                .field("vx", Value::F32(0.0))
                .field("heat", Value::F64(0.0)),
        )
        .unwrap();
    for row in 0..rows {
        let thing = world.spawn();
        world.insert(thing, body).unwrap();
        world.set(thing, body, "x", Value::F32(row as f32 * 0.37 - 400.0)).unwrap();
        world.set(thing, body, "vx", Value::F32((row % 17) as f32 - 8.0)).unwrap();
    }
    world
}

/// Every form the engine's `Parallel` has, with a body that calls the script's own methods,
/// writes a struct's element through its method, reads another column at another row, and
/// fills a list of its own. `FOR` is the loop's head, replaced by a plain `for` to compare.
const LOOPS: &str = r#"
using System;
using System.Collections.Generic;
using Coldwave;

public struct Spark
{
    public float X, V;
    public void Move(float dt) { V += -X * dt; X += V * dt; }
}

public static class Main
{
    static readonly Spark[] sparks = new Spark[777];
    static readonly double[] cooled = new double[3001];

    static float Swing(float x, float v)
    {
        for (int k = 0; k < 24; k++) x = MathF.Sqrt(x * x + 1f) * 0.5f + v * 0.001f;
        return x;
    }

    public static void Step(float dt, BodyColumns body)
    {
        PLAIN_ROWS
        Parallel.For(0, body.Rows, body, (i, b) =>
        {
            float swung = Swing(b.X[i], b.Vx[i]);
            var near = new List<float>();
            for (int k = 0; k < 3; k++) near.Add(b.X[(i + k) % b.Rows]);
            b.Vx[i] = swung + near[2] - near[0];
            b.Heat[i] = Maths.Sin(b.Heat[i] + b.X[i] * 0.01);
        });
        PLAIN_ELEMENTS
        Parallel.ForEach(sparks, (ref Spark s) => s.Move(dt));
        Parallel.For(0, cooled.Length, i => cooled[i] = cooled[i] * 0.5 + i * dt);
        for (int i = 0; i < body.Rows; i++) body.X[i] += body.Vx[i] * dt + (float)cooled[i % cooled.Length] * 1e-3f + sparks[i % sparks.Length].X;
    }
}
"#;

/// The same loops written as plain `for`s: what every thread count must give.
fn plain() -> String {
    LOOPS
        .replace("PLAIN_ROWS\n        Parallel.For(0, body.Rows, body, (i, b) =>\n        {", "var b = body;\n        for (int i = 0; i < body.Rows; i++)\n        {")
        .replace("        });\n        PLAIN_ELEMENTS\n        Parallel.ForEach(sparks, (ref Spark s) => s.Move(dt));\n        Parallel.For(0, cooled.Length, i => cooled[i] = cooled[i] * 0.5 + i * dt);",
            "        }\n        for (int k = 0; k < sparks.Length; k++) sparks[k].Move(dt);\n        for (int i = 0; i < cooled.Length; i++) cooled[i] = cooled[i] * 0.5 + i * dt;")
}

fn parallel() -> String {
    LOOPS.replace("        PLAIN_ROWS\n", "").replace("        PLAIN_ELEMENTS\n", "")
}

/// The world's checksum after each of `steps` steps of a script.
fn played(source: &str, steps: usize) -> Vec<u64> {
    let mut world = bodies(ROWS);
    let mut host = CsharpHost::new();
    host.load("main.cs", source).unwrap_or_else(|error| panic!("{error}"));
    host.settle(&mut world).unwrap();
    // The sparks start where a seed puts them, the same on every run.
    (0..steps)
        .map(|_| {
            host.step(&mut world, 1.0 / 60.0).unwrap_or_else(|error| panic!("{error}"));
            world.checksum()
        })
        .collect()
}

#[test]
fn a_parallel_loop_is_a_plain_for_at_one_two_four_and_eight_threads() {
    let parallel = parallel();
    assert!(!parallel.contains("PLAIN") && plain().contains("for (int k = 0; k < sparks.Length; k++)"));
    let want = played(&plain(), 30);
    for threads in [1, 2, 4, 8] {
        frost_script::script_threads(threads);
        assert_eq!(played(&parallel, 30), want, "{threads} threads");
    }
}

/// A body that throws at two rows: the step stops on its line for the lower one, whatever
/// the number of threads, and every chunk ran to its own first throw.
#[test]
fn a_loop_that_throws_stops_the_step_on_the_lowest_row_at_any_number_of_threads() {
    const THROWS: &str = r#"
using System;
using Coldwave;

public static class Main
{
    public static void Step(float dt, BodyColumns body)
    {
        Parallel.For(0, body.Rows, body, (i, b) =>
        {
            if (i == 2900) throw new InvalidOperationException("late " + i);
            if (i == 1234) throw new ArgumentException("early " + i);
            b.Vx[i] = i;
        });
    }
}
"#;
    let mut seen = Vec::new();
    for threads in [1, 2, 4, 8] {
        frost_script::script_threads(threads);
        let mut world = bodies(ROWS);
        let mut host = CsharpHost::new();
        host.load("main.cs", THROWS).unwrap();
        host.settle(&mut world).unwrap();
        let error = host.step(&mut world, 1.0 / 60.0).unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0302", Some(12)), "{threads} threads: {error}");
        assert!(error.to_string().contains("early 1234"), "{threads} threads: {error}");
        seen.push(world.checksum());
    }
    assert!(seen.windows(2).all(|two| two[0] == two[1]), "what the chunks wrote: {seen:?}");
}

/// Each way out of a loop's own rows, as a line in the body of
/// `Parallel.For(0, body.Rows, body, (i, b) => { ... })` or written in place of the loop,
/// and a piece of what CW111 says of it.
const REFUSED: &[(&str, &str)] = &[
    ("total += b.X[i];", "`total` is a local of the method around the loop"),
    ("Main.count++;", "`Main.count` is a static field"),
    ("b.Vx[i + 1] = 0;", "is not the loop's own element"),
    ("b.Vx[i] = b.Vx[i - 1];", "reads another row of `Vx`, which the loop writes"),
    ("cells[i] = cells[(i + 1) % cells.Length];", "while the loop writes one of that type"),
    ("hits.Add(i);", "`List.Add` is .NET's and may change what it is called on"),
    ("units[i].Hp -= 1;", "a field of an object reached through a reference"),
    ("Bump(i);", "calls a method that writes `cells[k]`"),
    ("b.Vx[i] = Input.Get(\"move\");", "`Input.Get` asks the engine"),
    ("lock (hits) { b.Vx[i] = 1; }", "`lock` in a parallel loop"),
    ("Parallel.For(0, 2, k => { });", "a `Parallel` inside a `Parallel`"),
    ("shout(i);", "cannot be seen into"),
    ("i = 0;", "the loop's own index"),
    // A coroutine or a job is its script's (`lib/ScriptOwn.cs`): never started on a loop's thread.
    ("Coroutine.Start(Wander());", "`Coroutine.Start` asks the engine"),
    ("Roam();", "`Main.Roam` starts a job"),
    ("Idle();", "`Main.Idle` starts a job"),
];

const REFUSING: &str = r#"
using System;
using System.Collections.Generic;
using Coldwave;

public sealed class Unit { public int Hp; }

public static class Main
{
    static int count;
    static readonly int[] cells = new int[8];
    static readonly Unit[] units = new Unit[8];
    static void Bump(int k) { cells[k] += 1; }

    public static void Step(float dt, BodyColumns body)
    {
        float total = 0;
        var hits = new List<int>();
        Action<int> shout = k => { };
        Parallel.For(0, body.Rows, body, (i, b) =>
        {
            LINE
        });
    }

    static System.Collections.IEnumerator Wander() { yield return null; }
    static async Job Roam() { await Wait.Steps(1); }
    static async Job Idle() { }
}
"#;

fn refusal(source: &str) -> String {
    let mut world = bodies(4);
    let mut host = CsharpHost::new();
    match host.load("main.cs", source) {
        Err(error) => error.to_string(),
        Ok(()) => match host.settle(&mut world) {
            Err(error) => error.to_string(),
            Ok(()) => "compiled".to_owned(),
        },
    }
}

#[test]
fn every_way_out_of_a_loop_s_own_rows_is_refused_with_what_to_write() {
    for (line, said) in REFUSED {
        let refused = refusal(&REFUSING.replace("LINE", line));
        assert!(refused.contains("CW111") && refused.contains(said), "`{line}`: {refused}");
        assert!(refused.contains("line 22") || line.contains("Bump"), "`{line}` on its own line: {refused}");
    }
    // What each iteration may do compiles: its own row, its own locals, what it made.
    for line in [
        "float own = b.X[i] * 2; b.Vx[i] = own;",
        "var mine = new int[3]; mine[2] = i; b.Vx[i] = mine[2] + b.X[(i + 1) % b.Rows];",
        "b.Heat[i] = Math.Sqrt(b.Heat[i]) + Maths.Cos(i);",
        "if (b.Vx[i] > 0) b.Vx[i] = -b.Vx[i];",
        "b.Vx[i] = cells[i % cells.Length] + units.Length;",
    ] {
        assert_eq!(refusal(&REFUSING.replace("LINE", line)), "compiled", "`{line}`");
    }
}

/// .NET's other ways onto threads are refused in every script, each with the engine's way.
#[test]
fn tasks_threads_async_and_dotnet_s_parallel_are_refused_with_the_engine_s_way() {
    for (written, said) in [
        ("var t = System.Threading.Tasks.Task.Run(() => 1);", "`Task.Run` would run on .NET's own threads"),
        ("System.Threading.Tasks.Parallel.For(0, 4, k => { });", "use the engine's, the same call (`Coldwave.Parallel.For`)"),
        ("var t = new System.Threading.Thread(() => { });", "`new Thread` would run on .NET's own threads"),
        ("System.Threading.ThreadPool.QueueUserWorkItem(_ => { });", "`ThreadPool.QueueUserWorkItem`"),
        ("System.Func<System.Threading.Tasks.Task> f = async () => { await System.Threading.Tasks.Task.Yield(); };", "`async` and `await`"),
    ] {
        let source = format!("using Coldwave;\npublic static class Main\n{{\n    public static void Step(float dt)\n    {{\n        {written}\n    }}\n}}\n");
        let refused = refusal(&source);
        assert!(refused.contains("CW111") && refused.contains(said), "`{written}`: {refused}");
    }
}

/// How much faster a heavy loop is on more threads, with the machine's load: run by hand,
/// `cargo test --release -p frost_script --features dotnet --test csharp -- --ignored parallel_speed --nocapture`.
#[test]
#[ignore = "a measurement: run by hand"]
fn parallel_speed() {
    const HEAVY: &str = r#"
using System;
using Coldwave;

public static class Main
{
    static float Swing(float x, float v)
    {
        for (int k = 0; k < 400; k++) x = MathF.Sqrt(x * x + 1f) * 0.5f + v * 1e-4f;
        return x;
    }

    public static void Step(float dt, BodyColumns body)
    {
        Parallel.For(0, body.Rows, body, (i, b) => b.Vx[i] = Swing(b.X[i], b.Vx[i]));
    }
}
"#;
    println!(
        "load before: {}; {} cores",
        load(),
        std::thread::available_parallelism().map_or(0, usize::from)
    );
    let rows = 100_000;
    let mut sums = Vec::new();
    for threads in [1, 2, 4, 8] {
        frost_script::script_threads(threads);
        let mut world = bodies(rows);
        let mut host = CsharpHost::new();
        host.load("main.cs", HEAVY).unwrap();
        host.settle(&mut world).unwrap();
        for _ in 0..3 {
            host.step(&mut world, 1.0 / 60.0).unwrap();
        }
        let mut times = Vec::new();
        for _ in 0..15 {
            let start = std::time::Instant::now();
            host.step(&mut world, 1.0 / 60.0).unwrap();
            times.push(start.elapsed().as_secs_f64() * 1e3);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{threads} threads: median {:.2} ms a step ({rows} rows, 400 square roots a row)",
            times[times.len() / 2]
        );
        sums.push(world.checksum());
    }
    println!("load after: {}", load());
    assert!(sums.windows(2).all(|two| two[0] == two[1]), "{sums:?}");
}

/// The machine's load averages, as `sysctl` gives them.
fn load() -> String {
    std::process::Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}
