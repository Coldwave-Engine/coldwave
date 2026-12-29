# Coming from Godot

Most of what you know from Godot has a direct counterpart here. Scenes are text files,
scripts are Luau or C#, and the engine runs at a fixed step, so every run replays exactly.
`frost skills --port`, run in your Godot project, gives your AI agent the skills that port
it: your scenes, input and physics are converted, and the agent ports your scripts one at a
time, proving each with a recorded run.

## What maps to what

| Godot | Coldwave |
| --- | --- |
| Node | A thing: a number with an optional name, made of components ([things](../concepts/things.md)) |
| Scene (`.tscn`) | A scene: a TOML file of named things and their components ([scenes](../concepts/things.md#the-games-scenes)) |
| Instanced scene | No instancing yet. Spawn the thing from a script, or keep the group in a scene |
| GDScript | Luau, or C# |
| `_ready()` | `on_scene(name)`, called when a scene has started |
| `_process` and `_physics_process` | One `step(dt)`, called 60 times a second at a fixed step |
| Signals | Events: `send("hit", thing, 1)` in one script, `events("hit")` in another |
| `@export` variables | Your own component's fields, or `[tuning]` numbers for the whole game, which you can change while it runs |
| Input Map actions | `[input] actions` and `[input.keys]` in `game.toml`, read with `input.get` |
| Groups | A component per kind of thing (`Moth = {}`), found with `each("Moth")` |
| `change_scene_to_file()` | `scene.load("level2.toml")` |

## Movement

A hero that walks left and right. In Godot:

```gdscript
extends Node2D

@export var speed := 90.0

func _physics_process(delta):
    position.x += Input.get_axis("left", "right") * speed * delta
```

In Coldwave, with `speed = 90` under `[tuning]` and a `move_x` action in `game.toml`:

```lua
function step(dt)
    local hero = find("hero")
    local x = get(hero, "Transform", "x")
    set(hero, "Transform", "x", x + input.get("move_x") * tuning.speed * dt)
end
```

## Signals become events

In Godot, a coin tells the score it was picked up:

```gdscript
signal picked(value)

func _on_body_entered(body):
    picked.emit(5)
```

In Coldwave, one script sends an event, and a script that runs after it reads it in the same step:

```lua
send("picked", coin, 5)

for _, picked in ipairs(events("picked")) do
    state.score += picked.value
end
```

## An agent ports it and proves each piece

`frost skills --port`, run in your Godot project, installs the port skills for Claude
Code (for Codex, add `--out .agents/skills`). The agent lists every scene, prefab, script, input
action, sound, interface screen and behaviour of your game as a row of a status file,
converts scenes, input and physics settings, rewrites the scripts in Luau, and works
through the rows until each one is verified by a named check. It does not call a port
complete before that. Small Godot and Defold sample projects already port end to end,
with their behaviour tests passing (`fixtures/port` in the engine's source).

What it does not convert: scripts, interface, animation, particles and shaders are
rewritten, not converted. A game that builds its world in code converts almost nothing automatically.

## What carries over

- **Text you can diff.** You already review scene changes in git. Here that covers the
  whole project.
- **A small language with optional types**, as GDScript is. `frost reference --types game.toml`
  writes them for your game.
- **Your art.** PNG pictures, glTF models with their animation clips, WAV sounds and OGG
  music. JPEG pictures are read as they are.

## What changes

- **Behaviour comes from components.** A thing can sit under a parent, but there is no node
  type to inherit from.
- **There is one fixed step.** Every step is 1/60 s of game time, so the same input plays
  the same game.
- **State lives in components or `state`.** A plain `local` is a cache that a reload or a
  replay does not keep.

## Next

[Your first game](../../first-game.md) takes about ten minutes.
[A first-person game, from its template](../walk/first-person.md) starts from Flint, a
first-person starter with mouse look, a pistol and waves of targets.
[Gameplay in Luau](../guides/luau.md) covers what a script keeps and how reload works.
