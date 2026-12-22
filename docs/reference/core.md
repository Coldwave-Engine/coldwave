# Making a game with Coldwave

Read this once; fetch a page or call when needed. No engine source is needed.
`frost reference PAGE` opens a page below; `frost reference CALL` opens its entry;
`frost reference --search words` finds entries. `frost reference --types game.toml`
writes Luau definitions. In an editor use `reference.read {name: "PAGE or CALL"}` or
`reference.search {words: "words"}`.

## Make, play, check

1. `frost new my-game --template pong` copies a finished game; `blank` starts with a square.
   Run `frost new --list` to choose. Work inside the game's folder.
2. Edit `game.toml`, scenes and scripts. `frost dev game.toml` plays and reloads saves,
   keeping the game running: a script's new code, a scene's new field values. A thing
   added or removed in a scene starts the game again from its files.
   `frost check game.toml` checks loading and says file, line and fixes.
3. Play a recording: `frost run --headless --steps 600 --state game.toml`.
   Add `--shot 600=shot.png` to see it; inspect the picture, not just the checksum.
   `--input run.toml` plays another: `recording = [ { steps = 90, move_x = 1 } ]`.
   `frost blame game.toml --step 600 hero.Transform.y` reads a field at a step.
4. `frost test game.toml` checks the recorded run and kept shots. For a new recording,
   write `replay = { steps = 600, checksum = "0000000000000000" }` in the project
   and use `frost test --write game.toml` to accept its checksum and checkpoints.
   Never overwrite a kept picture without its owner's word.
   `frost test --restore game.toml` checks that putting the game back restores its
   behaviour.
5. `frost playtest game.toml` says whether it can still be won: the game's pilot plays
   it from the start to won, lost or stuck.

## Three kinds of file

`game.toml` names the starting `scene`, `scripts`, `seed`, assets, input actions and
custom `[components]`. Paths are relative to its folder. A scene names things and
sets their components. A script defines `step(dt)`; time is fixed, normally 60 steps
a second. `on_scene(name)` builds a scene before its first picture, including at load.

```toml
# game.toml
scene = "scene.toml"
scripts = ["main.luau"]
seed = 1
[input]
actions = ["move"]
[input.keys]
move = { negative = "A", positive = "D" }
```

```toml
# scene.toml
[hero]
Transform = { x = 80, y = 90 }
Rect = { w = 16, h = 16, color = 0xffffff }
```

```lua
-- main.luau
state.distance = state.distance or 0
function step(dt)
    local hero = find("hero")
    if hero then
        local dx = input.get("move") * 100 * dt
        set(hero, "Transform", "x", get(hero, "Transform", "x") + dx)
        state.distance += math.abs(dx)
    end
end
```

## Everyday calls

- `find("hero")`: named entity or nil; `has(e, "Rect")`: component present.
- `get(e, "Transform", "x")` reads; `set(e, "Transform", "x", 40)` writes a field.
- `each("Transform", "Rect")`: entities with both components; iterate with `ipairs`.
- `spawn({ name = "spark", Transform = { x = 40, y = 20 }, Rect = { w = 2, h = 2 } })`
  creates a thing; `despawn(e)` removes it and its children.
- `input.get("move")` reads an action; `input.held("jump")` reads a button.
- `send("hit", e, 1)` sends; `events("hit")` reads queued events.
- `scene.load("next.toml")` changes scene at the step's end.

## Rules that save a run

Keep gameplay in components or plain `state` tables. A script's outer `local` is a
cache: reload, seek and rollback do not preserve it. Rebuild caches in `on_scene`
and empty them in `on_restore`. `state` holds numbers, strings, booleans and plain
tables only. Declare entity handles kept there with `keeps_things({"hero"})`.
After a scene change old entity handles are dead; find them again in `on_scene`.
Use world calls inside `step` or `on_scene`, not while loading the script.

2D: origin bottom-left, x right, y up; a rectangle's Transform is its centre.
Layers draw low to high. `Rotation` and `Scale` are components, not Sprite fields.
Keep drawn edges on whole frame pixels for matching pictures across backends.
3D: write `space = "3d"`; open `3d` before placing models or cameras.

A field default `0.0` declares a float; `0` declares a whole number. Use the right
kind in `set`. A script-only picture/model must be listed in `images`/`models`; list
sounds in `sounds`. Script-only colliders need `[physics]`; script-only UI needs
`[ui]`. Shared scene content belongs in `include`, not copies.

Read actions, not devices. Keep long recordings in `recording = "run.toml"` under
`[input]`. Random comes from seeded `math.random`; use `math.pow` for nonliteral
powers. Sound is output, never game state. Animation events reach scripts next step.
A load is not a game: play it and look at its shots.

## Pages

