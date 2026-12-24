//! A pilot plays a game from beside it (`src/host/pilot.rs`): it reads the world and the
//! input, holds the game's inputs a step at a time, and has no call that writes.

use std::rc::Rc;
use std::sync::Arc;

use frost_core::{
    Data, Entity, Focused, GroundAt, Grounds, InputFrame, InputMap, Mass, Mass3d, NavPath, Place, PlayerId,
    Queries, RayHit, Schema, Skeleton, Space, TextMeasure, Value, World, Written,
};
use frost_script::{Pilot, ScriptError, ScriptHost};

/// A game of one script with a `Hero` it moves by `move_x`, a random source and a `state`.
const GAME: &str = r#"
state.steps, state.hero = 0, nil
function step(dt)
    state.hero = find("hero")
    state.steps += 1
    state.last = { x = get(state.hero, "Hero", "x"), dice = math.random(6) }
    state.hum = state.hum or sound.loop("hum.ogg")
    set(state.hero, "Hero", "x", get(state.hero, "Hero", "x") + input.get("move_x"))
    send("stepped", state.hero, state.steps)
end
"#;

struct Game {
    world: World,
    host: ScriptHost,
    map: InputMap,
}

impl Game {
    fn new() -> Self {
        let mut world = World::new();
        let part = world.declare(Schema::new("Hero").field("x", Value::F32(0.0))).unwrap();
        let hero = world.spawn();
        world.insert(hero, part).unwrap();
        world.name(hero, "hero").unwrap();
        let mut map = InputMap::new();
        for action in ["move_x", "jump", "wheel"] {
            map.declare(action);
        }
        let mut host = ScriptHost::new();
        host.set_frame(320.0, 180.0);
        host.add_library("kit.luau", "return { twice = function(n) return n * 2 end }").unwrap();
        host.load("main.luau", GAME).unwrap();
        host.keep(&mut world).unwrap();
        Self { world, host, map }
    }

    fn pilot(&self, source: &str) -> Result<Pilot, ScriptError> {
        let (scripts, unbounded) = (vec!["main.luau".to_owned()], vec!["wheel".to_owned()]);
        let rest = InputFrame::new(2, &self.map);
        Pilot::beside(&self.host, rest, scripts, unbounded, "pilot.luau", source)
    }

    /// Asks the pilot, then plays the step with what it holds.
    fn play(&mut self, pilot: &mut Pilot) -> Result<InputFrame, ScriptError> {
        let held = pilot.step(&mut self.world, &self.map, "yard.toml", 1.0 / 60.0)?;
        self.world.clear_events();
        self.host.step(&mut self.world, &held, &self.map, 1.0 / 60.0).unwrap();
        Ok(held)
    }
}

/// What the pilot `source` is refused in its first step.
fn refused(source: &str) -> String {
    let mut game = Game::new();
    let mut pilot = game.pilot(&format!("function step(dt)\n{source}\nend")).unwrap();
    game.play(&mut pilot).unwrap_err().to_string()
}

