# The ECS

This page is for when your game grows. It says when a change you made shows up, how long
an event lasts, and the habits that keep a game fast and replayable.
[How a game is made](things.md) shows the calls first.

Coldwave keeps a game the way an entity component system (ECS) does. Things (entities) are
only numbers, and components are only data. The engine's systems and your scripts run over
them in a fixed order, one step (a sixtieth of a second of game time) at a time. Every
rule in one list is in [The ECS, for agents](../../agents/ecs.md).

## Things and components

A component is declared once, with its fields and their defaults; every thing that has it
gets those fields.

```toml
[components]
Mote = { life = 90 }          # 90 is a whole number, 0.0 a float
Velocity = { x = 0.0, y = 0.0 }
Kind = {}                     # no fields: it only says what a thing is
```

In Luau a thing is a plain number, so you can keep it in `state`, compare it and use it as
a table key; in C# it is a `Thing`. A thing you kept after it was removed is never taken
for a new one: `get` or `set` on it stops the step with `E0002` ("this entity no longer
exists"), and `has(thing, "Mote")` is false. A name belongs to one living thing at a time
(`E0006` for a second one), and `find` gives the thing that has it.

## Walking things

`each("Mote", "Transform")` gives every thing that has all the components named, in the
same order in every run of the same game. The list is made at the call: removing a thing
while you walk it is safe, and a thing made during the loop is not in it (the next `each`
finds it). Over many things, take fields as buffers, `each("Mote", {"Transform.x"})`, and
write them back with one `set(ids, "Transform", "x", xs)`.

## When a change lands

There is no system you register: the engine's stages are the systems, and each script's
`step` is one more, run in the order the project file lists the scripts.

![One step: input, interface, physics, the scripts in order, animation and layout, then the checksum; physics' events reach this step's scripts, animation's the next step's](../../media/ecs/step.svg)

- **Luau.** `set`, `spawn`, `despawn` and `send` change the world at once: the next line
  reads what the last one wrote, and a later `each` finds a thing made earlier in the step.
- **C#.** A write through a column, `transform.X[row]`, is there at once. The calls
  (`World.Set`, `World.Spawn`, `World.Despawn`, `World.Send`) are done in order when `Step`
  returns, before the next script; a thing made in a step is in the columns from the next.

`scene.load` replaces every thing with a scene's once the step is over.

## Events

`send("faded", thing, value)` queues an event; `events("faded")` lists that name's events
in the order they were sent, each `{ entity, value }`. Events are cleared when a step
begins, so an event is read in its own step by whatever runs after the sender: physics'
contacts by the scripts, one script's by the scripts after it (and by itself, in Luau).
Animation runs after the scripts, so what it sends (a `timer` ringing, a clip's event)
reaches the next step's scripts. Events are messages, not state: the checksum does not
cover them.

## Luau and C# side by side

The same game in both: every ten steps a mote is made at a spawner, each step every mote
falls and loses a step of life, and one with none left sends `faded` and is removed. In C#
the count moves to a second script, because a script's own sends are done when its `Step`
returns.

@@demo:motes@@

::: include examples/motes/main.luau
::: include examples/motes-cs/main.cs
::: include examples/motes-cs/count.cs

## Patterns

- **A kind is a component.** Give each kind of thing a component of its own, even an empty
  one (`Mote = {}`), and find them with `each("Mote")`. Use `Tags` for loose labels a few
  things share, and a name for the one thing there is one of.
- **No pool needed.** A removed thing's place is the next one `spawn` takes. Keep things for
  reuse only when they carry state worth keeping (a half-played clip, say).
- **Many things.** `get` and `set` find the component, the field and the row on every
  call; fields taken as buffers, or C# columns, are the memory itself. Walk things once a
  step, write fields in bulk, keep per-thing data in components (not in a Luau table keyed
  by thing), and let the engine's systems (physics, animation, `Emitter` specks) do what
  they can. [Profiling](../guides/profiling.md) shows where the time goes.
- **Keeping a thing.** Everything the game is lives in components or `state`, which the
  checksum covers and a rewind puts back; a `local` does not
  ([what to keep where](runs.md#what-to-keep-where)). Keep a thing's number in `state`,
  and check `has` before using it.

## How you know it worked

The motes example's recorded run comes to one checksum, every time, on every platform Coldwave tests ([see Status](../status.md)):

```text
motes/game.toml: ok: 240 steps to run checksum d953beba9aa60481
```
