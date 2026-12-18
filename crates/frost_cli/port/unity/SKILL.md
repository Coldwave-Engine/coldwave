---
name: port-from-unity
description: Use when porting a Unity project to Coldwave; converts scenes and prefabs, rewrites C# gameplay, and loops until every part is verified by frost check and frost test.
---

# Port a Unity game to Coldwave

Run inside the Unity project. Everything here is `python3 -I` (standard library) and `frost`
(`frost` from launch). `$SKILL` is this folder. The loop and its rules are in
[loop.md](loop.md): read it first; it decides when a row is verified and when the port
may be called complete. Gameplay goes to **C#** (`frost` with C#, the `-csharp` download,
and the .NET 10 SDK); if C# is not available, Luau, and say so in PORT-PLAN.md.

## 1. Inventory and plan

```sh
OUT=../$(basename "$PWD")-coldwave
mkdir -p "$OUT"
python3 -I $SKILL/port_status.py inventory unity . --out "$OUT/PORT-STATUS.md"
```

Read PORT-STATUS.md's findings. Then write `$OUT/PORT-PLAN.md` (one page): the scenes in
build order (ProjectSettings/EditorBuildSettings.asset), which scripts make the game's
rules and which only show them, where the level data lives, the 2D or 3D choice, the frame
size, and the order of rows you will take. If it says **the world is built by code**, the
scene converter will bring little: plan to port the building scripts and move their
level data into `data` TOML files (`frost reference scripts`, `data`).

Unity must save text: Edit > Project Settings > Editor > Asset Serialization = Force
Text. Binary `.unity` files cannot be read; ask the user to switch and re-save.

## 2. Convert what converts mechanically

For each scene row (the first scene writes game.toml; later ones only a scene):

```sh
python3 -I $SKILL/unity_scene.py . Assets/Scenes/Level1.unity "$OUT"
python3 -I $SKILL/unity_scene.py . Assets/Scenes/Level2.unity "$OUT" --scene-file level2.toml --no-project
```

It maps GameObjects to things with Transform (2D: one Unity unit is `--ppu` units, by
default so the first orthographic camera fills the frame at zoom 1; 3D: metres, z
flipped to right-handed), SpriteRenderer to Sprite (sheet frames from the .meta, pivot,
tint, flip, sorting layer and order, 9-slice, tiled), SortingGroup to `Order = { group =
true }`, SpriteMask to `Mask` (what is shown inside it must be under it), 2D and 3D
colliders and rigidbodies,
cameras, lights, meshes (built-in shapes, glTF; FBX named as .glb), TextMeshPro text,
tags, inactive objects (Opacity 0), prefab instances with their modifications, every
MonoBehaviour as a component with its serialized numbers, the input map (Input System
`.inputactions` or the old InputManager), gravity and the layer collision matrix. It
copies the pictures and sounds it names. What it could not do is in
`$OUT/port-report.json`: each entry is a row to port by hand.

FBX and other models: `python3 -I $SKILL/models.py Assets/Models/ship.fbx "$OUT/Assets/Models/ship.glb"`
(headless Blender if installed; otherwise it says how to export glTF). JPEG, PSD and
TGA pictures: save as PNG beside them in `$OUT` and fix the Sprite path. MP3: OGG.

If `frost check` says a key name is unknown (an older `frost`), convert again with `--basic-keys`.

## 3. Port the scripts (C#)

One row at a time, rules first (the classes that do not touch UnityEngine port almost
line for line), then the view. Read [unity-api.md](unity-api.md) for what each Unity
call becomes. Structure every game script as `frost reference csharp` shows: a `[State]`
struct for what the game remembers, `OnScene` to find things, `Step(float dt, ...)` with
the columns it walks. Each MonoBehaviour's serialized fields are already a component
on its things: read them with `World.Get(thing, "Hero", "speed")`.

## 4. Check, prove, repeat

Follow loop.md: `frost check game.toml` until clean; a shot and `frost test --write` for each
scene; a behaviour test in `port-tests.json` for each behaviour row, written from the
Unity code (and from its own tests in Tests/: each `[Test]` row is a ready-made
expectation); `port_expect.py --mark PORT-STATUS.md`; set the row verified. Unity's
Play-mode tests and EditMode tests map one to one onto `port-tests.json` entries.

## 5. Parity and the report

Where the user has the original's screenshots or captures (a `store/`, `captures/` or
`Screenshots/` folder), take the port's shot at the same moment and size and put both
in PORT-REPORT.md side by side. Do not build or run the Unity project unless the user
asks. Then the final pass and PORT-REPORT.md as loop.md says, honest about what is left.
