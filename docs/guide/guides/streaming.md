# Streaming worlds

Build a world bigger than you could keep loaded at once. You cut it into cells: scenes
on a grid that enter near the things your game follows and leave behind them. Which cells are in at a step is decided by
one rule, before physics, from what the world holds, so a recorded run streams the same
way on every machine and every time it is played again. The whole of it is
[streaming cells](../../reference/project.md#streaming-cells) in the reference.

## A road of four cells

The [stream-cells sample](../../examples/stream-cells/game.toml) is a hero walking right
along a road of four cells and back:

::: include examples/stream-cells/game.toml

A cell is an ordinary scene, written in world coordinates, named by its grid place
(`X_Y.toml` in 2D, `X_Z.toml` in 3D); `floor(position / size)` is the cell a point is in,
negative places too. Only the cells listed exist; a gap is empty world.

::: include examples/stream-cells/cells/1_0.toml

What is always there (the hero, the camera, the interface) is the base scene. A follower
must be in it: a follower that is missing or outside the grid is `E0577`.

::: include examples/stream-cells/base.toml

## The table

| Key | Is |
| --- | --- |
| `folder` | Where the cells are, from the project file |
| `cells` | The cells, listed: a file missing is an error |
| `size` | A cell's side, in world units |
| `load` | How many cells round a follower are brought in (1 when left out) |
| `drop` | How far a cell may be before it leaves, at least `load` (2 when left out): the gap stops a cell entering and leaving on a boundary |
| `followers` | The things cells gather round; left out, the lowest placed `Camera` |
| `budget` | How many things may enter in one step (256 when left out): a cell enters whole, or waits for the next step |

In 3D the same table bounds the graphics memory the models' pictures take, which is most
of a big world's. Any of these keys turns that on, with or without a grid of cells:

| Key | Is |
| --- | --- |
| `reach` | How far from the eye a model's picture is as fine as the frame reads it, in world units (600 when left out), or `"all"` |
| `keep` | How many times `reach` away a picture keeps the levels it has (1.25 when left out) |
| `ahead` | How many seconds along the eye's flight are asked for before it is there (2 when left out) |
| `memory` | The most bytes of pictures decoded and waiting for the graphics device (`"512MiB"` when left out), or `"all"` |
| `device` | The most bytes of models' pictures on the graphics device (`"768MiB"` when left out), or `"all"` |
| `first` | What the first frame waits for: `"floor"`, each picture's small levels (when left out), or `"whole"`, all its view reads |

A picture then has only the levels the frame reads, and finer ones arrive as the eye nears
it. A played frame never waits for one: it draws the level it has. A shot waits, so it is
the same picture every time. None of it is in the world: a recorded run plays to the same
checksum with any of these values.

## In a script

`cell.enter` and `cell.leave` are events like any other, with the cell's `"X,Y"` as their
value, seen by scripts in the same step. Entering means every thing of the cell is there;
leaving means its things were saved and removed.

::: include examples/stream-cells/main.luau
::: include examples/stream-cells-cs/main.cs

| Call | Does |
| --- | --- |
| `stream.loaded(x, y)` | Whether the cell at this world position is wholly in. A position, not a cell's number: the cell two along with `size = 160` is `stream.loaded(2 * 160, 0)` |
| `stream.hold(x, y, on?)` | Keeps the cell at this world position in (or, with `false`, lets it go) whatever the followers do |

An entity number kept from a cell is dead once the cell leaves: `find` it again after it
comes back. Physics waits while a cell it needs is still on its way in; scripts still
run, and can hold back travel on `stream.loaded`.

## What a cell remembers

A thing a cell owns keeps its changes when the cell leaves: a moved crate is where it was
left when the cell comes back, a body keeps its velocity, a despawned thing stays gone. A
thing that crosses out of its cell becomes the world's for good and never doubles on the
way back. Things scripts spawn are always the world's. All of it is world state, so a
replay, a snapshot and a seek keep it; `scene.load` starts it afresh.

## Checks and costs

- `frost check` reads every cell; a wrong grid or cell is `E0576`, a name two cells share
  at entry `E0578`, holding a cell that is not listed `E0579`.
- `frost test` holds the run's checksum, streaming included, and `frost test --restore`
  shows that a game put back at a checkpoint streams on the same.
- The protocol's `stream.read` says which cells are in, what is saved of those that are
  out, and whether physics may step. The `stream` span in `frost bench` times the boundary;
  `stream.cells` and `stream.entered` count its work.

## Limits

Cell text and assets are read when the game loads, on the web too: cells bound the things
and bodies alive, not the memory of assets. Of that memory `device` bounds the pictures
models are painted with, but in a web or phone export not a PNG or JPEG inside a model's
file, which is there whole: keep a large one beside its model. Connected things (a
`Parent`, a `Joint`, an interface `Node`) belong in the base scene, and a cell cannot
include scenes. Ground must cover its cell, and bodies must stay within the cells kept in.
