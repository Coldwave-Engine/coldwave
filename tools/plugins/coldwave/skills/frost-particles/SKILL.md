---
name: frost-particles
description: Use when emitting particles such as sparks, smoke, fire or trails, from a preset or a script, leaving a ribbon behind a blade or a bolt, or laying a mark on the ground.
---

# particles

Use when emitting particles such as sparks, smoke, fire or trails, from a preset or a script, leaving a ribbon behind a blade or a bolt, or laying a mark on the ground.

| In a script | Does |
| --- | --- |
| `emit(entity, n)` | Emits n specks with the entity's `Emitter` look; returns one `Burst`. `E0560`: over 16384 alive at once; `E0561`: no `Emitter`; `E0562`: n is not a whole number from 1; `E0563`: a shape or curve it cannot read |

| Component | Field | Type | Default | Meaning |
| --- | --- | --- | --- | --- |
| `Emitter` | `fired` | whole number | 0 | Engine-written total specks emitted, used to number them. Game state, in the checksum |
| `Emitter` | `seed` | whole number | 0 | Picks speck directions and speeds: equal seeds emit equal patterns |
| `Emitter` | `life` | number | 1 | Seconds a speck lives |
| `Emitter` | `speed` | number | 3 | Initial speck speed, units a second: between half and all of this value |
| `Emitter` | `spread` | number | 30 | Maximum degrees from the thing's up at emission: either side in 2D, all around in 3D. 180: every way |
| `Emitter` | `gravity` | number | 0 | Units a second squared a speck falls by along y: below 0 falls |
| `Emitter` | `size` | number | 0.2 | Initial speck width and height, in units |
| `Emitter` | `size_end` | number | 0 | Its size at the end of its life, grown or shrunk evenly to it |
| `Emitter` | `add` | number | 1 | How much a speck adds its light to what is behind it rather than covers it, 0 to 1 |
| `Emitter` | `fade` | number | 0 | How much of a speck is faded out by the end of its life, 0 to 1: 1 for a puff of smoke that thins away |
| `Emitter` | `soft` | number | 0 | 3D: 0 a square; above 0 round, its rim faded over that part of the way in: 1 for soft smoke |
| `Emitter` | `color` | whole number | `0xffd080` | Its colour as it leaves |
| `Emitter` | `color_end` | whole number | `0x000000` | Final colour: black fades an added speck out |
| `Emitter` | `layer` | whole number | 0 | 2D speck draw layer |
| `Emitter` | `model` | text | `""` | 3D: a model each speck is drawn as, in place of the square: its +z faces the eye, its picture is read, unlit |
| `Emitter` | `rate` | number | 0 | Specks it lets go by itself a second, a burst each step: no script. Past the most alive at once, fewer |
| `Emitter` | `owed` | number | 0 | Engine-written part of a speck `rate` has not yet let go. Game state, in the checksum |
| `Emitter` | `shape` | text | `""` | Where specks set off: `"point"` (empty) its place; `"circle"` in a disc `w` across and `"ring"` on its rim, going out from the middle within `spread`; `"box"` in `w` by `h`; `"line"` along `w`. In 3D flat about its up. `E0563`: another word |
| `Emitter` | `w` | number | 0 | The shape's width or diameter |
| `Emitter` | `h` | number | 0 | A box's height (depth in 3D) |
| `Emitter` | `drag` | number | 0 | How much of its speed a speck loses a second, smoothly: 4 stops a spark in about a second |
| `Emitter` | `radial` | number | 0 | Units a second squared out from the emitter's place, along where it set off (or the way it went): below 0 pulls in, and on through |
| `Emitter` | `vortex` | number | 0 | Degrees a second a speck's path turns about the emitter's place, anticlockwise (about its up in 3D): below 0 clockwise |
| `Emitter` | `turn` | number | 0 | A speck starts turned 0 to this many degrees (in 3D about the eye's line) |
| `Emitter` | `spin` | number | 0 | Degrees a second it turns, half to all of this, either way |
| `Emitter` | `trail` | number | 0 | Seconds of where it was drawn behind it, a ribbon thinning and fading to its tail (in 3D facing the eye). 0: none |
| `Emitter` | `depth_fade` | number | 0 | 3D: units before the surface behind a speck over which it fades out, so smoke meets a floor or wall with no hard line. Above 0 the game draws how far ahead each surface is. 0: none |
| `Emitter` | `glow` | number | 1 | 3D: its light times this; above 1 it glows in an HDR graph's bloom |
| `Emitter` | `lit` | number | 0 | 3D: how much it shows the light that reaches it in place of its own, 0 to 1: 1 for rain, snow, dust or smoke, bright in a lamp's light and dark out of it. From the sky, the sun and the view's 16 strongest lamps, with no shadows. 4,700 raindrops under six lamps: 0.3 ms of the card or less at 1920x1080 (M4 Max) |
| `Emitter` | `core` | number | 0 | 3D: how much its effect sheet's hot core (green) whitens it |
| `Emitter` | `shade` | number | 0 | 3D: how dark its sheet's halo (alpha) lies under it, 0 to 1, so a pale shape reads on pale ground |
| `Emitter` | `erode` | number | 0 | 3D: how much of it its sheet's dissolve map (blue) has eaten at its start, 0 to 1 |
| `Emitter` | `erode_end` | number | 0 | 3D: and at its end. Any of `core`, `shade`, `erode` set reads `image` as an effect sheet (red its shape) |
| `Emitter` | `face` | text | `""` | 3D: `"eye"` (empty) faces the camera; `"velocity"` runs along its flight; `"ground"` lies on the surface under it, its `turn` about up. `E0563`: another word |
| `Emitter` | `stretch` | number | 0 | With `face = "velocity"`: seconds of its flight it spans, tail to head |
| `Emitter` | `preset` | text | `""` | Starts it as an engine effect: `fire`, `embers`, `sparks`, `impact`, `scorch`, `dissolve`; what is written beside it changes it. `E0109`: another |
| `Emitter` | `sizes` | text | `""` | Its size over its life, keys spread evenly from start to end, straight between: `"2 6 0"`. Empty: `size` to `size_end`. At most 32 keys (`E0563`) |
| `Emitter` | `colors` | text | `""` | Its colour over its life, the same way: `"0xffffff 0xff8000 0x200000"`. Empty: `color` to `color_end` |
| `Emitter` | `alphas` | text | `""` | How much of it is left over its life, 0 to 1: `"0 1 0"` fades in and out. Empty: by `fade` |
| `Emitter` | `speeds` | text | `""` | Its launch speed over its life, as a share: `"1 0"` slows to a stop. Gravity and `radial` are not scaled |
| `Emitter` | `image` | text | `""` | A picture, or an atlas, each speck is drawn as, `size` wide, tinted by its colour (`0xffffff` leaves it). In 3D the speck square painted with it, unlit; `model` comes first. `"effects"`: the engine's effect sheet, frames `disc`, `flame`, `spark`, `streak`, `ring`, `crack`, `puff`, `burst` |
| `Emitter` | `frame` | text | `""` | The frame of the atlas `image` it shows |
| `Emitter` | `clip` | text | `""` | A clip of the project's `[clips]` each speck plays from its start, at the clip's `fps`, round again or held on its last |
| `Emitter` | `cells_across` | whole number | 1 | A sheet of cells in what a speck shows (its `image`, its frame or clip, or its `model`'s picture, whose uvs cover the top left cell), this many across and `cells_down` down, played once over its life, left to right and then down |
| `Emitter` | `cells_down` | whole number | 1 | The sheet's cells down, beside `cells_across` |
| `Burst` | `first` | whole number | 0 | First speck's number: emitter's `fired` at emission |
| `Burst` | `count` | whole number | 0 | Speck count |
| `Burst` | `seed` | whole number | 0 | The emitter's `seed` |
| `Burst` | `time` | number | 0 | Seconds since emission, engine-written |
| `Ribbon` | `to` | text | `""` | 3D: a `Ribbon` leaves a strip where its thing was. With `to`, between this thing and that one, each anywhere or under a model's joint (`Parent.joint`): a blade's grip and tip. Empty: `width` wide, facing the camera: a bolt's tail |
| `Ribbon` | `on` | true or false | true | Whether it takes where it is each step. Off, what is left fades out; on again starts a strip of its own. A thing put somewhere else is swept to: turn it off for that step |
| `Ribbon` | `life` | number | 0.3 | Seconds a part of it lasts: its length. At most 64 steps are kept |
| `Ribbon` | `width` | number | 0.2 | Its width in units, without `to` |
| `Ribbon` | `taper` | number | 1 | How much narrower its tail is, 0 to 1: toward `to`, or about its middle without one |
| `Ribbon` | `color` | whole number | `0xffffff` | Its colour at the thing |
| `Ribbon` | `color_end` | whole number | `0xffffff` | Its colour at its tail |
| `Ribbon` | `fade` | number | 1 | How much of it is faded out at its tail, 0 to 1 |
| `Ribbon` | `add` | number | 1 | How much it adds its light rather than covers, 0 to 1 |
| `Ribbon` | `glow` | number | 1 | Its light times this: above 1 it blooms in an rgba16f graph, as `Emitter.glow` |
| `Ribbon` | `soft` | number | 0 | How much of its width fades out toward its two edges, 0 to 1 |
| `Ribbon` | `depth_fade` | number | 0 | Units before a surface behind it over which it fades out, as `Emitter.depth_fade` |
| `Ribbon` | `image` | text | `""` | A picture of the project's `images` laid on it: u along its age (0 at the thing, 1 at its tail), v across it. Its alpha shapes it |
| `Ribbon` | `time` | number | 0 | Engine-written: its clock, in seconds. Game state, in the checksum |
| `Ribbon` | `points` | text | `""` | Engine-written: where its edges were at each step kept. Game state, in the checksum |
| `Decal` | `w` | number | 1 | Its length in units, along its thing's own x |
| `Decal` | `h` | number | 1 | Its width in units, along its thing's own z |
| `Decal` | `reach` | number | 0.5 | How far above and below its thing a surface still shows it, in units, to a 16th; it fades out over the last quarter |
| `Decal` | `color` | whole number | `0xffffff` | Its colour, times its picture's |
| `Decal` | `alpha` | number | 1 | How much of it shows, 0 to 1: fade a mark in and out with it |
| `Decal` | `add` | number | 0 | How much it adds its light rather than covers, 0 to 1 |
| `Decal` | `glow` | number | 1 | Its light times this: above 1 it blooms in an rgba16f graph, as `Emitter.glow` |
| `Decal` | `soft` | number | 0 | How much of it fades out toward the box's four edges, 0 to 1 |
| `Decal` | `image` | text | `""` | A picture of the project's `images`, u along `w`; its alpha shapes the mark. `"effects"`: the engine's effect sheet, a glowing shape with a hot core. Empty: the whole box in its colour |
| `Decal` | `frame` | text | `""` | A frame of the picture's atlas, or a shape of the effect sheet: `ring`, `disc`, `crack`, `burst` |
| `Decal` | `repeat` | whole number | 1 | How many times the picture is laid along `w`, 1 to 255: arrows along a path |
| `Decal` | `u` | number | 0 | How far along the picture is moved, in pictures. Game state, in the checksum |
| `Decal` | `scroll` | number | 0 | Pictures a second `u` moves by itself: arrows that run. Negative: the other way |


For runnable call forms, read [call examples](examples.md).
