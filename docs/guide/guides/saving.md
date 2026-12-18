# Saving a game

A game keeps what must outlive a run (a best score, the levels unlocked, the player's
settings) in save slots: a slot is a name and a table. This page keeps Bumpers' best
catch between runs.

::: assumes
A game with a script ([Your first game](../start/first-game.md)). The example is the one
[Collisions and sensors](collisions.md) builds.
:::

## Read a slot when the scene starts

`save.get("best")` gives a copy of the slot's table, or nil the first time. Read it in
`on_scene`, which runs when the scene starts and again after a reload:

::: include examples/bumpers/main.luau#load

## Write it when it changes

`save.set("best", table)` replaces the slot. Bumpers writes it only when the catch beats
the best:

::: include examples/bumpers/main.luau#best

A changed slot is written once, after its step, however many times the step set it.
`save.delete("best")` empties a slot and `save.slots()` lists the names.

## What a slot can hold

- Numbers, strings, true and false, and tables of those, gaps too (`{ [3] = 41.5 }`).
  A number key is whole.
- A slot's name is `a` to `z`, digits, `-` and `_`. A slot is at most 64 KB, a game at
  most 32 slots.
- A number read from a component is a 32-bit float: 0.4 saves as 0.4000000059604645.

## Where saves live

A shipped game keeps its slots in the player's data folder, or in the browser's
`localStorage` on the web, under the project's `id`; while you work, `frost dev` keeps
them in `saves/` beside the project. Changing `id` leaves a player's saves behind.

## Saves in a test

Saves are input, like keys: they are not in the world or its checksum. `frost run`,
`frost test` and every replay start from the saves the recording names, or none, and
write nothing. Bumpers' recording starts from a best catch of 1:

::: include examples/bumpers/game.toml#recording

So the test plays the same game on every machine, whatever a player has kept.

## A save or `state`

`state` is a script's table for this run: it is in every snapshot and the checksum, and a
rewind puts it back. A save is for the next run. Keep the score in `state`, and the best
score in a save. The [state reference](../../reference/state.md) has both in full.

## How you know it worked

Play the example twice with `frost dev`: the second run starts with the best of the first,
read from `saves/` beside its `game.toml`.

## Where next

- [Collisions and sensors](collisions.md): the rest of Bumpers.
- [State reference](../../reference/state.md): `state`, snapshots, `on_restore` and saves.