#[test]
fn a_pilot_holds_the_game_s_inputs_a_step_at_a_time_and_leaves_no_trace_in_the_world() {
    let mut game = Game::new();
    let mut pilot = game
        .pilot(
            r#"
            local kit = library("kit.luau")
            state.turn = 0
            function step(dt)
                state.turn += 1
                assert(scene.name() == "yard.toml" and frame.size() == 320 and kit.twice(2) == 4)
                if state.turn == 1 then
                    assert(input.get("move_x") == 0)
                    input.hold("move_x", 0.25)
                    input.hold("jump", true, 1)
                    input.hold("wheel", -12)
                elseif state.turn == 2 then
                    -- What it held is the last step's input now, and this step starts at rest.
                    assert(input.get("move_x") == 0.25 and input.held("jump", 1))
                    assert(input.just_pressed("jump", 1) and not input.held("jump"))
                    assert(#events("stepped") == 1 and events("stepped")[1].value == 1)
                    input.hold("jump")
                    input.hold("jump", false)
                end
            end
            "#,
        )
        .unwrap();
    assert!(pilot.steps());
    let first = game.play(&mut pilot).unwrap();
    // move_x, jump and wheel of player 0, then of player 1.
    assert_eq!(first.values(), [0.25, 0.0, -12.0, 0.0, 1.0, 0.0]);
    assert_eq!(game.play(&mut pilot).unwrap().values(), [0.0; 6]);
    // Its `state` is not the world's, which plays on as it does with no pilot.
    let states: Vec<&str> = game.world.states().map(|(name, _)| name).collect();
    assert_eq!(states, ["main.luau"]);
    let mut alone = Game::new();
    for held in [&first, &InputFrame::new(2, &alone.map)] {
        alone.world.clear_events();
        alone.host.step(&mut alone.world, held, &alone.map, 1.0 / 60.0).unwrap();
    }
    assert_eq!(game.world.checksum(), alone.world.checksum());
}

#[test]
fn a_pilot_reads_a_copy_of_the_game_s_state_whose_things_are_good_in_its_calls() {
    let mut game = Game::new();
    let mut pilot = game
        .pilot(
            r#"
            function step(dt)
                local game = script.state("main.luau")
                if game.steps == 1 then
                    assert(get(game.hero, "Hero", "x") == 1 and game.last.x == 0)
                    game.steps, game.last.x = 50, 50
                end
                input.hold("move_x")
            end
            "#,
        )
        .unwrap();
    for _ in 0..2 {
        game.play(&mut pilot).unwrap();
    }
    let frost_core::Data::Table(kept) = game.world.state("main.luau").unwrap() else { panic!() };
    let steps = kept.iter().find(|(key, _)| *key == frost_core::DataKey::Text("steps".into())).unwrap();
    assert_eq!(steps.1, frost_core::Data::Number(2.0), "the game's own state is as the game left it");
    let said = refused("script.state(\"mian.luau\")");
    assert!(said.contains("\"mian.luau\" is none of them: main.luau."), "{said}");
}

#[test]
fn what_a_pilot_draws_at_random_is_its_own_and_the_same_in_every_play() {
    let source = "function step(dt) input.hold(\"move_x\", math.random(-1, 1)) end";
    let play = || {
        let mut game = Game::new();
        let mut pilot = game.pilot(source).unwrap();
        let held: Vec<f32> = (0..20).map(|_| game.play(&mut pilot).unwrap().values()[0]).collect();
        (held, game.world.rng_state())
    };
    let ((held, source), again) = (play(), play());
    assert!(held.contains(&-1.0) && held.contains(&1.0), "{held:?}");
    assert_eq!((held, source), again);
    let mut alone = Game::new();
    let mut idle = alone.pilot("function step(dt) end").unwrap();
    for _ in 0..20 {
        alone.play(&mut idle).unwrap();
    }
    assert_eq!(source, alone.world.rng_state(), "the game's own dice fall as they do with no pilot");
}

/// A game that aims with a captured mouse and stands still without one is played by a
/// pilot as by a person whose window gave it the pointer: from the step after it asked.
#[test]
fn a_pilot_has_the_pointer_a_game_asks_to_capture() {
    let mut game = Game::new();
    let mut pilot = game.pilot("function step() print(input.captured(0)) end").unwrap();
    assert!(!game.play(&mut pilot).unwrap().captured(PlayerId(0)));
    game.world.capture(PlayerId(0), true);
    let held = game.play(&mut pilot).unwrap();
    assert!(held.captured(PlayerId(0)) && !held.captured(PlayerId(1)));
    game.play(&mut pilot).unwrap();
    // What it printed is kept for who asks, each with its line.
    let printed = pilot.take_prints();
    let printed: Vec<_> = printed.iter().map(|said| (said.text.as_str(), said.line)).collect();
    assert_eq!(printed, [("false", Some(1)), ("false", Some(1)), ("true", Some(1))]);
    assert!(pilot.take_prints().is_empty());
    // The last few of a step's, however many there were.
    let mut pilot = game.pilot("function step() for at = 1, 8 do print(at) end end").unwrap();
    game.play(&mut pilot).unwrap();
    let printed: Vec<_> = pilot.take_prints().into_iter().map(|said| said.text).collect();
    assert_eq!(printed, ["4", "5", "6", "7", "8"]);
}

#[test]
fn a_hold_that_is_no_input_is_refused_at_the_pilot_s_own_line() {
    for (source, why) in [
        ("input.hold(\"jmp\")", "no input action is named \"jmp\""),
        ("input.hold(\"jump\", 1, 2)", "there is no player 2. This game has 2, counted from 0"),
        ("input.hold(\"move_x\", 2)", "was given 2, and an input is from -1 to 1"),
        ("input.hold(\"wheel\", 0 / 0)", "and an input is from -1 to 1"),
        ("input.hold(\"wheel\", 1e30)", "and an input is from -1 to 1"),
        ("input.hold(\"jump\", nil)", "was given a nil to hold"),
        ("input.hold(1, \"jump\")", "takes the action's name first"),
        ("input.hold(\"jump\", 1, \"two\")", "takes the player third"),
    ] {
        let said = refused(source);
        assert!(said.starts_with("E0302 pilot.luau line 2: "), "{source}: {said}");
        assert!(said.contains(why), "{source}: {said}");
    }
    // One that never ends is stopped as any script is, and one that does not parse is none.
    assert!(refused("while true do end").starts_with("E0305 pilot.luau: "));
    let error = Game::new().pilot("function step(dt").err().unwrap();
    assert_eq!((error.code(), error.file()), ("E0301", "pilot.luau"));
    assert!(!Game::new().pilot("local function step(dt) end").unwrap().steps());
}

/// The calls of the table that lists them all (`parity.tsv`): not the names a script writes, nor
/// `tuning`, which is read by its keys.
fn calls() -> impl Iterator<Item = &'static str> {
    let calls = include_str!("../parity.tsv").lines().map(|line| line.split('\t').next().unwrap());
    calls.filter(|call| {
        !["state", "step", "on_scene", "on_restore", "tuning"].contains(call) && !call.is_empty()
    })
}

