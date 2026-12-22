//! Regression tests for double and unsigned component fields.
use frost_core::bytes::{Reader, Writer};
use frost_core::{Schema, Value, World};

#[test]
fn packed_double_and_unsigned_columns_keep_bits_in_clones_and_bytes() {
    let mut world = World::new();
    let part =
        world.declare(Schema::new("Probe").field("x", Value::F64(0.0)).field("word", Value::U32(0))).unwrap();
    let values = [
        0.0,
        -0.0,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MIN_POSITIVE,
        9007199254740991.0,
        9007199254740992.0,
        9007199254740994.0,
        f64::from_bits(1.0f64.to_bits() + 1),
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(0x7ff8_0000_0000_1234),
    ];
    for x in values {
        let e = world.spawn();
        world.insert(e, part).unwrap();
        world.set(e, part, "x", Value::F64(x)).unwrap();
        world.set(e, part, "word", Value::U32(u32::MAX)).unwrap();
    }
    let mut bytes = Writer::new();
    world.write_into(&mut bytes);
    let bytes = bytes.into_bytes();
    let copy = World::read_from(&mut Reader::new(&bytes), &world).unwrap();
    for copied in [copy, world.clone()] {
        assert_eq!(copied.checksum(), world.checksum());
        assert_eq!(
            copied.column_f64(part, "x").unwrap().iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            values.map(f64::to_bits)
        );
        assert!(copied.column_u32(part, "word").unwrap().iter().all(|x| x == u32::MAX));
    }
    let before = world.checksum();
    world.column_f64_mut(part, "x").unwrap().set(0, -0.0);
    assert_ne!(world.checksum(), before);
    let before = world.checksum();
    world.column_u32_mut(part, "word").unwrap().set(0, 0);
    assert_ne!(world.checksum(), before);
    let first = world.entities(part).next().unwrap();
    assert_eq!(world.get(first, part, "word").unwrap(), Value::U32(0));
    assert!(world.despawn(first));
    assert_eq!(world.column_f64(part, "x").unwrap().at(0).to_bits(), values.last().unwrap().to_bits());
}

#[test]
fn double_nan_policy_matches_single_precision() {
    let mut world = World::new();
    let part = world.declare(Schema::new("Probe").field("x", Value::F64(0.0))).unwrap();
    let e = world.spawn();
    world.insert(e, part).unwrap();
    world.set(e, part, "x", Value::F64(f64::NAN)).unwrap();
    let sum = world.checksum();
    for bits in [0x7ff8_0000_0000_0001, 0xfff8_0000_0000_1234, 0x7ff0_0000_0000_0001] {
        let value = Value::F64(f64::from_bits(bits));
        assert_eq!(value, Value::F64(f64::NAN));
        world.set(e, part, "x", value).unwrap();
        assert_eq!(world.checksum(), sum);
        // Storage preserves payloads; equality and hashing canonicalize them, as for f32.
        assert_eq!(world.column_f64(part, "x").unwrap().at(0).to_bits(), bits);
    }
}

#[test]
fn value_bytes_append_tags_without_changing_old_tags() {
    use frost_core::bytes::Bytes;
    for (tag, value) in [
        Value::F32(-0.0),
        Value::I32(-1),
        Value::Bool(true),
        Value::Str("x".into()),
        Value::F64(f64::from_bits(0x7ff8_0000_0000_1234)),
        Value::U32(u32::MAX),
    ]
    .into_iter()
    .enumerate()
    {
        let mut w = Writer::new();
        value.put(&mut w);
        let bytes = w.into_bytes();
        assert_eq!(bytes[0], tag as u8);
        let back = Value::take(&mut Reader::new(&bytes)).unwrap();
        assert_eq!(back, value);
        if let (Value::F64(a), Value::F64(b)) = (value, back) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }
}
