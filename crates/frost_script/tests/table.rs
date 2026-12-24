//! The reference's table of calls against a running script: every name it lists is there,
//! in the order it lists them.

use frost_core::{ComponentId, Entity, InputFrame, InputMap, Schema, Value, World};
use frost_script::{ScriptError, ScriptHost};

/// A world with one `Probe` entity that scripts write to, so a test can read the result.
fn probe() -> (World, ComponentId, Entity) {
    let mut world = World::new();
    let schema = Schema::new("Probe")
        .field("n", Value::F32(0.0))
        .field("count", Value::I32(0))
        .field("flag", Value::Bool(false))
        .field("text", Value::Str(String::new()));
    let component = world.declare(schema).unwrap();
    let entity = world.spawn();
    world.insert(entity, component).unwrap();
    (world, component, entity)
}

fn step(host: &mut ScriptHost, world: &mut World) -> Result<(), ScriptError> {
    let map = InputMap::new();
    host.step(world, &InputFrame::new(1, &map), &map, 0.5)
}

/// Loads one script, steps it once and returns the world it wrote to.
fn run_once(source: &str) -> (World, ComponentId, Entity) {
    let (mut world, component, entity) = probe();
    let mut host = ScriptHost::new();
    host.load("test", source).unwrap();
    step(&mut host, &mut world).unwrap();
    (world, component, entity)
}

#[test]
fn every_name_in_the_reference_s_table_is_there_in_a_script() {
    // The first cell of a row holds one or more calls in backticks; what is before the
    // parenthesis is the name. `function step(dt)` is the script's own.
    let mut names = Vec::new();
    for row in frost_script::REFERENCE.lines().filter(|line| line.starts_with("| `")) {
        let cell = row.split(" | ").next().unwrap();
        for call in cell.split('`').skip(1).step_by(2) {
            let name = call.split('(').next().unwrap();
            if !name.starts_with("function ") && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    let expected = [
        "state",
        "keeps_things",
        "world.checksum",
        "find",
        "bone",
        "screen.project",
        "screen.ray",
        "get",
        "set",
        "has",
        "each",
        "spawn",
        "despawn",
        "emit",
        "input.get",
        "input.held",
        "input.just_pressed",
        "input.just_released",
        "input.capture",
        "input.captured",
        "input.person",
        "input.keys",
        "ui.measure",
        "math.random",
        "send",
        "events",
        "sound.play",
        "sound.volume",
        "sound.effects",
        "sound.mono",
        "sound.loop",
        "haptic.play",
        "haptic.on",
        "music.play",
        "music.stop",
        "music.pause",
        "music.resume",
        "music.volume",
        "net.host",
        "net.join",
        "net.cancel",
        "net.state",
        "net.player",
        "net.window",
        "page.say",
        "scene.load",
        "tween",
        "timer",
        "play",
        "tagged",
        "frame.size",
        "frame.safe",
        "frame.background",
        "frame.fps",
        "frame.scale",
        "frame.tier",
        "stream.loaded",
        "stream.hold",
        "scene.name",
        "save.get",
        "save.set",
        "save.delete",
        "save.slots",
        "tuning",
        "library",
        "require",
        "data",
        "print",
        "place",
        "placed",
        "quat.turn",
        "quat.look",
        "quat.mul",
        "quat.slerp",
        "quat.rotate",
        "physics.wheels",
        "physics.joint",
        "ground.at",
        "mesh.make",
        "mesh.rewrite",
    ];
    assert_eq!(names, expected, "the table lists the whole API, in this order");
    let checks: String =
        names.iter().map(|name| format!("assert({name} ~= nil, \"{name} is not there\")\n")).collect();
    run_once(&format!("function step(dt)\n{checks}end"));
}
