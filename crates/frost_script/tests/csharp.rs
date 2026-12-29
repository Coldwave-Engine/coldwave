//! C# scripts against a world. Built and run only with the `dotnet` feature, on a
//! machine that has the .NET SDK: `cargo test -p frost_script --features dotnet --test csharp`.
#![cfg(feature = "dotnet")]

use frost_core::{ComponentId, Data, DataKey, Entity, Schema, Value, World};
use frost_script::CsharpHost;

#[path = "csharp/coroutines.rs"]
mod coroutines;
#[path = "csharp/jobs.rs"]
mod jobs;
#[path = "csharp/joins.rs"]
mod joins;
#[path = "csharp/parallel.rs"]
mod parallel;
#[path = "csharp/skip.rs"]
mod skip;
#[path = "csharp/statics.rs"]
mod statics;

const RIGHT: &str = r#"
using Coldwave;

public static class Mover
{
    public static void Step(float dt, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++) transform.X[i] += 60f * dt;
    }
}
"#;

fn world() -> (World, frost_core::ComponentId, frost_core::Entity) {
    let mut world = World::new();
    let transform = world
        .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))
        .unwrap();
    let thing = world.spawn();
    world.insert(thing, transform).unwrap();
    (world, transform, thing)
}

#[test]
fn a_script_compiled_as_it_is_saved_is_the_compile_its_reload_finds_and_says_it_took() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("saved.cs", RIGHT).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let before = world.checksum();

    // Saved: compiled at once, on a thread of the watch's, before the game asks.
    let other = RIGHT.replace("transform.X[i] += 60f * dt", "transform.X[i] -= 60f * dt");
    let saved =
        std::thread::scope(|scope| scope.spawn(|| CsharpHost::compile_saved("saved.cs", &other)).join())
            .unwrap()
            .expect("the game compiled a script now, so a saved one is compiled with what it was");
    host.reload("saved.cs", &other).unwrap();
    assert_eq!(host.compile_took(), Some(saved), "the reload found it compiled and says how long that took");
    assert_eq!(world.checksum(), before, "a reload writes nothing to the world");
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(world.get(thing, transform, "x").unwrap(), Value::F32(0.0), "the saved code runs");

    // What does not compile is not kept: the reload compiles it and says why, as ever.
    let broken = other.replace("60f * dt;", "60f * dt");
    assert_eq!(CsharpHost::compile_saved("saved.cs", &broken), None);
    let error = host.reload("saved.cs", &broken).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(8)), "{error}");
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(world.get(thing, transform, "x").unwrap(), Value::F32(-30.0), "the code before runs on");
}

#[test]
fn a_step_moves_a_thing_through_spans_and_a_reload_keeps_the_game() {
    let (mut world, transform, thing) = world();
    let x = |world: &World| world.get(thing, transform, "x").unwrap();
    let mut host = CsharpHost::new();
    host.load("mover.cs", RIGHT).unwrap();
    host.settle(&mut world).unwrap();
    for _ in 0..60 {
        host.step(&mut world, 1.0 / 60.0).unwrap();
    }
    let before = world.checksum();
    assert_eq!(x(&world), Value::F32(60.0 * (1.0f32 / 60.0) * 60.0), "sixty steps to the right");

    // The same script going the other way and up: the thing is where it was, and goes on from there.
    let other = RIGHT
        .replace("transform.X[i] += 60f * dt", "{ transform.X[i] -= 60f * dt; transform.Y[i] += 30f * dt; }");
    host.reload("mover.cs", &other).unwrap();
    assert_eq!(world.checksum(), before, "a reload writes nothing to the world");
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(x(&world), Value::F32(30.0));
    assert_eq!(world.get(thing, transform, "y").unwrap(), Value::F32(15.0));
    assert!(host.warnings().is_empty(), "{:?}", host.warnings());

    // Code that does not compile is refused with its line, and the code before it runs on.
    let broken = other.replace("transform.Y[i] += 30f * dt;", "transform.Y[i] += 30f * dt");
    let error = host.reload("mover.cs", &broken).unwrap_err();
    assert_eq!((error.code(), error.script(), error.line()), ("E0309", "mover.cs", Some(8)), "{error}");
    assert_eq!(
        error.to_string(),
        "E0309 mover.cs line 8: the script did not compile: CS1002: ; expected. Fix that line and save it again."
    );
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(x(&world), Value::F32(0.0));

    // A script that throws stops the step with the line it threw at.
    let throws = RIGHT.replace("transform.X[i] += 60f * dt;", "transform.X[i + 1] = 0;");
    host.reload("mover.cs", &throws).unwrap();
    let error = host.step(&mut world, 0.5).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0302", Some(8)), "{error}");
    assert_eq!(
        error.to_string(),
        "E0302 mover.cs line 8: IndexOutOfRangeException: Index was outside the bounds of the array."
    );

    // A step that takes a component the game has not.
    let stranger = RIGHT.replace("TransformColumns", "GhostColumns");
    let error = host.reload("mover.cs", &stranger).unwrap_err();
    assert_eq!(error.code(), "E0309", "{error}");
}

const KEEPS: &str = r#"
using Coldwave;

[State]
public struct Game
{
    public int Steps;
    public float Timer;
    public bool Late;
    public double Sum = 0.5;
    public Game() { }
}

public static class Counter
{
    public static void Step(float dt, ref Game game, TransformColumns transform)
    {
        game.Steps += 1;
        game.Timer += dt;
        game.Late = game.Steps > 2;
        game.Sum += game.Sum;
        transform.X[0] = game.Steps;
    }
}
"#;

