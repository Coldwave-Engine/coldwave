//! The engine's library for C#, `Maths` and `Hash` (`dotnet/lib/`), from a script. Built
//! and run only with the `dotnet` feature, on a machine that has the .NET SDK:
//! `cargo test -p frost_script --features dotnet --test csharp_library`.
#![cfg(feature = "dotnet")]

use std::collections::BTreeMap;

use frost_core::{Data, DataKey, InputFrame, InputMap, Schema, Value, World};
use frost_script::{CsharpHost, ScriptError, ScriptHost};

/// A world of six things at awkward places.
fn world() -> World {
    let mut world = World::new();
    let transform = world
        .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))
        .unwrap();
    for (x, y) in [(0.0, -0.0), (1.5, -7.25), (-3.0, 3.0), (1e-30, 1e30), (-250.0, 0.1), (0.3, 0.7)] {
        let thing = world.spawn();
        world.insert(thing, transform).unwrap();
        world.set(thing, transform, "x", Value::F32(x)).unwrap();
        world.set(thing, transform, "y", Value::F32(y)).unwrap();
    }
    world
}

/// A host with `source` as `name` in a world of its own: compiled, or why it was not.
fn settled(name: &str, source: &str) -> Result<(CsharpHost, World), ScriptError> {
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load(name, source)?;
    host.settle(&mut world)?;
    Ok((host, world))
}

/// The world after `source` stepped it sixty times as `name`.
fn stepped(name: &str, source: &str) -> World {
    let (mut host, mut world) = settled(name, source).unwrap_or_else(|error| panic!("{error}"));
    for _ in 0..60 {
        host.step(&mut world, 1.0 / 60.0).unwrap();
    }
    world
}

/// The numbers the world keeps under a script's name, each by its bits.
fn numbers(world: &World, script: &str) -> BTreeMap<String, u64> {
    let Some(Data::Table(fields)) = world.state(script) else { panic!("`{script}` keeps nothing") };
    let number = |(key, value): &(DataKey, Data)| match (key, value) {
        (DataKey::Text(key), Data::Number(number)) => Some((key.to_string(), number.to_bits())),
        _ => None,
    };
    fields.iter().filter_map(number).collect()
}

const KEPT: &str = r#"
using Coldwave;

[State]
public struct Game
{
    public int Turns;
    public int Bits;
    public int Wide;
}
"#;

/// Every bit of a `double` into a hash, by arithmetic that is in Fusion and exact: halved
/// or doubled until it is between 2^31 and 2^32, its whole part is the top 32 of its 53
/// digits and what is left, times 2^21, the other 21; then how often it was halved, and
/// its sign (a zero's too). A sum would let one result's last digit fade into the next.
const FOLD: &str = "    static uint Fold(uint hash, double number)
    {
        double size = number < 0.0 ? -number : number;
        int halved = 0;
        while (size >= 4294967296.0 && halved < 1100) { size *= 0.5; halved++; }
        while (size < 2147483648.0 && size > 0.0 && halved > -1100) { size *= 2.0; halved--; }
        uint top = (uint)size;
        uint rest = (uint)((size - top) * 2097152.0);
        hash = (hash * 16777619u) ^ top;
        hash = (hash * 16777619u) ^ rest;
        return (hash * 16777619u) ^ ((uint)(halved + 2048) * 2u + (1.0 / number < 0.0 ? 1u : 0u));
    }
";

/// The step through the library, whole.
fn calls() -> String {
    CALLS.replace("FOLD", FOLD)
}

