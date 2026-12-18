//! Every name a blind study of the script API recorded as a first guess (40 tasks, Luau
//! and C#, written from other engines' habits before reading the reference), held to what
//! it does now: works as written, works with a warning that names the right call, or
//! stops with an error that names the right call and shows a line that works. None may
//! end in a bare "attempt to call a nil value" or "does not exist". A row that changes
//! outcome fails here: add an alias or a hint (`frost_script::guesses`), never drop a row.

use std::path::Path;

use frost_remote::Session;

const PROJECT: &str = r#"scene = "scene.toml"
scenes = ["level2.toml"]
scripts = ["main.luau"]
seed = 42
[window]
size = [320, 180]
[physics]
[components]
Enemy = {}
Hero = { speed = 90.0 }
[input]
actions = ["move_x", "jump", "fire"]
recording = [{ steps = 2, move_x = 1 }, { steps = 2, jump = 1 }, { steps = 4 }]
[input.keys]
move_x = { negative = "A", positive = "D" }
jump = "Space"
fire = "J"
"#;

const SCENE: &str = r#"[hero]
Transform = { x = 60, y = 60 }
Collider = { w = 12, h = 24 }
Body = {}
Hero = {}

[floor]
Transform = { x = 160, y = 8 }
Collider = { w = 320, h = 16 }

[foe]
Transform = { x = 200, y = 60 }
Enemy = {}
Tags = { list = "enemy" }

[sparks]
Transform = { x = 100, y = 100 }
Emitter = {}

[score]
Transform = { x = 10, y = 170 }
Text = { text = "Score: 0" }

[camera]
Transform = { x = 160, y = 90 }
Camera = {}
"#;