/// What the world keeps under a script's name, as `Key=value` in the table's order.
fn kept(world: &World, script: &str) -> String {
    let Some(Data::Table(fields)) = world.state(script) else { return "nothing".to_owned() };
    let field = |(key, value): &(DataKey, Data)| match (key, value) {
        (DataKey::Text(key), Data::Number(number)) => format!("{key}={number}"),
        (DataKey::Text(key), Data::Bool(on)) => format!("{key}={on}"),
        other => format!("{other:?}"),
    };
    fields.iter().map(field).collect::<Vec<_>>().join(" ")
}

#[test]
fn what_a_script_keeps_is_in_the_world_and_outlives_its_code() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("counter.cs", KEEPS).unwrap();
    host.settle(&mut world).unwrap();
    assert_eq!(kept(&world, "counter.cs"), "Late=false Steps=0 Sum=0.5 Timer=0", "before any step");
    assert!(host.kinds("counter.cs").is_empty(), "every value it keeps is a plain one");
    for _ in 0..3 {
        host.step(&mut world, 0.25).unwrap();
    }
    assert_eq!(kept(&world, "counter.cs"), "Late=true Steps=3 Sum=4 Timer=0.75");
    assert_eq!(world.get(thing, transform, "x").unwrap(), Value::F32(3.0));

    // The world put back is the game put back: the script has no other memory.
    let (then, sum) = (world.clone(), world.checksum());
    host.step(&mut world, 0.25).unwrap();
    host.step(&mut world, 0.25).unwrap();
    assert_ne!(world.checksum(), sum);
    world = then;
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(kept(&world, "counter.cs"), "Late=true Steps=4 Sum=8 Timer=1");

    // Saved with a field more and a field fewer: the others are kept, by name.
    let other = KEEPS
        .replace("public float Timer;", "public int Bonus = 7;")
        .replace("game.Timer += dt;", "game.Bonus += 1;");
    let sum = world.checksum();
    host.reload("counter.cs", &other).unwrap();
    assert_eq!(world.checksum(), sum, "a reload writes nothing to the world");
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(kept(&world, "counter.cs"), "Bonus=8 Late=true Steps=5 Sum=16");

    // A step that throws keeps nothing of what it did to the struct.
    let throws = other.replace("transform.X[0] = game.Steps;", "transform.X[9] = game.Steps;");
    host.reload("counter.cs", &throws).unwrap();
    let error = host.step(&mut world, 0.25).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0302", Some(22)), "{error}");
    assert_eq!(kept(&world, "counter.cs"), "Bonus=8 Late=true Steps=5 Sum=16");

    // A field the world cannot keep is refused where it is declared, and the code before runs on.
    let text =
        other.replace("public bool Late;", "public string Late;").replace("game.Late = game.Steps > 2;", "");
    let error = host.reload("counter.cs", &text).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(9)), "{error}");
    assert_eq!(
        error.to_string(),
        "E0309 counter.cs line 9: the script did not compile: CW001: `Late` of `Game` is a `string`, and a script keeps only `bool`, `int`, `uint`, `float`, `double` and `Thing` between steps, a `List<>` of `bool`, `int`, `uint`, `float` or `double`, and a struct whose every field is a public `bool`, `int`, `uint`, `float` or `double`. Fix that line and save it again."
    );
    let plain = other.replace("[State]", "");
    let error = host.reload("counter.cs", &plain).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(16)), "{error}");
    assert!(error.to_string().contains("make it a struct marked `[State]`"), "{error}");
    // A game from before r335 says `using Ven;`: its `[State]` binds to nothing, and the
    // error says which `using` to write rather than to mark what is marked.
    let old_name = other.replace("using Coldwave;", "using Ven;");
    let error = host.reload("counter.cs", &old_name).unwrap_err();
    assert_eq!(error.code(), "E0309", "{error}");
    assert!(
        error.to_string().contains("write `using Coldwave;` at the top of the file that declares `Game`"),
        "{error}"
    );
    assert!(host.warnings().is_empty(), "{:?}", host.warnings());
}

const LISTS: &str = r#"
using System.Collections.Generic;
using Coldwave;

[State]
public struct Game
{
    public int Steps;
    public List<int> Path;
    public List<float> Heat;
    public List<bool> Seen;
    public List<double> Far;
    public List<uint> Ids;
}

public static class Lists
{
    public static void Step(float dt, ref Game game)
    {
        game.Steps += 1;
        game.Path.Add(game.Steps * 3 - 40);
        game.Heat.Add(0.1f * game.Steps);
        game.Seen.Add(game.Steps % 2 == 0);
        game.Far.Add(game.Steps == 2 ? -0.0 : 1e300 * game.Steps);
        game.Ids.Add(4000000000u + (uint)game.Steps);
        if (game.Steps == 30) game.Path.RemoveRange(0, 25);
        if (game.Steps == 31) game.Seen = null;
    }
}
"#;

/// The same lists kept by a Luau script: what the world keeps of a list is one thing.
const LISTS_LUAU: &str = r#"
state.Steps, state.Path, state.Seen, state.Far, state.Ids = 0, {}, {}, {}, {}
function step(dt)
    state.Steps += 1
    table.insert(state.Path, state.Steps * 3 - 40)
    table.insert(state.Seen, state.Steps % 2 == 0)
    table.insert(state.Far, if state.Steps == 2 then -0 else 1e300 * state.Steps)
    table.insert(state.Ids, 4000000000 + state.Steps)
    if state.Steps == 30 then
        local rest = {}
        table.move(state.Path, 26, 30, 1, rest)
        state.Path = rest
    end
    if state.Steps == 31 then state.Seen = {} end
