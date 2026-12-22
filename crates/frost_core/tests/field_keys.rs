//! The script ABI's compact keys are bounds checked and read the same columns.
use frost_core::{Schema, Value, World};

#[test]
fn every_number_kind_reads_through_a_key_and_stale_entities_do_not() {
    let mut world = World::new();
    let part = world
        .declare(
            Schema::new("Values")
                .field("a", Value::F32(1.25))
                .field("b", Value::I32(-7))
                .field("c", Value::F64(2.5))
                .field("d", Value::U32(u32::MAX))
                .field("e", Value::Bool(true))
                .field("text", Value::Str("kept".into())),
        )
        .unwrap();
    let thing = world.spawn();
    world.insert(thing, part).unwrap();
    for (field, expected) in [("a", 1.25), ("b", -7.0), ("c", 2.5), ("d", f64::from(u32::MAX)), ("e", 1.0)] {
        let key = world.field_key(part, field).unwrap();
        assert_eq!(world.number_at_key(thing, key), Some(expected));
        assert_eq!(world.clone().number_at_key(thing, key), Some(expected));
    }
    let key = world.field_key(part, "a").unwrap();
    world.column_f32_mut(part, "a").unwrap().set(0, 9.0);
    assert_eq!(world.number_at_key(thing, key), Some(9.0));
    assert_eq!(world.number_at_key(thing, world.field_key(part, "text").unwrap()), None);
    assert_eq!(world.number_at_key(thing, u32::MAX), None);
    assert_eq!(world.number_at_key(thing, key ^ (7 << 29)), None);
    assert_eq!(world.field_key(part, "missing"), None);
    assert!(!world.has_key(thing, u32::MAX));
    world.despawn(thing);
    let replacement = world.spawn();
    world.insert(replacement, part).unwrap();
    assert_eq!(world.number_at_key(thing, key), None);
    assert!(!world.has_key(thing, world.component_key(part).unwrap()));
    assert_eq!(world.number_at_key(replacement, key), Some(1.25));
}

#[test]
fn keyed_writes_preserve_values_checksums_tracking_and_refuse_invalid_inputs() {
    let mut world = World::new();
    let part = world
        .declare(
            Schema::new("Values")
                .field("x", Value::F32(0.0))
                .field("n", Value::I32(0))
                .field("wide", Value::F64(0.0))
                .field("word", Value::U32(0))
                .field("on", Value::Bool(false))
                .field("text", Value::Str(String::new())),
        )
        .unwrap();
    let thing = world.spawn();
    world.insert(thing, part).unwrap();
    world.track(true);
    let mut named = world.clone();
    for (field, value) in [
        ("x", Value::F32(-0.0)),
        ("n", Value::I32(i32::MIN)),
        ("wide", Value::F64(f64::from_bits(0x7ff8_0000_0000_1234))),
        ("word", Value::U32(u32::MAX)),
        ("on", Value::Bool(true)),
        ("text", Value::Str("🌊\0é".into())),
    ] {
        let key = world.field_key(part, field).unwrap();
        assert!(world.set_at_key(thing, key, value.clone()));
        named.set(thing, part, field, value).unwrap();
        assert_eq!(world.get(thing, part, field), named.get(thing, part, field));
        assert_eq!(world.checksum(), named.checksum());
        assert_eq!(world.blame(thing, part, field), named.blame(thing, part, field));
    }
    let key = world.field_key(part, "x").unwrap();
    let checksum = world.checksum();
    assert!(!world.set_at_key(thing, key, Value::Bool(false)));
    assert!(!world.set_at_key(thing, u32::MAX, Value::F32(1.0)));
    assert!(!world.set_at_key(thing, key ^ (7 << 29), Value::F32(1.0)));
    assert_eq!(world.checksum(), checksum);
    world.despawn(thing);
    let replacement = world.spawn();
    assert!(!world.set_at_key(replacement, key, Value::F32(1.0)));
    world.insert(replacement, part).unwrap();
    assert!(!world.set_at_key(thing, key, Value::F32(1.0)));
    assert!(world.set_at_key(replacement, key, Value::F32(1.0)));
}