/// A step through the library: every result into the world, or into a hash the script keeps.
const CALLS: &str = r#"
[FusionCompile]
public static class Go
{
    public static void Step(float dt, ref Game game, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++)
        {
            float x = transform.X[i], y = transform.Y[i];
            float a = Maths.Clamp(x + dt, -2f, 2f);
            float b = Maths.Lerp(a, y, 0.25f) + Maths.Sign(y) * Maths.Min(x, y) - Maths.Max(a, 0.5f);
            float c = Maths.Smooth(-1f, 1f, b) + Maths.Remap(a, -2f, 2f, 0f, 10f) + Maths.Radians(y) - Maths.Degrees(a * 0.01f);
            uint h = Hash.Of(i, game.Turns) ^ Hash.Of(i) ^ Hash.Of(new Thing { Place = i + 1, Uses = 2 });
            transform.X[i] = a + Hash.Unit(game.Turns, i) - 0.5f;
            transform.Y[i] = Maths.Clamp(c, -1000f, 1000f);
            uint wide = Fold((uint)game.Wide, Maths.Lerp((double)b, c, 0.5));
            game.Wide = (int)Fold(Fold(wide, Maths.Clamp((double)x, -1.0, 1.0)), Maths.Sign((double)y));
            game.Bits = (int)Hash.Of(game.Bits, (int)h + Maths.Clamp(i - 2, 0, 3) + Maths.Sign(i - 1) + Maths.Min(i, 2) * Maths.Max(i, 2));
        }
        game.Turns++;
    }

FOLD}
"#;

/// The same step with every call written out as the arithmetic it stands for.
const WRITTEN: &str = r#"
[FusionCompile]
public static class Go
{
    static uint Mix(int value)
    {
        uint bits = (uint)value + 0x9E3779B9u;
        bits ^= bits >> 16;
        bits *= 0x7FEB352Du;
        bits ^= bits >> 15;
        bits *= 0x846CA68Bu;
        bits ^= bits >> 16;
        return bits;
    }

    public static void Step(float dt, ref Game game, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++)
        {
            float x = transform.X[i], y = transform.Y[i];
            float a = x + dt < -2f ? -2f : x + dt;
            a = a > 2f ? 2f : a;
            float b = (a + (y - a) * 0.25f) + (y > 0f ? 1f : y < 0f ? -1f : 0f) * (y < x ? y : x) - (0.5f > a ? 0.5f : a);
            float t = (b - -1f) / (1f - -1f);
            t = t < 0f ? 0f : t;
            t = t > 1f ? 1f : t;
            float c = t * t * (3f - 2f * t) + (0f + (a - -2f) * (10f - 0f) / (2f - -2f)) + y * (float)(3.141592653589793 / 180.0)
                - a * 0.01f * (float)(180.0 / 3.141592653589793);
            uint h = Mix((int)(Mix(i) ^ (uint)game.Turns)) ^ Mix(i) ^ Mix((int)(Mix(i + 1) ^ 2u));
            transform.X[i] = a + (int)(Mix((int)(Mix(game.Turns) ^ (uint)i)) >> 8) * (1f / 16777216f) - 0.5f;
            transform.Y[i] = c < -1000f ? -1000f : c > 1000f ? 1000f : c;
            double held = x;
            held = held < -1.0 ? -1.0 : held > 1.0 ? 1.0 : held;
            uint wide = Fold((uint)game.Wide, (double)b + ((double)c - (double)b) * 0.5);
            game.Wide = (int)Fold(Fold(wide, held), y > 0f ? 1.0 : y < 0f ? -1.0 : 0.0);
            int kept = i - 2 < 0 ? 0 : i - 2 > 3 ? 3 : i - 2;
            int sum = (int)h + kept + (i - 1 > 0 ? 1 : i - 1 < 0 ? -1 : 0) + (2 < i ? 2 : i) * (2 > i ? 2 : i);
            game.Bits = (int)Mix((int)(Mix(game.Bits) ^ (uint)sum));
        }
        game.Turns++;
    }

FOLD}
"#;

#[test]
fn a_fusion_class_that_calls_the_library_reaches_the_world_of_the_arithmetic_written_out() {
    let (calls, written) = (calls(), WRITTEN.replace("FOLD", FOLD));
    let called = stepped("library.cs", &format!("{KEPT}{calls}"));
    let by_hand = stepped("library.cs", &format!("{KEPT}{written}"));
    assert_eq!(called.checksum(), by_hand.checksum(), "{:?}", numbers(&called, "library.cs"));
    // It did something: sixty turns, and two hashes that are not where they began.
    let kept = numbers(&called, "library.cs");
    assert_eq!(f64::from_bits(kept["Turns"]), 60.0);
    assert!(kept["Wide"] != 0 && kept["Bits"] != 0 && kept["Wide"] != kept["Bits"], "{kept:?}");
    // The hash sees what a sum would not: a zero with the other sign, once, for one thing.
    let other = written.replace("y < 0f ? -1.0 : 0.0", "y < 0f ? -1.0 : (double)y");
    assert_ne!(written, other);
    let other = stepped("library.cs", &format!("{KEPT}{other}"));
    assert_ne!(numbers(&other, "library.cs")["Wide"], kept["Wide"]);
    // Outside a marked class it is the same library and the same numbers.
    let unmarked = stepped("library.cs", &format!("{KEPT}{}", calls.replace("[FusionCompile]", "")));
    assert_eq!(unmarked.checksum(), called.checksum());
}