end
"#;

/// One field of what the world keeps under a script's name.
fn kept_field(world: &World, script: &str, field: &str) -> Data {
    let Some(Data::Table(fields)) = world.state(script) else { panic!("`{script}` keeps nothing") };
    let found = fields.iter().find(|(key, _)| matches!(key, DataKey::Text(key) if key == field));
    found.unwrap_or_else(|| panic!("`{script}` keeps no `{field}`")).1.clone()
}

#[test]
fn lists_of_numbers_and_truths_are_kept_in_the_world_as_a_luau_script_keeps_them() {
    let mut world = World::new();
    let mut host = CsharpHost::new();
    host.load("lists.cs", LISTS).unwrap();
    host.settle(&mut world).unwrap();
    for field in ["Path", "Heat", "Seen", "Far", "Ids"] {
        assert_eq!(kept_field(&world, "lists.cs", field), Data::empty(), "{field} before any step");
    }
    let mut luau = frost_script::ScriptHost::new();
    let mut beside = World::new();
    luau.load("lists", LISTS_LUAU).unwrap();
    let map = frost_core::InputMap::new();
    let both = |host: &mut CsharpHost,
                world: &mut World,
                luau: &mut frost_script::ScriptHost,
                beside: &mut World| {
        host.step(world, 0.25).unwrap();
        luau.step(beside, &frost_core::InputFrame::new(1, &map), &map, 0.25).unwrap();
        for field in ["Steps", "Path", "Seen", "Far", "Ids"] {
            assert_eq!(kept_field(world, "lists.cs", field), kept_field(beside, "lists", field), "{field}");
        }
    };
    // Past twelve, which is how many numbers of a list cross in one call; and a zero's sign.
    for _ in 0..14 {
        both(&mut host, &mut world, &mut luau, &mut beside);
    }
    let heat: Vec<(DataKey, Data)> = (1..=14)
        .map(|step| (DataKey::Number(f64::from(step)), Data::Number(f64::from(0.1_f32 * step as f32))))
        .collect();
    assert_eq!(
        kept_field(&world, "lists.cs", "Heat"),
        Data::Table(heat.into()),
        "a float as the double it is"
    );

    // The world put back is the lists put back, and played on it comes to the same world:
    // through a list cut short (step 30) and one let go (step 31, kept as an empty list).
    let (then, mut sums) = (world.clone(), Vec::new());
    for _ in 14..33 {
        both(&mut host, &mut world, &mut luau, &mut beside);
        sums.push(world.checksum());
    }
    assert_eq!(kept_field(&world, "lists.cs", "Path"), kept_field(&beside, "lists", "Path"));
    let Data::Table(path) = kept_field(&world, "lists.cs", "Path") else { panic!("a list") };
    assert_eq!(path.len(), 8, "five were left at step 30, and three more since");
    world = then;
    let again: Vec<u64> = (14..33)
        .map(|_| {
            host.step(&mut world, 0.25).unwrap();
            world.checksum()
        })
        .collect();
    assert_eq!(again, sums);

    // New code with a list more keeps the others, by name; a step that throws keeps
    // nothing of what it did to a list.
    let more = LISTS.replace("public List<uint> Ids;", "public List<uint> Ids; public List<int> New;");
    let sum = world.checksum();
    host.reload("lists.cs", &more).unwrap();
    assert_eq!(world.checksum(), sum, "a reload writes nothing to the world");
    let ids = kept_field(&world, "lists.cs", "Ids");
    let throws = more.replace("game.Steps += 1;", "game.Ids.Clear(); game.New[3] = 1;");
    host.reload("lists.cs", &throws).unwrap();
    assert_eq!(host.step(&mut world, 0.25).unwrap_err().code(), "E0302");
    assert_eq!(kept_field(&world, "lists.cs", "Ids"), ids);
    host.reload("lists.cs", &more).unwrap();
    host.step(&mut world, 0.25).unwrap();
    assert_eq!(kept_field(&world, "lists.cs", "New"), Data::empty());
    let Data::Table(now) = kept_field(&world, "lists.cs", "Ids") else { panic!("a list") };
    assert_eq!(now.len(), 34);

    // A kept list starts empty: one made with something in it is refused.
    let filled = LISTS.replace("public List<uint> Ids;", "public List<uint> Ids = new() { 7 };");
    let error = host.reload("lists.cs", &filled).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(13)), "{error}");
    assert!(error.to_string().contains("a kept list starts empty"), "{error}");
    // A list of anything else is refused where it is declared.
    for (other, said) in [
        ("List<string>", "a `System.Collections.Generic.List<string>`"),
        ("List<Thing>", "a `System.Collections.Generic.List<Coldwave.Thing>`"),
        ("List<List<int>>", "a `System.Collections.Generic.List<System.Collections.Generic.List<int>>`"),
        ("int[]", "a `int[]`"),
    ] {
        let error = host
            .reload("lists.cs", &LISTS.replace("public List<uint> Ids;", &format!("public {other} Ids;")))
            .unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0309", Some(13)), "{error}");
        let whole = format!("`Ids` of `Game` is {said}, and a script keeps only `bool`, `int`, `uint`, `float`, `double` and `Thing` between steps, a `List<>` of `bool`, `int`, `uint`, `float` or `double`, and a struct whose every field is a public `bool`, `int`, `uint`, `float` or `double`");
        assert!(error.to_string().contains(&whole), "{error}");
    }
}

