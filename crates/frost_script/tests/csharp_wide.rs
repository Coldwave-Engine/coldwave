//! Regression tests for double and unsigned component fields.
#![cfg(feature = "dotnet")]
use frost_core::{Schema, Value, World};
use frost_script::CsharpHost;

#[test]
fn double_and_uint_columns_state_and_calls_keep_their_precision() {
    let mut world = World::new();
    let part = world
        .declare(Schema::new("Probe").field("x", Value::F64(-0.0)).field("word", Value::U32(u32::MAX)))
        .unwrap();
    let e = world.spawn();
    world.insert(e, part).unwrap();
    let mut host = CsharpHost::new();
    host.load(
        "wide.cs",
        r#"
using Coldwave;
[State] public struct Kept { public double X; public uint Word; public int Steps; }
public static class Wide {
    public static void Step(float dt, ProbeColumns probe, ref Kept kept) {
        if (kept.Steps == 0) { kept.X = 9007199254740994.0; kept.Word = 4294967295u; }
        probe.X[0] = kept.X;
        probe.Word[0] = kept.Word;
        var thing = probe.Thing(0);
        World.Set(thing, "Probe", "x", World.Get(thing, "Probe", "x"));
        World.Set(thing, "Probe", "word", World.Get(thing, "Probe", "word"));
        kept.Steps++;
    }
}
"#,
    )
    .unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let snapshot = world.clone();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let after = world.checksum();
    world = snapshot;
    host.step(&mut world, 1.0 / 60.0).unwrap();
    assert_eq!(world.checksum(), after);
    assert_eq!(world.get(e, part, "x").unwrap(), Value::F64(9007199254740994.0));
    assert_eq!(world.get(e, part, "word").unwrap(), Value::U32(u32::MAX));
}

#[test]
fn double_bits_cross_csharp_columns_and_calls_without_narrowing() {
    let mut world = World::new();
    let part = world
        .declare(Schema::new("Probe").field("x", Value::F64(0.0)).field("copy", Value::F64(0.0)))
        .unwrap();
    let e = world.spawn();
    world.insert(e, part).unwrap();
    let mut host = CsharpHost::new();
    host.load(
        "bits.cs",
        r#"
using Coldwave;
[State] public struct Kept { public double X; }
public static class Bits {
    public static void Step(float dt, ProbeColumns probe, ref Kept kept) {
        kept.X = probe.X[0];
        probe.Copy[0] = kept.X;
        var thing = probe.Thing(0);
        World.Set(thing, "Probe", "copy", World.Get(thing, "Probe", "copy"));
    }
}
"#,
    )
    .unwrap();
    host.settle(&mut world).unwrap();
    for bits in [
        0,
        1,
        0x8000_0000_0000_0000,
        0x8000_0000_0000_0001,
        0x433f_ffff_ffff_ffff,
        0x4340_0000_0000_0000,
        0x4340_0000_0000_0001,
        0x7ff8_0000_0000_1234,
        0xfff8_0000_0000_1234,
        0x7ff0_0000_0000_0001,
    ] {
        world.set(e, part, "x", Value::F64(f64::from_bits(bits))).unwrap();
        host.step(&mut world, 1.0 / 60.0).unwrap();
        assert_eq!(world.column_f64(part, "copy").unwrap().at(0).to_bits(), bits);
    }
}
