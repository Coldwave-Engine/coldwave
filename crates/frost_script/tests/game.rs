//! The example game in `notes.luau`, driven headless from recorded input, and a check
//! that script-driven simulation is deterministic.

use frost_core::{ComponentId, Entity, InputFrame, InputMap, PlayerId, Schema, Value, World};
use frost_script::ScriptHost;

const NOTES: &str = include_str!("notes.luau");
const DT: f32 = 1.0 / 60.0;

struct Game {
    world: World,
    host: ScriptHost,
    map: InputMap,
    player: Entity,
    position: ComponentId,
    note: ComponentId,
}

/// A player at the origin and three notes: one on the ground ahead, one in the air that
/// needs a jump, and one behind that the recorded run never reaches.
fn game(seed: u64, extra_script: Option<&str>) -> Game {
    let mut world = World::new();
    let xy = |name: &str| Schema::new(name).field("x", Value::F32(0.0)).field("y", Value::F32(0.0));
    let position = world.declare(xy("Position")).unwrap();
    let velocity = world.declare(xy("Velocity")).unwrap();
    let player_tag = world.declare(Schema::new("Player").field("index", Value::I32(0))).unwrap();
    let note = world.declare(Schema::new("Note")).unwrap();

    let player = world.spawn();
    for component in [position, velocity, player_tag] {
        world.insert(player, component).unwrap();
    }
    for (x, y) in [(2.0, 0.0), (4.0, 1.0), (-3.0, 0.0)] {
        let e = world.spawn();
        world.insert(e, position).unwrap();
        world.insert(e, note).unwrap();
        world.set(e, position, "x", Value::F32(x)).unwrap();
        world.set(e, position, "y", Value::F32(y)).unwrap();
    }

    let mut map = InputMap::new();
    map.declare("move_x");
    map.declare("jump");

    let mut host = ScriptHost::new();
    world.seed(seed);
    host.load("notes", NOTES).unwrap();
    if let Some(source) = extra_script {
        host.load("extra", source).unwrap();
    }
    Game { world, host, map, player, position, note }
}

/// The recorded run: walk right for a second, tapping jump two thirds of the way, then
/// let go for half a second.
fn recording(map: &InputMap) -> Vec<InputFrame> {
    let (move_x, jump) = (map.action("move_x").unwrap(), map.action("jump").unwrap());
    (0..90)
        .map(|i| {
            let mut frame = InputFrame::new(1, map);
            frame.set(PlayerId(0), move_x, if i < 60 { 1.0 } else { 0.0 });
            frame.set(PlayerId(0), jump, if i == 40 { 1.0 } else { 0.0 });
            frame
        })
        .collect()
}

/// Runs the recording and returns the checksum after every step.
fn play(game: &mut Game) -> Vec<u64> {
    recording(&game.map)
        .iter()
        .map(|frame| {
            game.host.step(&mut game.world, frame, &game.map, DT).unwrap();
            game.world.checksum()
        })
        .collect()
}

fn f32_field(world: &World, entity: Entity, component: ComponentId, field: &str) -> f32 {
    match world.get(entity, component, field).unwrap() {
        Value::F32(x) => x,
        other => panic!("{field} is {other:?}"),
    }
}

#[test]
fn the_player_runs_jumps_lands_and_collects_the_notes_it_touches() {
    let mut game = game(0, None);
    let collected = game.world.declare_event("collected");
    let mut highest = 0.0f32;
    for frame in recording(&game.map) {
        game.host.step(&mut game.world, &frame, &game.map, DT).unwrap();
        highest = highest.max(f32_field(&game.world, game.player, game.position, "y"));
    }

    let x = f32_field(&game.world, game.player, game.position, "x");
    assert!((3.9..4.1).contains(&x), "walked right for one second at 4 units a second, got {x}");
    assert_eq!(f32_field(&game.world, game.player, game.position, "y"), 0.0, "landed on the ground");
    assert!((0.8..1.0).contains(&highest), "the jump peaked near 0.9, got {highest}");

    assert_eq!(game.world.len(game.note), 1, "two of three notes were collected and despawned");
    let left = game.world.entities(game.note).next().unwrap();
    assert_eq!(f32_field(&game.world, left, game.position, "x"), -3.0, "the note behind is still there");

    // The score lives in the script's state; each pick-up reports it in an event.
    let scores: Vec<_> = game.world.events().iter().map(|e| (e.id, e.entity, e.value.clone())).collect();
    assert_eq!(
        scores,
        [
            (collected, Some(game.player), Some(Value::F32(1.0))),
            (collected, Some(game.player), Some(Value::F32(2.0))),
        ]
    );
}

#[test]
fn the_same_script_scene_and_inputs_give_the_same_checksum_every_step() {
    // The second script spawns and despawns from the seeded random source, so the run
    // only repeats if the random draws and the entity slots they pick repeat.
    let sparks = r#"
        state.sparks = state.sparks or {}
        function step(dt)
            local spark = spawn("Velocity")
            set(spark, "Velocity", "x", math.random() * 10)
            set(spark, "Velocity", "y", math.random(1, 6))
            table.insert(state.sparks, spark)
            if #state.sparks > 8 then
                despawn(table.remove(state.sparks, math.random(#state.sparks)))
            end
        end
    "#;
    let first = play(&mut game(7, Some(sparks)));
    let second = play(&mut game(7, Some(sparks)));
    assert_eq!(first, second);
    assert_eq!(first.len(), 90);

    let other_seed = play(&mut game(8, Some(sparks)));
    assert_ne!(first.last(), other_seed.last(), "the seed is what decides the random draws");
    let without = play(&mut game(7, None));
    assert_ne!(first.last(), without.last(), "the sparks script did change the world");
}