const BOUNCE: &str = r#"
using Coldwave;

[State]
public struct Game
{
    public int Turns;
    public double Travelled;
}

[FusionCompile]
public static class Bounce
{
    const float Wall = 2f;

    static float Past(float x) => x > Wall ? x - Wall : 0f;

    public static void Step(float dt, ref Game game, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++)
        {
            transform.X[i] += 0.3f * dt * 7f;
            if (Past(transform.X[i]) > 0f)
            {
                transform.X[i] = Past(transform.X[i]) / 3f;
                game.Turns += 1;
            }
        }
        game.Travelled += 0.3 * dt * 7.0;
    }
}
"#;

#[test]
fn a_fusion_class_is_held_to_fusion_on_its_own_line() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("bounce.cs", BOUNCE).unwrap();
    host.settle(&mut world).unwrap();
    for _ in 0..40 {
        host.step(&mut world, 0.1).unwrap();
    }
    // It is ordinary C#, and steps under .NET like any script.
    // The same sum in Rust, and the print is the shortest that reads back to the very number.
    let travelled = (0..40).fold(0.0_f64, |sum, _| sum + 0.3 * f64::from(0.1_f32) * 7.0);
    assert_ne!(travelled, 8.4);
    assert_eq!(kept(&world, "bounce.cs"), format!("Travelled={travelled} Turns=4"));
    let before = world.get(thing, transform, "x").unwrap();

    // What is outside the subset is an error where it is written, and the code before runs on.
    let roots = BOUNCE.replace("0.3f * dt * 7f;", "System.MathF.Sinh(dt);");
    let error = host.reload("bounce.cs", &roots).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(22)), "{error}");
    assert_eq!(
        error.to_string(),
        "E0309 bounce.cs line 22: the script did not compile: CW100: calling `MathF.Sinh` (the system's own, which differs from one system to the next; what Fusion has of `Math` and `MathF` is the same everywhere: `Sqrt`, `Abs`, `Min`, `Max`, `Clamp`, `Sign`, `CopySign`, `Floor`, `Ceiling`, `Truncate`, `Round`, `FusedMultiplyAdd`, `Sin` and its kin) is not in Fusion, the part of C# that runs with no .NET under it: `System.MathF.Sinh(dt)`. Fix that line and save it again."
    );
    // A list and a dictionary of whole numbers are the step's arena's; a dictionary of float keys is not in Fusion.
    let lists = BOUNCE
        .replace("game.Turns += 1;", "var seen = new System.Collections.Generic.Dictionary<float, int>();");
    let error = host.reload("bounce.cs", &lists).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(26)), "{error}");
    assert!(
        error
            .to_string()
            .contains("CW100: a local of type `System.Collections.Generic.Dictionary<float, int>`"),
        "{error}"
    );
    // A static field is Fusion's (docs/fusion-native.md, "Static fields"); a
    // static property that keeps a value is not.
    for keeps in ["static float Wall { get; set; } = 2f;", "static float Wall { get; } = 2f;"] {
        let error = host.reload("bounce.cs", &BOUNCE.replace("const float Wall = 2f;", keeps)).unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0309", Some(14)), "{error}");
        assert!(error.to_string().contains("what it keeps is in the `[State]` struct"), "{error}");
    }
    host.step(&mut world, 0.1).unwrap();
    assert_ne!(world.get(thing, transform, "x").unwrap(), before, "the code before still steps");
    // One with code of its own is a method by another name.
    host.reload("bounce.cs", &BOUNCE.replace("const float Wall = 2f;", "static float Wall => 2f;")).unwrap();

    // In a class that is not marked, what is outside the subset is the author's own
    // business: all but the system's sine and its kin, which no script may call (CW104).
    host.reload("bounce.cs", &lists.replace("[FusionCompile]", "")).unwrap();
    assert!(host.warnings().is_empty(), "{:?}", host.warnings());
    let error = host.reload("bounce.cs", &roots.replace("[FusionCompile]", "")).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(22)), "{error}");
    assert!(
        error.to_string().contains(
            "CW104: `MathF.Sinh` is the system's own as `Math.Sinh` is, which gives different answers"
        ),
        "{error}"
    );
}

#[test]
fn the_old_mark_fusion_still_holds_a_class_to_fusion_and_is_warned_of() {
    // `[Fifth]`, the name `[FusionCompile]` had before the compiler was called Fusion, marks a
    // class the same way for one release: the same steps, the same refusals.
    let old = BOUNCE.replace("[FusionCompile]", "[Fifth]");
    let run = |source: &str| {
        let (mut world, _, _) = world();
        let mut host = CsharpHost::new();
        host.load("bounce.cs", source).unwrap();
        host.settle(&mut world).unwrap();
        for _ in 0..40 {
            host.step(&mut world, 0.1).unwrap();
        }
        (world.checksum(), kept(&world, "bounce.cs"), host)
    };
    let (new_sum, new_kept, host) = run(BOUNCE);
    assert!(host.warnings().is_empty(), "{:?}", host.warnings());
    let (old_sum, old_kept, mut host) = run(&old);
    assert_eq!((old_sum, old_kept), (new_sum, new_kept));
    // And it is said, once, on its line.
    let warned = "W0314 bounce.cs: line 11: `[Fifth]` is now `[FusionCompile]`; the old name works until the next release";
    assert_eq!(host.warnings(), [warned.to_owned()]);
    let roots = old.replace("0.3f * dt * 7f;", "System.MathF.Sinh(dt);");
    let error = host.reload("bounce.cs", &roots).unwrap_err();
    assert!(error.to_string().contains("CW100: calling `MathF.Sinh`"), "{error}");
    assert!(error.to_string().contains("is not in Fusion, the part of C#"), "{error}");
    assert_eq!(host.warnings(), [warned.to_owned()], "said once however often it is built");
}

