# csharp

Use when writing gameplay in C#, checking Luau API parity or preparing the .NET tools and platform build.

# Writing a game in C#

Write scripts in C#, beside Luau or alone, for every export.

`.cs` needs .NET SDK 10+ and `frost`'s .NET runtime (`-csharp` download or
`--features dotnet`). Desktop and phone exports use AOT; the web runs .NET, compiled
ahead of time when its tools are here. The templates are in Luau. The engine's source has
two of them in C# too, Vigil (arena) and Embers (3D): on the Luau recordings they match
bit for bit each step, apart from what each script keeps.

## A script

A whole script:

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

### Columns

`Step` borrows component columns, Luau's `each`, `has`, `get`, `set` through memory
(other operations use calls):

- Numeric and boolean spans: `transform.X[row]`.
- `Rows`, `Thing(row)`, `Row(thing)` (-1 if absent).
- `Slot` and `Row(slot)` for joins.
- Custom `{ f64 = 0.0 }` and `{ u32 = 0 }` lend `Span<double>` and `Span<uint>`.
  `World.Get`/`Set` carry both losslessly through double.
- Snapshots preserve bits. As for f32, equality and checksums canonicalize NaNs but
  distinguish signed zeros.

### `[State]`

`[State]` is kept under the script's world name, like Luau `state`: checksummed,
snapshotted, readable by `script.state`. It stores:

- `bool`, `int`, `uint`, `float`, `double`, `Thing`, `SoundLoop`
- `List<>` of the first five
- a struct of public fields of those five (kept as a table).

Statics, like Luau locals, are unsaved; `frost test --restore` finds gameplay effects.

### Static fields

A static field is a cache: build it again from the world and `[State]` when it is empty,
and empty it in `public static void OnRestore()`. That runs before the script next runs
after a put back (a restore, a seek, a rollback), and where a program that keeps its code
loads the game again, since scripts compiled ahead of time are loaded once:

- an exported desktop or phone game, whose player starts the game again when its screen's
  shape or insets arrive
- a web page's .NET at `frost.reset()` and a `frost.seek` back
- `frost` playing an exported game

There the static fields are as the game before left them, and `OnRestore` runs before
the script's `[State]` is made and before `OnScene`. Under `frost` with scripts compiled
now, every load is a new program, its static fields as written, and nothing is called.

> **Warning.** A static field `OnRestore` does not put back as a new program has it (a
> counter, a done flag) plays another game after a reset in an exported player than under
> `frost`, and `frost`'s tests on the game's folder miss it. Two things catch it:

- `frost check` warns of the field on its line (`W0317`): one that a method writes, that
  neither `OnRestore` nor a method it calls assigns or clears, that `OnScene` does not
  assign, and that no `Step` assigns or clears, itself or in a method it calls, before it
  names it.
- `frost test --exported GAME.toml` exports the game, plays its recording with the scripts
  compiled ahead of time, again after a reset and after seeks, and names the first value
  that is not the one `frost` has.

The static fields of a `[FusionCompile]` class are not caches: the world keeps them
(fusion-native.md, "Static fields").

When a script's writes land (in order, when `Step` returns), how work waits across
steps (coroutines) and loops on threads (`Parallel`): `frost reference csharp-flow`.

## The API against Luau's

- Each Luau call's entry shows its C# form beside it, with the library's own signature:
  `frost reference sound.play`.
- `frost reference csharp.calls` lists every call's C# form.
- Both are made from one table, which a test holds to all Luau calls and all public
  methods of the C# library.
- Fields (e.g. `Mesh.roughness`, 3D `Opacity.alpha`) use `World.Get`/`Set`, like Luau
  `get`/`set`, without rows.

Calls: World.Emit 52; NetHost/NetJoin/NetCancel/NetState/NetPlayer 53–57;
Bone/ScreenProject/ScreenRay 58–60; StreamLoaded/StreamHold 61–62;
InputPressed/InputReleased 67–68; Timer/Play/Tagged 69–71; Renamed 72;
FrameSafe/FrameBackground 73–74; Checksum 75; Resolve 76; SoundLoop/SoundLoopSet/SoundLoopStop 77–79; KeptList 80; Nav 81–83; Statics/StaticsBack 84–85; FrameFps/FrameScale 86–87. COUNT/Rust OPS length: 88.

### Tables of values

`Table` stores Luau table values at flat dotted paths:
`level.waves[1].count` becomes `Data.Get("levels/one.toml").GetNumber("waves.1.count")`;
`Count("waves")` is `#level.waves`. `Save.Set` accepts `new Table().Set("best", 120)`;
nest with paths too: `Set("best.time", 31.5)`.

