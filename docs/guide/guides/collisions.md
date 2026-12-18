# Collisions and sensors

When two things touch, the engine says so to your scripts as an event, once, in the step
it happens. A sensor is a collider that stops nothing and says what came into it and what
left. This page builds Bumpers: three balls fall through bumpers that light up when hit,
into a cup that counts them.

::: assumes
A game made with `frost new` ([Your first game](../start/first-game.md)) and the first
part of [Physics](physics-start.md): what a `Collider` and a `Body` are.
:::

![Bumpers at the end of its run: two bumpers lit by the balls that hit them, and two balls in the cup](../../examples/bumpers/shots/fallen.png)

The game is the engine's own `bumpers` example, which its tests play to the end each time
the engine changes.

## What can touch

A `Collider` gives a thing a shape. With a `Body` the physics moves it; with none it never
moves. Each bumper is a static circle with a component of the game's own, `Bumper`:

::: include examples/bumpers/field.toml#bumpers

::: include examples/bumpers/game.toml#components

Each ball has a `Body`, so gravity moves it and what it hits pushes it back:

::: include examples/bumpers/field.toml#balls

Two colliders make an event when one of them at least is a moving body. Two static
colliders never do: the floor and a wall touch forever and say nothing.

## Hearing a hit

`events("contact_enter")` lists the pairs that began to touch in this step, each as
`{ entity, other }`. Either can be the bumper, so the script looks at both:

::: include examples/bumpers/main.luau#hits

`contact_exit` is the same when they part. A ball that rests on a bumper is one
`contact_enter`, not one a step.

## A sensor

A collider with `sensor = true` stops nothing. Its events name the sensor as `entity` and
what came in or left as `other`:

::: include examples/bumpers/field.toml#cup

::: include examples/bumpers/main.luau#catch

A sensor reports what moves: bodies and characters. With `senses = "all"` it also reports
static colliders and tilemaps, so one placed on a floor hears the floor in its first step.

## When events arrive, and in what order

Each step the physics runs first, then your scripts, so `step` reads the events of the
step that just ran, and only those: read them every step or they are gone. Within a step
they come sorted by kind, then by the two things' slots. The same game gives the same
events in the same order on every machine and in a browser, which is why a recorded run
of Bumpers lights the same bumpers every time.

To send events of your own, between scripts, use `send("name", entity, value)` and read
them with `events("name")`: [the event flow](../../reference/event-flow.md) has every kind.

## How you know it worked

`frost dev` on the example's `game.toml` lights the bumpers as the balls fall, and `frost
test` on it says `ok: 300 steps to run checksum ...`.

## Where next

- [Saving a game](saving.md): Bumpers keeps its best catch between runs.
- [Physics](physics-start.md): bodies, characters, layers and asking the world what is
  where.
- [Event flow reference](../../reference/event-flow.md) and
  [physics reference](../../reference/physics.md): every field.
