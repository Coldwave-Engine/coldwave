---
name: frost-navigation
description: Use when finding a path round walls and obstacles in 2D or 3D, walking it, or setting how large an agent is.
---

# navigation

Use when finding a path round walls and obstacles in 2D or 3D, walking it, or setting how large an agent is.

| In a script | Does |
| --- | --- |
| `nav.request(x1, y1, x2, y2)` | Asks for a path from the first point to the second round the colliders that never move, and gives the ask's number. The answer comes at a later step: see Navigation. In a 3D game each point has three numbers: `nav.request(x1, y1, z1, x2, y2, z2)` |
| `nav.path(id)` | Two values: the path, a list of points `{ x, y }` (in a 3D game `{ x, y, z }`) to walk through in order, the first where it starts; and whether it is partial (it ends at the place nearest the goal that was reached). Nil while the path is not found yet. Handed over once: keep the list |
| `nav.cancel(id)` | Forgets an ask, answered or not. False when there is none |

- **Navigation.** Paths are found on a grid of square cells baked from the solid
  colliders that never move: static ones, with no `Body` or `kind = "static"`, and a
  `TileCollider`'s solid tiles. Sensors, one-way platforms and bodies that move are not
  in it. `[navigation]` in the project file sets `cell` (8 units a side), `radius` (8:
  how far a walker's middle stays from a collider; a cell is closed when a collider
  comes nearer than that to any point of it, so a gap must be `2 * radius` wide and a
  cell more) and `budget` (4096). The grid is baked in tiles of 32 by 32 cells as
  searches reach them, and a tile is baked again after a collider under it was made,
  moved, changed or despawned, or a tile of a map written: the next path asked sees the
  open door. A path asked in one step is answered in the physics of a later one, oldest
  ask first: each search is whole within a step and looks at `budget` cells at most (it
  then gives a partial path, as it does to a goal that cannot be reached: walk it and
  ask again), and a step starts no search once its searches have looked at `budget`
  cells. The step an answer comes at so follows from the asks and the colliders alone,
  never from the machine: the same game has the same paths at the same steps
  everywhere, in a replay and after a snapshot is put back, and the asks and answers
  waiting are in the checksum. A path starts at the point asked from and ends at the
  point asked for (or, from or to a place too near a wall, at the middle of the open
  cell nearest it); between, it turns at cell middles, and every straight piece keeps
  `radius` clear. Steering along it, and round what moves, is the game's.

- **Navigation in 3D.** A 3D game finds paths when its project file has a `[navigation]`
  table (an empty one will do; without it `nav.request` is refused in a sentence, and
  `frost export` builds 3D navigation into the player only of a game with it). The
  calls and the rule for an answer's step are 2D's; what paths are found on is a mesh
  of flat polygons, baked from the triangles of every solid collider that never moves
  (a box, a ball, a capsule, a cylinder, a ground) wherever an agent can stand: an
  agent `height` tall (1.8) and `radius` wide (0.3), on ground no steeper than `slope`
  (40 degrees), over steps no higher than `climb` (0.45). The world is cut into cells
  `cell` across (0.2) and half that high, so a size is good to a cell: `climb` is 0.4
  with these numbers, a point of a path lies up to a cell's height above the ground,
  and ground that rises more than `climb` over two cells is not walked whatever
  `slope` says. `budget` (4096) counts polygons looked at. The mesh is baked in tiles
  of 32 by 32 cells, all of them before the first answer and a tile again after a
  collider that reaches it was made, moved, changed or despawned; baking is not
  counted, so it makes that step longer and no answer later. A path has a point where
  it turns and wherever it crosses onto ground at another height, so walking straight
  from point to point follows the stairs. It starts at the
  place on the mesh nearest the point asked from, within `radius` and two cells
  sideways and `height` up or down (with none there, the answer has no points and is
  partial), and ends at the one nearest the point asked for (with none so near, at
  the place the mesh comes nearest, partial). A mesh holds 4096 tiles: colliders that
  cover more ground get warning `W1117` and no paths, until `cell` is larger.

```toml
# Optional: navigation, the grid `nav.request` finds paths on, baked from the colliders
# that never move. Left out: as written here. A game with this table has the physics.
[navigation]
cell = 8       # how many world units a cell of the grid is across
radius = 8     # how far a walker's middle stays from a collider, in world units
budget = 4096  # how many cells the searches of one step look at, and one search at most
# A 3D game's table is what gives it paths at all: with it (an empty one will do) the
# game has a mesh baked from its colliders, and `frost export` builds 3D navigation into
# its player. There a cell is 0.2 across (and half that high), `radius` is 0.3, `budget`
# counts the mesh's polygons, and three more keys say what an agent is:
# height = 1.8  # how tall an agent is: it walks only where that much is free overhead
# climb = 0.45  # the highest step an agent walks up or down
# slope = 40    # the steepest ground an agent walks, in degrees from level, 0 to under 90
```