#[test]
fn optimised_and_not_a_script_reaches_the_same_world() {
    // Scripts are compiled without the optimiser, so that an error names its own line;
    // a shipped game is compiled with it. If the two ever part, this says so.
    let run = |optimised: bool| {
        let (mut world, transform, _) = world();
        for at in 0..7 {
            let thing = world.spawn();
            world.insert(thing, transform).unwrap();
            world.set(thing, transform, "x", Value::F32(0.37 * at as f32)).unwrap();
        }
        let mut host = CsharpHost::new();
        host.optimised(optimised);
        host.load("twin.cs", BOUNCE).unwrap();
        host.settle(&mut world).unwrap();
        for step in 0..500 {
            host.step(&mut world, 1.0 / 60.0 + step as f32 * 1.0e-5).unwrap();
        }
        (world.checksum(), kept(&world, "twin.cs"))
    };
    let (plain, optimised) = (run(false), run(true));
    assert_eq!(plain, optimised);
    assert!(plain.1.contains("Turns="), "{}", plain.1);
}

/// Reads numbers from text and prints them, as a script that shows a score or reads a
/// level's line does.
const TEXT: &str = r#"
using Coldwave;

public static class Go
{
    public static void Step(float dt, TransformColumns transform)
    {
        transform.X[0] = float.Parse("0.5") + double.Parse("1e3").ToString().Length + (1.5f).ToString().Length;
        transform.Y[0] = $"{0.25f}|{-1234567.5}|{float.PositiveInfinity}|{float.NaN}" == "0.25|-1234567.5|Infinity|NaN" ? 1f : 0f;
    }
}
"#;

#[test]
fn a_number_is_read_from_text_and_printed_the_same_whatever_region_the_machine_is_set_to() {
    // On a machine whose region writes a decimal comma (this test was written on one) the
    // system's own way reads "0.5" as 5 and prints a half as "0,5". .NET is started with
    // invariant globalization (`sdk.rs`), which has one way for every thread: here on the
    // test's own, and on another that never ran C# before.
    fn told() -> (Value, Value) {
        let (mut world, transform, thing) = world();
        let mut host = CsharpHost::new();
        host.load("text.cs", TEXT).unwrap();
        host.settle(&mut world).unwrap();
        host.step(&mut world, 0.1).unwrap();
        (world.get(thing, transform, "x").unwrap(), world.get(thing, transform, "y").unwrap())
    }
    // A half, and the four letters of 1000, and the three of 1.5; and the printed line was right.
    let right = (Value::F32(7.5), Value::F32(1.0));
    assert_eq!(told(), right);
    assert_eq!(std::thread::spawn(told).join().unwrap(), right);
}

#[test]
fn two_worlds_stepped_on_two_threads_are_each_told_their_own_scripts_line() {
    // Each thread has a world and a script of its own, and each script stops on a line of
    // its own. Both stop at once, many times over: neither is ever told the other's line.
    let together = std::sync::Barrier::new(2);
    std::thread::scope(|threads| {
        for (name, pushed_down) in [("first.cs", 0), ("second.cs", 5)] {
            let together = &together;
            threads.spawn(move || {
                let stops = RIGHT.replace("transform.X[i] += 60f * dt;", "transform.X[i + 1] = 0;");
                let (mut world, _, _) = world();
                let mut host = CsharpHost::new();
                host.load(name, &format!("{}{stops}", "\n".repeat(pushed_down))).unwrap();
                host.settle(&mut world).unwrap();
                together.wait();
                for step in 0..2000 {
                    let error = host.step(&mut world, 0.5).unwrap_err();
                    let told = (error.code(), error.script(), error.line());
                    assert_eq!(told, ("E0302", name, Some(8 + pushed_down)), "step {step}: {error}");
                }
            });
        }
    });
}

#[test]
fn a_script_compiled_before_from_the_same_text_is_not_compiled_again() {
    // A name of its own, so that no other test compiles into its folder.
    let name = format!("compiled_once_{}.cs", std::process::id());
    let name = name.as_str();
    let base = std::env::var_os("FROST_CACHE").map_or_else(std::env::temp_dir, std::path::PathBuf::from);
    let folders = base.join("frost-csharp/scripts");
    // Each folder this script was compiled in, and when its folder of sources was last written.
    let made = || {
        let folders = std::fs::read_dir(folders.join("making")).unwrap().map(|folder| folder.unwrap().path());
        let of_this = folders.filter(|folder| folder.join("source").join(name).is_file());
        let when = |folder: std::path::PathBuf| (folder.metadata().unwrap().modified().unwrap(), folder);
        of_this.map(when).collect::<std::collections::BTreeSet<_>>()
    };
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load(name, RIGHT).unwrap();
    host.settle(&mut world.clone()).unwrap();
    let first = made();
    // The game started again: a new host, the same text.
    let mut again = CsharpHost::new();
    again.load(name, RIGHT).unwrap();
    again.settle(&mut world).unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(made(), first, "the library compiled before is the one loaded");
    again.step(&mut world, 1.0).unwrap();
    assert_eq!(world.get(thing, transform, "x").unwrap(), Value::F32(60.0), "and it runs");
    // Other text is compiled beside it, and the text it had before is there still.
    again.reload(name, &RIGHT.replace("60f", "30f")).unwrap();
    let both = made();
    assert!(both.len() == 2 && both.is_superset(&first), "a changed script is compiled: {both:?}");
    again.reload(name, RIGHT).unwrap();
    again.reload(name, &RIGHT.replace("60f", "30f")).unwrap();
    assert_eq!(made(), both, "a script saved as it once was is not");
    // What does not compile is not kept, and is asked of the compiler again.
    let wrong = RIGHT.replace("60f", "nothing");
    again.reload(name, &wrong).unwrap_err();
    let tried = made();
    again.reload(name, &wrong).unwrap_err();
    assert!(tried.len() == 3 && made().len() == 3 && made() != tried, "compiled again");
    drop(host);
}

