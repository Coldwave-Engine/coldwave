//! The script API Luau has, from C#: `World`, `Input`, `Events`, `Sound`, `Music`, `Scene`,
//! `Frame`, `Tuning`, `Quat` and `Ui` (`dotnet/lib/`). Built and run only with the `dotnet`
//! feature, on a machine that has the .NET SDK:
//! `cargo test -p frost_script --features dotnet --test csharp_api`.
#![cfg(feature = "dotnet")]

use frost_core::{Data, InputFrame, InputMap, Part, PlayerId, Schema, SoundRequest, Value, World};
use frost_script::{CsharpHost, ScriptHost};

/// A world with a hero's parts, bullets (`Probe`) and the animation's `Tween`.
fn world() -> World {
    let mut world = World::new();
    world.declare(Schema::new("Transform").field("x", Value::F32(0.0)).field("y", Value::F32(0.0))).unwrap();
    world.declare(Schema::new("Text").field("text", Value::Str(String::new()))).unwrap();
    world.declare(Schema::new("Probe").field("n", Value::F32(0.0)).field("hits", Value::I32(0))).unwrap();
    let mut tween = Schema::new("Tween");
    for (field, default) in [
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
        tween = tween.field(field, default);
    }
    world.declare(tween).unwrap();
    world.seed(7);
    world
}

/// The input of step `at`: `move_x` swings, `fire` is held one step in three.
fn input(map: &InputMap, at: u32) -> InputFrame {
    let mut frame = InputFrame::new(1, map);
    let (move_x, fire) = (map.action("move_x").unwrap(), map.action("fire").unwrap());
    frame.set(PlayerId(0), move_x, [-1.0, 0.0, 0.5, 1.0][at as usize % 4]);
    frame.set(PlayerId(0), fire, if at.is_multiple_of(3) { 1.0 } else { 0.0 });
    frame
}

fn map() -> InputMap {
    let mut map = InputMap::new();
    map.declare("move_x");
    map.declare("fire");
    map
}

/// The world without what scripts keep: the one part a Luau and a C# script hold apart.
fn things(world: &World) -> u64 {
    world.checksum_of(|part| !matches!(part, Part::State { .. }))
}

// The bullets are counted before one is fired: a thing a C# step makes is in the world
// when the step returns, not in the columns the step holds (a Luau `each` after `spawn`
// would find it).
const LUAU: &str = r#"
function step(dt)
    local hero = find("hero")
    if hero == nil then
        hero = spawn("Transform", "Text", { name = "hero" })
        set(hero, "Transform", "x", 10)
        return
    end
    local x = get(hero, "Transform", "x") + input.get("move_x") * 60 * dt
    set(hero, "Transform", "x", x)
    local count = 0
    for _, bullet in each("Probe") do
        local n = get(bullet, "Probe", "n") - 1
        set(bullet, "Probe", "n", n)
        count += 1
        if n <= 0 then
            despawn(bullet)
            send("gone", hero, n)
        end
    end
    if input.held("fire") then
        local bullet = spawn("Probe", "Transform")
        set(bullet, "Probe", "n", math.random(1, 6))
        set(bullet, "Transform", "x", x)
        set(bullet, "Transform", "y", math.random() * 100)
        sound.play("pew.wav", { vary = 0.2, x = x })
        tween(bullet, "Transform", "y", 0, 0.5, { ease = "out_quad" })
    end
    set(hero, "Text", "text", "BULLETS " .. tostring(count))
end
"#;

const CSHARP: &str = r#"
using Coldwave;

