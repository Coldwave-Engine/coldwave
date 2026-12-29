| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Transform` | | | | Gives the entity its place in the world, which it needs to be drawn |
| `Transform` | `x` | number | 0 | The centre of what is drawn, in world units from the left edge |
| `Transform` | `y` | number | 0 | The centre of what is drawn, in world units from the bottom edge |
| `Rect` | | | | Draws a rectangle of one colour |
| `Rect` | `w` | number | 1 | Width in world units |
| `Rect` | `h` | number | 1 | Height in world units |
| `Rect` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB`: red, green and blue, two hex digits each. Higher bits are ignored |
| `Rect` | `layer` | whole number | 0 | Drawing order: a higher layer is drawn over a lower one |
| `Rect` | `alpha` | number | 1 | How much the fill covers: 0.1 a faint sheet. It fades the fill alone, not its border, halo or children |
| `Sprite` | | | | Draws a picture, or a part of one |
| `Sprite` | `image` | text | `""` | The picture: a PNG or JPEG file's path, relative to the project file, or an atlas's (a `.atlas.toml` file). Empty draws nothing |
| `Sprite` | `frame` | text | `""` | The frame to show of an atlas `image` (see Atlases); `src_*` then cut a part of it, stopping at its edge. Unknown: `E0531` |
| `Sprite` | `w` | number | 0 | Width in world units. 0 is the width of the part shown, one unit to an image pixel |
| `Sprite` | `h` | number | 0 | Height in world units. 0 is the height of the part shown |
| `Sprite` | `src_x` | whole number | 0 | The left edge of the part shown, in image pixels from the image's left |
| `Sprite` | `src_y` | whole number | 0 | The top edge of the part shown, in image pixels from the image's top |
| `Sprite` | `src_w` | whole number | 0 | The width of the part shown, in image pixels. 0 is everything to the right of `src_x` |
| `Sprite` | `src_h` | whole number | 0 | The height of the part shown, in image pixels. 0 is everything below `src_y` |
| `Sprite` | `tint` | whole number | `0xffffff` | A colour as `0xRRGGBB` that every pixel is multiplied by. White leaves the picture as it is |
| `Sprite` | `flip_x` | true or false | false | Mirror the picture left to right |
| `Sprite` | `flip_y` | true or false | false | Mirror the picture top to bottom |
| `Sprite` | `layer` | whole number | 0 | Drawing order, shared with `Rect` and `Text` |
| `Sprite` | `cover` | true or false | false | Fill `w` by `h` with the middle of the picture, cut to that shape, not stretched |
| `Text` | | | | Writes a line or more of text |
| `Text` | `text` | text | `""` | What to write. `\n` starts a new line |
| `Text` | `size` | whole number | 1 | World units to one font pixel: a glyph is 5 by 8 font pixels, the next starts 6 further on and the next line 10 down, so a line of n letters is `(6n - 1) * size` wide. Less than 1 is 1 |
| `Text` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB` |
| `Text` | `align` | number | 0.5 | Where `Transform.x` is along each line: 0 its left end, 0.5 its middle, 1 its right end |
| `Text` | `layer` | whole number | 0 | Drawing order, shared with `Rect` and `Sprite` |
| `Text` | `source` | text | `""` | What the engine writes in place of `text`. `"fps"`: the pictures the screen showed over the last second, a Show FPS label; measured where the game is shown, so no script reads it and no checksum moves. A picture taken off-screen shows the rate the game asks for (`[window] fps`, or 60). `"error"`: the error that stopped the game, on its fatal card (`fatal`). `""`: `text` |
| `Tilemap` | | | | Draws a level from text, a character a tile |
| `Tilemap` | `image` | text | `""` | The tileset: a PNG file's path. It is cut into cells, counted along its rows from the top-left |
| `Tilemap` | `tile` | whole number | 16 | The width of a cell in image pixels, and of a tile in world units |
| `Tilemap` | `tile_h` | whole number | 0 | The height of both. 0: the same as `tile`, a square |
| `Tilemap` | `legend` | text | `""` | Which character draws which cell: the first character the first cell, and so on. A character that is not here draws nothing |
| `Tilemap` | `rows` | text | `""` | The map: one line of characters a row of tiles, the top row first |
| `Tilemap` | `layer` | whole number | 0 | Drawing order, shared with the others |
| `Tilemap` | `turns` | text | `""` | How each tile is turned: lines like `rows`, a character for the tile in the same place. `1` to `3` turn it that many quarters anticlockwise, `4` mirrors it left to right, `5` to `7` mirror it and then turn it 1 to 3 quarters. Any other character, or none, leaves it as drawn |
| `Tilemap` | `clips` | text | `""` | Characters that play a clip of `[clips]` wherever they are, parted by commas: `"~ = water, * = torch"`. A clip the game has not, an entry not so written, or a clip of atlas frames kept turned or trimmed stops it with `E0589` |
| `Camera` | | | | Makes the entity the camera, whose place is the middle of the frame. One for each player: `For` |
| `Camera` | `zoom` | number | 1 | How many frame units one world unit covers. Not above 0 is 1 |
| `Pass` | | | | Gives a frame graph pass its numbers this frame: one thing a pass |
| `Pass` | `of` | text | `""` | The pass's name in `[render]`: `bright`, `add`, `panini`, `aces`, an outline or a game's own effect: these read numbers (`frost check` warns of another, W0457) |
| `Pass` | `threshold` | number | 0.6 | Its threshold, as the pass's own |
| `Pass` | `strength` | number | 1 | Bloom strength, Panini distance, ACES exposure, or how much of an outline's ring is drawn (0 none) |
| `Pass` | `p0`..`p7` | number | 0 | Eight more for a game's own effect, which reads them by `numbers()` |
| `Pass` | `on` | true or false | true | `false` puts a pass that draws meshes or layers, or the flat mirror (`mirrored`), to rest: it draws nothing, and what reads its target finds it cleared (a mirror's floor shows the sky). Not for an effect, whose numbers turn it off (`E0449`). Passes made for the meshes (`ao`, `taa`, `distance`) go on |
| `Screen` | | | | Keeps the entity in place on the frame: the camera does not move it |
| `Opacity` | | | | Makes what the entity, and everything under it (`Parent`), draws see-through, or hides it: a parent at 0.5 over a child at 0.5 is 0.25 |
| `Opacity` | `alpha` | number | 1 | How much of what the entity draws covers what is behind: 1 all of it, 0.5 half. Not above 0 hides the entity: nothing is drawn for it. Above 1 is 1 |
| `Tint` | | | | Multiplies the colours of what the entity and everything under it draws, 2D or a 3D `Mesh`: one write flashes a whole rig |
| `Tint` | `color` | whole number | `0xffffff` | The colour multiplied by; white changes nothing |
| `Rotation` | | | | Turns the entity's rectangle and sprite |
| `Rotation` | `angle` | number | 0 | How far the entity's rectangle and sprite are turned about `Transform`, in degrees, anticlockwise |
| `Shadow` | | | | Draws a copy of the entity's text behind it, a little apart |
| `Shadow` | `color` | whole number | `0x000000` | The colour of the copy of the entity's text drawn under it |
| `Shadow` | `x` | number | 2 | How far right of the text the copy is drawn, in the text's units |
| `Shadow` | `y` | number | -2 | How far up; below the text is negative |
| `Shadow` | `blur` | number | 0 | How soft the copy's edge is, in the text's units, in a style with a `field`: with `x` and `y` 0, a glow. 0 is sharp |
| `Outline` | | | | Draws a line round the letters of the entity's text, in a style with a `field` |
| `Outline` | `color` | whole number | `0x000000` | The colour of the line |
| `Outline` | `width` | number | 2 | How far the line reaches out from the letters, in the text's units |
| `Pivot` | | | | Moves the point the entity's rectangle and sprite stand and turn on |
| `Pivot` | `x` | number | 0 | The point of the entity's rectangle and sprite that stands on `Transform`, in units right of their centre |
| `Pivot` | `y` | number | 0 | The same point, in units above their centre |
| `Blend` | | | | Adds the entity to what is behind it, as light |
| `Blend` | `add` | number | 1 | How much the entity is added to what is behind it instead of covering it: 1 all light, 0 the usual covering. Outside 0 to 1 is the nearer end |
| `Slice` | | | | Cuts the sprite in nine, so a small frame makes a panel of any size |
| `Slice` | `left` | whole number | 0 | How many pixels at the left of the sprite's picture are a border that keeps its size |
| `Slice` | `right` | whole number | 0 | The same at the right |
| `Slice` | `top` | whole number | 0 | The same at the top |
| `Slice` | `bottom` | whole number | 0 | The same at the bottom |
| `YSort` | | | | Draws the entity in front of those that stand higher in its layer |
| `YSort` | `foot` | number | 0 | The entity sorts by height within its layer: this is where its feet are, in units above `Transform` (below is negative) |
| `Mask` | | | | The entity's rectangle and sprite are not shown: the things under it are drawn only where they cover |
| `Order` | | | | Places the entity within its layer, before height and slot; with `group`, its parts too |
| `Order` | `at` | whole number | 0 | Within a layer, lower is drawn first: before `YSort` and slot order |
| `Order` | `group` | true or false | false | The things under it (`Parent`) are sorted as one, in its place, and by their own `Order` among themselves |
| `Scale` | | | | Draws everything the entity draws larger or smaller, and makes its `Collider` so (see Physics) |
| `Scale` | `x` | number | 1 | How many times wider everything the entity draws is. Below 0 mirrors it |
| `Scale` | `y` | number | 1 | How many times taller |
| `Shape` | | | | Draws a ring, a disc or a line in a rectangle, as a `Rect` is drawn: `Rotation`, `Scale`, `Opacity` and `Blend` apply, and its edges are smooth |
| `Shape` | `kind` | text | `"ring"` | `"ring"`: a band inside the ellipse the rectangle holds; `"disc"`: all of it; `"line"`: a line along the rectangle's width, through its middle |
| `Shape` | `w` | number | 1 | The rectangle's width in world units: a circle's diameter |
| `Shape` | `h` | number | 1 | Its height. Unequal to `w`, a ring is an ellipse |
| `Shape` | `width` | number | 1 | How thick a ring's band or a line is, in world units |
| `Shape` | `from` | number | 0 | Where a ring or a disc starts, in degrees anticlockwise from the right: with `to` below a whole turn on, a ring is an arc and a disc a wedge |
| `Shape` | `to` | number | 360 | Where it ends |
| `Shape` | `dash` | number | 0 | Dashes this long with gaps as long, round a ring or along a line, in world units. 0: unbroken |
| `Shape` | `color` | whole number | `0xffffff` | The colour as `0xRRGGBB` |
| `Shape` | `layer` | whole number | 0 | Drawing order, shared with the others |
| `Corners` | | | | Rounds the corners of the `Rect`, or of a one-piece `Sprite`; a `Scroll` view's rounds what it shows |
| `Corners` | `r` | number | 4 | Every corner's radius, in world units; too large ones shrink together, so a large `r` is a pill |
| `Corners` | `tl` | number | -1 | The top-left corner's own radius. Below 0: `r` |
| `Corners` | `tr` | number | -1 | The top-right corner's |
| `Corners` | `br` | number | -1 | The bottom-right corner's |
| `Corners` | `bl` | number | -1 | The bottom-left corner's |
| `Border` | | | | Draws a line inside the box's edge, following its `Corners` |
| `Border` | `width` | number | 1 | How thick, in world units, inside the edge |
| `Border` | `color` | whole number | `0xffffff` | Its colour as `0xRRGGBB` |
| `Border` | `alpha` | number | 1 | How much of what is behind it it covers: 1 all, 0 none |
| `Border` | `light` | number | 0 | A white line one unit thick inside the top edge, this strong: glass's highlight |
| `Halo` | | | | Draws a soft shadow or glow round the box (or inside it), and a ring outside its edge |
| `Halo` | `color` | whole number | `0x000000` | The shadow's colour: black for a shadow, a bright one for a glow |
| `Halo` | `alpha` | number | 0.5 | How strong the shadow is at its strongest. 0: no shadow, only the ring |
| `Halo` | `x` | number | 0 | How far right of the box the shadow is, in world units |
| `Halo` | `y` | number | -2 | How far up; below the box is negative. `x` and `y` 0: a glow all round |
| `Halo` | `blur` | number | 8 | How soft its edge is, in world units, as CSS's `box-shadow` blur. 0 is sharp |
| `Halo` | `spread` | number | 0 | How much larger than the box the shadow is on every side (inset: smaller) |
| `Halo` | `inset` | true or false | false | True: the shadow is inside the box, over its fill: a well |
| `Halo` | `ring_width` | number | 0 | A sharp band this wide outside the box's edge: a focus ring. 0: none |
| `Halo` | `ring_color` | whole number | `0xffffff` | The ring's colour |
| `Halo` | `ring_alpha` | number | 1 | How much of what is behind it the ring covers |
| `Gradient` | | | | Fills the entity's `Rect` from its `color` to another along a line, smoothly, with no bands |
| `Gradient` | `to` | whole number | `0x000000` | The colour at the far end |
| `Gradient` | `alpha` | number | 1 | How much the far end covers: 0 fades the fill out towards it |
| `Gradient` | `via` | whole number | -1 | A third colour as `0xRRGGBB`, at the middle. Below 0: none, two colours |
| `Gradient` | `angle` | number | 270 | Which way it runs, in degrees anticlockwise from the right: 270 top to bottom |
| `Gradient` | `radial` | true or false | false | True: round a point instead, from `color` at the point to `to` at `r` |
| `Gradient` | `x` | number | 0.5 | The point, from the box's left edge (0) to its right (1) |
| `Gradient` | `y` | number | 0.5 | The point, from the box's bottom (0) to its top (1) |
| `Gradient` | `r` | number | 1 | How far it reaches `to`, in parts of the way from the point to the box's furthest corner |
| `Backdrop` | | | | Makes the box frosted glass: what is under the lowest layer a scene puts a `Backdrop` on shows blurred under its fill |
| `Backdrop` | `blur` | number | 12 | The blur's radius, in world units; the frame's strongest sets it for all |
| `Backdrop` | `saturate` | number | 1.4 | How many times as vivid what shows through is: 1 as it is, 0 grey |
| `Repeat` | | | | Repeats the sprite's picture where its part (`src_x` to `src_x + src_w`, and down) runs past the picture's edge, instead of stretching the edge: a scrolling belt, a tiled floor. Move `src_x` to scroll it. The whole picture repeats, not a frame of it |
| `Font` | | | | Writes the entity's `Text` in one of the project's text styles |
| `Font` | `style` | text | `""` | The text style the entity's `Text` is written in: a name under `[fonts]` in the project file. `""` is the built-in font |
| `Wrap` | | | | Breaks the entity's `Text` into lines no wider than a width |
| `Wrap` | `w` | number | 0 | The entity's `Text` starts a new line before a word that would pass this width, in units. 0: it does not |
| `Wrap` | `ellipsis` | true or false | false | Truncate each explicit line to `w` with `...` instead of wrapping; dots shorten when the width cannot fit them |
| `Skin` | | | | Draws a 2D skin: a picture bent by a skeleton's bones |
| `Skin` | `of` | text | `""` | The skin, by its name under `[skins]` in the project file. Empty draws nothing |
| `Skin` | `layer` | whole number | 0 | Drawing order, shared with the others |

- **Axes.** A game sees its
  whole frame, with the origin at the bottom-left corner, x growing to the right and y
  growing up, and one world unit to one pixel of the frame (`[window] size`, 960 by
  540 when left out).
- **Anchor.** `Transform` is the centre of a rectangle and of a sprite: each covers
  `x - w/2` to `x + w/2` and `y - h/2` to `y + h/2`. For text it is the middle of the
  block's height, and `align` says where along a line it is. There is no scale. The
  engine's own font is drawn pixel for pixel, never smoothed, so each letter is put on
  whole pixels of the picture it is drawn into: in a picture smaller or larger than the
  frame (a window of another size, `[ui] fit`) a text keeps every stroke down to one
  picture pixel to a font pixel. Below that (a text of size 1 at
  half size) a picture cannot hold its strokes: give the text a larger `size`, or a `Font`.
- **Order.** Lower layers first; layers may be negative. Within one layer the order
  is by entity slot, which a game does not choose, unless `Order` or `YSort` says. An entity with several of the three is drawn rectangle, sprite, then text.
  A project may name its layers (`[layers]`: `actors = 3`); a scene then writes
  `layer = "actors"` or `layer = 3`, the same thing. Scripts write the number.
- **Colour.** sRGB bytes, written to the picture unchanged: `0xf2364b` reads back from
  a captured frame as exactly (0xf2, 0x36, 0x4b). A picture's own alpha is respected.
  A colour has no alpha of its own: see-through is the entity's `Opacity`.
- **Rotation.** An entity with `Rotation` draws its rectangle and its sprite turned by
  `angle` about their centre: 90 stands a bar on end, a negative angle turns clockwise.
  Text and tilemaps are not turned. To point one thing at another:
  `set(e, "Rotation", "angle", math.deg(math.atan2(dy, dx)))` for a picture drawn facing
  right. A `Collider` on the entity is turned with it (see Physics), and physics gives
  a body that turns a `Rotation` of its own; a script that tests overlaps itself decides
  what a turned thing touches. Like `Opacity`, a script cannot add
  it later: give `Rotation = {}` in the scene file or when spawning. The engine's tests draw
  the same picture, pixel for pixel, on Metal and in both web builds; a turned edge falls
  between pixels, so that is measured there and not promised for every graphics adapter.
- **Shadow.** An entity with `Shadow` draws its text twice: first a copy in the shadow's
  colour, moved by `x` and `y`, then the text over it, so a banner stands off whatever is
  behind it without a second entity kept in step. It does nothing for a rectangle, a
  sprite or a tilemap. Give it in the scene file or when spawning: `Shadow = {}` is black,
  2 right and 2 down.
- **Pivot.** A rectangle or a sprite stands with its centre on `Transform`. With `Pivot`
  another point of it does, and `Rotation` turns it about that point: `Pivot = { x = -10 }`
  on a bar 20 long holds it by its left end, like an arm at the shoulder or a door at
  its hinge. The point is counted on the picture as drawn before it is turned.
  It is in units, not a share of the size, so it does not follow a size that changes:
  for a bar that empties towards one end, hold it by that end with `Pivot` once and
  shrink it with `Scale.x` (0 to 1), rather than writing `Rect.w` and `Pivot.x` together.
- **Skins.** `Skin = { of = "arm" }` draws the project's `[skins.arm]`: a picture, points
  on it, and triangles between them. Each point lists the bones that move it, with its place
  in each bone's own units and a `weight` (adding up to 1), and is drawn at the weighted sum
  of where they put it: a point moved by two bones bends the picture smoothly between them.
  Bones are things under things, moved by clips of keys (see Bones), found from the
  thing as a clip finds its own: `hero/upper` for a skin on `hero`, or else `upper`.
  `Opacity`, `Tint` and `Blend` apply. A skin the project has not, or a bone no thing is,
  stops the load with `E0608`.
- **Blend.** An entity with `Blend` is added to what is behind it: its colours make the
  picture lighter and hide nothing, which is how a glow, a flame, a spark or a beam of
  light is drawn. Black adds nothing, so a picture of light on black needs no alpha.
  `add` between 0 and 1 mixes adding with covering; `Opacity` still scales how much is
  drawn. Draw order is unchanged: layers, then entities.
  A tint can only darken a picture. To flash a sprite bright when it is hit, spawn a
  second entity on it with the same `Sprite` and `Blend = {}` for a few steps: the
  picture is added to itself, towards white. It is not a flat white shape.
- **Scale.** An entity with `Scale` draws everything it draws that many times larger,
  across (`x`) and up (`y`), about the point that stands on `Transform`: a rectangle or
  a sprite about its centre or its `Pivot`, a text from where it starts, a tilemap from
  its corner. Below 0 mirrors. It is how a thing pops, squashes or breathes without its
  `w` and `h` being touched: `set(coin, "Scale", "x", 1.3)`.
- **Slice.** A sprite with `Slice` is cut in nine: the four corners are drawn one unit
  a pixel, the edges stretch along their length and the middle fills the rest. One small
  picture of a frame then makes a panel, a button or a speech bubble of any `w` and
  `h`. `src_*` still picks the part of a sheet, and flips and `Rotation` work as on any
  sprite.
- **YSort.** In a game seen from above, who is in front depends on who stands lower.
  Entities with `YSort` in one layer are drawn from the highest to the lowest, by
  `Transform.y + foot`, after the layer's entities that have none (the floor). Give a
  tall sprite its feet: `YSort = { foot = -12 }`.
- **Mask.** A thing with `Mask` is a window the things under it (`Parent`) are seen
  through: its own rectangle and sprite are not drawn, and what is under it is drawn
  only where they cover, and of a sprite only where its picture's alpha (times `Opacity`)
  is half or more: a picture whose edge fades is cut where it is half faded, never
  blended. A mask in a mask shows what is in both. A mask gathers its things as a group
  does (`Order`). One that draws nothing shows nothing. What it hides is not there to
  `frame.at` and `blame.pixel` (the same half alpha), to `frame.in` beyond the mask's box,
  nor to an outline pass, which rings what is seen; the pointer presses a node under a
  mask only inside the mask's box (a node's, or a `Rect`'s or `Sprite`'s on the screen):
  the interface reads no picture's alpha. Cost: two draws more for each
  run of a mask's things in drawing order; nothing for a game with none. An exported game
  has masks, and `Order`, when a scene gives a thing one: a game whose scripts alone make
  them gives one thing in a scene `Order = {}` (or a `Mask = {}` with nothing under it).
- **Order in a layer.** Within a layer, things are drawn by `Order.at`, then `YSort`, then slot.
  `Order = { group = true }` on a parent gathers everything under it: in each layer its
  parts follow one another at the parent's place (its `at`, its `YSort`), sorted among
  themselves by their own; groups nest. Two knights of three parts each, grouped, overlap
  whole, never arm through body. Layers still come first: a part on another layer is drawn
  with that layer.
- **Opacity.** Everything drawn (rectangle, sprite, text, tilemap, 3D `Mesh`) uses
  its picture's alpha times `alpha` times every ancestor's `Opacity` (`Parent`): one
  root write fades a figure's parts. Below 1, 3D things join the see-through ones
  after opaque things, farthest first, revealing what's behind; shadows stay whole.
  Hide with `set(e, "Opacity", "alpha", 0)`;
  restore to 1. Hidden entities cost nothing to draw but still move, collide and
  can be found. Without `Opacity`, an entity draws in full. Scripts cannot add it
  later: give anything that will fade or hide `Opacity = {}` in its scene or when spawning.
- **Numbers.** A number field is a 32-bit float. A scene file or a script may give it
  any number and gets the nearest 32-bit float back (0.1 reads back as
  0.10000000149011612). A whole-number field holds 32 bits with a sign and refuses a
  fraction.
- **Camera.** With no `Camera` the world and the frame are the same: the origin is
  the frame's bottom-left corner. An entity with a `Camera` and a `Transform` is the
  camera: its `Transform` is the world point at the middle of the frame, and `zoom`
  scales the world about that point. With several, the one in the lowest entity slot
  is used; in a game for several players each has their own (`For = { player = 1 }`), seen
  through by that player alone. The camera is world state like any other: a script moves it
  with `set`.
  The renderer does not round: for sharp pixel art keep the camera, and what moves,
  on whole units, or draw the game pixel-perfect (`[window] pixel = true`), which does.
- **Screen.** A score, a title or a backdrop that must stay put has `Screen`: its
  `Transform` is then in frame units from the frame's bottom-left corner, whatever
  the camera does. Layers order world and screen entities together.
- An entity without a `Transform` is not drawn. A rectangle or sprite with a width or
  height of zero draws nothing.

In a scene file:

```toml
[player]
Transform = { x = 120, y = 118 }
Rect = { w = 36, h = 36, color = 0xf2364b, layer = 2 }

