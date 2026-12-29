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
  edges, so no crack shows beside a finer one; `[lods] ground` says how many pixels). In a
  world of 64 tiles or more those wholly behind its hills are left out of the picture, and
  still cast their shadows. A ground of more than 1024 samples a side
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
  1), `variation = 0.3` (how much the colour varies over tens of metres, against
  tiling) and `wide = 8` (2 to 64: from afar each layer's pictures are read that many
  times as wide, mixed in from where a pixel holds more than one of a picture's own to
  where it holds `wide`, and from there again, four times over, so a far hillside is not
  one tile over and over; a layer read twice where two widths mix) and `tints = [[0.6,
  0.85, 0.6], [1.5, 1.3, 0.8]]` (its colour times the first to the second, red, green and
  blue each from 0 to 2.55, in patches tens of metres across: a meadow from deep green to
  yellow green, its `Grass` with it; a layer with `tinted = false` keeps its own colour). Its weights are worked out once, as it cooks, its `height` rules by its own
  heights as if it stood at 0 (placed higher or lower, it keeps them); each point is
  drawn in its four strongest layers, a tile to 204.7 metres. Several painted grounds in a
  frame are each drawn in their own layers, in a flat mirror (`[render] mirror`) too.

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
  `sway` (0 none, to 4: a flower 1, a tree 0.2). With `drift = 20` a kind stands only in
  drifts some 20 metres across (1 to 1000; patches of its own, thinned toward their edges),
  and where it stands it is where it was without. Every number comes from a seeded hash and
  + - * / alone, so a file is the same places on every machine (`frost export` ships it
  cooked, `NAME.vsct`). A kind may be placed by hand or by a tool instead:
  `{ model = "Pine.glb", places = "pines.places", far = [300, 340] }` reads its places from
  that text file beside the scatter, a line a place in the thing's frame, numbers with
  spaces between: `x y z`, then its turn `x y z w` (none: upright), then its size, one
  number or along `x y z` (none: 1); `#` starts a comment. Such a kind has no `density` or
  rules (only `far`, `cast`, `tint`, `sway`, `material`, `p`, `impostor`, `depth`), any order of lines draws, and a
  scatter whose kinds all have `places` needs no `ground`. `material = "leaves"` draws a kind
  with that material of `[render.materials]`, as `Mesh.material` draws a thing, and
  `p = [a, b, c, d]` are its own four numbers (`thing`). Each kind is drawn out to `far = [start, end]`
  metres from the eye, thinning out place by place over the band (none: always), into
  shadows unless `cast = false`, a see-through model's parts writing no depth unless the kind
  says `depth = "write"` (as `Mesh.depth`: water, for `taa` to steady); one instanced run a mesh, culled against the view on the
  device. A kind's model with levels beside it (`Pine.lod1.glb`, `Pine.lod2.glb`) is drawn
  at the level each place's size in the picture asks for, by `[lods] sizes` and `band` as a
  thing with a `Mesh` is: from one to the next in a quarter of a second, so nothing pops.
  A place too small in the picture for its model is its far picture (Far pictures, below);
  `impostor = 0.03` says under what part of the picture's height for this kind, whatever its
  model's triangles, and `impostor = 0` has none. A kind drawn so shrinks into the ground
  over its `far` band in place of that; with no `far` it goes on to the horizon.
  Places
  are gone through a `cell` at a time: a cell out of the picture, past its kind's `far` and
  in no shadow's view costs one test, so a land of 135,000 places costs what the picture
  holds (a flat mirror shows the places the picture or a shadow holds). `E0590`: a scatter
  the cook cannot place.

