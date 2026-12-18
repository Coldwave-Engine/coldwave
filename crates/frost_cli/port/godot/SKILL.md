---
name: port-from-godot
description: Use when porting a Godot project to Coldwave; converts .tscn scenes, rewrites GDScript in Luau, and loops until every part is verified by frost check and frost test.
---

# Port a Godot game to Coldwave

Run inside the Godot project (beside project.godot). Everything here is `python3 -I`
(standard library) and `frost` (`frost` from launch). `$SKILL` is this folder. The loop
and its rules are in [loop.md](loop.md): read it first; it decides when a row is
verified and when the port may be called complete. GDScript goes to **Luau**; a Godot C#
script goes to Coldwave C# (`frost reference csharp`).

## 1. Inventory and plan

```sh
OUT=../$(basename "$PWD")-coldwave
mkdir -p "$OUT"
python3 -I $SKILL/port_status.py inventory godot . --out "$OUT/PORT-STATUS.md"
```

Write `$OUT/PORT-PLAN.md` (one page): the main scene and the scenes it changes to, which
.tscn files are instanced (prefabs) and which are levels or UI, the autoloads
(project.godot `[autoload]`: each becomes a Luau library or a script), the 2D or 3D choice,
and the order of rows. If the inventory says **the world is built by code**, plan to port
the building scripts and their data.

## 2. Convert what converts mechanically

```sh
python3 -I $SKILL/godot_scene.py . main.tscn "$OUT"
python3 -I $SKILL/godot_scene.py . levels/level2.tscn "$OUT" --scene-file level2.toml --no-project
```

It maps nodes to things: transforms (y flipped, since Godot's y grows down; angles
anticlockwise), Sprite2D (texture, region, hframes/vframes, offset, flip, modulate,
z_index), the first frame of AnimatedSprite2D, Label, Camera2D, collision shapes merged
into their body (CharacterBody2D becomes a `Mover` with an upright capsule, RigidBody2D a
`Body`, Area2D a sensor, StaticBody2D a static collider), collision layers and masks,
groups as `Tags`, instanced scenes expanded with their overrides, every script's
`@export` variables as a component with the values the scene gave, and in 3D meshes
(primitive meshes and glTF scenes), lights and cameras. It reads the input map, the
window size, the clear colour and gravity from project.godot, and copies what it names.
Signals become notes: each is an event to wire by hand. Everything it could not do is
in `$OUT/port-report.json` (TileMap layers, AnimationPlayer tracks, particles, UI
Controls, shaders): each is a row to port by hand.

Models that are not glTF: `python3 -I $SKILL/models.py ship.fbx "$OUT/ship.glb"`.
If `frost check` says a key name is unknown (an older `frost`), convert again with `--basic-keys`.

## 3. Port the scripts (Luau)

One row at a time. Read [godot-api.md](godot-api.md) for what each Godot call becomes.
A Coldwave script runs once a step for the whole game, not once a node: walk the things
a script owned with `each("Coin")` (the script's component) or `find("Player")`. Keep
what the game remembers in `state` (never a plain `local`), and give each exported
variable's value from the thing's component: `get(player, "Player", "speed")`.

## 4. Check, prove, repeat

Follow loop.md: `frost check game.toml` until clean; a shot and `frost test --write`; a
behaviour test in `port-tests.json` for each behaviour, input and physics row, written
from the GDScript (cite the function); `port_expect.py --mark PORT-STATUS.md`; set the
row verified. Where Godot is installed and the user agrees, a short play of the original
(`godot --path . --write-movie original.avi --quit-after 300`; it opens a window) gives frames to compare;
otherwise the behaviour tests are written from the source. Then the final pass and
PORT-REPORT.md as loop.md says, honest about what is left.