/// The calls a pilot is refused: those that write, and what no player of a game sees.
const REFUSED: &[&str] = &[
    "keeps_things",
    "world.checksum",
    "set",
    "spawn",
    "despawn",
    "emit",
    "send",
    "tween",
    "timer",
    "play",
    "place",
    "input.capture",
    "sound.loop",
    "sound.play",
    "sound.volume",
    "sound.effects",
    "sound.mono",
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
    "stream.hold",
    "scene.load",
    "frame.background",
    "frame.fps",
    "frame.scale",
    "frame.tier",
    "ui.focus",
    "save.get",
    "save.set",
    "save.delete",
    "save.slots",
    "mesh.make",
    "mesh.rewrite",
    "physics.impulse",
    "physics.force",
    "physics.pause",
    "nav.request",
    "nav.cancel",
];

/// Every call a pilot has, in the table's order, asked for something the world of
/// [`Everything`] has; and `script.state` and `input.hold`, which only a pilot has.
const ASKED: &[(&str, &str)] = &[
    ("find", "local hero = find('hero')"),
    ("get", "assert(get(hero, 'Hero', 'x') == 0)"),
    ("has", "assert(has(hero, 'Hero'))"),
    ("each", "assert(#each('Hero') == 1)"),
    ("events", "assert(#events('stepped') == 1)"),
    ("tagged", "assert(#tagged('good') == 1)"),
    ("placed", "assert(placed(hero) == 0)"),
    ("bone", "assert(bone(hero, 'hand') == 1)"),
    ("screen.project", "assert(screen.project(hero, 0, 0, -5) == 0)"),
    ("screen.ray", "assert(screen.ray(hero, 0, 0) == 0)"),
    ("print", "print(hero)"),
    ("library", "assert(library('kit.luau').twice(2) == 4)"),
    ("require", "assert(require('kit.luau').twice(2) == 4)"),
    ("data", "assert(data('waves.toml').first == 3)"),
    ("math.random", "assert(math.random(6) >= 1)"),
    ("math.roundeven", "assert(math.roundeven(2.5) == 2)"),
    ("bit32.mul", "assert(bit32.mul(3, 5) == 15)"),
    ("input.get", "assert(input.get('jump') == 0)"),
    ("input.held", "assert(not input.held('jump'))"),
    ("input.just_pressed", "assert(not input.just_pressed('jump'))"),
    ("input.just_released", "assert(not input.just_released('jump'))"),
    ("input.keys", "assert(#input.keys('jump') == 0)"),
    ("input.captured", "assert(not input.captured(0))"),
    ("input.person", "assert(input.person(0) and not input.person(1))"),
    ("stream.loaded", "assert(not stream.loaded(0, 0))"),
    ("scene.name", "assert(scene.name() == 'yard.toml')"),
    ("frame.size", "assert(frame.size() == 320)"),
    ("frame.safe", "assert(frame.safe() == 0)"),
    ("ui.focused", "assert(ui.focused() == hero)"),
    ("ui.measure", "assert(ui.measure('ab') == 16)"),
    ("quat.turn", "assert(quat.turn(0, 0, 0) == 0)"),
    ("quat.look", "assert(quat.look(0, 0, 1) == 0)"),
    ("quat.mul", "assert(quat.mul(0, 0, 0, 1, 0, 0, 0, 1) == 0)"),
    ("quat.slerp", "assert(quat.slerp(0, 0, 0, 1, 0, 0, 0, 1, 0.5) == 0)"),
    ("quat.rotate", "assert(quat.rotate(0, 0, 0, 1, 1, 2, 3) == 1)"),
    ("physics.linecast", "assert(physics.linecast(0, 0, 0, 0, 0, 9) == nil)"),
    ("physics.raycast", "assert(physics.raycast(0, 0, 0, 0, 0, 1, 9) == nil)"),
    ("physics.ray", "assert(physics.ray(0, 0, 0, 0, 0, 9) == nil)"),
    ("physics.cast", "assert(physics.cast(0, 0, 0, 1, 1, 1, 0, 0, 9) == nil)"),
    ("physics.overlap", "assert(#physics.overlap(0, 0, 0, 1, 1, 1) == 0)"),
    ("physics.ground", "assert(physics.ground(hero) == hero)"),
    ("physics.mass", "assert(physics.mass(hero) == 2)"),
    ("physics.wheels", "assert(physics.wheels(hero) == nil)"),
    ("physics.joint", "assert(physics.joint(hero) == nil)"),
    ("ground.at", "assert(ground.at(1, 2).height == 7)"),
    ("physics.paused", "assert(not physics.paused())"),
    // Twice: the path is left to the game that asked for it.
    ("nav.path", "assert(#nav.path(1) == 2 and #nav.path(1) == 2)"),
    ("script.state", "script.state('main.luau').steps = 50"),
    ("input.hold", "input.hold('jump')"),
];

