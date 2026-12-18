---
name: port-from-defold
description: Use when porting a Defold project to Coldwave; converts collections and game objects, rewrites Lua scripts in Luau, and loops until every part is verified by frost check and frost test.
---

# Port a Defold game to Coldwave

Run inside the Defold project (beside game.project). Everything here is `python3 -I`
(standard library) and `frost` (`frost` from launch). `$SKILL` is this folder. The loop
and its rules are in [loop.md](loop.md): read it first; it decides when a row is
verified and when the port may be called complete. Defold's Lua goes to **Luau**, the
closest language: most lines carry over once the engine calls are swapped.

## 1. Inventory and plan

```sh
OUT=../$(basename "$PWD")-coldwave
mkdir -p "$OUT"
python3 -I $SKILL/port_status.py inventory defold . --out "$OUT/PORT-STATUS.md"
```

Write `$OUT/PORT-PLAN.md` (one page): the bootstrap collection (game.project
`main_collection`) and the collections proxies load, which .go files factories spawn,
the .gui screens, the render script if it is not the default, and the order of rows.
Lua modules (`require`) become Luau libraries.

## 2. Convert what converts mechanically

```sh
python3 -I $SKILL/defold_scene.py . main/main.collection "$OUT"
python3 -I $SKILL/defold_scene.py . main/level2.collection "$OUT" --scene-file level2.toml --no-project
```

It maps game objects (from .go files and embedded ones, children, collection instances)
to things with their place, turn and scale (Defold's y grows up, as Coldwave's), sprites
(the atlas image or tile source frame of the default animation), labels, collision
objects (dynamic and kinematic bodies, static colliders, triggers as sensors; box,
sphere and capsule shapes; groups and masks as layer bits), tilemaps (a Coldwave
`Tilemap` with a legend and rows, and a `TileCollider` when the tilemap collides),
sound components, and each script's `go.property` values as a component. It reads
the input binding, the display size, the clear colour and gravity from game.project.
Everything it could not do is in `$OUT/port-report.json` (factories, flipbook
animations, GUI, particles, models, spine): each is a row to port by hand.

If `frost check` says a key name is unknown (an older `frost`), convert again with `--basic-keys`.

## 3. Port the scripts (Luau)

One row at a time. Read [defold-api.md](defold-api.md). A Defold script runs once per
game object; a Coldwave script once a step for the game: loop over the things with the
script's component (`each("Hero")`) and keep what `self` held in that component or in
`state[thing]`-like tables keyed by name. Messages become events.

## 4. Check, prove, repeat

Follow loop.md: `frost check game.toml` until clean; a shot and `frost test --write`; a
behaviour test in `port-tests.json` for each behaviour, input and physics row, written
from the script (cite `on_input`, `update`, `on_message`); `port_expect.py --mark
PORT-STATUS.md`; set the row verified. Then the final pass and PORT-REPORT.md as
loop.md says, honest about what is left.
