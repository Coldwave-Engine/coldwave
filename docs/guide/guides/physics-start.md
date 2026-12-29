# Physics

This page gets the things in your game to stand, fall, push, walk and notice each other. In
2D the physics is [Box2D](https://box2d.org), in 3D [Jolt](https://jrouwe.github.io/JoltPhysics/),
both built into the engine. Every field is in the [physics reference](../../reference/physics.md); the measured
numbers and the recipes are in [Physics in depth](../../physics.md).

::: assumes
A game made with `frost new` ([Your first game](../start/first-game.md)) and
[things and components](../concepts/things.md).
:::

The code is from the walkthroughs' games, [Lanterns](../walk/2d.md) (2D) and
[Tumble](../walk/3d.md) (3D).

## What moves a thing

A thing with a `Transform` and a `Collider` is in the physics. What else it has decides
what moves it:

- **Nothing.** It never moves: the ground, a wall, a ledge.
- **A `Body`.** The physics moves it: it falls, tumbles and pushes.
- **A `Mover`.** Your script moves it, and the physics stops it at what is solid: a
  character.

Each step the physics runs first, then your scripts, so a script reads where things
ended up and what touched.

## A solid level

A `Collider` with no `Body` is solid and never moves. These are Lanterns' ground and
ledges:

::: include examples/lanterns/scene.toml#ground

A collider is a box unless you say otherwise, `w` wide and `h` high, centred on the
thing's `Transform`. A `one_way` ledge is one a character jumps up through and lands on.
A platform that moves is a `Body = { kind = "kinematic" }` whose velocity you set:
nothing pushes it back, and it carries a character standing on it.

## A body that falls and pushes

Give a thing a `Body` and the physics moves it. This is Tumble's ball:

::: include examples/tumble/room.toml#ball

`Body = {}` is a dynamic body: gravity pulls it, and what it hits pushes it. `density`
is how heavy it is for its size. A script makes bodies too, as Tumble builds its tower:

::: include examples/tumble/throw.luau#tower

To throw a body, write its velocity:

::: include examples/tumble/throw.luau#throw

`physics.impulse` pushes a body once and `physics.force` for as long as you call it.
`events("contact_enter")` lists the pairs that began touching this step.

## A character that walks and jumps

A `Mover` is a character. It needs a capsule taller than it is wide, and no `Body`:

::: include examples/lanterns/scene.toml#hero

Each step the script writes the velocity it wants. The engine slides the mover along
walls and floors, lands it on one-way ledges, and writes `grounded` when it stands.
Gravity and the jump are the script's, so they feel exactly as you tune them:

::: include examples/lanterns/main.luau#move

A mover pushes the bodies in its way, and a body it stands on carries it.

## A sensor that says what came in

`sensor = true` makes a collider that stops nothing and reports what comes into it. Each
lantern is one:

::: include examples/lanterns/scene.toml#lanterns

`events("sensor_enter")` lists what came into a sensor this step: `entity` is the sensor
and `other` the visitor. `events("sensor_exit")` lists what left.

::: include examples/lanterns/main.luau#light

A sensor notices bodies and movers; `senses = "all"` adds floors, walls and tilemaps.

## Asking the world

`physics.linecast(x1, y1, x2, y2, mask, ignore)` returns the first collider on a line,
with the point it met, or nil. `physics.overlap(x, y, w, h)` lists what touches a box.
A line that starts inside a collider meets it first, so pass the one asking as
`ignore`. Both see the world as the last physics step left it, and never return a
sensor.

```lua
local hit = physics.linecast(x, y, x, y - 40, nil, hero) -- what the hero stands on
```

## In 3D

A 3D game (`space = "3d"`) has the same components with a third axis. Units are metres
and gravity pulls at 9.81 a second squared; in 2D units are pixels, and it pulls at 980. Shapes are `"box"`,
`"sphere"`, `"capsule"` and `"cylinder"`, with a depth `d`; level geometry can be
`"ground"` or `"mesh"`, and a prop a `"hull"`. A collider takes its thing's scale, so
Tumble's floor is a box of 1 scaled to 30 by 1 by 30 metres:

::: include examples/tumble/room.toml#room

Bodies gain `vz`, questions and pushes take a `z`, and events are the same. A mover
cannot drop through a one-way ledge in 3D.

## How you know it worked

In `frost dev game.toml` the hero stands on the ground, lands on a ledge, and lights a
lantern by reaching it; in Tumble the ball knocks the tower down. `frost check
game.toml` passes: a collider that cannot be made is an error naming its thing.

## Where next

- [Physics in depth](../../physics.md): stiffness, swinging, belts, stairs, a forgiving
  jump and one-way platforms, with the numbers.
- [A 2D game, from blank to a web page](../walk/2d.md): Lanterns, step by step.
- [A 3D scene with physics and a script](../walk/3d.md): Tumble, step by step.
- [The physics reference](../../reference/physics.md): every field, joints and question.
- `frost new mygame --template ballast`: a physics puzzle to take apart.
