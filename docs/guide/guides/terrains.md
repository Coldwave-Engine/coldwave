# Terrains

Paint a level with what each cell *is* (grass, water, sand) and let the engine pick the
tile: the edge where grass meets sand, the inner corner, the shore. The map stays text,
one character a cell, and every tile is picked from the cells round it, the same on every
machine. This page sets up the two common kinds of set in five minutes; every rule is in
the [tilemaps reference](../../reference/tilemaps.md) under Terrains.

::: assumes
A tilemap ([2D](2d.md)): a picture cut into cells, a `legend` and `rows`.
:::

## 1. Say which tile is which: the keys

A terrain set belongs to its tileset picture, once for the whole game, in the project
file. Its `keys` are the picture drawn again in characters, a small block for each cell
of the picture, in the picture's own layout: blocks side by side with one space between
them, block rows with one empty line between them. A block says what its tile needs
around it.

**A 16-tile corner set** (two terrains, each corner of a tile one or the other). Draw
the tiles in any layout; here the picture is 4 by 4, sand `s` and water `w`:

```toml
[terrains.shore]
image = "art/shore.png"
match = "corners"
keys = """
ss ss ss ss
ss sw ws ww

sw sw sw sw
ss sw ws ww

ws ws ws ws
ss sw ws ww

ww ww ww ww
ss sw ws ww
"""
```

Each block is a tile's four corners, top-left, top-right, then bottom-left, bottom-right.
A corner set's tiles are drawn on the points where four cells meet, so the shore runs
along the cells' edges, exactly where a collider of the cells would be.

**A 47-tile set** (`match = "both"`, often called a blob set). Each block is 3 by 3: the
middle is the terrain the tile is for, each neighbour is that terrain or `.`:

```toml
[terrains.meadow]
image = "art/meadow.png"
match = "both"
keys = """
--- ... .g. ... .g. gg. ... .g.
--- .g. .g. gg. gg. gg. .gg .gg
--- ... ... ... ... ... ... ...

.gg ... .g. gg. .gg ggg ... .g.
.gg ggg ggg ggg ggg ggg .g. .g.
... ... ... ... ... ... .g. .g.
"""
```

(The first two of its six block rows; `fixtures/terrain/game.toml` has all 47.) `---` is a
cell that is no terrain tile, here a stone the map's `legend` draws. A corner counts only
when both sides beside it are grass, which is what makes 256 arrangements 47. With
`match = "sides"` corners are not read at all: 16 tiles by the four sides, for walls,
pipes and roads.

The layout is yours: the keys follow the picture, whatever tool drew it. The engine's
fixture lays its 47 tiles out in the order of their numbers (`make.py` says how), and its
corner set in the binary order of its corners; no other tool's layout was checked.

## 2. Write the map in terrain characters

```toml
[meadow]
Transform = { x = 0, y = 0 }
TileCollider = { solid = "g#" }

[meadow.Tilemap]
image = "art/meadow.png"
tile = 16
legend = "#"
rows = """
....................
.ggggg.......#......
.gg.gg..............
.ggggg..........gggg
"""
```

`g` is not in the legend: it is a terrain of the picture's set, so each `g` draws the
tile its neighbours call for. `#` is the legend's tile, drawn as ever; any other character
draws nothing. Colliders and paths read the characters, so `TileCollider = { solid = "g#" }`
is solid where the grass is drawn.

## 3. Check it

```sh
frost check game.toml
```

An arrangement the map has and no key has is named, with where it first is, how many
cells have it, and the tile drawn meanwhile (the nearest key's):

```text
W1206 level.toml: `meadow` has terrain `g` of the terrain set of art/meadow.png with no
tile for the neighbours .../.gg/... (first at column 1, line 1 of its rows ...)
```

Draw that tile, add its block to `keys`, and the warning goes.

## What the engine decides

- **The map's edge.** Past its edge a map goes on as its edge cells: grass that reaches
  the edge runs on, with no rim, so a map that fills the screen never grows one by
  accident. For a rim, leave a row of empty cells:

  ```toml
  rows = """
  ........
  .gggggg.
  """
  ```

- **Several tiles with one key** are variations: each cell picks one by its place, the
  same everywhere. Draw a tile twice to make it twice as likely.
- **A script that changes a cell** (`set` of `rows`, or the kit's `put` and `write`)
  changes the tiles round it at the next picture. The engine keeps each terrain map's tiles
  and picks again only the lines a write changed and those beside them: a frame pays for a
  terrain tile about what it pays for a legend's.
- **Two terrains in one set** meet as the set draws them: a corner set has a tile for
  each mix at a point (sand and water above), a 47-tile or sides set treats another
  terrain as not its own.
- **A character in both the legend and a set** is the legend's tile, and `frost check`
  says so (W1207).
- **What it costs.** A game with no `[terrains]` ships none of it; `frost export` adds
  the part to a game that has the table.

`fixtures/terrain` is the whole game: a lake in a corner set, meadows in a 47-tile set,
a pond through a round mask, pixel-perfect, and a script that digs and fills cells.