#[test]
fn the_systems_own_of_the_same_name_is_still_refused_and_the_sentence_names_the_librarys() {
    // `Min`, `Max`, `Clamp` and `Sign` of the numbers Fusion has are in Fusion now (every machine
    // computes them alike, and the step stops where .NET throws); of a `byte` they are not.
    let systems = calls().replace("Maths.Min(x, y)", "System.Math.Min((byte)1, (byte)2)");
    let error = settled("refused.cs", &format!("{KEPT}{systems}")).err().expect("it is refused");
    assert_eq!((error.code(), error.line()), ("E0309", Some(21)), "{error}");
    let said = "E0309 refused.cs line 21: the script did not compile: CW100: calling `Math.Min` (`Maths.Min` is the engine's own, and the same everywhere) is not in Fusion, the part of C# that runs with no .NET under it: `System.Math.Min((byte)1, (byte)2)`.";
    assert!(error.to_string().starts_with(said), "{error}");
}

#[test]
fn a_scripts_own_type_with_a_name_of_the_library_is_an_error_on_its_line() {
    // C# alone would take the script's `Hash` for every `Hash.Of` here, and say nothing.
    let own = "using Coldwave;

public static class Hash
{
    public static uint Of(int value) => 7u;
}

public static class Go
{
    public static void Step(float dt, TransformColumns transform)
    {
        transform.X[0] = Hash.Of(3);
    }
}
";
    let error = settled("own.cs", own).err().expect("it is refused");
    assert_eq!((error.code(), error.line()), ("E0309", Some(3)), "{error}");
    let said = "E0309 own.cs line 3: the script did not compile: CW102: `Hash` is the name of the engine's own `Coldwave.Hash`, which every script is given: a type of the script's with that name would be taken for it without a word. Give the script's type another name.";
    assert!(error.to_string().starts_with(said), "{error}");
    // Inside a class of the script's it is that class's own business, and the compiler says
    // whose `Maths` has no `Clamp`.
    let inside = calls().replace("[FusionCompile]", "").replace(
        "public static void Step",
        "struct Maths { public int Kept; }\n\n    public static void Step",
    );
    let error =
        settled("inside.cs", &format!("{KEPT}{inside}")).err().expect("its own `Maths` has no `Clamp`");
    let said = error.to_string();
    assert!(
        said.contains("CS0117: 'Go.Maths' does not contain a definition for 'Clamp'")
            && !said.contains("CW102"),
        "{said}"
    );
}

/// The library's own text as a script would write it, so that it is held to Fusion as a
/// script is: under its own name the engine's files are not checked, being the engine's.
/// Its class is given another name, as a script's own must have.
/// What the engine carries out itself (`[Engine]`, a line each) is left out: it is not in
/// Fusion, and a script may not carry the mark.
fn as_a_script(text: &str) -> String {
    assert!(text.contains("namespace Coldwave\n") && text.contains("[FusionCompile]"));
    let written: Vec<&str> = text.lines().filter(|line| !line.trim_start().starts_with("[Engine]")).collect();
    let held = written
        .join("\n")
        .replace("namespace Coldwave\n", "namespace Held\n")
        .replace("public static class ", "public static class Held");
    format!("using Coldwave;\n{held}\n")
}

