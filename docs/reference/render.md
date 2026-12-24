# render

Use when configuring bloom, materials, outlines, see-through meshes, frame graphs, effects or quality tiers.

| In a script | Does |
| --- | --- |
| `frame.fps(fps?)` | The most pictures drawn a second. Given a number, asks for it (1 to 240; 0: as many as the display shows); returns what the game asks now. Steps stay sixty a second. See The display |
| `frame.scale(scale?)` | How large a 3D scene is drawn, of the frame each way. Given a number, asks for it (0.5 to 1); returns what the game asks now. The interface stays at the frame's pixels; a 2D game is drawn as ever |
| `frame.tier(name?)` | The quality tier the game is drawn in, of the project file's `[tiers]`. Given a name, asks for all that tier writes at once (its cap, its scale, what it is drawn with); returns the tier's name, nil while the game is drawn as its file is written. See The display |
| `mesh.make(name, parts)` | In a 3D game, builds the mesh `name`, or makes it again: `parts` is `{ points = { x, y, z, ... }, triangles = { 1, 2, 3, ... } }` (corners counted from 1), with `normals`, `uvs` and `colors` (`0xRRGGBB`), one a corner, if wanted. A `Mesh` whose `file` is `name` draws it. No points: removed. See Meshes a script builds |
| `mesh.rewrite(name, points, normals?)` | New places for the corners of the mesh `name`, as many as it has, and their normals (left out: made from its triangles); its triangles, uvs and colours stay. A rope or a ribbon rewritten every step |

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

| In a script | Does |
| --- | --- |
| `Mesh.blend` | The thing is |
  | --- | --- |
  | `""` | as its model's material says |
  | `"opaque"` | whole |
  | `"blend"` | over what is behind it by its alpha |
  | `"premultiplied"` | the same, its colour taken as already times its alpha (alpha 0 adds) |
  | `"add"` | added, as a 2D thing's `Blend` adds: its light times its alpha, and what is behind it stays whole (a beam, a flame). It fades into haze, casts no shadow and leaves no ambient occlusion |

- **Meshes a script builds.** `mesh.make(name, parts)` keeps a mesh in the world as
  `name`, which a `Mesh.file` names in place of a model file (any name not ending in
  `.glb` or `.gltf` that is no shape). Why the world's: what a step builds is game state,
  so a snapshot, a seek, a rollback and the checksum hold it as they hold `state`, and
  what is drawn and collided with is made from it, never kept apart. Build it in
  `on_scene` or a step. Drawn white and rough, by its corners'
  colours, `Tint` and `Mesh.material` (its `uv` is the mesh's uvs), lit on both sides;
  normals left out are made from its triangles, smooth where corners are shared.
  `mesh.rewrite` writes new places into its buffers on the device: a rope or a ribbon
  rewritten every step makes no new buffer. `Collider = { shape = "mesh" }` or `"hull"`
  beside it collides with it as with a model's (page `physics`), made again when it is
  written. At most 65,536 corners and 131,072 triangles a mesh, 256 meshes; a `Mesh`
  naming one no script built is E0438. C#: `Mesh.Make` and `Mesh.Rewrite`, corners
  counted from 0, done when the step returns.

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
  `Outline` also draws how far ahead every surface is (shared with `ao`): eight outlined
  things and a walker take 0.66 ms of the card's time a frame against 0.44 with no line
  (960 by 540, M4 Max, release build), 0.1 of it that pass. A game with none pays nothing.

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
  `smoothstep` a few hundredths wide, never `step`: graphics cards round differently, and
  a step turns a rounding into a whole band, where a pixel should differ by a level at
  most. The light that is everywhere (`ambient`, the sky's), a thing's `Emission`, haze,
  fog and an `Outline` stay the engine's; `roughness` and `metallic` are not this
  function's to read, a Mesh's own `p0..p3` are, as `thing`. What it returns is added as
  it is, below 0 too: a shadow may take away what `fragment` lit. `frame.at` names such a pixel's light function as unread and gives
  no colour it did not work out.

- Two surfaces at one depth (a pillar standing exactly on a floor, along its foot) are a tie
  that each graphics backend may break its own way: WebGL2 takes depth through GL's -1 to 1
  and rounds it differently, so a picture can differ there by a pixel. Sink a thing a little
  into what it stands on (a hundredth of a unit) to have one picture everywhere.

- With `[render] msaa = 4`, a pixel on a smoothed edge may be one level (of 255) off in
  WebGL2 from the native and WebGPU pictures, which are the same: the browser's GL
  averages the four samples itself and rounds its own way. Nothing else differs.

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
# Between rgba8 targets (those read and the one written) bright, blur and add count in
# whole levels (0..255): whole pixels read, integer sums, fixed weights, one rounding,
# so the bytes are the same natively, in WebGL2 and in WebGPU on every GPU. `bloom` is
# such a graph. add's strength is then held to -64..64. With a float target they keep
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
# own, even one of the engine's. `reach` (metres, with a `vertex`): how far the `vertex` moves a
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
# msaa = 4        # default 1; sky/meshes first, resolve before effects/UI. A smoothed edge's pixel may be one level off in WebGL2 (its own rounding)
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
#                      # more than half its width. Left out: 512. Its light is from 64 a side
#                      # whatever this is. The sky's float atlas on the device: 1.5 MB with no
#                      # picture, 5.8 MB at 512, 19.9 MB at 1024, and twice that again in memory
#                      # for each sky held.
```

