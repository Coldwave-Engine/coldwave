# Fusion: the engine's own C# compiler

Fusion, the engine's own C# compiler, is an opt-in preview. A game in C# ships compiled
ahead of time by .NET; mark a class `[FusionCompile]`, or write `[csharp] fusion = "native"`,
and Fusion compiles it instead, with no .NET runtime in the game.

Fusion tries every method of every script, marked or not; a game it compiles whole can
ship Fusion's code.

| Where | Your C# runs as |
| --- | --- |
| A web export, every script marked `[FusionCompile]` | One WebAssembly module beside the player |
| A desktop or phone export, with `[csharp] fusion = "native"` in `game.toml` | The same module, turned into machine code |
| Your desktop, while you work | .NET, as usual |

See [C#](../../csharp.md) for C# in general. How the compiler works, with what was
measured and where it is behind, is on [the compiler's page](../fusion.md).

::: assumes
A game with scripts in C# ([Gameplay in C#](csharp.md)).
:::

Any C# also runs on the web without Fusion: a web export of a game in C# with a script
that is not marked puts .NET's runtime for the browser beside the player.

Fusion is described here only by what is measured, in instructions and not in timed
speed: Vigil's step as played takes 180,400 instructions as Fusion's machine code and
200,100 under .NET ahead of time (21 Dec 2026). On the benchmark's loops, timed on 9 Dec
2026 on a busy machine and not since, it was ahead of both .NET routes on six of nine.
A read by a key made at run time costs more than .NET's
(`World.Get` by key, 290 instructions against 123: [what a call costs](../../reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion)).

For agents: `[FusionCompile]` works like Unity's `[BurstCompile]`.

## What Fusion compiles

A class marked `[FusionCompile]` is compiled whole, or the export says which line it
cannot compile (`CW100`) and why. It can:

- Read and write the columns its `Step` takes (`TransformColumns`, your own components'
  columns), the entity indices it is lent, and fields it keeps between steps.
- Use arrays, lists, spans, objects, classes that inherit from others, static fields,
  exceptions, local functions and delegates, with the same results as .NET but for [the known faults](#known-faults).
- Run coroutines (`IEnumerator` with `yield return`, started with `Coroutine.Start`): each
  becomes a state machine whose locals are fields of an object the world keeps, so a
  seek or a restore puts it back where it stopped, as under .NET.
- Ask the engine what any C# script asks it: find, read and write things, spawn and
  despawn them, read input, play sounds and music, load scenes, read data tables, the
  engine's random source and its maths.

A checked index or an arithmetic failure stops the game with the script's name and its C#
line, as .NET would.

> **Not yet.** Of the engine's calls, Fusion has not yet `Events.Read`, `Net.Host`, `Net.Join`,
> `Net.State` and `World.GetText`. An exported game that calls one runs on .NET, and the export
> names the line.

Of C# itself, Fusion does not compile yet: LINQ that sorts, groups or joins, record
classes and `with`, `==` between record structs, primary constructors, setting a property in
`new P { A = 1 }` of a struct, list patterns, `??=`, `nameof`, collection expressions,
`Queue`, `yield` outside a coroutine, `+=` on a delegate, and catching .NET's own exceptions.
[The compiler's page](../fusion.md) has the whole list beside what compiles, and a file that uses much of it.

Luau scripts run first; C# scripts run after them, in the project's order, on every host.

## The example

[Gameplay in C#](csharp.md#running-in-this-page) plays one in the page: six thousand motes,
each moved every step by a class compiled by Fusion.

The engine's Bunnymark demo has a version with its motion in Fusion: `motion.cs` moves every
bunny with the original double arithmetic, and `setup.luau` reads input, spawns bunnies
and prepares their seeded floor kicks. Its positions, velocities and random state match
the Luau Bunnymark at every recorded step.

## Vectors (SIMD)

Fusion's code works on four numbers at once where it can, with the 128-bit vector
instructions every route has. It does some of that for you, and lets you write the rest by
hand with .NET's own vector types. Either way the numbers are the same on every route.

### What Fusion does without asking

A counted `for` over a part's rows runs four rows at a time when its body is only:

- arithmetic, compares, conversions and `if`s;
- `Math.Abs`, `Sqrt`, `Min`, `Max`, `Floor`, `Ceiling`, `Truncate`, `Round`;
- `Math.Sin` and `Math.Cos` (and `Maths.Sin`, `Maths.Cos`) of a `double` or a `float`;
- small methods Fusion folds in.

Arrays of `float`, `int` and `uint` read and written at the loop's counter go along.

A loop stays one row at a time when it has any of:

- a call to a method that gives back or changes more than a number of the row;
- a whole number divided;
- another row than the counter's (`x[i + 1]`);
- a `long`, a column or array of `double`s or `bool`s, a span;
- a value carried from one row to the next that is not a sum;
- a loop inside it;
- `break`, `continue` or `throw`.

A float sum such as `total += x * dt` is still added in the rows' order, one after the
other: only what is added is worked out four at a time.

`frost fusion inspect game.toml` says, for each loop, which it is, or the first thing in
the way (`--json` for a tool). From the engine's benchmark game:

```text
  bounds.cs:8     bounds_step     four rows at a time, on threads in chunks of 4,096 rows
  maths.cs:11     swung_step      four rows at a time
  nested.cs:10    nested_step     one row at a time: a loop inside it
  sums.cs:14      sums_step       written by hand with vectors, four rows at a time
  table.cs:13     squares_step    one row at a time: it calls a method that gives back or changes more than a number of the row
```

An agent asks the same over the protocol with `fusion.inspect {script?, method?}` (MCP
`fusion_inspect`), with no editor running: each loop's verdict with `next`, the change that
would make it four rows at a time, and each call of the engine by line with its measured
cost or "not measured". Make the change and ask again.

There is no fast-math switch: a loop is never made faster by letting its numbers differ.

### Writing vectors by hand

A class marked `[FusionCompile]` may use `Vector128<float>`, `Vector128<int>`,
`Vector128<uint>` and `System.Numerics.Vector4` (four floats) as locals, parameters,
results and fields of its own structs. Each operation is one vector instruction:

- **Operators**: `+`, `-`, `*`; `/` of floats; a vector times or over a number; unary `-`
  and `~`; `&`, `|`, `^`; `<<`, `>>`, `>>>` of whole numbers; `==` and `!=` (every lane
  equal); `+=` and its kin.
- **Making and storing**: `Vector128.Create` of one number, of four, or of four elements
  (`column.Slice(i)`, `column[i..]`, an array, `array.AsSpan(i)`, a span's `Slice`,
  `Vector128.Create(array, i)`); `CopyTo` the same places. A load or store stops the step
  unless all four elements are there, where .NET throws.
- **Lanes**: `v[n]`, `GetElement`, `WithElement` and `ToScalar`, with the lane a written
  number from 0 to 3; `Zero`, `One`, `AllBitsSet`, `Count`, `UnitX` to `UnitW`.
- **Arithmetic**: `Add`, `Subtract`, `Multiply`, `Divide`, `Negate`, `Abs`, `Sqrt` and
  `SquareRoot`, `Floor`, `Ceiling`, `Round` (a tie to the even), `Truncate`, `Min` and
  `Max` (.NET's: a not-a-number if either is one, -0 below 0).
- **Compares and picks**: `Equals`, `LessThan`, `LessThanOrEqual`, `GreaterThan`,
  `GreaterThanOrEqual` (every bit of a lane set where it holds), `EqualsAll`,
  `BitwiseAnd`, `BitwiseOr`, `Xor`, `AndNot`, `OnesComplement`, `ConditionalSelect`.
- **Whole numbers**: `ShiftLeft`, `ShiftRightArithmetic`, `ShiftRightLogical`, `Sum`.
- **Conversions**: `ConvertToSingle`, `ConvertToInt32`, `ConvertToUInt32` (a float goes
  towards zero, stops at the nearest end, and a not-a-number is 0); `As`, `AsInt32`,
  `AsUInt32` between whole numbers of either sign; `AsVector4` and `AsVector128` between
  `Vector4` and `Vector128<float>`.

A float sum over a part's rows in four lanes, the engine's benchmark game's `sums.cs`.
`Body` is a part of the game with float columns `X` and `Vx`, and `Summed` is kept
between steps:

```csharp
using System.Runtime.Intrinsics;
using Coldwave;
[State] public struct Summed { public float Total; }
[FusionCompile]
public static class Sums
{
    public static void Step(float dt, ref Summed summed, BodyColumns body)
    {
        var sum = Vector128<float>.Zero;
        int i = 0;
        for (; i + 4 <= body.Rows; i += 4) sum += Vector128.Create(body.X.Slice(i)) * Vector128.Create(body.Vx.Slice(i));
        float total = (sum[0] + sum[1]) + (sum[2] + sum[3]);
        for (int j = i; j < body.Rows; j++) total += body.X[j] * body.Vx[j];
        summed.Total = total * dt;
    }
}
```

### The same bits on every route

Each operation is each lane's own IEEE operation, worked out the same way everywhere:
under .NET while you work (and in an export that uses .NET), as one WebAssembly 128-bit
instruction in a page, and as that instruction on NEON (Arm) or SSE (x86) in Fusion's
machine code. Fusion never fuses a multiply and an add into one rounding and never adds
in another order than the code's.

So a sum in lanes adds in the order it is written. Above, lane k adds rows 4t + k (rows
0, 4, 8, ... in lane 0), then the lanes are added as `(0 + 1) + (2 + 3)`, then the rows a
four did not cover, one after the other. That can end on another last bit than
`total += X[i] * Vx[i]` row by row; it ends on the same one on every route, because the
order is the code's.

The engine's tests hold every operation above, and this sum, to .NET's own results: on
both zeros, infinities, not-a-numbers, subnormals and the ends of `int`, over sixteen row
counts, as the module and as machine code for arm64 and x86-64. Which not-a-number a lane
holds is not compared: a step can never read a not-a-number's bits.

### What is refused, and what to write instead

What would differ from one processor to the next is refused with `CW100` at its line, on
the desktop too (`frost check`), so you learn it before you export. `transform.X[0] =
Vector128.Dot(v, v);` says:

```text
dots.cs:10: E0309: the script did not compile: CW100: `Dot` of a vector of floats (.NET adds the lanes in another order on each processor) is not in Fusion, the part of C# that runs with no .NET under it: `Vector128.Dot(v, v)`. Fix that line and save it again.
```

Write the order out instead: `var p = v * v; transform.X[0] = (p[0] + p[1]) + (p[2] + p[3]);`
compiles, and is the same number on every route.

- `Dot`, `Length`, `LengthSquared`, `Distance`, `DistanceSquared`, `Normalize` and `Sum`
  of floats: .NET adds the lanes in another order on each processor. Multiply, then add
  the lanes yourself in the order you choose, as the sum above does.
- `Lerp`, `FusedMultiplyAdd` and `MultiplyAddEstimate`: rounded once on some processors
  and twice on others. Write `a + (b - a) * t` or `a * b + c`.
- A lane that is not a written number (`GetElement(i)`): write the lane's number.
- Whole numbers divided: divide floats, or shift.
- A vector in a static field or in the `[State]` struct: keep the numbers there.
- A float's bits: `AsInt32` and its kin of floats, and floats mixed with bits where a
  not-a-number's own bits could decide a lane. `&` and `|` need a mask on one side,
  `AndNot` and `ConditionalSelect` a mask where they choose, `^` and `~` take masks only;
  a mask is what a compare gives, or masks put together.
- Anything else of `Vector128`.

Not yet in Fusion: `Vector2` and `Vector3`, `Vector128<double>`, `<long>` and narrower
lanes, `Vector64` and `Vector256` (WebAssembly's widest vector is 128 bits), writing a
`Vector4`'s field (`v.X = 1`), and a list's elements as a span. The engine has no vector
type of its own: .NET's are the way.

### Where it runs

- **In a page**: the module's vector instructions are WebAssembly's 128-bit SIMD, the
  same ones Fusion's loops four rows at a time already use.
- **On the desktop and phones**: Fusion's machine code when the project asks for it
  (`[csharp] fusion = "native"`), on NEON or SSE. Otherwise an export's C# is .NET's,
  compiled ahead of time, which runs the same types itself.
- **While you work** (`frost dev`, `frost run`): .NET.

C# that is not marked for Fusion runs these types under .NET without these rules
(`Vector128.Dot` compiles, and can differ between processors), and in a page its vectors
are worked one number at a time unless the project keeps .NET's SIMD
(`[csharp] web = "simd"`).

### Measured speed

Fusion's machine code for the step alone, against the same work in plain C (clang `-O3`,
no fast-math, no fused multiply-add). From the engine's benchmark game, 100,000 rows, on an
Apple M4 Max shared with other builds (load average 28 to 60, so rough), 10 December 2026:

| Loop | Fusion | plain C |
| --- | ---: | ---: |
| the sum above, four lanes by hand | 0.018 ms | 0.019 ms (the same four sums in the same order) |
| keeping things in bounds, four rows by Fusion without asking | 0.032 ms | 0.031 ms |
| the same, four rows by hand with `Vector128` | 0.037 ms | 0.031 ms |

- Where Fusion already goes four rows at a time, writing the vectors by hand gained
  nothing.
- A sum in lanes is what only writing by hand gives.

> **Limit.** No browser and no phone was timed.

## Loops on threads

`Parallel.For` is the engine's (`using Coldwave;`), with .NET's call shape. It runs a loop's
iterations on the engine's one pool of threads, the one the physics steps on, and gives the
same bits on 1 thread or 8:

```csharp
// a part's columns are handed in: a lambda cannot hold them
Parallel.For(0, body.Rows, body, (i, b) => b.Vx[i] = Swing(b.X[i], b.Vx[i]));
// anything a lambda can hold, such as an array
Parallel.For(0, heat.Length, i => heat[i] *= 0.99f);
// each element by `ref` (under .NET; not in Fusion yet)
Parallel.ForEach(sparks, (ref Spark s) => s.Move(dt));
```

The range is cut into at most 256 chunks by its length alone, whatever the number of
threads, and each chunk runs its rows in order. An iteration may write only its own row or
slot (`b.X[i]`, `a[i].Speed`, a struct's method on `a[i]`), its own locals and what it made
itself; methods of the script it calls are held to the same. Everything else is refused as
the script compiles (`CW111`), on every route, with what to write instead:

- a shared sum (`total += x[i]`): write each row's part into its own slot and add the
  slots after the loop in order, with a plain `for`. The order is then the code's;
- another row's element, a static field, a field of an object reached through a reference
  (two rows can hold the same object), or a list or object the loop did not make;
- reading another row of something the loop writes (`b.X[i] = b.X[i - 1]`): another
  column is fine (`b.X[i] = b.Y[i - 1]`);
- an engine call other than `Maths`, a delegate, a virtual or interface call, `lock`,
  and a `Parallel` inside a `Parallel`.

A loop that throws stops the step on the line of its lowest row that threw, on any number
of threads. `FROST_SCRIPT_THREADS=N` (1 to 8) says how many threads; left out, the machine's
cores up to 8. A page runs the chunks in order on its one thread, with the same result.

Fusion writes `Parallel.For` as the counted loop it is, the lambda's body in place, so the
module runs it on one thread with the same bits; Fusion's machine code taking such a loop
onto threads is a later step. `Parallel.ForEach` keeps a class on .NET for now (`CW100`).

`Task`, `Thread`, `ThreadPool`, .NET's own `Parallel` and PLINQ are refused in every script
(`CW111`): within a step, `Parallel.For` does what they would, the same on every machine;
across steps, a coroutine or [a job](csharp.md#jobs-async-and-await) waits on the game's clock.

Measured (`tests/csharp/parallel.rs`, `parallel_speed`, run by hand, release build, Apple M4
Max at load 59 to 65): 100,000 rows of 400 square roots each under .NET, 740 ms a step on one
thread, 433 on 2, 248 on 4, 155 on 8, the same checksum on each.

## Queries

A query over an array, a list or a string (`using System.Linq;`) is the one loop it means: no
enumerator, no delegate, and nothing made but the list or the array that is its answer.

```csharp
int near = foes.Count(f => f.Hp < 10f);
float held = crates.Where(c => c.Up).Sum(c => c.Weight);
foreach (Foe f in foes.Where(f => f.Hp <= 0f)) Fall(f);
```

`Where` and `Select`, with or without the item's place (`(x, i) => ...`), and at the end
`Count`, `Any`, `All`, `First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`,
`ToList` or a `foreach`. The answers, and how often and in which order a lambda is asked, are
.NET's.

- Write the whole query where its answer is. One kept in a name, handed on or given back
  is refused (`CW100`): .NET would run it again each time it is asked.
- Each lambda is a value written in the call: no statements, no method's name.
- A lambda, or the body of a `foreach` over a query, does not change a list of the same
  items.

## Exporting

Fusion needs, on the machine you export from:

- `frost` with C# (the `-csharp` download);
- the .NET SDK, version 10 or later.

The browser downloads no .NET.

1. Run `frost check game.toml`. It says, script by script, whether Fusion compiles it
   whole.
2. Export for the web and play it:

   ```sh
   frost export web game.toml --out web
   frost play web --port 8081
   ```

The export runs the same C# generator and checks the desktop does, then the engine's own
emitter, and writes one `game/compiled.wasm`. Each exported `.cs` file is replaced by a
description of the script, and your sources stay the source of truth.

> **Note.** On the desktop and on phones, Fusion's machine code is asked for
> (`[csharp] fusion = "native"`): it is a preview, not the default. By default an export
> compiles your C# ahead of time with .NET's Native AOT.

## While you work

`frost dev` and headless runs on the desktop go on running the marked class under .NET, so
debugging and live reload work as for any C# script. The web build is an export:
after changing a C# source, export again and reload the page.

## How far it reaches

Of the 35 recorded C# games the engine is tested with, 34 play as Fusion's machine code, each
to the checksum .NET recorded, through resets and seeks (counted on 24 December 2026, at r765).
They are small games, and for a large one Fusion is still a preview: `frost check` says how far
it takes yours.

## Known faults

Fusion is a preview, and some C# comes out of it wrong. `frost test --exported` plays your
game's recording in the exported game and names the first step that differs.

- A .NET method's arguments named in another order than its own, as in
  `text.Substring(length: 3, startIndex: 1)`, can give a wrong result with no error. Write
  them in the method's own order.
- Values in braces after `new Vector4` are lost. Give them to the constructor.
- Four numbers read from a `Slice` shorter than four are read past its end.
- A `static StringBuilder` in a class marked `[FusionCompile]` ends on another checksum than
  under .NET.
- In a coroutine, a field of a `Vector4` local, a local passed both as `out` and as a value,
  and one a `catch` leaves as it was can come out wrong after a `yield return`.

Under .NET, not Fusion: a maths call given a column directly, such as
`MathF.Cos(place.X[row])`, uses the operating system's maths, so its last digits can
differ from one system to another. Put the value in a local first.

## Measured

The engine's own measurements at 100,000 bunnies, the median a step, one run each:

| Run | A step |
| --- | ---: |
| The Fusion module alone, under Node | 0.257 ms |
| The Luau scalar step | 90.6 ms |
| C# on .NET, unoptimised IL (not Native AOT) | 39.8 ms |

> **Warning.** The machine was doing other work, so take them as rough. They time
> different things (the Node column has no world, scheduler or Luau boundary), so do not
> divide them into an end-to-end speed-up. Browser timing is not measured yet.
