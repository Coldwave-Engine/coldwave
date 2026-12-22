//! One not-a-number: what a C# step leaves in a column it may write is the one quiet
//! not-a-number, whatever its compiler and processor made, and a column it only read is
//! as it was. Which columns a script may write is found from its syntax
//! (`dotnet/Written.cs`), erring towards writing.
#![cfg(feature = "dotnet")]
use frost_core::{Schema, Value, World};
use frost_script::CsharpHost;

/// With the sign, with a payload, and a signalling one.
const ODD: [u32; 3] = [0xffc0_0000, 0x7fc0_1234, 0xffa0_0001];
const ODD64: u64 = 0xfff8_0000_0000_0001;

fn world() -> World {
    let mut world = World::new();
    let body = world
        .declare(
            Schema::new("Body")
                .field("x", Value::F32(0.0))
                .field("vx", Value::F32(1.0))
                .field("far", Value::F64(0.0))
                .field("seen", Value::F64(0.0)),
        )
        .unwrap();
    for _ in 0..200 {
        let thing = world.spawn();
        world.insert(thing, body).unwrap();
    }
    for (name, rows) in [("x", [0, 70, 199]), ("vx", [3, 64, 130])] {
        let mut column = world.column_f32_mut(body, name).unwrap();
        for (row, bits) in rows.into_iter().zip(ODD) {
            column.set(row, f32::from_bits(bits));
        }
    }
    for name in ["far", "seen"] {
        world.column_f64_mut(body, name).unwrap().set(5, f64::from_bits(ODD64));
    }
    world
}

/// The bits of the rows that were given odd not-a-numbers, after one step of `script`:
/// of `x`, of `vx`, and row 5 of `far` and of `seen`.
fn stepped(script: &str) -> ([u32; 3], [u32; 3], u64, u64) {
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("main.cs", script).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let body = world.component("Body").unwrap();
    let bits = |name: &str, rows: [usize; 3]| {
        rows.map(|row| world.column_f32(body, name).unwrap().at(row).to_bits())
    };
    let wide = |name: &str| world.column_f64(body, name).unwrap().at(5).to_bits();
    // Nothing but a not-a-number is touched: a row that was a number is the step's number.
    assert_eq!(world.column_f32(body, "vx").unwrap().at(1), 1.0);
    (bits("x", [0, 70, 199]), bits("vx", [3, 64, 130]), wide("far"), wide("seen"))
}

const ONE: [u32; 3] = [0x7fc0_0000; 3];
const ONE64: u64 = 0x7ff8_0000_0000_0000;

/// A step that writes `x` and `far`, and reads `vx` and `seen`, also through a method it
/// hands its columns to.
const STEP: &str = r#"
using Coldwave;
public static class Main {
    static double Look(BodyColumns body, int row) => body.Seen[(row)] + body.Vx.Length;
    public static void Step(float dt, BodyColumns body) {
        for (int i = 0; i < body.Rows; i++) {
            body.X[i] = body.X[i] + (body.Vx[i]) * dt;
            body.Far[i] -= Look(body, i) * 0.0;
        }
    }
}
"#;

#[test]
fn what_a_step_may_write_has_one_not_a_number_and_what_it_only_read_is_as_it_was() {
    let (x, vx, far, seen) = stepped(STEP);
    assert_eq!((x, far), (ONE, ONE64), "written: {x:08x?} {far:016x}");
    assert_eq!((vx, seen), (ODD, ODD64), "only read: {vx:08x?} {seen:016x}");
    // The rows of `x` that took a not-a-number from `vx` are the one too.
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("main.cs", STEP).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let body = world.component("Body").unwrap();
    let x = world.column_f32(body, "x").unwrap();
    assert_eq!([x.at(3).to_bits(), x.at(64).to_bits(), x.at(130).to_bits()], ONE);
    assert_eq!(x.at(1), 0.5);
}

