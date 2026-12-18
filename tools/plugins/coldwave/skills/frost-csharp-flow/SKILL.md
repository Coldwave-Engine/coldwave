---
name: frost-csharp-flow
description: Use when a C# write must land before a read, a C# script waits across steps (yield return, Wait.Seconds, StartCoroutine, async, await, Task) or runs a loop on threads (Parallel.For).
---

# csharp-flow

Use when a C# write must land before a read, a C# script waits across steps (yield return, Wait.Seconds, StartCoroutine, async, await, Task) or runs a loop on threads (Parallel.For).

When a C# script's work takes effect: its writes when its step returns, a coroutine's or a
job's across steps, a loop's rows on threads. The rest of C# is `frost reference csharp`.

## Writes apply when the step returns

Columns fix world shape during scripts. Calls read it; `Set`, `Spawn`, `Despawn`,
`Send`, `Tween`, `Place`, `Ui.Focus`, `Scene.Load` apply in order after Step/OnScene,
before the next script. Tests match Luau slots/checksums for all 240 game steps:

- `World.Spawn` returns a future thing: accepted by `Set`, `Despawn`, `Tween`, `Send`,
  resolved in `[State]`. Columns omit it until next step (`Row` = -1); `Get`/`Has` refuse it.
- `World.Get` sees the initial world plus span writes, excluding earlier `World.Set` writes.
- Luau `each` sees earlier spawns; C# columns do not. Spawn after walking existing things.

Override `Bone` via columns or `World.Set`. `World.Bone`, `World.Placed`,
`Screen.Project`, `Screen.Ray` copy the world to include queued writes;
other reads keep column semantics.

Whole-number fields reject fractions. Invalid calls throw `Coldwave.EngineError`
with the engine's sentence, stopping with `E0302` at source line/column.
Play (`run`, `dev`, `bench`, `serve`) and export use Release optimisation.
Debugging recompiles in Debug with precise sequence points, preserving state;
reloads stay Debug. Both modes keep portable symbols before export; `frost doctor`
reports modes. Optimised exceptions may have coarser locations; engine write errors
keep calling lines, literal field writes also columns.

Literal `World.Set`, spawn, events, timers, emitters, placement, focus and scene
changes append managed records with a UTF-16 text arena; both buffers are reused.
Drain follows `Step`/`OnScene`, even on throw: earlier writes remain. Spatial reads
drain early. `Despawn` calls the engine for its exact bool; `Tween` retains its call
path. Both share queue order and future-entity numbers. Re-export native libraries
after upgrading.

## Coroutines

`static IEnumerator Open(Thing door) { ...; yield return Wait.Seconds(0.5f); ... }`, run by
`int id = Coroutine.Start(Open(door))` (`Stop`, `StopAll`, `Running`): at once to its first
`yield`, then after `Step` each step its wait is over (`null`, `Wait.Steps(n)`,
`Wait.Seconds(s)`). It is kept in the world; `CW108` refuses what is not, saying what to write.

## Jobs

`static async Job Open(Thing door) { ...; await Wait.Seconds(0.5f); ... }`: calling it starts
it, at once to its first `await` of what has not happened. It awaits `Wait.Steps(n)`,
`Wait.Seconds(s)` (a coroutine's step counts), another `Job`, `Job.All(a, b)` or `Job.Any(a, b)`,
each as a statement; an ended job goes on at once. After `Step` and the coroutines, the ready job
with the lowest number (start order) goes on, then the next; one that ends readies its waiters in
that pass. `job.Done`, `job.Stop()`, `Job.StopAll()`; `job.For(thing)` stops it in the first pass
after `thing` is gone. A throw stops the step on its line. Kept in the world like a coroutine;
`CW108` refuses an `await` in `try`/`using`/`foreach` or of anything else; `CW111` refuses
`async void`, .NET's `Task` (`Task.Run`, `Task.Delay`) and `ConfigureAwait`, naming the job.

## Loops on threads

Loops on threads are the engine's `Parallel` (`lib/Parallel.cs`): `Parallel.For(0, n, i => ...)`,
`Parallel.For(0, part.Rows, part, (i, p) => p.X[i] += p.Vx[i] * dt)` (a lambda cannot hold a
part's columns, so they are handed in) and `Parallel.ForEach(items, (ref T x) => ...)`. The range
is cut into chunks by its length alone and run on the engine's one pool (`FROST_SCRIPT_THREADS`,
1 to 8, `E0582`; the cores up to 8 when unsaid; one thread in a page), so the bits are the same
on any number. Each iteration may write only its own row or slot, its locals and what it made:
anything else is `CW111` with what to write (a sum: each row's part in a slot, added after the
loop in order). A loop that throws stops the step on its lowest throwing row. .NET's `Task`,
`async void`, `Thread`, `ThreadPool`, .NET's `Parallel` and PLINQ are `CW111` too. Fusion writes
`For` as the loop it is; `ForEach` is .NET's only for now.