#[test]
fn the_library_is_itself_in_fusion() {
    let step =
        "public static class Go { public static void Step(float dt, TransformColumns transform) { } }\n";
    let maths = include_str!("../dotnet/lib/Maths.cs");
    // Eight of its methods are the engine's to carry out, and every other one is held: the
    // eight that are musl's in C# among them (`Musl.cs`, held to the `libm` crate bit for bit
    // by `fusion_oracle/musl.rs`).
    assert_eq!(maths.matches("[Engine] public static unsafe double ").count(), 8);
    assert_eq!(maths.matches(") => Musl.").count(), 8);
    assert_eq!(
        maths.matches("public static ").count() - 1,
        as_a_script(maths).matches("public static ").count() - 1 + 8
    );
    for (name, text) in [("maths", maths), ("hash", include_str!("../dotnet/lib/Hash.cs"))] {
        let script = format!("{}{step}", as_a_script(text));
        settled(&format!("held_{name}.cs"), &script)
            .map(drop)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        // And the check can fail: one call of the system's in it is refused on its line.
        let broken = script.replacen(" => ", " => System.MathF.Sinh(1f) > 2f ? default : ", 1);
        let error = settled(&format!("broken_{name}.cs"), &broken).err().expect("it is refused");
        assert!(error.to_string().contains("CW100: calling `MathF.Sinh`"), "{name}: {error}");
    }
}

/// Every bit of a result into a hash, in each language: one result that differs in its
/// last digit anywhere is a different hash, where a sum would let it fade.
const LUAU_MIX: &str = "
local bits = buffer.create(8)
local function mix(hash, number)
    buffer.writef64(bits, 0, number)
    hash = bit32.bxor(bit32.mul(hash, 16777619), buffer.readu32(bits, 0))
    return bit32.bxor(bit32.mul(hash, 16777619), buffer.readu32(bits, 4))
end
";
const SHARP_MIX: &str = "    static double Mix(double hash, double number)
    {
        ulong bits = System.BitConverter.DoubleToUInt64Bits(number);
        uint mixed = ((uint)hash * 16777619u) ^ (uint)bits;
        return (mixed * 16777619u) ^ (uint)(bits >> 32);
    }
";

/// Luau's own of each, on numbers both languages make with the same exact arithmetic:
/// five hundred a step, `t` passing through 1 every sixty-four.
const LUAU: &str = "
function step(dt)
    local n = state.N or 0
    for i = 0, 499 do
        local k = n * 500 + i
        local x, y, t = k * 0.0037 - 50.0, 7.0 / (k + 1) - 2.0, (k % 64) / 32
        state.Min = mix(state.Min or 0, math.min(x, y))
        state.Max = mix(state.Max or 0, math.max(x, y))
        state.Clamp = mix(state.Clamp or 0, math.clamp(x, -1.5, y + 4))
        state.Sign = mix(state.Sign or 0, math.sign(y) + math.sign(x * 0))
        state.Lerp = mix(state.Lerp or 0, math.lerp(x, y, t))
        state.Remap = mix(state.Remap or 0, math.map(x, -5, 70, y, 3))
        state.Radians = mix(state.Radians or 0, math.rad(x * 57))
        state.Degrees = mix(state.Degrees or 0, math.deg(y))
    end
    state.N = n + 1
end
";

const TWIN: &str = r#"
using Coldwave;

[State]
public struct Game
{
    public int N;
    public double Min;
    public double Max;
    public double Clamp;
    public double Sign;
    public double Lerp;
    public double Remap;
    public double Radians;
    public double Degrees;
}

public static class Go
{
MIX
    public static void Step(float dt, ref Game game, TransformColumns transform)
    {
        for (int i = 0; i < 500; i++)
        {
            int k = game.N * 500 + i;
            double x = k * 0.0037 - 50.0, y = 7.0 / (k + 1) - 2.0, t = (k % 64) / 32.0;
            game.Min = Mix(game.Min, Maths.Min(x, y));
            game.Max = Mix(game.Max, Maths.Max(x, y));
            game.Clamp = Mix(game.Clamp, Maths.Clamp(x, -1.5, y + 4.0));
            game.Sign = Mix(game.Sign, Maths.Sign(y) + Maths.Sign(x * 0.0));
            game.Lerp = Mix(game.Lerp, Maths.Lerp(x, y, t));
            game.Remap = Mix(game.Remap, Maths.Remap(x, -5.0, 70.0, y, 3.0));
            game.Radians = Mix(game.Radians, Maths.Radians(x * 57.0));
            game.Degrees = Mix(game.Degrees, Maths.Degrees(y));
        }
        game.N += 1;
    }
}
"#;

