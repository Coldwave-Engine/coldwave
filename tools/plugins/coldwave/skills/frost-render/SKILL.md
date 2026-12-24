---
name: frost-render
description: Use when configuring bloom, materials, outlines, see-through meshes, frame graphs, effects or quality tiers.
---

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

[Read example 1](examples.md#example-1).