- `scripts`: Use when writing Luau gameplay, spawning or finding entities, reading or changing fields, sharing libraries, loading data or switching scenes. Calls: bit32.mul, data, despawn, each, find, get, has, library, math.pow, math.random, math.roundeven, on_scene, play, print, require, scene.load, scene.name, set, spawn, step, tagged, timer, tuning.
- `drawing`: Use when drawing 2D sprites, rectangles or tilemaps, moving a camera, changing colour, layers, rotation or scale. Calls: frame.background, frame.safe, frame.size, placed.
- `tilemaps`: Use when drawing a level from text with tilemaps, their tile kinds, turned or animated tiles and terrains.
- `3d`: Use when building a 3D scene, placing meshes, adding a point light or sun, setting sky or a following camera. Calls: place, quat.look, quat.mul, quat.rotate, quat.slerp, quat.turn, screen.project, screen.ray.
- `shapes`: Use when sculpting a 3D model as text, a .shape.toml file of solids joined, cut, painted and bound to bones.
- `ground`: Use when shaping 3D land, a height-field ground and its painted layers, asking its height, or scattering rocks, bushes and trees over it. Calls: ground.at.
- `physics`: Use when making a player jump, move or collide, adding bodies or sensors, casting rays or pushing objects in 2D or 3D. Calls: physics.cast, physics.force, physics.ground, physics.impulse, physics.linecast, physics.mass, physics.overlap, physics.pause, physics.paused, physics.ray, physics.raycast.
- `navigation`: Use when finding a path round walls and obstacles in 2D or 3D, walking it, or setting how large an agent is. Calls: nav.cancel, nav.path, nav.request.
- `joints`: Use when connecting bodies with joints, building wheels, vehicles, ropes, hinges or 3D constraints. Calls: physics.joint, physics.wheels.
- `animation`: Use when animating sprites or models, playing clips and poses, tweening fields or handling animation events. Calls: bone, tween.
- `skeletons`: Use when building a 2D skeleton, its bones moved by clips of keys, slots, skins bent by bones, or an arm that reaches for a target (two-bone IK).
- `particles`: Use when emitting particles such as sparks, smoke, fire or trails, from an effect preset or as a burst from a script, leaving a ribbon behind a blade or a bolt, or laying a mark on the ground. Calls: emit.
- `sound`: Use when playing a sound on hit, adding music, setting volume, fading or positioning audio, or buzzing a phone (haptics). Calls: haptic.on, haptic.play, music.pause, music.play, music.resume, music.stop, music.volume, sound.effects, sound.loop, sound.mono, sound.play, sound.volume.
- `input`: Use when binding keyboard, mouse, touch or gamepad controls, reading player actions or setting up multiplayer input. Calls: input.capture, input.captured, input.get, input.held, input.just_pressed, input.just_released, input.keys, net.cancel, net.host, net.join, net.player, net.state.
- `ui`: Use when building menus, buttons, sliders or HUD layout, or changing focus. Calls: ui.focus, ui.focused, ui.measure.
- `text`: Use when displaying text, loading fonts, wrapping, outlining or shadowing words.
- `looks`: Use when giving a box rounded corners, a border, a shadow, a ring, a gradient or glass.
- `state`: Use when saving progress, keeping script state, recording a playthrough, restoring snapshots or checking replay determinism. Calls: keeps_things, on_restore, save.delete, save.get, save.set, save.slots, state, world.checksum.
- `event-flow`: Use when sending or reading gameplay events, handling contacts, sensors or the order events reach scripts. Calls: events, send.
- `ecs`: Use when deciding where game data lives, walking many entities, spawning and despawning, or asking when a write or an event lands and what the checksum covers.
- `project`: Use when editing game.toml or scene files, declaring custom components, loading assets or sharing scene content. Calls: stream.hold, stream.loaded.
- `render`: Use when configuring bloom, materials, outlines, see-through meshes, frame graphs, effects or quality tiers. Calls: frame.fps, frame.scale, frame.tier, mesh.make, mesh.rewrite.
- `csharp`: Use when writing gameplay in C#, checking Luau API parity or preparing the .NET tools and platform build.
- `csharp-flow`: Use when a C# write must land before a read, a C# script waits across steps (yield return, Wait.Seconds, StartCoroutine, async, await, Task) or runs a loop on threads (Parallel.For).
- `kit`: Use when porting C# from another engine.
- `export`: Use when shipping a game to desktop or browser, choosing export settings or customising the web loader.
- `words`: Use when a word of the engine is unclear, such as entity or thing, component or part, recording, run, replay, test, accept, or the two meanings of player.
- `protocol`: Use when inspecting or driving a running game through MCP or JSON-RPC, debugging a dark pixel, profiling, or testing agent edits.
- `playtest`: Use when asking whether a game can still be won after a change, or writing the pilot that plays it.
- `optimize`: Use when making a game faster or lighter on graphics memory (KTX2 pictures), profiling it, or keeping only the changes the engine's verdict proves the same game and faster.