- Ground cover, too dense to keep a place of, is a scatter's kinds with `grown = true`: `{ model =
  "turf.glb", grown = true, density = 620, far = [18, 30], by = "sown.png", thin = 0.4, blend = 0.5,
  sway = 0.6 }`. The graphics card grows such a kind round the eye as it goes, by the same keys
  (`density`, `layers`, `least`, `slope`, `height`, `drift`, `scale`, `tall`, `turn`, `tilt`, `sink`,
  `tint`, `sway`, `material`, `p`, levels beside its model), casting no shadow unless `cast = true`,
  out to `far` (`[30, 40]`; it must end). `near = [22, 40]` fades it in from there, so a clump of
  wide blades takes over where a fine tuft ends: overlap one's `near` with the other's `far`. `by`
  is a grey picture over the whole ground, its first row at -z: as thick as it is white, none
  outside `band = [least, most]` (0 to 1); a placed kind takes `by` too. `thin` (0.6) is how tall
  it is where it stands thinnest, `blend` (0 to 1) how much of the ground's own colour and slope it
  takes, more with distance: 0 for a flower, 0.8 for far grass that must not end in a line. The
  file's `budget = 1000000` is the most triangles its kinds are together all round the eye where
  they are thickest (a view holds about a third): past it all thin alike, the rest wider
  (`cover_kept_percent` of `frost bench --draw` says how many are left). A phone sees 0.6 as far, a
  quarter of the budget. Up to 15 kinds. A model of 10 to 60 triangles is right, with levels of
  fewer beside it (`turf.lod1.glb`): a tuft is small, so write `[lods] sizes = [0.06, 0.025]`, and
  smooth its blades (`taa` or `msaa = 4`). The scene has the `Ground` the scatter names. Nothing is
  placed at load and none is a thing.
  Past where they end a painted ground of up to 12 layers is of its cover's own colour, as thick as
  `by` and the rules say and in grains, so a drift of poppies is red on a far hill: a kind with a
  `near` stands there for the others and adds none.
  A picture of density from another tool has no scale of its own: it covers the ground's `size`
  whatever its pixels, so give `size` the metres it was painted over (its units a hundredth where they
  are centimetres; one of a larger land is cut to the ground's part) and turn it so its first row is
  at -z. One plant a square metre is `density = 100`; a density given for 1,000 by 1,000 centimetres
  is the same number here.

- **Far pictures** need no art and no key: the cook draws a model from 64 sides into two
  pictures (`NAME.vfar`), and where it is under 0.05 of the picture's height it is drawn as
  one square with them, lit by the sun, the sky and the lamps as the model is, in its fog, in
  the sun's shadows and its own shade; it casts from a flat card turned to the sun. A model
  has them that has over 4,096 triangles and either a `Scatter` strews it or the scenes begin
  with 8 things or more of it, or that has over 512 and, at its last level, a million in all
  its places. `[lods] impostor = 0.05` sets the size for every model (0: none has any), a
  scatter's kind its own, whatever its model's triangles. The model and its picture change
  places pixel by strewn pixel, so nothing pops: a thing's in a quarter of a second, a scatter's
  within `[lods] band` of that size while the eye moves, and whole once it rests. Far places
  of a scatter are drawn a block at a time and cost the processor nothing a place. A far one
  does not sway and casts no shadow from a lamp. A thing is itself however far where its parts
  are tinted apart, see-through or outlined. A model no pictures can be made of is `W0471` and
  drawn as it is. A model's take 2.8 MB on the card, 0.5 to 0.7 MB in an export and a second
  or two of cooking.

- **Far pictures and materials.** A material's `fragment` and `light` run on the square with
  what they read on the model: `world` (its surface, about), `origin`, `thing`, `p`, `clock()`,
  `uv2.y`, the normals, and as `color` and `corner_color` the model's own colour there with its
  pictures in it. What a square has not is the part's own pictures, `uv`, `uv2.x`, a colour's
  alpha (the model's mean stands for it) and the slope of `world` (`dpdx`). A model drawn with
  a material that reads one, or has a `vertex`, is drawn as itself however far, and so is one
  that glows or is see-through in part or has bones: far pictures never change a game's
  picture for the worse unasked. A scatter's kind that says `impostor` has them all the same
  and `frost check` says what it loses (`W0466`). Its pictures are of the model as its file
  paints it, and `base_picture` is white there: `textureSample(base_picture, paint_sampler,
  uv) * corner_color` comes out right, and one that samples it elsewhere, or not on every
  part, has the file's colours far off and its own near by.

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

- `Flowers = { colors = "0xd8362a 0xf4f1e4 0xf0c62e 0x6f86e8", shares = "3 4 4 1", talls =
  "0.75 0.6 0.55 0.7", drifts = "9 14 14 0", density = 12, size = 0.09 }` beside a `Grass`
  grows flowers among its blades: up to 8 kinds, each a colour of `colors`, its share of
  the flowers (`shares`; none: equal), its height in metres (`talls`; none: 1.3 times the
  grass's, at most 2) and how many metres across its drifts are (`drifts`; 0: that kind
  everywhere; none: the one before's, 12 for the first). A kind grows only inside its own
  drifts, thick there and none between, `density` flowers a square metre where every
  kind's drift is thickest (at most 4,096 a 4-metre patch). A flower is a stem and a head
  `size` metres across: petals cut out of two crossed squares (4 to 8 by its kind) with a
  warm eye, open to the sky and the sun, lit as the blades, swaying with the `Wind`; fewer
  and larger with distance as blades are, a fleck of its colour from afar. In the grass's
  one draw: none is a thing, none moves a checksum. Things on one ground file grow the
  first one's flowers.

- `Blades = { soft = 0.7, through = 0.5 }` beside a `Grass` lights its blades softly:
  `soft` (0 to 1) brings them nearer one brightness with lighter, yellower tips, keeps a
  far field as covered as a near one (blades widen as fast as they thin out) and shortens
  them over the last of `far`, so the field's far edge sinks into the ground and is no
  line; `through` (0 to 1) is how much of the sun comes through a blade seen against it.
  Without it blades are lit as they always were.

- `Wind = { turn = 60, strength = 3, gusts = 0.5 }` (the lowest thing's) blows the way a
  thing turned `turn` degrees about up faces (0: toward -z), `strength` metres a second,
  its gusts (`gusts`, 0 steady to 1, none to twice as strong) rolling along it: grass
  bends with it, a scatter's kinds lean with it by their `sway`, shadows too, and specks
  are carried as far as it blew where they are over their age. Drawing alone, one formula
  on the CPU and the device (`frost_core::Wind`): no checksum moves. Clouds keep the
  Sky's `wind_x` and `wind_z`.


For runnable call forms, read [call examples](examples.md).
