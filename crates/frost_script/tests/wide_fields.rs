//! Regression tests for double and unsigned component fields.
use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

#[test]
fn luau_get_set_carries_every_double_bit_including_nan_payloads() {
    let mut world = World::new();
    let part = world
        .declare(
            Schema::new("Probe")
                .field("x", Value::F64(0.0))
                .field("copy", Value::F64(0.0))
                .field("word", Value::U32(u32::MAX)),
        )
        .unwrap();
    let e = world.spawn();
    world.insert(e, part).unwrap();
    let mut host = ScriptHost::new();
    host.load(
        "main",
        r#"function step(dt)
        for _, e in each("Probe") do
            set(e, "Probe", "copy", get(e, "Probe", "x"))
            set(e, "Probe", "word", get(e, "Probe", "word"))
        end
    end"#,
    )
    .unwrap();
    let map = InputMap::new();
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
        host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0).unwrap();
        assert_eq!(world.column_f64(part, "copy").unwrap().at(0).to_bits(), bits);
        assert_eq!(world.get(e, part, "word").unwrap(), Value::U32(u32::MAX));
    }
}