[coin]
Transform = { x = 300, y = 200 }
Sprite = { image = "art/coins.png", src_w = 16, src_h = 16, w = 32, h = 32, layer = 3 }

[score]
Transform = { x = 480, y = 500 }
Text = { text = "0", size = 4, color = 0xd9b98a, layer = 9 }
```

# Sprites

A sprite's picture is a PNG or a JPEG file (`.jpg`, `.jpeg`) named by its path, relative
to the project file. Every sprite of one picture shares it. A JPEG is baseline or
progressive, 8 bits a channel, told by its first bytes, drawn as stored (EXIF orientation
is not applied); one that cannot be read is `E0534`. `frost export` ships it as the file it
is, and the game's player then has the JPEG reader (43 KB of a page with gzip). A `.ktx2`
(Basis Universal) ships as it is, at most 8192 a side; `E0538`: it cannot be read; `E0539`:
the project's `[pictures]` asks for plain ones. One too
large for the memory left ends the game. Animation is a script changing `src_x` and `src_y` to
another part of one sheet. Pictures are sampled the way the project file's
`[window] filter` says, the same for all of them: `"nearest"` for pixel art, which is the
default, or `"linear"`.

**Materials on sprites.** In a game whose frame graph draws no meshes, `Material = { of =
"flash", p0..p7 }` on a thing draws every quad it draws (its Sprite, Rect, letters or tiles;
not a Shape) through that material's `fragment`, with the thing's own numbers:
`[render.materials] flash = { fragment = "flash.wgsl" }` (no `vertex` or `light` there).
`fn fragment(uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32>`: `uv`
is the point on the quad, 0, 0 at its top left to 1, 1; `color` its picture there times
its tint and opacity; `p` the numbers. It returns the colour drawn, straight alpha.
`clock()` is the step's seconds, so a replay draws the same; `texel(dx, dy)` is the
picture's texel that far from the pixel's, clear outside the part shown (an outline).
`pictures` (at most 2) are `picture_0` and `picture_1`, as in 3D: `textureLoad` reads
them whole, the same on every device. A hit flash: `return vec4<f32>(select(color.rgb,
p[0].yzw, p[0].x > 0.5), color.a);`. Drawn unlit, not pixel-snapped, and plain inside a
`Mask`. A material's file saved is drawn from the next frame. `E0437`: a material
undeclared; `E0456`: one that does not compile, here or in a browser, at its file and line.

# Atlases

`NAME.atlas.toml` puts pictures on pages of at most 4096 by 4096, each a frame with a
name: `pictures = ["hero/*.png"]` packs the PNG files its patterns match (`*` is any run
of a file's name in one folder; `hero/run_0.png` is the frame `run_0`), or `sheet =
"coins.png"`, `grid = [8, 8]`, `names = [...]` cuts one sheet. `trim = true` cuts clear
borders off, `rotate = true` lets a frame lie turned, `page = 1024` sizes the pages; a
frame keeps its first size, so nothing moves. `[pivots]` gives frames (by name or
pattern) the point that stands on `Transform`, in pixels from the top left: `"run_*" =
[8, 22]`. A clip plays frames by name (Animation). Errors: `E0530` a frame larger than a
page, `E0532` a pattern that matches nothing, `E0533` a `frame` on a sprite with a
`Repeat`, `E0557` a `Repeat` past a side of a picture in blocks that is no multiple of 4
pixels.

# Tilemaps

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

# Text

One font is built in: 5 by 8 pixels a glyph, the printable ASCII characters, drawn
for this engine (760 bytes). A character it does not have is drawn as `?`. It has one
width for every glyph, 6 font pixels from one to the next, and lines are 10 apart.
`size` is a whole number, and each line starts on a whole unit, so in a frame with one
unit to a pixel every font pixel is a sharp square. This is enough for a score and a
title.

**A game's own fonts.** The project file names *text styles* under `[fonts]`: each is a
size in pixels and one or more TrueType or OpenType files (`.ttf`, `.otf`). A `Text`
on an entity that also has `Font = { style = "body" }` is written in that style:

```toml
# game.toml
[fonts]
body = { files = ["fonts/Inter.ttf", "fonts/NotoSansSC.otf"], size = 24 }

# a scene
[greeting]
Transform = { x = 160, y = 90 }
Text = { text = "Hello, 你好" }
Font = { style = "body" }
```

- Each character is drawn from the first file of the style that has it, so a second
  file adds an alphabet the first lacks. One that none has is the first file's sign
  for a missing glyph (often a box).
- The style's `size` is the height of the font's em in pixels, 4 to 200, as in a
  drawing program. `Text.size` multiplies it and stays a whole number: 1 is the style
  as it is, sharp; 2 is the same glyphs drawn twice as large and blended. For large
  sharp letters make a second style at the larger size.
- A style with `field = 8` keeps its glyphs as distance fields reaching 8 pixels from
  their edges (1 to 16) in place of coverage. Its letters are sharp at any `Text.size`,
  `Scale` and zoom, and they take an `Outline = { color = 0x000000, width = 3 }` (the
  edge moved out, drawn under the letters) and a soft `Shadow` (`blur`; with
  `x = 0, y = 0` a glow): shadow, then outline, then letters, each the whole text. A
  width or half a blur past the field's reach, divided by `Text.size`, stops there. In
  any other style, and in the built-in font, an `Outline` draws nothing and a shadow
  is sharp. Such a text is the same picture on every device to within a level at its
  edges, not to the bit; its place and its measure are exact.
- A style sets how its letters are set: `slant = 0.2` leans each letter's top right by
  that part of its height (an italic drawn from the font's own outlines, -1 to 1),
  `spacing = 0.3` adds that many ems between two letters (-0.5 to 2), and `line = 1.5`
  sets the baselines that many times the font's distance apart (0.5 to 4).
- A text in one of the game's styles reads markup. `<color=ffcc00>` (eight digits: the
  last two the alpha) colours the letters after it, `<size=1.5>` makes them that many
  times the text's size (up to 16; sharp in a style with a `field`, blended in any
  other), `<style=bold>` writes them in another of the game's styles (its own glyphs,
  slant and pixels), and `</>` ends the last of these. `<icon=coin.png>` puts a picture
  on the line, as high as the letters reach above the baseline and standing on it, in
  its own colours; `<icon=items.atlas.toml:coin>` is a frame of an atlas. An icon's
  picture is loaded when a scene's text names it or `images` lists it; one not loaded
  draws nothing. A larger run makes its line taller. A shadow and an outline are of the
  whole text, in their own colours, without its icons. `<>` draws nothing, so
  `<<>color=…>` writes a mark's text as letters; any other `<` is a letter, as is a
  mark in the built-in font. Measuring and `Wrap` count what is drawn, never the marks.
- Letters have their own widths and pairs like `AV` close up (kerning). Lines are the
  font's own distance apart. `align`, `color`, `layer`, `Shadow`, `Opacity` and `Scale`
  work as for the built-in font, and each glyph stands on whole pixels.
- Not here: joining letters (Arabic, Devanagari), right-to-left
  lines, emoji in colour, and marks that combine with the letter before them.
- A glyph is drawn once, the first time a text shows it, and kept: a page of 512 by
  512 pixels holds a few hundred letters at 24 pixels, and more pages are made as
  needed (1 MB each). A game that shows thousands of different large characters
  uses memory for each.
- Fonts are the game's own files and ship with it. Never let a player or a server
  supply one: the reader (stb_truetype) trusts what a font file says about itself.
- A game with no `[fonts]` is exported without any of this.

# Meshes

In 3D (`space = "3d"`), the frame graph draws lit, depth-tested meshes, then layers over
them. Without `[render]`, these passes are `meshes` then `layers`, preceded by `sky`
when a scene entity has `Sky`.

- `Mesh = { file = "racers/halo.glb", tint = 0xffffff }` draws the named `.glb` or
  `.gltf` scene's meshes (a script's: page `render`; a `.shape.toml`: page `shapes`), cooked at load (`E0436`: unreadable;
  `E0537`: a damaged meshopt view), placed by the entity's
  and parents' `Transform`. Its pictures are PNG, JPEG or KTX2, inside it or beside it
  (`E0534`: a JPEG that cannot be read; `E0538`: a KTX2). Corner colour is `COLOR_0` times material base colour and
  base colour picture times entity and ancestor `Tint`, as in 2D. Write `Tint`;
  legacy `Mesh.tint` still multiplies it.
  Linear lighting uses metal, roughness, normal, occlusion and glow pictures and factors;
  occlusion may share the metal/roughness picture or have its own. Normals follow
  an uneven scale, also under joints. An odd number of scales below 0 draws the thing's
  mirror image (`sz = -1`), lit as one. All pictures use the
  base colour picture's `KHR_texture_transform`. Masked materials omit pixels below
  their cutoff; blended ones use alpha, drawn after opaque things, farthest position
  first. A thing's faces are unsorted; intersecting see-through things draw in
  position order, not intersection order. All faces draw; double-sided materials
  light backs like fronts. Under a `Sky`, metal reflects only its zenith,
  horizon and ground, in the metal's colour, blurred by roughness: no sun or surroundings,
  no reflection without Sky. Unread, each said by `frost check` (W0460) with what it
  looks like: a third uv set, second colours, lines, other extensions.
  `frost run --shot F.png --beside REF.png` writes the frame beside a reference picture.
  `Mesh.far` is the draw distance from the eye in metres (0: the project's `[lods] far`):
  a brazier's fire can outlive nearby crates. The thing, its shadow and what it holds
  fade out there in a quarter of a second; the world is unchanged.
  Override the model's look by setting `Mesh.roughness` and `Mesh.metallic` (0 to 1;
  below 0, the default, uses the model's) and `Mesh.blend` (`"blend"`, `"add"`,
  `"premultiplied"`, `"opaque"` or `""`: see See-through meshes, page `render`), like any value. `Mesh.u` and `Mesh.v`
  are added to each corner's uv before its pictures are read: one model shows any cell of
  a face sheet, `set(e, "Mesh", "u", 0.5)` (C#: `World.Set`) moves it to the next, and things
  in different cells still draw together. `Opacity` fades 3D as in 2D
  (see Opacity). Exports carry and draw cooked models (`NAME.vmsh`).
  `Tints = { list = "wax_seal = 0xff3020, #2 = 0x2050ff" }` beside `Mesh` multiplies
  named material parts by colours over `tint` and `Tint`, leaving others unchanged.
  Name materials as in the file (bare or double-quoted), or by zero-based `#` index.
  Colours are `0xRRGGBB`; use `Opacity` for alpha. Invalid tints or unknown materials raise
  `E0483`. Update with `set(e, "Tints", "list", "...")` (C#: `World.Set`). Differently
  tinted things still draw together.
  Model pictures over 2048 on a side are halved until they fit on the web (`W0455` names
  them): the same checksums, other pictures. `frost test` compares shots natively alone.
- **See-through meshes.** Blended model materials or `Mesh.blend` make a mesh see-through.
  Coverage is the alpha its material's `fragment` returns (see Materials). `color.a`
  holds corner-colour alpha times picture alpha: return it unchanged, or vary it for
  angle-dependent glass. Opaque meshes ignore this alpha.
  `Mesh.blend` says how (the table under this). Into a 16-bit float target shown through
  `aces`, added light adds up above white before the tone curve, in a browser too (WebGPU
  and WebGL 2, which blends into such a target wherever it can draw into one).
  A see-through thing is tested against depth and writes none: what is whole and
  nearer hides it, and two that cross are each seen through the other.
  `Mesh.depth = "write"` has it write depth as a whole thing does. One blended over what
  is behind it is drawn far side first, then near side (by which way its faces wind), so
  a closed one is not seen inside out. A thing faded by `Opacity` alone writes depth.

  | `Mesh.blend` | The thing is |
  | --- | --- |
  | `""` | as its model's material says |
  | `"opaque"` | whole |
  | `"blend"` | over what is behind it by its alpha |
  | `"premultiplied"` | the same, its colour taken as already times its alpha (alpha 0 adds) |
  | `"add"` | added, as a 2D thing's `Blend` adds: its light times its alpha, and what is behind it stays whole (a beam, a flame). It fades into haze, casts no shadow and leaves no ambient occlusion |
- **Meshes a script builds.** `mesh.make(name, parts)` keeps a mesh in the world as
  `name`, which a `Mesh.file` names in place of a model file (any name not ending in
  `.glb` or `.gltf` that is no shape). It is game state: a snapshot, a seek, a rollback and the
  checksum hold it as they hold `state`. Build it in
  `on_scene` or a step. Drawn white and rough, by its corners'
  colours, `Tint` and `Mesh.material` (its `uv` is the mesh's uvs), lit on both sides;
  normals left out are made from its triangles, smooth where corners are shared.
  `mesh.rewrite` writes new places into its buffers on the device: a rope or a ribbon
  rewritten every step makes no new buffer. `Collider = { shape = "mesh" }` or `"hull"`
  beside it collides with it as with a model's (page `physics`), made again when it is
  written. At most 65,536 corners and 131,072 triangles a mesh, 256 meshes; a `Mesh`
  naming one no script built is E0438. C#: `Mesh.Make` and `Mesh.Rewrite`, corners
  counted from 0, done when the step returns.
- **Shapes.** `Mesh = { file = "box" }` draws a built-in `"box"`, `"sphere"`, `"plane"`,
  `"capsule"` or `"cylinder"`. Each is centred, one metre across, sized by its thing's scale
  like a `Collider` of 1: a box is 1 each way; a plane lies flat facing up; spheres and
  upright cylinders are 1 high; capsules are 2 high, matching
  `Collider = { shape = "capsule", w = 1, h = 2 }`. White and rough, coloured by `tint`.
  They need no file: every player makes them.
  `assets.cooked {path = "box"}` reads their parts.
- `Emission = { color = 0xffffff, strength = 0 }` beside `Mesh` adds linear colour times
  strength, independent of lighting, plus every ancestor's emission (`Parent`). Flash all
  parts from the root: `set(e, "Emission", "strength", 2)`, then back to 0.
  Above 1, colour saturates. A blooming `[render]` graph (`bright`, default threshold 0.6,
  then `blur` and `add`) spreads a halo. Default 0 adds nothing; 2D ignores `Emission`.
  As with `Opacity`, declare `Emission = {}` in the scene or when spawning.
- **Outlines.** `Outline = { color = 0x000000, width = 2 }` beside `Mesh`, or on a thing it
  is under (the nearest wins), draws a line round it in `color`, `width` units of the
  frame wide (`[window] size`: a pixel at the frame's own size) however near, so the same
  share of a picture of any size, on any screen and at any `[render] scale`: its back
  faces drawn again, pushed out along normals the cook
  smooths (a script's mesh too), so hard edges keep the line whole and even, and a part
  before another is lined there too. The line runs along where a thing meets the floor;
  what stands before it hides it. Poses, instances and a material's `vertex` move it; haze
  and fog fade it. See-through, faded, masked parts and grounds have none. Change it as
  any value: `set(e, "Outline", "width", 0)` hides it. A game whose scenes or scripts name
  `Outline` also draws how far ahead every surface is (shared with `ao`): 0.2 ms of the card's
  time a frame for eight outlined things and a walker (960 by 540, M4 Max). A game with none pays nothing.
- **The lens.** `Camera = { focus = 3, blur = 0.01 }` in 3D keeps what is `focus` metres ahead
  sharp and spreads what is nearer or farther into discs. `blur` is how wide the disc of
  something very far is, as a share of the picture's height, so a picture of any size looks
  the same: 0.01 behind a face, 0.03 for a toy town, held to 0.06. What is half as far as the
  focus is as blurred as the very far, what is nearer more.
  `focus_on = "hero"` focuses on the thing of that name, where it is drawn, and `focus` is not
  read: `set(camera, "Camera", "focus_on", "door")` changes the subject in one frame, writing
  `focus` over many steps pulls it. With `blur = 0` (the default), or nothing in focus
  (`W0468`), all is sharp. Hair and whiskers in focus keep their edge. See-through things and
  specks are as blurred as what is behind them. It runs before `taa` and a game's own passes;
  the editor's eye and a film's own cameras have none. 0.4 ms of the card's time at 1920x1080
  (M4 Max), and the distances (shared with `ao`, `taa` and `Outline`). A game whose scenes and
  scripts give no `blur` pays nothing.
- `Camera = { zoom = 1, fov = 60, near = 0.1, far = 0, focus = 0, focus_on = "", blur = 0 }` is
  the eye: it looks along its turn's -z, `fov` degrees from the frame's bottom to its top, from
  `near` to `far` (0: no far end). `focus` and `blur`: its lens (page `render`).
  The lowest entity with a Camera and a Transform sees; one `For` the player shown, first.
- `ViewModel = { fov = 55 }` on a held rig's root: drawn over the world at its own `fov`,
  never cut by walls; casts no shadow; no fog or AO. One to a player: with several, each
  has the `For` of its own (`E0449`).
- `Light = { kind = "point", color = 0xffffff, energy = 1, range = 10, inner = 20, outer = 30, fog = 0 }`:
  `"ambient"` everywhere, `"sun"` along local -z, `"point"` from its place fading to
  nothing at `range`, `"spot"` likewise in a cone along local -z: whole within `inner`
  degrees, fading to nothing at `outer`. Each frame lights the points/spots that give
  the view the most light, up to 144 (`[render] lights`; brightness, nearness to the eye
  for the range); off ones and ones reaching nothing in view take no place; ties go to
  the lower entity; the 16 strongest alone cast shadows. With more, the last fade out.
  `fog = 1` has a point or spot light the fog round it (`Sky.fog`, or `Fog`): a glow round
  a street lamp, a beam under a spot. 1 is what fog that thick sends on; 2 or 3 suits a thin
  mist. It ends at the surface seen and at no other wall: keep an indoor lamp's `range` to its
  room. No cookie is in it. `frame.at` says each lamp's share (`fog_light`), `W0467` a lamp
  with no fog. 40 such spots in view take 0.5 ms, 40 points 0.9 (1920x1080, M4 Max).
  A sun with `shadows = true` first draws a 2048² map of the ball `range` units round
  the point `range` ahead of the Camera, soft over one map pixel at shadow edges.
  `cascades = 2` to `4` (default 1: the one map) splits the same `2 × range` ahead (no further than the Camera's `far`)
  into that many 1024² maps, each reaching three times as far as the one before, steady
  as the Camera moves and turns, so edges do not crawl. A point reads the nearest cascade
  holding it and fades into the next over its outer tenth, and past the last into no
  shadow. An eye with no perspective keeps the one map. A shadowing spot uses a 1024²
  perspective map of its cone to `range`, equally soft. Among the lights drawn,
  the lowest entity spot requesting shadows with `0 < outer < 90` wins.
  Its near plane is range/100; closer casters are clipped.
  Other drawn points and spots with `shadows = true` share one 2048² atlas, the same on
  every device: a point six 512² faces, a spot 1024², two points and a spot at most;
  those giving the view most light first, the rest unshadowed, each fading as it nears
  the best left out. A map is drawn again only where its light or a caster moved.
  `Mesh.cast = false` leaves a thing out of every shadow map (the sun's, a spot's, the
  atlas): drawn, lit and shaded as before, and it still takes shadows (a vault over a road).
  Off by default: no extra pass. A `Sky` controls its sun's shadows.
  The winning spot's `cookie = "art/mask.png"` projects a PNG across its cone (top at
  local +y), multiplying linear RGB and alpha with the picture filter. `""` (default)
  skips sampling; other lights ignore cookies. `frame.at` names the cookie unread.
  A point/spot with `night = true` shines as the Sky's sun goes down: none while a little
  up, all just under the horizon, smoothly. Its `energy` stays as written; only the
  picture follows time. Without Sky it always shines.
- `Sky = { time = 12, turn = 0, shadows = false, reach = 30, haze = 0, haze_far = 0 }`:
  `time` is hours modulo 24 (scripts may add forever), determining sun direction, colour
  and strength, sky colours and ambient light (added to any `"ambient"` Light), without
  a picture. The sun rises along +x at 6, stands 50 degrees up towards -z at 12 and sets
  along -x at 18. `turn` rotates that path about +y in degrees. At night a dim blue moon
  shines from the opposite side. Sky replaces a `"sun"` Light and its shadows.
  `shadows = true` casts its sun/moon's shadows as that light does, `reach` replacing
  `range` and `cascades` (default 1) as the light's: the same maps, moving with time.
  With `haze_far > haze`, meshes and ground fade smoothly into the current horizon
  colour from `haze` units from the eye to fully at `haze_far`. Below the horizon the
  sky becomes horizon colour too, melting the world's edge into it.
  `fog = 0.01, fog_height = 30` adds ground fog to either sky: `fog` thick per unit at
  y = 0, thinning by e each `fog_height` units up, met only past `haze` from the eye, so
  low ground and far valleys fill with the horizon's colour (the physical sky's air) while
  heights and what is near stay clear. Default `fog = 0`: none.
  A `draw = "sky"` pass draws horizon, zenith, ground and sun disc over its whole target,
  before meshes. Games whose scripts alone make Sky, or with their own `[render]`,
  name that pass: `{ name = "sky", draw = "sky" }`. A scene's Sky with explicit passes
  but no sky pass is `W0458` (check and load): lit, unseen.
  The lowest entity's Sky wins. A script moves it: `set(find("sky"), "Sky", "time", 18)`.
  **Physical sky (base tier, all backends):** opt in with
  `Sky = { model = "physical", look = "desert", time = 17.75 }`.
  A nonempty `look` or `picture` opts in too; with all three empty the sky is the plain one.
  Presets are `clear` (default), `desert`,
  `alpine`, `overcast`, `storm`; e.g. `Sky = { look = "alpine", time = 9 }`.
  The atmosphere, twilight, sun, phased moon, stars and two cloud sheets are worked out by
  portable CPU maths. `frame.at` names sky light,
  moonlight, cloud transmission and aerial perspective. Low cumulus is a 600-metre slab
  for ground views (not for flying through); cirrus a thin sheet; the ground is shaded by
  the cloud above it. Wind and twinkle follow the saved step. The sun stays HDR for bloom.

  More fields (each with `model = "physical"` or a `look`):

  | Field | Meaning and one-line example |
  | --- | --- |
  | `turbidity` | Aerosol multiplier, 1..10; `turbidity = 5` for dust. |
  | `albedo` | Ground reflectance, 0..0.95; `albedo = 0.4` for pale sand. What lights things from below under an overcast sky. |
  | `tint` | sRGB tint of atmosphere/clouds; `tint = 0xffd8bb`. Default white. |
  | `altitude` | Ground elevation in metres, added to camera y; `altitude = 2000`. Default 0; view altitude clamped 1..50000. |
  | `cloud_coverage` | Low-sheet coverage, 0..2; `cloud_coverage = 0.6`. Over 1 it closes the sun too: at `2` (`overcast`, `storm`) no sun, moon, star or shadow is left and the sky is grey, brightest overhead. With a `picture` it does nothing up to 1 (`W0458`); over 1 it closes sun, moon and shadows and leaves the picture and its light. |
  | `cloud_density` | Low-sheet optical thickness, 0..4; `cloud_density = 1.4`. How dark an overcast day is: `0.5` pale (`overcast`), `1.5` heavy (`storm`). |
  | `cloud_height` | Low sheet above world y=0, metres, 100..20000; `cloud_height = 1800` (default). |
  | `clouds` | Form of the low sheet; `clouds = "soft"`: rims that thin out, bodies lit by the sun with depth, seen from the side too. Default `""`: the slab. |
  | `land_shadow` | `true`: the world's grounds shade the land and all that stands on it past `reach`, softly, as a mountain does its valley at evening; `Sky = { look = "clear", time = 17, shadows = true, land_shadow = true }`. All of them together, each unturned one. Default `false`. |
  | `cirrus_coverage` | High-sheet coverage, 0..1; `cirrus_coverage = 0.3`. |
  | `cirrus_density` | High-sheet optical thickness, 0..4; `cirrus_density = 0.3` (default). |
  | `cirrus_height` | High sheet above world y=0, metres, 100..20000; `cirrus_height = 8000` (default). |
  | `wind_x` | Cloud drift in metres/second along x; `wind_x = 8` (default). |
  | `wind_z` | Cloud drift in metres/second along z; `wind_z = -2` (default +2). |
  | `seed` | Integer stellar/noise seed; `seed = 1` (default). |
  | `moon_phase` | Orbit fraction, 0 new, .25/.75 quarter, .5 full; `moon_phase = 0.5` (default). |
  | `night_light` | How bright the night is: moonlight and the night sky's glow, and the light they give things, 0..4; `night_light = 0.3` lets lamps carry a night scene. Default 1. |
  | `air` | How many times the air before a thing; `air = 8`: a 4 km world's far range fades into the sky's own colour, warmer toward the sun, as a 32 km view does. Default 1. |
  | `picture` | Equirectangular LDR PNG, +x at its middle, y up; `picture = "art/sky.png"`. `turn` rotates it. The sky's light and reflections come from it; clouds and stars are not drawn. The sun still shines at its `time`: `cloud_coverage = 2` closes it, for a painted overcast. Size: `[render.sky]`. |

  `turbidity`, `albedo`, both coverages and `cloud_density` default to -1 (preset);
  nonnegative overrides clamp to the ranges above. Clear defaults: 2, .2, .35, .25, 1
  respectively. Shadows follow the sun (moonlight casts none). RGB aerial transmission
  replaces flat haze before sRGB encoding. `haze_far`: sampled distance (default 100000 metres); `haze`:
  un-fogged distance before it.
  Sun moves over 0.3 degrees, 20-metre altitude-band crossings or atmosphere edits rebuild
  in slices (`sky.slice`), one a step, fading over 30 steps. Captures settle exactly.

- `Fog = { color = 0x000000, density = 0 }`: without Sky, the lowest entity's Fog fades
  lit meshes and ground towards its sRGB colour by `1 - exp(-(density * distance)^2)`,
  distance from the eye in world units. 0 is none; try `0.058`. A Sky's own `fog` stands
  in its place. The background stays as it is: set it to the fog's colour if wanted. Lamps
  light it with `Light.fog`.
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
- `Fur = { length = 0.02, comb = "art/cat.comb.png", wet = 0.0 }` beside a `Mesh` grows
  hair on its model, thousands of fine strands rooted on its skin, bent by its joints as a
  `Pose` plays, blown by the `Wind`, coloured by the model's own picture under each root.
  `length` is the longest hair (metres); `density` (1) how many of a coat's tufts, `thick`
  (1) how thick a hair, `lie` (0.6) how flat (0 stands, 1 lies), `curl` (0.1) and `clump`
  (0.4) how much it winds and gathers in locks. `wet` (0 to 1) lays it flat in dark, shining
  points, clear drops at the tips of a few long hairs round its edge, and darkens the skin
  too: a script writes it as rain falls (`set(cat, "Fur", "wet", 0.6)`).
  With no `comb` hair lies away from the nose (the farthest corner toward +z) and a little
  down, its length times the corner colour's alpha (a `.shape.toml` part's `fur`, 0 to 1).
  A `comb` picture says it over the model's uv: red and green the way along u and up v (128
  none), blue how long (of `length`), alpha how thick, 0 none (eyes, a nose): 256 to 512 pixels
  across hold all a coat reads of one, a sixteenth of the memory of 2048. It grows then
  only on parts painted with a picture, and shortens by itself toward bare skin. Lit as a
  mesh is, and by light from behind; its body casts the shadow, and a flat mirror shows the
  body. A coat is grown over some frames as it is first seen; an export grows those its
  recorded run (`replay`) shows ahead, so have every furred thing in it. Fewer, wider tufts as it is smaller on the screen, none where hair is under two
  pixels. Drawing alone: no checksum moves. 3D games only. What reads how far ahead a pixel
  is (`ao`, `taa`) sees a coat whose hair is over 50 pixels long (10 with `blur`), else its
  body; where two animals' hair overlaps it sees the one drawn last, which may be the farther.
  Fur is seen through glass, plastic or water as it is beside it: a see-through thing round a
  coat (a visor, a bubble) is drawn in two pieces, behind the hair and before it. It is cut
  for one coat, the largest in the picture; a `Scatter`'s places and what writes depth are not cut.
  With no graphics card: where each hair stands at a step (`frame.in` with `hairs: true`), and how
  many tufts each thing draws, which is what a coat costs by (`profile.summary`'s `fur`).
- `Swing = { joints = "ear.l, ear.r, tail", stiff = 3 }` beside a skinned `Mesh` lets what
  hangs from those joints swing by itself: hair, ears, a tail, a cape, a gown. It lags behind
  the clips' pose, swings past and settles, blows in the `Wind`, and never enters what `hold`
  names nor the ground. Drawing alone: no checksum, `bone` or `Parent.joint` has it. Another
  on the same model stands on a thing of its own, with `of`. 3D games only.
- Fur, and hair, ears, tails and capes that swing: the page `hair`.
- The 2D layers are drawn over the meshes as in a 2D game: seen from the Camera's `x`
  and `y` with its `zoom`; a `Screen` thing stays where the frame puts it. `zoom` never
  touches the meshes: move the Camera or change `fov`.
- **Materials.** `Mesh = { ..., material = "road" }` draws with a material that
  `[render.materials]` declares: `road = { vertex = "road.wgsl", fragment = "sea.wgsl" }`,
  any of `vertex`, `fragment` and `light`, each file one WGSL function. `fn vertex(world: vec3<f32>, p:
  array<vec4<f32>, 2>) -> vec3<f32>` moves a point already placed in the world; `fn
  fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p:
  array<vec4<f32>, 2>) -> vec4<f32>` is a surface's colour before it is lit. `p` is
  `Material = { of = "road", p0..p7 }` on one thing, which a script writes (`p8..p15`:
  `more()`); a Mesh's own `p0..p3` are `thing` (a `vec4<f32>`). `clock()` is the step's
  seconds, so a replay draws the same. A click finds a thing where it is, not where a
  material draws it. At most 8. `E0437`: an undeclared material, or two things giving
  one its numbers. `W0470`: one asks for what WebGL2 has not (`countOneBits`, `textureGather`, `ldexp`); what a
  browser refuses is drawn plain, or left out if an effect, and named on the page's console.
- **A material on a part.** `leaves = { light = "leaves.wgsl", on = ["Leaf"] }` draws every
  part whose own material has that name in its model's file (`frost cook MODEL.glb` lists
  them), of a `Mesh` or a `Scatter`, wherever that names no `material`: the stone stays stone.
  One material a name; `W0472`: no model has it. A model whose parts differ so
  has no far pictures unless its kind asks.
- **A material's own pictures.** `pictures = ["art/water.png"]` (at most 2) gives it
  `picture_0`, `picture_1` and a repeating `picture_sampler`; read them at the top of
  `fragment` or `light`. `uv2`: a model's `TEXCOORD_1`, else its first uvs.
- **What a material reads and writes.** Beside `thing`, `uv2` and `clock()`: `origin`, where
  the drawn thing stands, and `chance(at)`, four numbers from 0 to 1 that belong to a place
  (a sixteenth of a unit a cell), the same on every device: `chance(origin)` gives each tree
  its own hue, size and timing. `wind_at(world.xz, clock())` is the `Wind` there, units a
  second over x and z. In `vertex`: `corner_uv` and `corner_color` (the model's colour times
  the tint, sRGB), so a banner hangs from where `corner_uv.y` is 0, its shadow with it. In
  `fragment`: `corner_color`, `face_normal` (before the normal picture), and the part's own
  pictures at any uv, read at its top: `textureSample(base_picture, paint_sampler, at)`,
  `normal_picture` (`normal_sampler`), `surface_picture`, `glow_picture`,
  `occlusion_picture` (with a material's own 2 that is 7,
  and no slot of WebGL2's 16 is left). `fragment` may write what the
  light reads: `lit_normal` (one long), `lit_rough`, `lit_metal`. `behind(world)` is how
  far behind a see-through surface the whole one at its pixel is (a water's depth, its foam
  at the shore; 1000000 for none). `linear(c)` decodes sRGB. In `light`, `reflected(n, seen,
  towards, radiance, base, metal, rough)` is the engine's own, to add to (light through a leaf).
- **Materials that light themselves.** `toon = { light = "toon.wgsl" }` gives `fn light(n:
  vec3<f32>, seen: vec3<f32>, towards: vec3<f32>, radiance: vec3<f32>, reach: f32, base:
  vec3<f32>, p: array<vec4<f32>, 2>) -> vec3<f32>`: what one light gives the surface, in
  place of the engine's own. It is called for the sun, for each light near and for the
  moon, so a material writes no loop. `n` is the normal, `seen` and `towards` point to the
  eye and to the light, `radiance` is the light as it arrives with nothing in its way (its
  colour, its fade with distance, a spot's cone and cookie), `reach` how much of it gets
  past what casts shadows (0 to 1; 1 where nothing does), and `base` the surface's colour
  (`fragment`'s, when it has one); all in linear light. A cel look bands the two together,
  so a cast shadow ends as the band on a ball does: `return base * radiance * mix(p[0].x,
  1.0, smoothstep(0.32, 0.38, max(dot(n, towards), 0.0) * reach));`. Cut a band with
  `smoothstep` a few hundredths wide, never `step`, which turns a card's own rounding into a
  whole band. The light that is everywhere (`ambient`, the sky's), a thing's `Emission`, haze,
  fog and an `Outline` stay the engine's; `roughness` and `metallic` are not this
  function's to read, a Mesh's own `p0..p3` are, as `thing`. What it returns is added as
  it is, below 0 too: a shadow may take away what `fragment` lit. `frame.at` names such a pixel's light function as unread and gives
  no colour it did not work out.
- Two surfaces at one depth (a pillar standing exactly on a floor, along its foot) are a tie
  that each graphics backend may break its own way, so a picture can differ there by a pixel. Sink a thing a little
  into what it stands on (a hundredth of a unit) to have one picture everywhere.
- With `[render] msaa = 4`, a pixel on a smoothed edge may be one level (of 255) off in WebGL2,
  which averages the four samples itself. Nothing else differs.
- On Apple's cards a masked part (`alphaMode` `MASK`) may differ in a few pixels from one
  drawing to the next; with `msaa = 4` it does not.
- **Masked leaves.** A masked material's picture is averaged into its smaller levels, so
  what is cut out thins with distance, and a picture beside a `.gltf` has one level alone:
  far leaves sparkle and go sparse. A glTF material with `"alphaMode": "MASK"` and
  `"extras": {"coverage": true}` has its base colour picture's levels made to keep the
  share of the picture its `alphaCutoff` lets through (each level's alpha scaled, whole
  numbers, the same on every machine; inside the model or beside it), so a far crown is
  as full as a near one. For a crown lit as one shape and not card by card, a material
  bends `lit_normal` toward the way out of its middle and lets the sun through.
- A model only a script names goes in the project's `models` (`E0438`: a Mesh names one
  not loaded; `frost check` says `E0439` of a script naming one).

# Cost

The whole world goes to the device as one batch: quads that follow each other in
drawing order and share a picture, or have none, are one draw call. The frames of one
atlas are one picture; other pictures interleaved on one layer cost a call each.