#[test]
fn a_column_a_script_could_write_some_other_way_counts_as_written() {
    let with =
        |line: &str| STEP.replace("        for (int i", &format!("        {line}\n        for (int i"));
    // Each of these could reach `vx` (or everything) for writing; none of them writes.
    for (line, all) in [
        ("var held = body.Vx; if (held.Length < 0) return;", false),
        ("ref float first = ref body.Vx[0]; if (first > 1e30f) return;", false),
        ("if (Hand(body.Vx) < 0) return;", false),
        ("if (body.X[0..2].Length != 2) return;", true),
    ] {
        let script = with(line).replace(
            "static double Look",
            "static int Hand(System.Span<float> span) => span.Length;\n    static double Look",
        );
        let (x, vx, far, seen) = stepped(&script);
        assert_eq!((x, vx, far), (ONE, ONE, ONE64), "`{line}`");
        assert_eq!(seen, if all { ONE64 } else { ODD64 }, "`{line}`");
    }
}

/// Four rows read into one of .NET's vectors are read, and the same span handed to anything
/// else may be written: a `Vector128` of the script's own, or a vector's `CopyTo`.
#[test]
fn four_rows_read_into_a_vector_are_only_read() {
    let with = |line: &str| {
        STEP.replace("using Coldwave;", "using System.Runtime.Intrinsics;\nusing Coldwave;")
            .replace("        for (int i", &format!("        {line}\n        for (int i"))
    };
    let read = "if (Vector128.Create(body.Vx.Slice(4))[0] > 1e30f) return;";
    let (x, vx, far, seen) = stepped(&with(read));
    assert_eq!((x, vx, far, seen), (ONE, ODD, ONE64, ODD64));
    let (_, vx, ..) = stepped(&with("Vector128.Create(1f).CopyTo(body.Vx.Slice(4)); body.Vx[1] = 1f;"));
    assert_eq!(vx, ONE, "written by `CopyTo`");
    let own = with(read).replace(
        "public static class Main",
        "public static class Vector128 { public static float[] Create(System.Span<float> span) => new float[1]; }\npublic static class Main",
    );
    let (_, vx, ..) = stepped(&own);
    assert_eq!(vx, ONE, "a `Vector128` of the script's own");
}

/// A number's bits are read by the engine's rule on .NET's routes as in Fusion
/// (docs/fusion-native.md, "Reading the bits"): the one not-a-number's for odd ones, every way `BitConverter` reads
/// them, Fusion's own and the bytes and the `Half` Fusion has not. Taken as a delegate, a
/// reading would be .NET's own: refused (CW110).
#[test]
fn a_number_s_bits_are_the_one_not_a_number_s_for_any_not_a_number() {
    const READS: &str = r#"using System;
using Coldwave;
public static class Main
{
    public static void Step(float dt, BodyColumns body)
    {
        double odd = body.Seen[5];
        float oddf = body.Vx[3];
        Span<byte> into = stackalloc byte[8];
        BitConverter.TryWriteBytes(into, -odd);
        body.Far[0] = BitConverter.ToInt64(BitConverter.GetBytes(odd), 0);
        body.Far[1] = BitConverter.ToInt32(BitConverter.GetBytes(oddf), 0);
        body.Far[2] = BitConverter.ToInt64(into);
        body.Far[3] = BitConverter.HalfToInt16Bits((Half)oddf);
        body.Far[6] = BitConverter.DoubleToInt64Bits(-1.5 * body.Vx[1]) == unchecked((long)0xBFF8000000000000UL) && BitConverter.GetBytes(-0f)[3] == 0x80 ? 1 : 0;
        body.Far[4] = BitConverter.DoubleToUInt64Bits(odd) == (ulong)BitConverter.DoubleToInt64Bits(-odd) ? BitConverter.SingleToInt32Bits(-oddf) : 0;
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("main.cs", READS).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let body = world.component("Body").unwrap();
    let far = &world.column_f64(body, "far").unwrap().to_vec()[..5];
    assert_eq!(
        far,
        [ONE64 as i64 as f64, f64::from(ONE[0]), ONE64 as i64 as f64, f64::from(0x7e00), f64::from(ONE[0])]
    );
    let taken = "using System;\nusing Coldwave;\npublic static class Main\n{\n    public static void Step(float dt) { Func<double, long> bits = BitConverter.DoubleToInt64Bits; }\n}\n";
    let mut host = CsharpHost::new();
    let refused = match host.load("main.cs", taken) {
        Err(error) => error.to_string(),
        Ok(()) => host.settle(&mut world).unwrap_err().to_string(),
    };
    assert!(refused.contains("CW110") || refused.contains("taken as a delegate"), "{refused}");
}
