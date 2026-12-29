---
name: frost-tilemaps
description: Use when drawing a level from text with tilemaps, their tile kinds, turned or animated tiles and terrains.
---

# tilemaps

Use when drawing a level from text with tilemaps, their tile kinds, turned or animated tiles and terrains.

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Tilemap` | `image` | text | `""` | The tileset: a PNG file's path. It is cut into cells, counted along its rows from the top-left |
| `Tilemap` | `tile` | whole number | 16 | The width of a cell in image pixels, and of a tile in world units |
| `Tilemap` | `tile_h` | whole number | 0 | The height of both. 0: the same as `tile`, a square |
| `Tilemap` | `legend` | text | `""` | Which character draws which cell: the first character the first cell, and so on. A character that is not here draws nothing |
| `Tilemap` | `rows` | text | `""` | The map: one line of characters a row of tiles, the top row first |
| `Tilemap` | `layer` | whole number | 0 | Drawing order, shared with the others |
| `Tilemap` | `turns` | text | `""` | How each tile is turned: lines like `rows`, a character for the tile in the same place. `1` to `3` turn it that many quarters anticlockwise, `4` mirrors it left to right, `5` to `7` mirror it and then turn it 1 to 3 quarters. Any other character, or none, leaves it as drawn |
| `Tilemap` | `clips` | text | `""` | Characters that play a clip of `[clips]` wherever they are, parted by commas: `"~ = water, * = torch"`. A clip the game has not, an entry not so written, or a clip of atlas frames kept turned or trimmed stops it with `E0589` |

### Tilemaps

A tilemap draws a level from text. Its `Transform` is the bottom-left corner of the
grid (not its centre): the last line of `rows` is the bottom row, and each character
is one square of `tile` units, or `tile` wide and `tile_h` high when `tile_h` is set
(bricks: `tile = 16`, `tile_h = 8`).

```toml
[ground]
Transform = { x = 0, y = 0 }

[ground.Tilemap]
image = "tiles.png"
tile = 16
legend = "#=^"
rows = """
..........
....C.....
...===..^.
##########
"""
```

Here `#` draws the first cell of `tiles.png`, `=` the second and `^` the third. `.`
and `C` are not in the legend, so they draw nothing: a game's script can read `rows`
(it is a field like any other) and put a coin where it finds a `C`, test what
character is under a foot, or change a character with `set` to break a block. Lines
may differ in length. A character is any one, past ASCII too (`é`, `水`), so a legend
names as many kinds as its picture has cells. Only the tiles the camera sees are sent to
the device, and a whole map is one draw call.

**Turned tiles.** `turns` turns or mirrors the tile in the same place, one character a
cell, so one picture of a corner draws all four. Here `r` is a corner whose arms reach
right and down, `-` the top edge and `|` the left edge:

```toml
legend = "r-|"
rows = """
r--r
|..|
r--r
"""
turns = """
...3
...4
1662
"""
```

`1`, `2` and `3` turn the corner into the other three; `4` mirrors the left edge into the
right one, `6` (mirrored, then a half turn) the top edge into the bottom one. A tile turns
about its cell's middle; one that is not square, turned a quarter, reaches past its cell.
A turn changes what is drawn, not a `TileCollider`; a script reads and writes `turns` as
it does `rows`.

**Animated tiles.** `clips = "~ = water"` draws every `~` of the map as the clip `water`
of `[clips]` shows it now, whatever the legend says of `~`, all in step on the game's
clock: the seconds of the step drawn, so a recording, a seek and a snapshot draw the same
frame, and a paused game holds it. A clip with no `image` is cells of the map's own
picture (`water = { frame = [16, 16], at = [0, 32], count = 4, fps = 6 }`); one on an atlas
plays its frames. Its `order` and `loop` hold (a clip that does not loop stays on its last
frame); its events are a `Clip`'s alone. A `turns` character turns a clip's tile too.

**Terrains.** A character the project's `[terrains]` gives the map's picture is a terrain:
it draws the tile the cells round it call for. The set's `keys` are the picture drawn again
in characters, a block a cell in its own layout (one space between blocks, one empty line
between block rows, `---` a cell that is no terrain tile). `match = "both"` (47 tiles): 3 by 3 blocks, the middle the terrain, each neighbour it or
`.`, a corner read only when both sides beside it are the terrain; `"sides"` (16): corners
not read; `"corners"` (16 a pair of terrains): 2 by 2 blocks of a tile's corners, drawn on
the points between cells, so terrains meet along the cells' edges. Past the map's edge its
edge cells go on (no rim; for one, leave a row of empty cells). A legend character is the
legend's tile. Several tiles with one key are variations, picked by the cell's place; an
arrangement no key has draws the nearest key's, and `frost check` names it (W1206). Tiles
are picked once and kept; a write to `rows` picks again only the lines round it. How-to:
the Terrains guide.

**Lights in 2D.** `Light = { kind, color, energy, range, inner, outer, shadows, height, from, to }`
lights the layers `from` to `to`, both included (left out: every one). A light with
`shadows = true` is stopped by a thing with `Occluder = { shape }`: `"collider"` its collider,
`"alpha"` its picture, `"auto"` (left out) the first of the two it has. The Lights in 2D guide.