/// What a guess comes to.
#[derive(Debug)]
enum Comes {
    /// It does what was meant, with no warning.
    Works,
    /// It does what was meant, and a warning with this code names the right call.
    Warns(&'static str, &'static str),
    /// The step stops with an error that names the right call (this text) and a line.
    Told(&'static str),
}
use Comes::*;

/// The study's Luau tasks: the guess as a step's body (or, starting `function`, as the
/// script), and what it comes to.
const LUAU: &[(&str, &str, Comes)] = &[
    ("L1 update", "function update(self, dt) end", Warns("W0308", "`update`")),
    ("L1 input.getAxis", "local x = input.getAxis(\"move_x\")", Told("`input.get`")),
    ("L1 self.position", "local x = self.position.x", Told("get(e, \"Transform\", \"x\")")),
    ("L2 input.isKeyPressed", "if input.isKeyPressed(\"jump\") then end", Told("`input.just_pressed`")),
    ("L2 input.wasPressed", "if input.wasPressed(\"jump\") then end", Told("`input.just_pressed`")),
    ("L2 just_pressed", "if input.just_pressed(\"jump\") then print(\"jump\") end", Works),
    ("L3 world.spawn", "local e = world.spawn(\"Enemy\", { position = vec3(0, 0, 5) })", Told("`spawn`")),
    ("L3 instantiate", "local e = instantiate(\"Enemy\")", Told("`spawn`")),
    ("L4 onCollisionEnter", "function step(dt) end\nfunction onCollisionEnter(self, other) other:destroy() end", Warns("W0315", "contact_enter")),
    ("L4 destroy", "local e = find(\"foe\")\ne:destroy()", Told("`despawn`")),
    ("L5 audio.play", "audio.play(\"hit.wav\")", Told("`sound.play`")),
    ("L6 timer.after", "timer.after(2, function() end)", Told("`timer`")),
    ("L6 task.delay", "task.delay(2, function() end)", Told("`timer`")),
    ("L6 timer", "if not state.t then state.t = timer(2, \"spawn\") end", Works),
    ("L7 world.findAll", "local all = world.findAll(\"enemy\")", Told("`tagged`")),
    ("L7 findWithTag", "local all = findWithTag(\"enemy\")", Told("`tagged`")),
    ("L7 tagged", "assert(#tagged(\"enemy\") == 1)", Works),
    ("L8 physics.raycast", "local hit = physics.raycast(vector.create(60, 60, 0), vector.create(0, -1, 0), 100, nil, find(\"hero\"))\nassert(hit and hit.entity == find(\"floor\"))", Works),
    ("L8 physics.ray", "local hit = physics.ray(60, 60, 60, -40, nil, find(\"hero\"))", Warns("W0314", "physics.linecast")),
    ("L9 scene.load", "if state.n then return end state.n = 1 scene.load(\"level2\")", Works),
    ("L10 save", "save.set(\"profile\", { best = 3 })\nassert(save.get(\"profile\").best == 3)", Works),
    ("L11 tween.to", "tween.to(find(\"hero\"), 0.5, { scale = 2 })", Told("`tween`")),
    ("L12 ui.setText", "ui.setText(\"score\", \"Score: 1\")", Told("set(find(\"score\"), \"Text\", \"text\"")),
    ("L13 camera.follow", "camera.follow(find(\"hero\"))", Told("Follow = { of = \"hero\" }")),
    ("L14 math.randomseed", "math.randomseed(42)", Told("seed = 42")),
    ("L14 Random.new", "local r = Random.new(42)", Told("math.random(1, 6)")),
    ("L14 math.random", "local roll = math.random(1, 6)", Works),
    ("L15 onTriggerEnter", "function step(dt) end\nfunction onTriggerEnter(other) end", Warns("W0315", "sensor_enter")),
    ("L16 animation.play", "animation.play(\"run\")", Told("`play`")),
    ("L16 self.animator", "self.animator:play(\"run\")", Told("`play`")),
    ("L17 particles.emit", "particles.emit(\"spark\", 0, 30)", Told("emit(find(\"sparks\"), 30)")),
    ("L17 emit", "emit(find(\"sparks\"), 30)", Works),
    ("L18 start", "function step(dt) end\nfunction start(self) end", Warns("W0315", "on_scene(name)")),
    ("L18 init", "function step(dt) end\nfunction init() end", Warns("W0315", "on_scene(name)")),
    ("L19 print", "print(\"hi\")", Works),
    ("L20 getComponent", "local s = getComponent(find(\"hero\"), \"Sprite\")", Told("`get`")),
    ("L20 color", "local c = color(1, 0, 0)", Told("0xff0000")),
    // The blind rerun's own first guesses, where they differed.
    ("R on_collision", "function step(dt) end\nfunction on_collision(self, other) end", Warns("W0315", "contact_enter")),
    ("R after", "after(2, function() end)", Told("`timer`")),
    ("R find_nearest", "local e = find_nearest(\"enemy\")", Told("`tagged`")),
    ("R entity.position", "local hero = find(\"hero\")\nlocal x = hero.position.x", Told("get(e, \"Transform\", \"x\")")),
    ("R entity:play", "local hero = find(\"hero\")\nhero:play(\"run\")", Told("play(e, \"run\")")),
    ("R tween short", "tween(find(\"hero\"), \"x\", 10, 1.0)", Told("tween(entity, \"Transform\"")),
    ("old input order", "local x = input.get(0, \"move_x\")", Warns("W0314", "input.get(\"action\", player)")),
    ("old contact", "for _, ev in events(\"contact\") do end", Warns("W0314", "contact_enter")),
];

fn played(script: &str) -> (Result<(), String>, Vec<String>) {
    let script = if script.starts_with("function") {
        script.to_owned()
    } else {
        format!("function step(dt)\n{script}\nend\n")
    };
    let files = vec![
        ("game.toml".to_owned(), PROJECT.as_bytes().to_vec()),
        ("scene.toml".to_owned(), SCENE.as_bytes().to_vec()),
        ("level2.toml".to_owned(), b"[camera]\nTransform = { x = 160, y = 90 }\nCamera = {}\n".to_vec()),
        ("main.luau".to_owned(), script.into_bytes()),
    ];
    let mut session = match Session::from_files(Path::new("game.toml"), files) {
        Ok(session) => session,
        Err(error) => return (Err(error.to_string()), Vec::new()),
    };
    let mut done = Ok(());
    for _ in 0..8 {
        if let Err(error) = session.step_recorded() {
            done = Err(error.to_string());
            break;
        }
    }
    (done, session.warnings())
}

#[test]
fn every_guess_of_the_study_works_warns_naming_the_call_or_is_told_the_call() {
    let mut wrong = Vec::new();
    for (task, guess, comes) in LUAU {
        let (done, warnings) = played(guess);
        let ok = match comes {
            Works => {
                done.is_ok() && warnings.iter().all(|w| !w.starts_with("W030") && !w.starts_with("W031"))
            }
            Warns(code, names) => {
                done.is_ok() && warnings.iter().any(|w| w.starts_with(code) && w.contains(names))
            }
            Told(names) => done.as_ref().is_err_and(|error| error.contains(names) && error.contains("e.g.")),
        };
        if !ok {
            wrong.push(format!("{task}: wanted {comes:?}, came {done:?} {warnings:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The study's C# tasks, as the message the compiler gives for each guess, and the call the
/// engine's error then names (`frost_script::guesses::csharp_hint`). The compiled side, with
/// .NET, is `frost_cli`'s `csharp` tests'.
const CSHARP: &[(&str, &str, &str)] = &[
    ("C1 MonoBehaviour", "CS0246: The type or namespace name 'MonoBehaviour' could not be found", "Step"),
    ("C2 Input.GetAxis", "CS0117: 'Input' does not contain a definition for 'GetAxis'", "Input.Get(\"move_x\")"),
    ("C2 Time.deltaTime", "CS0103: The name 'Time' does not exist in the current context", "dt"),
    ("C3 Input.GetKeyDown", "CS0117: 'Input' does not contain a definition for 'GetKeyDown'", "Input.JustPressed"),
    ("C3 KeyCode", "CS0103: The name 'KeyCode' does not exist in the current context", "Input.JustPressed"),
    ("C3 Input.Pressed", "CS0117: 'Input' does not contain a definition for 'Pressed'", "Input.JustPressed"),
    ("C4 Instantiate", "CS0103: The name 'Instantiate' does not exist in the current context", "World.Spawn"),
    ("C4 World.Instantiate", "CS0117: 'World' does not contain a definition for 'Instantiate'", "World.Spawn"),
    ("C5 Destroy", "CS0103: The name 'Destroy' does not exist in the current context", "World.Despawn"),
    ("C5 World.Destroy", "CS0117: 'World' does not contain a definition for 'Destroy'", "World.Despawn"),
    ("C6 Collision", "CS0246: The type or namespace name 'Collision' could not be found", "contact_enter"),
    ("C7 Audio.Play", "CS0103: The name 'Audio' does not exist in the current context", "Sound.Play"),
    ("C8 Invoke", "CS0103: The name 'Invoke' does not exist in the current context", "World.Timer"),
    ("C8 WaitForSeconds", "CS0246: The type or namespace name 'WaitForSeconds' could not be found", "Wait.Seconds"),
    ("C9 FindGameObjectsWithTag", "CS0103: The name 'FindGameObjectsWithTag' does not exist in the current context", "World.Tagged"),
    ("C9 World.FindWithTag", "CS0117: 'World' does not contain a definition for 'FindWithTag'", "World.Tagged"),
    ("C10 RaycastHit", "CS0246: The type or namespace name 'RaycastHit' could not be found", "Physics.Raycast"),
    ("C11 SceneManager", "CS0103: The name 'SceneManager' does not exist in the current context", "Scene.Load"),
    ("C12 PlayerPrefs", "CS0103: The name 'PlayerPrefs' does not exist in the current context", "Save.Set"),
    ("C13 Tween.To", "CS0103: The name 'Tween' does not exist in the current context", "World.Tween"),
    ("C14 label.Text", "CS1061: 'Thing' does not contain a definition for 'Text' and no accessible extension method 'Text' accepting a first argument of type 'Thing' could be found", "World.Set(label, \"Text\""),
    ("C15 Camera.main", "CS0103: The name 'Camera' does not exist in the current context", "Follow"),
    ("C16 Random.Range", "CS0117: 'Random' does not contain a definition for 'Range'", "World.Random"),
    ("C17 animator.Play", "CS0103: The name 'animator' does not exist in the current context", "World.Play"),
    ("C18 particles.Emit", "CS0103: The name 'particles' does not exist in the current context", "World.Emit"),
    ("C19 Debug.Log", "CS0103: The name 'Debug' does not exist in the current context", "World.Print"),
    ("C20 GetComponent", "CS0103: The name 'GetComponent' does not exist in the current context", "World.Get"),
    // The blind rerun's own first guesses, where they differed.
    ("R using Coldwave", "CS0103: The name 'World' does not exist in the current context", "using Coldwave;"),
    ("R World.Each", "CS0117: 'World' does not contain a definition for 'Each'", "EnemyColumns"),
    ("R Log.Info", "CS0103: The name 'Log' does not exist in the current context", "World.Print"),
    ("R Behaviour", "CS0246: The type or namespace name 'Behaviour' could not be found", "Step"),
    ("R Entity", "CS0246: The type or namespace name 'Entity' could not be found", "Thing hero"),
    ("R Transform type", "CS0246: The type or namespace name 'Transform' could not be found", "World.Get"),
    ("R Ui.Text", "CS0117: 'Ui' does not contain a definition for 'Text'", "World.Set"),
    ("R Animation", "CS0103: The name 'Animation' does not exist in the current context", "World.Play"),
    ("R Particles", "CS0103: The name 'Particles' does not exist in the current context", "World.Emit"),
    ("R Save.Set int", "CS1503: Argument 2: cannot convert from 'int' to 'Coldwave.Table'", "new Table().Set"),
    ("R Vector2", "CS0246: The type or namespace name 'Vector2' could not be found", "World.Set"),
];

#[test]
fn every_csharp_guess_of_the_study_is_told_the_call() {
    let wrong: Vec<String> = CSHARP
        .iter()
        .filter_map(|(task, message, names)| match frost_script::guesses::csharp_hint(message) {
            Some(hint) if hint.contains(names) && hint.contains("e.g.") => None,
            other => Some(format!("{task}: {other:?}")),
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A method another engine calls by its name is said never to be called, and what is.
    let strays = frost_script::guesses::csharp_strays(
        "main.cs",
        "public class Player { void Start() {} void Update() {} void OnCollisionEnter(Collision c) {} }",
    );
    assert_eq!(strays.len(), 3, "{strays:?}");
    assert!(strays.iter().all(|said| said.starts_with("W0315 main.cs")), "{strays:?}");
    assert!(strays.iter().any(|said| said.contains("Events.Read(\"contact_enter\")")), "{strays:?}");
}