### Clocks and chance

Clocks and unseeded chance fail compilation (`CW105` in `E0309`):

- `DateTime.Now`, `UtcNow`, `Today` (also `DateTimeOffset`)
- `Environment.TickCount`, `Stopwatch`
- seedless `new Random()`, `Random.Shared`, `Guid.NewGuid()`
- the machine's time zone (`TimeZoneInfo.Local`, a zone by its name, `ToLocalTime`,
  `DateTime.ToUniversalTime`, `DateTimeOffset.LocalDateTime`), which a web page's runtime
  is linked without.

Use steps/`dt` and `World.Random` for replay/rollback/cross-machine parity. Seeded
`Random` is allowed.

Text has one rule on every route (`frost run`, exports, browsers), .NET's invariant
globalization:

- with no `StringComparison`, `StartsWith`/`IndexOf`/`CompareTo`/`Sort` compare code
  units
- `ToUpper` is `ToUpperInvariant`
- numbers and dates are written the invariant way
- no culture can be made (`new CultureInfo("tr-TR")` throws).

### Numbers

- Luau `%` floors; C# takes the left sign: `-30 % 360` gives 330/-30. For 0–360 angles
  matching Luau bits: `a - Math.Floor(a / 360) * 360`.
- Clips are fields: Luau uses `set(arm, "Pose", "clip", "lift")`/`get(arm, "Pose", "clip")`;
  C# uses `World.Set(arm, "Pose", "clip", "lift")`/`World.GetString(arm, "Pose", "clip")`,
  or `Pose` spans.
- C# `Maths` matches Luau `math` bitwise; `Math`/`MathF` `Sin`, `Cos`, `Tan`, `Atan(2)`,
  `Exp`, `Log`, `Pow` are `Maths` (as delegates `CW110`). Under .NET a call given a column
  directly (`MathF.Cos(place.X[row])`) is still .NET's own: put the value in a local first.
  Other system maths: `CW104`; `[ThreadStatic]`: `CW106`.

A `float`/`double` cast straight to `byte`, `sbyte`, `short`, `ushort`, `char`, `nint` or
`nuint` is refused (`CW101`). Out of range C# leaves the result unspecified, and three
routes gave three (measured 6 Dec 2026, .NET 11): `(byte)300.7` is 255 on a desktop and 44
in a browser; `(char)70000.9` read as an `int` is 65535 on a desktop, 4464 in a browser
interpreted and 70000 compiled ahead of time.

- Write `(byte)(int)x` (low bits) or `(byte)Math.Clamp((int)x, 0, 255)` (nearest end).
- Straight to `int`, `uint`, `long` or `ulong` is the same on all three, also out of range,
  NaN and without end (a test holds it in Chrome).
- No `#pragma` turns `CW101` to `CW106` or `CW108` off, and a `[SuppressMessage]` that
  names one is refused itself (`CW107`).

A number's bits (`BitConverter`) are one pattern for any not-a-number (`0x7FF8000000000000`,
`0x7FC00000`, `0x7E00`) and exact otherwise, on every route: the engine points these calls
at `lib/NumberBits.cs` (CW110 refuses one taken as a delegate). `Math.CopySign` and
`MathF.CopySign` follow it: a not-a-number has no sign to copy, on every machine.

## What a call costs

`scripts/csharp-interop` builds offline (installed .NET SDK/NativeAOT package),
running JIT, Luau and exported NativeAOT three times: 8,192 operations/step,
20 warmup and 100 timed steps. Median whole-step time/8,192 includes loops,
state and deferred writes.

2 December 2026, a Mac on Apple silicon, macOS 26.5.1 arm64, SDK 11.0.100:
Rust `--release`, no debug info; unoptimised JIT scripts; Release NativeAOT.
The machine was doing other work; repeat on an idle one.

| Call (ns) | JIT before | after | NativeAOT before | after | Luau |
| --- | ---: | ---: | ---: | ---: | ---: |
| Get | 187.96 | 10.02 | 115.10 | 3.40 | 86.03 |
| Set | 242.65 | 251.76 | 151.56 | 153.72 | 98.96 |
| Find | 106.22 | 104.50 | 52.58 | 50.77 | 139.92 |
| Has | 122.91 | 9.33 | 73.00 | 2.89 | 61.19 |
| Sin | 15.56 | 15.56 | 6.49 | 6.15 | 46.75 |
| Lent column walk | 2.57 | 2.57 | 0.85 | 0.82 | unavailable |