#[test]
fn the_double_ones_give_the_very_bits_of_luaus_own() {
    // The class is not marked: its hash takes a number's bits apart, which is not in what Fusion compiles.
    // That the library is the same in a marked class is the first test of this file.
    let sharp = stepped("twin.cs", &TWIN.replace("MIX\n", SHARP_MIX));
    let mut world = world();
    let mut host = ScriptHost::new();
    host.load("twin", &format!("{LUAU_MIX}{LUAU}")).unwrap();
    let map = InputMap::new();
    for _ in 0..60 {
        host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    }
    let (sharp, luau) = (numbers(&sharp, "twin.cs"), numbers(&world, "twin"));
    assert_eq!(sharp, luau);
    // Eight hashes and the count, over 30,000 numbers each, `t` being 1 in 468 of them.
    assert_eq!(sharp.len(), 9, "{sharp:?}");
    let apart: std::collections::BTreeSet<&u64> = sharp.values().collect();
    assert_eq!(apart.len(), 9, "{sharp:?}");
}

/// Luau's own of each of the fifteen it has of what the engine carries out, over a spread: angles from -50
/// to 61 and the same a hundred thousand times as far, powers of numbers small and large.
/// Every bit of every result goes into its function's hash, so one result that differs in
/// its last digit anywhere in the thirty thousand is a different world.
const LUAU_ENGINES: &str = "

function step(dt)
    local n = state.N or 0
    for i = 0, 499 do
        local k = n * 500 + i
        local x, y = k * 0.0037 - 50.0, 7.0 / (k + 1) - 2.0
        local far = x * 100000.0
        state.Sin = mix(mix(state.Sin or 0, math.sin(x)), math.sin(far))
        state.Cos = mix(mix(state.Cos or 0, math.cos(x)), math.cos(far))
        state.Tan = mix(state.Tan or 0, math.tan(x))
        state.Atan2 = mix(state.Atan2 or 0, math.atan2(y, x))
        state.Exp = mix(mix(state.Exp or 0, math.exp(y)), math.exp(x * 0.125))
        state.Log = mix(state.Log or 0, math.log(k + 0.5))
        state.Pow = mix(mix(state.Pow or 0, math.pow(k * 0.01 + 0.5, y)), math.pow(2.0, x * 0.125))
        local unit, small = (k % 2001) / 1000 - 1, x * 0.125
        state.Asin = mix(state.Asin or 0, math.asin(unit))
        state.Acos = mix(state.Acos or 0, math.acos(unit))
        state.Atan = mix(mix(state.Atan or 0, math.atan(x)), math.atan(far))
        state.Sinh = mix(state.Sinh or 0, math.sinh(small))
        state.Cosh = mix(state.Cosh or 0, math.cosh(small))
        state.Tanh = mix(state.Tanh or 0, math.tanh(small))
        state.Log2 = mix(state.Log2 or 0, math.log(k + 0.5, 2))
        state.Log10 = mix(state.Log10 or 0, math.log10(k + 0.5))
    end
    state.N = n + 1
end
";

const TWIN_ENGINES: &str = r#"
using Coldwave;

[State]
public struct Game
{
    public int N;
    public double Sin;
    public double Cos;
    public double Tan;
    public double Atan2;
    public double Exp;
    public double Log;
    public double Pow;
    public double Asin;
    public double Acos;
    public double Atan;
    public double Sinh;
    public double Cosh;
    public double Tanh;
    public double Log2;
    public double Log10;
}

