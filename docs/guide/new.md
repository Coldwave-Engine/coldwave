# What is new in 0.5.5

Five things you can do now that you could not, or not as well. Every change, with what to
write to keep the old behaviour, is in the [changelog](../../CHANGES.md).

## A meadow that grows round the player

You paint where plants should grow, and the engine grows them near the eye as the player
walks. Nobody places a plant. One kind fades into the next with distance, and past the last
one the ground itself has the meadow's colour, so the green does not end at a line.

![A meadow in the engine at a person's height: poppies and grass at the feet, a path, and a green hill far off. Look from the front to the hill: single blades become clumps, then only colour, and no line stands where one ends](../media/render/grown-meadow.webp)

```toml
kinds = [
    { model = "turf.glb", grown = true, density = 1700, by = "sown.png", far = [18, 30], blend = 0.45, sway = 0.6 },
    { model = "poppy.glb", grown = true, density = 90, by = "sown.png", drift = 19, far = [45, 65], sway = 1.2 },
]
```

**What you gain:** open land that is full from the player's feet to the horizon, within a number of
triangles you set (`budget`). The picture is one frame of
[the engine's own test scene](../../fixtures/sward/game.toml). [Ground, in the
reference](../reference/ground.md) has every key.

## Faces, and eyes that look

A face is a clip with a name. Lay a smile over a walk, or a spoken sound over a smile. One
more line gives a character eyes that follow a thing and blink.

```toml
[mia]
Mesh = { file = "art/mia.glb" }
Gaze = { to = "lantern" }

[feeling]
Pose = { clip = "face.smile", fade = 0.25 }
Layer = { of = "mia", additive = true }
```

**What you gain:** characters that feel and look at something, from the shapes your model
already has: a glTF's morph targets, or a VRM file's expressions. [Skeletons, in the
reference](../reference/skeletons.md) says the rest.

## More of your C# is machine code

[Fusion](fusion.md), the engine's own C# compiler, takes more of a game as it is written:

- LINQ over an array, a list or a text: `Where` and `Select` with an answer or a `foreach` at
  the end become one loop, with nothing made on the way.
- Property patterns, such as `foe is { Health: > 0 }`.
- Nearly every call of the engine. Rays, joints, paths and a car's wheels are new. Five calls are
  still missing: [the guide](guides/fusion.md#what-fusion-compiles) names them.

**What you gain:** fewer games kept on .NET by one line. Of the 35 recorded C# games the engine
is tested with, 34 play as Fusion's machine code, each to the result .NET recorded (counted on
24 December 2026, at r765). `frost check` names the line that keeps yours.

## Motion with no jumps

- A clip that starts in the middle of a fade goes on from what was on the screen. It used to
  begin from a pose nobody had seen, so the body jumped.
- On a screen of 120 or 144 pictures a second, faces, eyes and lamps move between two steps as
  smoothly as the things they belong to.
- A model that changes to a coarser one far off does so in a quarter of a second. It no longer
  stands there half drawn, with dotted edges.

**What you gain:** calmer movement, with nothing to write.

## A game that goes on

- A script that names a joint or a thing that is gone no longer stops the game. The part is
  left out until it is there, and the engine's warnings say so.
- `frost reference NAME` answers for every component, field and setting: `frost reference
  Fur.wet`.

## When you upgrade

1. Run `frost test`. A recorded run has a new sum where a clip was set while another was still
   fading, where a 3D slider joint runs along a turned axis, where Luau asks `vector.angle`, or
   where C# gives `CopySign` a not-a-number. Look at the run, and if it is right write it with
   `frost test --write`.
2. If a 3D game of yours has a component called `Gaze`, rename it: the name is the engine's
   now, and `frost check` says so (`E0528`).
3. Look at the kept pictures that differ, and accept them again. Ground, sky, leaves and edges
   can differ by a little.
4. A joint that is missing while the game plays is a warning now, `W0474`, and no longer stops
   the game. Read the warnings that `frost run` and `frost test` print at their end.
5. Read the [changelog](../../CHANGES.md) from your version up.

**How you know it worked.** `frost check` finds nothing, and `frost test` says your game's run
passes.