Before: one process; after/Luau: three-process medians. Luau has no lent columns; get/set
walk: 200.00 ns/pair. JIT startup + first compiled-script load: 31.532/30.321 ms
before/after; first step: 2.639/0.718 ms. NativeAOT open/bind: 2.579 ms before (cached),
237.472 ms after (first open), then 0.789/0.799 ms; cache conditions differ. First step:
1.158 ms before, median 0.047 after. The player's Session loader loads the export without
a window. SDK compilation and window startup are excluded; CoreCLR startup for dotnet
project support is printed separately from NativeAOT open/bind.

Whole-call timings do not measure Ask,
crossing, string building, component/default lookup or world.get shares.

Managed write queue and Release play compilation, same machine and SDK:

| Whole-step Set (ns/call) | Before | After |
| --- | ---: | ---: |
| Desktop JIT | 268.94 | 24.49 |
| NativeAOT | 154.16 | 25.83 |

Before: one process; after: three fresh-process medians (JIT 23.77/27.74/24.49; AOT
25.95/25.83/25.69). C# world: `80419649848d5d94`. Buffering and Release compilation were
measured together. cs_events (20,000 calls/step, 240 steps, 5 warmup) preserves Send/Set
checksums `63eadd1510ccc1e7`/`192f9adfc3f1f612`. Initial script medians: Send 4.311→1.889
ms, Set 5.537→0.462 ms. Peak child memory including compiler descendants: 404/399→166/167
MB.

- Literal Get/GetBool/Has/Set names resolve into generated static sites before Step and
  per scene. Static constructors never call the engine.
- Computed names keep string lookup; typed reads share world columns; Set queues writes.
- Unknown literals report line/column even in unused branches.
- ABI v2 native stamps require rebuilding older exports. ABI v3 (14 Dec 2026): what a
  script's `[FusionCompile]` statics hold crosses after each step as its numbers' bits
  (`Calls.Hand`), kept by the world as `Data::Numbers` as Fusion's are, never written out as
  text; a library compiled for v2 is refused and compiled anew.
- NativeAOT imports `frost_get_number`, `frost_get_bool`, `frost_has`; JIT uses fixed
  table entries. Wrappers suppress GC transitions: these blittable calls read few values,
  never block or call managed code.

Not yet: separate-memory Mono is absent here. It needs three typed reads forwarded
through JS imports, first copying lent columns back. ABI v2: 21 entries; slot 20 drains
pinned records/UTF-16 arena. JS must copy both buffers to the player per drain, after
Step/Scene (including throws), and expose Drain. Single-module Mono AOT can later link
symbols directly.

## From another engine

- The names below stop compilation with the equivalent call and a working line; `Start`,
  `Update`, `OnCollisionEnter` warn (`W0315`).
- `frost add kit` gives a game `Vector3`, `Mathf`, `Quaternion`, `Color`, a clock,
  sequences and a view of a thing as libraries of its own: `frost reference kit`.

| Elsewhere | Here |
| --- | --- |
| MonoBehaviour, Start(), Update() | a static class with `OnScene(string scene, ref Game game)` and `Step(float dt, ...)` |
| Input.GetAxis, GetKeyDown, GetKey | `Input.Get("move_x")`, `Input.JustPressed("jump")`, `Input.Held("jump")` |
| Time.deltaTime | `Step`'s `dt` |
| Instantiate, Destroy | `World.Spawn`, `World.Despawn` |
| OnCollisionEnter, OnTriggerEnter | `foreach (Event e in Events.Read("contact_enter"))`, `"sensor_enter"` |
| StartCoroutine, WaitForSeconds | `Coroutine.Start(Open(door))`, `yield return Wait.Seconds(0.5f)` |
| Invoke | `World.Timer(2, "fire")`, then `Events.Read("fire")` |
| FindGameObjectsWithTag | `World.Tagged("enemy")` |
| Physics.Raycast | `Physics.Raycast(x, y, dx, dy, distance)`; `Physics.Linecast` for two points |
| SceneManager.LoadScene, PlayerPrefs | `Scene.Load`, `Save.Set` and `Save.Get` |
| AudioSource, animator.Play, ParticleSystem | `Sound.Play`, `World.Play`, `World.Emit` |
| Debug.Log, Random.Range | `World.Print`, `World.Random` |
| GetComponent, transform.position | `World.Get` and `World.Set`, or a component's columns |

Coroutines (`IEnumerator`, `yield return Wait.Seconds`): `frost reference csharp-flow`.

