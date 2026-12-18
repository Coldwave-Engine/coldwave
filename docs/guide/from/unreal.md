# Coming from Unreal

Coldwave is a much smaller engine, made for games one person or a small team can hold in
their head. Moving a game over is a rebuild: the design and the models carry across, the
code and Blueprints do not. `frost skills --port`, run in your Unreal project, gives your AI agent the
skills that help: your levels come across as glTF and your input mappings are converted, and
the agent rewrites your C++ and Blueprints in C#, one proven piece at a time. Check
[what works today](../status.md) before you start: there are no reflection probes,
and only the 16 points and spots that give the view the most light cast shadows (up to 144 light it).

## What maps to what

| Unreal | Coldwave |
| --- | --- |
| Actor | A thing: a number with an optional name, made of components ([things](../concepts/things.md)) |
| Actor and Scene Components | Components: `Transform`, `Mesh`, `Light`, `Body` |
| Level | A scene: a TOML file of named things and their components ([scenes](../concepts/things.md#the-games-scenes)) |
| Blueprint graph | A script in Luau or C# |
| C++ gameplay classes | Scripts in C# or Luau; the engine's own code is Rust |
| `Tick(DeltaTime)` | One `step(dt)`, called 60 times a second at a fixed step |
| `BeginPlay` | `on_scene(name)`, called when a scene has started |
| Event dispatchers | `send("hit", thing, 1)` in one script, `events("hit")` in another |
| Data Assets and Data Tables | A data file a script reads (`data("levels/one.toml")`) |
| Enhanced Input actions | `[input] actions` and `[input.keys]` in `game.toml` |
| Automation tests | A recorded run that `frost test` replays to a checksum ([recorded runs](../concepts/runs.md)) |

## Movement

An actor that slides along x. In Unreal C++:

```cpp
void AHero::Tick(float DeltaTime)
{
    Super::Tick(DeltaTime);
    AddActorWorldOffset(FVector(Speed * DeltaTime, 0.f, 0.f));
}
```

In Coldwave, with `speed = 90` under `[tuning]` and a thing named `hero`:

```lua
function step(dt)
    local hero = find("hero")
    set(hero, "Transform", "x", get(hero, "Transform", "x") + tuning.speed * dt)
end
```

## An agent ports it and proves each piece

`frost skills --port`, run in your Unreal project, installs the port skills for Claude
Code (for Codex, add `--out .agents/skills`). The agent lists every scene, prefab, script, input
action, sound, interface screen and behaviour of your game as a row of a status file,
converts scenes, input and physics settings, rewrites the scripts in C#, and works
through the rows until each one is verified by a named check. It does not call a port
complete before that. Small Godot and Defold sample projects already port end to end,
with their behaviour tests passing.

What it does not convert: scripts, interface, animation, particles and shaders are
rewritten, not converted. Unreal ports are mostly a rebuild: levels come across through a glTF export, and the rest is rewritten.

## What carries over

- **Models and animation**, as glTF: meshes, materials, rigs and clips. Second UV sets,
  lights and cameras inside a glTF are not read yet.
- **Your design.** Levels, rules and tuning move across as ideas. An AI agent can rewrite
  scenes and scripts with you, a scene at a time.

## What changes

- **Code is rewritten.** Blueprints and C++ become scripts.
- **The renderer is smaller.** No bounce light and no screen-space reflections
  ([3D rendering](../guides/3d-rendering.md)). Levels of detail are there: put
  `x.lod1.glb` and `x.lod2.glb` beside a model `x.glb`, and the engine draws the smaller
  one when the model is small on screen (`[lods]` in [the project file](../../reference/project.md)).
- **The tick is fixed.** Every step is 1/60 s of game time, so the same input always plays
  the same game.

## Next

[Your first game](../../first-game.md), starting from the `embers` template, a small
third-person game in 3D. [Third-person 3D game](../../agents/recipes/third-person.md) has
the exact steps. For a first-person starter, [A first-person game, from its
template](../walk/first-person.md) starts from Flint: mouse look, a pistol, waves of targets.
