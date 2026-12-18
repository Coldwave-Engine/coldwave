//! A queued write has the same place in the step as a call answered synchronously.
#![cfg(feature = "dotnet")]
use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::CsharpHost;

fn world() -> World {
    let mut world = World::new();
    world.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    world.declare(Schema::new("Text").field("text", Value::Str(String::new()))).unwrap();
    world.declare(Schema::new("Whole").field("n", Value::I32(0))).unwrap();
    let mut tween = Schema::new("Tween");
    for (name, value) in [
        ("slot", Value::I32(0)),
        ("generation", Value::I32(0)),
        ("component", Value::Str(String::new())),
        ("field", Value::Str(String::new())),
        ("from", Value::F32(0.0)),
        ("to", Value::F32(0.0)),
        ("seconds", Value::F32(0.0)),
        ("ease", Value::Str(String::new())),
        ("loop", Value::Str(String::new())),
        ("done", Value::Str(String::new())),
    ] {
        tween = tween.field(name, value);
    }
    world.declare(tween).unwrap();
    world
}

#[test]
fn mixed_writes_future_things_and_spatial_reads_keep_order_in_both_modes() {
    let source = r#"
using Coldwave;
public static class Mixed {
    public static void Step(float dt) {
        var a = World.Spawn("Transform", "Text", name: "a");
        World.Set(a, "Transform", "x", 10);
        var tween = World.Tween(a, "Transform", "x", 20, 1);
        var timer = World.Timer(1, "tick");
        var b = World.Spawn("Transform");
        if (a.Place != -1 || tween.Place != -2 || timer.Place != -3 || b.Place != -4) throw new System.Exception("future ordinals");
        string part = "Transform", field = "x";
        World.Set(a, part, field, 12);
        World.Set(a, "Transform", "x", 13);
        World.Set(a, "Text", "text", "🌊\0é");
        World.Send("one", a, "🌊\0é");
        if (World.Placed(a).X != 13) throw new System.Exception("spatial read");
        if (!World.Despawn(b) || World.Despawn(b) || World.Despawn(Thing.None)) throw new System.Exception("despawn bool");
        World.Set(b, "Transform", "x", 100);
        World.Send("two", a, 17);
    }
}
"#;
    for optimised in [false, true] {
        let mut world = world();
        let mut host = CsharpHost::new();
        host.optimised(optimised);
        host.load("mixed.cs", source).unwrap();
        host.settle(&mut world).unwrap();
        host.step(&mut world, 0.1).unwrap();
        let a = world.named("a").unwrap();
        assert_eq!(world.get(a, world.component("Transform").unwrap(), "x").unwrap(), Value::F32(13.0));
        assert_eq!(
            world.get(a, world.component("Text").unwrap(), "text").unwrap(),
            Value::Str("🌊\0é".into())
        );
        let tween = world.entity_at(1).unwrap();
        assert_eq!(world.get(tween, world.component("Tween").unwrap(), "from").unwrap(), Value::F32(10.0));
        assert!(world.entity_at(3).is_none());
        assert_eq!(
            world.events().iter().map(|event| world.event_name(event.id)).collect::<Vec<_>>(),
            ["one", "two"]
        );
    }
}

#[test]
fn writes_before_a_throw_apply_and_the_arena_is_empty_on_the_next_invocation() {
    let mut host = CsharpHost::new();
    host.optimised(true);
    host.load(
        "throw.cs",
        r#"using Coldwave;
public static class Throw {
    public static void OnScene(string name) { World.Spawn("Transform", name: "hero"); }
    public static void Step(float dt) {
        var hero = World.Find("hero");
        World.Set(hero, "Transform", "x", dt);
        World.Send("sent", hero);
        if (dt == 1) throw new System.Exception("after writes");
    }
}"#,
    )
    .unwrap();
    let mut world = world();
    host.settle(&mut world).unwrap();
    let map = InputMap::new();
    host.scene_started(&mut world, &InputFrame::new(1, &map), &map, "first").unwrap();
    assert!(host.step(&mut world, 1.0).unwrap_err().to_string().contains("after writes"));
    let hero = world.named("hero").unwrap();
    let part = world.component("Transform").unwrap();
    assert_eq!(world.get(hero, part, "x").unwrap(), Value::F32(1.0));
    assert_eq!(world.events().len(), 1);
    host.step(&mut world, 2.0).unwrap();
    assert_eq!(world.get(hero, part, "x").unwrap(), Value::F32(2.0));
    assert_eq!(world.events().len(), 2);
    host.debug().unwrap();
    host.step(&mut world, 3.0).unwrap();
    assert_eq!(world.get(hero, part, "x").unwrap(), Value::F32(3.0));
}

#[test]
fn append_and_drain_errors_name_the_write_and_preserve_only_earlier_writes() {
    for (part, field, number, words) in
        [("Whole", "n", "1.5", "whole number"), ("Text", "text", "\"bad\"", "has no")]
    {
        for optimised in [false, true] {
            let mut world = world();
            let component = world.component("Whole").unwrap();
            let hero = world.spawn();
            world.insert(hero, component).unwrap();
            world.name(hero, "hero").unwrap();
            let source = format!("using Coldwave;\npublic static class Bad {{\n    public static void Step(float dt) {{\n        var hero = World.Find(\"hero\");\n        World.Set(hero, \"Whole\", \"n\", 7);\n        World.Set(hero, \"{part}\", \"{field}\", {number});\n        World.Set(hero, \"Whole\", \"n\", 9);\n    }}\n}}");
            let mut host = CsharpHost::new();
            host.optimised(optimised);
            host.load("bad.cs", &source).unwrap();
            host.settle(&mut world).unwrap();
            let error = host.step(&mut world, 0.1).unwrap_err();
            assert_eq!((error.code(), error.line(), error.column()), ("E0302", Some(6), Some(9)), "{error}");
            assert!(error.to_string().contains(words), "{error}");
            assert_eq!(world.get(hero, component, "n").unwrap(), Value::I32(7));
        }
    }
}

#[test]
fn schema_only_errors_are_catchable_at_the_call_before_the_step_returns() {
    let mut world = World::new();
    world.declare(Schema::new("Transform").field("x", Value::F32(0.0))).unwrap();
    let mut host = CsharpHost::new();
    host.optimised(true);
    host.load(
        "schema.cs",
        r#"using Coldwave;
public static class Schema {
    public static void Step(float dt) {
        var thing = World.Spawn("Transform");
        int refused = 0;
        try { World.Spawn("Missing"); } catch (EngineError) { refused++; }
        try { World.Timer(1, "tick"); } catch (EngineError) { refused++; }
        try { World.Place(thing, 0, 0, 0, 0, 0, 0, 1); } catch (EngineError) { refused++; }
        if (refused != 3) throw new System.Exception("schema checks were deferred");
        World.Set(thing, "Transform", "x", 7);
    }
}"#,
    )
    .unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.1).unwrap();
    assert_eq!(
        world.get(world.entity_at(0).unwrap(), world.component("Transform").unwrap(), "x").unwrap(),
        Value::F32(7.0)
    );
}