## Saving, errors, the debugger

- Saving `.cs` in `frost dev` swaps code, retaining world/`[State]`.
  Compile failure (`E0309`, with line) keeps old code. Every error of a compile is
  said with its file and line, ten at most (`frost check`: a line each).
- `frost check` writes a language-server project (`game.info`'s `csharp.solution`).
- Like Luau `print`, `World.Print` carries script/library file/line in `log.since`.
  Library errors include file/line, compiling and running. A library's `Step`, `OnScene`
  or `OnRestore` is a method like any other; a second `Step` in a script's own file is
  refused (`CW001`). `game.info`'s `csharp.scripts` reports `ahead`/`runtime`.
- `frost dap` starts as for Luau, attaches netcoredbg (PATH/`FROST_NETCOREDBG`;
  never installed by frost), relays editor requests. Symbols name original `.cs`
  breakpoint files; stops show .NET threads/stack/locals/expressions.
  Mixed Luau/C# debugging is refused.
  netcoredbg's `--interpreter=cli` hangs on frame-reading expressions (`print dt`,
  `print v.T`) at a stop, though `print 1+2` works: use an editor or `frost dap`.
  netcoredbg 3.2.0 on macOS ends (a crash in its `libdbgshim`) attaching to any program
  with a Metal device, the engine too: `frost dap` then refuses `configurationDone`, with why.

## Testing your C#

`frost add tests`: xUnit in `tests/`. `Game.Load("game.toml")` plays the game headless
(`Step`, `Hold`, `Get`, `Set`, `Kept`); `fusion: true` holds each `[FusionCompile]` class
to .NET every step (`FusionDiffers`). `frost test` runs them; the guide's "Testing your C#" has more.

## Shipping C#

`frost export desktop GAME.toml --out DIR` NativeAOT-compiles all C# into
`game/csharp/scripts.dylib`; the player needs no installed .NET.

- Scripts include project C# libraries, retain separate statics and freely named classes,
  sharing one runtime/engine host. Only system libraries link.
- The player rejects mismatched script/library/component stamps; re-export changed
  scripts. `frost run` also loads exported libraries, reports this, and recompiles
  mismatches.
- Every C# fixture recording matches NativeAOT and `frost` compilation.

A script is compiled on every route with the symbols the .NET SDK defines for a Release
build of the .NET in use: `NET`, `NET11_0`, `NETCOREAPP`, `NET5_0_OR_GREATER` up to
`NET11_0_OR_GREATER`, `NETCOREAPP1_0_OR_GREATER` up to `NETCOREAPP3_1_OR_GREATER`, `TRACE`
and `RELEASE`; never `DEBUG`. Code under `#if` on them plays the same under `frost`, exported
and under Fusion.

- Exports enable `IsAotCompatible`, trim/AOT analyzers. Compiler/analyzer warnings follow
  the library; fixtures and `Aot.cs` have none.
