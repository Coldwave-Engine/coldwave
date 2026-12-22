---
name: frost-ground
description: Use when shaping 3D land, a height-field ground and its painted layers, asking its height, or scattering rocks, bushes and trees over it.
---

# ground

Use when shaping 3D land, a height-field ground and its painted layers, asking its height, or scattering rocks, bushes and trees over it.

| In a script | Does |
| --- | --- |
| `ground.at(x, z)` | In a 3D game, the ground under `x`, `z`: `{ entity, height, nx, ny, nz, layers }` of the lowest thing whose `Ground` is there (its surface's y, its normal, each picture layer's weight), or nil where no ground is. The protocol's `ground.at` answers the same |

- `Ground = { file = "art/hill.ground.toml", color = 0x7c8a5c }` is a height field, drawn
  lit in one colour where its thing's Transform puts its middle (its turn and scale are not
  read). The file is a few lines of TOML: `heights = "hill.png"` (a grey PNG beside it,
  16 bits a sample or 8, square, its side from 4 to 4096 samples, row 0 at -z),
  `size = [64, 64]` (metres across x and z), `low = 0` and `high = 4` (the heights of
  black and white). The cook makes it into metres once (`frost export` ships it cooked,
  `NAME.vgrd`); each cell is two triangles split from its corner nearest -x and -z. It is
  drawn in tiles of 64 by 64 cells, each only when its box is in the view (one draw a
  tile, which `render.passes` counts; the sun's shadow pass draws those the sun sees), with
  every corner, every second or every fourth: the fewest that move its surface less than
  half a pixel from where the eye sees it (a coarser tile hangs a skirt a metre down its
  edges, so no crack shows beside a finer one). A ground of more than 1024 samples a side
  (4 km of land a metre a sample is one file of 4081) is kept in wider squares too, 2 by 2
  tiles, 4 by 4 and so on, each one draw of 16 by 16 cells chosen by the same half pixel,
  so land far off costs a few draws; `ground.at` and the physics read every sample
  whatever is drawn. Each corner keeps its normal in two 16-bit
  numbers and its place is worked out on the device, so a ground's picture may differ by
  one level in up to about one pixel in a thousand from the same ground drawn as one mesh.
  The
  protocol's `ground.at {x, z}` says the height and the slope there. `E0490`: a ground the
  cook cannot read. `W0459` (`frost check`, `frost export web`): a ground over 512 samples a side, said
  with what its tiles hold on the device with every level: about 12 MB of buffers at 1024
  (one mesh of it would hold 80 MB) and 190 MB at 4096, which a phone or a browser may need for the rest of
  the game. A `Collider = { shape = "ground" }` beside it makes the 3D physics
  collide with it (Jolt's height field, each height kept to 8 bits within its 2 by 2
  block, so it is off what `ground.at` says by at most a 510th of how much the block's
  heights differ).
  `layers = [{ image = "grass.png", tile = 4 }, { image = "rock.png", tile = 6, slope =
  [25, 38] }, { image = "snow.png", tile = 8, height = [15, 17] }]` (at most 16) draws it in
  pictures, each repeating every `tile` metres over x and z, in place of its `color`: the
  first everywhere, each later one over those before it from none at its first number to
  all at its second (smoothly), by the slope in degrees (of the drawn surface, its normal
  mixed across each triangle) or by the height in the world. Its pictures are cooked into
  the ground with every level. `ground.at` says each layer's weight there by the same rule.
  A ground is painted when it has more than 4 layers or any of these: a layer's `mask =
  "path.png"` (a grey PNG of the heights' size: how much it covers there, in place of a
  slope or height), `normal = "rock_n.png"` (tangent space, green up) and `surface =
  "rock_s.png"` (occlusion, roughness and height in red, green and blue), each picture
  of every layer one size, and `triplanar = true` (read from three sides, for a cliff);
  the file's `blend = 0.2` (how deep the pictures' heights blend the layers' edges, 0 to
  1) and `variation = 0.3` (how much the colour varies over tens of metres, against
  tiling). Its weights are worked out once, as it cooks, its `height` rules by its own
  heights as if it stood at 0 (placed higher or lower, it keeps them); each point is
  drawn in its four strongest layers, a tile to 204.7 metres. Several painted grounds in a
  frame are each drawn in their own layers; none in a mirror (there it is in its `color`).

- `Scatter = { file = "art/meadow.scatter.toml" }` draws rocks, bushes, trees and flowers
  over a ground as data, not as things: no place is a thing of the world, none moves a
  checksum, none is a collider. The file names its ground (`ground = "hills.ground.toml"`,
  beside it, placed in the thing's frame: give it the Ground's Transform), a `seed` and a
  `cell` (metres, 16), and `kinds = [{ model = "Rock_3.glb", density = 2, slope = [0, 40],
  sink = 0.2, tilt = 1, scale = [0.6, 1.4], far = [90, 110] }, ...]`. The cook places each
  kind cell by cell, `density` places a hundred square metres, and keeps one only where
  the ground's slope is within `slope` (degrees), its height within `height` (metres) and
  the summed weight of its `layers` (the ground's layers named by their pictures,
  `layers = ["grass.png"]`) is at least `least` (0.5; thinned toward it); it turns it
  about up by `turn` (degrees, `[0, 360]`), sizes it by `scale` and its height by `tall`
  (ranges), leans it toward the ground's normal by `tilt` (0 to 1), sinks it `sink` metres
  times its size, multiplies its colours by `tint` (0xRRGGBB) and lets a `Wind` sway it by
  `sway` (0 none, to 4: a flower 1, a tree 0.2). Every number comes from a seeded hash and
  + - * / alone, so a file is the same places on every machine (`frost export` ships it
  cooked, `NAME.vsct`). A kind may be placed by hand or by a tool instead:
  `{ model = "Pine.glb", places = "pines.places", far = [300, 340] }` reads its places from
  that text file beside the scatter, a line a place in the thing's frame, numbers with
  spaces between: `x y z`, then its turn `x y z w` (none: upright), then its size, one
  number or along `x y z` (none: 1); `#` starts a comment. Such a kind has no `density` or
  rules (only `far`, `cast`, `tint`, `sway`), any order of lines draws, and a scatter whose
  kinds all have `places` needs no `ground`. Each kind is drawn out to `far = [start, end]`
  metres from the eye, fading through the screen door over the band (none: always), into
  shadows unless `cast = false`; one instanced run a mesh, culled against the view on the
  device. A kind's model with levels beside it (`Pine.lod1.glb`, `Pine.lod2.glb`) is drawn
  at the level each place's size in the picture asks for, by `[lods] sizes` and `band` as a
  thing with a `Mesh` is: two levels through the door within a band, nothing pops. Places
  are gone through a `cell` at a time: a cell out of the picture, past its kind's `far` and
  in no shadow's view costs one test, so a land of 135,000 places costs what the picture
  holds (a flat mirror shows the places the picture or a shadow holds). `E0590`: a scatter
  the cook cannot place.

- `Grass = { layers = "0", density = 60, tall = 0.45, far = 40 }` beside a painted `Ground`
  grows blades on it near the eye, drawn and not things: none moves a checksum, none is a
  collider, none casts a shadow. `layers` are the ground's layers it grows on, by their
  places in the ground file (`"0 1"`; none: the first), as thick as they weigh there
  (none on the path a mask paints); `density` blades a square metre where they weigh all,
  `tall` metres high, coloured as the first layer's picture times `color` (0xRRGGBB).
  Fewer and wider with distance, gone by `far` metres; `budget` (300,000) is the most
  blades it may draw, and makes `far` shorter where needed. A phone draws a blade as one
  triangle, 0.6 as far and a quarter of the budget. One instanced draw a 4-metre patch.
  Things on one ground file grow the first one's `density` and `tall`.

- `Wind = { turn = 60, strength = 3, gusts = 0.5 }` (the lowest thing's) blows the way a
  thing turned `turn` degrees about up faces (0: toward -z), `strength` metres a second,
  its gusts (`gusts`, 0 steady to 1, none to twice as strong) rolling along it: grass
  bends with it, a scatter's kinds lean with it by their `sway`, shadows too, and specks
  are carried as far as it blew where they are over their age. Drawing alone, one formula
  on the CPU and the device (`frost_core::Wind`): no checksum moves. Clouds keep the
  Sky's `wind_x` and `wind_z`.