public static class Go
{
MIX
    public static void Step(float dt, ref Game game, TransformColumns transform)
    {
        for (int i = 0; i < 500; i++)
        {
            int k = game.N * 500 + i;
            double x = k * 0.0037 - 50.0, y = 7.0 / (k + 1) - 2.0;
            double far = x * 100000.0;
            game.Sin = Mix(Mix(game.Sin, Maths.Sin(x)), Maths.Sin(far));
            game.Cos = Mix(Mix(game.Cos, Maths.Cos(x)), Maths.Cos(far));
            game.Tan = Mix(game.Tan, Maths.Tan(x));
            game.Atan2 = Mix(game.Atan2, Maths.Atan2(y, x));
            game.Exp = Mix(Mix(game.Exp, Maths.Exp(y)), Maths.Exp(x * 0.125));
            game.Log = Mix(game.Log, Maths.Log(k + 0.5));
            game.Pow = Mix(Mix(game.Pow, Maths.Pow(k * 0.01 + 0.5, y)), Maths.Pow(2.0, x * 0.125));
            double unit = (k % 2001) / 1000.0 - 1, small = x * 0.125;
            game.Asin = Mix(game.Asin, Maths.Asin(unit));
            game.Acos = Mix(game.Acos, Maths.Acos(unit));
            game.Atan = Mix(Mix(game.Atan, Maths.Atan(x)), Maths.Atan(far));
            game.Sinh = Mix(game.Sinh, Maths.Sinh(small));
            game.Cosh = Mix(game.Cosh, Maths.Cosh(small));
            game.Tanh = Mix(game.Tanh, Maths.Tanh(small));
            game.Log2 = Mix(game.Log2, Maths.Log2(k + 0.5));
            game.Log10 = Mix(game.Log10, Maths.Log10(k + 0.5));
        }
        game.N += 1;
    }
}
"#;

#[test]
fn what_the_engine_carries_out_itself_gives_the_very_bits_of_luaus_own() {
    // Both under one name, so that the two worlds are the same world or they are not: the
    // checksum covers what a script keeps.
    let sharp = stepped("angles.cs", &TWIN_ENGINES.replace("MIX\n", SHARP_MIX));
    let mut world = world();
    let mut host = ScriptHost::new();
    host.load("angles.cs", &format!("{LUAU_MIX}{LUAU_ENGINES}")).unwrap();
    let map = InputMap::new();
    for _ in 0..60 {
        host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
    }
    let (kept, luau) = (numbers(&sharp, "angles.cs"), numbers(&world, "angles.cs"));
    assert_eq!(kept, luau);
    assert_eq!(sharp.checksum(), world.checksum());
    // Fifteen hashes and the count, and no two hashes the same.
    assert_eq!(kept.len(), 16, "{kept:?}");
    let apart: std::collections::BTreeSet<&u64> = kept.values().collect();
    assert_eq!((apart.len(), f64::from_bits(kept["N"])), (16, 60.0), "{kept:?}");
}

#[test]
fn the_cube_root_luau_has_none_of_is_the_engines_own_routine_to_the_bit() {
    let script = "using Coldwave;\n\n[State]\npublic struct Game\n{\n    public double Cbrt;\n}\n\npublic static class Go\n{\n    public static void Step(float dt, ref Game game, TransformColumns transform)\n    {\n        for (int k = 0; k < 30000; k++)\n        {\n            ulong bits = System.BitConverter.DoubleToUInt64Bits(Maths.Cbrt(k * 0.0037 - 50.0));\n            uint mixed = ((uint)game.Cbrt * 16777619u) ^ (uint)bits;\n            game.Cbrt = (mixed * 16777619u) ^ (uint)(bits >> 32);\n        }\n    }\n}\n";
    let (mut host, mut world) = settled("root.cs", script).unwrap_or_else(|error| panic!("{error}"));
    host.step(&mut world, 0.1).unwrap();
    let mut hash = 0u32;
    for k in 0..30000 {
        let bits = libm::cbrt(f64::from(k) * 0.0037 - 50.0).to_bits();
        hash = (hash.wrapping_mul(16_777_619) ^ bits as u32).wrapping_mul(16_777_619) ^ (bits >> 32) as u32;
    }
    assert_eq!(numbers(&world, "root.cs")["Cbrt"], f64::from(hash).to_bits());
}

/// A step that asks the engine for a sine.
const ASKS: &str = "using Coldwave;

[FusionCompile]
public static class Go
{
    public static void Step(float dt, TransformColumns transform)
    {
        transform.X[0] = (float)Maths.Sin(1.0);
    }
}
";

