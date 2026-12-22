//! Regression tests for double and unsigned component fields.
use frost_core::{Schema, Value, World};

fn world() -> World {
    let mut w = World::new();
    w.declare(Schema::new("Probe").field("x", Value::F64(0.0)).field("word", Value::U32(0))).unwrap();
    w
}

#[test]
fn double_and_unsigned_scene_text_roundtrips() {
    for value in [
        "-0.0",
        "5e-324",
        "-5e-324",
        "9007199254740991.0",
        "9007199254740992.0",
        "9007199254740994.0",
        "1.0000000000000002",
        "1.7976931348623157e308",
        "nan",
        "inf",
        "-inf",
    ] {
        let mut first = world();
        frost_scene::load(&mut first, &format!("[probe.Probe]\nx = {value}\nword = 4294967295")).unwrap();
        let text = frost_scene::save(&first);
        let mut second = world();
        frost_scene::load(&mut second, &text).unwrap();
        assert_eq!(first.checksum(), second.checksum(), "{value}");
        assert_eq!(frost_scene::save(&second), text);
        let part = second.component("Probe").unwrap();
        assert_eq!(second.column_u32(part, "word").unwrap().to_vec(), vec![u32::MAX]);
    }
    for value in ["-1", "4294967296", "1.5", "nan", "true"] {
        let error = frost_scene::load(&mut world(), &format!("[probe.Probe]\nword = {value}")).unwrap_err();
        assert!(error.to_string().contains("0 to 4294967295"), "{error}");
    }
}
