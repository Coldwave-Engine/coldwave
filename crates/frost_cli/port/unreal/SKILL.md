---
name: port-from-unreal
description: Use when porting an Unreal Engine project to Coldwave; rebuilds levels from glTF exports, rewrites Blueprints and C++ gameplay in C#, and loops until every part is verified.
---

# Port an Unreal game to Coldwave

Run inside the Unreal project (beside the .uproject). Everything here is `python3 -I`
(standard library) and `frost` (`frost` from launch). `$SKILL` is this folder. The loop and
its rules are in [loop.md](loop.md): read it first; it decides when a row is verified
and when the port may be called complete. Gameplay goes to **C#** (`frost` with C#, the
.NET 10 SDK).

Unreal keeps levels and Blueprints in binary `.umap` and `.uasset` files. This skill
never parses them. Levels come across as glTF the person exports from the editor; logic
is rewritten by reading the C++ source and the Blueprint graphs (screenshots or the
person's description of each graph). Say so plainly in PORT-PLAN.md: an Unreal port is
mostly a rebuild, and the loop's rows are how its progress is measured.

## 1. Inventory and plan

```sh
OUT=../$(basename "$PWD")-coldwave
mkdir -p "$OUT"
python3 -I $SKILL/port_status.py inventory unreal . --out "$OUT/PORT-STATUS.md"
```

Write `$OUT/PORT-PLAN.md`: the maps in order (Config/DefaultEngine.ini `GameDefaultMap`),
the game mode, pawn and controller classes, each Blueprint with what it does (ask the
person for what the inventory cannot read), and the order of rows. Coldwave draws
well-lit glTF with shadows, sky and fog but not Lumen, Nanite or screen-space effects:
decide with the person what the look is, and write it down.

## 2. What converts mechanically

- **Levels.** Ask the person to export each map as glTF: select all in the level,
  File > Export Selected, `.gltf`/`.glb` (or the glTF Exporter plugin), with lights and
  cameras. Then for each:

  ```sh
  python3 -I $SKILL/gltf_scene.py Exported/Level1.glb "$OUT"
  python3 -I $SKILL/gltf_scene.py Exported/Level2.glb "$OUT" --scene-file level2.toml --no-project
  ```

  The level is one `Mesh` thing; each light and camera becomes a thing (lights are
  stripped from the model copy, which Coldwave would refuse); each empty actor (a
  PlayerStart, a spawn point, a trigger's place) becomes a named marker a script can `find`.
  Colliders are not in glTF: add a `Collider` per blocking volume by hand, or `Ground`
  for terrain (`frost reference physics`, `3d`).
- **Models.** Exported FBX: `python3 -I $SKILL/models.py Exported/Ship.fbx "$OUT/models/ship.glb"`.
- **Input.** `python3 -I $SKILL/unreal_input.py .` prints the `[input]` block from
  Config/DefaultInput.ini's action and axis mappings; paste it into game.toml.
  Enhanced Input (IA_ and IMC_ assets) is binary: list its actions with the person.
- **Sounds.** Export each SoundWave as WAV (right click > Asset Actions > Export) into
  `$OUT/sounds`, and list them in `sounds`.

## 3. Port the logic (C#)

One row at a time. C++: read the class; Blueprints: work from the graph, node by node.
Read [unreal-api.md](unreal-api.md). A Coldwave C# script is one `[State]` struct,
`OnScene` and `Step(float dt, ...)`: an actor's tick becomes a loop over the things with
its component; its UPROPERTY numbers become a component in `[components]`.

## 4. Check, prove, repeat

Follow loop.md: `frost check game.toml` until clean; a shot of each level beside the
person's screenshot of the same view; `frost test --write`; behaviour tests in
`port-tests.json` written from the C++ or Blueprint (cite the function or graph);
`port_expect.py --mark PORT-STATUS.md`. Then the final pass and PORT-REPORT.md, honest
about what is left; an Unreal port's report names the rendering it gave up.
