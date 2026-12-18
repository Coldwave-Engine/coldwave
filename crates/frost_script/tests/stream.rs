//! Both gameplay languages reach the same cell state and events.
use frost_core::{Cell, InputFrame, InputMap, Schema, Stream, Value, World};
use frost_script::ScriptHost;

fn setup() -> (World, Stream) {
    let mut world = World::new();
    let t = world
        .declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0)))
        .unwrap();
    let e = world.spawn();
    world.insert(e, t).unwrap();
    world.name(e, "eye").unwrap();
    let grid = Stream {
        size: 64.0,
        load: 0,
        drop: 0,
        followers: vec!["eye".into()],
        budget: 1,
        cells: vec![Cell { at: [0, 0], things: vec![] }, Cell { at: [1, 0], things: vec![] }],
    };
    grid.reset(&mut world);
    (world, grid)
}
const LUAU: &str = r#"
function step(dt)
    assert(stream.loaded(0,0))
    stream.hold(65,0,true)
    if stream.loaded(65,0) then send("ready") end
end
"#;

#[test]
fn holds_take_effect_at_a_boundary_and_loaded_and_events_agree() {
    let (mut world, grid) = setup();
    let map = InputMap::new();
    let frame = InputFrame::new(1, &map);
    let mut host = ScriptHost::new();
    host.load("main.luau", LUAU).unwrap();
    host.keep(&mut world).unwrap();
    grid.step(&mut world).unwrap();
    host.step(&mut world, &frame, &map, 1.0 / 60.0).unwrap();
    assert!(!frost_core::stream_loaded(&world, 65.0, 0.0).unwrap());
    world.clear_events();
    grid.step(&mut world).unwrap();
    host.step(&mut world, &frame, &map, 1.0 / 60.0).unwrap();
    let names: Vec<_> = world.events().iter().map(|e| world.event_name(e.id)).collect();
    assert_eq!(names, ["cell.enter", "ready"]);
}

#[cfg(feature = "dotnet")]
#[test]
fn csharp_and_luau_hold_and_query_the_same_cells() {
    let (mut one, grid) = setup();
    let mut two = one.clone();
    let map = InputMap::new();
    let frame = InputFrame::new(1, &map);
    let mut lua = ScriptHost::new();
    lua.load("main.luau", LUAU).unwrap();
    lua.keep(&mut one).unwrap();
    let mut cs = frost_script::CsharpHost::new();
    cs.load(
        "main.cs",
        r#"using Coldwave;
public static class Main {
    public static void Step(float dt) {
        if (!Scene.Loaded(0,0)) throw new System.Exception("cell missing");
        Scene.Hold(65,0,true);
        if (Scene.Loaded(65,0)) World.Send("ready");
    }
}"#,
    )
    .unwrap();
    cs.settle(&mut two).unwrap();
    for _ in 0..3 {
        one.clear_events();
        two.clear_events();
        grid.step(&mut one).unwrap();
        grid.step(&mut two).unwrap();
        lua.step(&mut one, &frame, &map, 1.0 / 60.0).unwrap();
        cs.play(&mut two, &frame, &map, 1.0 / 60.0).unwrap();
        assert_eq!(frost_core::stream_state(&one), frost_core::stream_state(&two));
        assert_eq!(one.events(), two.events());
    }
}
