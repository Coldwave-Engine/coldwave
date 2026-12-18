# Lights in 2D

Light a 2D world: a lamp that warms what is near it, a torch whose cone sweeps a yard, a
dim night over everything. A light is a thing with a `Light`, the same part a 3D game
lights with; in a 2D game it lights the layers it names, and every picture is the same
bytes natively and in both browsers. This page lights a scene in five minutes; every rule
is in the [drawing reference](../../reference/drawing.md) under Lights in 2D.

::: assumes
A 2D scene ([2D](2d.md)): things with a `Rect`, a `Sprite` or a `Tilemap` on layers.
:::

## 1. Night first: an ambient light

A layer that a light names is *lit*: it shows its pictures times the light that reaches
each pixel. Where no lamp reaches, only the ambient light does, so begin with one, or the
layer is black there (`frost check` says so, `W1211`, with the line to add):

```toml
[night]
Light = { kind = "ambient", color = 0x283048, to = 1 }
```

`from` and `to` are the layers it lights, both included (names from `[layers]` work too).
Left out, a light lights every layer; here layers 0 and 1, the floor and what stands on
it. A layer no light names (layer 9, the score) is drawn as it always was, and so is a
thing on the screen (`Screen`), whatever its layer. Text on a lit layer is lit like any
picture there (a sign on a wall darkens with the wall); a heads-up display belongs on a
layer no light names, or on `Screen`.

## 2. A lamp

```toml
[lamp]
Transform = { x = 100, y = 100 }
Light = { color = 0xffc070, energy = 1.6, range = 96, to = 1 }
```

A point light gives its colour times its `energy` at its place, less and less to nothing
at `range` world units, smoothly (`(1 - d²/r²)²`). Lights add up: a pixel shows its
picture times the sum, at most four times as bright as the picture. Move the lamp, fade
it (`set(lamp, "Light", "energy", 0.5)`), turn it off (`energy = 0`): it is a part like
any other, kept in the world, the checksum and every snapshot.

## 3. A torch: a spot

```toml
[torch]
Transform = { x = 300, y = 168 }
Rotation = { angle = 225 }
Light = { kind = "spot", color = 0xa0c0ff, energy = 2, range = 200, inner = 10, outer = 24, to = 1 }
```

A spot lights a cone along its thing's `Rotation` (0 is to the right, anticlockwise in
degrees): whole within `inner` degrees of its axis, fading to nothing at `outer`. Turn the
thing to sweep it.

## 4. Pixel art

With `[window] pixel = true` the light is worked out at the middle of each frame pixel, so
it steps at the frame's pixels as the art does, at any window size.

## 5. Shadows

```toml
[lamp]
Transform = { x = 100, y = 100 }
Light = { color = 0xffc070, energy = 1.6, range = 96, to = 1, shadows = true }

[crate]
Transform = { x = 120, y = 72 }
Sprite = { image = "art/crate.png", w = 24, h = 24, layer = 1 }
Collider = { shape = "box", w = 24, h = 24 }
Occluder = {}

[barrel]
Transform = { x = 210, y = 110 }
Sprite = { image = "art/barrel.png", w = 20, h = 24, layer = 1 }
Occluder = { shape = "alpha" }
```

A light with `shadows = true` is stopped by every thing with an `Occluder`. Its `shape`
says where the outline comes from: `"collider"` its `Collider` (a box, a circle, a capsule
or a polygon, scaled and turned as the physics holds it); `"alpha"` its picture where it is
half or more opaque, traced on whole pixels and kept to 32 edges (a `Rect` casts its box);
`"auto"`, the default, the collider when the thing has one, else the alpha. A `Tilemap`
with an `Occluder` casts from its `TileCollider`'s solid tiles (from every tile it draws
when it has none), joined into long edges, so a wall of forty tiles is four.

A thing lights its own pixels: its shadow starts where the light leaves it. Shadows are
soft over a little more than a degree at their edges and are the same picture on every
GPU and in both browsers: each light's shadows are worked out on the CPU in whole numbers
and kept while the light and what is near it stand still.

## 6. Normal maps

A picture's normal map is the picture beside it named `_n`: `art/stones.png` has its normal
map in `art/stones_n.png`, a PNG of the very same size, red right, green up and blue out of
the picture, 128 flat (what Laigter, SpriteIlluminator and Sprite DLight write). In a lit
game every sprite, part of a picture (`src_x` to `src_h`), `Slice`, `Repeat` and tilemap
drawn from the picture is lit through it: nothing in the scene names it, so a script that
changes `Sprite.image` changes the normal map too. A light's `height` (units above the
plane, 32 when left out) is what it is lit by: low, a light grazes and every bump shows;
high, it lights from above and the picture looks flat.

```toml
[lamp]
Transform = { x = 100, y = 100 }
Light = { color = 0xffc070, energy = 1.6, range = 96, height = 24, to = 1 }
```

A mirrored sprite (`flip_x`, `flip_y` or a size below 0) has its normals mirrored, and a
turned one (`Rotation`) has them turned. A normal map of another size than its picture is
not drawn and the picture is lit flat (`frost check` says so, `W1217`); an atlas's frames
are lit flat too (`W1218`, said when its sheet has a normal map beside it or it packs one
as a frame): draw such sprites from a picture, a sheet's frames as its parts. Ambient light
is the same from every side and is not turned by a normal map. `fixtures/lights2d`'s
`normals.toml` is a floor and three shields lit through theirs, `normals_pixel.toml` the
same yard pixel-perfect.

## What it costs

A game with no `Light` has none of this: its player is built without it (`frost export`).
A lit game whose scenes give no thing an `Occluder` has none of the shadows either: the
part is declared only in a game whose scenes give a thing one, so nothing else can cast
a shadow, and its player is built without them (`fixtures/lights2d`: 54 KB less of each web
player, 24 KB with gzip, and 66 KB of the desktop's). A game whose scripts alone make
occluders gives one thing in a scene an `Occluder`. Normal maps are a part of their own,
which only a lit game that loads one is built with (`fixtures/lights2d`'s `normals.toml`:
13 to 16 KB more of each web player, 5.6 to 7 KB with gzip, beside the normal maps' own
files); a lit pixel with a normal map costs a whole-number square root, and one more for each light
that reaches it, and the processor's frame is as before (the scoreboard's
`draw2d_lit_normals` against `draw2d_lit`: 1.381 M instructions against 1.375 M).
A lit pixel costs a few dozen whole-number operations for each light that reaches its
quad; a picture draws with the 32 lights that give the view the most light, the rest left
out and faded as they come and go (`frost check` warns of a scene with more, `W1213`). A
thing drawn with `Blend` (a glow, a spark) is light itself and is never lit; boxes and
shapes are not lit either, nor what a `Mask` cuts (`frost check` says so of a masked thing
on a lit layer, `W1214`). `fixtures/lights2d` is a whole lit scene, with its recording,
and `shadows.toml` there the same yard with shadows.

A picture casts the shadows of the 16 shadowed lights that give the view the most light,
from at most 4,096 occluder edges, the nearest to each light first; past either the rest
light without shadows or cast nothing, counted by the profiler (`lights2d.unshadowed`,
`lights2d.edges_left_out`) and warned of by `frost check` (`W1215`). An `Occluder` with
nothing to take its shape from is `W1216`. A shadowed light costs its pixels three reads
more; a light that moves, or one with something moving near it, has its shadows worked
out again on the CPU, a few hundred operations for each edge in its reach.
