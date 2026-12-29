# Gameplay in C#

You can write your game's scripts in C# instead of Luau, or beside it. A script whose
name ends in `.cs` gets the same engine calls a Luau script has, live reload while you
work, and a desktop export your players can run without installing .NET. This page is
how to write a game with it; the [C# reference](../../reference/csharp.md) has every
call, side by side with Luau's.

::: assumes
You can read C#, and have made a game with `frost new` ([Your first game](../start/first-game.md)).
:::

> **Note.** A game in C# ships compiled ahead of time by .NET on the desktop and on phones,
> and on the web with .NET's runtime beside the player. [Fusion](fusion.md), the engine's
> own C# compiler, is an opt-in preview: `[FusionCompile]` on a class, or
> `[csharp] fusion = "native"` in the project.
> Multiplayer refuses a game in C#. See [what C# cannot do yet](#what-c-cannot-do-yet).

## Running in this page

@@live:swirl-cs@@

The C# that moves every mote, each step. Marked `[FusionCompile]`, it is compiled for the
web as well as run by .NET on the desktop; the rest of the sample places the motes once,
in Luau, from the game's seed:

::: include examples/swirl-cs/swirl.cs

## What you need

- The .NET SDK, version 10 or later.
- `frost` with C#: the download whose name ends in `-csharp`.

Without it, a game with a `.cs` script is refused (`E0482`).

## A script

```csharp
using Coldwave;

[State]                                  // the one struct the script keeps between steps
public struct Game
{
    public int Score;
    public Thing Hero;                   // a thing of the game, or Thing.None
}

public static class Main
{
    public static void OnScene(string scene, ref Game game)
    {
        game.Hero = World.Spawn("Transform", "Sprite", name: "hero");
        World.Set(game.Hero, "Sprite", "image", "art/hero.png");
    }

    public static void Step(float dt, TransformColumns transform, ref Game game)
    {
        int row = transform.Row(game.Hero);
        if (row >= 0) transform.X[row] += Input.Get("move_x") * 90 * dt;
        if (Input.Held("fire")) Sound.Play("sounds/pew.wav", vary: 0.1);
    }
}
```

`Step` runs once a step, sixty times a second, as Luau's `step(dt)` does, and `OnScene`
when a scene has started.

- **Components come as columns.** `Step` names the components it walks, and each is
  lent to it as the world's own memory for the length of the step: one span for each
  number or true-or-false field (`transform.X[row]`), with `Rows`, `Thing(row)` (the
  thing at a row) and `Row(thing)` (a thing's row, or -1). This is the fast path, and
  what Luau's `each`, `get` and `set` are in C#.
- **Everything else is a call**: `World.Find`, `World.Spawn`, `Input.Get`, `Sound.Play`,
  `Scene.Load` and the rest. The [reference](../../reference/csharp.md) lists the C#
  call for every Luau one.

## What your script keeps

The struct you mark `[State]` is your script's memory between steps, as Luau's `state`
is. It is saved with the game, covered by the checksum and put back by a seek, a test or
a rollback. It holds `bool`, `int`, `uint`, `float`, `double` and `Thing` fields; keep
anything else in components.

A `static` field is not saved, exactly as a Luau `local` is not. Use one only for a
cache you can build again, and empty it in `OnRestore()`. `frost test --restore` finds a
static that changes how the game plays.

## Changes happen when the step returns

While your `Step` runs, it holds the world's memory, so the world's shape does not
change under it. A call reads the world as it is; what a call changes (`Set`, `Spawn`,
`Despawn`, `Send`, `Tween`, `Place`, `Ui.Focus`, `Scene.Load`) is done when your `Step`
or `OnScene` returns, in the order you asked, before the next script runs. In practice:

- A thing you `World.Spawn` exists from the next step. You can `Set`, `Despawn`, `Tween`
  and `Send` it at once, and keep it in your `[State]` struct, but columns do not have
  it yet (`Row` gives -1) and `Get` and `Has` refuse it.
- `World.Get` reads the world as the step found it, plus what you wrote through spans. A
  `World.Set` you made earlier in the same step is not seen yet.
- So make things after walking the ones that are there. (A Luau loop over `each` after a
  `spawn` finds the new thing; a C# loop over a column does not.)

## Differences from Luau worth knowing

- **Time and chance come from the game.** `DateTime.Now`, a `Stopwatch`, `new Random()`
  with no seed, `Random.Shared` and `Guid.NewGuid()` are refused when the script
  compiles (`CW105`, in `E0309`), because a replay must play the same on every
  machine. Time is `dt`; chance is `World.Random`. A `Random` with a seed is yours to
  use.
- **Maths that is the same everywhere.** Use `Maths` for sine and its kin, `pow` and
  `log`: it gives the same bits on every machine we tested: arm64, x86-64 and in a
  browser. `Math.Sin`, `MathF.Pow` and their kin become the same routines, with [one
  exception under .NET](fusion.md#known-faults): give them a local, not a column.
- **`%` keeps the sign in C#.** `-30 % 360` is 330 in Luau and -30 in C#. For an angle
  kept from 0 to 360, write `a - Math.Floor(a / 360) * 360`.
- **Luau scripts run first**, then C# scripts, each in the project's order. A game can
  mix the two.
- **Threads are the engine's.** `Parallel.For` runs a loop's iterations on the engine's
  threads, the same bits on any number of them, when each iteration writes only its own
  row: `Parallel.For(0, body.Rows, body, (i, b) => b.X[i] += b.Vx[i] * dt);`. .NET's
  `Task`, `async void` and `Thread` are refused (`CW111`): within a step use `Parallel.For`,
  across steps a job or a coroutine. See [Fusion](fusion.md#loops-on-threads).
- **Tables.** `Data.Get("levels/one.toml")` and `Save.Get` give a `Table`: flat, each
  value under its path, so Luau's `level.waves[1].count` is
  `.Number("waves.1.count")`.

## Coroutines

A coroutine spreads work over steps, as in Unity: a `static` method that returns
`IEnumerator` and has `yield return` in it, started with `Coroutine.Start`.

```csharp
static IEnumerator Open(Thing door)
{
    for (int i = 0; i < 8; i++)
    {
        World.Set(door, "Transform", "y", 4f * i);
        yield return null;                 // the next step
    }
    yield return Wait.Seconds(0.5f);       // or Wait.Steps(30)
    World.Send("opened", door);
}

// in Step or OnScene:
game.Door = Coroutine.Start(Open(door));
```

`Coroutine.Start` runs the coroutine at once, up to its first `yield`. After your `Step`
returns, in the same step, every coroutine whose wait is over goes on, in the order they
were started; one started in this step first goes on in the next. `Coroutine.Stop`,
`StopAll` and `Running` take the number `Start` gave. Where each one stopped, and what it
will read again, is kept in the world: the checksum covers it, and a snapshot, a seek and a
save put it back. Coroutines play the same under .NET, in Chrome (WebGPU and WebGL2) and
as Fusion's machine code on macOS on Apple silicon: that is where their tests run
([see Status](../status.md)). What the world could not keep that way is refused where it is written
(`CW108`), with what to write instead: a `yield` inside `foreach`, `try` or `using`, a
`yield return` of anything but `null` or a `Wait`, a coroutine that is not `static`.

> **Known fault.** A `const` local used after a `yield return` stops the script from loading
> (`E0302`): use a field. With `fusion = "native"` some locals come out wrong after a `yield
> return` ([which ones](fusion.md#known-faults)).

## Jobs: `async` and `await`

A job is the same thing written as C# writes waiting today: a `static async Job` method.
Calling it starts it; `await` waits for the game's time or for another job, never for the
wall clock or .NET's threads.

```csharp
static async Job Open(Thing door)
{
    for (int i = 0; i < 8; i++)
    {
        World.Set(door, "Transform", "y", 4f * i);
        await Wait.Steps(1);               // the next step
    }
    await Wait.Seconds(0.5f);
    World.Send("opened", door);
}

static async Job Both(Thing left, Thing right)
{
    await Job.All(Open(left), Open(right)); // or Job.Any(...)
    World.Send("both", left);
}

// in Step or OnScene:
Open(door).For(door);                       // stopped if the door is despawned
```

A job runs at once to its first `await` of what has not happened; an `await` of a job that
has ended goes on at once. After your `Step` and the coroutines, the jobs whose wait is over
go on, the one started first first; a job that ends lets those waiting for it go on in the
same pass. `job.Done`, `job.Stop()` and `Job.StopAll()` are the rest. It is kept in the world
as a coroutine is, and a snapshot or a rollback puts it back mid-`await`. Jobs play the
same under .NET, in Chrome (WebGPU and WebGL2) and as Fusion's machine code on macOS on
Apple silicon: that is where their tests run ([see Status](../status.md)). Refused where it
is written: an `await` in `try`, `using` or `foreach`, or inside an expression (`CW108`);
`async void`, `Task.Run`,
`Task.Delay`, `ConfigureAwait` and any of .NET's own awaitables (`CW111`, `CW108`), each with
what to write. Coming from Unity's or Godot's C#: a coroutine and a job do the same work; a job
reads like the `async` code you know, and waiting for another job is `await other;`.

## While you work

- Save a `.cs` file under `frost dev` and the new code is swapped in, keeping the world
  and your `[State]` struct. Code that does not compile is refused (`E0309`, with its
  line and the name you may have meant) and the old code runs on. The game then goes on
  exactly as a run that started with the new code swapped in at that step
  (`frost run --reload`), world for world.
- How fast: only the saved script is compiled, through the .NET SDK's compiler server,
  which `frost dev` warms once the game is on screen. Measured before the first release, and not again since, on an Apple silicon Mac
  shared with other builds (load 8 to 10), from the save to the screen: 125 to 165 ms for
  C# Vigil (one script of 600 lines), 140 to 180 ms for a game of 24 scripts and six
  libraries, of which the compile is 100 to 140 ms; a refused save takes as long. On a
  busier machine (load 16 to 23) the same saves took 130 to 300 ms. The first save after
  the compiler's server started cold takes 350 to 700 ms, and a save after a long pause
  somewhat more than one right after another. The reload line says the
  compile's own time (`compiled in N ms`), as `script.reloads` does (`ms_compile`). A
  game's scripts are compiled at once when it starts: the 24-script game in 4.1 s from
  cold where one after another took 9.6 s.
- A `[State]` struct saved with other fields keeps each field that is still there by its
  name, a number converted to the field's new kind as C# casts it; a field that went from
  a value to a list (or back) starts as your code writes it, and a field the struct no
  longer has is let go. The reload line and `script.reloads` (`state`) name each one; no
  field is dropped or started again unsaid.
- Under `frost dev --web` a saved script reaches the open tab as it plays: it is compiled
  for the page's .NET and loaded beside the game's, the world and `[State]` kept, in 130
  to 150 ms from the save. That page runs every class on .NET, `[FusionCompile]` ones
  too, and keeps all of .NET (it is a development build, and says so in the console);
  `frost export web` compiles the marked classes with Fusion, and the parity tests hold
  the two to one result.
- A call that cannot be done stops the step with `E0302`, on your script's own line and
  column.
- `World.Print` lines carry the file and line of the call, as Luau's `print` does.
- `frost check` writes a project you can start a C# language server on.
- `frost dap` stops at lines of your `.cs` files through your own netcoredbg. On a Mac the
  netcoredbg you can download today crashes as it joins the game: [what works, and what does
  not](debugging.md#breakpoints-in-c).

## Testing it

`frost add tests` gives the game an xUnit project in `tests/`: a test loads the game with
no window, holds its inputs, steps it and asserts, and can hold every `[FusionCompile]`
class to .NET at every step. `dotnet test` runs it, and `frost test` runs it beside the
recorded run. See [Testing your C#](csharp-testing.md).

## Shipping a C# game

```sh
frost export desktop game.toml --out mygame-desktop
```

compiles your C# scripts ahead of time, with .NET's Native AOT, into one native library
beside the game. The person who plays your game needs no .NET. After you change a
script, export again: a player refuses a library that was not compiled from its game's
scripts.

Native AOT needs .NET's ILCompiler package for your machine. If your .NET SDK has it
beside itself (Homebrew's does), nothing is downloaded. If not, the export stops with
`E0311`, names the package, and tells you that `--fetch` lets it be fetched once from
nuget.org and kept in frost's cache.

For phones, `frost export ios` and `frost export android` do the same: your scripts are
compiled ahead of time with Native AOT into a library in the app (an iOS framework, an
Android shared library) that the player opens. The phone's .NET runtime package is
fetched once with `--fetch` (`E0311` names it).

On the web, `frost export web` puts .NET's runtime for the browser beside the player, and
any C# runs. Fusion is an opt-in preview: when every script of the game is marked
`[FusionCompile]`, the web export ships one [Fusion](fusion.md) module instead, with no
.NET, and `[csharp] fusion = "native"` asks for it on the desktop and phones too.
Fusion is described here only by what is measured, in instructions and not in timed
speed: Vigil's step as played takes 180,400 instructions as Fusion's machine code and
200,100 under .NET ahead of time (21 Dec 2026). On the benchmark's loops, timed on 9 Dec
2026 on a busy machine and not since, it was ahead of both .NET routes on six of nine.
A read by a key made at run time costs more than .NET's
(`World.Get` by key, 290 instructions against 123: [what a call costs](../../reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion)).
How the compiler works and where it is behind: [Fusion, the C# compiler](../fusion.md).

## Whole games to read

Two of the templates are written in C# as well, in the engine's source and not in the
download: Vigil (the arena game, `fixtures/csharp/vigil`; played on its recording it
matches the Luau one at every step, apart from what each script keeps) and Embers (the 3D
game, `fixtures/csharp/embers`, with a character on 3D physics, sensors, chasers, the
interface and the following camera).
[Caravan](../showcase.md#caravan), an open-world game, is written in C# too.

## What C# cannot do yet

- **Multiplayer.** A game in C# is refused (`E0543`).
- **Libraries** are compiled into each script, so in practice one script is the root
  that composes the rest, and a library's compile errors are reported at the script.
- **A script cannot read an event it sent**, and a spawned thing is seen the next step.
- `World.Spawn` takes at most 8 component names.
- `HashCode` and `GetHashCode` differ from run to run: never let them decide anything
  in your game.
