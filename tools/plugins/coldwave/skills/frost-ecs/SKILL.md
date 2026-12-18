---
name: frost-ecs
description: Use when deciding where game data lives, walking many entities, spawning and despawning, or asking when a write or an event lands and what the checksum covers.
---

# ecs

Use when deciding where game data lives, walking many entities, spawning and despawning, or asking when a write or an event lands and what the checksum covers.

## Rules

1. A thing is a slot and a generation. In Luau it is a number: keep it in `state`, compare
   it, use it as a key. In C# it is a `Thing`.
2. A component is data only, declared under `[components]` in `game.toml`. The default's
   form is the type: `0.0` f32, `0` i32, `{ f64 = 0.0 }`, `{ u32 = 0 }`, `""`, `false`.
3. Give each kind its own component, even an empty one (`Mote = {}`), and find it with
   `each("Mote")`. One name per living thing.
4. `each` returns a list made at the call: despawning while walking it is safe; things
   spawned during the loop are not in it.
5. Luau writes land at once. C# calls (`World.Set`, `Spawn`, `Despawn`, `Send`) land in
   order when `Step` returns; column spans are the world's memory and land at once.
6. Events are cleared when a step begins. Read them in the step they were sent, after the
   sender. Animation's events (`timer`, clip events) are read the next step.
7. Everything the game is lives in components or `state`. A Luau `local` or a C# `static`
   outside the step is a cache: not in the checksum, not restored by a rewind.
8. Order is fixed: engine stages, then scripts in the project's order. A query walks the
   rarest component's rows, in row order. Never depend on anything else.
9. Despawning a thing despawns what is under it (`Parent`). Its slot is reused with the
   generation raised, so a kept number for it is refused.
10. Prove a change with `frost test`; a moved checksum names the step and the line.

## API

| Luau | C# | Does |
| --- | --- | --- |
| `each("A", "B")` | `Step(float dt, AColumns a, BColumns b)`: `a.Rows`, `a.Thing(row)`, `b.Row(thing)` | Things with all of them |
| `each("A", {"T.x"})`, `set(ids, "T", "x", buf)` | spans: `t.X[row]` | Many fields at once |
| `find("name")` | `World.Find("name")` | The named thing, or nil / `Thing.None` |
| `get(e, "C", "f")`, `set(e, "C", "f", v)` | `World.Get`, `World.Set` | One field |
| `has(e, "C")` | `World.Has`, `c.Row(e) >= 0` | False once gone |
| `spawn("A", { B = { f = 1 }, name = "n" })` | `World.Spawn("A", "B", name: "n")` | Make a thing |
| `despawn(e)` | `World.Despawn(e)` | Remove it and what is under it |
| `send("ev", e, v)`, `events("ev")` | `World.Send`, `Events.Count`, `Events.At`, `Events.Read` | Events |
| `tagged("word")` | `World.Tagged` | Things whose `Tags` list has the word |
| `state.x` | a `[State]` struct's field | Kept, checksummed |

## Mistakes the engine names

| Code | Means | Fix |
| --- | --- | --- |
| `E0002` | The thing no longer exists | Check `has` or `find` before using a kept thing |
| `E0003` | It has no such component | Add it at spawn, or check `has` |
| `E0004` | No such field; the error lists the fields | Use one it lists |
| (none) | "holds a whole number ... but was given 1.5": the wrong type | Pass the field's type; round for a `0` field |
| `E0006` | A living thing has that name | Pick another, or despawn the holder first |
| `E0528` | A component name the engine owns | Rename yours |
| `E0302` | A script error in `step` | Read the file and line it names |
| `E0305` | Over a million loop turns in one run | Do less per step, or spread it |

In C#: reading with `World.Get` or `Has` a thing spawned in the same `Step` is refused, and
it is not in the columns until the next step. Make things after walking the ones there are.
