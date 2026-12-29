# project

Use when editing game.toml or scene files, declaring custom components, loading assets or sharing scene content.

| In a script | Does |
| --- | --- |
| `stream.loaded(x, z)` | Whether the cell at this world position is fully resident; false without streaming. In 2D use x/y. Finite coordinates required (E0577) |
| `stream.hold(x, z, on?)` | Hold the cell at a world position at the next step boundary; false releases, omitted means true. Holds are booleans, not counted; unknown cell is E0579. See project streaming |

## The project file

`game.toml` is everything about a game that is not a scene or a script. Every key, with
what it means:

```toml
# Optional: Luau files the scripts share. A script takes one in by the path written
# here: local kit = library("lib/kit.luau").
libraries = ["lib/kit.luau"]
# Optional: TOML files of values the scripts read, a level or a list of waves, each as
# a new plain table: local level = data("levels/one.toml"). Read when the game loads;
# a change starts the game again. A date, or an integer past 2^53, is E0408.
data = ["levels/one.toml"]
title = "Night Signal"         # optional: the game's name, on its window, tab and exported program
seed = 0                       # where `math.random` starts: 0 to 4294967295. Left out: 0
# Pictures (PNG or JPEG files) to load besides those the scene's sprites name: the ones only
# a script puts in a `Sprite.image`. A sprite can show loaded pictures only.
images = ["art/coin.png"]
# Models (.glb, .gltf) only a script puts in a `Mesh.file`, loaded with the game.
models = ["kit/drum.glb"]
```

```toml
# Optional: the sounds scripts play, each a WAV or Ogg Vorbis file named by its path
# from this file. A script names a sound by the same path: sound.play("sfx/hit.wav").
# With [web], a sound over 3 minutes is a warning (W0437): a browser holds it whole,
# 21 MB a stereo minute.
sounds = ["sfx/hit.wav", "music/theme.ogg"]
```

```toml
# Optional: the numbers the game is tuned by. A script reads `tuning.jump`; a name the
# project does not have is an error in a script, not nil, and a script cannot write one.
# An entry is a number, or a table with `value` and any of `min` and `max` (a value set
# outside them is E0435), `step` (how far apart the values worth trying are) and `about`
# (one line: what it changes). A switch is an entry of 0 and 1 with `about`.
# `frost run --set jump=300` (and `frost test` and `frost bench` with `--set`) and the
# protocol's `tuning.set` change one without touching a file; `frost check --tuning`
# lists them. A value set stays set
# through a reset and a seek, which load the game with it in place, so a script that
# copies it as it loads (`local JUMP = tuning.jump`) reads the one set; set while the game
# runs, it reaches such a copy at the next load. The values are not in the checksum; what
# they change in the world is. `input.history` and a run's `--record` list every one set;
# a picture taken says those not at their default in its PNG text `frost set`.
# `frost run --compare NAME=VALUE` plays the run again with one flipped and writes each
# `--shot` as both frames and where they differ, saying whether the checksum moved.
[tuning]
jump = { value = 280, min = 100, max = 500, step = 20 }
gravity = 900
soft_shadows = { value = 0, min = 0, max = 1, step = 1, about = "the soft sun shadows (1) or the hard ones (0)" }
```

```toml
# Optional: names for the drawing layers. A layer is a whole number (the `layer` of a
# `Rect`, `Sprite`, `Text`, `Tilemap`, `Shape` or `Emitter`); a name is a way to write
# one: a scene may say `layer = "actors"` for `layer = 3`, and the game is the same
# game, checksum and all. A number has one name (E0408); a name no layer has is E0108.
# Scripts write the number. `game.info` lists them for an editor.
[layers]
backdrop = 0
actors = 3
```

