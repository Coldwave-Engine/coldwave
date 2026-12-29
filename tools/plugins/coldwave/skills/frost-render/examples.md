## Example 1

```toml
# Optional frame graph. Omitted: all layers into `frame` in 2D; sky if present,
# meshes, then layers in 3D. Named `targets`: `format` "rgba8" (default), "rgba16f"
# or "depth"; `size` "frame" (default), "frame/N" (N 2..16), or a pixel side length.
# Each named pass writes `into` a target (default `frame`) and either draws or runs
# an effect on its `read` targets. Draws: "layers", from `from` to `to` inclusive
# (default all); in 3D, "meshes" (lit, tested against its `depth` target) or "sky"
# (the world's Sky over the target; put before meshes). First writes clear; work
# never reaching `frame` is dropped. `render.passes` lists the running graph.
# "outline": a ring round what layers `from` to `to` draw, laid over its target; put it
# before the pass that draws them (a 2D game's High contrast). `ink` is the colour of its
# line (0x14151c). `rim` is the colour round the ink (0xffffff). `widths` is how far the
# ink and the rim reach out, in points at any zoom ([2.5, 4]). A shape fainter than its
# `threshold` (0.55) gets none. A `Pass` gives it `strength` alone, 0 to 1: at 0 it draws
# nothing.
# Effects: "copy"; "resample" (copy to another size, smoothly); "bright", above `threshold` (0.6); "blur"; "add", second target
# added `strength` times (1) to first (float targets keep values above 1); "panini", distance `strength` (0 none),
# bending a wide 3D view to fill, keeping its middle. A `Pass` sets numbers each frame.
# `bright` into rgba16f keeps radiance above a nonnegative threshold, including 1.
# Into rgba8 its threshold must be below 1; it normalizes by (1 - threshold).
# Between rgba8 targets (those read and the one written) bright, blur and add count in whole
# levels (0..255), so the bytes are the same on every GPU and in a browser. `bloom` is such a
# graph. add's strength is then held to -64..64. With a float target they keep
# floats, and add reads between pixels.
# "aces": exposure `strength` (default 1, nonpositive 0), then ACES fitted curve,
# then sRGB. Requesting it enables linear mesh/sky output above 1 into rgba16f,
# including emission, fog and blending. Without it, existing graphs stay unchanged.
# Draw sky/meshes into rgba16f, read that with aces, draw layers afterward (UI/text
# unchanged). WebGL2 needs renderable/filterable/blendable
# half-float support (E0208 otherwise). frame.at names presentation unread.
# `materials` (alone or with passes): `vertex`, `fragment` and/or `light` WGSL
# files for Mesh (see Meshes); in a graph with no meshes, a `fragment` alone for the
# things with a `Material` (see Sprites). One not compiling here or in a browser
# (`a * b ^ c` needs brackets there) is refused at load (E0456). A name a file declares is its
# own, even one of the engine's. `on = ["Leaf"]`: the models' own materials whose parts it
# draws where nothing names it one. `reach` (metres, with a `vertex`): how far the `vertex` moves a
# point at most; a mesh that far out of the picture or a shadow map is then left out of it,
# as every other mesh is. With none, a mesh drawn with a `vertex` is in every one, wherever
# it is (a `Scatter`'s cells go by their models at rest): give it in a large world.
# `bloom = { threshold = 0.85, strength = 1.5 }` (defaults; alone or with materials)
# softens brightness above threshold (0..1), adding it strength times. Generated
# passes `bright`, `soften`, `bloom` accept Pass numbers. All 2D blooms; in 3D,
# sky/meshes bloom, overlay layers do not. Custom passes cannot use this shorthand:
# place bright/blur/add there yourself.
# `ao = { radius = 1, strength = 1 }` (defaults; 3D, alone or with any of the above,
# custom passes included): ambient occlusion. Where surfaces within `radius` metres
# (0..100] close a point in (a corner, a crate on a floor), the ambient light and the
# sky a metal mirrors darken, up to `strength` (0..1). Sun, lamps, shadows, emission
# and layers are untouched. It adds passes `ao_seen`, `ao_occlude` (a Pass sets radius
# and strength) and `ao_soften` before the first meshes pass, with targets `ao`,
# `ao_distance`, `ao_depth`, `ao_rough` (`ao` and `ao_rough` half the frame each way,
# brought back to each pixel by its distance). `ao_seen` fills the meshes' own depth, not
# `ao_depth`, unless `msaa = 4`: what it hides is not lit. Fixed sample pattern: no shimmer, one
# picture every run. Screen-space: what is hidden or off screen shades nothing; see-through and
# masked parts shade nothing. frame.at names it unread.
# `taa = { strength = 1 }` (defaults; 3D, alone or with any of the above, custom passes
# included): temporal anti-aliasing, which stops small lights and lines thinner than a
# pixel flickering as the camera moves. Each frame is drawn a part of a pixel aside
# (eight places), and pass `taa` mixes it into what it kept, found again by each surface's
# own motion (the camera's, a script's, a pose's, a swing's, fur with its skin), held to the
# colours round it, and let go when the camera cuts, for a thing that just came and for what
# one uncovers as it moves on; `strength` (0..1) is how much of it stays (1: a thirty-second new
# where things stand, up to 0.15 where they move). Adds `taa`
# after the first meshes pass (target `taa_steady`, which later passes read in its
# place), `taa_seen` (target `taa_distance`, `taa_depth`) unless `ao` gives the distance,
# and, for meshes drawn into `frame`, `taa_scene` and the copy `taa_shown`, to the
# engine's passes or the game's own alike: a game does not place `taa` by hand (its
# passes cannot draw a `distance`, but read one: see `effects`). What a material's
# `vertex` moves by the clock is followed too; see-through things, specks and rain have no
# motion of their own and are kept shorter. Nothing to declare; at most 4,095 posed parts a
# frame are followed, the rest by the camera alone.
# `ssr = {}` (3D, beside `taa`): screen-space reflections. Each lit surface smoother than
# roughness 0.6 follows its reflection through the picture `taa` kept the frame before,
# tested against that frame's distances, and shows what it hits in place of the sky's
# reflection, softer as it is rougher, fading at the screen's edges and where it misses
# (off screen, behind what nothing shows): there the sky stays. Adds no pass or target. A
# material with pictures of its own traces none, nor a painted ground.
# `baked = { spacing = 1, rays = 256, glows = 256, bounces = 3, from, to, moving = [] }` (3D): light
# bounced round the still meshes (sun, lamps, sky, ambient, glowing materials), baked at
# load into probes `spacing` metres apart (box `from`/`to` [x, y, z], else round the meshes)
# added to the ambient light and the sky's, those times the share a probe sees; `moving`
# names things left out; what stands nearer a lamp than a hundredth of its range, as its
# bulb does, shades none of its light;
# `boxes = [{ from, to, spacing }]` (up to 3) are denser grids where the camera goes.
# `reflections = [{ at, from, to }]` (up to 8) or `"auto"`: reflection probes, each what
# is seen from `at` in every way, baked with the light, in four levels from sharp to rough,
# and read box-projected onto its box `from`/`to` (`at` inside it), the smallest box first,
# fading over its edge; a smooth surface shows them where `ssr` finds nothing (off screen,
# behind) and in place of the sky's reflection without `ssr`. `"auto"`: one a denser box,
# then the grid in cells up to 8 m, larger when that is more than the eight in all.
# `live = { probes = 64, rays = 128 }`: the light kept up as the game plays, `probes`
# traced again a step (1..4096; rays 16..1024) with the lights, sun and sky of the frame
# and the `moving` things where they stand, each half way to what it found, and a
# reflection probe four rows a step: a lamp moved or a door opened changes the room's
# bounced light over a few rounds. On the card where the device has compute (desktop,
# WebGPU), on the processor in WebGL2; never the checksum. `render.reflections` traces
# every reflection probe again at once.
# `visibility = true`: each probe keeps the face it sees each way (an 8 by 8 octahedral
# map), and a point weighs the eight probes round it by whether they can see it, so light
# does not leak through a wall thinner than `spacing`, nor under its foot. 512 bytes a
# probe more; off unless asked.
# Open land (a `Ground` or a `Scatter`, no box written): nothing is baked before play; the light
# is worked out round the eye in four grids, the finest `spacing` apart, each 4 times the last
# (`live` says how much a step); `visibility` and `reflections` want a box.
# Kept in the cook cache by everything it read; `frost export` writes `SCENE.baked`.
# frame.at names its share `baked`, and reflection probes unread. Over 256, 64 and 256
# probes along x, y and z (with `visibility`, about 50 by 50 along x and z): E0484.
# `mirror = { y, materials = ["floor"], size = "frame/2" }` (3D, alone or with
# any of the above): a flat mirror in the plane at height `y`. The parts painted with the
# models' `materials` (by their files' names) that lie in it (within 2 cm) facing up show
# what stands above it, in place of the sky's reflection, by their colour, metal and roughness at the angle seen; softer as they
# are rougher (for near-mirrors, roughness up to about 0.1). Adds pass `mirrored` (the
# meshes from the eye mirrored in the plane, one sample, no ao, no specks; what is under
# the plane cut away) before the first meshes pass, targets `mirror` (`size`) and
# `mirror_depth`. Only the plane facing up. A part drawn with a material with pictures of its
# own shows none. frame.at names it unread. `Pass = { of = "mirrored", on = false }` rests
# it as a script says.
# `effects` (up to 8): `name = { file = "x.wgsl", reads = 1 }` (1 or 2). The file's
# `fn effect(at: vec2<f32>, size: vec2<f32>, threshold: f32, strength: f32) -> vec4<f32>`
# returns colour at pixel centre `at` in target `size` (pixels), in the target's encoding.
# Read helpers: one(px), two(px) (whole pixels, same bytes across backends),
# under_one(at), under_two(at), one_size(), one_soft(uv), two_soft(uv) (between pixels:
# devices may round a level apart), lens(). `read = ["scene", "distance"]` (3D, `distance`
# last, not one of your `targets`): ahead_at(under_two(at)) is how many metres ahead the
# surface at `at` is, a thousand million where there is none: for a mist or a
# scan. Fade over a stretch of metres, never cut hard at one distance: with `taa` it moves by
# part of a pixel each frame. See-through things and specks are not in it. `ao`, `taa` or an
# `Outline` draw it already; without them pass `effect_seen` draws the meshes once
# more (0.3 ms in a field of reeds at 1920x1080, M4 Max). Constants: WHOLE_LEVELS (the targets read
# and written are all rgba8), BRIGHT_FLOAT (the one written is float). No clock: animate via Pass numbers;
# `numbers()` gives its `p0..p7` as two vec4s. `pictures = ["art/lut.png"]` (up to 2):
# its own pictures, read as picture_0, picture_1 (picture_sampler repeats), as a material's;
# textureLoad reads whole texels, the same bytes on every backend. Compilation errors, a
# browser's too, name file/line (E0456).
[render]
# HDR resolves rgba16f before aces, then UI.
# msaa = 4        # default 1; sky/meshes first, resolve before effects/UI. 
# scale = 0.75   # 0.5 to 1; default 1. A 3D game's scene is drawn at that much of the frame each
#                # way and brought to it smoothly; a last pass of layers (interface, text) stays at
#                # the frame's pixels. Targets sized by the frame
#                # follow; picks stay in the frame's units. A script reads and asks it: `frame.scale`
#                # A window past 2560 by 1440 pixels (a page, a desktop player's) draws the scene
#                # with no more, and fewer while the card is behind; `frame.scale` reads what was asked
# shadows = false # no light casts a shadow, whatever its `shadows` says. Left out: true
# cascades = 2    # a sun's map is split into this many cascades at most (1 to 4), whatever
#                 # its light says. Left out: as the light says
# lights = 32     # point and spot lights a frame is lit by at most (1 to 144), the most
#                 # light first; past 16 each pixel adds only those that reach it, and only
#                 # the 16 strongest cast shadows. Left out: 144
# cull = true     # follow glTF sides. Left out: false
# samplers = true # follow glTF filters. Left out: false
# sky = { size = 512 } # texels a side a pictured sky (Sky.picture) is seen at, 64 to 1024 and no
#                      # more than half its width. Left out: 512. Its light is the same
#                      # whatever this is. The sky's float atlas on the device: 1.5 MB with no
#                      # picture, 5.8 MB at 512, 19.9 MB at 1024, and twice that again in memory
#                      # for each sky held.
```