- Restore uses SDK folders only; compilation uses `--no-restore`.
- NativeAOT needs ILCompiler. Bundled SDKs (including Homebrew's `library-packs`/`packs`)
  need no downloads; otherwise `E0311` names the package. `frost export desktop ...
  --fetch` allows one nuget.org download into frost's cache.
- Web export puts .NET beside the player (web-page.md), compiled ahead of time when the
  tools `--fetch` gets once (389 MB) are here, interpreted otherwise
  (`FROST_CSHARP_AOT=0`, `[csharp] web = "interpreted"`). Marked for Fusion, below: no
  .NET.

### On a phone

`frost export ios`/`android` target `iossimulator-arm64`, `ios-arm64` (`--device`),
`linux-bionic-arm64`.

- Scripts form a shared library beside the player common to games using those parts: iOS
  `Frameworks/ColdwaveScripts.framework` (app-signed), Android
  `lib/arm64-v8a/libvenscripts.so` (NDK clang).
- No .NET workload; one extra ~28 MB runtime package,
  `Microsoft.NETCore.App.Runtime.NativeAOT.` + identifier. First export names it
  (`E0311`); `--fetch` caches it once.
- Both runtimes require 11.0.0 (SDK 11.0.1xx).
- C# Embers matches every recorded `frost run` world in iPhone simulator/Android emulator.

## Not yet in C#

- Multiplayer (`net.*`, `frost reference input`) refuses C# (`E0543`).
- Clocks and unseeded chance fail compilation (`CW105`).
- Cross-CPU C# Vigil parity needs x86_64 NativeAOT under Rosetta, whose
  package is not fetched yet: not run.

## Fusion: C# on the web

Any C# runs on the web: web-page.md. Fusion needs no .NET there:
`frost export web GAME.toml --out DIR` compiles scripts with `[FusionCompile]` on every
Step class, like Unity Burst's `[BurstCompile]`. A marked class:

```csharp
[FusionCompile]
public static class Swarm
{
    public static void Step(float dt, TransformColumns transform)
    {
        for (int i = 0; i < transform.X.Length; i++) transform.X[i] += 40f * dt;
    }
}
```

- Export uses desktop C#'s generator/semantic walk, then Coldwave's emitter.
- `game/compiled.wasm` and script descriptions replace exported `.cs`; project sources
  remain authoritative. Only export needs the SDK; browsers download no .NET.
- Every Step class needs `[FusionCompile]`; desktop checks marked classes too: unsupported
  code is `CW100` at its line.
- `[Fifth]` works until the next release, with warning `W0314` at its line.

WebGPU/WebGL2 instantiate before game startup in shared player memory (first 64 KiB
reserved). Steps borrow world columns/entity indices; booleans use hosted C# byte staging.
Kept fields use .NET world state with replay/restore. Schema checks precede calls; changed
fields need re-export. Checked index/arithmetic failures name script and C# line. Both
hosts run C# after Luau, in project order. Desktop dev/headless run marked classes under
.NET; desktop export uses NativeAOT. `frost dev --web` runs marked classes on .NET. Marked
classes may call the engine with literal texts (fusion-native.md, "Calls into the
engine"); run-time text to the engine, text results and `uint` state are `CW100`. Every
recorded parity-game world at steps 0–60 matches between .NET and Node running the export.

### Vectors (SIMD)

Unasked, Fusion runs a counted `for` over a part's rows (and `float`, `int` or `uint`
arrays read at the counter) four rows at a time with 128-bit instructions.

One row at a time instead, for any of: a call left a call (`Math.Sin`), a whole number
divided, another row (`x[i + 1]`), `long`, `double` or `bool` columns, spans, a value
carried between rows that is not a sum, `break`, `continue`, `throw`.

- A float sum `total += x` keeps the rows' order.
- `frost fusion inspect GAME.toml`, and the protocol's `fusion.inspect`, say why for each loop.
- There is no fast-math switch.

By hand, a marked class may write `Vector128<float>`, `Vector128<int>`, `Vector128<uint>`
and `Vector4` in locals, parameters, results and struct fields, each operation one
instruction: `+ - * / & | ^ ~ == !=`, shifts of whole numbers, and among others
`Create CopyTo GetElement WithElement ToScalar Zero One AllBitsSet Add Subtract Multiply
Divide Negate Abs Sqrt Floor Ceiling Round Truncate Min Max Equals LessThan GreaterThan
EqualsAll AndNot ConditionalSelect ConvertToSingle ConvertToInt32 ConvertToUInt32 As`.
`Create` and `CopyTo` take four elements of a column, array or span and stop the step
unless all four are there, as .NET throws.

A float sum in four lanes, in a Step given `BodyColumns body`:

```csharp
var sum = Vector128<float>.Zero;
int i = 0;
for (; i + 4 <= body.Rows; i += 4) sum += Vector128.Create(body.X.Slice(i)) * Vector128.Create(body.Vx.Slice(i));
float total = (sum[0] + sum[1]) + (sum[2] + sum[3]);
for (int j = i; j < body.Rows; j++) total += body.X[j] * body.Vx[j];
```

The same bits on every route: each lane's own IEEE operation under .NET, in a page's
WebAssembly and as NEON or SSE in Fusion's machine code, never fused into a multiply-add
or reordered. Lane k adds rows 4t + k, then (0 + 1) + (2 + 3), then the rest in order, as
written: perhaps another last bit than `total += x`, the same one everywhere. Tests hold
each operation and this sum to .NET, every bit but which not-a-number.

`CW100` refuses
`Dot`, `Length`, `Normalize` and `Sum` of floats (.NET's lane order differs by processor:
add them yourself, as above), `Lerp`, `FusedMultiplyAdd`, `GetElement(i)`, whole numbers
divided, vectors in statics or `[State]`, and a float's bits (`AsInt32`, `& | ^ ~` unless
a compare's mask decides). Not yet: `Vector2`, `Vector3`, `<double>`, `<long>`,
`Vector256`.

Every operation, the errors and the timings (this sum: 0.93 times plain C's
time): the Fusion guide, "Vectors (SIMD)".