```toml
# The game's own components: a name and its fields with their defaults. The default
# fixes the field's type, as in a scene: 0.0 is a number, 0 a whole number, true or
# false a boolean, "" a string. For f64/u32 see Numbers; wrappers also fit `value`. `{ color = 0xRRGGBB }` is a whole number that an
# editor shows as a colour. `{ entity = "" }` is a string that names an entity: an editor picks one, and `frost check` warns of a scene where it names none (W0436). `{ value = 0.5, min = 0, max = 1, step = 0.1 }` is a number with the
# range it is meant to stay in (`step` is optional): an editor makes it a slider and
# `frost check` warns of a scene that leaves it (W0427); a script may write any value. The engine declares its own (`Transform`, `Sprite` and the rest of this page); a scene's word that is none of a field's (`Mesh.blend = "alpha"`) is `W0428`.
# An editor shows the `#` lines above a component, or a field under
# `[components.Player]`; nothing checks them.
[components]
Player = { vy = 0.0, grounded = false, glow = { color = 0xffec27 }, health = { value = 3, min = 0, max = 5 } }
Note = {}
```

```toml
# Optional: terrains, each a tileset picture's set: a character of a map that draws the
# picture, not in the map's legend, is a terrain, and draws the tile the cells round it
# call for. One set a picture, at most 8 terrains a set. A mistake in its keys is refused
# at its line, and `frost check` names an arrangement a map has and no key has (W1206).
# See Terrains under Tilemaps.
[terrains]
```

```toml
# One set: its name, then its picture, its match and its keys.
[terrains.shore]
image = "art/shore.png"   # the tileset picture, as maps name it in `image`
match = "corners"         # "corners" (16 tiles, on the points between cells), "sides" (16) or "both" (47)
# `keys`: the picture drawn again in characters, a block a cell in its own layout, blocks one
# space apart and block rows one empty line apart: a corner set's block its tile's four
# corners, each a terrain or `.`; a "sides" or "both" set's 3 by 3, the middle the terrain and
# each neighbour it or `.`; `--` (or `---`) a cell that is no terrain tile.
keys = """
ss sw ws ww
ss ss ss ss
"""
```

```toml
# Optional: 2D skins, which a `Skin` draws: a picture bent by a skeleton's bones. Each point
# is a place `at` on the `image` (in pixels) and the `bones` that move it: each bone's name,
# the point's place in its units (`x` along it, `y` across; left out: 0) and its `weight`
# (left out: 1), the weights adding up to 1. `triangles` are three points each, by their
# place among the points from 0. See Skeletons.
[skins.arm]
image = "art/arm.png"
points = [
    { at = [0, 0], bones = [{ bone = "upper", y = 8 }] },
    { at = [0, 8], bones = [{ bone = "upper", y = -8 }] },
    { at = [24, 0], bones = [{ bone = "upper", x = 48, y = 8, weight = 0.5 }, { bone = "lower", x = 24, y = 8, weight = 0.5 }] },
]
triangles = [0, 1, 2]
```

```toml
# Optional: levels of detail and the far cut, the picture's alone (no checksum moves). A
# model `x.glb` with `x.lod1.glb` and `x.lod2.glb` beside it (either may be left out: the
# nearest present is drawn) is drawn at level 1 below the first of `sizes` (parts of the
# picture's height, by the longest side of its box at rest, however it lies or is looked
# at) and level 2 below the second (left out: 0.25 and 0.08). Nothing pops and nothing stays
# half faded: past a size by `band` (a part of it; left out 0.10; 0 changes level at once) a
# thing goes to the other level in a quarter of a second, the two drawn through one screen
# door, and back only as far past it the other way; shadows and ambient occlusion draw both
# whole. A shot or a `frame.capture` has each thing whole, by its size alone. Nothing farther
# than `far` metres from the eye is drawn, nor its shadow, nor what it holds (0, or left out:
# no cut): it goes out through the door as well.
# `shadows` true: each of the sun's shadow maps draws a scatter's models at the level their
# size as a part of that map's asks for, by `sizes`, in place of the picture's level. A
# tree beside the eye is then its lowest level in a far cascade, whose pixels are metres
# wide, and a sun's shadows over a forest cost a fraction of their triangles, for more
# draws on the processor: for a game the card bounds. A shadow's edge is that level's
# (left out or false: the picture's level in every map). A `Ground`'s squares are drawn into
# each map as finely as its pixels ask for, too.
# A rigged level must have its model's joints (E0491); `frost check` says (W0462) of a level
# painted with other materials than its model, and (W0469) of a file called like a level
# that is never read (`gun-far.glb`, `gun.lod3.glb`).
# `impostor`: under what part of the picture's height a model of many triangles is drawn from
# pictures the cook makes of it (`frost reference ground`, Far pictures; 0: never).
# `ground`: how many pixels of the picture a coarser square of a `Ground` may move its
# surface (left out: 0.5). At 1 a rough land has up to a quarter fewer triangles.
[lods]
sizes = [0.25, 0.08]
far = 120
band = 0.10
impostor = 0.05
ground = 0.5
```

```toml
# Optional: which picture is shown where there are two of one. A model's texture may name a
# KTX2 picture (KHR_texture_basisu) and a plain one (PNG or JPEG). `use = "ktx2"`, or the
# table left out: the KTX2 one, held in the device's blocks, a quarter of the graphics
# memory. `use = "plain"`: the plain one, the pixels as drawn; no `.ktx2` file is loaded or
# exported and the player carries no reader for them. `plain` and `ktx2` say it for one
# file whatever `use` says: a model, or a sprite's `.ktx2` picture. A KTX2 picture with no
# plain one, where plain is asked, is E0539: give it one, or name its file in `ktx2`.
# `frost export` and `frost check --costs` say what the pictures take either way.
[pictures]
use = "plain"
ktx2 = ["art/hull.glb"]
# Optional: "blocks" cooks every sprite's and tilemap's picture and every atlas into a KTX2
# file of blocks, made into the device's own as the game loads (ASTC, BC7, ETC2): a quarter
# of the graphics memory. Kept as its pixels: a picture blocks would change visibly (40 dB
# with `filter = "linear"`, 8 levels with "nearest", which keeps pixel art crisp), one
# `plain` names, one a lit game draws with its normal map, a light's cookie or a sky, and
# one a scene's `Repeat` runs past a side of that is no multiple of 4 pixels; `ktx2` makes
# one into blocks whatever they change (a `Repeat` past such a side of it is then `E0557`,
# as is one a script adds). Left out: the same, but a picture under 256 by 256 pixels keeps
# its pixels, so a game of small pictures ships no KTX2 reader. "plain": every picture's
# pixels. A `.ktx2` picture is always held as its blocks.
# sprites = "plain"
# Optional. "blocks" cooks each PNG or
# JPEG picture inside a model into a KTX2 file of blocks with every level (a colour in sRGB;
# a normal map, metal and roughness, occlusion as linear data), made into the device's own as
# the game loads: a quarter of the graphics memory. Kept as its pixels: a picture blocks
# would change past 40 dB, one whose side is no multiple of 4 pixels, and every picture of a
# model `plain` names (or all with `use = "plain"`); a web or phone export ships a JPEG so
# kept as the JPEG it is, and any other, or one over 2048 on a side, as a PNG. Each is held
# to it by what it is: a colour at 40 dB, a normal map within 2 degrees on average, other
# data at 36 dB. "small": the same, but its colour pictures in ETC1S, a fifth of the bytes
# to download or less and visibly blockier (smudged 4 by 4 squares on flat colour; held at
# 30 dB). Left out: "plain".
# models = "blocks"
```

```toml
# Optional: which compiler an export takes C# to. Left out: .NET (Fusion's speed is still
# to be measured). `fusion = "native"`: Fusion's code, with no .NET in the game, for a
# game Fusion compiles whole (every method of every script: `frost check` says), and on a
# desktop a mixed game's marked `[FusionCompile]` scripts; `FROST_FUSION_NATIVE=1` for one
# export. `fusion = "dotnet"`: .NET for every export, the web too; `FROST_FUSION_NATIVE=0`.
# `web`: how a web export makes C# that .NET runs in the page. Left out:
# compiled ahead of time when .NET's tools for WebAssembly are here (`--fetch` gets them),
# interpreted otherwise. "interpreted" always interprets (as `FROST_CSHARP_AOT=0`), "ahead"
# is an error without the tools (as `FROST_CSHARP_AOT=1`), "simd" is "ahead" with .NET's
# code for WebAssembly's SIMD kept (0.3 MB more with gzip).
[csharp]
fusion = "native"
web = "interpreted"
```

```toml
# Optional: the key `frost store build android` signs the .aab and the apk with, which
# Google Play knows the app by: the keystore's path from the project file's folder (keep
# it outside the game's folder, and keep a copy: a lost key loses the app) and the key's
# alias. Its password is never written here: the signing tools read it from
# FROST_KEYSTORE_PASSWORD.
[android]
keystore = "../keys/release.keystore"
key = "release"
```

```toml
targets = { scene = {}, glow = { size = "frame/4" }, soft = { size = "frame/4" } }
passes = [
    { name = "world", draw = "layers", to = 99, into = "scene" },
    { name = "bright", effect = "bright", read = ["scene"], into = "glow" },
    { name = "soften", effect = "blur", read = ["glow"], into = "soft" },
    { name = "bloom", effect = "add", read = ["scene", "soft"] },
    { name = "ui", draw = "layers", from = 100 },
]
```

A file whose top-level `scene` key is not a table is a project. Any other file is a
bare scene: it is loaded with no scripts, no input actions and no components of its own.

Every game has parts of the engine's own besides those above: what a thing is under, which player it is shown to, what turns at a steady rate, and in a 3D game what follows another (a third-person camera), and how its model is posed.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Parent` | `of` | text | `""` | The name of the entity it is under. Under one with a `Transform` its own `Transform` is local to that one's; under a group (a named entity with no `Transform`) or nothing, in the world. Despawning that entity despawns this one. The tree shows siblings in the order the scene writes them; scripts walk things in the order they were made, and what is drawn over what is `layer`'s to say, never the tree's. Where it is in the world is drawn, picked, looked from (a `Camera` under a parent), heard (`sound.play` at it) and read by `placed` and world.entities; `get` reads its own fields. Under a parent flipped by a negative scale its turn is mirrored too. A `Collider` with no `Body` is held there too, moved and turned with its parents each step (its size is not scaled). A `Body`, `Mover` or UI `Node` under a thing with a `Transform` is refused, by the scene and at the next step after a script or an edit puts it there |
| `Tags` | `list` | text | `""` | The words, apart by commas or spaces: `"pushable, heavy"`. A tag is one whole word of it |

