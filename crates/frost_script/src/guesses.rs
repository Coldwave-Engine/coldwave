//! What people and agents new to the engine write first, from other engines (Unity,
//! Roblox, Defold, LÖVE, Godot), and the call that does it here. A script that fails on
//! one of these names is told the right call and shown a line that works, in place of a
//! bare "attempt to call a nil value" or a compiler's "does not exist". A name the engine
//! takes as written is not here: it is in the reference.
//!
//! `tests/guesses.rs` holds every guess a blind study of the API recorded to the outcome
//! it has now: taken as written, a warning that names the right call, or one of these.

/// A guessed name, the engine's call for it, and a line that works.
pub struct Guess {
    /// As written: `input.getAxis`, `timer.after`, `Instantiate`.
    pub written: &'static str,
    /// The engine's call.
    pub right: &'static str,
    /// A line that does what the guess meant.
    pub example: &'static str,
}

const fn g(written: &'static str, right: &'static str, example: &'static str) -> Guess {
    Guess { written, right, example }
}

/// Luau. A dotted name matches as written (`input.getAxis`); a bare one only where it is
/// called (`wait(`) or, with `:`, as a method (`:destroy`).
pub const LUAU: &[Guess] = &[
    g("input.getAxis", "input.get", "local x = input.get(\"move_x\")"),
    g("input.GetAxis", "input.get", "local x = input.get(\"move_x\")"),
    g("input.get_axis", "input.get", "local x = input.get(\"move_x\")"),
    g("input.axis", "input.get", "local x = input.get(\"move_x\")"),
    g("input.isKeyPressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.isKeyDown", "input.held", "if input.held(\"jump\") then ... end"),
    g("input.isDown", "input.held", "if input.held(\"jump\") then ... end"),
    g("input.is_down", "input.held", "if input.held(\"jump\") then ... end"),
    g("input.down", "input.held", "if input.held(\"jump\") then ... end"),
    g("input.pressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.wasPressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.was_pressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.isPressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.is_pressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.getKeyDown", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("input.released", "input.just_released", "if input.just_released(\"jump\") then ... end"),
    g("world.spawn", "spawn", "local e = spawn(\"Enemy\", { Transform = { x = 10, y = 20 } })"),
    g("world.instantiate", "spawn", "local e = spawn(\"Enemy\", { Transform = { x = 10, y = 20 } })"),
    g("world.create", "spawn", "local e = spawn(\"Enemy\", { Transform = { x = 10, y = 20 } })"),
    g("instantiate", "spawn", "local e = spawn(\"Enemy\", { Transform = { x = 10, y = 20 } })"),
    g("Instantiate", "spawn", "local e = spawn(\"Enemy\", { Transform = { x = 10, y = 20 } })"),
    g("world.destroy", "despawn", "despawn(e)"),
    g("world.despawn", "despawn", "despawn(e)"),
    g("destroy", "despawn", "despawn(e)"),
    g("Destroy", "despawn", "despawn(e)"),
    g("queue_free", "despawn", "despawn(e)"),
    g("console.log", "print", "print(\"hi\", n)"),
    g("print_debug", "print", "print(\"hi\", n)"),
    g("is_action_just_pressed", "input.just_pressed", "if input.just_pressed(\"jump\") then ... end"),
    g("change_scene", "scene.load", "scene.load(\"level2.toml\")"),
    g("get_nodes_in_group", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("love.audio.play", "sound.play", "sound.play(\"sounds/hit.wav\")"),
    g("PlayOneShot", "sound.play", "sound.play(\"sounds/hit.wav\")"),
    g("world.find", "find", "local hero = find(\"hero\")"),
    g("world.findAll", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("world.findWithTag", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("world.findByTag", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("world.query", "each", "for _, e in each(\"Enemy\", \"Transform\") do ... end"),
    g("findAll", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("findWithTag", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("findByTag", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("findAllWithTag", "tagged", "for _, e in tagged(\"enemy\") do ... end"),
    g("audio.play", "sound.play", "sound.play(\"sounds/hit.wav\", { volume = 0.5 })"),
    g("audio.playSound", "sound.play", "sound.play(\"sounds/hit.wav\")"),
    g("sfx.play", "sound.play", "sound.play(\"sounds/hit.wav\")"),
    g("sound.playOnce", "sound.play", "sound.play(\"sounds/hit.wav\")"),
    g("music.playMusic", "music.play", "music.play(\"theme.ogg\")"),
    g("vibrate", "haptic.play", "haptic.play(\"light\")"),
    g("vibrate_handheld", "haptic.play", "haptic.play(\"light\")"),
    g("timer.after", "timer", "timer(2, \"spawn\")  -- then: for _ in events(\"spawn\") do ... end"),
    g("timer.every", "timer", "timer(2, \"spawn\", nil, { loop = true })"),
    g("timer.start", "timer", "timer(2, \"spawn\")"),
    g("timer.new", "timer", "timer(2, \"spawn\")"),
    g("task.delay", "timer", "timer(2, \"spawn\")  -- then: for _ in events(\"spawn\") do ... end"),
    g("task.wait", "timer", "timer(2, \"spawn\")  -- a step never waits: count with a timer's event"),
    g("after", "timer", "timer(2, \"spawn\")  -- then: for _ in events(\"spawn\") do ... end"),
    g("every", "timer", "timer(2, \"spawn\", nil, { loop = true })"),
    g(
        "find_nearest",
        "tagged",
        "for _, e in tagged(\"enemy\") do ... end  -- or each(\"Enemy\", \"Transform\"), keeping the nearest",
    ),
    g(
        "findNearest",
        "tagged",
        "for _, e in tagged(\"enemy\") do ... end  -- or each(\"Enemy\", \"Transform\"), keeping the nearest",
    ),
    g(
        "nearest",
        "tagged",
        "for _, e in tagged(\"enemy\") do ... end  -- or each(\"Enemy\", \"Transform\"), keeping the nearest",
    ),
    g("delay", "timer", "timer(2, \"spawn\")"),
    g("wait", "timer", "timer(2, \"spawn\")  -- a step never waits: count with a timer's event"),
    g("setTimeout", "timer", "timer(2, \"spawn\")"),
    g("tween.to", "tween", "tween(e, \"Transform\", \"x\", 200, 0.5, { ease = \"out_quad\" })"),
    g("tween.new", "tween", "tween(e, \"Transform\", \"x\", 200, 0.5)"),
    g("tween.create", "tween", "tween(e, \"Transform\", \"x\", 200, 0.5)"),
    g("ui.setText", "set", "set(find(\"score\"), \"Text\", \"text\", \"Score: \" .. n)"),
    g("ui.text", "set", "set(find(\"score\"), \"Text\", \"text\", \"Score: \" .. n)"),
    g("ui.label", "set", "set(find(\"score\"), \"Text\", \"text\", \"Score: \" .. n)"),
    g("camera.follow", "Follow", "in the scene: [camera] Follow = { of = \"hero\" }"),
    g("camera.setTarget", "Follow", "in the scene: [camera] Follow = { of = \"hero\" }"),
    g("math.randomseed", "seed", "seed = 42 in the project file: math.random is seeded by it"),
    g("Random.new", "math.random", "local roll = math.random(1, 6)"),
    g("random.range", "math.random", "local roll = math.random(1, 6)"),
    g("animation.play", "play", "play(e, \"run\")"),
    g("animator.play", "play", "play(e, \"run\")"),
    g("anim.play", "play", "play(e, \"run\")"),
    g("sprite.play", "play", "play(e, \"run\")"),
    g("particles.emit", "emit", "emit(find(\"sparks\"), 30)"),
    g("particles.burst", "emit", "emit(find(\"sparks\"), 30)"),
    g("emitter.emit", "emit", "emit(find(\"sparks\"), 30)"),
    g("scene.change", "scene.load", "scene.load(\"level2.toml\")"),
    g("scene.goto", "scene.load", "scene.load(\"level2.toml\")"),
    g("scene.switch", "scene.load", "scene.load(\"level2.toml\")"),
    g("scene.loadScene", "scene.load", "scene.load(\"level2.toml\")"),
    g("storage.get", "save.get", "local profile = save.get(\"profile\")"),
    g("storage.set", "save.set", "save.set(\"profile\", { best = 10 })"),
    g("save.load", "save.get", "local profile = save.get(\"profile\")"),
    g("save.save", "save.set", "save.set(\"profile\", { best = 10 })"),
    g("getComponent", "get", "get(e, \"Sprite\", \"tint\")  -- and set(e, \"Sprite\", \"tint\", 0xff0000)"),
    g("GetComponent", "get", "get(e, \"Sprite\", \"tint\")  -- and set(e, \"Sprite\", \"tint\", 0xff0000)"),
    g("color", "a colour number", "set(e, \"Sprite\", \"tint\", 0xff0000)  -- a colour is 0xRRGGBB"),
    g("Color3.new", "a colour number", "set(e, \"Sprite\", \"tint\", 0xff0000)  -- a colour is 0xRRGGBB"),
    g("rgb", "a colour number", "set(e, \"Sprite\", \"tint\", 0xff0000)  -- a colour is 0xRRGGBB"),
    g("vec2", "numbers", "spawn(\"Enemy\", { Transform = { x = 0, y = 5 } })  -- places are fields"),
    g("vec3", "numbers", "spawn(\"Enemy\", { Transform = { x = 0, y = 0, z = 5 } })  -- places are fields"),
    g(
        "Vector3.new",
        "numbers",
        "spawn(\"Enemy\", { Transform = { x = 0, y = 0, z = 5 } })  -- places are fields",
    ),
    g(
        "self.position",
        "get",
        "local x = get(e, \"Transform\", \"x\")  -- a script has no self: name the entity",
    ),
    g(
        "self.velocity",
        "get",
        "local vx = get(e, \"Body\", \"vx\")  -- a script has no self: name the entity",
    ),
    g("self.animator", "play", "play(e, \"run\")  -- a script has no self: name the entity"),
];

/// C#, by the name the compiler says is missing: `Class.Member` for "does not contain a
/// definition", a bare name for "does not exist" or "could not be found".
pub const CSHARP: &[Guess] = &[
    g("Input.GetAxis", "Input.Get", "float x = Input.Get(\"move_x\");"),
    g("Input.GetAxisRaw", "Input.Get", "float x = Input.Get(\"move_x\");"),
    g("Input.GetKeyDown", "Input.JustPressed", "if (Input.JustPressed(\"jump\")) { ... }"),
    g("Input.GetButtonDown", "Input.JustPressed", "if (Input.JustPressed(\"jump\")) { ... }"),
    g("Input.GetKeyUp", "Input.JustReleased", "if (Input.JustReleased(\"jump\")) { ... }"),
    g("Input.GetKey", "Input.Held", "if (Input.Held(\"jump\")) { ... }"),
    g("Input.GetButton", "Input.Held", "if (Input.Held(\"jump\")) { ... }"),
    g("Input.Pressed", "Input.JustPressed", "if (Input.JustPressed(\"jump\")) { ... }"),
    g("Input.IsPressed", "Input.JustPressed", "if (Input.JustPressed(\"jump\")) { ... }"),
    g("Input.WasPressed", "Input.JustPressed", "if (Input.JustPressed(\"jump\")) { ... }"),
    g("Input.IsDown", "Input.Held", "if (Input.Held(\"jump\")) { ... }"),
    g(
        "KeyCode",
        "an action name",
        "if (Input.JustPressed(\"jump\")) { ... }  // keys are bound to actions in game.toml",
    ),
    g("Time", "dt", "public static void Step(float dt, ...)  // the step's seconds are Step's dt; with the kit (`frost add kit`), `Clock Time = game.Clock.Tick(dt);` at the top of Step and Time.deltaTime reads as written"),
    g("Instantiate", "World.Spawn", "Thing e = World.Spawn(\"Enemy\", \"Transform\", \"Rect\");"),
    g("World.Instantiate", "World.Spawn", "Thing e = World.Spawn(\"Enemy\", \"Transform\", \"Rect\");"),
    g("World.Create", "World.Spawn", "Thing e = World.Spawn(\"Enemy\", \"Transform\", \"Rect\");"),
    g("Destroy", "World.Despawn", "World.Despawn(e);"),
    g("World.Destroy", "World.Despawn", "World.Despawn(e);"),
    g("World.Remove", "World.Despawn", "World.Despawn(e);"),
    g("Debug", "World.Print", "World.Print($\"hi {n}\");"),
    g("Console", "World.Print", "World.Print($\"hi {n}\");"),
    g("World.Log", "World.Print", "World.Print($\"hi {n}\");"),
    g("Audio", "Sound.Play", "Sound.Play(\"sounds/hit.wav\", volume: 0.5);"),
    g("AudioSource", "Sound.Play", "Sound.Play(\"sounds/hit.wav\", volume: 0.5);"),
    g("Sound.PlayOneShot", "Sound.Play", "Sound.Play(\"sounds/hit.wav\");"),
    g("Handheld", "Haptic.Play", "Haptic.Play(\"medium\");"),
    g(
        "Invoke",
        "World.Timer",
        "World.Timer(2, \"fire\");  // then: foreach (Event e in Events.Read(\"fire\"))",
    ),
    g("StartCoroutine", "Coroutine.Start", "int id = Coroutine.Start(Open(door));  // a static method that returns IEnumerator, kept in the world; `frost reference csharp-flow`"),
    g("StopCoroutine", "Coroutine.Stop", "Coroutine.Stop(id);  // the number Coroutine.Start gave; Coroutine.StopAll() stops every one"),
    g("IEnumerator", "Coroutine.Start", "static IEnumerator Open(Thing door) { yield return Wait.Seconds(0.5f); }  // started with Coroutine.Start(Open(door))"),
    g("WaitForSeconds", "Wait.Seconds", "yield return Wait.Seconds(0.5f);"),
    g("WaitForSecondsRealtime", "Wait.Seconds", "yield return Wait.Seconds(0.5f);  // a game has one clock, its steps"),
    g("WaitUntil", "Coroutine.Start", "while (!Ready()) yield return null;"),
    g("WaitWhile", "Coroutine.Start", "while (Busy()) yield return null;"),
    g("WaitForEndOfFrame", "World.Timer", "World.Timer(2, \"fire\");  // then Events.Read(\"fire\"); a sequence of waits is the kit's Sequence (`frost add kit`), kept in [State]: s.Begin(); if (s.Do()) Open(); s.WaitSeconds(2, dt); if (s.Do()) Close(); s.End();"),
    g("WaitForFixedUpdate", "World.Timer", "World.Timer(2, \"fire\");  // then Events.Read(\"fire\"); a sequence of waits is the kit's Sequence (`frost add kit`), kept in [State]: s.Begin(); if (s.Do()) Open(); s.WaitSeconds(2, dt); if (s.Do()) Close(); s.End();"),
    g("Timer", "World.Timer", "World.Timer(2, \"fire\");  // then: foreach (Event e in Events.Read(\"fire\"))"),
    g("World.After", "World.Timer", "World.Timer(2, \"fire\");"),
    g("World.Delay", "World.Timer", "World.Timer(2, \"fire\");"),
    g("FindGameObjectsWithTag", "World.Tagged", "foreach (Thing e in World.Tagged(\"enemy\")) { ... }"),
    g("FindWithTag", "World.Tagged", "foreach (Thing e in World.Tagged(\"enemy\")) { ... }"),
    g("GameObject", "World.Find", "Thing hero = World.Find(\"hero\");"),
    g("World.FindWithTag", "World.Tagged", "foreach (Thing e in World.Tagged(\"enemy\")) { ... }"),
    g("World.FindAll", "World.Tagged", "foreach (Thing e in World.Tagged(\"enemy\")) { ... }"),
    g("World.FindByTag", "World.Tagged", "foreach (Thing e in World.Tagged(\"enemy\")) { ... }"),
    g("SceneManager", "Scene.Load", "Scene.Load(\"level2.toml\");"),
    g("Scene.LoadScene", "Scene.Load", "Scene.Load(\"level2.toml\");"),
    g("PlayerPrefs", "Save.Set", "Save.Set(\"profile\", new Table().Set(\"best\", 10));"),
    g("Tween", "World.Tween", "World.Tween(e, \"Transform\", \"x\", 200, 0.5, ease: \"out_quad\");"),
    g("World.TweenTo", "World.Tween", "World.Tween(e, \"Transform\", \"x\", 200, 0.5);"),
    g("Camera", "Follow", "in the scene: [camera] Transform = {} Camera = {} Follow = { of = \"hero\" }"),
    g("Random.Range", "World.Random", "int roll = World.Random(1, 6);  // or `frost add kit` and `using Coldwave.Kit;`: Random.Range(1, 7) as written"),
    g("Random.InitState", "the project's seed", "seed = 7  # in game.toml: the game's one seeded source, the same on every run"),
    g("Random", "World.Random", "int roll = World.Random(1, 6);  // or `frost add kit` and `using Coldwave.Kit;`: Random.Range(1, 7) as written"),
    g("Mathf.PerlinNoise", "Hash.Unit", "float n = Hash.Unit(x, y);  // a hash of two whole numbers, 0 to 1: there is no smooth noise yet"),
    g("Mathf", "Maths", "double s = Maths.Sin(a);  // or `frost add kit` and `using Coldwave.Kit;`: Mathf.Sin(a) as written"),
    g("Animator", "World.Play", "World.Play(e, \"run\");"),
    g("World.PlayAnimation", "World.Play", "World.Play(e, \"run\");"),
    g("ParticleSystem", "World.Emit", "World.Emit(World.Find(\"sparks\"), 30);"),
    g("World.Burst", "World.Emit", "World.Emit(World.Find(\"sparks\"), 30);"),
    g("GetComponent", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set"),
    g("World.GetComponent", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set"),
    g(
        "MonoBehaviour",
        "a static class with Step",
        "public static class Main { public static void Step(float dt, ref Game game) { ... } }",
    ),
    g("Vector3", "numbers, or the kit's Vector3", "World.Set(e, \"Transform\", \"x\", 10);  // a place is fields; `frost add kit` and `using Coldwave.Kit;` give Vector3 as written"),
    g("Vector2", "numbers, or the kit's Vector2", "World.Set(e, \"Transform\", \"x\", 10);  // a place is fields; `frost add kit` and `using Coldwave.Kit;` give Vector2 as written"),
    g("Vector4", "numbers, or the kit's Vector4", "`frost add kit` and `using Coldwave.Kit;` give Vector4 as written"),
    g("Quaternion", "Quat", "var (qx, qy, qz, qw) = Quat.Turn(90, 0, 0);  // or `frost add kit` and `using Coldwave.Kit;`: Quaternion.Euler(0, 90, 0) as written"),
    g("Color", "a colour number", "World.Set(e, \"Rect\", \"color\", 0xff0000);  // or `frost add kit` and `using Coldwave.Kit;`: new Color(1, 0, 0).ToRgb()"),
    g("Color32", "a colour number", "World.Set(e, \"Rect\", \"color\", 0xff0000);  // or `frost add kit` and `using Coldwave.Kit;`: Color32 as written"),
    g(
        "transform",
        "World.Get",
        "double x = World.Get(e, \"Transform\", \"x\");  // or a TransformColumns of Step; `frost add kit` gives `ThingView transform = World.Find(\"hero\");` with position, rotation and localScale",
    ),
    g(
        "Raycast",
        "Physics.Raycast",
        "Hit? hit = Physics.Raycast(x, y, dx, dy, 100);  // or Physics.Linecast(x1, y1, x2, y2)",
    ),
    g("RaycastHit", "Hit", "if (Physics.Raycast(x, y, 0, -1, 100) is Hit hit) World.Print($\"{hit.Y}\");"),
    g("Thing.Text", "World.Set", "World.Set(label, \"Text\", \"text\", $\"Score: {n}\");"),
    g("Thing.text", "World.Set", "World.Set(label, \"Text\", \"text\", $\"Score: {n}\");"),
    g("Thing.Position", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set"),
    g("Thing.position", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set"),
    g("Thing.transform", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set"),
    g("Thing.GetComponent", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set"),
    g("Thing.Destroy", "World.Despawn", "World.Despawn(e);"),
    g("Thing.SetActive", "World.Set", "World.Set(e, \"Opacity\", \"alpha\", 0);  // hides what it draws, and it still moves and collides; the kit's ThingView has SetActive(false) for the same"),
    g("Thing.SetParent", "World.Set", "World.Set(e, \"Parent\", \"of\", \"cart\");  // by the parent's name; the kit's ThingView has SetParent(\"cart\")"),
    g("Thing.localPosition", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set; the kit's ThingView has localPosition"),
    g("Thing.rotation", "World.Placed", "Placement at = World.Placed(e);  // the kit's ThingView has rotation"),
    g("Thing.localScale", "World.Set", "World.Set(e, \"Transform\", \"sx\", 2);  // `Scale.x` in 2D; the kit's ThingView has localScale"),
    g("ThingView.GetComponent", "World.Get", "double left = World.Get(view.thing, \"Health\", \"left\");  // a thing's own data is its components, by name"),
    g("ThingView.gameObject", "the view itself", "view.SetActive(false);  // a ThingView is the thing: view.thing for the engine's calls"),
    g("ThingView.transform", "the view itself", "view.position = new Vector3(1, 2, 3);  // a ThingView is the thing and its place"),
    g("Clock.timeScale", "your own number", "float scaled = Time.deltaTime * game.Pace;  // nothing scales a game's time here: multiply by a number the game keeps"),
    g("Clock.realtimeSinceStartup", "Clock.time", "float now = Time.time;  // a replay has no clock of the machine's: time is steps counted"),
    g("Clock.realtimeSinceStartupAsDouble", "Clock.timeAsDouble", "double now = Time.timeAsDouble;  // a replay has no clock of the machine's: time is steps counted"),
    g("Vector3.SmoothDamp", "Mathf.SmoothDamp", "x = Mathf.SmoothDamp(x, to.x, ref speed.x, 0.3f, Mathf.Infinity, dt);  // a number at a time, with the step's dt given"),
    g("Vector3.Slerp", "Quaternion.Slerp", "Vector3 way = Quaternion.Slerp(Quaternion.identity, Quaternion.FromToRotation(a, b), t) * a;"),
    g(
        "Collision",
        "Events.Read",
        "foreach (Event e in Events.Read(\"contact_enter\")) { ... e.Thing, e.Other ... }",
    ),
    g(
        "Collision2D",
        "Events.Read",
        "foreach (Event e in Events.Read(\"contact_enter\")) { ... e.Thing, e.Other ... }",
    ),
    g(
        "Collider",
        "Events.Read",
        "foreach (Event e in Events.Read(\"sensor_enter\")) { ... e.Thing, e.Other ... }",
    ),
    g("animator", "World.Play", "World.Play(e, \"run\");"),
    g("particles", "World.Emit", "World.Emit(World.Find(\"sparks\"), 30);"),
    g("deltaTime", "dt", "public static void Step(float dt, ...)  // the step's seconds are Step's dt"),
    g("World.Each", "a component's columns", "public static void Step(float dt, EnemyColumns enemy, ...) { for (int row = 0; row < enemy.Rows; row++) { Thing e = enemy.Thing(row); } }  // or World.Tagged(\"enemy\")"),
    g("World.Query", "a component's columns", "public static void Step(float dt, EnemyColumns enemy, ...)  // or World.Tagged(\"enemy\")"),
    g("Log", "World.Print", "World.Print($\"hi {n}\");"),
    g("Logger", "World.Print", "World.Print($\"hi {n}\");"),
    g("Behaviour", "a static class with Step", "public static class Main { public static void Step(float dt, ref Game game) { ... } }"),
    g("Behavior", "a static class with Step", "public static class Main { public static void Step(float dt, ref Game game) { ... } }"),
    g("Entity", "Thing", "Thing hero = World.Find(\"hero\");"),
    g("GameObject", "Thing", "Thing hero = World.Find(\"hero\");"),
    g("Transform", "World.Get", "double x = World.Get(e, \"Transform\", \"x\");  // and World.Set, or Step(float dt, TransformColumns transform)"),
    g("Rect", "World.Set", "World.Set(e, \"Rect\", \"color\", 0x00ff00);"),
    g("Sprite", "World.Set", "World.Set(e, \"Sprite\", \"tint\", 0xff0000);"),
    g("Ui.Text", "World.Set", "World.Set(World.Find(\"score\"), \"Text\", \"text\", \"Score: 10\");"),
    g("Ui.SetText", "World.Set", "World.Set(World.Find(\"score\"), \"Text\", \"text\", \"Score: 10\");"),
    g("Animation", "World.Play", "World.Play(e, \"run\");"),
    g("Particles", "World.Emit", "World.Emit(World.Find(\"sparks\"), 30);"),
    g("gameObject", "a Thing", "World.Despawn(e);  // name the entity: World.Find(\"hero\")"),
];

/// What to add to a Luau error raised on `line`: the right call for a guessed name on it.
pub fn luau_hint(line: &str) -> Option<String> {
    let found = LUAU.iter().find(|guess| on_line(line, guess.written))?;
    Some(said(guess_words(found)))
}

/// What to add to a C# compiler's message: the right call for the name it says is missing.
pub fn csharp_hint(message: &str) -> Option<String> {
    let quoted: Vec<&str> = message.split('\'').skip(1).step_by(2).collect();
    const ENGINES: [&str; 18] = [
        "World", "Input", "Events", "Event", "Sound", "Music", "Scene", "Save", "Data", "Table", "Physics",
        "Thing", "Tuning", "Ui", "Quat", "Maths", "Frame", "Haptic",
    ];
    if (message.contains("does not exist") || message.contains("could not be found"))
        && quoted.first().is_some_and(|name| ENGINES.contains(name))
    {
        return Some(format!(
            "`{}` is the engine's, in its namespace: add `using Coldwave;` at the top of the script, e.g. `using Coldwave;`",
            quoted[0]
        ));
    }
    if message.contains("to 'Coldwave.Table'") {
        return Some(said(("a value", "a Table", "Save.Set(\"best\", new Table().Set(\"score\", 10)); double s = Save.Get(\"best\")?.GetNumber(\"score\") ?? 0;")));
    }
    let missing = if message.contains("does not contain a definition for") && quoted.len() >= 2 {
        let class = quoted[0].rsplit('.').next().unwrap_or(quoted[0]);
        format!("{class}.{}", quoted[1])
    } else {
        quoted.first()?.to_string()
    };
    let exact = CSHARP.iter().find(|guess| guess.written == missing);
    // A type of the kit is there, and what it lacks is a member: never "no such type".
    const KIT: [&str; 10] = [
        "Vector2",
        "Vector3",
        "Vector4",
        "Quaternion",
        "Color",
        "Color32",
        "Mathf",
        "Clock",
        "Sequence",
        "ThingView",
    ];
    let lacks = message.contains("does not contain a definition for");
    if exact.is_none() && lacks && missing.split('.').next().is_some_and(|class| KIT.contains(&class)) {
        return Some(format!(
            "there is no `{missing}` here: where the type is the kit's, what it has is in its files in the game's folder (`kit/`), which are the game's own to add to; see `frost reference kit`"
        ));
    }
    // A name of the engine's own mistyped: its nearest, as a Luau script is told (`said.rs`).
    #[cfg(feature = "dotnet")]
    if exact.is_none() {
        let meant = match missing.split_once('.') {
            Some((class, member)) if lacks => {
                let members = crate::csharp::members(class);
                let near = frost_core::meant::nearest(member, members.iter().map(|(name, _)| *name));
                near.and_then(|near| members.iter().find(|(name, _)| *name == near))
                    .map(|(near, written)| (format!("{class}.{near}"), format!("{class}.{written}")))
            }
            None if message.contains("does not exist") || message.contains("could not be found") => {
                frost_core::meant::nearest(&missing, ENGINES).map(|near| (near.to_owned(), near.to_owned()))
            }
            _ => None,
        };
        if let Some((meant, written)) = meant {
            return Some(said((&missing, &meant, &written)));
        }
    }
    let found =
        exact.or_else(|| CSHARP.iter().find(|guess| missing.split('.').next() == Some(guess.written)))?;
    Some(said(guess_words(found)))
}

fn guess_words(guess: &Guess) -> (&'static str, &'static str, &'static str) {
    (guess.written, guess.right, guess.example)
}

fn said((written, right, example): (&str, &str, &str)) -> String {
    format!("there is no `{written}` here; did you mean `{right}`? e.g. `{example}`")
}

/// Whether `name` is written on `line` as a name (not inside a longer one): a dotted name
/// as written, `a:b` for `a.b`, and a bare name only where it is called or a method.
fn on_line(line: &str, name: &str) -> bool {
    let code = line.split("--").next().unwrap_or(line);
    let named = |c: char| c.is_alphanumeric() || c == '_';
    let spellings: Vec<String> = match name.split_once('.') {
        Some((a, b)) => vec![name.to_owned(), format!("{a}:{b}")],
        None => vec![format!("{name}("), format!(":{name}(")],
    };
    spellings.iter().any(|spelling| {
        code.match_indices(spelling.as_str()).any(|(at, _)| {
            let before = code[..at].chars().next_back();
            let bare = !spelling.contains('.') && !spelling.starts_with(':');
            let start_ok = spelling.starts_with(':')
                || before.is_none_or(|c| !named(c) && !(bare && (c == '.' || c == ':')) && c != '.');
            let after = code[at + spelling.len()..].chars().next();
            let end_ok = spelling.ends_with('(') || after.is_none_or(|c| !named(c));
            start_ok && end_ok
        })
    })
}

/// Functions another engine calls by their name and this one never does, with what this
/// one calls or sends in their place: `W0308` and `W0315` name them.
pub const CALLBACKS: &[(&str, &str)] = &[
    ("update", "step(dt)"),
    ("Update", "step(dt)"),
    ("_process", "step(dt)"),
    ("_physics_process", "step(dt)"),
    ("tick", "step(dt)"),
    ("fixedUpdate", "step(dt)"),
    ("FixedUpdate", "step(dt)"),
    ("start", "on_scene(name)"),
    ("Start", "on_scene(name)"),
    ("init", "on_scene(name)"),
    ("ready", "on_scene(name)"),
    ("_ready", "on_scene(name)"),
    ("awake", "on_scene(name)"),
    ("Awake", "on_scene(name)"),
    ("onCollisionEnter", "contact_enter"),
    ("OnCollisionEnter", "contact_enter"),
    ("onCollision", "contact_enter"),
    ("onCollisionExit", "contact_exit"),
    ("OnCollisionExit", "contact_exit"),
    ("on_collision", "contact_enter"),
    ("on_collision_enter", "contact_enter"),
    ("on_contact", "contact_enter"),
    ("on_hit", "contact_enter"),
    ("collide", "contact_enter"),
    ("on_collision_exit", "contact_exit"),
    ("on_trigger", "sensor_enter"),
    ("on_trigger_enter", "sensor_enter"),
    ("on_sensor", "sensor_enter"),
    ("onTriggerEnter", "sensor_enter"),
    ("OnTriggerEnter", "sensor_enter"),
    ("onTriggerExit", "sensor_exit"),
    ("OnTriggerExit", "sensor_exit"),
];

/// What the engine calls or sends in place of another engine's function of that name.
pub fn callback(name: &str) -> Option<&'static str> {
    CALLBACKS.iter().find(|(stray, _)| *stray == name).map(|(_, right)| *right)
}

/// `step(dt)` and `on_scene(name)` as functions to define; an event as the loop that reads it.
pub fn said_as(right: &str) -> String {
    match right.contains('(') {
        true => format!("`function {right} ... end`"),
        false => format!(
            "the event `{right}`: `for _, ev in events(\"{right}\") do ... ev.entity, ev.other ... end`"
        ),
    }
}

/// The `W0315` warnings of a C# script that declares a method another engine calls by its
/// name (`void Update(`, `void OnCollisionEnter(`), which this one never calls.
pub fn csharp_strays(script: &str, source: &str) -> Vec<String> {
    let mut said = Vec::new();
    for (name, right) in CALLBACKS {
        let declared = source.match_indices(&format!("void {name}(")).next().is_some();
        if !declared || (*name == "Step" || *name == "OnScene") {
            continue;
        }
        let instead = match *right {
            "step(dt)" => "`public static void Step(float dt, ref Game game)` in a static class".to_owned(),
            "on_scene(name)" => "`public static void OnScene(string scene, ref Game game)`".to_owned(),
            event => format!("the event `{event}`: `foreach (Event e in Events.Read(\"{event}\")) {{ ... e.Thing, e.Other ... }}` in `Step`"),
        };
        said.push(format!("W0315 {script}: the engine never calls `{name}`, which another engine calls. Here that is {instead}. See `frost reference csharp`."));
    }
    said
}

/// What to add to "attempt to index number with 'key'": an entity is a number, so a field
/// or a method of it is a call of the engine's that names it.
pub fn entity_hint(message: &str) -> Option<String> {
    let key = message.strip_prefix("attempt to index number with '")?.split('\'').next()?;
    let (right, example) = match key {
        "play" | "Play" => ("play", "play(e, \"run\")"),
        "destroy" | "Destroy" | "remove" | "despawn" => ("despawn", "despawn(e)"),
        "emit" | "burst" => ("emit", "emit(e, 30)"),
        _ => ("get", "local x = get(e, \"Transform\", \"x\")  -- and set(e, \"Transform\", \"x\", x + 1); a velocity is get(e, \"Body\", \"vx\")"),
    };
    Some(format!("an entity is a number and has no `{key}`; did you mean `{right}`? e.g. `{example}`"))
}

/// The form of an engine call that was given the wrong arguments, for a "bad argument"
/// error on a line that calls it.
pub fn form_hint(line: &str) -> Option<String> {
    const FORMS: &[(&str, &str)] = &[
        ("tween(", "tween(entity, \"Transform\", \"x\", to, seconds, { ease = \"out_quad\" })"),
        ("timer(", "timer(seconds, \"event\", entity?, { loop = true })"),
        ("play(", "play(entity, \"clip\", { fade = 0.2 })"),
        ("emit(", "emit(entity, 30)"),
        ("physics.raycast(", "physics.raycast(x, y, dx, dy, distance)"),
        ("physics.linecast(", "physics.linecast(x1, y1, x2, y2)"),
        ("sound.play(", "sound.play(\"sounds/hit.wav\", { volume = 0.5 })"),
        ("set(", "set(entity, \"Component\", \"field\", value)"),
        ("get(", "get(entity, \"Component\", \"field\")"),
        ("spawn(", "spawn(\"Enemy\", { Transform = { x = 10, y = 20 } })"),
    ];
    let code = line.split("--").next().unwrap_or(line);
    let (call, form) = FORMS.iter().find(|(call, _)| {
        code.match_indices(call)
            .any(|(at, _)| !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':'))
    })?;
    let name = call.trim_end_matches('(');
    Some(format!("`{name}` takes its arguments in this order, e.g. `{form}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "dotnet")]
    #[test]
    fn a_csharp_name_of_the_engine_mistyped_is_told_the_nearest_with_how_it_is_written() {
        let hint = csharp_hint("CS0117: 'World' does not contain a definition for 'Sett'").unwrap();
        assert!(hint.contains("did you mean `World.Set`?"), "{hint}");
        assert!(hint.contains("e.g. `World.Set(thing, component, field, value)`"), "{hint}");
        let hint = csharp_hint("CS0103: The name 'Wrold' does not exist in the current context").unwrap();
        assert!(hint.contains("did you mean `World`?"), "{hint}");
        // An engine's name the scripts lack a `using` for is still told so.
        assert!(csharp_hint("CS0103: The name 'World' does not exist in the current context")
            .unwrap()
            .contains("using Coldwave;"));
        assert_eq!(csharp_hint("CS0117: 'World' does not contain a definition for 'Teleportation'"), None);
    }

    #[test]
    fn a_guessed_name_is_found_as_written_and_not_inside_another() {
        assert!(on_line("local x = input.getAxis(\"Horizontal\")", "input.getAxis"));
        assert!(!on_line("local x = myinput.getAxis2(1)", "input.getAxis"));
        assert!(on_line("timer.after(2, function() end)", "timer.after"));
        assert!(on_line("other:destroy()", "destroy"));
        assert!(on_line("wait(2)", "wait"));
        assert!(!on_line("local waiting = 1", "wait"));
        assert!(!on_line("kit.wait(2)", "wait"), "another's function of that name");
        assert!(!on_line("-- wait(2)", "wait"), "a comment");
        assert!(luau_hint("local x = 1").is_none());
        let hint = luau_hint("if input.isKeyPressed(\"space\") then").unwrap();
        assert!(hint.contains("`input.just_pressed`"), "{hint}");
    }

    #[test]
    fn a_compilers_missing_name_finds_its_call() {
        let hint = csharp_hint("CS0117: 'Input' does not contain a definition for 'GetAxis'").unwrap();
        assert!(hint.contains("`Input.Get`") && hint.contains("Input.Get(\"move_x\")"), "{hint}");
        let hint =
            csharp_hint("CS0117: 'Coldwave.World' does not contain a definition for 'Destroy'").unwrap();
        assert!(hint.contains("`World.Despawn`"), "{hint}");
        let hint = csharp_hint("CS0103: The name 'Debug' does not exist in the current context").unwrap();
        assert!(hint.contains("World.Print"), "{hint}");
        let hint =
            csharp_hint("CS0246: The type or namespace name 'MonoBehaviour' could not be found").unwrap();
        assert!(hint.contains("Step"), "{hint}");
        assert!(csharp_hint("CS1002: ; expected").is_none());
        // The kit for code from another engine: named where its types are missing, and a
        // member it has not is said of the kit, not of the type.
        for name in ["Mathf", "Vector3", "Quaternion", "Color", "Time", "transform"] {
            let hint =
                csharp_hint(&format!("CS0103: The name '{name}' does not exist in the current context"));
            assert!(hint.as_deref().is_some_and(|hint| hint.contains("frost add kit")), "{name}: {hint:?}");
        }
        // A coroutine's wait is the engine's own.
        let hint =
            csharp_hint("CS0246: The type or namespace name 'WaitForSeconds' could not be found").unwrap();
        assert!(hint.contains("`Wait.Seconds`"), "{hint}");
        let hint = csharp_hint("CS0117: 'Vector3' does not contain a definition for 'OrthoNormalize'");
        assert!(hint
            .unwrap()
            .starts_with("there is no `Vector3.OrthoNormalize` here: where the type is the kit's"));
        let hint = csharp_hint("CS1061: 'Clock' does not contain a definition for 'realtimeSinceStartup' and no accessible extension method").unwrap();
        assert!(hint.contains("did you mean `Clock.time`"), "{hint}");
        let hint = csharp_hint("CS1061: 'Thing' does not contain a definition for 'SetActive' and no accessible extension method").unwrap();
        assert!(hint.contains("Opacity") && hint.contains("ThingView"), "{hint}");
    }
}
