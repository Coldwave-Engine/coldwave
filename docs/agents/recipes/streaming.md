# Recipe: stream a world

Goal: a world bigger than what is kept alive at once, cut into cells that enter near
the player and leave behind, with the run still replaying to one checksum.

## Steps

1. Keep in the base scene what is always there: the player (a follower must be there,
   `E0577` otherwise), the camera, the interface, and anything connected by `Parent`,
   `Joint` or `Node`.
2. Write each cell as an ordinary scene in world coordinates, in one folder, named by
   its grid place: `X_Y.toml` in 2D, `X_Z.toml` in 3D, where X is `floor(x / size)`.
   Thing names are unique across every cell.
3. Declare the grid with a `[stream]` table that lists every cell.
4. React to `cell.enter` and `cell.leave` events (value `"X,Y"`); `find` things of a
   cell again after it comes back.

The [stream-cells sample](../../examples/stream-cells/game.toml) is all four steps:

::: include examples/stream-cells/game.toml

::: include examples/stream-cells/main.luau
::: include examples/stream-cells-cs/main.cs

Fetch the details with `frost reference project` (its streaming section) and
`frost reference stream.loaded`.

## Checks

```sh
frost check game.toml               # every cell is read: E0576 names a bad one
frost test --write game.toml        # first time: replay and checkpoints
frost test game.toml                # ok: 600 steps to run checksum ...
frost test --restore game.toml      # put back at each checkpoint, it streams on the same
frost run --headless --steps 150 --state game.toml  # entered and left, from state
```

Over the protocol, `stream.read` at a step says which cells are in, what is saved of the
others and whether physics may step: seek to a step where the player is on a boundary and
read it. `frost bench` shows the `stream` span and the `stream.entered` count: the cost of
the steps where cells enter. A cell enters whole, so a slow entry is a cell with too much
in it: split it.

## Pitfalls

- A cell entering is whole or not at all; a cell with more things than `budget` never
  enters. Split it or raise the budget.
- Physics waits for a cell it needs: a teleport shows queued cells for several steps.
- Cell text and assets are all read at load, on the web too: cells bound live things and
  bodies, not asset memory. For the pictures models are painted with, add `device =
  "256MiB"` (or another view key) to the same table: each then comes by level, as fine as
  the view reads it (`frost reference project`).
- Ground must cover its cell; a body must stay inside the cells kept in.
