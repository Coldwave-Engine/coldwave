# Planar reflection: the design, and what was built

A flat mirror (ice, a still lake, a polished floor) shows the scene above it. The engine
has no such thing today: a game that wants one puts every thing in its scene twice, the
second mirrored under the floor, which costs every mesh twice, doubles the entities and
is only right for one flat plane. This page says what the engine needs so that a game
writes a few lines instead. What was built is below.

## What was built

A game writes one line, a shorthand like `ao`'s, and names its mirror's materials:

```toml
[render]
mirror = { y = -1.12, materials = ["FloorA", "FloorB"], size = "frame/2" }  # size: the default
```

`Graph::mirrored` (`crates/frost_gfx/src/mirror.rs`) adds the target `mirror` (in the format
of the first meshes pass's target), `mirror_depth` and a pass `mirrored` (`Work::Mirror`)
before the first pass that draws meshes, and every pass that draws meshes reads `mirror`.
It works with the implicit graph and with a game's own passes. `fixtures/mirror` is its game,
and its web test is in `crates/frost_cli/tests/web/space.rs`. A game with no `mirror` gets no
pass, pipeline or target. Its modules have one more constant and a stub that is never
called, and its view group binds the white pixel it already binds for ambient occlusion
as binding 11.

Where it departs from the design below, and why:

- **How a game asks.** Below, a game declares the target, the pass and a material of its own
  WGSL that `reads` the target. A material's `fragment` only says a surface's colour before
  it is lit, so it cannot weigh the mirror by the surface's Fresnel and roughness, and a
  model's own materials (a floor in a glTF file) have no WGSL at all. Instead the engine's
  lit pass reads the mirror for the parts painted with the named model materials
  (`paint.look.w`), adds it as specular weighted by `env_brdf` (the fit the sky's reflection
  uses) at the angle seen, and lets the sky's reflection through only where the mirror drew
  nothing (its alpha). "A material may read a target" in general is not built.
- **Clipping at the plane.** Below, the mirrored pass discards `world.y < h`. A lit module
  with a `discard` in it makes an Apple GPU read a picture's levels differently from frame
  to frame (`const MASK` in `main.wgsl`), and it would be a second module for every lit
  pipeline. Instead the mirrored matrix's near plane is the mirror's plane (an oblique near
  plane, Lengyel 2005, for the engine's reversed depth). The pass's modules are the lit
  pass's own, and its culling planes cut what is under the plane before it is drawn.
- **Faces.** Below, the pass takes pipelines that count faces the other way. Instead the
  mirrored picture is also turned left for right, which turns every triangle back. The
  faces it culls are the eye's, and the floor reads the mirror at `1 - x`.
- **One sample, no ambient occlusion, no specks, no depth prepass.** The pass draws the
  `Lit { mirrored }` pipelines with one sample whatever the frame's `msaa`.
- **Blur.** Rather than a `blur` pass, the floor reads the mirror five times, as far apart
  as its roughness's alpha times 300 of the mirror's pixels (at most 3). That is meant for
  near-mirrors.

## What a game would have written (the first design)

```toml
[render]
targets = { mirror = { size = "frame/2" }, mirror_depth = { format = "depth", size = "frame/2" } }
passes = [
    { name = "mirrored", draw = "meshes", into = "mirror", depth = "mirror_depth", mirror = { y = 0 } },
    { name = "sky",      draw = "sky" },
    { name = "world",    draw = "meshes", depth = "depth" },
    { name = "ui",       draw = "layers" },
]
materials = { ice = { fragment = "ice.wgsl", reads = ["mirror"] } }
```

```wgsl
fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, p: array<vec4<f32>, 2>) -> vec4<f32> {
    let seen = read(0, screen);                 // the first of `reads`, at this pixel
    return vec4<f32>(mix(color.rgb, seen.rgb, p[0].x), color.a);
}
```

## The three pieces

1. **A mirrored meshes pass.** `mirror = { y = h }` on a `draw = "meshes"` pass draws
   the same things from the camera mirrored in the plane `y = h`: the view matrix times
   the reflection `diag(1, -1, 1)` about `h`. A reflection turns every triangle the other
   way, so the pass takes pipelines whose faces are counted the other way round (as a
   mirrored thing's are where sides are culled), and lighting needs nothing: the world, its lights
   and its shadow map are the same. What is under the plane must not be drawn into the
   mirror, or the floor's own underside and anything below it shows in the reflection:
   the fragment stage discards `world.y < h` in that pass (one comparison on a number the
   view's uniforms carry; no device clip plane, which the browser's backend does not
   have). The pass skips the things whose material reads the pass's own target.
   Only the plane `y = h` is offered at first. A plane at any angle is the same matrix
   with a normal and is left for when a game needs it.

2. **A material may read a target.** Today only an effect may read a target (the graph
   refuses it otherwise, `only an effect`), and a material's `fragment` is given no screen
   position. `reads = ["mirror"]` on a material adds a bind group with those targets (two
   at most) and their sampler to that material's pipelines only, a `screen` value (the
   pixel's place, 0 to 1, from the fragment's position and the size of what is drawn
   into, which the view's uniforms would carry) and `read(n, at)`. The graph orders the passes so that a
   target a material reads is finished before the pass that draws the material, and
   refuses a pass that both draws into and reads the same target, as it does for effects.
   Every material without `reads` keeps the pipelines and the pictures it has.

3. **The same frame, the same picture.** The mirrored pass is drawn from the same world
   and the same step as the main one, so a shot is as repeatable as any other; no game
   state is touched and no checksum moves. The pass costs the meshes a second time at
   the mirror target's size (`frame/2` is a quarter of the pixels) and is culled by the
   mirrored camera's own frustum.

## What it will not do

It is one flat mirror. A rough surface blurs it with a `blur` effect pass between the
mirror and the world (the graph has one); a rippled one moves `screen` by its normal in
its own `fragment`. Reflections of things in curved or tilted surfaces, and reflections
of what is off the screen in a surface that is not flat, are what the sky's reflection
levels are for, and stay that. Screen-space reflection is another design.

## Why it was not built in the first pass

Piece 2 changes the bind group layout of a material's pipelines on both backends (the
native one and the browser's, whose C side cannot be compiled or tested without its
toolchain), and piece 1 adds a view per pass where the frame has one. Each is sound on
its own, and neither is small enough to build and prove with fixtures on both backends
beside the six changes that came first. Half of it (a mirrored pass no material can read)
would be a feature nobody can use.

## Tests it should come with

- A GPU test: a red cube over a mirror plane; the pixel under the cube in the plane is
  red, the pixel beside it is the sky; with the cube below the plane nothing is reflected.
- A graph test: a material that reads a target no pass draws into is refused by name; a
  pass that draws into what its own material reads is refused.
- A fixture with a recorded run and a shot: a ball rolling over ice, its reflection
  under it, at `frame/2` and blurred, checksum unchanged with the mirror pass taken out.