public static class Shooter
{
    public static void Step(float dt, ProbeColumns probe)
    {
        Thing hero = World.Find("hero");
        if (hero.Place == 0)
        {
            hero = World.Spawn("Transform", "Text", name: "hero");
            World.Set(hero, "Transform", "x", 10);
            return;
        }
        double x = (double)(float)World.Get(hero, "Transform", "x") + Input.Get("move_x") * 60 * (double)dt;
        World.Set(hero, "Transform", "x", x);
        int count = 0;
        for (int row = 0; row < probe.Rows; row++)
        {
            double n = (double)probe.N[row] - 1;
            probe.N[row] = (float)n;
            count += 1;
            if (n <= 0)
            {
                World.Despawn(probe.Thing(row));
                World.Send("gone", hero, n);
            }
        }
        if (Input.Held("fire"))
        {
            Thing bullet = World.Spawn("Probe", "Transform");
            World.Set(bullet, "Probe", "n", World.Random(1, 6));
            World.Set(bullet, "Transform", "x", x);
            World.Set(bullet, "Transform", "y", World.Random() * 100);
            Sound.Play("pew.wav", vary: 0.2, x: x);
            World.Tween(bullet, "Transform", "y", 0, 0.5, ease: "out_quad");
        }
        World.Set(hero, "Text", "text", "BULLETS " + count);
    }
}
"#;

#[test]
fn the_same_calls_in_luau_and_in_csharp_make_the_same_world_step_for_step() {
    let map = map();
    let (mut luau_world, mut csharp_world) = (world(), world());
    let mut luau = ScriptHost::new();
    luau.set_frame(320.0, 180.0);
    luau.load("shooter.luau", LUAU).unwrap();
    luau.keep(&mut luau_world).unwrap();
    let mut csharp = CsharpHost::new();
    csharp.set_frame(320.0, 180.0);
    csharp.load("shooter.cs", CSHARP).unwrap();
    csharp.settle(&mut csharp_world).unwrap();
    for at in 0..240 {
        let frame = input(&map, at);
        luau.step(&mut luau_world, &frame, &map, 1.0 / 60.0).unwrap();
        csharp.play(&mut csharp_world, &frame, &map, 1.0 / 60.0).unwrap();
        assert_eq!(things(&luau_world), things(&csharp_world), "the worlds part at step {at}");
        assert_eq!(luau.take_sounds(), csharp.take_sounds(), "the sounds part at step {at}");
        let gone = |world: &World| world.events().len();
        assert_eq!(gone(&luau_world), gone(&csharp_world), "the events part at step {at}");
        luau_world.clear_events();
        csharp_world.clear_events();
    }
    let hero = csharp_world.named("hero").unwrap();
    let text = csharp_world.get(hero, csharp_world.component("Text").unwrap(), "text").unwrap();
    assert!(matches!(&text, Value::Str(said) if said.starts_with("BULLETS ")), "{text:?}");
    let tweens = csharp_world.len(csharp_world.component("Tween").unwrap());
    assert!(tweens > 0, "tweens were made");
}

