---
name: frost-project
description: Use when editing game.toml or scene files, declaring custom components, loading assets or sharing scene content.
---

# project

Use when editing game.toml or scene files, declaring custom components, loading assets or sharing scene content.

| In a script | Does |
| --- | --- |
| `stream.loaded(x, z)` | Whether the cell at this world position is fully resident; false without streaming. In 2D use x/y. Finite coordinates required (E0577) |
| `stream.hold(x, z, on?)` | Hold the cell at a world position at the next step boundary; false releases, omitted means true. Holds are booleans, not counted; unknown cell is E0579. See project streaming |

## The project file

`game.toml` is everything about a game that is not a scene or a script. Every key, with
what it means:

[Read example 1](examples.md#example-1).

[Read example 2](examples.md#example-2).

[Read example 3](examples.md#example-3).

[Read example 4](examples.md#example-4).

[Read example 5](examples.md#example-5).

[Read example 6](examples.md#example-6).

[Read example 7](examples.md#example-7).

[Read example 8](examples.md#example-8).

[Read example 9](examples.md#example-9).

[Read example 10](examples.md#example-10).

[Read example 11](examples.md#example-11).

[Read example 12](examples.md#example-12).

[Read example 13](examples.md#example-13).

A file whose top-level `scene` key is not a table is a project. Any other file is a
bare scene: it is loaded with no scripts, no input actions and no components of its own.

Every game has parts of the engine's own besides those above: what a thing is under, which player it is shown to, what turns at a steady rate, and in a 3D game what follows another (a third-person camera), and how its model is posed.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Parent` | `of` | text | `""` | The name of the entity it is under. Under one with a `Transform` its own `Transform` is local to that one's; under a group (a named entity with no `Transform`) or nothing, in the world. Despawning that entity despawns this one. The tree shows siblings in the order the scene writes them; scripts walk things in the order they were made, and what is drawn over what is `layer`'s to say, never the tree's. Where it is in the world is drawn, picked, looked from (a `Camera` under a parent), heard (`sound.play` at it) and read by `placed` and world.entities; `get` reads its own fields. Under a parent flipped by a negative scale its turn is mirrored too. A `Collider` with no `Body` is held there too, moved and turned with its parents each step (its size is not scaled). A `Body`, `Mover` or UI `Node` under a thing with a `Transform` is refused, by the scene and at the next step after a script or an edit puts it there |
| `Tags` | `list` | text | `""` | The words, apart by commas or spaces: `"pushable, heavy"`. A tag is one whole word of it |

### Streaming cells

A project may add one grid, active in every scene:

[Read example 14](examples.md#example-14).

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