#[test]
fn a_name_of_the_project_is_named_as_csharp_names_things_and_two_that_come_to_one_are_an_error() {
    // An underscore between words goes and the next letter is a capital; one in front
    // goes; a name that would then start with a digit keeps one in front.
    let script = r#"
using Coldwave;

public static class Names
{
    public static void Step(float dt, HitBoxColumns hit)
    {
        for (int i = 0; i < hit.Rows; i++) hit.TileH[i] += hit._2d[i] ? hit.Seen[i] : (int)hit.MoveX[i];
    }
}
"#;
    let declare = |clash: bool| {
        let mut world = World::new();
        let part = Schema::new("hit_box").field("move_x", Value::F32(7.0)).field("tile_h", Value::I32(1));
        let mut part = part.field("_2d", Value::Bool(false)).field("_seen", Value::I32(30));
        if clash {
            part = part.field("moveX", Value::F32(0.0));
        }
        let part = world.declare(part).unwrap();
        (world, part)
    };
    let (mut world, part) = declare(false);
    let (first, second) = (world.spawn(), world.spawn());
    world.insert(first, part).unwrap();
    world.insert(second, part).unwrap();
    world.set(second, part, "_2d", Value::Bool(true)).unwrap();
    let mut host = CsharpHost::new();
    host.load("names.cs", script).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.0).unwrap();
    assert_eq!(world.column_i32(part, "tile_h").unwrap().to_vec(), vec![8, 31]);

    let (mut world, _) = declare(true);
    let mut host = CsharpHost::new();
    host.load("names.cs", script).unwrap();
    let error = host.settle(&mut world).unwrap_err();
    assert_eq!(
        error.to_string(),
        "E0309 names.cs: the script did not compile: CW002: `move_x` and `moveX` of `hit_box` would both be `MoveX` in C#: rename one of them in the project."
    );
}

#[test]
fn a_scripts_symbols_name_the_games_own_file_when_the_host_knows_its_folder() {
    // What the compiler writes into the symbols as a file's name is what it gives a method
    // that asks who called it, so the script can say which name it was compiled under.
    let script = r#"
using Coldwave;

[State]
public struct Seen
{
    public int Length;
    public int Sum;
}

public static class Where
{
    static string File([System.Runtime.CompilerServices.CallerFilePath] string file = "") => file;

    public static void Step(float dt, ref Seen seen)
    {
        string file = File();
        seen.Length = file.Length;
        seen.Sum = 0;
        foreach (char letter in file) seen.Sum += letter;
    }
}
"#;
    let named = |folder: Option<&std::path::Path>| {
        let mut world = World::new();
        let mut host = CsharpHost::new();
        if let Some(folder) = folder {
            host.at(folder);
        }
        host.load("levels/where.cs", script).unwrap();
        host.settle(&mut world).unwrap();
        host.step(&mut world, 0.0).unwrap();
        kept(&world, "levels/where.cs")
    };
    let said = |file: &str| {
        let sum: u32 = file.encode_utf16().map(u32::from).sum();
        format!("Length={} Sum={sum}", file.encode_utf16().count())
    };
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("frost_csharp_named").join("my game");
    let real = std::path::absolute(&folder).unwrap().join("levels").join("where.cs");
    let real = real.to_string_lossy().replace('\\', "/");
    assert_eq!(named(Some(&folder)), said(&real), "the game's own file: {real}");
    // With no folder known, and for a folder the compiler's option cannot spell, the
    // name is the copy's: another file's, which does exist.
    let copy = named(None);
    assert_ne!(copy, said(&real));
    assert_eq!(named(Some(&folder.join("a=b"))), copy);
}

/// A script whose step writes `value`, worked out from a thing's `x`, into its `y`.
fn narrowing(value: &str) -> String {
    let head = "using System;\nusing Coldwave;\n\npublic enum Kind : byte { Low, High }\n\npublic static class Narrow\n{\n";
    let step = "    public static void Step(float dt, TransformColumns transform)\n    {\n        for (int i = 0; i < transform.X.Length; i++)\n";
    format!("{head}{step}            transform.Y[i] = {value};\n    }}\n}}\n")
}

