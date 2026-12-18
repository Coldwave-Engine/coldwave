//! Frequent mistakes point at documentation that can be fetched without the whole manual.
use frost_core::{InputFrame, InputMap, Schema, Value, World};
use frost_script::ScriptHost;

#[test]
fn common_script_errors_teach_the_next_read() {
    for (source, hint) in [
        ("each('Probe')", "scripts"),
        ("function step() each('Missing') end", "project"),
        ("function step() input.get('move', 2) end", "input.get"),
        ("function step() input.get('missing') end", "input.get"),
        ("function step() local e = spawn('Probe'); get(e, 'Probe', 'missing') end", "get"),
        ("function step() local e = spawn(); get(e, 'Probe', 'n') end", "has"),
        ("function step() local e = spawn('Probe'); despawn(e); get(e, 'Probe', 'n') end", "despawn"),
        ("function step() local e = spawn('Probe'); set(e, 'Probe', 'n', 'wrong') end", "set"),
        ("function step() spawn({name='same'}); spawn({name='same'}) end", "spawn"),
        ("function step() spawn(17) end", "spawn"),
        ("library('missing.luau')", "library"),
        ("data('missing.toml')", "data"),
        ("function step() state.f = function() end end", "state"),
    ] {
        let mut host = ScriptHost::new();
        let mut world = World::new();
        world.declare(Schema::new("Probe").field("n", Value::F32(0.0))).unwrap();
        let map = InputMap::new();
        let error = host
            .load("hint.luau", source)
            .and_then(|_| host.step(&mut world, &InputFrame::new(1, &map), &map, 1.0 / 60.0))
            .unwrap_err();
        assert!(error.to_string().contains(&format!("frost reference {hint}")), "{source}: {error}");
    }
}
