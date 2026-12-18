//! Literal calls and computed names must see the same world, including lent writes.
#![cfg(feature = "dotnet")]
use frost_core::{Schema, Value, World};
use frost_script::CsharpHost;

fn world() -> World {
    let mut world = World::new();
    let transform = world
        .declare(Schema::new("Transform").field("x", Value::F32(2.0)).field("position", Value::F32(0.0)))
        .unwrap();
    let truth = world.declare(Schema::new("Truth").field("on", Value::Bool(true))).unwrap();
    let entity = world.spawn();
    world.insert(entity, transform).unwrap();
    world.insert(entity, truth).unwrap();
    world
}

#[test]
fn literals_and_computed_names_read_the_same_lent_memory_and_deferred_writes() {
    let source = r#"
using Coldwave;
public static class Read {
    public static void Step(float dt, TransformColumns transform) {
        var thing = transform.Thing(0);
        transform.X[0] = 17;
        string part = "Transform", field = "x";
        if (World.Get(thing, "Transform", "x") != World.Get(thing, part, field)) throw new System.Exception("lent read");
        World.Set(thing, "Transform", "x", 90);
        if (World.Get(thing, "Transform", "x") != 17) throw new System.Exception("deferred write");
        if (!World.GetBool(thing, "Truth", "on")) throw new System.Exception("truth");
        if (!World.Has(thing, "Truth") || World.Has(Thing.None, "Truth")) throw new System.Exception("has");
    }
}
"#;
    let mut host = CsharpHost::new();
    let mut world = world();
    host.load("read.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 1.0 / 60.0).unwrap();
    let part = world.component("Transform").unwrap();
    assert_eq!(world.get(world.entity_at(0).unwrap(), part, "x").unwrap(), Value::F32(90.0));
}

/// A true or false written through a lent span is what a read of the same step gives,
/// by a handle and by a name in a variable, as a number is; and it is the world's after.
#[test]
fn a_truth_written_through_a_lent_span_is_read_back_in_the_same_step() {
    let source = r#"
using Coldwave;
public static class Flip {
    public static void Step(float dt, TruthColumns truth, TransformColumns transform) {
        var thing = truth.Thing(0);
        string part = "Truth", field = "on";
        for (int turn = 0; turn < 3; turn++) {
            bool on = !truth.On[0];
            truth.On[0] = on;
            if (World.GetBool(thing, "Truth", "on") != on) throw new System.Exception($"by handle, turn {turn}: not {on}");
            if (World.GetBool(thing, part, field) != on) throw new System.Exception($"by name, turn {turn}: not {on}");
            if (World.Get(thing, "Truth", "on") != (on ? 1 : 0)) throw new System.Exception($"as a number, turn {turn}");
        }
    }
}
"#;
    let mut host = CsharpHost::new();
    let mut world = world();
    host.load("flip.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let part = world.component("Truth").unwrap();
    let entity = world.entity_at(0).unwrap();
    for wanted in [false, true, false] {
        host.step(&mut world, 1.0 / 60.0).unwrap();
        assert_eq!(world.get(entity, part, "on").unwrap(), Value::Bool(wanted));
    }
}

#[test]
fn an_unknown_literal_reports_the_original_line_and_column_before_running_the_body() {
    for (component, field, words) in
        [("Transfrm", "x", "no component is named"), ("Transform", "positon", "has no field")]
    {
        let source = format!("using Coldwave;\npublic static class Read {{\n    public static void Step(float dt) {{\n        if (false) World.Get(Thing.None, \"{component}\", \"{field}\");\n    }}\n}}\n");
        let mut host = CsharpHost::new();
        host.load("missing.cs", &source).unwrap();
        let mut world = world();
        host.settle(&mut world).unwrap();
        let map = frost_core::InputMap::new();
        let error = host
            .scene_started(&mut world, &frost_core::InputFrame::new(1, &map), &map, "first.toml")
            .unwrap_err();
        assert_eq!(error.code(), "E0302", "{error}");
        assert_eq!(error.line(), Some(4), "{error}");
        assert_eq!(error.column(), Some(20), "{error}");
        assert!(error.to_string().contains(words), "{error}");
        assert!(error.to_string().contains("Did you mean"), "{error}");
    }
}

#[test]
fn reload_resolves_again_and_computed_names_keep_their_runtime_errors() {
    let mut world = world();
    let source = "using Coldwave; public static class Read { public static void Step(float dt, TransformColumns transform) { World.Get(transform.Thing(0), \"Transform\", \"x\"); } }";
    let mut host = CsharpHost::new();
    host.load("reload.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.1).unwrap();
    host.reload("reload.cs", &source.replace("\"x\"", "\"missing\"")).unwrap();
    let error = host.step(&mut world, 0.1).unwrap_err();
    assert!(error.to_string().contains("has no field"), "{error}");
    let dynamic = "using Coldwave; public static class Read { public static void Step(float dt) { string name = \"Missing\"; if (dt < 0) World.Has(Thing.None, name); } }";
    host.reload("reload.cs", dynamic).unwrap();
    host.step(&mut world, 0.1).unwrap();
    let error = host.step(&mut world, -0.1).unwrap_err();
    assert!(error.to_string().contains("no component is named"), "{error}");
}

#[test]
fn an_empty_literal_field_is_not_a_component_presence_request() {
    let mut host = CsharpHost::new();
    host.load("empty.cs", "using Coldwave; public static class Read { public static void Step(float dt) { World.Get(Thing.None, \"Transform\", \"\"); } }").unwrap();
    let mut world = world();
    host.settle(&mut world).unwrap();
    let error = host.step(&mut world, 0.1).unwrap_err();
    assert!(error.to_string().contains("has no field \"\""), "{error}");
}