#[test]
fn a_float_turned_straight_into_a_small_whole_number_is_refused_and_both_ways_through_an_int_load() {
    let (mut world, transform, thing) = world();
    let mut host = CsharpHost::new();
    host.load("narrow.cs", &narrowing("0f")).unwrap();
    host.settle(&mut world).unwrap();
    // One script for each way that is the same everywhere. Through an `int` the low bits
    // are kept; clamped as an `int` it stops at the nearest end. What each gives is one
    // number on every machine and every .NET: these are the numbers.
    let mut gives = |host: &mut CsharpHost, x: f32| {
        world.set(thing, transform, "x", Value::F32(x)).unwrap();
        host.step(&mut world, 0.1).map(|()| world.get(thing, transform, "y").unwrap())
    };
    let ways = [
        ("(byte)(int)transform.X[i]", [44.0, 255.0, 112.0, 56.0, 255.0, 0.0, 7.0]),
        ("(byte)Math.Clamp((int)transform.X[i], 0, 255)", [255.0, 0.0, 255.0, 0.0, 255.0, 0.0, 7.0]),
    ];
    for (way, numbers) in ways {
        host.reload("narrow.cs", &narrowing(way)).unwrap();
        for (x, number) in [300.7, -1.0, 70000.0, -200.0, 1e20, f32::NAN, 7.9].into_iter().zip(numbers) {
            assert_eq!(gives(&mut host, x).unwrap(), Value::F32(number), "`{way}` of {x}");
        }
    }
    // A `checked` one is left alone: out of range it stops the step, on every machine.
    host.reload("narrow.cs", &narrowing("checked((byte)transform.X[i])")).unwrap();
    assert_eq!(gives(&mut host, 200.9).unwrap(), Value::F32(200.0));
    let error = gives(&mut host, 300.0).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0302", Some(11)), "{error}");
    // So is a constant the type has: the compiler writes the number into the script.
    host.reload("narrow.cs", &narrowing("(byte)200.9f")).unwrap();
    assert_eq!(gives(&mut host, 0.0).unwrap(), Value::F32(200.0));

    // The conversion itself is an error where it is written, with both ways in the sentence.
    let mut refused = |value: &str| {
        let error = host.reload("narrow.cs", &narrowing(value)).unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0309", Some(11)), "{value}: {error}");
        error.to_string()
    };
    assert_eq!(
        refused("(byte)transform.X[i]"),
        "E0309 narrow.cs line 11: the script did not compile: CW101: `(byte)transform.X[i]` turns a `float` straight into a `byte`, and a value out of range then comes out differently from one .NET and one machine to the next. Write `(byte)(int)transform.X[i]` to keep the low bits, or `(byte)Math.Clamp((int)transform.X[i], 0, 255)` to stop at the nearest end: both are the same everywhere. Fix that line and save it again."
    );
    for (to, ends) in
        [("sbyte", "-128, 127"), ("short", "-32768, 32767"), ("ushort", "0, 65535"), ("char", "0, 65535")]
    {
        let said = refused(&format!("({to})(transform.X[i] * 2.0)"));
        let ways = format!(
            "`({to})(int)(transform.X[i] * 2.0)` to keep the low bits, or `({to})Math.Clamp((int)(transform.X[i] * 2.0), {ends})`"
        );
        assert!(
            said.contains(&format!(
                "CW101: `({to})(transform.X[i] * 2.0)` turns a `double` straight into a `{to}`"
            )),
            "{said}"
        );
        assert!(said.contains(&ways), "{said}");
    }
    // As wide as the machine's addresses: 32 bits in a browser and 64 anywhere else.
    for to in ["nint", "nuint"] {
        let said = refused(&format!("({to})transform.X[i]"));
        assert!(
            said.contains(&format!("CW101: `({to})transform.X[i]` turns a `float` straight into a `{to}`")),
            "{said}"
        );
        assert!(said.contains("Write `(long)transform.X[i]`, or `(int)transform.X[i]`"), "{said}");
    }
    // What is a byte underneath, a constant the type has not, and a sum: the same error.
    for value in [
        "(float)(Kind)transform.X[i]",
        "(byte?)transform.X[i] ?? 0",
        "unchecked((byte)300f)",
        "(short)-transform.X[i]",
    ] {
        assert!(refused(value).contains("CW101: "), "{value}");
    }
    assert!(refused("(short)-transform.X[i]").contains("`(short)(int)(-transform.X[i])`"));
    // The rule is not a script's to switch off. Told to say nothing of it, or of anything,
    // the compiler says it all the same, a line further down; and the attribute that would
    // silence it is an error of its own, on its line.
    for told in ["#pragma warning disable CW101", "#pragma warning disable"] {
        let error =
            host.reload("narrow.cs", &format!("{told}\n{}", narrowing("(byte)transform.X[i]"))).unwrap_err();
        assert_eq!((error.code(), error.line()), ("E0309", Some(12)), "{error}");
        assert!(error.to_string().contains("CW101: `(byte)transform.X[i]` turns a `float`"), "{error}");
    }
    let unheard = "[System.Diagnostics.CodeAnalysis.SuppressMessage(\"Coldwave\", \"CW101\")]\npublic static class Narrow";
    let silenced = narrowing("(byte)transform.X[i]").replace("public static class Narrow", unheard);
    let error = host.reload("narrow.cs", &silenced).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(6)), "{error}");
    assert!(error.to_string().contains("CW107: this attribute would silence `CW101`"), "{error}");
    // The other place C# makes the conversion: the type of a `foreach` variable.
    let each = "0f;\n        foreach (byte one in new float[] { transform.X[0] }) transform.Y[0] = one";
    let error = host.reload("narrow.cs", &narrowing(each)).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0309", Some(12)), "{error}");
    assert!(
        error.to_string().contains("CW101: `byte one` takes each `float` of the loop straight as a `byte`"),
        "{error}"
    );

    // A class held to Fusion never meets this error: it has none of the five types, and is
    // told so in Fusion's own words, on the same line.
    for value in ["(byte)transform.X[i]", "(char)transform.X[i]", "(short)(transform.X[i] * 2.0)", each] {
        let fusion = narrowing(value)
            .replace("public static class Narrow", "[FusionCompile]\npublic static class Narrow");
        let error = host.reload("narrow.cs", &fusion).unwrap_err();
        let said = error.to_string();
        assert!(said.contains("CW100: ") && !said.contains("CW101"), "{value}: {said}");
    }
    // And what the two ways are made of is in Fusion: a float to an `int`, as everywhere.
    let through = narrowing("(int)transform.X[i]")
        .replace("public static class Narrow", "[FusionCompile]\npublic static class Narrow");
    host.reload("narrow.cs", &through).unwrap();
    assert!(host.warnings().is_empty(), "{:?}", host.warnings());
}

