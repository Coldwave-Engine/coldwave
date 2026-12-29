---
name: frost-state
description: Use when saving progress, keeping script state, recording a playthrough, restoring snapshots or checking replay determinism.
---

# state

Use when saving progress, keeping script state, recording a playthrough, restoring snapshots or checking replay determinism.

| In a script | Does |
| --- | --- |
| `state` | The script's own table. It survives a reload and is saved with the world; see below |
| `keeps_things({ "path", ... })` | Says which numbers the script keeps in `state` are things, at its top level: each a path of keys with a dot between, `*` for any key (`keeps_things { "hero", "bits.*.e" }`). A test of a change (`copy.land`, `change.test`) then holds such a number to the same thing, by name, however a thing added to the scene moved it, and any other kept number to the same number; a change that adds a thing and this line together is held by its own line. A key below the top is said `state:SCRIPT:hero.e`. Keeps nothing and moves no checksum. Called anywhere else, it is an error |
| `function on_restore()` | Defined by the script, if it keeps a cache. Called before it next runs when the game was put back to another moment; see `state` |
| `world.checksum()` | Last completed world checksum as 16 lowercase hex digits, matching `game.info` and `frost run`: step N-1 while step N runs; at step 0, the loaded world before any step (before the initial `on_scene` while that callback runs). Stable throughout a step, including scene callbacks. Reading changes nothing and moves no checksum. Worked out only for a game whose code names it: read by a name put together while the game runs (`world["check" .. "sum"]`) it is refused |
| `save.get("slot")`, `save.set("slot", table)`, `save.delete("slot")`, `save.slots()` | What a game keeps between runs |

### `state`

`state` is where a script keeps what must outlive a step and is not a component:
counters, timers, a list of entities. At the end of every step the host copies it into
the world, so it is part of every snapshot
and of the checksum, a protocol client can read it (`script.state`), and a world that
is rolled back hands the script its old `state` again before the next step.

What a game is belongs in the world or in `state`, and nowhere else. A `local` at the
top of a script is a cache: it is not saved, not in the checksum, and empty again after
a reload, so keep there only what can be built again from the world and `state` (a
lookup table, a list of entities found with `each`), and build it in `on_scene` or when
it is first needed. `state` costs every step for what it holds: the engine walks it at
the end of each step to keep the world's copy exact (about 50 ns an entry on a fast
desktop), so a big table that never changes, such as the handles of 900 pieces laid once,
is cheaper in such a `local`, built again in `on_scene` and `on_restore`.

When the game is put back to another moment (`game.restore`, `game.try`, a seek, a
rollback) `state` comes back as it was then, its tables new ones, and such a `local`
still holds what it had in the future the game came back from. A script that defines
`on_restore()` has it called once, before it next runs, after every such put back (and
after a reload that failed and put `state` back): empty its caches there (`cache = nil`,
`table.clear(seen)`) and they are built again when next needed. It must change nothing
of the game, only what a `local` keeps; `frost test --restore` finds one that does. A
`local` that `on_restore` empties is a cache to `frost check`, which does not warn of it.

So `state` holds sound-loop handles (reserved `$sound.loop` records when read as JSON),
numbers, strings, true and false, and tables
of those with numbers or strings as keys. Anything else is refused at the end of the
step that put it there, with the error `E0307` naming the place: a
function, a coroutine, a buffer, a vector, a table with a metatable, a table that
holds itself or nests deeper than 32, a string that is not UTF-8. A table reachable by
two paths is stored once for each.

A C# script's `[State]` struct keeps a `List<>` of `bool`, `int`, `uint`, `float` or
`double` as such a list: the same table in the world, the checksum and a snapshot. In a
step it is never null (it starts empty, and null is kept as an empty list), and it is
handed over and taken back whole each step, so it costs what it holds. A list of
anything else, an array or a dictionary is refused where it is declared (`E0309`).

Read as JSON (`script.state`, `frost run --state`), a table with keys 1 to n is a list
and any other table an object; a table with nothing in it is always `{}`, never `[]`,
so a reader of a list that may be empty accepts both. An entity kept in `state` is its
number: `generation * 4294967296 + index`, where the protocol writes the same entity
`eINDEX.GENERATION` (`4294967299` is `e3.1`). It is always a whole number below 2^53,
so JSON and every language that reads it keep it exactly.

**What is deterministic.** A game is its project, its files, its seed and its input: the
same ones play to the same world, bit for bit, on every machine, in a browser, and at any
number of physics threads (C#: see `frost reference csharp`), which is what a recording,
`frost test`'s checksum and a network game rely on. That covers the scripts (no clock:
`dt` is the fixed step; no files or network), `math.random` (the project's `seed`), all of `math`, 2D and 3D physics,
navigation (counted, never timed), tweens, animation and the interface. Not in it, and free
to differ: what is drawn and heard (no picture or sound is in the checksum), the frame
rate (`frame.fps`), and the time a step takes. Three things break it: `^` with a power
other than `2`, `3` or `0.5` (use `math.pow`), a `local` outside a script's functions that
a function writes (W0309: a snapshot does not hold it; keep it in `state`), and a value a
protocol client sets that no recording keeps.

### Saves

`save.set("profile", { best = 120 })` replaces a slot's table, kept between runs;
`save.get("profile")` returns a copy or nil; `save.delete` empties a slot;
`save.slots()` lists the names. A save holds numbers, strings, true and false,
and tables of those, gaps too (`{ [3] = 41.5 }`); a number key is whole. A component's
number is a 32-bit float: 0.4 saves as 0.4000000059604645. A slot's name is a to z,
digits, `-` and `_`; a slot is at most 64 KB as TOML, a game at most 32 slots.

A shipped game keeps its slots in the player's data folder, or a browser's
`localStorage`, under the project's `id`; `frost dev`, in `saves/` by the project. A
changed slot is written once, after its step. Saves are input, not in the world or the
checksum: `frost run`, `frost test`, `frost check` and replays start from the `saves` their
recording declares, or none, and write nothing. Read a save in `on_scene`: a script's
top runs again on a reload.

[Read example 1](examples.md#example-1).

[Read example 2](examples.md#example-2).

