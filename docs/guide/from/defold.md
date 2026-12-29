# Coming from Defold

Defold is the closest starting point: Lua scripts and messages between objects. Coldwave's
scripts are Luau, a descendant of Lua, so most of your code reads the same. The calls into the engine change, state moves out of `self`, and every run replays
exactly. `frost skills --port`, run in your Defold project, gives your AI agent
the skills that port it: your collections, input and physics are converted, and much of
your Lua carries over line by line, each script proven with a recorded run.

## What maps to what

| Defold | Coldwave |
| --- | --- |
| Collection | A scene: a TOML file of named things and their components ([scenes](../concepts/things.md#the-games-scenes)) |
| Game object | A thing: a number with an optional name, made of components ([things](../concepts/things.md)) |
| Sprite, collision object | Components: `Sprite`, `Body`, `Collider` |
| `go.property` | Your own component under `[components]` in `game.toml`, or `[tuning]` numbers |
| `update(self, dt)` and `fixed_update` | One `step(dt)`, called 60 times a second at a fixed step |
| `init(self)` | `on_scene(name)`, called when a scene has started |
| `msg.post` and `on_message` | `send("hit", thing, 1)` in one script, `events("hit")` in another |
| `self` | Components on the thing, or the script's `state` table |
| `go.get_position()`, `go.set_position()` | `get(thing, "Transform", "x")`, `set(thing, "Transform", "x", value)` |
| Factory | `spawn(...)` with the components the new thing starts with |
| Collection proxy | `scene.load("level2.toml")`: one scene at a time, in place of the last |

## Movement

A thing that slides right at its own speed. In Defold:

```lua
go.property("speed", 90)

function update(self, dt)
    local p = go.get_position()
    p.x = p.x + self.speed * dt
    go.set_position(p)
end
```

In Coldwave, with `Slider = { speed = 90.0 }` under `[components]`:

```lua
function step(dt)
    for _, thing in ipairs(each("Slider", "Transform")) do
        local x = get(thing, "Transform", "x")
        set(thing, "Transform", "x", x + get(thing, "Slider", "speed") * dt)
    end
end
```

## Messages become events

In Defold:

```lua
msg.post("/score", "picked", { value = 5 })
```

In Coldwave, the event is read in the same step by a script that runs after the sender:

```lua
send("picked", coin, 5)

for _, picked in ipairs(events("picked")) do
    state.score += picked.value
end
```

## An agent ports it and proves each piece

`frost skills --port`, run in your Defold project, installs the port skills for Claude
Code (for Codex, add `--out .agents/skills`). The agent lists every scene, prefab, script, input
action, sound, interface screen and behaviour of your game as a row of a status file,
converts scenes, input and physics settings, rewrites the scripts in Luau, and works
through the rows until each one is verified by a named check. It does not call a port
complete before that. Small Godot and Defold sample projects already port end to end,
with their behaviour tests passing (`fixtures/port` in the engine's source).

What it does not convert: scripts, interface, animation, particles and shaders are
rewritten, not converted. A game that builds its world in code converts almost nothing automatically.

## What carries over

- **Your Lua.** Tables, functions, loops and most helpers work as they are. Luau adds
  optional types and a few conveniences such as `+=`.
- **Messages.** Events play the same role, and they are part of the replay.
- **Your art.** PNG pictures, glTF models with their clips, WAV sounds and OGG music. JPEG
  pictures are read as they are.

## What changes

- **`self` is not memory.** Keep what the game must remember in components or in `state`.
- **One script walks many things.** Scripts run once a step and find their things with
  `each`.
- **Positions are fields.** `Transform` has `x`, `y` and, in 3D, `z`, read and written one
  at a time.

## Next

[Your first game](../../first-game.md) takes about ten minutes.
[Steps and recorded runs](../concepts/runs.md) explains why every run replays.