#[test]
fn the_host_says_which_major_version_of_dotnet_its_scripts_run_on() {
    let (mut world, ..) = world();
    let mut host = CsharpHost::new();
    host.load("mover.cs", RIGHT).unwrap();
    host.settle(&mut world).unwrap();
    let major = CsharpHost::runtime().expect("a script was compiled, so .NET was started");
    assert!(major >= 10, "{major}");
    // Where the machine says which one that is: the runtimes installed under `DOTNET_ROOT`,
    // of which the newest is the one a host with the newest SDK starts.
    if let Some(root) = std::env::var_os("DOTNET_ROOT") {
        let runtimes = std::path::Path::new(&root).join("shared/Microsoft.NETCore.App");
        let installed = std::fs::read_dir(runtimes)
            .unwrap()
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.split('.').next()?.parse::<u32>().ok());
        assert_eq!(Some(major), installed.max());
    }
}

/// A C# script's work is counted: its engine calls and queued writes, the same
/// each step for the same work and more for more, so a slow C# step is told from a busy
/// machine as a Luau one is.
#[test]
fn a_csharp_script_s_work_is_counted_the_same_each_step_and_more_for_more() {
    let source = |writes: u32| {
        RIGHT.replace(
            "for (int i = 0; i < transform.X.Length; i++) transform.X[i] += 60f * dt;",
            &format!(
                "for (int i = 0; i < {writes}; i++) World.Set(transform.Thing(0), \"Transform\", \"y\", i);"
            ),
        )
    };
    let worked = |writes: u32| {
        let (mut world, _, _) = world();
        let mut host = CsharpHost::new();
        host.load("mover.cs", &source(writes)).unwrap();
        host.settle(&mut world).unwrap();
        frost_profile::end_frame();
        let mut each = Vec::new();
        for _ in 0..3 {
            host.step(&mut world, 1.0 / 60.0).unwrap();
            frost_profile::end_frame();
            let counters = frost_profile::last_frame().counters;
            let counted = |name: &str| counters.iter().find(|c| c.name == name).map_or(0, |c| c.value);
            assert_eq!(counted("csharp_work"), counted("csharp_work mover.cs"), "{counters:?}");
            each.push(counted("csharp_work"));
        }
        let rows = frost_profile::frame_rows(0, u64::MAX);
        assert_eq!(rows.last().unwrap().script_work, each[2], "a frame's script work holds C#'s");
        each
    };
    let (few, many) = (worked(10), worked(100));
    assert!(few[0] >= 10 && few.iter().all(|work| *work == few[0]), "{few:?}");
    assert!(many[0] >= 100 && many.iter().all(|work| *work == many[0]) && many[0] > few[0], "{many:?}");
}

/// Both lists a script hands the host, longer than one asking has room for: cut short, the
/// script would write what it keeps past the end of ours, and read columns nobody lent.
#[test]
fn a_script_that_takes_and_keeps_very_much_is_heard_to_the_end() {
    let long = |kind: &str, number: usize| format!("{kind}WithANameThatSaysAllThereIsToSayOfIt{number}");
    let many = 200;
    let mut world = World::new();
    let thing = world.spawn();
    let parts: Vec<ComponentId> = (0..many)
        .map(|n| {
            let part = world.declare(Schema::new(long("Part", n)).field("x", Value::F32(0.0))).unwrap();
            world.insert(thing, part).unwrap();
            part
        })
        .collect();
    let each = |line: &dyn Fn(usize) -> String| (0..many).map(line).collect::<Vec<_>>().join("\n");
    let source = format!(
        "using Coldwave;\n[State]\npublic struct Game\n{{\n{}\n}}\npublic static class All\n{{\n    \
         public static void Step(float dt, ref Game game{})\n    {{\n{}\n    }}\n}}\n",
        each(&|n| format!("    public int {};", long("Kept", n))),
        each(&|n| format!(", {}Columns part{n}", long("Part", n))),
        each(&|n| format!("        game.{} += {n}; part{n}.X[0] = {n};", long("Kept", n))),
    );
    let mut host = CsharpHost::new();
    host.load("all.cs", &source).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    for (n, part) in parts.into_iter().enumerate() {
        assert_eq!(world.get(thing, part, "x").unwrap(), Value::F32(n as f32), "part {n}");
        assert_eq!(kept_field(&world, "all.cs", &long("Kept", n)), Data::Number(n as f64), "kept {n}");
    }
}