### Streaming cells

A project may add one grid, active in every scene:

```toml
[stream]
folder = "cells"
cells = ["0_0.toml", "1_0.toml"] # explicit finite manifest; missing files are errors
size = 64                         # world units, positive
load = 1                          # square radius in cells, default 1
drop = 2                          # hysteresis radius, >= load, default 2
followers = ["hero"]              # union; omitted/empty: lowest placed Camera
budget = 256                      # things entered per step, default 256
reach = 600                       # view ring: units from the eye within which a model's picture is as fine as the frame reads it; "all": however far
keep = 1.25                       # view ring: a picture keeps its levels out to keep x reach, 1 to 60, default 1.25
ahead = 2.0                       # view ring: seconds along the eye's flight that are asked for before it is there, default 2
memory = "512MiB"                 # view ring: most bytes of pictures decoded and waiting for the graphics device; a whole number, text with a unit, or "all"
device = "768MiB"                 # view ring: most bytes of model pictures on the graphics device; a whole number, text with a unit, or "all"
first = "floor"                   # view ring: the first frame waits for each picture's small levels, or with "whole" for its whole view
```

The six keys from `reach` on are the view ring's, and need none of the grid's (a table with
only them has no cells). With any of them, a model's picture is on the graphics device only
as fine as a frame reads it: its levels of 128 pixels and smaller always (its floor), finer
ones while something painted with it is within `reach` and near enough to show them and
`device` has room, the largest on the screen first. They arrive behind the frames of a
played game, which never waits for one and draws the level it has; a picture a tool takes
(`--shot`, a test's shots, `frame.capture`) is drawn from what its own view settles on,
waited for, so it is the same picture whatever was drawn before. Whole whatever the view:
a picture a sprite or a sky reads too, one beside its model whose levels keep a cut-out's
cover (`coverage`), and in a web or phone export a PNG or JPEG inside its model, which is
packed there to be a small download. That last is not counted in `device`; beside its
model, or in blocks (`[pictures]`), it comes by level there too. The ring is never in the
world: a game plays the same steps with any of these values, and scripts cannot read it.
With none of the six, every picture is on the device whole, as before. `E0597`: `device` is
smaller than the floors. `W0465` (`frost check`): one picture's floor is over a sixteenth of
a budget. `stream.read` says what the ring holds, and `stream.await` waits for it.

Each cell is an ordinary scene with globally unique thing names and world coordinates.
`X_Z.toml` names its signed grid coordinate (X_Y in 2D); floor(position/size) selects it,
including negative positions. Only listed cells exist; gaps are empty world. Cell files
cannot include scenes. Each cell's things must fit the budget; split a larger cell or
raise it. Connected things (Parent, Joint, Node) belong in the base scene in this version.
Cell assets follow the existing scene cook; cell text and assets are read at game load,
including on the web. Cells bound live things and bodies, not asset memory or I/O.

After input, before physics, cells enter in coordinate order, static things before bodies,
names sorted within each group. A whole cell enters or waits for the next step's budget.
Physics waits while any requested cell is pending; scripts still run and may gate travel
on `stream.loaded`. An initial scene has no cells until step 1. Followers are read at the
start of the step, so script movement affects the next boundary. Missing followers fail
(E0577); keep them in the base scene. A teleport may show queued cells for several steps.

Changes and deletions of owned things are kept when their cell drops, including Body
velocities. Dormant bodies do not simulate; re-entry rebuilds their physics from those
fields (solver contacts and sleeping timers start fresh). A thing crossing its cell's
boundary becomes world-owned permanently, never duplicated on re-entry. Its current cell
and immediate neighbours stay required, even off camera. Script-spawned things are always
world-owned. Crossing the finite manifest's edge has no ground guarantee. Ground geometry
must cover the cell and bodies must fit the loaded margin; choose radii for their speed.

`cell.enter` and `cell.leave` are ordinary events with the string `"X,Z"` as `value`, no
entity, visible to scripts in that step. Enter means all rows exist; leave means they have
been saved and removed. Use `find` again after re-entry: old entity handles are dead.
`stream.loaded(x,z)` queries residency; `stream.hold(x,z,on?)` keeps/releases a cell.
C#: `Scene.Loaded`, `Scene.Hold`, and `Events.Count`/`Events.At` read the same events.
Holds, ownership and deltas are in world state: replay, snapshots and moments preserve
them. `scene.load` resets them with the world. `stream.read` reports that state; the
`stream` profiler span times the boundary, `stream.cells` and `stream.entered` count work.

Errors: E0576 invalid grid/cell content (fix the named file); E0577 absent/unplaced
follower or nonfinite/out-of-range position (keep followers placed inside the grid);
E0578 a name collision at entry (use unique spawned names); E0579 holding an undeclared
cell (add it to the manifest). Ordinary scene/type/file errors retain their existing codes.