/// Answers whatever a script can ask beside the world, with the one thing there is.
#[derive(Debug)]
struct Everything(Entity);

impl Queries for Everything {
    fn ray(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Option<RayHit> {
        None
    }

    fn cast(&self, _: (f32, f32), _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Option<RayHit> {
        None
    }

    fn overlap(&self, _: (f32, f32), _: (f32, f32), _: u32, _: Option<Entity>) -> Vec<Entity> {
        Vec::new()
    }

    fn ground(&self, _: Entity) -> Option<Entity> {
        Some(self.0)
    }

    fn mass(&self, _: Entity) -> Option<Mass> {
        None
    }

    fn mass3d(&self, _: Entity) -> Option<Mass3d> {
        Some(Mass3d { mass: 2.0, at: [0.0; 3], turning: [0.0; 9] })
    }
}

impl Grounds for Everything {
    fn at(&self, _: &World, _: f64, _: f64) -> Option<GroundAt> {
        Some(GroundAt { entity: self.0, height: 7.0, normal: [0.0, 1.0, 0.0], layers: Vec::new() })
    }
}

impl TextMeasure for Everything {
    fn measure(&self, text: &str, _: &str) -> Option<(f32, f32)> {
        Some((8.0 * text.len() as f32, 8.0))
    }
}

impl Focused for Everything {
    fn focused(&self, _: &World) -> Option<Entity> {
        Some(self.0)
    }
}

impl Skeleton for Everything {
    fn joint(&self, _: &World, _: Entity, _: &str, _: &[Written]) -> Result<Place, String> {
        Ok(Place { at: [1.0, 2.0, 3.0], ..Place::ORIGIN })
    }
}

/// The promise a play rests on: whatever a pilot asks, the game goes on as it would with no
/// pilot. A call the engine gains fails here until it is asked too, or is refused.
#[test]
fn a_pilot_that_makes_every_call_it_has_leaves_the_world_as_it_was() {
    let has = calls().filter(|call| !REFUSED.contains(call)).chain(["script.state", "input.hold"]);
    assert_eq!(has.collect::<Vec<_>>(), ASKED.iter().map(|(call, _)| *call).collect::<Vec<_>>());

    let mut game = Game::new();
    let hero = game.world.named("hero").unwrap();
    for part in [
        Space::Three.transform(),
        Schema::new("Tags").field("list", Value::Str("good".into())),
        Schema::new("Mesh").field("file", Value::Str("hero.glb".into())),
        ["fov", "near", "far"]
            .iter()
            .fold(Schema::new("Camera"), |part, name| part.field(*name, Value::F32(1.0))),
    ] {
        let part = game.world.declare(part).unwrap();
        game.world.insert(hero, part).unwrap();
    }
    let everything = Rc::new(Everything(hero));
    game.world.set_skeleton("hero.glb", Arc::new(Everything(hero)));
    game.host.set_queries(everything.clone());
    game.host.set_grounds(everything.clone());
    game.host.set_measure(everything.clone());
    game.host.set_focused(everything);
    game.host.add_data(
        "waves.toml",
        Data::table(vec![(frost_core::DataKey::Text("first".into()), Data::Number(3.0))]),
    );
    // One step of the game, a path it asked for and has not read, and the pilot's look.
    let rest = InputFrame::new(2, &game.map);
    game.host.step(&mut game.world, &rest, &game.map, 1.0 / 60.0).unwrap();
    let path = frost_core::nav_ask(&mut game.world, [0.0; 3], [9.0; 3]);
    let found = NavPath { partial: false, points: vec![[0.0; 3], [9.0; 3]] };
    frost_core::nav_answer(&mut game.world, vec![(path, found)]);
    let before = game.world.checksum();
    let asks: String = ASKED.iter().map(|(_, ask)| format!("{ask}\n")).collect();
    let mut pilot = game.pilot(&format!("function step()\n{asks}end")).unwrap();
    pilot.step(&mut game.world, &game.map, "yard.toml", 1.0 / 60.0).unwrap();
    assert_eq!(game.world.checksum(), before);
}

/// Every other call is refused in words. A call the engine gains fails here until somebody says
/// which it is: write it in `HAS` (`src/host/pilot.rs`) when it only reads, or in `REFUSED`.
#[test]
fn a_pilot_has_the_calls_that_read_and_every_other_is_refused() {
    let says = |call: &&str| {
        let said = refused(&format!("{call}()\nerror(\"it was called\")"));
        said.contains(&format!("a pilot has no `{call}`: it reads the game and holds its inputs"))
    };
    assert_eq!(calls().filter(says).collect::<Vec<_>>(), REFUSED);
}

/// The copy of the game's `state` has the loops the game plays, which are the game's to change.
#[test]
fn a_pilot_is_refused_a_loop_the_game_keeps() {
    for asked in ["set({ volume = 0 })", "stop()"] {
        let mut game = Game::new();
        let source = format!(
            "function step()\nlocal hum = script.state('main.luau').hum\nif hum then hum:{asked} end\nend"
        );
        let mut pilot = game.pilot(&source).unwrap();
        game.play(&mut pilot).unwrap();
        let said = game.play(&mut pilot).unwrap_err().to_string();
        assert!(said.starts_with("E0302 pilot.luau line 3: "), "{said}");
        assert!(said.contains("a pilot has no `sound`: it reads the game and holds its inputs"), "{said}");
    }
}

/// The world is handed back whatever the pilot's machine can no longer do.
#[test]
fn a_pilot_with_no_memory_left_hands_the_world_back() {
    let mut game = Game::new();
    let mut pilot = game
        .pilot(
            r#"
            local kept, n = table.create(20000), 0
            local function keep(make, given)
                kept[n + 1] = make(given)
                n += 1
            end
            function step()
                while pcall(keep, table.create, 6000) do end
                -- One table more after each refusal, so that each of its allocations is refused once.
                for _ = 1, 4000 do
                    if not pcall(keep, script.state, "main.luau") then pcall(keep, table.create, 0) end
                end
            end
            "#,
        )
        .unwrap();
    let before = game.world.checksum();
    let _ = pilot.step(&mut game.world, &game.map, "yard.toml", 1.0 / 60.0);
    assert_eq!(game.world.checksum(), before);
}
