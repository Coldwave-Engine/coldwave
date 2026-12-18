# Testing your C#

A game in C# is tested the way any .NET code is: with xUnit and `dotnet test`. A test
loads the real game with no window, presses its inputs, plays it some steps and asserts
on what it finds. `frost test` runs those tests beside the game's recorded run, so one
command proves the game. This page tests Swirl, the C# guide's sample.

::: assumes
A game with a C# script ([Gameplay in C#](csharp.md)), and the .NET SDK 10 or later.
:::

## Add the tests

In the game's folder:

```sh
frost add tests
```

writes `tests/` beside `game.toml`: `Tests.csproj`, the project `dotnet new xunit` makes;
`GameTests.cs`, a first test, which is yours to change; and `Coldwave.Testing.cs`, the
small client a test drives the game with. The client is the engine's: run `frost add
tests` again after you take a newer `frost`, and it is written again while your tests are
left as they are.

```sh
cd tests
dotnet test
```

runs them, as it runs any .NET project's tests, in your editor too.

## A test

Swirl's motes turn about the middle. This test plays a second and holds a mote to its
orbit, and another stops a mote and holds it still:

::: include examples/swirl-cs/tests/SwirlTests.cs

- `Game.Load("game.toml")` starts the game headless in `frost serve`, the engine's own
  session, so your C# runs exactly as under `frost run`. The file is found from the tests'
  folder upward. `using` ends it.
- `Step(n)` plays n steps of a sixtieth of a second. There is no clock: the same steps
  with the same input come to the same world on every run and every machine.
- The calls read like a script's: `Find`, `With`, `Has`, `Get`, `GetBool`, `GetText`,
  `Set`, `Spawn`, `Despawn`. `Hold("fire")` presses an input action until it is held again
  (`Hold("fire", 0)` lets go). `Kept("Score")` reads a field of the script's `[State]`
  struct. `Checksum` is the world's.
- What the engine refuses is thrown as `EngineError`, with its sentence.

## Fusion against .NET

A class marked `[FusionCompile]` runs under .NET while you work and as Fusion's code on
the web and in a native export. `Game.Load("game.toml", fusion: true)` plays the game both
ways at once, the second as Fusion's machine code, as a desktop export with
`fusion = "native"` ships it. Every input and write goes to both, and after every step the
two worlds must be the same to the last bit. The third test above does that for Swirl.
When they are not, the test fails at the first step that differs and names the value:

```text
FusionDiffers : after step 31 the game through Fusion is not the game under .NET: Transform.x of mote (e0.0) is 62.0 through Fusion and 62.5 under .NET
```

This is how the engine holds Fusion to .NET in its own tests. It needs wasm2c, which the
download with C# carries.

## One command

```sh
frost test
```

plays the recorded run and the shots, runs `dotnet test` in `tests/`, and puts both on
the game's line:

```text
game.toml: ok: 360 steps to run checksum 54a9323bf20c5d02; 3 C# tests passed
```

A failing test fails the game, with its name and message under the line. `frost test
--json` adds `csharp_tests` with the counts and each failure.

A test that reads the machine's clock or draws unseeded numbers (`DateTime.Now`, a
`Stopwatch`, `new Random()`) would pass on one run and fail on the next. `frost test`
builds the tests with the engine's rule against them (`CW105`), so such a line is refused
with what to write instead, as it is in a script.

## What is not here yet

- Components are read by name, as a script reads them: `Get(hero, "Health", "hp")`, not a
  C# type for each component.
- A test cannot call a script's methods directly: a script's code runs inside the engine,
  which hands it everything it uses, its sine included. Test it through the world.