/// Since Fusion's modules ask the engine (docs/fusion-native.md, "Calls into the engine"),
/// a marked class may: under .NET it is the engine's sine, as in a class without the mark.
#[test]
fn a_fusion_class_may_ask_the_engine_for_its_maths() {
    for source in [ASKS.to_owned(), ASKS.replace("[FusionCompile]\n", "\n")] {
        let (mut host, mut world) = settled("asks.cs", &source).unwrap_or_else(|error| panic!("{error}"));
        host.step(&mut world, 0.1).unwrap();
        let transform = world.component("Transform").unwrap();
        let first = world.entities(transform).next().unwrap();
        // The engine's sine of 1, to the last bit of a `float`.
        assert_eq!(world.get(first, transform, "x").unwrap(), Value::F32(0.841_470_96));
    }
}

/// A `[FusionCompile]` step beside a class that is not Fusion's and asks the world for a
/// field by its name, which the engine's generator answers with a handle in place of the call.
const BESIDE_A_HANDLE: &str = r#"
using Coldwave;

public static class Asks
{
    public static double Where(Thing thing) => World.Get(thing, "Transform", "x");
}

[FusionCompile]
public static class Go
{
    public static void Step(float dt, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++) transform.X[i] += dt;
    }
}
"#;

#[test]
fn a_script_with_a_handle_in_it_is_compiled_to_a_fusion_module() {
    let (host, _) = settled("handle.cs", BESIDE_A_HANDLE).unwrap_or_else(|error| panic!("{error}"));
    let game = host.fusion().unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(game.descriptions.len(), 1);
    assert_eq!(&game.bytes[..4], b"\0asm");
}

/// Nothing of a script's assembly is `[ThreadStatic]`. .NET 11.0.100 loses what a thread
/// keeps for an assembly that can be unloaded once other threads unload theirs, and writes
/// it over other objects: run each on a thread of its own, the tests of `csharp.rs` that
/// let a script's code go beside a script with static fields brought its collector down
/// in about one run of ten (`SIGSEGV` in `gc_heap::plan_phase` or `mark_phase`) while the
/// library kept two such fields (docs/fusion-native.md, "Static fields").
#[test]
fn nothing_the_engine_writes_into_a_script_is_kept_by_thread() {
    let dotnet = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("dotnet");
    // The library each script is compiled with, and what writes the rest of its code.
    let written =
        ["Generator.cs", "Handles.cs", "Written.cs", "Fusion.Kept.cs"].map(|name| dotnet.join(name));
    let library: Vec<_> =
        std::fs::read_dir(dotnet.join("lib")).unwrap().map(|entry| entry.unwrap().path()).collect();
    assert!(library.len() > 20, "the engine's C# library was not found");
    for file in library.into_iter().chain(written) {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            assert!(!code.contains("ThreadStatic"), "{}:{}: {line}", file.display(), at + 1);
        }
    }
}

/// The engine answers a script on the thread it runs it on, while it runs it: a call from
/// a thread the script started is refused in the engine's words, before and after one
/// of the step's own. A script that makes a thread is refused as it compiles (CW111), so
/// this one reaches .NET's threads by reflection, where no compiler looks.
#[test]
fn a_call_from_a_thread_of_the_script_s_own_is_refused() {
    let source = r#"
using System;
using Coldwave;
public static class Other
{
    public static void Step(float dt)
    {
        World.Spawn("Transform");
        string said = "answered";
        Action work = () =>
        {
            try { World.Spawn("Transform"); }
            catch (Exception e) { said = e.Message; }
        };
        Type threads = Type.GetType("System.Threading.Thread")!;
        Type start = Type.GetType("System.Threading.ThreadStart")!;
        object thread = Activator.CreateInstance(threads, Delegate.CreateDelegate(start, work.Target, work.Method))!;
        threads.GetMethod("Start", Type.EmptyTypes)!.Invoke(thread, null);
        threads.GetMethod("Join", Type.EmptyTypes)!.Invoke(thread, null);
        World.Spawn("Transform");
        throw new Exception(said);
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    let mut made = CsharpHost::new();
    let refused = made
        .load(
            "other.cs",
            &source.replace(
                "Type threads",
                "var made = new System.Threading.Thread(() => { });\n        Type threads",
            ),
        )
        .and_then(|()| made.settle(&mut self::world()));
    assert!(refused.as_ref().is_err_and(|error| error.to_string().contains("CW111")), "{refused:?}");
    host.load("other.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let error = host.step(&mut world, 0.1).unwrap_err().to_string();
    assert!(error.contains("not from a thread of the script's own"), "{error}");
}