#[test]
fn a_thing_made_in_a_step_is_kept_in_the_struct_as_the_thing_it_became() {
    let source = r#"
using Coldwave;

[State]
public struct Kept
{
    public Thing Made, Before;
    public int Steps;
}

public static class Maker
{
    public static void Step(float dt, ref Kept kept)
    {
        kept.Steps += 1;
        if (kept.Steps == 1)
        {
            kept.Made = World.Spawn("Transform", name: "made");
            World.Set(kept.Made, "Transform", "x", 4.5);
            // Asked again before the step returns: it is to come, and has no row, no read.
            if (World.Find("made").Place != 0) throw new System.Exception("found before it was made");
        }
        if (kept.Steps == 2)
        {
            if (!kept.Made.Is(World.Find("made"))) throw new System.Exception("kept another thing");
            if (World.Get(kept.Made, "Transform", "x") != 4.5) throw new System.Exception("not written");
            kept.Before = kept.Made;
            World.Despawn(kept.Made);
        }
        if (kept.Steps == 3 && World.Has(kept.Before, "Transform")) throw new System.Exception("not gone");
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("maker.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let made = world.named("made").expect("made when the step returned");
    let number = f64::from(made.generation()) * 4_294_967_296.0 + f64::from(made.index());
    let Some(Data::Table(kept)) = world.state("maker.cs") else { panic!("nothing kept") };
    let field = |name: &str| {
        kept.iter().find(|(key, _)| matches!(key, frost_core::DataKey::Text(key) if key == name))
    };
    assert_eq!(field("Made").map(|(_, value)| value.clone()), Some(Data::Number(number)));
    host.step(&mut world, 0.5).unwrap();
    host.step(&mut world, 0.5).unwrap();
    assert!(world.named("made").is_none());
}

#[test]
fn a_call_that_cannot_be_done_stops_the_step_on_the_scripts_own_line_and_column() {
    let source = "using Coldwave;\n\npublic static class Wrong\n{\n    public static void Step(float dt)\n    {\n        float x = 1;\n        x += Input.Get(\"jump\");\n    }\n}\n";
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("wrong.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let map = map();
    let error = host.play(&mut world, &input(&map, 0), &map, 0.5).unwrap_err();
    assert_eq!((error.code(), error.line()), ("E0302", Some(8)), "{error}");
    assert_eq!(error.fault().map(|fault| fault.column), Some(9), "{error}");
    assert_eq!(
        error.to_string(),
        "E0302 wrong.cs line 8: no input action is named \"jump\". Check the spelling against the game's input map"
    );
}

#[test]
fn on_scene_scenes_tuning_the_frame_and_music_reach_the_host() {
    let source = r#"
using Coldwave;

[State]
public struct Seen
{
    public int Scenes;
    public double Jump, Width;
}

public static class Director
{
    public static void OnScene(string scene, ref Seen seen)
    {
        seen.Scenes += 1;
        World.Spawn("Text", name: "title");
        World.Print("scene " + scene + " is " + Scene.Name());
    }

    public static void Step(float dt, ref Seen seen)
    {
        seen.Jump = Tuning.Get("jump");
        seen.Width = Frame.Size().Width;
        Music.Play("theme.ogg", 0.5);
        if (seen.Scenes == 1) Scene.Load("two.toml");
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    host.set_frame(320.0, 180.0);
    host.tune([("jump".to_owned(), 300.0)]);
    host.load("director.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    let map = map();
    host.scene_started(&mut world, &input(&map, 0), &map, "one.toml").unwrap();
    assert!(world.named("title").is_some(), "OnScene's thing is in the world");
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(host.take_scene().as_deref(), Some("two.toml"));
    assert_eq!(host.take_sounds(), vec![SoundRequest::Music { name: "theme.ogg".to_owned(), volume: 0.5 }]);
    let Some(Data::Table(kept)) = world.state("director.cs") else { panic!("nothing kept") };
    let numbers: Vec<String> = kept.iter().map(|(key, value)| format!("{key:?}={value:?}")).collect();
    assert_eq!(
        numbers,
        ["Text(\"Jump\")=Number(300.0)", "Text(\"Scenes\")=Number(1.0)", "Text(\"Width\")=Number(320.0)"]
    );
}

#[test]
fn a_turn_is_luaus_to_the_bit() {
    let csharp = r#"
using Coldwave;

[State]
public struct Turned { public double X, Y, Z, W, Rx; }

public static class Turner
{
    public static void Step(float dt, ref Turned t)
    {
        var q = Quat.Mul(Quat.Turn(30, 12.5, -7), Quat.Look(0.3, -2, 5));
        q = Quat.Slerp(q, Quat.Turn(-100, 3, 1), 0.37);
        (t.X, t.Y, t.Z, t.W) = q;
        t.Rx = Quat.Rotate(q, 1, 2, 3).X;
    }
}
"#;
    let luau = r#"
function step(dt)
    local ax, ay, az, aw = quat.turn(30, 12.5, -7)
    local bx, by, bz, bw = quat.look(0.3, -2, 5)
    local x, y, z, w = quat.mul(ax, ay, az, aw, bx, by, bz, bw)
    local cx, cy, cz, cw = quat.turn(-100, 3, 1)
    x, y, z, w = quat.slerp(x, y, z, w, cx, cy, cz, cw, 0.37)
    state.X, state.Y, state.Z, state.W = x, y, z, w
    state.Rx = quat.rotate(x, y, z, w, 1, 2, 3)
end
"#;
    let (mut one, mut two) = (world(), world());
    let mut host = CsharpHost::new();
    host.load("turner.cs", csharp).unwrap();
    host.settle(&mut one).unwrap();
    host.step(&mut one, 0.5).unwrap();
    let mut other = ScriptHost::new();
    other.load("turner.luau", luau).unwrap();
    other.keep(&mut two).unwrap();
    let map = map();
    other.step(&mut two, &input(&map, 0), &map, 0.5).unwrap();
    assert_eq!(one.state("turner.cs"), two.state("turner.luau"));
}

#[test]
fn a_script_that_does_not_compile_is_refused_with_its_line_and_column() {
    let source = "using Coldwave;\n\npublic static class Wrong\n{\n    public static void Step(float dt)\n    {\n        float x = 1;\n        x += Nothing;\n    }\n}\n";
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("wrong.cs", source).unwrap();
    let error = host.settle(&mut world).unwrap_err();
    assert_eq!((error.code(), error.line(), error.column()), ("E0309", Some(8), Some(14)), "{error}");
}

#[test]
fn a_whole_number_set_through_a_call_is_kept_to_the_last_unit() {
    let source = r#"
using Coldwave;

public static class Big
{
    public static void Step(float dt)
    {
        Thing made = World.Spawn("Probe");
        World.Set(made, "Probe", "hits", 16777217);
        World.Set(made, "Probe", "n", 16777217);
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("big.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let probe = world.component("Probe").unwrap();
    let made = world.entities(probe).next().unwrap();
    // A whole-number field is 32 bits; a number field is a 32-bit float, which rounds.
    assert_eq!(world.get(made, probe, "hits").unwrap(), Value::I32(16_777_217));
    assert_eq!(world.get(made, probe, "n").unwrap(), Value::F32(16_777_216.0));
}

/// Saves kept in memory, as a test keeps them.
#[derive(Default)]
struct Kept(std::cell::RefCell<std::collections::BTreeMap<String, Data>>);

impl frost_core::Saves for Kept {
    fn get(&self, slot: &str) -> Result<Option<Data>, String> {
        Ok(self.0.borrow().get(slot).cloned())
    }
    fn set(&self, slot: &str, data: Data) -> Result<(), String> {
        self.0.borrow_mut().insert(slot.to_owned(), data);
        Ok(())
    }
    fn delete(&self, slot: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(slot);
        Ok(())
    }
    fn slots(&self) -> Vec<String> {
        self.0.borrow().keys().cloned().collect()
    }
}

/// A level as a data file is read: `waves` a list of tables, `name` text.
fn level() -> Data {
    use frost_core::DataKey;
    let wave = |count: f64| Data::table(vec![(DataKey::Text("count".into()), Data::Number(count))]);
    Data::table(vec![
        (DataKey::Text("name".into()), Data::Text("one".to_owned())),
        (
            DataKey::Text("waves".into()),
            Data::table(vec![(DataKey::Number(1.0), wave(3.0)), (DataKey::Number(2.0), wave(5.5))]),
        ),
    ])
}

#[test]
fn saves_and_data_files_in_csharp_are_luaus_and_a_library_is_compiled_into_the_script() {
    let luau = r#"
function step(dt)
    local level = data("levels/one.toml")
    local best = save.get("profile")
    local runs = if best then best.runs else 0
    save.set("profile", { runs = runs + 1, best = { time = level.waves[2].count * runs, name = level.name } })
    if runs == 3 then save.delete("profile") end
    local probe = find("probe") or spawn("Probe", { name = "probe" })
    set(probe, "Probe", "n", #level.waves + #save.slots() * 10)
end
"#;
    let kit = "namespace Kit\n{\n    public static class Sums\n    {\n        public static double Twice(double x) => 2 * x;\n    }\n}\n";
    let csharp = r#"
using Coldwave;

public static class Saver
{
    public static void Step(float dt)
    {
        Table level = Data.Get("levels/one.toml");
        Table? best = Save.Get("profile");
        double runs = best?.GetNumber("runs") ?? 0;
        Save.Set("profile", new Table().Set("runs", runs + 1).Set("best.time", level.GetNumber("waves.2.count") * runs).Set("best.name", level.GetString("name")));
        if (runs == 3) Save.Delete("profile");
        Thing probe = World.Find("probe");
        if (probe.Place == 0) probe = World.Spawn("Probe", name: "probe");
        World.Set(probe, "Probe", "n", Kit.Sums.Twice(level.Count("waves")) / 2 + Save.Slots().Length * 10);
    }
}
"#;
    let (luau_saves, csharp_saves) = (std::rc::Rc::new(Kept::default()), std::rc::Rc::new(Kept::default()));
    let (mut one, mut other) = (world(), world());
    let mut luau_host = ScriptHost::new();
    luau_host.set_saves(luau_saves.clone());
    luau_host.add_data("levels/one.toml", level());
    luau_host.load("saver.luau", luau).unwrap();
    luau_host.keep(&mut one).unwrap();
    let mut csharp_host = CsharpHost::new();
    csharp_host.set_saves(csharp_saves.clone());
    csharp_host.add_data("levels/one.toml", level());
    csharp_host.add_library("lib/kit.cs", kit);
    csharp_host.load("saver.cs", csharp).unwrap();
    csharp_host.settle(&mut other).unwrap();
    let map = map();
    for at in 0..6 {
        luau_host.step(&mut one, &input(&map, at), &map, 0.5).unwrap();
        csharp_host.play(&mut other, &input(&map, at), &map, 0.5).unwrap();
        assert_eq!(things(&one), things(&other), "the worlds part at step {at}");
        assert_eq!(*luau_saves.0.borrow(), *csharp_saves.0.borrow(), "the saves part at step {at}");
    }
    assert!(csharp_saves.0.borrow().contains_key("profile"), "saved again after the delete");

    // An error in a library is that file's, at its own line.
    let mut host = CsharpHost::new();
    host.add_library("lib/kit.cs", &kit.replace("2 * x", "2 * y"));
    host.load("saver.cs", csharp).unwrap();
    let error = host.settle(&mut world()).unwrap_err();
    // What the error is about is the library's file and line, in its fields as in its words.
    assert_eq!((error.code(), error.file(), error.line()), ("E0309", "lib/kit.cs", Some(5)), "{error}");
    assert!(error.column().is_some(), "{error}");
    assert!(
        error
            .to_string()
            .starts_with("E0309 lib/kit.cs line 5: the library did not compile with saver.cs: CS0103"),
        "{error}"
    );
}

#[test]
fn on_restore_is_called_once_before_the_next_step_after_the_game_was_put_back() {
    let source = r#"
using Coldwave;

[State]
public struct Seen { public int Restores, Cache; }

public static class Cached
{
    static int cache = -1;

    public static void OnRestore() => cache = -1;

    public static void Step(float dt, ref Seen seen)
    {
        if (cache < 0) { cache = 7; seen.Restores += 1; }
        seen.Cache = cache;
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("cached.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    host.step(&mut world, 0.5).unwrap();
    host.step(&mut world, 0.5).unwrap();
    host.put_back("one.toml");
    host.step(&mut world, 0.5).unwrap();
    host.step(&mut world, 0.5).unwrap();
    let Some(Data::Table(kept)) = world.state("cached.cs") else { panic!("nothing kept") };
    let restores =
        kept.iter().find(|(key, _)| matches!(key, frost_core::DataKey::Text(key) if key == "Restores"));
    assert_eq!(
        restores.map(|(_, value)| value.clone()),
        Some(Data::Number(2.0)),
        "built once at the start and once after the put back"
    );
}

#[test]
fn a_menu_in_csharp_asks_the_network_and_reads_where_it_stands_as_luau_does() {
    let source = r#"
using Coldwave;

[State]
public struct Asked
{
    public bool Seen;
}

public static class Menu
{
    public static void Step(float dt, ref Asked asked)
    {
        Net.Host();
        Net.Join("127.0.0.1:7170");
        Net.Cancel();
        NetState now = Net.State();
        string seen = now.Phase + " " + now.Player + " " + now.Joined + "/" + now.Players + " " + now.Address
            + " " + now.Words + " " + now.RefusedCode + " " + now.Refused + " " + Net.Player() + " " + now.Room + " " + now.Invited + " " + Net.Window();
        World.Print(seen);
        asked.Seen = seen == "joining -1 0/2 127.0.0.1:7170 waiting for the host E0541 other files. -1 K7MX2Q 2QXM7K 12";
    }
}
"#;
    let mut world = world();
    let mut host = CsharpHost::new();
    host.load("menu.cs", source).unwrap();
    host.settle(&mut world).unwrap();
    host.set_net(frost_core::NetState {
        phase: frost_core::NetPhase::Joining,
        player: None,
        players: 2,
        joined: 0,
        window: 12,
        address: Some("127.0.0.1:7170".into()),
        words: Some("waiting for the host".into()),
        refused: Some(("E0541".into(), "other files.".into())),
        room: Some("K7MX2Q".into()),
        invited: Some("2QXM7K".into()),
    });
    host.step(&mut world, 0.5).unwrap();
    assert_eq!(
        host.take_net(),
        [
            frost_core::NetRequest::Host { address: None },
            frost_core::NetRequest::Join { address: Some("127.0.0.1:7170".into()) },
            frost_core::NetRequest::Cancel,
        ]
    );
    let Some(Data::Table(kept)) = world.state("menu.cs") else { panic!("nothing kept") };
    let seen = format!("{kept:?}");
    assert!(seen.contains("Bool(true)"), "what C# read of the network is what Luau reads: {seen}");

    host.set_net(frost_core::NetState { phase: frost_core::NetPhase::Playing, ..Default::default() });
    let error = host.step(&mut world, 0.5).unwrap_err().to_string();
    assert!(
        error.contains("E0544: `Net.Host` is refused while the game plays with other players"),
        "{error}"
    );
}

/// A ground that is a slope rising 0.5 a metre along x, up to x = 10, with two layers:
/// what `ground.at` and `Ground.At` are handed in place of a game's cooked grounds.
struct Slope(frost_core::Entity);

impl frost_core::Grounds for Slope {
    fn at(&self, _: &World, x: f64, z: f64) -> Option<frost_core::GroundAt> {
        (x < 10.0).then(|| frost_core::GroundAt {
            entity: self.0,
            height: x * 0.5 + z * 0.0,
            normal: [-0.4472136, 0.8944272, 0.0],
            layers: vec![0.25, 0.75],
        })
    }
}

#[test]
fn the_ground_under_a_point_is_luaus_to_the_bit() {
    let csharp = r#"
using Coldwave;

[State]
public struct Under { public double Height, Ny, Second, Count, Off; }

public static class Asker
{
    public static void Step(float dt, ref Under u)
    {
        GroundAt? at = Ground.At(3.5, 1);
        u.Height = at!.Value.Height;
        u.Ny = at.Value.Normal.Y;
        u.Second = at.Value.Layers[1];
        u.Count = at.Value.Layers.Length;
        u.Off = Ground.At(12, 0) == null ? 1 : 0;
    }
}
"#;
    let luau = r#"
function step(dt)
    local at = ground.at(3.5, 1)
    state.Height, state.Ny, state.Second, state.Count = at.height, at.ny, at.layers[2], #at.layers
    state.Off = if ground.at(12, 0) == nil then 1 else 0
end
"#;
    let (mut one, mut two) = (world(), world());
    let (field_one, field_two) = (one.spawn(), two.spawn());
    let mut host = CsharpHost::new();
    host.set_grounds(std::rc::Rc::new(Slope(field_one)));
    host.load("asker.cs", csharp).unwrap();
    host.settle(&mut one).unwrap();
    host.step(&mut one, 0.5).unwrap();
    let mut other = ScriptHost::new();
    other.set_grounds(std::rc::Rc::new(Slope(field_two)));
    other.load("asker.luau", luau).unwrap();
    other.keep(&mut two).unwrap();
    let map = map();
    other.step(&mut two, &input(&map, 0), &map, 0.5).unwrap();
    assert_eq!(one.state("asker.cs"), two.state("asker.luau"));
    let Some(Data::Table(kept)) = one.state("asker.cs") else { panic!("nothing kept") };
    assert_eq!(kept.len(), 5);
}

/// `frame.safe` and `frame.background` from Luau and C#: the insets a phone gives a frame
/// under its notch, written into a thing, and the colour behind everything, kept in the
/// world. The same insets make the same world in both, and the colour is the one asked.
#[test]
fn the_frame_s_safe_insets_and_its_background_are_the_same_from_luau_and_csharp() {
    let luau_source = r#"
function step(dt)
    local hero = find("hero")
    if hero == nil then
        hero = spawn("Transform", { name = "hero" })
    end
    local left, right, top, bottom = frame.safe()
    set(hero, "Transform", "x", left + right * 1000)
    set(hero, "Transform", "y", top + bottom * 1000)
    frame.background(0x102030)
end
"#;
    let csharp_source = r#"
using Coldwave;

public static class Edges
{
    public static void Step(float dt)
    {
        Thing hero = World.Find("hero");
        if (hero.Place == 0)
        {
            hero = World.Spawn("Transform", name: "hero");
            return;
        }
        var safe = Frame.Safe();
        World.Set(hero, "Transform", "x", safe.Left + safe.Right * 1000);
        World.Set(hero, "Transform", "y", safe.Top + safe.Bottom * 1000);
        Frame.Background(0x102030);
    }
}
"#;
    let map = map();
    let insets = [77.0, 0.0, 0.0, 38.5];
    let (mut luau_world, mut csharp_world) = (world(), world());
    let mut luau = ScriptHost::new();
    luau.set_frame(1467.0, 660.0);
    luau.set_safe(insets);
    luau.load("edges.luau", luau_source).unwrap();
    luau.keep(&mut luau_world).unwrap();
    let mut csharp = CsharpHost::new();
    csharp.set_frame(1467.0, 660.0);
    csharp.set_safe(insets);
    csharp.load("edges.cs", csharp_source).unwrap();
    csharp.settle(&mut csharp_world).unwrap();
    // The C# step makes the hero in its first step and writes it from the second; the
    // Luau one makes and writes it in its first. Two steps each: the same world.
    for _ in 0..2 {
        let frame = input(&map, 0);
        luau.step(&mut luau_world, &frame, &map, 1.0 / 60.0).unwrap();
        csharp.play(&mut csharp_world, &frame, &map, 1.0 / 60.0).unwrap();
    }
    let place = |world: &World| {
        let hero = world.named("hero").unwrap();
        let transform = world.component("Transform").unwrap();
        (world.get(hero, transform, "x").unwrap(), world.get(hero, transform, "y").unwrap())
    };
    assert_eq!(place(&csharp_world), (Value::F32(77.0), Value::F32(38500.0)), "Frame.Safe gives the insets");
    assert_eq!(place(&luau_world), place(&csharp_world));
    for world in [&luau_world, &csharp_world] {
        assert_eq!(world.state(frost_core::FRAME_BACKGROUND), Some(&Data::Number(f64::from(0x10_2030))));
    }
    assert_eq!(things(&luau_world), things(&csharp_world), "the same world, the colour in it");
    // A colour that is not one is refused, in C# as in Luau.
    let mut wrong = CsharpHost::new();
    let refused = "using Coldwave;\npublic static class Wrong\n{\n    public static void Step(float dt) { Frame.Background(-1); }\n}\n";
    wrong.load("wrong.cs", refused).unwrap();
    let mut wrong_world = world();
    wrong.settle(&mut wrong_world).unwrap();
    let failed = wrong.play(&mut wrong_world, &input(&map, 0), &map, 1.0 / 60.0).unwrap_err().to_string();
    assert!(failed.contains("Frame.Background needs a colour"), "{failed}");
}

#[test]
fn a_name_from_before_is_asked_of_the_engine_once_for_a_line_and_told_to_every_game() {
    // `Writes.Order` is one more with each call that reaches the engine: the script counts its own.
    const OLD: &str = r#"using Coldwave;
public static class Main
{
    public static void OnScene(string scene) { }
    public static void Step(float dt, ProbeColumns probe)
    {
        uint before = Writes.Order;
        for (int i = 0; i < 10; i++) Input.Get(0, "move_x");
        Input.Held(0, "fire");
        probe.Hits[0] = (int)(Writes.Order - before);
    }
}
"#;
    let warned = [
        "W0314 old.cs: line 8: `Input.Get(player, action)` is now `Input.Get(action, player)`.",
        "W0314 old.cs: line 9: `Input.Held(player, action)` is now `Input.Held(action, player)`.",
    ];
    // Two games: the second is told too, though the first was.
    for _ in 0..2 {
        let (mut world, map) = (world(), map());
        let probe = world.component("Probe").unwrap();
        let thing = world.spawn();
        world.insert(thing, probe).unwrap();
        let mut host = CsharpHost::new();
        host.load("old.cs", OLD).unwrap();
        host.settle(&mut world).unwrap();
        let mut crossed = Vec::new();
        for at in 0..4 {
            let frame = input(&map, at);
            if at == 2 {
                host.scene_started(&mut world, &frame, &map, "next").unwrap();
            }
            host.play(&mut world, &frame, &map, 0.1).unwrap();
            crossed.push(world.get(thing, probe, "hits").unwrap());
        }
        // Eleven questions, and the two notices in the first step and after a scene began.
        assert_eq!(crossed, [13, 11, 13, 11].map(Value::I32));
        let said = host.warnings();
        assert_eq!(said.len(), 2, "{said:?}");
        for (said, warned) in said.iter().zip(warned) {
            assert!(said.starts_with(warned), "{said}");
        }
    }
}

#[test]
fn a_notice_of_a_name_from_before_is_not_state() {
    // Two games in one library can share what was said, and one then miss a notice. That may
    // cost a warning and never a checksum: a game is the same whether it is told in a step or
    // not, with the old names and the new, what it writes before and after the notice too.
    const SCRIPT: &str = r#"using Coldwave;
public static class Main
{
    public static void OnScene(string scene) { }
    public static void Step(float dt)
    {
        Thing before = World.Spawn("Probe");
        World.Set(before, "Probe", "n", World.Random());
        float move = Input.Get(0, "move_x");
        Thing after = World.Spawn("Transform", "Probe");
        World.Set(after, "Transform", "x", move + World.Random());
        if (Input.Held(0, "fire")) World.Despawn(before);
    }
}
"#;
    let new = SCRIPT.replace("(0, \"move_x\")", "(\"move_x\")").replace("(0, \"fire\")", "(\"fire\")");
    let map = map();
    // `again`: a scene begins before each step, so the notices are sent in every one.
    let play = |source: &str, again: bool| {
        let mut world = world();
        let mut host = CsharpHost::new();
        host.load("old.cs", source).unwrap();
        host.settle(&mut world).unwrap();
        let sums: Vec<u64> = (0..12)
            .map(|at| {
                let frame = input(&map, at);
                if again {
                    host.scene_started(&mut world, &frame, &map, "next").unwrap();
                }
                host.play(&mut world, &frame, &map, 0.1).unwrap();
                world.checksum()
            })
            .collect();
        (sums, host.warnings().len())
    };
    let (told, notices) = play(SCRIPT, false);
    assert_eq!(notices, 2);
    assert_eq!(play(SCRIPT, true), (told.clone(), 2));
    assert_eq!(play(&new, false), (told, 0));
}
