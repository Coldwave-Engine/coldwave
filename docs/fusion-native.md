# Fusion native: a game's C# as machine code, with no .NET

Fusion is the engine's own compiler for C#. On the web it has always written one
WebAssembly module that the page runs beside the player, with no .NET (docs/csharp.md,
"Fusion: C# on the web"). **Fusion native** takes the same module to a desktop and a phone:
`frost export` makes it into machine code, and the exported player calls that code each
step. **A game Fusion compiles whole ships it when it asks** (`[csharp] fusion = "native"`):
every export, desktop, iOS, Android and the web, then has Fusion's code and no .NET. **The
default is still .NET's** (below, "The default, and why"): the mechanism that makes it the
default for such a game landed on 9 Dec 2026 behind one line, which waits for
its speed to be measured. `frost dev`, `frost run` and `frost test` of a project are
unchanged and run the C# in .NET.

Landed 3 Dec 2026, "whole" by every method since 9 Dec. This page is the whole
of it: what an author types and sees, each stage with its files, the rule that the result
is the same everywhere and how it is kept, the one `unsafe` file, how to debug, what was
measured, what is not done, and why this way and not another.

## Why

- **No .NET in the game.** A game compiled ahead of time by .NET carries .NET's runtime
  in its library (`csharp/scripts.dylib` of the fixture game: 887,264 bytes on 4 Dec 2026). Fusion's
  library of the same game was 53,680 bytes, most of it the page alignment of an
  almost empty library. The site states these two from a measurement, not from this
  line: `scripts/site_facts` exports `fixtures/csharp/fusion` for the desktop with
  `FROST_FUSION_NATIVE=1` and `=0` and writes each library's bytes into
  `docs/site/facts.json` (`fusion`). For a large game it is the other way round as it
  is ("The open world's library after the size cuts").
- **One compiler's code everywhere.** The module a browser runs and the machine code a
  desktop runs are made from the same bytes, so a difference between the web and the
  desktop cannot come from two compilers reading the C# two ways.
- **Plain C at the end.** What is compiled for the target is C11 with no runtime library
  beside it, which every platform with a C compiler takes, consoles included (not tried).

.NET stays. It is the way that always works: any C# the game has, on any target. Fusion
takes only what it compiles whole, and a game is never stopped by Fusion.

## What an author types, and sees

One line in the project, for a game whose every C# script Fusion compiles whole:

```toml
[csharp]
fusion = "native"
```

or `FROST_FUSION_NATIVE=1` for one export. Then:

```sh
frost export desktop game.toml --out build
```

```text
Fusion compiled main.cs, sway.cs to machine code in csharp/fusion.dylib: 53,680 bytes, from a module of 1,292 bytes with 1 widened loops; no .NET is in this game (`[csharp] fusion = "dotnet"` exports it with .NET). The C it was made from is kept in /tmp/frost-csharp/fusion-native
```

**Whole** means whole: Fusion tries every method of the script and of the libraries it is
compiled with, marked `[FusionCompile]` or not, and each one the game may run compiles: all
that `Step`, `OnScene` and `OnRestore` reach, through however many calls (since 24 Dec 2026; a
library's method nothing calls, a vector's `GetHashCode` say, is run by neither and holds no
game back). One such method it does not compile, for any reason, leaves the game to .NET, as
it always was, and the export says which and why:

```text
.NET compiles this game's C#: Fusion does not compile all of it (judge.cs: 3 of 4 methods compile; `Judge.Step` (judge.cs line 12) has judge.cs line 14: a `string` made at run time ... is not in Fusion, ...)
```

Not asked, a whole game is .NET's, and the export says in one line that it could ship
Fusion's code and how. `frost check` says each script's way before any export:

```text
main.cs: whole: Fusion compiles all of it, so it could ship Fusion's code (`[csharp] fusion = "native"`); .NET's by default until Fusion's speed is measured
judge.cs: .NET's: Fusion does not compile all of it: 3 of 4 methods compile; ...
```

`frost check --json` says the same as data, for an editor or an agent: `routes`, one entry a
script, `{script, way, whole, why, said}`, where `way` is `"fusion"`, `"whole"` (it could ship
Fusion's code) or `"dotnet"`, `whole` whether Fusion compiles all of it, `why` the first method
it does not, and `said` the line above.

`fusion = "dotnet"` stays valid: .NET for every export of the game, desktop, phones and the
web, also on the web where a game whose every script is marked `[FusionCompile]` is
Fusion's module by default (as it always was); `FROST_FUSION_NATIVE=0` says the same for
one export. `fusion = "native"` is also what makes a mixed game's marked scripts Fusion's
(below). Every target (`desktop`, `ios`, `ios --device`, `android`, `web`) goes by the
same rule.

### The default, and why

Fusion's machine code is asked for. Since 4 Dec the copy through the door takes only what
the step uses, and through exported games Fusion's machine code is faster than .NET ahead
of time on both steps measured (below, "Exported, against NativeAOT"): 33.0 ms against 54.6
for 600 cheap steps, 292.8 against 502.8 for 600 heavy ones. The maintainers' word of 4 Dec was
to make it the default for a game Fusion has whole once a real game was; the open world (a
3D game in C# outside this repository) is, 832 of its 832 methods, and on 9 Dec its run
holds as Fusion's machine code. But measured on it (below, "The open world, Fusion against
.NET"), **Fusion's library was the larger download**: 7,469,912 bytes (1,942,679 with gzip)
against NativeAOT's 2,810,816 (1,253,497); after the size cuts of 10 Dec, 3,254,136 bytes
(1,188,291) against 2,810,864 (1,253,974) (below, "The open world's library after the size
cuts"). So the maintainers' word of 9 Dec: the mechanism
lands, and the default stays .NET's until the open world's speed (start to the first frame,
the median step) is measured. Making it the default is one line, `BY_DEFAULT` in
`crates/frost_cli/src/export/csharp.rs`; the tests ask for Fusion while it is false and ask
nothing once it is true (`tests/fusion_native.rs`, `by_default`). Reading the columns in
place was measured and not taken: the maintainers chose to keep the compiled code sealed in its
buffer ("Columns in place: measured, and not taken").

| Target | The game's code is | The player finds it |
| --- | --- | --- |
| `desktop` (macOS; Linux is written and not tried) | `game/csharp/fusion.dylib` (`fusion.so`) | beside the game, where .NET's `scripts.dylib` goes |
| `ios`, `ios --device` | `NAME.app/Frameworks/ColdwaveFusion.framework/ColdwaveFusion` | as a framework of the app |
| `android` | `lib/arm64-v8a/libvenfusion.so` in the apk | beside the player in the apk |
| `web` | `game/compiled.wasm` | the page instantiates it |

In the exported game each `.cs` file is replaced by a short description (which script of
the library it is, what it is lent, what it keeps). The project's own files are not
touched.

`frost run --headless build/game/game.toml` plays the exported game and says how:

```text
frost run: main.cs ran as Fusion's machine code, from the game's csharp/ folder
```

`game.info` over the protocol says `"fusion"` for such a script (`"ahead"` for .NET ahead
of time, `"runtime"` for .NET's runtime).

### Which games

**Fusion compiles every method of every C# script of the game** (`CsharpHost::
fusion_verdicts`: the export's walk, `Fusion.Export.cs`, tries every method and writes
`verdict.txt`, kept by what it was made from): whole, and Fusion's on every target when
asked (on the web also when every script is marked, as before). A class marked
`[FusionCompile]` is held to Fusion where it is written (what it has outside Fusion is an
error in `frost check`, as before); a game needs no mark to be whole. **Some scripts are
whole and some are not**: .NET's whole, by default. A mixed game, by script ("Mixed games"),
is asked for: `FROST_FUSION_NATIVE=1` or `[csharp] fusion = "native"` makes its scripts
marked `[FusionCompile]` Fusion's machine code on a desktop, and its others .NET's,
compiled ahead of time beside them, in a player that opens both:

```text
Fusion compiled spawn.cs, tally.cs to machine code in csharp/fusion.dylib: 66,304 bytes, from a module of 7,735 bytes with 0 widened loops; judge.cs stays .NET's, compiled ahead of time beside it (`[csharp] fusion = "dotnet"` exports it with .NET). The C it was made from is kept in ...
compiled judge.cs ahead of time into csharp/scripts.dylib: 903,792 bytes, one library with no .NET under it
```

On a phone a mixed game is .NET's whole, with one line that says so (`a game with scripts
of both kinds goes to a phone with .NET`).

**On the web** a mixed game is .NET's whole in the page, as before, unless asked:
`FROST_CSHARP_WEB=mixed frost export web ...` makes the marked scripts Fusion's module in
the page (`game/compiled.wasm`, their descriptions in place of their C#), publishes the
others for .NET's runtime beside the player as before, and takes the player with both
doors (`csweb,fusion`). What Fusion cannot compile of a marked script leaves the whole
game to .NET, with one line. **Written, and not run: that is why it is asked for.** The
page's two loaders, the export and the host's order are each held alone by the tests
below, but the mixed page itself needs .NET's three packages for a browser, which the
machine this was built on has not. `a_mixed_game_plays_its_recording_in_a_browser_as_on_a_
desktop` (`web_csharp.rs`) is its test and runs where they are; once it has passed there,
making it the default for a mixed game is one line (`export/csharp.rs`, `fusion`).

### When it falls back to .NET, and how you know

Fusion compiles the whole game and its machine code cannot be made here, or .NET is asked
for: the export prints **one line** and compiles the game with .NET exactly as it did before
Fusion native landed. Never silently.

```text
Fusion compiles all of this game's C#, and .NET compiles it this time: REASON
```

| REASON | When |
| --- | --- |
| `there is no wasm2c 1.0.42 here (...): it comes with the download with C#, or name one with FROST_WASM2C` | no wasm2c: a checkout whose machine has none |
| `` `PATH` is wasm2c 1.0.41 and Fusion compiles a game's code with wasm2c 1.0.42 ... `` | another version |
| ``there is no C compiler here: install Xcode's command line tools (`xcode-select --install`)`` | a Mac with no command line tools |
| ``there is no C compiler here (`cc` did not run): install clang or gcc, or name one with CC`` | Linux with none |
| `Xcode's iphoneos SDK is not here ...` / `the Android NDK's compiler is not at ...` | a phone's tools |
| `` `[csharp] fusion = "dotnet"` in the project asks for .NET `` | the author asked |
| `FROST_FUSION_NATIVE=0 asks for .NET` | the author asked, for one export |
| `Fusion's machine code is not made on this system yet ...` | Windows |
| `the C compiler refused the game's code (it is kept in ...)` | should not happen; send us the folder |

After the line, the export goes on as a .NET export: `compiled main.cs ahead of time into
csharp/scripts.dylib`, the `.cs` files are in the game, and `frost run` of it says `ran
compiled ahead of time`.

**A machine with no C compiler**: the line above, and .NET. **An export from a downloaded
release**: the download with C# (`coldwave-VERSION-SYSTEM-csharp`) carries `fusion/wasm2c`
beside `frost` and a desktop player that opens both kinds of library, so the export asked
works with nothing built and nothing fetched if the machine has a C compiler; with
none, the line above and .NET. The plain download cannot export C# at all (E0482), as before.

An exported game whose library is missing or is not ours does not crash. It stops with a
sentence:

```text
E0302 main.cs: the game has no `csharp/fusion.dylib`, its C# compiled by Fusion for this machine, which it is played with here: export it again with `frost export`
```

## The pipeline, stage by stage

```text
game's .cs ──1──▶ trees ──2──▶ game.wasm ──3──▶ game.c, game.h ──4──▶ fusion.dylib ──5──▶ the player's step
```

| | Stage | In | Out | Where it is |
| --- | --- | --- | --- | --- |
| 1 | the walk | the game's C#, checked by the .NET SDK's compiler | Fusion's trees: typed expressions, one function a method | `crates/frost_script/dotnet/` (the generator), `crates/frost_script/src/csharp/fusion.rs` |
| 2 | the emitter | trees | `game.wasm`: one module, its loops four rows at a time where they can be, and a description a script | `crates/frost_script/src/fusion/` |
| 3 | wasm2c 1.0.42 (WABT) | `game.wasm` | `game.c`, `game.h`: plain C, one C function a WebAssembly function | `Machine::c_of`, `crates/frost_script/src/csharp/machine.rs` |
| 4 | the target's C compiler | `game.c`, `door.c`, `wasm-rt.h`, `simde/wasm/simd128.h` | the library | `Machine::build`, same file |
| 5 | the door | the library, the world's columns | the step | `crates/frost_script/src/fusion_native.rs` (the call), `fusion_room.rs` (the memory), `fusion_host.rs` (the scripts) |

Stages 1 and 2 are the web export's, unchanged: the module is the same bytes on every
target. Stages 3 and 4 run in `FROST_CACHE/frost-csharp/fusion-native/` (the system's
temporary folder when `FROST_CACHE` is not set), and **everything is kept there** after the
export: `game.wasm`, `game.c`, `game.h`, `door.c`, the two headers. `frost export` (in
`crates/frost_cli/src/export/csharp.rs`, `fuse`) runs all of it before it chooses a
player, so that whatever fails leaves the export to .NET.

What `frost` carries for stage 4, built into it as text (678,731 bytes in a `frost` with
C#): `door.c` (ours, 96 lines), wasm2c's `wasm-rt.h` (WABT, Apache-2.0) and simde's
`simd128.h` (MIT), which gives WebAssembly's four-row instructions as NEON on Arm and SSE
on x86. wasm2c itself is a separate program: `FROST_WASM2C`, else `fusion/wasm2c` beside
`frost` (a download), else `wasm2c` on the `PATH`; held to version 1.0.42 because the C it
writes is what is compiled and proved.

The flags, one list for every target (`FLAGS` in `machine.rs`):

```text
-std=c11 -O2 -DNDEBUG -DWASM_RT_MEMCHECK_BOUNDS_CHECK=1 -ffp-contract=off -fno-fast-math -fvisibility=hidden -fPIC -w -Wl,-x
```

(`-Wl,-x`: the library keeps no name but the door's.) Then, with Apple's clang,
`-Xclang -fno-split-cold-code` ("Checks proved away, never dropped"); and the target's
own: `-arch arm64 -mmacosx-version-min=11.0 -dynamiclib` on a Mac,
`-target arm64-apple-ios14.0[-simulator]` with the SDK for iOS, the NDK's
`aarch64-linux-android26-clang -shared -Wl,-z,max-page-size=16384` for Android.

### What an export keeps, and what it does again (15 Dec 2026)

An export of a game in C# does each stage only for what changed, each result kept in
`FROST_CACHE/frost-csharp/` under a key of everything it is made from (`csharp/kept.rs`, one
mechanism for every route):

| Stage | Kept by | Where | After one script changed |
| --- | --- | --- | --- |
| the .NET load (each script compiled and loaded, its `OnScene` run) | every file the load read, each folder it listed, each file it looked for and did not find, the export's arguments, `FROST_*`, `DOTNET_*` and the other variables a load reads, the `dotnet` on `PATH` and every `global.json` from the game's folder up, this `frost`; the record holds the SDK as the last real load found it (each path's size and time, each folder's names) | `loads/kept/` | the game is loaded under .NET again |
| the walk | the script, its libraries, the schema, the walker and the generator | `host-*/fusion/kept/` | that script is walked, by a walker that stays |
| the emitter | every script's trees in order, the schema, the route, this `frost`'s bytes (`csharp/emitted.rs`) | `fusion-emit/kept/` | the whole module is emitted again: what was read of each script and folded in it at once with the others |
| wasm2c and the library | the module, whose each function is, the compiler with every argument and its version, this `frost` (`units::Before`) | `fusion-native/modules/` names a folder of `fusion-native/c/` | the whole module is written as C again, and our changes to it made in each function at once |
| a unit's object (`door.c`'s too) | the unit's C, every header it includes (`split.h`, `game.h`, `wasm-rt.h`, `simd128.h`), the compiler and its arguments | `fusion-native/objects/` | that script's unit and a shared unit whose function changed |

The load is kept since 15 Dec 2026 (`csharp/recall.rs`, `frost_remote`'s `session/recall.rs`):
what an export reads of the scripts is their texts, for the walk, and what the load said, its
warnings; nothing it exports comes from the world a script's `OnScene` left, which a test holds
(`tests/kept_load.rs`, every value an export reads, `Session::read_by_export`, the same from a
real load as from one with no script run). So an export that succeeded keeps those answers, and
the next export with the same key loads no script under .NET (a game exported as Fusion's code
starts no .NET at all) and says that the game is unchanged since its last export. A game whose
load would be refused is never exported from a record: a record is kept only after a load that
succeeded, of the same texts and files. The SDK is found with no process started: the key has
`DOTNET_*`, `PATH` and the `dotnet` found on it, and every `global.json` from the game's folder
up; the record has the SDK as the last real load found it (its program, compiler, reference
assemblies and the engine's compiled C#, and the folders of SDKs, hosts, packs and runtimes it
chose from), each path's size and time or each folder's names, and any that moved is a miss. An
export that has .NET compile the scripts ahead of time (the default route) starts the SDK for
that compile alone, which reads the scripts' texts and is kept as before; no script is loaded
or run. To load for real, remove the folder `frost- csharp/loads` of the cache;
`FROST_CSHARP_RECALL_CHECK=1` loads for real beside every record taken and fails on any
difference (the gate's `exported` stage runs so).

Twins are written once (below, "Twins written once"), and the C is cut into units by owner
(below, "Units of C"); a unit is named by its script's file or by its content, never by its
place, so the same game makes the same files: an export is the same bytes run to run (the
module, every unit and the library; checked on a kernel with two empty caches and on 50
scripts). A result is used again by any program sharing the cache; each is touched when it is
used and taken away whole (renamed away, then removed), so a reader finds all of it or none
and makes it again, never an error; every result used in the last hour is kept whatever the
count, and past that the most used last (128 a route, 16 folders of C, 2,500 objects).

Measured on the bench of 50 scripts (`benches/bigcs/make.py`), a debug `frost`:

| Export | Before (13 Dec) | Now | Load |
| --- | --- | --- | --- |
| first, empty cache | 66.6 s, peak 3.23 GB | 22.7 s, peak 0.48 GB | under 40 |
| again, nothing changed | 7.9 s (emit 2 to 4 s, wasm2c 0.4 s) | 5.3 s wall, 3.5 s CPU: emit 0.04 s, no wasm2c, no compiler | 140 to 177 |
| one line of one script changed | 56.9 s (C 48 s) | 17.3 s wall, 7.7 s CPU: emit 6.0 s, wasm2c 0.75 s, 2 of 57 units 1.3 s | 154 to 160 |

And on 300 scripts, the first measured through Fusion (before 15 Dec its export went to
.NET: 661 s wall, 1,942 s of CPU, a peak of 4.15 GB, load 39 to 67):

| Export | Wall | CPU | Peak | Load | Where the time went |
| --- | --- | --- | --- | --- | --- |
| first, empty cache | 387 s | 184 s | 2.07 GB | 53 to 56 | walk 160 s, emit 88 s, wasm2c 2.1 s, 307 units 12.9 s |
| again, nothing changed | 37 s | 18 s | 0.47 GB | 56 to 86 | emit 0.37 s, nothing compiled |
| one line of one script changed | 81 s | 71 s | 2.41 GB | 59 to 36 | emit 57 s, wasm2c 2.4 s, 2 of 307 units 5.1 s |

The module is 5.8 MB, its C 83 MB, the library 6.7 MB; the link alone (the door and 307
objects) takes 0.1 s. The emitter was the cost that grew faster than the game: 3 s at 50
scripts, 57 to 88 s at 300, and an edit paid it whole.

Later the same day the emitter became linear (each a cause of its own, the module byte for
byte the same on every game Fusion compiles whole): the classes of the module were told
again for each script's kept fields; every struct was found by a search of all of them
(`Module::structure`, `fusion/named.rs`, now finds it in one look); and a module that asks the
engine was written twice. The emit alone, the walk kept, a debug `frost` at loads of 10 to 21:
300 scripts 48 to 61 s before, 6.3 to 7.0 s after; 50 scripts 2.2 s, then 1.0 s: about a
second for each 50 scripts. And a text changed in one script recompiled almost every unit,
because the module had one data segment, laid out by first use, whose offsets and length
wasm2c writes into every copy: now each script's texts are in a segment of their own (and
what no script owns in one more), so the edit recompiles that script's unit alone. `frost
export` also loaded the game twice (once more for the costs it prints): now once.

What an edit cost then (debug `frost`, wall and CPU, units of C compiled):

| Export | 50 scripts (load 41 to 55) | 300 scripts (load 37 to 79) |
| --- | --- | --- |
| nothing changed | 3.6 s, 2.6 s CPU | 14.4 s CPU (wall set by the load) |
| a constant changed | 8.7 s, 5.2 s CPU, 2 of 57 | 37.5 s, 29.9 s CPU, 2 of 307 |
| a text changed | 11.5 s, 4.6 s CPU, 1 of 57 | 44.9 s, 30.7 s CPU, 1 of 307 (was 301) |
| a call added | 6.2 s, 4.2 s CPU, 1 of 57 | 61.6 s, 30.2 s CPU, 1 of 307 |

Since 23 Dec 2026, 50 scripts, a release `frost`, each edit another number in one
method; the loads were not the same, and the second column's was the higher:

| | Before (load 30 to 40) | Now (load 84 to 112) |
| --- | --- | --- |
| Fusion's compile, nothing kept | 39.9 to 41.9 s | 9.0 to 11.5 s |
| the walk of it | 26.6 to 28 s | 4.7 to 6.0 s |
| an edit, saved to a new library | 7.5 to 12.1 s | 1.2 to 2.4 s |
| nothing changed | 588 ms | 66 to 79 ms |
| emitter, wasm2c and our changes to the C, instructions | 24.5 G | 11.3 G |

The times are not settled. A later run the same evening, at loads of 57 to 89 and with 6.8 of
7.2 GB of swap used, took 30 s from nothing and 5.7 to 9.3 s an edit, of another line of that
script. wasm2c, the same program on much the same module, took nearly four times as long there
too (a median of 550 ms an edit where it had been 145), which points at the machine; only a
quiet one can say. The instructions do not depend on it.

What it was, each held to the same module and the same C, byte for byte, over the 48 project
files with C# of the tree: the walker's .NET kept one heap for every core and counted calls to
compile them again (`WALKER_HAS` in `csharp/fusion.rs`); a key was made of files written for it
(now from memory, a tool's file read once while its length and time stay); a tree that was
only read was made again to read it (`each` in `fusion/rewrite.rs`); the scripts were read,
folded and their C changed one after another (`at_once.rs`); and `door.c` was compiled with
every link. How long each part takes is on record in every program: the spans `compile.walk`,
`compile.emit`, `compile.c` and `compile.dotnet`, each with its parts under it, and the counter
`compile.units`.

A long script's edit compiles the changed method's C alone ("Units of C"): Vigil's one script is
1.4 MB of C, 0.95 s of one core, its largest method half of that. The code is as fast: a step of
Vigil is 154.5 thousand instructions cut and 154.3 whole, where two runs of one library differ by
2 %; and the benchmark game's one script that a trial cut counted no more in any of its fourteen
rows (a tape of it, 0.06 to 2.9 % fewer), every byte the same. Scripts under that size stay
whole: cut too, the first compile of the 50 took a fifth more of every core, for a tenth of a
second an edit.

At 1,000 scripts (the same `frost`, loads 29 to 57): the first export completes through
Fusion in 997 s of wall and 487 s of CPU, at a peak of 5.5 GB (the walk 714 s, the emit 47 s,
wasm2c 23 s, 1,007 units 102 s; the module 19.4 MB, its C 274 MB). Nothing changed: 48 s,
38 s CPU. A constant changed: 110 s, 104 s CPU, 2 of 1,007 units; a text: 182 s, 112 s CPU,
1 unit; a call added: 134 s, 88 s CPU, 1 unit; a peak of 7.9 GB for each of them. What an edit
pays at this size is the whole module emitted again (33 to 102 s of wall at these loads) and
written as C again (7 to 12 s): what to keep per script is the next step. The kept C takes
disk: each folder of it holds `game.c` and the same C again as units (261 and 369 MB at 1,000
scripts, 83 and 83 MB at 300), and four exports of four edits kept 2.7 GB.

What is left of an unchanged game's export is outside Fusion: the game loaded under .NET to be
checked (each script's `OnScene`), the player found kept and copied, the pack. What a changed
script still redoes is the emitter's whole module and wasm2c's whole file: to keep them per
script, the emitter would need each script's functions in a module of their own and the
shared functions (the library, the runtime) linked across them, which the twins' fold and the
door (one module, one memory) do not have today.

### Many scripts (15 Dec 2026)

One module holds every script of a game, whatever their number. Until 15 Dec 2026 it held 63
at most: the door's `frost_count` wrote the count as one byte, a game of 64 scripts or more
was refused, and its export went to .NET with one line said (a game of 300 scripts: 661 s,
4.15 GB at its peak, a folder of 110 MB, where Fusion's export takes a fraction of that).
The count is now a whole number of any size, and so is the number of data segments (one a
script and one more; V8 and SpiderMonkey take 100,000). What bounds a module now is what a
browser takes of one function (7,654,321 bytes of code): the door's step tests the script's
number once for each script before it, so its body grows with the scripts, and so does the
collector's (`#collect`). `frost_cli`'s `tests/fusion_many.rs` exports games of 64, 65,
127, 128, 129 and 300 scripts and holds each run to .NET's checksum.

## The same result everywhere

The engine's promise is that a recorded run comes to the same checksum on every machine.
For a compiled step that means: the bytes it leaves in the world are the same under .NET's
runtime, .NET ahead of time, a browser's WebAssembly, and this machine code on Arm and on
x86. Three things keep it.

**1. Nothing that lets a compiler change a result.** `-O2`, never `-O3` or `-Ofast`; no
fast-math; `-ffp-contract=off`, so a multiplication and an addition are never fused into
one instruction that rounds once where another processor rounds twice; no `-march` or
`-mcpu`, so the code is the target's baseline and does not depend on the machine that
exported it. A unit test holds the list to this (`the_flags_forbid_what_changes_a_result_
and_ask_for_no_processor`).

**2. One not-a-number.** This was the open finding of the spike, and it is solved.

- *What was seen*: the same C compiled for the same module left `ffc00000` where node left
  `7fc00000`: the same not-a-number with the other sign.
- *The cause, in two parts*. Which not-a-number an operation makes is left open by IEEE
  754 and by WebAssembly. (a) An optimiser may use that: clang at `-O1` and above rewrites
  `-f + a` as `a - f`, `e - -d` as `e + d` and `d * -1` as `-d`, all correct for numbers,
  and the processor then hands back a not-a-number of the other sign. (b) The processors
  differ with no optimiser at all: a not-a-number made from nothing (`0/0`, `inf - inf`,
  `inf * 0`) is `7fc00000` on Arm and `ffc00000` on x86, at `-O0` too. A test compiles
  three lines of C for both and holds exactly that
  (`the_not_a_number_a_processor_makes_from_nothing_has_another_sign_on_x86`).
- *So it was never only Fusion's*. Part (b) is true of .NET as well: its compilers use
  the same instructions, so a C# step .NET runs has always left Arm's not-a-number on
  Arm and x86's on x86. The checksum hid it. The rule below fixes .NET's bytes too.
  (.NET itself was not run on x86 here: this machine has no x64 .NET.)
- *Flags do not fix it*: strict floating-point flags stop two of the three rewrites and
  not the first, and nothing makes x86's own not-a-number positive.
- *The fix is a rule of the world, not of a compiler*: **after a compiled step, every
  not-a-number in a `float` or `double` column the script may write is the one quiet
  not-a-number** (`7fc00000`; `7ff8000000000000` for a `double`), and so is one in what
  the script keeps. A column the script only reads is left as it was, to the bit. Every
  host applies it: .NET's two and .NET on the web (`Lent::give_back` in
  `crates/frost_script/src/lent.rs`), Fusion on the web (the same code), and this door
  as it copies the columns back (`fusion_room.rs`).
- *Why the bytes matter, when the checksum already read every not-a-number alike*
  (`frost_core::data::bits32`; no recorded checksum moved). Outside a step the bits can
  be read, and then two machines that agree on every checksum stop agreeing:
  - **Luau** has `buffer` and `string.pack`: `buffer.writef32` of a field's value and
    `buffer.readu32` of it give the sign and the payload, and a script can branch on them.
  - **A moment as bytes** (`frost_core::bytes`: what a rewind keeps and what goes to
    another machine) writes a float as its bits, so two machines' moments of the same
    world differed byte for byte.
  - **The network**: peers play the same steps and are held to the same world by its
    checksum, which reads them alike, so play was not broken by this; a world sent as
    bytes carried the sender's bits.
  - A save as text does not: it writes every not-a-number as `nan`.
- *Why one pass after the step is enough*: inside a step, in what Fusion compiles, the
  sign and payload of a not-a-number cannot turn into anything else. This is held, not
  argued: **every function Fusion writes is checked against a list of instructions
  before a module is made** (`crates/frost_script/src/fusion/emit/held.rs`), and an
  instruction that could see them (`copysign`,
  a float to a whole number that traps instead of saturating, taking a lane out of four
  rows) is not in the list, so emitting one fails the export and every test that
  compiles a module. The casts of bits Fusion does write are its own remainder for
  `%` on floats and on doubles, the engine's text (of a double it has already found to be
  a number) and the engine's reading of a number's bits (of one it has found to be a
  number, "Reading the bits" below); a game's trees may not have one (`game` refuses it, with a test), and
  each remainder is held in node to answering a not-a-number for every not-a-number of
  either sign and any payload, on either side (342 pairs of floats and 342 of doubles,
  folded into its caller and not).
- *Reading the bits.* A game may read a number's bits (`BitConverter`), on every route by
  the engine's rule: the one not-a-number's pattern for any not-a-number (`0x7FC00000`,
  `0x7FF8000000000000`, `0x7E00` for a `Half`), the exact bits for every other value, and
  a number made of bits is those bits (docs/csharp.md says it in one paragraph). In Fusion that is the engine's
  `lib/NumberBits.cs`, which the walk compiles in place of `BitConverter`'s method of the
  same name (`Handles.cs`, `Redirects`), and whose cast of bits is the engine's own trees
  (`prelude.ir`), so a game's own trees still never cast bits and the one pass after the
  step stands. A not-a-number written into the world another way (Luau's `world.set`, a C#
  `World.Set` by handle) is not a lent column and keeps the bits it was given; Luau makes
  `0/0` with the processor's sign too. That is as it was.
- *Which columns a script may write*. A step is lent every column of a component as a
  `Span` it can write, so the engine has to be told. The C# generator finds it from the
  script's syntax (`crates/frost_script/dotnet/Written.cs`): a field is only read when
  every place the script and its libraries name it is `part.Field[i]` used as a value,
  `part.Field.Length`, or `Vector128.Create(part.Field.Slice(i))` with .NET's own
  `Vector128` (four rows read; since 18 Dec 2026). Anything else (`var xs = part.Field`, a `ref`, handing it to
  a method, a range) makes it one the script may write; it goes by names, so it errs
  towards writing and never the other way. The same list goes to every host: under
  .NET with the script's entry, and in a Fusion description as a line `writes PART
  PART.FIELD ...`, so the hosts cannot disagree. The export refuses a module whose
  trees write a column the list has not.
- *The cost on the .NET route*, which gained a pass it did not have. Measured with
  `frost bench` on a release `frost`, five alternating rounds with and without the pass,
  the same checksums both ways, all ROUGH (load 14 to 21):

  | game, under .NET's runtime | the C# scripts, a step, without | with | the whole step |
  | --- | ---: | ---: | ---: |
  | the bunnies at 100,000 rows (four `float` columns written) | 313.7 µs | 341.0 µs (+27, +8.7%) | 39 ms (+0.07%) |
  | The open world (31 components lent, 1,704 steps) | 1,255.5 µs | 1,261.5 µs (+0.5%; a second run: 1,368 and 1,323) | 1.6 ms |
  | A 2D game in C# (1,001 steps) | 2.83 µs | 2.92 µs (a second run: 3.00 and 3.00) | 35 µs |

  That is about 7 microseconds for each 100,000-row `float` column a script may write,
  and nothing measurable in the two games. A column is only read unless it has a
  not-a-number that is not the one already; only then is it taken for writing. Through
  the door and in a page's Fusion the rule costs nothing more than the copy.

**3. One changed function in simde.** Proving the gate found a second difference, on x86
only: simde 0.8.2's SSE code for WebAssembly's `i32x4.trunc_sat_f32x4_u` (C#'s `(uint)x`
on a `float`, four rows at a time) gave 2,147,483,648 for every value from 2^31 up to
2^32, where WebAssembly gives the value. Its NEON code is right, so Arm never showed it.
The function is corrected in our copy (`crates/frost_script/simde/simde/wasm/simd128.h`,
marked `COLDWAVE`, the only change in that file) and the test below holds it.

### The proof

| What | .NET runtime | .NET ahead of time | node | web player (Chrome) | machine code, arm64, shipped flags | the same C for x86_64, under Rosetta |
| --- | --- | --- | --- | --- | --- | --- |
| The six kept modules (`sim`, `sim2`, `all`, `step`, `wide`, `sim3`): 26 entries, 480 runs each, every word of the columns and of what is kept | `all`: 4 hashes; trees of `all`, `step`, `wide` walked by .NET | not run | the reference | not run | equal | equal |
| The recorded game (`fixtures/csharp/fusion`, 60 steps): every byte of every column, every step | the reference | run checksum `91112d07b43d36d8` | equal, every step | WebGPU and WebGL2: world `56159e4751562277` at step 60 and the run checksum, both equal | equal, every byte, every step | 123 calls replayed: every byte equal |
| The bunnies (`demos/bunnymark-fusion`, 360 steps) | the reference | run checksum equal | not run | not run | equal, every byte, every step | 362 calls replayed: every byte equal |
| The third game's own run (`sim3`, 600 steps over 100,000 rows) | `dea9f340e84da7bd` | `dea9f340e84da7bd` | `dea9f340e84da7bd` | not run | `dea9f340e84da7bd`, in place and through the door | not run |

"Equal" for the six modules means every 32-bit word, with a float that is not a number
read as the one not-a-number (the rule above); for the two games no not-a-number occurs
and the bytes are compared as they are. x86_64 was run under Rosetta on an Apple M4 Max;
no Intel or AMD processor was used.

The tests that hold it, all in `scripts/verify`'s C# stage:

- `machine_code_leaves_what_node_leaves_on_this_processor_and_under_rosetta`
  (`crates/frost_script/tests/fusion_oracle/harness.rs`, with `native.c` and `words.mjs`):
  **fails if the generated code's results differ from node's.**
- `recorded_worlds_match_dotnet_and_the_native_door_to_the_last_bit_at_every_step`
  (`crates/frost_remote/src/session/fusion.rs`): .NET against the door inside the engine,
  and the fixture's 61 kept checksums.
- `every_game_fusion_has_whole_exported_to_the_desktop_is_machine_code_and_plays_to_dotnet_s_checksum`
  (`crates/frost_cli/tests/fusion_native.rs`): through `frost export desktop` and `frost
  run`, the exported player itself with no .NET on its path, the x86_64 replay.
- `an_export_that_cannot_make_fusion_s_machine_code_says_why_in_one_line_and_is_dotnet_s_as_before`
  (same file): the fallback, and .NET ahead of time against .NET's runtime.
- `the_game_fusion_has_whole_plays_its_recording_in_a_browser_as_on_a_desktop`
  (`crates/frost_cli/tests/web_csharp.rs`, with the web tests): the web player in Chrome.
- `recorded_worlds_match_dotnet_and_the_exported_door_at_every_step` (as before this
  landed): node against .NET, every step.

## The step's arena: arrays, lists, spans and objects

A step Fusion compiles may make things, on the web and natively alike:

| C# | in the trees | notes |
| --- | --- | --- |
| `new T[n]`, `new T[] { ... }`, `a[i]`, `a.Length`, `Array.Copy`, `Array.Clear` | `T[]` | one dimension; T a number, a struct, a class, or another of these |
| `List<T>`: `new`, `{ ... }`, `Add`, `Clear`, `RemoveAt`, `Count`, `l[i]` | `T[+]` | grows twice as long (four the first time), as .NET's does; its other methods are "The library" below |
| `Span<T>`, `ReadOnlySpan<T>`: `stackalloc`, an array as a span, `AsSpan`, `Slice`, `s[i]`, `Length` | `T[:]` | an address and a length; not a column's span |
| `foreach` over any of the three, and over two of them joined (`a.Concat(b)`) | `(each ...)`, and two of one body | a list changed while it is gone over stops the step, as .NET throws; a body that gives the name another list or span goes on over the first (`Writer::begun`); of `Concat`, both are worked out and either being none stops the step before anything is gone over, then all of `a`, then all of `b` as it is when `a` ends (`small.cs`, `Joined`); a `break` out of it, and a function inside its body, are refused (`refuse/concat-break.cs`, `concat-function.cs`) |
| a class marked `[FusionCompile]`: fields, automatic properties, constructors, methods | `(class ...)` | not a record; abstract, virtual and override, and classes above it, as "Classes above classes" below says; one with type parameters is the plain kind (nothing virtual, no class above it, none of the script's interfaces) |
| a struct whose method changes it (`[FusionCompile]` may mark a struct) | the method gives back the struct's new value, which the caller writes back where it is | a constructor of a struct likewise |
| `ref var c = ref a[i];`, `ref` to an object's field, `ref float x = ref body.X[i];` | `T&` | into the arena, or to a row of a part's column (the index is checked as a row where the `ref` is taken); a `ref` to a local is refused |
| a `ref struct` of parts' columns and values (a bundle): `new Tick { T = transform, Dt = dt }`, `new Tick(transform, dt)`, `ref Tick f`, its own methods | one `(columns f.T ...)` for each part, one `(value f.Dt ...)` for each value | below, "Bundles" |
| `x == null`, `x is null`, `x is { } y`, `x?.M()` | `(isnull ...)` | null is no address, checked on every use |
| `new Random(seed)`: `Next()`, `Next(n)`, `Next(a, b)`, `NextDouble()` | `frost.Random` | .NET's seeded algorithm, the same numbers to the bit |
| `Dictionary<K, V>` of `int`, `long`, `string` or `Thing` keys, or a tuple of those; `HashSet<T>` of `int`, `long` or `string` | `(class FusedDictionary<K,V> ...)`, `(class FusedSet<T> ...)`, `(class FusedStrings ...)` | the engine's own classes in Fusion's C#, in .NET's order (below, and "The library") |
| a data file's `Table` (`Data.Get`), read; `SortedSet<string>` made with nothing or with `StringComparer.Ordinal` | `(class FusedTable ...)`, `(class FusedSorted ...)` | the engine's own classes in Fusion's C#, written only into a script that uses one ("Data tables") |
| the script's generic methods, structs and classes | `util_max<i32>`, `(struct Pair<f32> ...)` | one copy for each list of types used (below) |

**Text.** A `string` is an array of `char` in the arena (`str` in the trees; a `char` is
sixteen bits, two bytes in memory), written once and never changed, so the escape proof
holds it as it holds an array. Literals, `+`, `$"..."`, `==`, `Length`, `s[i]`,
`Substring`, `Contains`, `IndexOf(char)`, `LastIndexOf(char)`, `StartsWith`/`EndsWith` of a `char`, of a string
and with `StringComparison.Ordinal`, `IndexOf`/`LastIndexOf` of a string, `CompareTo`, `string.Compare`, `string.IsNullOrEmpty`, `string.Concat`, `new string(char[],
int, int)`, string parameters and returns, and a string `switch` expression. A number is
written as .NET writes it under the invariant culture (the only one the engine's .NET has,
on every route: it runs with invariant globalization): `ToString()` of every whole number, of a `float` and a `double` (the
shortest digits that read back the same number, Steele and White's algorithm as Burger
and Dybvig give it, in whole numbers of any size; then .NET's layout, scientific past 17
digits for a double, 9 for a float, or below 0.0001), `F<n>` (the exact value cut at the
last place, a tie to the even digit), `0.00` and its kin (fifteen significant digits,
then cut again, a five up), `D<n>`, `x<n>`, `X<n>`, `G`, `R`, booleans and `char`s. A
format of `0`, `#`, one point and commas between the digits (`000`, `#,##0`, `0.0#`), and
`N<n>`, lay that text out for any number, a whole one too (`Shaped`), and a hole may say how
wide it is (`{score,8:N0}`). It is
the engine's own C# (`src/fusion/text/Text.cs`), which the walk compiles to
`src/fusion/text/text.ir` (held byte for byte by
`the_engine_s_text_is_its_csharp_as_the_walk_compiles_it`) and every module carries until
folding leaves out what no script calls. `text_is_written_as_dotnet_writes_it_on_a_grid`
holds it to .NET on 200,000 doubles written seven ways, 10,000 whole numbers written ten
ways and 7,500 strings joined, cut and searched; `fixtures/csharp/heap` writes a label of
numbers every step. What C# compares by a culture's rules where no `StringComparison`
is named (`StartsWith(string)`, `IndexOf(string)`, `CompareTo`) is compared by code
units, as the engine's .NET compares it on every route ("Text compared by culture"). A
`StringComparison` other than `Ordinal`, an `enum` as text and any other format are
refused, each with its reason (`refuse/text-*.cs`).

**Bundles.** A game hands its systems one `ref struct` that holds the step's parts and a
few numbers (`ref Tick f`). The trees have no such thing, so the walk flattens it
(`dotnet/Fusion.Bundle.cs`). A method handed a bundle takes one columns parameter for each
part in it, with every column of that part, and a value for each number; a column is said
to be written when the script writes a field of that name anywhere, the list `Written.cs`
makes for every host, so it errs towards writing. A bundle made with `new Tick { T =
transform, Dt = dt }` is the parts it was made of, by name, and a local for each number,
and a method that puts a part into a bundle takes every column of that part. Passing a
bundle hands on what it holds; a bundle's own methods take it the same way; `f.T` alone
goes to a method that takes a part. Refused, each with its reason: a method that writes a
number of a bundle it was handed (the number went on as a value, so it would write its
own copy where C# writes the caller's; `refuse/bundle-number.cs`), a bundle not made with
`new` in the method that uses it, or made without a part it is then used for
(`refuse/bundle-unmade.cs`).

Beside its parts a bundle may hold any value Fusion has (since 23 Dec 2026): a struct of the
script's, a `Thing`, a text, an array or an object, public or not, a field or an automatic
property; each is handed on as a number is. And it may be made with a constructor of its own,
`new World(piece, at, eye)`: the constructor is written out where it is called. What it is
given is worked out first, in order, each into a local; its fields begin as zeros; then its
statements follow, `this` being the bundle's local and a parameter of columns the part it was
given. Refused: a constructor that declares a name of its own, returns early, hands on to
another (`: this(...)`) or gives a part to a field under an `if` or twice, for which part a
field is must be known (`refuse/bundle-constructor.cs`, `bundle-constructor-part.cs`), and a
field with a value where it is declared. `crates/frost_remote/tests/fusion/bundled` is such a
game, held to .NET byte for byte over 120 steps.

 A `static
readonly` number given a constant where it is declared is that constant, in a class with
no static constructor of its own. `a_bundle_handed_by_ref_leaves_what_dotnet_leaves_after_every_step`
holds `tests/fusion_oracle/bundle.cs` to .NET: every column and what is kept after each of
eight steps over six worlds, the stop on .NET's line, four rows at a time, one at a time
and with nothing folded.

**One part under two names** (since 8 Dec 2026). A game may hand a part twice in one call,
in a bundle and alone (the open world's `Folk.Run(ref f, folk, ...)`, where `f.Folk` is `folk`),
and a method may give a part of a bundle it was handed a name of its own (`var a =
f.Actor;`). The two names are then one memory, as under .NET, and it is sound because
nothing Fusion writes assumes two columns parameters are two memories: a loop four rows at
a time names one part and that part's columns at the counter's row alone (`emit/wide/
shape.rs`: any other part's column, or another row, leaves it one row at a time), so no
lane can see another name's writes; every other read and write is a load or a store of the
one memory, in the order written, which neither wasm2c's C nor a browser reorders across
another; none of the optimiser's passes is about columns ("The optimiser"); and a row
handed by `ref` is held apart by the column itself, whatever name reaches it (`Aliased`
compares columns by their field, not by the name in the trees). So the walk's refusal of a
part handed twice is gone. `bundle.cs`'s `Twice` is held to .NET as above: what is written
through one name is read through the other, in the same row and the row before, in two
loops four rows at a time (the test holds that they are) and three one row at a time, one
of them through a local of the part. A local of columns is the part's other name only when
it is given a part of a bundle the method was handed where it is declared and is then only
read through (its columns, its rows, its own methods, or handed on as columns); any other
is refused (`refuse/columns-local.cs`, `columns-local-given.cs`).

**Values by `ref`.** A number or a struct handed by `ref` from a caller's own local goes
in and comes back beside what the method returns, as an `out` does; a row of a column and
a static field are handed so too when nothing else can reach them meanwhile ("A `ref` to
a place"); an element or an object's field
handed by `ref` is refused (it could be reached another way while the method runs), and
so is one local handed twice to one call. Also since: `x++` used as a value, `==` of two
`Thing`s, and `Math.Abs` of an `int` or a `long` (a stop for the least, as .NET throws).

**The arena.** Everything a step makes comes from one arena of 8 MiB (`fusion::ARENA_SIZE`; 4 MiB until 9 Dec 2026)
in the memory the module runs in, there only when a module takes from it: its scripts'
descriptions then say `arena 4194304`. A game whose modules make nothing has no arena, the
same module bytes, the same player and the same memory as before. The player says where
the arena is in the loan's words 8 and 9 (start and end): a web player takes it from its
own memory once, when it loads such a description (`fusion_host.rs`, a boxed slice it
never reads or writes, lent as the columns are); a desktop's lends the step above it, after
the module's own 64 KiB (`fusion_room.rs`). Two globals of the module are the arena's next
free address and its end: `frost_step` sets them from the loan before it calls the step,
so each step begins with the arena empty and nothing is ever freed while it runs. A method
a module gives out alone (a test's) has the arena right after the module's own 64 KiB. Taking is
eight-aligned and zeroed (`memory.fill`), as C# zeroes what it makes. Laid out:

```text
an array   its length, 4 bytes for alignment, then its elements
a list     its count, the address of its array, its version
an object  its fields, as a struct of them is laid out
a span     no memory of its own: the address of its first element and its length
```

**When it is full** the step stops on the line that asked, with its own sentence:
`Fusion stopped: the step's arena of 8 MiB is full; what a step makes with ...`. The line
crosses the door with 2^29 added (`fusion::ARENA_FULL`), so door.c needs no change. Where
.NET would have found the memory, this is where Fusion and .NET part; nothing crashes. A
step that makes more than 8 MiB is not one Fusion has yet: 300 of a 2D game in C#'s levels built
and solved in one call need more, and stop so; 120 fit.

**Every index is checked** (an array's and a span's against the length, a list's against
its count, not its capacity), every object against null, every count against below zero,
and `Array.Copy`'s and `Slice`'s ranges, each where .NET throws, so the step stops on the
same line.

**Nothing a step made outlives it**, and Fusion proves it before a module is made
(`fusion/escape.rs`, and the walk says it of each method, `Fusion.Heap.cs`). What outlives
a step is the world's columns, which hold numbers, and the kept struct, which holds
numbers, truths and things; and the script's static fields, which never hold anything of
the arena ("Static fields" below). So it is enough that:

- no kept struct's field holds an array, a span, a list, an object or a struct holding one;
- what a static field may come to hold is made in the persistent heap, not in the arena
  (`fusion/lasting.rs`);
- no step, and no method the engine or another caller calls from outside, takes or gives
  one;
- a delegate, which holds what its lambda captured, is held as an object is (below, "Functions
  inside methods, and delegates"), and a `ref` is only ever a local;
- no address becomes a number: two objects compared for being the same one give a truth
  and nothing else ("The same object" below).

An address of the arena is then only in a local, on the stack or in the arena itself, all
gone when the step returns. Each rule has a file of the must-refuse corpus
(`tests/fusion_oracle/refuse/`, 112 files, the reason expected in the first line of each),
held by `every_file_of_the_must_refuse_corpus_is_refused_with_its_reason`.

**Every kind of operation is accounted for** (begun): the same test holds
`tests/fusion_oracle/kinds.txt`, which lists each kind of operation the C# compiler has
(127, and the one met that it gives no kind) once: compiled, with a method of an oracle fixture
that compiled and has one (70); refused, with a file of the corpus refused at one (9);
never met in a C# method (19: Visual Basic's, a control-flow graph's); or open (30), a
finding still to be closed: 5 that Fusion compiles and no fixture method has (an empty
statement, `sizeof`, and the three kinds of a value given where something is declared,
which the audit's reading of methods alone does not reach) and 25 that it refuses with no
file of the corpus (`lock`, `dynamic`, `yield` and their kin). A kind the compiler gains, or one the walk comes to take with no fixture
method named, fails the gate; the count of open lines only goes down. Not yet: the kinds
of syntax the walk reads where an operation has no kind of its own, beyond the one met
(`stackalloc`), and a ledger of every known difference from .NET.

**Generics.** `List<T>`, `Span<T>` and arrays are made once for each type they are of: the
trees carry the type, and the emitter lays each out (one copy per type used). The script's
own generic methods, structs and classes are made the same way, by the walk
(`dotnet/Fusion.Generic.cs`): the program is all there (a closed world), so each use found
(`Max<int>(...)`, `new Pool<Pt>()`, a field of type `Pair<float>`) is an instance, walked
from the definition with every type parameter bound to its type and named after them in
the trees: `util_max<i32>`, `(struct Pair<f32> ...)`, `(class Pool<Pt> ...)`. A `byte` and
an `enum` are named as themselves there (`util_max<u8>`, `util_max<Hue>`), not as the number
the trees keep them in: they are other instances than a `uint`'s or an `int`'s, and their
code may differ. The
definition itself is never written, and the emitter sees only methods and types with no
type parameters, so it needed no change. While an instance is walked every question asked
of a type is asked of the type bound to it: its operators, its zero, whether it lives in
the arena (so the escape proof holds an instance as it holds any method). Constraints:
`where T : struct`, `class`, and an interface when the bound type is known: a call through
it (`a.CompareTo(b)` with `T : IComparable<T>`) is a call of that type's own method, the
script's when it is the script's; for a number, `CompareTo`, `Equals` and `GetHashCode` are
written out as .NET has them (a float that is not a number below every other and equal to
itself; a `char`'s and a `byte`'s `CompareTo` how far apart the two are, any other's -1, 0
or 1). A generic class is the plain kind of class: one that is abstract, has something
virtual, a class above it or one of the script's interfaces is refused
(`refuse/generic-virtual.cs`), because the classes a call may run are counted from the
script's declarations; a generic method over classes above classes is not, and a call
through its constraint is chosen by the object's class. .NET's generic maths (`T : INumber<T>`: `+`, `<`, `+=`, `++`, `T.Zero`, `T.One`) is
the number's own. An instance is never a method called alone from outside. A generic whose
every copy asks for a bigger one (`Deep<T[]>` inside `Deep<T>`) is refused past eight
levels, where .NET would make the types while it runs (`refuse/generic.cs`); so is a call
through a constraint the bound type does not have in Fusion (`refuse/generic-constraint.cs`:
a string's `CompareTo`, which Fusion has written on a string and not through a constraint).

**Dictionaries.** `Dictionary<TKey, TValue>` with keys of `int`, `long` or `string`, and
values of any type Fusion has: `new` (nothing or a capacity, then `{ [k] = v }` or
`{ { k, v } }`), `d[k]` and `d[k] = v` (and `+=`, `++`), `Add`, `TryAdd`, `TryGetValue`,
`ContainsKey`, `Remove(key)`, `Clear`, `Count`, and `foreach` over it, its `Keys` or its
`Values` (also `foreach (var (k, v) in d)`). Each is the engine's own
`FusedDictionary<TKey, TValue>` (`dotnet/lib/FusedDictionary.cs`), a `[FusionCompile]`
class in Fusion's C# that the generator adds to every script and the walk makes for each
pair of types as any generic (`dotnet/Fusion.Dictionary.cs` turns each use of .NET's into a
use of it), so it is an object of the step's arena, held by the escape proof (a dictionary
in the kept struct or an entry's parameters is refused; one a static field holds is in the
persistent heap, and the world keeps it slot by slot: "Static fields"). **The order is .NET's, exactly**: .NET goes over a
dictionary in the order of the slots its entries are in; a new key takes the slot the last
removed key left (last freed, first taken), else the next slot never used; growing keeps
every entry in its slot. That depends only on what was added and removed, never on a key's
hash, so Fusion's hash of a string (each character, times 31) need not be .NET's, which is
another on every run. Measured against .NET 11: adding a key that was not there is the only
change that stops a `foreach` over it; giving a key a new value, `Remove` and `Clear` do
not, and a `foreach` takes each entry as it reaches it (a value given anew in the body is
not the one it named). Where .NET throws, the step stops on that line: a missing key, `Add`
of a key it has, a key that is a null string, a capacity below zero, a key added while a
`foreach` goes over it (on the `foreach`'s line). A comparer, `TrimExcess` (which moves
entries), `EnsureCapacity`, `Remove(key, out value)` and keys of other types are refused
with the reason (`refuse/dictionary-*.cs`). Since the library (below) a key may also
be a `Thing` or a tuple of `int`, `long`, `string` and `Thing`: its `Equals` is its
items', a string's by what it says, and its hash is Fusion's own, which no script can ask
and the order does not depend on.

Both are held by `generics_and_dictionaries_give_what_dotnet_gives_and_stop_where_it_throws`
(`generic.cs` against .NET, 49 calls in node, among them 10,000 adds, removes and clears in
an order five seeds give, gone over after each 37th) and the fixture `fixtures/csharp/generics`
(below) hold both.

**What holds it.** `the_arena_s_methods_give_what_dotnet_gives_and_stop_where_it_throws`
(`heap.cs` against .NET, call by call, in node; stops on .NET's lines);
`arrays_spans_lists_and_objects_come_from_the_arena_and_stop_where_dotnet_throws` (trees by
hand, the arena's full stop); and the fixtures `fixtures/csharp/heap`, whose step makes an
array, a list, a span, a class's object, a struct that changes and a `Random` every step,
and `fixtures/csharp/generics`, whose step makes generics of its own and dictionaries, each
held to .NET's 121 checksums through the page's door in node, as machine code (and the same
C for x86_64 under Rosetta, by tape), and in the web player. A module that makes nothing
is byte for byte what it was (`modules.txt`).

### Lists in the kept struct (since 10 Dec 2026)

A `[State]` struct keeps what .NET's keeps: numbers, truths, things, a struct of numbers
(its numbers, each named `Field.inner`), the engine's `SoundLoop` (its one number), and a
`List<>` of `bool`, `int`, `uint`, `float` or `double`. The kart racer keeps six such lists,
and every method that takes its struct stopped there (101 methods, `Main.Step` among them).

**What .NET does, which is the rule.** A kept list is never the same list twice. The
host's generated code makes it again before every step and every `OnScene` from what the
world keeps (the field's own number is how long it is; what it holds is asked twelve
numbers at a time, `KeptList`, call 80) and hands it back whole after (`Writes.Kept`). The
world keeps it as a Luau list (`lent.rs`, `Keeping`). None kept is an empty list, never null.

**Fusion does the same, in trees** (`src/fusion/lists.rs`). Each way in of a script whose
kept struct has lists is given a function of its own, `NAME#kept`, which the door calls
in the method's place: it sets every list field from `#in.T(place)`, calls the method, and
hands every list to `#out.T(place, list)`. Both are trees written per element type, as
the trees that keep the static fields are (`kept.rs`); the list is an ordinary list of the
step's arena, so everything a list does is there with nothing new in the emitter.

- **In.** `#in` asks call 80 with the field's place in number 12 and where to start in
  number 13; the host answers twelve numbers and, in number 12, how long the list is
  (.NET's library ignores it). Each number becomes the element as .NET's library makes it
  (`!= 0.0`, `(int)`, `(uint)`, `(float)`).
- **Back.** `#out` asks call 80 with number 13 below zero (-1 less where the numbers
  start), eleven numbers before number 11, which says how many count; the host cuts the
  list there and appends, so the list ends where the last call ends. No list is an empty
  one. The numbers cross as `double`s, bit for bit; the world makes every not-a-number
  the one as it stores, as for .NET.
- **The door** (`emit/door.rs`) carries no number for a list field in either direction;
  the host has the lists (`Calls.kept`, lent by `Keeping::lend` before the way in and
  stored after, the same two calls the .NET host makes).
- **A step that stops** never reaches `#out`: the world keeps the lists it had.
- **The proof** (`escape.rs`). The kept struct may hold a list of numbers because its
  address is written before anything of the script runs on every way in (held: an entry
  whose kept struct has lists must begin by setting each from a call) and is never read
  after the step it was made in. A list a static field may come to hold (`cache = g.Tape`)
  is made in the persistent heap, since `(kept g Tape)` is the node of that field in
  `lasting.rs` and the `new` is in `#in`'s trees.
- **What it costs.** Two calls for an empty list, and one for every twelve numbers in and
  eleven out, each step, for every list: what .NET's host pays. A game with a long list
  pays for it every step on both routes; lending the numbers in the arena (as the static
  fields are handed out) would be one copy and is not built.

`KeptList` (80) goes two ways. Asked with number 13 at zero or above, it answers the next
twelve numbers of the list kept in the field at the place in number 12, from that number
on, and in number 12 how long the list is: .NET's generated code asks it and knows the
length from the field's own kept number; Fusion's trees ask it and read the length there.
Asked with number 13 below zero, a step of Fusion's hands the list back: -1 less where
the numbers start, eleven numbers at most, number 11 how many of them count; the host
cuts the list there and appends. .NET hands a list back whole in a write record instead.
(Not in `docs/csharp.md`: its reference page is at its budget.)

### Arrays of two ranks (since 10 Dec 2026)

The kart racer keeps a static table `static readonly float[,] DEPTH = { { .40f, .24f }, ...
}` and a cup's places as an object's `int[,] Place = new int[Races, 6]`. Its restore and
its boot both stopped there: Fusion had arrays of one rank only.

**An array of two ranks is one array with a proven index.** `T[,]` is the library's
`FusedGrid<T>` (`lib/FusedList.cs`): an object of its `Rows`, its `Columns` and its `Items`,
row by row in one `T[]`, as .NET lays them out. It is bound where .NET's dictionary is bound
to Fusion's (`Bind`), so it is held, kept in a static field, put back, made to last and held
to the escape proof as any object is, and **the trees and the emitter have nothing new**
(`Fusion.Grid.cs`). `a[i, j]` is `a.Items[a.At(i, j)]`, where `At` gives `i * Columns + j`
for a row and a column inside the array and -1 for any other: the one check of the items'
own index then stops the step where .NET throws, and a column past the end of its row never
lands in the next row (a flat index alone would not see it; `At` compares each index to its
own size, unsigned, so a row below zero or past the end is caught before it is multiplied).

**In .NET's order.** C# works out the array, then `i`, then `j`, and only then finds the
array null or an index outside it; for a write, after the value (`Set`), for `+=` before
(`Address`). The array and the indices are named where they stand when nothing the
statement works out can change them (the array a name of the method's own, `this` or a
`readonly` field; indices that call and write nothing); else they are set aside in that
order first, inside the expression they are in. The element is then found where a one-rank
element is, so a write's value is worked out before the check, as for any element. For `+=`
and `++` the index is worked out once. A `ref` to an element, or one handed by `in`, is
taken only when the array and the indices stand so (`refuse/grid-ref-moving.cs` is a static
field that could be given another array). `new T[r, c]` works out both sizes, stops the step
for one below zero (.NET's `OverflowException`), and the values of `{ { a, b }, { c, d } }`
are then given row by row. `Length`, `GetLength(0)` and `GetLength(1)` are read. More ranks
(`refuse/grid-three.cs`), `foreach`, `Rank`, and handing one to .NET are refused.

- **What it costs.** An element is one call of `At` (two comparisons, a multiply and an add,
  which the optimiser may fold) and the items' own check; an array is one object more than
  .NET's (its items are an array of their own).
- **What holds it.** `crates/frost_remote/tests/fusion/grids`: the static table read by a
  row the step works out; an object's `int[4, 3]` made in its constructor and filled in
  loops, written by rows the step works out and compared; a `double[,]` in a static field
  written with `+=` at an index a call works out (which changes what the next index reads),
  with `++`, through a `ref` and through `in`, replaced by one of another shape, its sizes
  read back. The same world, every byte, after each of 120 steps under .NET and as machine
  code through the native door, and put back to steps 40 and 20.
- **The kart racer by the walk**, with these three of 10 Dec (an element and the kept struct
  by `in`, a list of a dictionary's keys, arrays of two ranks): 1,334 of its 1,666 methods
  (1,251 before); `Main.OnRestore` compiles. `Main.Step` stops in what `OnSimEvent` reaches
  (an operator of `Vector3`), `Main.OnScene` at `Save.Get`. All 1,323 the walk compiled
  without the kept struct by `in` are in one module of 1,843,530 bytes that node takes (965,080
  for 1,243 before). Its largest function is 251,095 bytes; the largest tree is `Kl`'s static
  constructor, which the restore now reaches: 3,884 constant elements of arrays, each written
  by code of its own. Constant arrays kept as data would be far smaller (not built, not measured).

### A list of a dictionary's keys (since 10 Dec 2026)

The kart racer prunes a dictionary as it boots: `foreach (string k in new List<string>(d.Keys))
if (...) d.Remove(k);`. `new List<K>(d.Keys)` and `new List<V>(d.Values)` are now Fusion's: a
call of the library's `FusedKeys` (`lib/FusedDictionary.cs`), which adds each
key or value in the order a `foreach` goes over them, the order .NET's `CopyTo` gives, into a
list as long as the dictionary. A dictionary that is null stops the step on the line, as
.NET throws. A list made of any other collection is still refused
(`refuse/list-of-set.cs`). Held by `crates/frost_remote/tests/fusion/keys`: two dictionaries
whose keys are added, removed (their slots taken again) and cleared, pruned through a copy of
their keys, and lists of their keys and values of three types, against .NET every byte for
120 steps and put back to steps 40 and 20.

### Read-only lists and dictionaries (since 10 Dec 2026)

The kart racer keeps its tables as `IReadOnlyList<T>` and `IReadOnlyDictionary<K, V>`:
`static readonly IReadOnlyList<string> Medals = new[] { ... }`, a dictionary of records made
with `new Dictionary<string, OwnerDef> { ... }`, a method that takes one. Under .NET a value
of such a type is whatever was turned into it, found out as the program runs, and every
`Count`, `xs[i]` or `TryGetValue` is a call through the interface. Fusion finds it out
before (`Fusion.ReadOnly.cs`): it sees the whole program, so for each of these types it
looks at every place in every file compiled with the script where a value is turned into
it (an assignment, an argument, a `return`, a field's value, a branch of `?:`, a cast, an
`as`). When every one turns an array of its items into it, or every one a `List` of them, or
a `Dictionary` of exactly its keys and values, the type is that kind wherever it is written
(`Bind`): `Count` is the array's length, `xs[i]` its element, `foreach` and `TryGetValue`
the list's and the dictionary's own, and the value is held, kept and put back as that kind.
Nothing is asked as the step runs, and nothing is copied: a list grown behind its read-only
face is seen grown through it, as under .NET.

One case is the kart racer's: its tracks are `new[] { ... }` as built and a `List` of those
and their variants, under the same `IReadOnlyList<TrackDef>`. An array made right where it
is given (`new[] { ... }`, `new T[n]`) is held by nothing else, so nothing can tell it from a
list of its items: where a type is given lists too, such an array is a list of its items
there, made by the same copy as `new List<T>(array)`. An array held elsewhere and a list
given to one type are two kinds, and the type is refused.

The proof fails, and every use of the type is refused with the place that made it fail,
when one place turns something else into it: a class of the script's that is one
(`refuse/readonly-own.cs`), .NET's own `ReadOnlyCollection` from `AsReadOnly`
(`refuse/readonly-wrapped.cs`), a collection expression `[1, 2]`, for which .NET makes a
type of its own (`refuse/readonly-made.cs`), an array held elsewhere and a list
(`refuse/readonly-mixed.cs`), a value .NET or the engine hands out of its own, a value a
pattern takes from an `object`, or what .NET or the engine hands a method of the script's
that it calls. The proof that an element handed by `in` is not written meanwhile knows
these calls too (a read-only dictionary's `TryGetValue` is the dictionary's own), and it now
reads what a class's fields are given where they are declared when it is made, and knows
that `System.Random` made with a seed is Fusion's own and touches nothing else. Held by
`crates/frost_remote/tests/fusion/shown`: names, points and medals as arrays, records and
arrays in dictionaries, a list grown behind its face, a type given a new array and a list,
against .NET every byte for 120 steps and put back to steps 40 and 20.

## Static fields

A class Fusion compiles may keep static fields, written by any step: numbers,
truths, `enum`s and structs of them, and what lasts with them: arrays, `List<T>`,
`Dictionary<K, V>`, strings and objects of the script's classes, those above or below
another or with an interface included (and structs, arrays and lists of those). They go on
from step to step, as under .NET, and **they are in the world**: its checksum covers them,
and a snapshot put back, a seek and a rollback bring them back ("Kept with the world",
below), under Fusion and under .NET alike.

**A class that is not marked keeps its static fields itself** (since 9 Dec 2026),
under Fusion as under .NET: a game Fusion compiles whole without a mark (the open world)
has them in the module's statics area, from step to step, and **not in the world**. The walk
writes each such field `(static NAME TYPE own)`; the module neither hands them out nor
takes them back (`fusion/game.rs` leaves them out of `kept.rs`'s run and its mark, which
are then the very fields .NET's `Fusion.Kept.cs` keeps), so the checksum is .NET's, and a
put back leaves them as they are and calls the script's `OnRestore` ("After a put back"),
as .NET does. The collector holds them as roots like any other. One script whose classes
have both kinds is not whole (a put back would empty its own with the world's).

```csharp
[FusionCompile]
public static class Weather
{
    static int steps;                                    // written every step
    static Wind wind = new Wind { X = 1.5f, Y = -0.5f };  // a struct, changed where it is
    static readonly List<int> trail = new List<int>();   // a list the steps add to
    static float[] gains = { 0.5f, 1f, 2f };              // made as the class begins
    static Gust last;                                     // an object a step makes and keeps
    static Weather() { wind.Y += 0.25f; }
}
```

**In the trees** (`dotnet/Fusion.Statics.cs`) a static field is declared `(static
CLASS.FIELD TYPE)` and read and written as `(static CLASS.FIELD)`. What a class gives its
static fields where they are declared, and its static constructor, are one function, named
in an `(init FUNCTION)` line. A `const`, and a `static readonly` number given a constant in
a class with no static constructor, is still folded into the code.

**The statics area** (`src/fusion/emit/statics.rs`). A module with static fields is lent
one area of memory that is its own for as long as the game runs, right after the step's
arena: the loan's word 9 says where the arena ends, which is where the area starts (word 8
and 9 are the same address for a module with no arena), and the script's description says
`statics BYTES`. A web player takes it from its own memory with the arena
(`fusion_host.rs`); a desktop's has it in the door's buffer between the arena and the loan
(`fusion_room.rs`). A method a module gives out alone has it after its own arena. Laid
out: a word that says whether the classes have begun, the persistent heap's next free
address, the static fields in the trees' order as a struct's fields are laid out, then the
heap. Two globals of the module (3 and 4) are where the area starts and ends, set by
`frost_step` from the loan. **A module with no static field has none of this and is byte
for byte what it was** (`modules.txt`, the held `.ir` files).

**Before the first step** the module runs every class's beginning once, in the order of
the `(init ...)` lines: the first `frost_step` finds the area's first word zero, as it was
lent. A player asks for that alone when it loads the game, by a step of the script after
the last, which runs the beginnings and answers 1 (so the door's ABI is as it was, 3). A
beginning that stops is an error of the load, with its line.

**The order is .NET's only when it cannot show.** .NET runs a class's static constructor
when the class is first used; Fusion runs them all first. The walk makes the two the same
by refusing what could tell them apart, each with its reason: a class that, as it begins,
asks the engine (`World`, `Input`, `Tuning` and their kin: there is no world before the
first step; `refuse/static-engine.cs`), writes another class's static field
(`static-writes.cs`), or reads what another class's static field *holds* (a list, an
array, an object: `static-reads.cs`). A number or a struct of numbers of another class may
be read: that class then begins first (the order is a walk of who reads whom, in the
order the script declares its classes), and two classes that read each other's are refused
(`static-each-other.cs`). "As it begins" is everything the beginning can reach through the
script's own methods, constructors and properties. One more thing could show inside a single
class: C# gives a class's static fields their values in the order written, and Fusion has
a `static readonly` number given a constant as that constant everywhere, so `static int x
= Y; static readonly int Y = 7;` is 0 under .NET and would be 7 here. A class whose static
fields read such a field before it is given, through whatever their values reach, is
refused (`static-early.cs`; run both ways first, 5 Dec 2026: the trees gave 7). The
neighbours were run too and agree with .NET as they are: a field given the value of a
method that reads a later field of the same class (0 there under both), of a later
`static readonly` struct (0 under both: a struct is never folded), and a static
constructor reading what the fields before it were given.

**The persistent heap** begins at 4 MiB (`fusion::LASTING_SIZE`; 1 MiB until 9 Dec 2026)
after the fields, there only when a static field holds an address (the area is then that
much larger; with numbers alone it is a few bytes), and grows as it fills, to 1 GiB at most
("A heap that grows", below). Taking from it is eight-aligned and zeroed, as from the arena
(an object of no fields takes eight bytes there, so that no two things have one address).
Nothing in it is let go of while a step runs; **between steps the module collects it**
("The collector", below), so a script that makes anew, every step, what a static field
holds goes on. A step that asks for more than is left stops on its line (the line crosses
the door with 2^28 added, `fusion::LASTING_FULL`), and the player makes the heap large
enough and runs the step again from where it began; past 1 GiB the step is refused in
words. A list in the heap grows in
the heap: the emitter looks at the list's own address, so its old array is what is left
behind until the next collection. Putting the world back empties the heap and makes what
the static fields reach again ("Kept with the world").

**Nothing of the arena is ever stored into the statics area or the persistent heap**: the
escape proof's new rule, kept by where things are made and not by a check while the step
runs (`src/fusion/lasting.rs`, held over the trees before a module is made). The program
is all there, so each place a value can be is a node (a local, what a method gives back,
a static field, a field of a struct or a class, the elements of every array and list of
one type) and each assignment, argument, `return` and store an edge. A `new` that can
reach a static field, or a field or an element of anything that lasts, is made in the
persistent heap from the start, written `(lasting (newlist ...))` in the trees the emitter
is handed. It errs towards lasting: a `new` that feeds a static field on one path lasts on
every path, and the fields of a class are one node for all its objects, so a method that
makes objects for a kept list and for itself fills the heap with both, until it is
collected. The emitter is handed trees that say it, and `escape::held` refuses any that
do not.

**A step that stops leaves the static fields as they were**: both hosts keep the used
part of the area before a step and put it back if the step stops (one copy of the fields
and of the heap as far as it is filled, each step).

**Kept with the world** (the maintainers' decision of 5 Dec 2026, which may still be
overruled: the world keeps each static field *by value* as ordinary world state, on both
routes; nothing copies the area's bytes). After every step of a script, and once before
the first, what its static fields hold is handed to the world as one text, under the key
`static fields` of the script's own state (`World::set_state`, beside what its `[State]`
struct keeps; `script.state` shows it). Before a step, a host that finds the world keeping
another text than its code has puts the fields back from it: that is all a snapshot put
back, a seek, a rollback and `frost test`'s put-back need, with no call of their own. A
step that stops hands nothing out, so the world keeps what it had (under .NET the fields
are then put back before the script next runs: a stopped step leaves the static fields as
they were under both routes).

The text is a run of numbers, the same from both routes (`src/fusion/kept.rs` says it
whole): a mark of the fields' names and types, so that a run of other fields is never put
back (new code then starts from its own); how many objects there are; then every static
field in the trees' order. A number is itself (a `float` as the `double` it is, a `long`
as two halves, every not-a-number the one: "One not-a-number"); a struct its fields; a
string its code units; an array, a list or an object its number the first time, with what
it holds, and its number alone after, so two fields that hold one object hold one object
again; an object of a class above or below another has the number of its class first
(`(kind CLASS NUMBER)` in the trees); a dictionary is kept slot by slot, each slot a key
and its value or, for a slot a removed key left, the slot freed before it, with the last
one freed: exactly what the order .NET goes over a dictionary depends on; a set of `int`
or of `long` the same way, each slot an item (since 6 Dec 2026: .NET's `HashSet` is read
out of its own fields as its `Dictionary` is, and filled again by adding an item to every
slot and removing those of the freed slots in the order that leaves the last one freed
last). A set of strings is kept the same way (since 10 Dec 2026), each item as a
string is, one that is null among them: the order never depends on a string's hash, so
.NET's own set and `FusedStrings` have the same slots; putting back finds each item's
bucket again by `FusedStrings`' own `Hash`. A whole number is
written out, anything else as `x` and its bits.

- **Fusion** (`kept.rs`): the engine writes two functions of trees for each script from
  the types of its static fields, compiled with the rest: one hands the run out, one makes
  the fields again from a run (in the persistent heap, which is emptied first: putting
  back also lets go of everything the heap held that nothing reaches). The door calls
  them as steps of scripts after the last (`emit/door.rs`: `count + 1 + at` hands out,
  `2 * count + 1` empties the area, `2 * count + 2 + at` puts back), so the door's ABI is
  as it was, 3, and a script's description says `saves`. Only these trees make a whole
  number of an address (`addr`, `as`, `area`), to know an object met before; a script's
  own trees with one are refused (`game.rs`), so the escape proof stands. A module with
  static fields now always has the step's arena: the run is written there. Objects of types
  that can hold one another round and round (`rings.rs`: a class with a field of its own
  type, or that a list, a struct or another class leads back to) are walked with what is
  still to be walked in a list, by no function that calls itself (`kept/deep.rs`, since
  26 Dec 2026): how deep they go is bound by memory alone, a list of thousands of nodes as
  good as any other (measured: 300,000).
- **.NET** (its walk still calls itself, and .NET ends the program between 20,000 and 50,000
  deep; `dotnet/Fusion.Kept.cs`, `src/csharp/statics.rs`): the generator writes a class
  into the script, `Coldwave.KeptStatics`, from the same fields in the same order. It runs
  every class's static constructor before the first step, in the order the script declares
  them (`RuntimeHelpers.RunClassConstructor`; it is needed: a class first used at step 30
  whose beginning reads what the steps have written reads 30 under C#'s own rule and 0 when
  every class begins first, as Fusion's do, and the fixture's `Late` holds both to 0), and crosses to the engine over the script
  API's one call (`Calls.Statics` after a step and `OnScene`, as the numbers' bits since
  ABI 3; `Calls.StaticsBack` before, as text): **no new function between the engine and .NET, and no new `unsafe`**. A field
  the generated code cannot name (a private one, a `readonly` one, an automatic
  property's) is reached with `UnsafeAccessor`, an attribute of .NET 8, when it is an
  object's or a struct's, and by reflection when it is a static field. A `static readonly` field is never given another
  object: what it holds is put back in place. A type with type parameters and private
  fields, and a type private to a class, are walked as the script runs, by reflection
  (`Kept.Dyn`), field by field in the order declared. A dictionary's freed slots are read
  from .NET's own private fields (`_entries`, `_freeList`), which have no other door, and
  made again with `Add` and `Remove` alone: a key in every slot, then those of the freed
  slots removed in the order that leaves the same one freed last.

What this costs: every step, each script with static fields writes all of them down and
the host compares them with what it wrote the step before, whether or not anything changed
(a field never written after the class begins is written too). Fusion's host keeps them as
the numbers they are (since 11 Dec 2026): `Data::Numbers` in `frost_core`, which is the one
text of them (`numbers_text`) wherever the world is read: its checksum, a snapshot written
as bytes, a save, the protocol. So the world is to the byte what it was when it kept the
text, and .NET's host, which crosses as text, keeps the same world; but no text is written
while the game plays: two runs are compared number by number, and the world keeps the
numbers it was handed. The text is written only when something reads the world as text.
Not even the checksum writes it (14 Dec 2026): `numbers_hashed` feeds the hash the bytes
of the text a word at a time, its length counted first, so the hash is the text's and no
text is made (`whole_numbers_are_written_and_hashed_as_their_text`). And .NET's host keeps
them so too (ABI 3, 14 Dec 2026): the generated `Keep` hands the run as its numbers' bits,
four UTF-16 units a number (`Calls.Hand`; `Calls::given` reads them back), where
it wrote the text in C# and the host read it back as a `String` every step. On a generated
game of 50 scripts with large static arrays (`benches/bigcs/make.py`),
`frost run` (a checksum every step) went from 191 to 99 million instructions a step under
.NET, and from 72 to 46 million under Fusion's machine code, every checksum the same. What
is left is the walk itself (every static, every step, changed or not) and the hash: FNV-1a
over every byte of the text, one byte at a time, whose value is fixed.

**Refused**, each with its reason (`refuse/static-*.cs`): a static field of a class Fusion
does not compile (`static-unmarked.cs`), of a class with type parameters
(`static-generic.cs`), and a `System.Random` (`static-random.cs`). A static property is not
a static field.

**A crash that was found** (5 Dec 2026): in `tests/csharp.rs`, run with each test on a
thread of its own, the two tests that let a script's code go beside a script with static
fields brought .NET's collector down in about one run of ten (`SIGSEGV` in the collector,
from any test's unload; .NET 11.0.100). The engine's library, compiled into every script,
kept two `[ThreadStatic]` fields (`Writes.active`, `Calls.said`), and .NET 11.0.100 loses
what a thread keeps for an assembly that can be unloaded once other threads unload
theirs: a field set to true read false in the next statement, and when the assemblies
were laid out differently (a script with static fields has more classes that begin
before the library's first call) what was written for one landed on another's objects.
A C# program with none of the engine in it does the same: two assemblies loaded into
collectible contexts on eight threads, one with three more static classes, each setting a
`[ThreadStatic] static bool`, crashed in the collector in 5 runs of 5, in none of 3
with the field untouched and in neither of 2 on one thread. The library keeps both as plain fields now
(the thread that runs the script by its number, since one thread runs a script at a
time), and `nothing_the_engine_writes_into_a_script_is_kept_by_thread` holds the
library and the generated code to it: 225 runs of the file were clean where 3 of 43
crashed, and 50 with the collector verifying its heap where 2 of 12 did. A script's own `[ThreadStatic]` field
would meet the same fault of .NET's where scripts are unloaded on several threads, so it
is refused in any script, marked or not, on its line (CW106, `dotnet/Scripts.Refusals.cs`,
the maintainers' decision of 6 Dec 2026): one thread runs a script, so a plain
`static` field keeps the same. `ThreadLocal<T>` and `AsyncLocal<T>` are not refused: what
they keep is the runtime's own and not the script's assembly's, and no run showed them
fail.

**Not done.** A browser player with static fields was not run: the web host's side
(`fusion_host.rs`) is written and compiled, and the page's door is held in node by a host
written for the test. What is walked by reflection under .NET (`Kept.Dyn`, and a
dictionary's slots) was run under .NET's own runtime only: a script compiled ahead of time
(NativeAOT, a phone, .NET in a browser) may have had those fields' names trimmed, which
was not tried. A type private to a class is walked that way but no test holds it: a marked
class cannot declare one. The static fields of a class Fusion does not compile are still
outside the world under .NET (`frost test` finds such a game by putting it back; `[State]`
is the cure). A chain of objects is walked by a function that calls itself, so one many
thousands long could pass the depth a step may call to. The run is at most a third of the
step's arena (about 170,000 numbers); more stops with a sentence.

**An outside reading of the slice (5 Dec 2026)** found ten places; each was fixed or
refused, but 9, which is the maintainers' to decide (6 is the collector's, since 6 Dec):

1. A field of a class above others is one node of the placement whatever class of its
   line it is reached through (`lasting.rs`, `field`): written through `Square` and read
   through `Shape` it was two, and a static field came to hold what was in the step's
   arena. The two programs are the oracle's `Kb` and `Kc`.
2. A beginning that reads what the steps have written: equal in a game, where both routes
   begin every class before the first step (the fixture's `Late`). Called alone, as the
   oracle calls a method, .NET still begins a class when it is first used.
3. A write of a part of another class's static struct, of a part of a tuple given values,
   and through an operator of the script's own, is a write of that static field: refused
   (`static-writes-part.cs`).
4. A `static readonly` number read before it is given, in its own class or through a
   method of another: refused (`static-early.cs`).
5. A class whose method a beginning calls begins first; two classes that so need each
   other are refused (`static-calls-each-other.cs`).
7. A struct's method that changes the struct, called on a static field or an object's
   field, is refused (`struct-changed-in-place.cs`); on an array's element it is as it was
   and held by `heap.cs`.
8. The classes are begun only once every beginning has run (`emit/statics.rs`): one that
   stops leaves them not begun, so the game does not go on with half of them. A class
   never used whose beginning throws stops a game under both routes; alone under .NET it
   never begins.
10. What a static field holds is looked at through every type it is made of, each once:
   there is no depth past which it is taken unseen.

6, closed by the collector (the maintainers' decision of 6 Dec 2026): where a `new` is
made is still decided for each place in the code, so one kept string makes every string
joined anywhere lasting, and the heap filled (the review: at call 32,792). It is collected
between steps now, and the review's program runs a million calls of each of its three
methods to .NET's numbers ("The collector"). Placement by the flow of each value, not each
place, would make less for the collector to do, at the cost of a copy of the text
library's functions for each kind of caller; it was not done. Open, 9: a stopped step
puts the static fields back, where .NET keeps what was written before the throw. Under
.NET's own rule the hosts would stop keeping the area before each step (cheaper), the
world would keep the half-written fields, and a script .NET runs would hand them out in a
`finally`; as it is, both routes leave them as they were, by this branch under .NET too.

**What holds it.** `static_fields_keep_what_dotnet_keeps_from_call_to_call`: `statics.cs`
(two classes of numbers, a truth, a struct, an `enum`, a `long`, a `char`, a static
constructor and a field read from another class as the first begins; a third of a list, two
arrays, a string, an array of structs, an array of strings made by a method as the class
begins, a list of objects and a chain of them made by calls; the order a class's fields
are given their values in; and the two programs of the outside reading of the slice) against .NET, 60 calls in
node, each carrying on from the one before, one stop on .NET's line; `statics.ir` held byte
for byte to the walk. `what_a_static_field_may_hold_lasts_and_what_it_cannot_reach_does_not`
(`lasting.rs`). The fixture `fixtures/csharp/statics`: static fields of every kind above
(a nullable, a tuple, a string that grows, objects that a chain, a list and an array hold
at once, clouds of two classes held as the abstract class above them, a struct with a
private field, a class with an automatic property, a class with type parameters and
private fields, and three dictionaries whose keys are removed and added again), held to
.NET's 121 checksums through the page's door in node and as machine code, every byte of
every column and what is kept after each step; **then put back**: in node to step 40 and
on from there to step 20, as machine code by a snapshot to step 40 and by a seek back to
step 20, each time played on for 45 steps to the checksums it had (`session::fusion`). Its
dictionary `holes` loses two keys at step 15 and is given two at steps 50 and 55, which
take the freed slots, so a world put back to step 20 or 40 goes over it as .NET does only
if the freed slots came back. Its `replay` of 600 steps is `frost test`'s, which puts the
game back under .NET (`frost test --restore`: three checkpoints).
`a_module_with_static_fields_has_the_door_s_steps_that_keep_them` and
`a_game_s_trees_may_not_cast_a_number_s_bits` (the oracle).
`static_fields_go_on_from_step_to_step_and_a_stopped_step_leaves_them_as_they_were`
(`tests/fusion_native.rs`): through the native door, two stopped steps between good ones.

## The collector

Since the maintainers' decision of 6 Dec 2026 a module whose static fields hold
addresses collects its persistent heap: what the static fields no longer reach is let go
of, and what they reach is moved together at the heap's start. A script may make anew,
every step, what a static field holds; under .NET that was always so.

**When.** Only between steps: before a script's step (the door's `frost_step` of that
script, after the classes have begun, and before a method a module gives out alone), when
no method is running and the step's arena is empty. Never while a step runs, never by a
clock, never when a host is idle. It collects **when the heap holds more than twice what
the last collection left and 64 KiB more, or more than half of it is used** (since 15 Dec
2026; before, only at half: `emit/statics.rs`, `collector`, and `collect.rs`'s `AHEAD`; the
area keeps the limit in a word after the static fields), which is a number of the heap
alone, so a run played again collects at the same steps. Why it is not only at half: a
player copies the statics area as far as it is used before every step, for a step that
stops (below), and a game that keeps a few hundred bytes and makes a kilobyte of garbage a
step (Vigil, whose strings may reach a static array) had the copy grow to 2 MiB between
collections: 702,550 instructions a step at steps 1000 to 1200 against 511,137 after, the
copy's median 25 KB where it was up to 1 MB; the run's checksums the same. When a heap is
collected is not seen: `fusion_native`'s `when_the_heap_is_collected_leaves_the_same_world_at_every_step`
plays one game collected before every step, by this rule and only at half, to the same
world at each of 400 steps, and the oracle's `collect` holds all three to .NET. A step
therefore begins with half of the heap free, or with nothing in it but what the static
fields hold: **a step stops for a full heap only if what it makes does not fit beside
what is held, or if it alone makes more than half a heap** (then it may stop where a
collection would have made room; what was let go of is collected between steps and not
while one runs, and the sentence says so). With more than half of the heap held, every
step begins with a collection.

**The roots are the static fields, and nothing else.** Between steps nothing else holds
an address of the heap: the world's columns and the kept struct hold numbers; the arena
is empty; a `ref` and a span are only ever locals, and a static field that could hold
either makes no module; a delegate is not in a static field nor in anything one holds
(CW100); the module's own 64 KiB holds the kept struct while a step runs and the address of a stop's words until the
host has read them, both a step's; a host keeps the statics area's bytes from before a
step only to put all of them back when that step stops (the area as it was before the
collection, whole, and the next step collects again), and keeps the fields in the world
by value, as text. So there is no stack to read, no map of roots, and nothing to tell a
store by.

**How** (`src/fusion/collect.rs`). The engine writes the collector as trees, from the
types of the module's static fields, compiled with the rest, as it writes what keeps the
static fields by value (`kept.rs`): the world is closed, so every type a static field can
reach is known, and there is one function for each (an array, a list, a string, a class,
a struct that holds addresses; a dictionary is the engine's own class in C#, moved as
any class is, slot for slot, and so is a set of whole numbers). Which class an object of a line of classes is,
it says itself (`class.id`); everything else is known from the type of the field that
holds it. **No object has a word more for the collector.** `#collect` makes a table in the
step's arena with a word for each eight bytes of the heap as far as it is used (where
what was at that address is now), then goes over the static fields in the trees' order
and copies what each holds into the arena after the table, each thing first and then
what its fields and elements hold, in their order, every address in a copy already the
one it will have. (Objects of types that can hold one another round and round are copied in
another order, by no function that calls itself: `collect/deep.rs`.) Only when every copy is made does it give the static fields their new
addresses, and a few instructions of the emitter's (`statics.rs`) copy the copies down
over the heap's start and set the heap's next free address after them; nothing can stop
it from there on. Until then the heap and the static fields are as they were: a
collection that stops has changed nothing. What it
needs of the arena is at most half a heap for the table and a heap for the copies, of the
arena's four.

It is the module's own code, the same bytes on every target: the web's players run it as
WebAssembly, a desktop and a phone as the machine code wasm2c and the C compiler make of
it. **No host has a line for it, the door's ABI is as it was (3), and there is no new
`unsafe`.**

**What a move can show: nothing.** Each way an address could be seen, and what closes it:

- Two objects compared for being the same one: since 8 Dec 2026 `==` and `!=` of two
  objects of the script's classes, and a list's or an array's `IndexOf` and `Contains` of
  one, are compiled ("The same object" below): a move takes every name for one object to
  one new address, so the truth is the same before and after. Still refused, each with its
  reason (`refuse/same-object.cs`, `delegate-same.cs`, `list-sought-equals.cs`): objects of
  a class of no fields, delegates; and, tried by hand on 6 Dec 2026,
  `object.ReferenceEquals`, `a.Equals(b)`, a list's `Remove`
  and `Array.IndexOf` of objects.
- An address as a number: a script's trees with `addr`, `as`, `area` or `bits` make no
  module (`game.rs`); only the engine's own trees have them (`kept.rs`, `collect.rs`).
- A hash: a dictionary's keys are `int`, `long`, `string`, `Thing` and tuples of them,
  hashed by value; an object's `GetHashCode` and a dictionary keyed by objects
  are refused (tried the same day). A dictionary is moved
  with its slots, its buckets and the hashes it keeps, so it is gone over in the order it
  was.
- A `Thing` is a place and a count of the world's, never an address.
- A list's room past its count: a moved list is as long as its count (as one put back
  with the world is), and nothing can ask how much room it has. Its count of changes
  starts again, which only a `foreach` running reads, and none runs between steps.
- Two fields that hold one object, one string or one array of no elements hold one again:
  the table is by address. An object of no fields takes eight bytes in the heap for that
  (it took none, the next thing made had its address, and what keeps the static fields by
  value took the two for one: found by the fixture below, where a stamp is made right
  before a note, and wrong under any put-back before this).
- The order things were made in, and what was let go of, leave no trace: after a
  collection the heap's layout depends only on what the static fields hold and their order.

**The heap's layout is not part of the game; what it holds is.** The world keeps the
static fields by value ("Kept with the world"), and a world put back makes them again in
an empty heap, in the order that text has them. So the heap of a run put back is laid
out otherwise than the run's own was at that step, and collects at other steps from
there on. That is decided, not left: nothing a script can do tells one layout from
another (above), the checksum is of the values, and the fixture is put back before
collections and after them and goes on to the same checksums. The one thing a layout can
change is the step a full heap stops at, and only for a step that alone makes more than
half a heap ("When"): such a step can stop in the run and not after a put-back to the
step before it, or the other way round. Collecting before every step (the test's switch
below is that module) would not quite close it, at a collection a step: the text keeps a
string by what it says, so two fields that held one string hold two after a put-back
(as two that held one array of no elements do), and the heap put back is then larger
than the run's by those. That is `kept.rs`'s, read there and not run here; keeping a
string by a number, as an object is kept, would close it on both routes and move the
kept text of every game with a string in a static field.

**What holds it.**

- `a_heap_collected_between_calls_gives_what_dotnet_gives_for_a_million_calls`
  (`tests/fusion_oracle/collect.cs`, `collect.rs`): the review's program, as it was
  written, and a class that keeps every shape a move could get wrong (one object two
  fields hold, a ring, objects of no fields, one string twice, structs that hold addresses
  in a field, a nullable, a tuple and an array, lists of lists, a dictionary of lists and
  one of objects, a line of classes held as the class above, in a list and an array at
  once), against .NET in node, 402 calls: among them the review's three methods a
  million times each in one loop, every answer folded into one number, equal to .NET's
  (1098715331), and the rest of the calls after it equal too. The module with no
  collector stops in that loop at its 14,567th turn with the heap's mark; the module that
  collects before every call gives .NET's numbers for the other 401.
- `a_heap_collected_between_steps_leaves_dotnet_s_world_at_every_step_and_after_a_put_back`
  (`frost_remote`, `session::fusion`): the game `fixtures/csharp/churn`, whose static
  fields let go of nearly everything they are given (about 1,800 bytes a step; two
  scripts in one module, each with a line of classes of its own), under
  .NET and as machine code for 3,000 steps, every byte of the world equal after each;
  the worlds of every fiftieth step kept in the repository; and a snapshot of every 211th
  step put back and played on for 330. Through the page's door in node (`recorded_worlds_
  match_dotnet_and_the_exported_door_at_every_step`) the same game for 920 steps: it
  collects in steps 293, 579 and 876 (it is full at step 583 with no collector), is
  put back to steps 100, 300, 310 and 600 and played on for 320 each time, over one more
  collection each.
- `a_persistent_heap_is_collected_between_steps_and_one_full_of_what_is_held_stops_the_step`
  (`tests/fusion_native.rs`): through the native door, 12 MiB made and let go of in a heap
  of one; a heap full of what is still held stops the step on its line with its sentence,
  three times over, and leaves the static fields as they were; the room is there again
  the step after the fields let go.
- **Collecting before every step**: `FROST_FUSION_COLLECT=every` makes a build with its
  checks on (a test's; a released `frost` reads nothing) write modules that collect before
  every step whatever is in the heap, and `never` modules with no collector. Under
  `every`, `cargo test -p frost_script --features dotnet,fusion-native --test fusion
  --test fusion_native` and `cargo test -p frost_remote --features dotnet,fusion-native
  --lib session::fusion` pass as they do without it, with the same kept checksums: the
  statics oracle (60 calls), the statics game (121 checksums and its two put-backs,
  through the page's door and as machine code), the churn game, and every other fixture
  (run 6 Dec 2026; the gate runs them without the switch). It is how the first fault was
  found: a moved list still pointed at its old array, which no test without it showed.
- `a_module_whose_static_fields_hold_no_address_has_no_collector_and_is_what_it_was`:
  such a module is byte for byte what the code before the collector made (two kept
  numbers), and `modules.txt` and every held `.ir` are unchanged. Compared once, by
  hand, with the code before: of the twenty held trees made into modules three ways, the
  only ones that differ are the three whose static fields hold addresses.

**What it costs**, measured in node on an Apple M4 Max (6 Dec 2026; five runs each, the
least given; ROUGH, the machine's load was 24; `the_cost_of_a_collection_in_node`, a test
left out of the gate, prints them):

| what the static fields hold | a collection |
| --- | ---: |
| 380 bytes (nothing but the lists' own) | 0.15 µs |
| 7,184 bytes (100 books: an object, a string and an array each, in a list) | 2.9 µs |
| 68,384 bytes (1,000) | 28.7 µs |
| 272,384 bytes (4,000) | 112 µs |
| 816,384 bytes (12,000) | 257 to 328 µs |

That is about 0.4 nanoseconds a byte held, and nothing for what is let go of. A step that
does not collect pays the compare: a call that makes nothing took 8.0 ns in a module with
the collector and 6.0 ns in one without (five runs: 8.0 to 8.2, and 6.0 to 6.1), 2 ns. The
churn game, which holds 6,000 to 9,000 bytes, collects once in about 290 steps. As
machine code no collection was timed alone. What the hosts already do each step for the
world (every static field written down as numbers, and the text compared) is far more
than this for the same fields, and was not measured here either.

**Not done.** A module with more than half of its heap held collects before every step
until the heap is made larger, which the player does between steps (by the table above,
about a quarter of a millisecond a step in node at 600,000 bytes; not measured in a game); a mark
that moves with what is held would spare that and bring back a step that stops with room
to be had, which is why it was not taken (it was tried first: a heap full of what a step
had just let go of, making nothing new, was never collected, and every step after it
stopped). What the world keeps of the static fields is handed out and put back through the
area's room since 16 Dec 2026, which is made larger for a run that does not fit; before, the
run was at most a third of the step's arena, about 170,000 numbers.
A chain of objects is moved by a function that calls itself, as it is kept, so one many
thousands long could pass the depth a step may call to (the collection then stops and has
changed nothing, as every step after it does). No browser player ran a module with
static fields, with the collector or without. Placement is still by place in the code
("An outside reading", 6): the collector lets go of what that makes too much of, and
makes none less.

### A heap that grows (16 Dec 2026)

The persistent heap begins at 4 MiB and grows, to 1 GiB at most (`fusion::LASTING_MOST`).
Before, it was fixed at 4 MiB, and since a collection wrote its table and its copies into
the step's arena, it could be no more than two thirds of that arena: a game's static fields
held 5.3 MiB at most, and a list or an array of more than 8 MiB could not be made at all
(every array asked for was held to the arena's size, even in the heap).

- **The area says how large it is.** Its header is four words now: whether the classes have
  begun, the heap's next free address, how many bytes the area is (the player writes it
  before every call; the module's end of the heap is read from it, one load a step), and
  whether the last collection left more than half of the heap in use. The static fields
  start at byte 16, where they started at 8.
- **The room.** Past the area is its room, twice the area (the loan's words 11 and 12 say
  where it is; on a desktop it is right after the area, on a page a block of its own). A
  collection makes its table and its copies there, and the steps that hand the static
  fields out to the world and put them back write their run there: none of them is held to
  the step's arena. A run that does not fit its room is written again in a room twice as
  large. The door's ABI is 7: a library exported before is refused, "export it again".
- **Between steps** the player doubles the area when a collection left more than half of
  the heap in use. On a desktop the memory it lends grows in place (taken zeroed from the
  system, so the room is not touched until a collection uses it) and nothing in the area
  moves. On a page the area is a block of the player's own memory, which its allocator
  owns, so it cannot grow where it is: every script's static fields are handed out, a
  larger area is taken, and they are put back in it, as after a seek
  (`fusion_host.rs`, `grow`).
- **A step that asks for more than is left** stops on its line, as before, and writes where
  its ask would have ended. The player then makes the area twice that large and runs the
  step again from where it began (`fusion_again.rs` lists what a step reaches outside its
  module and how each is made as it was): the static fields and the heap as before the
  step; the world's columns it wrote (kept the first time an attempt hands them to the
  world for a call that reads them, natively; before each step on a page, which lends the
  world's own); what it asked to change, its sounds and network asks let go of, never
  carried out; the random source the world's; spawns numbered from the step's start, so
  the same things get the same numbers; each save slot it wrote holding what it held
  before; what it printed held until the step is over (in a module with a heap only; a
  stop, a throw or a panic shows it all the same). So the game goes on from the step .NET
  plays, once. Before, such a step stopped the game: its columns as far as it got, the
  changes it asked for carried out, the static fields put back, and time paused under a
  window.
- **Past 1 GiB** a step is refused: "what the script's static fields hold would take more
  than 1024 MiB, the most the persistent heap grows to ...: keep less in static fields, or
  make less in one step of what they could come to hold". **In a page the most is 256 MiB**,
  and the words say so and why, with the desktop's: the player has 2 GiB of memory at most
  (Emscripten's growth with no maximum set), and making the area larger holds the old area
  and room beside the new ones (estimated from the sizes: 256 MiB of area peaks near 1.2 GiB
  while it is made larger; not measured in a browser).

Held by `frost_remote`'s `session/fusion/grows.rs`: `tests/fusion/grows` (12.7 MiB in four
lists by step 120) begun at 64 KiB, 4 MiB and 64 MiB, every byte .NET's at every step, a
seek back across the growth and snapshots put back; `tests/fusion/overflow` (every step does
what a step can do outside its module, step 20 fills the heap part way, step 40 asks past a
doubling, and from step 50 every step throws after it printed), against .NET: every byte,
each line printed once, each sound asked once, each save written once; `tests/fusion/toomuch`
refused in words.

## Classes above classes

Since the classes slice a `[FusionCompile]` class may be abstract, have `virtual`,
`abstract` and `override` methods and computed properties, stand below another such class
(`: base(...)` included), and have the script's own interfaces; a step may hold an object
as a class above its own or as an interface, call through it, and test it with `is`, `as`,
a cast or a `switch` on its class. The code is `dotnet/Fusion.Virtual.cs`; the emitter and
the arena are as they were (Rust needs nothing new: an object of any class is an address).

**The world is closed.** Every object a step holds was made by a `new` in Fusion's code:
nothing the step made comes in from outside (the escape proof), and a struct as an
interface (a box) is refused. So the classes a value of a type can be are the script's
classes at and below that type, or that have that interface, and are not abstract; they
are known when the script is compiled.

**Numbers for classes.** Each class is numbered in the order of a walk down from each
class with no class above it but `object`, in the order the script declares them, so a
class and all below it have numbers next to each other. A class with a class above or
below it, an abstract one, or one with an interface of the script's keeps its number in
its first field, `class.id`, which `new` sets before the constructor runs (so a
constructor above calls the class's own override, as C# does). The fields of the class
above come first, in its order, so a field is at the same place in every class of a line.
An interface is written `(class INAME (class.id i32))`. Any other class keeps the layout
it had: a module with no such class is byte for byte what it was (`heap.ir`).

**A call** of a virtual, abstract, override or interface method (or property):

- when every class the value can be runs the same method, it is a plain call of that one
  (an automatic property, its field): devirtualised;
- otherwise it calls a chooser, `(fn virt.TYPE.METHOD ...)`, written once per type and
  method, which reads `class.id` once and goes to each class's method by a test on each run
  of numbers that run it (the last method takes what is left): the dispatch table, as
  range tests. The order of the numbers makes the runs few;
- `base.M()` is the one method; the value is checked for null before the call, where .NET
  throws.

**`is`, `as`, casts, patterns**: the number tested against the runs of the classes that
pass, and nothing at all when every class the value can be passes (only null is tested)
or none does. `as` gives null where the test fails. A cast lets null through as null and
stops the step on its line where .NET throws `InvalidCastException`. `x is C c`,
`x is C`, `x is C { }`, and `switch` arms of classes (with a name or none) are the same
test. Two objects of these classes may be compared for being the same one ("The same
object" below).

**Constructors** run in C#'s order: the class's own field values, then the class above's
constructor (given what `: base(...)` gives it, or with nothing), then its own body. An
abstract method has no code of its own (its verdict says compiled).

**Refused, each with its reason** (`refuse/`): a virtual method with type parameters, an
interface's own body for a method, writing a virtual property with a setter, a field of
the name of one above it, a virtual method that takes a value by `ref` or gives by `out`
(one handed a bundle is compiled: "A `ref` to a place"), a marked
class below one not marked, a struct as an interface, and an interface with type
parameters.

**What holds it.** `virtual_calls_interfaces_and_casts_give_what_dotnet_gives_and_stop_where_it_throws`:
`virt.cs` (40 methods: a line of four shape classes and two interfaces, `base.`, chains of
constructors, explicit interface methods, automatic properties through an interface,
`is`, `as`, casts, `switch`) against .NET in node, 36 calls, three stops on .NET's lines;
`virt.ir` held byte for byte to the walk. The fixture `fixtures/csharp/shapes` makes one
mover per mote each step, of four classes below an abstract one, and moves each through
its class's method; it is held to .NET's 121 checksums through the page's door in node and
as machine code.

Found on the way and fixed: a field of an object read on the right of `&&` (`p != null &&
p.W > 0`) was read even when the left was false, so a null `p` stopped the step where
.NET does not; the emitter now branches there.

## Held to what C# says

An outside reading of the compiler (5 Dec 2026) named 21 places where Fusion took C# and
gave another result than .NET. Each was run both ways first, every one differed, and each
is now .NET's or refused with its reason. The code is `dotnet/Fusion.Sound.cs` and the
places it is called from.

- **One name, one thing.** A type is named in the trees by its own name and a method by
  its class's and its own in small letters. Two types whose names are the same but for
  capitals (in two namespaces, inside two classes, `Mid` and `mid`) were one struct, one
  set of methods and one dispatch table; each is now named whole, `:North:Tag`. Two methods
  that still come to one name (`Turn` and `turn` of one class) are refused
  (`refuse/namesake.cs`), and the reader refuses two functions of one name outright.
- **Which method runs.** A call through a constraint (`where T : ISaid`) on an object runs
  the method of the object's own class, chosen as any interface call is; it ran the bound
  class's. `x is Box<int>` of a generic class is true of one; it was always false.
- **Eight bits.** A `byte`, and an `enum` kept in one, is a `uint` that never passes 255:
  generic maths on `byte`, `++` and `--`, an `enum`'s `+`, `-` and `~`, and a cast to such
  an `enum` are cut to eight bits. Generic maths inside `checked` is refused as all
  `checked` arithmetic is (`refuse/generic-checked.cs`).
- **The order things are worked out in.** C# works out what a call is on, then what it is
  given in the order written, finds the place of each `out`, and only then reads a `ref`
  or a struct in a name and finds an object null. Where that order can show, because
  something given calls, writes or makes (`Idle` says not), each value is worked out first
  and kept: for a call of the script's own (named out of order included), a dictionary's
  methods and `d[k] = v`, `TryGetValue`'s `out`, an element or an object's field given a
  value, and a struct's braces written in another order than its fields. Both stop on one
  line when nothing given can change anything, so those trees are as they were. `Maths`
  named out of order is a call like any other since its two-number routines are C#
  (`musl.cs`'s `Named`).
- **`switch`.** A section with `case` labels and `default` keeps its labels, tried where
  they stand. A constant that is not a number (`case double.NaN`) matches one, in a
  `switch` statement, a `switch` expression and `is`.
- **Made as C# makes it.** A class with no constructor below one whose constructor has
  values of its own (`Based(int x = 7)`) runs it with them (`refuse/above-chosen.cs` for
  one C# gives an array). Every field of `int X = 7, Y = 8;` is given its value.
- **A counted loop** is one whose end reads only what nothing can change meanwhile
  (constants, names, fields of structs so named, a part's rows, how long an array or a
  span in a name is) and whose body neither writes those nor hands them on by `ref`; or
  whose body calls nothing and writes nothing the end reads. Any other `for` reads its end
  each time round, as C# does.
- **Refused:** a `foreach` over a dictionary's keys or values whose name is of another
  type (`refuse/dictionary-foreach-type.cs`: C# converts each), and `null` given to the
  engine where it reads a text (`refuse/engine-no-text.cs`).

**What holds it.** `what_csharp_says_of_names_order_and_bytes_is_what_dotnet_gives`:
`sound.cs` (64 methods) against .NET in node, 85 calls, 16 stops on .NET's lines;
`sound.ir` held byte for byte to the walk. Three held trees moved with it, and the
engine's own text by one statement: an element given a call's value (`virt.ir`,
`text.ir`), a call of an object given what a call made and a dictionary given such a value
(`generic.ir`), and a loop up to an object's field whose body calls (`heap.ir`, and the
dictionary's own, in `generic.ir`).

**Left as it was:** a call on a value no class of the script can be (always null) stops
before what it is given is worked out. (An array or an object in a name was read when the
element or the field was written; since the second reading, below, it is read first where
the value could give the name another.)

## Held to what C# says, again

A second outside reading (6 Dec 2026) named 13 more places, by reading alone.
Each was run both ways first: 12 differed and are now .NET's or refused with the reason;
the thirteenth agreed on this machine and was the dependency "The library" then stated
(a supplementary letter's case was the system's Unicode data's; it is
.NET's own table on every machine, which Fusion's tables are made from). The siblings of each were looked for and run too.

- **What a method wrote before it threw.** A `ref`, an `out` and the struct a method
  changes are handed back with what the method returns (`(struct R.f (R ..) (Self ..)
  (O0 ..))`), and a method that stops returns nothing: a `catch` or a `finally` saw the
  caller's local as it was before the call, where .NET's method writes the caller's own
  place (`Set(ref n)` that writes 7 and throws left 1). Every such method a `try` can
  reach now has a version that gives back what it had written (`copies.rs`, `given`;
  `emit/caught.rs`): its body in a `try`, its stop left on its way, its result every
  handed-back value as it stood; the caller writes those back and then throws the stop
  again. An `out` is handed in as it is where it goes, so one the method never wrote is
  left alone. So for an element and an object's field given by `out`, a struct in an
  array, a method between, a method that calls itself, a loop, and a stop of .NET's own
  that only a `finally` sees. The trees the walk writes are as they were; a module with no
  such method under a `try` is byte for byte what it was.
- **A place is found before its value.** In `a[i] = (i = 1)`, `xs[i] += Step(ref i)`,
  `o.X = (o = p).Y` C# reads the index, the array and the object first. The trees read a
  name where the place is written, so a name the value writes (it assigns it, steps it,
  hands it by `ref` or `out`, or calls anything while a function inside the method shares
  it) is now read first and kept (`Stirred`, `Once`). That also makes `(xs[i] += (i = 1))`
  as a value the value stored, where it was read again from the other place. A field of a
  struct in an element (`pts[F()].X += 5`) finds the element once; `F()` ran twice.
- **Taking apart.** `(i, a[i]) = (1, 42)`: every place is found in the order written, then
  the value is worked out, then each is written (`Apart`). Into a dictionary's entry it is
  refused (`refuse/apart-dictionary.cs`; the emitter refused it before, with no line).
- **`s.Equals(t)` of a string** is a call on `s`: on none it stops the step, after `t` was
  worked out. It answered as `==` does.
- **What a list asks of its items.** `Find` gives what is at the place once the method said
  yes (the method may have written it). `RemoveAll` moves items in the list's array and
  says the one change at its end, so a method that throws part way leaves a `foreach` over
  the list going, as under .NET. A method handed to `Find`, `FindIndex`, `Exists`,
  `RemoveAll` or `Sort` (and a struct's `CompareTo` under `Sort()` and `BinarySearch`)
  that may make a list of the same items longer or shorter is refused
  (`refuse/list-find-changes.cs`, `list-sort-changes.cs`, `list-order-changes.cs`): .NET
  goes on in the array the list had, and what it finds depends on how much room the list
  had, which is not .NET's in Fusion after `AddRange`. "May" is read from the method and
  all it can call (a virtual method: every one that may run; a delegate called inside:
  every function the script makes a delegate of that type; a delegate handed as a value
  likewise); which list is not known, so any list of that item type counts. Giving an
  element another value, `Sort` and `Reverse` stay, and are .NET's.
- **Refused:** an `in` argument that is a local a function inside the method writes or
  keeps (`refuse/in-shared.cs`: the method could see it change, and is handed a copy), or
  a field of the struct the method is called on when the method changes the struct
  (`refuse/in-own-field.cs`); `throw new X()` where `X` or a class above it has a static
  constructor (`refuse/throw-static.cs`: .NET runs it first, and throws its own if it
  throws). What asks the engine for a change without a call being written (a `Dispose`
  a `using` runs, a field's own value where an object is made) inside a `try` that catches
  `EngineError` was refused here too, until the host kept .NET's write buffer ("The write
  buffer").

**What holds it.** `what_a_second_reading_found_is_what_dotnet_gives`: `sound2.cs` (49
methods) against .NET in node, 157 calls, 11 stops on .NET's lines; `sound2.ir` held byte
for byte to the walk. Two held trees moved with it, by the library's `Find` and
`RemoveAll` (`lib.ir`, `lift.ir`) and one `Equals` (`lib.ir`).

**Left open:** a method the walk says compiled that writes a property through a setter
the script wrote (`b.Rung = x`) is refused by the emitter with no line of the script's
(`this cannot be written to`): no wrong result, a count the walk has too high. And the
lost write of a `ref` before a stop that nothing catches and no `finally` sees cannot
show: the step has stopped.

## More of the language

Since 5 Dec 2026, measured on the open world, a 3D game in C# outside this repository (832 methods; 334
compiled before): what
its methods were most often refused for that needed no decision. Each is held to .NET by
`more.cs` (`RunMore.cs` is .NET's side, `more.mjs` node's; `more.ir` held byte for byte
to the walk): every call gives the same number and stops on the line where .NET throws.

- **Text a step makes, handed to the engine**: "Calls into the engine" below.
- **A parameter taken by `in`** (`in Footprint me`, `in int n`, of a method, a virtual
  method or an interface's). C# hands the method the place of what it was given, so the
  method sees that place change while it runs and reads it after everything else the call
  is given was worked out. Fusion hands a copy (`dotnet/Fusion.Further.cs`), which is the
  same wherever nothing can change the place meanwhile: a name of the caller's own (a
  local, a parameter, a struct's field in one), read last, in the call itself, once what
  else the call is given is worked out and kept; or a value worked out for the call, which
  C# keeps in a place of its own, worked out in its turn. A method that changes a struct,
  called on one taken by `in`, changes a copy, as in C#. Refused: an element, an object's
  field or a static field that is written by `in` (`refuse/in-element.cs`), and one local
  handed to one call by `in` and by `ref` or `out` (`refuse/in-ref.cs`).
- **`a?.b`, `a?[i]` and `a?.M()` as a value**, of an object, an array, a list, a string
  or a `T?`: `a` is worked out once; when it is none, what follows the `?` is not worked
  out at all and the value is none; else it is what follows, as a `M?` when that is a
  value that cannot itself be none. `a ?? b` of what may be null works `b` out only when
  `a` is null.
- **`x is T name`, `x is not T name` and `x is T` of a `T?`** (`Physics.Linecast(...) is
  not Hit hit`): whether it has a value, and the value.
- **`a = b` used as a value** (`x = y = 0`, `if ((n = Next()) > 4)`) and `a -= b` as one
  (of a name). C# finds the place, works the value out, then writes; Fusion finds the place
  as it writes, which is the same when the place is a name or a struct's field in one, or
  when neither side calls, makes or writes anything; any other is refused as before.
- **`list.IndexOf(x)`, `list.Contains(x)` and `Array.IndexOf(xs, x)`** of whole numbers,
  `char`s and strings (a string by what it says, none equal to none), the first
  place or -1; a list or an array that is null stops the step after what is sought was
  worked out. Of a `float` or a `double` it is refused: .NET finds a not-a-number there,
  which `==` does not.
- **`foreach` over a string** (its characters), **`double.IsNaN` and `float.IsNaN`**,
  **`throw new X(...)` given values** (each worked out, then the stop), and a call that
  names what it is given **in the method's own order with others left out** (`Play(ref f,
  x, quiet: true)`: what C# fills in is a constant).
- **`Quat.Turn`, `Look`, `Mul`, `Slerp`, `Rotate` and `Ground.At`** join the calls of the
  engine ("Calls into the engine"): a turn handed in is its four numbers, and no ground is
  no value, with nothing made for it.
- **The remainder of two `double`s** (`x % 360.0`). The walk took it and no module could
  be made of it: the module carried an exact remainder of two `float`s only. It now
  carries the same of two doubles (`src/fusion/prelude.ir`, `frost_rem_f64`: shifting and
  subtracting the two numbers' own 64 bits, so it rounds nowhere and every correct
  remainder has its bits), left out of a module that does not ask. The list of
  instructions lets the two 64-bit casts of bits through for it as it lets the 32-bit
  ones through for the other (`emit/held.rs`, "One not-a-number" above): held in node to
  answering a not-a-number for every not-a-number on either side (342 pairs of doubles,
  folded and not), and to .NET on a grid of 576 pairs, three times over, the least and
  the greatest numbers, both zeros and both infinities among them.

### Operators a script writes (since 10 Dec 2026)

`a - b` of two `Vector3`s, `q * v` of a rotation and a vector: the kart racer's kit writes
its vectors' and rotations' arithmetic as operators of its own structs, and 44 of its methods
stopped at one first (`this (Binary)`). An operator is a static method by another name, so it
is one: walked where it is declared as any method is (`OperatorDeclarationSyntax`, marked or
not), and where it is used a call of its function with each side worked out first, in the
order written, as C# calls it (`Operator`, `Fusion.More.cs`); `-v` is the same with one side,
and `v += w` finds the place once and gives it `v + w`. Only an operator that takes and gives
values Fusion has, by value, is so; one lifted to nullables (`a + b` of two `V?`, which C#
calls only when each side has a value) is refused (`refuse/operator-lifted.cs`); `x == null`
and `x != null` of such a `V?` call no operator, and are whether it has a value, as for any
nullable (`Further`): refusing them too had stopped the open world's whole compile at a
`g == null` of what its ground gave (1,659 of 1,663, 10 Dec 2026). Nothing is
new in the trees or the emitter. Held by `crates/frost_remote/tests/fusion/operators`: two
marked structs and their operators (`+`, `-` of two and of one, `*` each way, `/`, a rotation
times a vector and times a rotation, `==`, `!=`, `+=` on a static field, a `V?` compared
with none), chained and inside
calls, against .NET every byte for 120 steps and put back to steps 40 and 20. The kart racer
by the walk: 1,416 of its 1,704 methods (the walk now counts its 38 operators), all 1,416 in
one module of about 2.07 MB that node takes. With the operators walked, four methods of the
kit's `ThingView` showed a fault the operators had hidden: `position = position + t` wrote a
property with a `set` of its own as if it were a place, which the walk let by and the emitter
refused. Writing such a property was refused where it is written from then until 24 Dec 2026,
when its `set` became a method like its `get` ("A property written by its own code", below).

### A `break` inside a section, a constructor that hands on, and `lock` (since 11 Dec 2026)

**A `break` inside a section.** A `switch` is written as `if`s, where a `break` that ends a
section is nothing. One that leaves the `switch` from inside one of a section's statements
(`if (!near) break;`, after a loop of the section's own) has nothing to leave there, so
such a `switch` is written inside one pass of a loop (`(loop ... () ... )` that ends with
its own `break`): that `break` leaves the pass, and a loop of a section's own still has its
own. A `continue` of a loop around such a `switch` would go round the pass instead, and is
refused (`refuse/switch-break.cs`); a `switch` with no such `break` is written as it was.

**A constructor that hands on to another of its class** (`: this(...)`): it calls that one
on the object, with what it is given worked out in its turn, and then runs its own body;
the fields are given their values where they are declared once, by the constructor at the
end of the chain, which calls the class above's, as C# does. A struct's constructor that
hands on is refused (`refuse/chained.cs`).

**`lock`**: a step runs on one thread, so nothing else ever holds what is locked. What is
locked is worked out once, and stops the step where it is none, as .NET throws there; then the body,
as written, left by `return`, `break` or a stop as any block is. `flow.cs`'s `Locked` holds
it to .NET call by call.

**A method that takes what the step makes is not a way in.** The engine calls the script's
`Step`, `OnScene` and `OnRestore`, from outside the step, and has no object or array to give
one: a public method that takes columns or the kept struct and an object as well
(`NightIo.Keep(Night n, ref Game g)`) is the script's own, called by the script as any is.
Before, the walk took it for a way in and refused it.

**`this` in a function inside a method** is the containing object or struct alone: what
the braces after `new` fill (`new Bit { Kind = kind }`) is named by C# with an instance
reference too, and was taken for `this` (a struct changed by a function inside its method).

Game: `crates/frost_remote/tests/fusion/passes`, held to .NET through the native door,
every byte, after each of 120 steps and put back to steps 40 and 20.

## Reach

Since 6 Dec 2026, measured on the open world again (832 methods, no class marked): what the walk
said it compiled held to the emitter, then the roots of what it refused, largest first.
The oracle is `reach.cs` (`RunReach.cs` is .NET's side, `reach.mjs` node's; `reach.ir` held
byte for byte to the walk).

**The count is held to the emitter.** The walk's "compiled" was a count of trees written.
Putting the open world's trees through the emitter as one module found four places where the two
disagreed, and in each the walk was the one that was wrong:

- the struct a refused constructor would have given back (`(struct R.row_.ctor (Self
  ()))`) was written into the trees, which the reader refuses whole: a struct with a part
  Fusion has no type for is not written (nothing compiled reads it);
- a method of a struct that holds what a step made (`Lens`, which holds a `List<Plate>`)
  was called "compiled alone", and the emitter gives out no way in that takes something
  of the arena: such a method compiles and is never a way in from outside;
- a class's beginning was refused after it was settled which methods compiled (a class
  that reads what another class's static field holds as it begins), so a method that read
  its static fields stayed "compiled" with no field declared: what a beginning may not do
  is found first (`Begun`), and a method that uses a class's static fields compiles only
  if the beginning does;
- `(lens.Width, lens.Height) = Frame.Size();`, two `float`s taken apart into two
  `double`s, was written with no conversion, and the module made of it was one no
  WebAssembly engine takes. Each item is now widened as C# widens it, and what C#
  converts another way is refused (`refuse/apart-types.cs`).

`every_method_the_walk_says_compiles_of_a_game_is_in_one_module_that_validates` holds it
from now on: `tests/fusion_oracle/camp.cs`, a game of the repository shaped like those
files (a loader over rows of a data file, a struct that holds a list, a class whose
beginning is refused, classes above classes that take the step's bundle, no class marked),
walked with every method tried, every method the walk says compiled put into one module
(`fusion::reach`: each "compiled alone" a way in, every other kept in whether or not
anything calls it), the module taken by node's own validation, and each refused method
refused for the reason its line gives. The open world is not in the repository: the same by hand
is in the oracle's README. On 6 Dec 2026 the walk said 605 of 832 on this branch's base
and 603 of them were in a module node takes; it says 641 now, and all 641 are in one
module of 1,085,876 bytes that node takes.

**Calls that give text back**: `World.GetString`, `Input.Keys`, `Events.At`
(and `Events.Count`, `Ui.Focus` and `Physics.Pause`, which give numbers or nothing). The
engine's function for C# already takes a place for the answer's text and its room, and
answers how long the whole text is; Fusion handed it no place. The trees gained one form,

```text
(engine.text OP LINE ((AT number) ...) ((text ...) ...) BACK)
```

which is `(engine ...)` with a local `char[]` the engine writes into, as far as it has
room, and the length of the whole answer left as number 13 of the call's buffer (the
last that is not the host's, which no answer uses). The walk writes what the library for
C# does (`lib/Calls.cs`, `Ask`): an array of 256 code units from the step's arena, the
call, and, when the answer is longer, an array as long as the answer and the call again;
then a string of the array (`fromchars`). Every allocation is one of the forms the trees
had, so where it is made (the arena, or the persistent heap for a text a static field
comes to hold) is decided as for any array, and the escape proof holds it as it holds any
string. A question that gives text changes nothing, so asking twice shows nowhere; the
second call is one more in the order of the step's calls, which only says which of two
changes was asked first. The library asked that second time with the numbers its first
answer had written over the question (an event's things over the place it was asked
for), so an event whose text is over 256 units was another event's, or stopped the step;
it asks the question again now, as Fusion does (`reach.cs`: the seventh of nine events). `Input.Keys` is the text cut at each line, and no text is no key
(`Array.Empty<string>()`), as the library has it; an event's text is its text only when
the event carries one. **Who answers**: on a desktop and a phone the door's host writes
the text into the array in safe code, each address held to the buffer (`fusion_room.rs`,
`answered`); on the web the page's glue hands the place straight to the player's function
for C#, which already writes there. The emitter's side is `emit/engine.rs` (the place and
the room in the call, the answer's length kept); a module with no such call is the bytes
it was. Lists the engine gives (`World.Tagged`) came on 24 Dec 2026 ("Every question the games
ask", below).

**A data file's table** waited on a decision here (tables baked into the game
at export, or loaders compiled). It was decided on 6 Dec 2026, and the loaders are
compiled: "Data tables", below.

**More of C#**, each held to .NET by `reach.cs`:

- **A number written with the culture named**: `x.ToString("0.0",
  CultureInfo.InvariantCulture)` is `x.ToString("0.0")`, since the invariant culture is
  the only one the engine's .NET has; any other culture named is refused
  (`refuse/text-provider.cs`). **`0.#` and its kin**: as `0.0` writes it, then without the
  zeros it ends in and without the point when nothing follows it (`-0.04` is `-0`, as
  under .NET); `0.0#`, `000` and `#,##0` are laid out too ("Text"), and a comma after the last
  digit, which divides by a thousand, is refused (`refuse/text-format-optional.cs`).
- **A `float` written with `0.00` was another text than .NET's, and is .NET's now.** .NET
  cuts a `float` at seven significant digits before it cuts at the last place, and a
  `double` at fifteen; Fusion cut both at fifteen (`2.675f` as `0.00`: `2.68` under .NET,
  `2.67` here). Found by this slice's grid, where the format was first run on floats:
  `Text.cs` has `FixedSingle` for it, the last function of the file so that every tree
  above it is the tree it was (`text.ir` only gained lines).
- **One `char`'s case**: `char.ToUpperInvariant(c)` and `ToLowerInvariant` are the case of
  the one-character string, by the tables `ToUpperInvariant` of a string has; held on
  every code unit there is. `char.ToUpper`, the same answer in the engine's .NET, is not
  Fusion's yet and refused (`refuse/char-upper.cs`).
- **`double.IsInfinity`, `IsPositiveInfinity`, `IsNegativeInfinity`, `IsFinite`**, and of a
  `float`: compares, which no not-a-number's bits can change.
- **A tuple taken as a tuple of wider numbers** (`cond ? (0, 0, 0, 1) : (x, 0, z, w)`
  where four `double`s are wanted): worked out once, each item widened. A `long` into a
  `float` is refused, as a cast of one is (`refuse/tuple-long-float.cs`).
- **Patterns that name what they matched**: `Find(name) is int at`, `x is var y` and a
  `var k` arm of a `switch`; `pair is (double x, double z)` of a tuple or of one that may
  be none, with items named, tested or left; `keys is { Length: > 0 } some` of an array or
  a string and `{ Count: ... }` of a list (none does not match).
- **Patterns of any value** (since 23 Dec 2026, `dotnet/Fusion.Patterns.cs`): a name beside a
  test (`Row(me) is >= 0 and int c`), fields and properties to any depth (`{ Weight: > 3 and
  var w, Within: null }`, `{ Within.Weight: 6 }`), a tuple's items, what may be none, `and`,
  `or`, `not`, in `is`, in the arms of a `switch` and in a statement's sections, of a number, a
  text, an object, a struct, a tuple or a nullable. What is tested is worked out once and kept,
  and each part tests what is kept, in the order written. `gaps.cs` holds them to .NET. A
  pattern of what stands where in a list (`[1, ..]`) is refused (`refuse/pattern-list.cs`).
- **`text += more`**, of a name, an element or a field, the place found once.
- **A `params` array**: the array itself, or the one C# makes of what is written, its
  items worked out in their turn. A `params` span is refused (`refuse/params-span.cs`).
- **`(One)MemberwiseClone()`** in a sealed class of the script's: a new object, each field
  the one's own; what a field holds is not copied, as under .NET. A class others may stand
  below is refused (`refuse/clone-open.cs`).
- **A place read and written inside an expression is found at its turn.** In `k > 5 &&
  a[F()]++ > 0` the walk set `F()` aside before the statement, so it ran before `k > 5`
  and when the `&&` did not go on (found reading this slice, older than it). What finds
  such a place is now worked out inside the expression where C# works it out
  (`Fusion.Heap.cs`, `Holding`); no held tree moved. A compound assignment used as a
  value, `(bag[i] += dt) >= 4`, is compiled the same way.
- **An element counted from the end, and a part, read** (`xs[^1]`, `text[(at + 1)..]`,
  `xs[1..^1]`, since 23 Dec 2026 of a list, a text and a span too): the array once, its
  length less the number, and that element, checked as any index is; a part is a text or an array of its own, or the span's own
  elements, and one that is not there stops the step on its line. Written, a place counted
  from the end is refused (`refuse/index-end-write.cs`, `index-from-end.cs`).

**What it does not do, and why.** `foreach` over a sequence and LINQ as one loop was not
built: counted first, the open world has one LINQ call
(`Concat`, in a loader), no `yield`, and every other `foreach` it has
is over an array, a list, a span, a string or a dictionary, which the trees had.
`s.StartsWith("Pad")` with no `StringComparison` was still refused then, and was the largest
root that was not data (39 methods of the open world, 11 first). What stood in the way: the
engine's .NET host for `frost run` and `frost test` compared by the invariant
culture with ICU, its exports compiled ahead of time set `InvariantGlobalization`, under
which the same call compares code units, and the two differed for strings with characters
ICU ignores. That has ended: the host runs with invariant globalization too, so the
call compares code units on every route (`fixtures/csharp/text`), and Fusion answers
it so since 7 Dec 2026 ("Text compared by culture"). NetWasm's own choice, by its documentation
(`docs/corelib-runtime.md`, MIT), is that overloads that would select the current culture
compare ordinally.

**NetWasm.** Nothing of its compiler or tests was read for this slice: it compiles IL,
where a `foreach`, a pattern and a tuple arrive already lowered by the C# compiler, so it
has no construct of these to take an idea from. Its documentation was read for two
questions: how text compares (`docs/corelib-runtime.md`, above) and how a string crosses
to a host (`docs/static-native-interop.md`: a result is decoded from the callee's
buffer). Fusion's text comes back the way the engine's own library for C# already asks
for it, into an array the caller made.

**What holds it.** `what_the_open_world_asked_for_next_gives_what_dotnet_gives_and_asks_the_engine_the_same`:
`reach.cs` (30 methods) against .NET in node, 257 calls, six stops on .NET's lines, every
call of the engine written down on both sides and equal (texts of no key, one key, three,
and 70 in an answer longer than the first room; a text asked for twice by both; events of
four kinds, one with a text longer than the first room), every code unit's case, 221
numbers written seven ways from each of four seeds. `a_text_the_engine_gives_back_comes_through_the_door_whole`
(`tests/fusion_native.rs`): through the native door, a thing's text field with a letter
outside ASCII, four units of room first. `a_call_that_gives_text_back_is_written_into_a_local_array_of_chars`:
what the reader and the emitter refuse of the form. **Not run**: a browser player with a
call that gives text back (the page's glue is unchanged and hands the place on).

## Data tables

Since 6 Dec 2026 (decided that day: **the loaders are compiled, and nothing is
baked at export**). A game reads its tables from data files as it starts, with code of its
own over the engine's `Data.Get`: rows of a file in the order of their names, each read
into what static fields keep, an exception of the game's own thrown where a row is wrong.
That code is now Fusion's as it is written, so one loader reads a table under both routes
and replay holds by the rule Fusion already has.

```csharp
public readonly struct Row                        // the game's own: one `[name]` of a file
{
    readonly Table table;
    public readonly string File, Name;
    public double Num(string field) => table.Has(Name + "." + field)
        ? table.GetNumber(Name + "." + field) : throw new DataError($"{File}: [{Name}] {field} is missing");
}

foreach (Row row in Rows.Of("data/stalls.toml"))   // names in a `SortedSet<string>`, in order
    stalls.Add(new StallDef { Keeper = row.Text("keeper"), Price = row.Num("price") });
```

**What is Fusion's own.** A `Table` is the engine's `FusedTable` (`dotnet/lib/FusedTable.cs`)
and a `SortedSet<string>`, made with nothing or with `StringComparer.Ordinal`, its `FusedSorted`
(`lib/FusedSorted.cs`): `[FusionCompile]` classes written in what Fusion compiles and
compiled with the script, as the dictionary and the set are (`dotnet/Fusion.Data.cs` turns
each use of .NET's into a use of them). Neither has type parameters, so each is written
into the trees only of a script that uses one: **a script that reads no table has none of
it**, and every held module and tree of before is byte for byte what it was. A struct of
the script's that holds a table (the `Row` above), a list of such structs, a `DataError`
and the loops of a loader were Fusion's already.

**What crosses to the engine: one call, the one .NET's library makes.** `Data.Get(name)`
is call 50 (`DataGet`) with the name, asked as a call that gives text back is asked
("Reach"): into 256 code units first and, for a longer file, again with room for all of
it, exactly as `lib/Calls.cs` asks. The engine answers the file's values as one text, an
entry for each value (its path, its kind, the value; `src/csharp/tables.rs`). **No call
was added, no host has a line for it and the door's ABI is as it was**: a desktop's door
and the page's glue already answer every call the library can make. Under .NET
`Table.Read` makes a sorted dictionary of boxed values of that text; `FusedTable.Read`
makes the paths in ordinal order with a kind and a value each, a later entry of one path
in place of an earlier, an entry cut short left out, as `Table.Read` does. A file the
project has not is the engine's refusal: the step stops on the line that asked, as .NET
throws `EngineError` there.

**A number is .NET's to the bit.** The engine writes a number as the shortest digits
that read back to it (Rust's `{:?}`: `0.30000000000000004`, `1e16`, `5e-324`, `NaN`,
`inf`), and .NET's `double.Parse` reads the nearest `double`. `FusedTable` reads the same
one: a whole number of fifteen digits or fewer times or over a power of ten up to
10^22 is one exact operation; anything else is the quotient of two whole numbers of any
size to 56 bits, with whether anything was left, cut to the bits a `double` has there
(53, or fewer below 2^-1022) with a tie to the even. `inf` and `-inf` are what
`double.Parse` throws `FormatException` for: `Data.Get` of such a file stops the step on
its line under both. The parser reads what the engine writes and what .NET's `R` writes
(a sign, digits, a point, an exponent of either case, `NaN`); what else `double.Parse`
takes (spaces around, a comma between thousands, `Infinity`) the engine never writes, and
it stops the step.

**How text and rows are owned.** Nothing new: the answer is a `char[]` of the step's
arena and a string made of it, the table's arrays and strings are `new`s of the engine's
C#, and a row is a struct of the script's. So where each is made is decided as for any
`new` ("Static fields": what a static field can come to hold is made in the persistent
heap from the start, the rest in the arena, which the next step starts empty), the escape
proof holds them, and what a loader keeps lives under the collector's rules: a table is
let go of when no static field reaches what was read of it, and a moved string is the
same string. A loader that keeps a text it read (a name, a line of words) makes every
text of every table lasting, as placement by place does ("An outside reading", 6); the
collector lets go of them between steps.

**Refused, each with its reason** (`refuse/table-*.cs`, `sorted-*.cs`): `new Table()`,
`Set` and `Remove` (a table is read; one a step fills is for `Save`, which is not
Fusion's), `Number`, `Text` and `Truth` (the names before `GetNumber`, `GetString` and
`GetBool`, which tell the engine once a line), `Paths` anywhere but a `foreach`, a
sorted set by a comparer that is not `StringComparer.Ordinal` or of anything but strings, its other
methods, and one in a static field.

**A table in a static field is in the world**, as everything a static field holds is
("Static fields", "Kept with the world"): alone, in a row a list holds, in whatever
Fusion keeps. What the world keeps of it is what it is under Fusion, an object of
`FusedTable`'s fields: its paths, kinds, numbers and texts, each array as long as the
entries (`Read` cuts them to that after an entry cut short or a path given twice), and
how many. Fusion's side had nothing to add: it is a class as any (`fusion/kept.rs`,
`collect.rs`). **.NET hands out the same run of numbers**: `Table.Fused` (`lib/Table.cs`)
makes the engine's own table of a `Table`'s values, once for a table and anew after a
`Set` or a `Remove`, and the code written for the script's static fields keeps that in
the table's place (`dotnet/Fusion.Kept.cs`, by name and in what is walked as the script
runs); coming back, `Table.Of` gives the `Table` such a one is, the same one each time,
so that rows which held one table hold one again.

**What holds it.**

- `a_data_file_s_table_and_its_loaders_give_what_dotnet_gives_line_and_words`
  (`tests/fusion_oracle/table.cs`, `RunTable.cs`, `table.mjs`, `table.rs`; `table.ir`
  held byte for byte to the walk): 119 calls against .NET in node, both over a stand-in
  for the engine that answers `Data.Get` from `tables.txt` and writes down every call.
  What a table answers for 30 paths of five files (a value, none, another kind, a later
  entry of the same path, an entry cut short, an empty text, text with U+001F in it,
  letters outside ASCII and a pair of surrogates in a path and in a value), `Count` of a
  list with a gap, of the file itself and of no path, the paths' order, **399 numbers of
  every size the engine writes** (subnormals, the largest, 2^53 and the number after,
  -0, what is not a number), a file shorter than the first room and files longer, asked
  for twice by both. 24 stops on .NET's lines: `inf` and `-inf`, a file the project has
  not, a table, a path and a name that are null, what a call is given worked out before
  the table is found to be null, a sorted set added to while it is gone over (an item it
  had, and one it had not). A loader of rows into static fields, called nine times and
  read back after each: files that load, **a column that is missing and one of the wrong
  type, each a `DataError` on its line with its words** (`DataError: data/gappy.toml:
  [row_b] name must be a text in quotes`), a file with no rows, and after each stop what
  the class was left keeping; the same loads inside a `try` that catches `DataError`.
  It passes the same with `FROST_FUSION_COLLECT=every`.
- `the_numbers_the_oracle_reads_are_the_engine_s_own_text_of_each` (`src/csharp/tables.rs`):
  each of the 399 is the text `flat` writes for the bits its path names, and an infinity
  is `inf`.
- The game `fixtures/csharp/tables`: a market that reads its stalls from a data file at
  its first step, again every 90 steps, and every 37 steps a file with a wrong row, whose
  `DataError` it catches, keeping for that step what was read before the row. What it
  read (names with letters outside ASCII, a price of -0, the largest `double` and the
  smallest) is kept in static fields, with the rows themselves (a list of structs that
  hold one table between them) and a table of its own, asked again in every later step:
  all of it in the world, and written into text fields. Under .NET and as the machine
  code an export makes, every byte of the world equal after each of 240 steps (what
  the static fields hold among them, as each route wrote it down), to the 241 checksums
  kept; then put back, by a snapshot to step 40 and by a seek to step 20, and played on
  for 45 steps each to the checksums it had, over a refused load and the reload after it
  (`recorded_worlds_match_dotnet_and_the_native_door_to_the_last_bit_at_every_step`, also
  with `FROST_FUSION_COLLECT=every`, where the rows and their table are moved before
  every step); its `replay` is `frost test`'s, which plays it under .NET and puts it back.
- The open world (not in the repository; the oracle's README says how): 699 of its 832 methods
  compile where 641 did, and all 699 are in one module of 1,435,848 bytes that node takes.

**Not done, and not measured.** (`foreach` over `a.Concat(b)` of two files'
rows is Fusion's since 8 Dec 2026, "The step's arena".) A browser player was not run with a module that reads a table (the
page's glue is unchanged and hands the call on). No time was measured: a table is parsed
again at each `Data.Get`, under Fusion as under .NET. The open world's files, loaded in one
step, fit the step's arena, and what its static fields keep fits the persistent heap of 4 MiB
(not of 1, which stopped it at step 0, nor of 2): its recorded run of 1,704 steps is held under
Fusion since 9 Dec 2026.

### Saves (since 10 Dec 2026)

`Save.Get`, `Save.Set`, `Save.Delete` and `Save.Slots` are the engine's calls, as `Data.Get`
is (`lib/Save.cs` asks the engine through its one function, with pointers Fusion has not, so
the library class is not marked for Fusion: the walk writes what each method puts in the
call's buffer, line for line, as for `World` and `Data`). A slot holds a table: `Save.Get`
reads the engine's text into the library's `FusedTable` as a data file's is, and gives none
when the answer's first number says the slot holds nothing. A step makes its own table for
`Save.Set` with `new Table()` and `Set` of a number, a truth or a text, and `Remove`: the
library's table changes where it is, its arrays always as long as its entries (what is kept
of it in a static field is what .NET's `Table` hands out), and `Write` makes the text .NET's
`Table.Write` makes, a number as .NET writes it with `R`. A text set to none is kept as none,
which `GetString` passes over as .NET's does. Every `Set` and `Remove` is a change, even of a
path a table has not (.NET's sorted dictionary counts it so), and a `foreach` over a table's
`Paths` changed meanwhile stops the step as the loop goes on, after its last path too, where
.NET throws. How many times a table was changed is not kept with the world, no more than
.NET's own enumerator version is (`kept.rs`, `kept`; `Fusion.Kept.cs`, `Counts`), so a
recorded checksum of a game that keeps a table stays: a table put back is made again and
counts its changes from nothing. No `foreach` is in flight when the world is put back, under
Fusion or .NET: that is done between steps, a step runs whole, and a method that `yield`s or
is `async` is refused, so every loop begins and ends in one step. Held by
`crates/frost_remote/tests/fusion/saves`: slots read empty and full, set of numbers, truths,
texts and none, a path removed, a slot emptied and the slots listed, and a table in a static
field changed and walked in every step, against .NET every byte for 120 steps and put back to
steps 40 and 20; and by the tables fixture's recorded checksums, which do not move.

`PadLeft` and `PadRight`, with or without a character, are the engine's text too
(`frost.text.pad`, at the end of `src/fusion/text/Text.cs` so that no other function's lines
move): as it is when the string is as wide already, and a stop for a width below zero where
.NET throws.

## Text compared by culture

Since 7 Dec 2026, a `[FusionCompile]` class compiles text compared with no rule named:
`s.StartsWith(what)`, `s.EndsWith(what)`, `s.IndexOf(what)` and `s.LastIndexOf(what)` of
two strings with no `StringComparison`, `a.CompareTo(b)`, `string.Compare(a, b)`,
`list.Sort()` and `Array.Sort(a)` of strings, and a `SortedSet<string>` made with no
comparer. A game writes the first of an action's key (`k.StartsWith("Pad")`) and of a
row's name (`row.Name.StartsWith("track_")`): it was the largest root of what the open world
could not compile, and 59 more of its methods compile for it.

**C# says each compares by the current culture's rules. The engine's .NET has no
culture, on any route**: `frost run`, `frost test` and `frost dev` start .NET
with invariant globalization (`csharp/sdk.rs`), and every export compiles a game's C#
with `<InvariantGlobalization>true</InvariantGlobalization>` (`csharp/ship.rs`,
`csharp/web.rs`). There, by .NET's own documentation and by the proof below, each of
these compares code units and nothing else: `"\u00adPad".StartsWith("Pad")` (a soft
hyphen first) is `False`, a capital is before a small letter, `e` and a combining accent
are not `é`. `fixtures/csharp/text` holds 54 such answers to one world under `frost run`
and compiled ahead of time. (Before, the host compared with the system's Unicode
library and the exports did not, so the same game played two ways; from 6 Dec 2026 until
then Fusion answered `StartsWith` and `EndsWith` only inside ASCII's printable characters
and stopped the step outside them. That stop is gone: there is one answer now.)

**What Fusion does: the code units' answer, for all text.** The engine's own text
(`FusionText` in `src/fusion/text/Text.cs`, compiled by the walk as the rest of it):

| C# with no rule named | is | gives |
| --- | --- | --- |
| `s.StartsWith(what)`, `s.EndsWith(what)` | `Starts`, `Ends` | what they give with `StringComparison.Ordinal` |
| `s.IndexOf(what)` | `Find` | the same; a text of no characters is found at 0 |
| `s.LastIndexOf(what)`, and with `StringComparison.Ordinal` | `FindLast` | the same; a text of no characters is found at the text's end |
| `a.CompareTo(b)`, `string.Compare(a, b)` | `Compare` | .NET's very number: how far apart the first two code units that differ are, or the difference of the lengths when none do; a string that is null is before every other, by one |
| `list.Sort()`, `Array.Sort(a)` of strings | `FusedSort` by `string.CompareOrdinal` | the code units' order; two strings it finds equal are the same text, so where .NET's own sort leaves them is not seen |
| `new SortedSet<string>()` | `FusedSorted` | the set made with `StringComparer.Ordinal` |

`string.Compare`'s number is not `string.CompareOrdinal`'s, though the sign is: of `"ab"`
and `"a"` the first is 1 and the second 98, since `CompareOrdinal` reads past a string's
end (`Order`, "The library"). The two texts are worked out first, in the order written,
and one that is null stops the step on the call's line as .NET throws for it
(`a.CompareTo(null)` is 1, and `string.Compare` takes both). Still refused, each with its
reason: any `StringComparison` but `Ordinal` (`refuse/text-culture.cs`: Fusion has no
culture's rules and no comparison that ignores case), `string.Compare` given anything
besides two strings, `IndexOf(what, from)` (`refuse/text-from.cs`: until 7 Dec 2026 a
`from` written as 4 was read as `StringComparison.Ordinal`, whose number it is, and
searched from the start), a string's `CompareTo` through a generic
constraint (`refuse/generic-constraint.cs`), `BinarySearch` of strings and `Sort` of a
part of an array of them (`refuse/list-sort.cs`), a sorted set by another comparer
(`refuse/sorted-culture.cs`), and `ToUpper()` and `ToLower()` (`refuse/text-upper.cs`:
.NET answers them as `ToUpperInvariant` and `ToLowerInvariant` here, which Fusion has).

**The proof** (`tests/fusion_oracle/StartsProof.cs`, compiled with `Text.cs` itself and
run by `text_with_no_rule_named_is_dotnet_s_by_code_units_on_87_million_cases` under the
oracle's .NET, which runs with invariant globalization as the engine's does: `walk.sh`
writes it into the walk's `runtimeconfig.json`, and the proof ends at once under a .NET
that passes over a soft hyphen): 87,482,170 cases, three questions of each, 262,446,510
in all. Of a case from its start: `StartsWith`, `IndexOf` and `CompareTo`; from its end:
`EndsWith`, `LastIndexOf` and `string.Compare`. Each is asked of .NET with nothing named,
of .NET with `StringComparison.Ordinal` (for the order, the sign of
`string.CompareOrdinal`), and of the engine's text. The cases: every printable character
of ASCII with every one of the 65,536 code units before it, after it and alone, as the
text and as what is sought (74.7 million); every text of up to two printable characters
with every one of up to one, both ways round; every text of up to three of ten characters
(letters of two cases, a hyphen, an apostrophe, a zero, a line's end, a soft hyphen, a
combining accent, a joiner) with every other; six million drawn texts, what is sought
being the text's own start or end with one character of either changed to anything, or
with anything at all past the character after it; 200,000 pairs of texts of up to 96
characters alike but for one character or their lengths (.NET compares long texts
several characters at a time); and 24 edges by name, each with the code units' answer
written beside it (no text, a soft hyphen, a zero, an accent composed and not, a pair of
surrogates and half of one, the last of ASCII). **None of the 262 million answers was
another than .NET's**, and .NET's with nothing named was never another than its own with
`Ordinal`. The proof runs on the host's .NET; the other routes are held to it by a game,
`fixtures/csharp/compare` (since 8 Dec 2026): `string.Compare` and `CompareTo` of 24 texts
each with each, one text a step, every number folded into what the step keeps, so the
world's checksum after each of its 48 steps holds each very number, not only its sign.
Its recorded run is `frost run`'s, and it is played to that run exported for the desktop
compiled ahead of time (`csharp_aot.rs`) and as Fusion's machine code
(`fusion_native.rs`), both by `frost test --exported` in the gate too, and in a page as Fusion's module, as .NET
interpreted and as .NET compiled ahead of time (`web_csharp.rs`).

**What holds it.** `text_with_no_rule_named_is_compared_by_code_units_as_dotnet_compares_it`:
`starts.cs` against .NET in node, 19,507 calls. 51 texts each against each, seven ways
(`StartsWith`, `EndsWith`, `IndexOf`, `LastIndexOf` bare and with `Ordinal`, `CompareTo`,
`string.Compare`): a game's own (a key, a row's name, a line of words), ones a culture
has rules for (a soft hyphen, a combining accent, a zero, a pair of surrogates, a space
of no width) and the words of `fixtures/csharp/text`; lists and arrays of up to 90 of
them sorted with nothing named and sorted sets made with none, a string that is null
among them, each summed character by character; and the calls as a game writes them.
18,945 give .NET's number and 562 stop on .NET's line for a text that is null, after
both were worked out and after a `finally`; none stops otherwise (of the 2,236 calls of
6 Dec, the 855 that stopped with Fusion's sentence each give .NET's number now).
`starts.ir` is held to the walk byte for byte. The open world: 789 of its 832 methods compile,
as before this rule was widened (none of the 43 others waits on text), and all 789 are
in one module of 2,004,730 bytes that node takes, 46,950 fewer than with the stop and
its sentence at every call.

## A `ref` to a place

Since 6 Dec 2026: three uses of `ref` beyond a caller's own local, each as a game writes
them. The open world keeps its cooldowns in five columns and reaches the one for a slot through
`static ref float Wait(ref Tick f, int row, int slot)`; it counts timers down with
`Down(ref f.Health.Guard[row], f.Dt)`; and its abilities and behaviours are classes whose
virtual methods are handed the step's bundle (`Strike(ref f, row, d, index)`).

**Which lifetimes Fusion can prove, and why none of these needs a `ref` to outlive
anything.** The collector of the persistent heap runs only between steps ("The
collector"), and a `ref` is a local: none is alive at a collection, so nothing here
depends on what the collector moves. The step's arena never moves what is in it. A
column does not move or change its length while a step runs (what a step spawns and
despawns is done when it returns). What could go wrong is not a place that is gone but
**a place that is read or written two ways at once**, and a `ref` that would have to
cross a function, which the escape proof forbids (`fusion/escape.rs`: a `ref` is a local
alone, never a parameter or what a function gives back). So none of the three makes a
`ref` cross a function:

- **A method that gives back a `ref`** (`Fusion.Chosen.cs`) is compiled when it does
  nothing but choose: it is static, takes numbers, columns and bundles, and its body is
  only `if`s over its number parameters and `return ref` of a row of a column, the row a
  number of its parameters. What it gives is then a function of the numbers it was asked
  with and of nothing else. It is two functions of the trees: `NAME` gives the value at
  the place and `NAME.put` writes one there. `Wait(...)` read is the first. `Wait(...) =
  x;` finds the place first (a row outside the column stops the step there, as .NET
  throws before it works `x` out), works `x` out and writes it. `ref float w = ref
  Wait(...);` works the numbers out once and keeps them, finds the place, so that a row
  outside the column stops the step where the `ref` is taken whether or not it is ever
  used; every `w` after is the first function of the kept numbers and every `w = x;` the
  second. Refused: a method that reads anything else to choose, or does anything else
  unless it gives back an address (below); `+=` and its kin on what it gives, or
  handing that on by `ref` (`refuse/ref-chosen-add.cs`).
- **A row of a column or a static field handed by `ref`** goes in as a value and comes
  back beside what the method returns, as a local does. That is .NET's result only when
  nothing else reads or writes the place while the method runs, and the walk holds that
  over the C# (`Aliased`): the method handed it, and every method it can come to call,
  never names that column or that static field; calls nothing chosen while the step runs
  (a virtual method, an interface's, a delegate); and, for a column, never asks the engine
  for what it reads of the world's columns where they are (a field's value, where a thing
  is, a sound at a thing, the ground: `World.Get`, `Placed`, `Bone`, `Sound.Play`,
  `Ground.At`, `Screen.Project`, `Ray`; since 8 Dec 2026 any other call of the engine's,
  `World.Find` among them, may be asked); and gives nothing of .NET's or of the engine's a
  delegate or an object behind an interface, through which it could call the script back
  (a dictionary's method, but `ContainsValue`, calls back only its keys' comparing, which
  for every key Fusion's dictionary takes, whole numbers, strings, things and tuples of
  them, is .NET's own or a thing's two numbers). The place is found before the call, in the order written
  (a row outside the column stops the step there), read into the call and written when
  the method comes back. **And when the method stops**: under .NET what it wrote through
  the `ref` is in the world already, so the call is in a `try` of its own that writes
  back what the method had written (`copies.rs`, the version that gives it back) and
  then lets the stop go on as it was, its line and words unchanged. Refused, each naming
  what stands in the way: a method that names the column itself
  (`refuse/ref-place-named.cs`), one that asks the engine for a field (`ref-place-asks.cs`), an
  element of an array or an object's field (`ref-place-element.cs`: the method could
  hold the array or the object), one column twice in one call.
- **A virtual method handed a bundle.** A bundle is its parts and its numbers by name,
  the same for every method handed one, so the function that chooses which method runs
  takes them and hands them on. Since 8 Dec 2026 a virtual method may take a value by `ref`
  and give one by `out` too: the chooser takes what the method takes, calls the method of
  the object's class, writes what that method handed back into its own names and hands
  them back as its own struct (`R.` of the method called), in the shape a method writes,
  so a `try` above sees what was written before a stop as it does for any method
  (`virt.cs`, `Handed`, against .NET: a `ref` and an `out` through two classes, a `void`
  one by `ref` alone).

**What it costs.** A `ref` local of a chosen place is a call at each use, of a function
of a few comparisons. A place handed by `ref` is a `try`
around the call, which makes a second copy of the methods it reaches. Neither was
measured for time.

**What holds it.** `a_ref_to_a_place_a_method_chose_or_was_handed_leaves_what_dotnet_leaves_after_every_step`:
`refs.cs` under .NET and in node, six sizes of two parts, eight steps each, a turn a
step; one hash of every column and of what is kept after each of the 48 steps is
.NET's, with four rows at a time, one at a time and with nothing folded. 11 of the steps
stop, each on .NET's line: six in the method that chooses, for a `ref` taken to a row a
part has not (three of them never use it, three would have written a value that is then
never worked out, which a column shows); three where such a row is handed by `ref`; two
where a method divides by zero after it wrote through its `ref`, which the column then
holds. One turn catches what a method threw after it wrote through its `ref`, and the
column holds that too. The open world: 788 of its 832 methods compile where 769 did, all 788 in
one module of 1,997,409 bytes that node takes. **Not run**: a game of the engine's own
with these under .NET and as machine code (the door's columns are the same memory the
trees write, but no recorded game has a place handed by `ref`).

**A field of what the script keeps** (`ref s.NextWave`, since 8 Dec 2026) is handed as a
static field is. It can be reached only through the struct itself, which C# lets no
lambda capture and no field hold, so only a method handed the struct by `ref` in the
same call could reach it; such a call is refused (`refuse/ref-kept-whole.cs`), and
nothing else is looked for. `refs.cs` hands `kept.Sum` to `Cool` in its fifth turn.

**Still refused in the open world for a `ref`**: `Hud.Run` hands a row of a column to a method
that also draws (it asks the engine); `Arc.Run` calls a virtual method with two numbers
by `ref`.

### A `ref` given back into an object's memory (since 10 Dec 2026)

The kart racer's largest root (99 of its methods stop here first, and 4 more at "gives
back a `ref` and does more than choose a place") is one shape:

```csharp
ref Event Emit(EventKind kind, int who)
{
    if (EventCount >= MaxEvents) { EventsDropped++; scratch = default; return ref scratch; }
    ref var e = ref Events[EventCount++];
    e = default; e.Kind = kind; e.Who = who;
    return ref e;
}
// used as: ref var e = ref Emit(EventKind.Lap, who); e.Arg = lap + 1;
//      or: Emit(EventKind.Go, -1).Text = "GO!";
```

It counts and writes, so it is not a choice of a place that can be asked again (the form
above), and what it gives is a place in the object's own memory, not a row of a column.
The design: **a function may give back an address, when every place it gives is in the
arena or the persistent heap.**

- **What may be given.** Each `return ref` is an element of an array (`Events[i]`), a
  field of an object (`this.Last`), a static field (`scratch`: the kart racer's is one), a
  row of a column (one a method chose by reading the world, say), or
  a field of a struct inside any of these, or a `ref` local bound to one of those or to
  another such call (`Fusion.Chosen.cs`, `GivenPlace`). Never a local or a parameter (it
  could be the caller's local), a list's element (its array moves when it grows) or a
  place a method chose (no address: `refuse/ref-return.cs`). `+=` and `++` on what it gives,
  which would call it twice, are refused (`refuse/ref-given-twice.cs`). A method that gives back
  through `out` or `ref` as well, or changes its struct, is refused. `escape.rs` holds the
  rest over the trees: no way in from outside the step gives back a `ref`, and a `ref` is
  never a field, an element or a parameter. A local's place is the function's own locals,
  which have no address (the emitter takes a `ref` of no such place), so every address a
  function can give is of the arena, the persistent heap, the static fields, the kept
  struct or a column, none of which moves or goes while the step runs.
- **Why the place outlives the call, and every use.** The step's arena never moves or
  frees anything while a step runs, and the persistent heap's collector runs only between
  steps ("The collector"), when no `ref` local is alive (a `ref` is still a local of a
  function: it cannot be stored, handed out of the module or kept past the step). An
  array a field stops naming while the `ref` is held is still where it was, as under .NET,
  where the `ref` keeps it alive.
- **In the trees and the emitter.** `(returns T&)`, and the function's value is the
  place's address, worked out after the same checks a read of the place makes (no object,
  an index outside the array: the step stops on .NET's line, before anything is written).
  A `ref` local bound to such a call holds the address; a field read or written through it
  is a load or a store at the field's offset; `Emit(...).Text = x` is the same without a
  name. wasm2c's check of the buffer stands behind every such access, as behind every
  other, so a fault of the emitter still cannot leave the buffer: the sealed route's rule
  is untouched. A call of such a function stands for the place it gives (`places.rs`):
  read, it is the value there; as a place, its address; `(ref (call ...))` is the address
  itself. The optimiser never folds one into its caller (`fold.rs`), where a value would
  stand for a place.
- **What is stored through it lasts when it must** (`lasting.rs`): a field written through
  a `ref` of `T` is an edge into the node of `T`'s field, the node a write of
  `Events[i].Text` reaches already, so a text or an object stored there is made in the
  persistent heap whenever any `T` can be held by a static field.
- **Two names for one place are one place.** Unlike the chosen form (a value read in and
  written back), the address is the place: two `ref`s to one element see each other's
  writes, and a write through the `ref` is seen by a read of `Events[i]` at once, as under
  .NET. Nothing is copied, so a stop after a write leaves the write, as .NET leaves it.
- **What it costs.** One address worked out at the call; each use a load or a store, which
  is less than the chosen form's call at each use.
- **What holds it.** A game of `frost_remote`'s (`crates/frost_remote/tests/fusion/given`):
  an `Emit` of this shape on an object a static field holds and on one made in the step;
  its fallback a static field; a chain `Emit(...).Text = ...` with a text made in the step
  on the lasting object; two `ref`s to one element; the array replaced while a `ref` into
  it is held; one such method giving what another gives. The same world, every byte, after
  each of 120 steps under .NET and as machine code through the native door, and put back
  to steps 40 and 20. `refuse/ref-return.cs` is a parameter given back. **Not held yet**:
  the index past the end and a stop after a write inside a `try` (a stop of .NET's own,
  which the game's door does not compare), and the optimiser's passes one by one.
- **The kart racer by the walk**: 1,251 of its 1,651 methods (1,132 before).

### An element handed by `in` (since 10 Dec 2026)

The kart racer's step reads its race's events with `for (...) OnSimEvent(ref g, in
stepped.Events[i]);`. C# hands an `in` parameter the place, and the method reads the element
where it is, so it would see the element change if anything wrote it while it runs. Fusion
hands the value, as it does for a local (`Fusion.Further.cs`, `Shows`), which is the same
only when nothing can write the element meanwhile. An `in` is a `ref` that is never written
through, so this is the proof a place handed by `ref` has (`Aliased`, above), asked of a
type instead of a column: **nothing the method runs, nor anything it can come to call,
writes an element of an array of the element's type** (`Fusion.Chosen.cs`, `Unwritten`,
over the same walk of the C# as `Aliased`, `Reaches`). Held by the type, it holds whichever
array the method may hold. Writing an element is: being the place of a write, or a field of
it; being handed by `ref` or `out`, or taken by `ref`; a struct's method or property called
on it; a `foreach` by `ref` over such an array; the array turned into another type (an
`object`, a span) or handed to a method of .NET's (`Array.Fill`: only `IndexOf` and
`LastIndexOf` are known to read alone). An array of a type a generic method is given counts
as of every type. A call chosen while the step runs is refused, as for `Aliased`; on a
struct, a number or an object of a sealed class (`ToString` of an `int`, of a
`StringBuilder`) which method runs is known, and is followed (so `Aliased` takes these
too). A struct's method that changes the struct, called on an element's type and handed
one by `in`, is refused.

**What the script keeps, by `in`.** The kart racer hands its `[State]` struct to 16 methods
as `in Game g` (`CineHold(g)`). Fusion lends what is kept to a method by `ref`, as the struct
itself, never a copy; an `in` is a `ref` C# never lets the method write through, so a method
taking the kept struct by `in` takes it as one by `ref` does (`(state g Game)`), and a call
hands it `(ref g)`. Nothing is copied, so the method sees what .NET's sees.

**A struct in what is kept, by `ref` local.** `ref StageSt st = ref g.St;` (8 of the kart
racer's methods) is a `ref` local of a field of the kept struct, which is memory of its own
while the step runs, so its address is taken as an element's is (`InArenaPlace`). Such a field,
named whole or through such a local, may be handed by `in` (only a method handed what is kept
can reach it: refused when the same call hands that too), and by `ref` as a field of what is
kept is (`HandedPlace`), its place compared by its path in what is kept (`g.St.Up`), so two
fields of one name in two structs are two places and a struct and a field inside it are one
(`KeptPath`, `Overlap`). Held by `looked`: `Spring(ref spot.X, ref kept.Pull.X, ...)` and
`Near(in spot)` with `ref Pos spot = ref kept.Spot`.

In the trees the element's place is found in its turn, as C# finds it (no array, or an
index past its end, stops the step where .NET throws), as a `ref` local, `(let L in.N T&
(ref (index ...)))`, and read when the call is made; the call's other values are then
worked out and kept in the order written. A field of an element (`in m[i].At`, a struct
inside it) is handed so too.

- **What holds it.** `crates/frost_remote/tests/fusion/looked`: an object's array of a
  struct with a text and a struct inside, each element handed by `in` to a method that
  hands it on by `in`, writes another array (of `double`) and makes text with a
  `StringBuilder`; the kept struct handed by `in`, on to another method by `in` and read
  by value into an `in`; `Read(Next(), in feed.Marks[next % n])`, where the index reads what
  `Next()` changed; a struct inside an element; an element of an array made in the step.
  The same world, every byte, after each of 120 steps under .NET and as machine code
  through the native door, and put back to steps 40 and 20. Refused:
  `refuse/in-element.cs` (the method writes an element of the type) and
  `refuse/in-element-handed.cs` (it hands such an array to `Array.Fill`).

## The same object

Since 8 Dec 2026, what the rest of the open world asked for that its own methods could not do
without: two objects compared for being the same one, and five smaller things.

**`a == b` and `a != b` of two objects of the script's classes**, and a list's or an
array's `IndexOf` and `Contains` of one when its class (and every class above it) says
nothing of what equal is (no `Equals` of its own, no `IEquatable<T>`), so that .NET's
comparer asks the same question. In the trees it is `(same A B)`, the two addresses
compared; only the truth comes of it. That truth is .NET's because an address names one
object and one object has one address for as long as anything names it: an object is
made where it will last and never copied while a step runs (`lasting.rs`); the collector
gives every name for one object the one new address, between steps; and what keeps the
static fields by value numbers each object the first time and names it by its number
after, so two fields that held one object hold one again when the fields are put back,
on both routes ("Static fields"). One case is not: an object of a class with no fields
takes no room in the step's arena, so the next object made has its address. Such a class
is refused (`refuse/same-object.cs`), and so is a class that says what equal is
(`refuse/list-sought-equals.cs`: .NET would call its method).

**`List.FindAll`**: the engine's own C# (`lib/FusedList.cs`, `FusedFind.FindAll`), a new
list of the items the method says yes to, each read again from its place after the
method said yes, as .NET's does; what the method may do to the list meanwhile is held as
for `Find` (`Disturbs`).

**What the script keeps given a whole new value** (`s = new GameState { ... }` or
`default`): each field a local of its own, zero, then what the initializer gives in the
order written, which reads the kept struct as it was; then every field written. Any other
value is refused with its reason.

**A beginning that reads how long another class's array is** (`static readonly int[]
byKind = new int[ItemKind.Names.Length]`): the other class begins first, as it would
under .NET, where reading its field begins it; no beginning of a third class may write
the field and no step has run, so its length is that of the array its own beginning
made. Reading what the array holds, or any other field that holds something, as a class
begins is still refused (`refuse/static-reads.cs`).

**What holds them.** `heap.cs`'s `Same` (in node and under .NET: objects of the arena
compared, looked for in a list and an array, none among them, `FindAll`); `collect.cs`'s
`Same`, after every other call of forty rounds, which compares what the static fields
hold after the heap was moved under them, both when the module collects as a game's does
and before every call; `more.cs`'s `Parts`, whose three spawns are handed to the engine
as .NET's library hands them; `refs.cs`'s fifth turn; `statics.cs`'s `Sized`.
**A `StringBuilder` is a list of characters** (since 9 Dec 2026; `dotnet/Fusion.Builder.cs`).
What a builder holds is its characters in order, and an `Append` puts more at their end,
as a list's `Add` does, in a buffer that doubles when it is full: so `Bind` makes the
type the trees' `List<char>`, as it makes a `Dictionary` the engine's own, and a builder
is kept in a field or a static field, handed to a method, held by two names and to the
escape proof as any list is. Only what a builder does its own way is written: how it is
made (empty, with a size, from a string), `Append` of a string, a character, a number or
a truth (each as its text; a null string adds nothing), `Clear`, `ToString()`, and
`Length` and `[i]`, which are the list's count and elements. They chain. A builder that is
null, or an index outside it, stops the step on the line .NET throws on. The text's part
was two functions of `src/fusion/text/Text.cs` (`Append`, `OfList`) until 16 Dec 2026. n
appends of short texts are n units of work, where the string local this replaced made a
new string at each (n²/2 characters).

**Since 16 Dec 2026** a text's units go into a builder at once: `Append(text)` is the
trees' `list.addall` of a text (`emit/append.rs`, `add_chars`: the list grown to the
capacity one `list.add` a unit would grow it to, the units put in by one `memory.copy`,
its version and count on by all of them), where it was a `list.add` a unit, each looking
at the list's room; `ToString()` is `fromchars` of the list itself (`emit/heap.rs`: the
units copied once from its array into the text), where it made an array, copied the units
into it one checked read at a time and copied that again into the text; and an `Append`
of a text joined by `+` (`b.Append("row " + i + ": hp " + hp)`) appends each piece in its
turn (`Fusion.Builder.cs`, `Pieces`), each worked out in the order the joining works them
out, so that no joined text is made at all (a piece that is none adds nothing, as it
joins as nothing; a character is one `list.add`). The text kernel (64 lines a step of
`"row " + i`, `": hp " + hp[i]`, a character, `"100"`, a character, then `ToString()`
and a sum of its characters), its own cost a step (a step less the same game's with an
empty step, `frost run` steps 300 to 1300, medians of three, release `frost`, the same
run checksums on every route): Fusion 145,962 before, 72,248 after; .NET ahead of time
51,654; .NET's JIT about 54,000 as played (`frost bench`; its `frost run` counts are not
usable at this length: its compiler works on beside the game). Where the 146,000 were:
the joined texts 42,000 (.NET 13,000), `ToString()` 20,000 (.NET none), the appends and
the numbers' digits 70,000 (.NET 30,000), the sum 11,000 (.NET 10,000). Held by
`builders.cs` against .NET in node under every set of passes (`Joined`: pieces with none,
a character, a number added before it is joined, side effects in the order `+` has them,
a builder made from none, a builder that is null after its pieces, 20,000 appends); a
copy of half the units, a `ToString` of the list's header, or the pieces in another order
each fail it. `builders.cs` holds it to .NET (every way of making, every kind
appended, a builder in an object's field and in a static field from call to call, handed
to a method, read and written by place, null, and 20,000 lines).

**Since 16 Dec 2026 a whole number goes into a builder as its digits** (`b.Append(n)`, and a
piece `n` of `b.Append("x" + n)`, of an `int`, a `uint`, a `long` or a `ulong`):
`Text.cs`'s `AppendWhole` writes them from the highest down, the characters `Whole` writes,
where the number's text was made in the arena (an array, then a string) and copied in. Floats,
truths and characters go as they went. Measured where the kernel's 20,000 over .NET were (variants
of the kernel, each less the empty step, `frost run` steps 300 to 1300, medians of three): a
literal appended 73 instructions (.NET 47), a whole number 270 (.NET 112), the sum over the
text 11,100 (.NET 7,700). After: the kernel 71,361 -> 45,735, .NET ahead of time 49,623.
`builders.cs`'s `Wholes` holds each kind at its edges to .NET, alone and joined.

The open world: 808 of its 832 methods compile where 789 did (139 of its 155 files whole where 132
were), all 808 in one module of 2,371,072 bytes that node takes.

## The library

Since 5 Dec 2026: what `List<T>`, `Array`, `HashSet<T>`, a string and
`System.Math` do beyond what the trees have a form for. **Each is the engine's own C#,
written in what Fusion compiles and compiled with the script, as the dictionary was**
(`dotnet/lib/FusedSort.cs`, `FusedList.cs`, `FusedSet.cs`, and for strings
`src/fusion/text/Text.cs`); the walk turns each use of .NET's into a call of it
(`dotnet/Fusion.Library.cs`). The emitter gained one thing, a list's elements as a span,
`(span LIST)`, which only the engine's own files may ask for. **A script that uses none of
it has none of it**: the classes are made for the types they are used with as any generic
is, the text's methods are folded out of a module that does not call them, and every held
module and tree of before is byte for byte what it was (`modules.txt`, the `.ir` files).

**Nothing in the library stops the step.** A function the engine wrote has no line of the
script's, so where .NET throws (a list or an array that is null, an index or a range
outside it, nothing to replace) the walk looks first, on the script's own line: what the
call is on and what it is given are worked out once, in the order written, and kept; then
the checks, in .NET's order; then the call.

| C# | is | notes |
| --- | --- | --- |
| `list.Sort()`, `Array.Sort(a)`, `Array.Sort(a, index, length)` | `FusedOrder<T>`, `FusedFloats<T>` | of a number (a `bool`, a `char` and a `byte` among them) and of a struct of the script's with `IComparable<T>` of itself |
| `list.Sort(Method)`, `Array.Sort(a, Method)` | `FusedSort` | of anything, by a static method of the script's named in the call, `string.CompareOrdinal`, a lambda or any delegate |
| `list.Sort()`, `Array.Sort(a)` of strings | `FusedSort` | the sort by `string.CompareOrdinal`: the order of the code units, which is a string's own in the engine's .NET ("Text compared by culture"); since 7 Dec 2026 |
| `list.BinarySearch(x)`, `Array.BinarySearch(a, x)` | `FusedOrder<T>.Search` | the same types as `Sort()`; the complement of where it would go when it is not there |
| `list.Insert`, `RemoveRange`, `Reverse`, `ToArray`, `AddRange` of a list or an array of its type | `FusedList<T>` | a list may be added to itself |
| `list.RemoveAll(Method)`, `FindIndex`, `FindLastIndex`, `Find`, `FindAll`, `Exists` | `FusedFind` | by a static method of the script's named in the call, a lambda or any delegate; `FindLastIndex` asks from the end (since 6 Dec 2026) |
| `new List<T>(other)` of a list or an array of its own type | `FusedList<T>.AddRange` | a list of as many, each item added in order; one that is null stops the step, as .NET throws (since 6 Dec 2026) |
| `list.LastIndexOf(x)` | `FusedSame<T>` | of a number: a `float` that is not a number is found, as .NET finds it |
| `Array.Reverse(a)`, `(a, index, length)`, `Array.Fill(a, x)`, `(a, x, start, count)`, `Array.Empty<T>()` | `FusedList<T>`, `(newarray T 0)` | |
| `HashSet<int>`, `HashSet<long>`, `HashSet<string>`: `new` (nothing or a capacity, then `{ a, b }`), `Add`, `Contains`, `Remove`, `Clear`, `Count`, `foreach` | `FusedSet<T>`, `FusedStrings` | in .NET's order; a string that is null is an item |
| `Dictionary` keyed by a `Thing` or by a tuple of `int`, `long`, `string`, `Thing` | `FusedDictionary<K, V>` | a string in a tuple may be null, as under .NET |
| `Stack<T>` of anything a list holds: `new` (nothing, a capacity, a list or an array), `Push`, `Pop`, `Peek`, `TryPop`, `TryPeek`, `Clear`, `Contains`, `ToArray`, `Count`, `foreach` | `T[+]`, the trees' list | since 9 Dec 2026 (`Fusion.Stack.cs`): a stack is a list used from its end, since .NET keeps a stack's items bottom first as a list of the same pushes holds them, and a push, a pop and a `Clear` are each one change as a list's `Add`, `RemoveAt` and `Clear` are. So it is kept in a static field, handed on and held to the escape proof as a list is; `ToArray` and `foreach` go from the top down, and the step stops where .NET throws: `Pop` or `Peek` of an empty stack, a push or a pop while a `foreach` goes over it. `tests/fusion_oracle/stacks.cs` against .NET, call by call; `refuse/stack-trim.cs` for the rest |
| `ToUpperInvariant`, `ToLowerInvariant`, `Split(char)`, `Split(string)`, `Trim`, `TrimStart`, `TrimEnd` (of white space or one `char`), `PadLeft`, `PadRight`, `Replace(char, char)`, `Replace(string, string)`, `string.Join` of an array or a list of strings, `string.CompareOrdinal`, `Contains` and `Equals` with `StringComparison.Ordinal` | `frost.text.*` | below |
| `Math.Clamp`, `Math.Sign`, `MathF.Sign`, `Math.Min` and `Max` of a `long` | comparisons in place | the step stops for a least above the most, and for the sign of what is not a number, as .NET throws |

**The sort is .NET's own**, comparison for comparison and swap for swap, because a sort
that is not stable leaves equal items in an order that is the algorithm's: an
introspective sort (a quicksort with the median of three for its pivot, an insertion sort
for 16 items and fewer, a heapsort past twice the logarithm of the length), adapted from
.NET's runtime (`ArraySortHelper.cs`, MIT; "Licences" below). .NET has two of them and so
has Fusion: by a comparison (`FusedSort`, .NET's `ArraySortHelper<T>`), and by the items'
own `CompareTo` (`FusedOrder<T>`, .NET's `GenericArraySortHelper<T>`, whose walk towards
the pivot is another); for a `float` and a `double` what is not a number goes to the front
first, in the order .NET leaves it there (`FusedFloats<T>`). A comparison that does not
hold its own order can walk the quicksort off the end of the span, where .NET throws: the
sort gives back that it did, and the step stops on the `Sort`'s line. **The method a sort
or a search is handed is known as the script is compiled**: the library's method is
written once for each method it is handed (`fusedsort_introsort<Card>.lib_bykey`), and the
call of what it was handed is a plain call. **Handed anything else that is a delegate** (a
lambda, a function inside the method, a method of an object, a delegate kept in a name:
"Functions inside methods, and delegates"), the same method of the library is written once
more taking the delegate as a value (`fusedsort_oflist<i32>.called`) and calls it through
its type's chooser; the delegate is worked out in its turn among what the call is given,
and one that is none stops the step on the line, as .NET throws for it.

**What comparing throws is the sort's to throw.** .NET's sort and binary search catch
whatever the comparison or a struct's `CompareTo` throws and throw their own
`InvalidOperationException` from the line of the sort, so no `catch` of the script's takes
what the comparing threw. A sort or a search that calls the script's code is therefore
inside a `try` of its own in the trees: what it catches stops the step on the sort's line,
with .NET's words (`InvalidOperationException: Failed to compare two elements in the
array.`) when it was one of the script's own or the engine's, and with nothing said when
it was one of .NET's own (`lift.cs`, `Compared` and `Ranked`). A sort of numbers by their
own order calls nothing of the script's and has no such `try`.

**A list is left as .NET leaves it**, and a `foreach` over one is stopped by what stops
it under .NET: `Sort` and `Reverse` always (of one item too), `Insert`, `RemoveRange` and
`AddRange` when they change anything, `RemoveAll` when it takes anything out; `FindIndex`,
`ToArray` and `BinarySearch` never. How much room a list has is not .NET's after
`AddRange` (it grows as `Add` grows it): `Capacity` is not in Fusion, and a method a list
asks of its items may not make such a list longer or shorter ("Held to what C# says,
again"), so it cannot show.

**A set goes over its items in .NET's order**, which is the dictionary's: the slots in
order, a new item in the slot the last removed one left. Adding an item that was not
there is the only change that stops a `foreach` over it. A set of strings is
`FusedStrings` (since 6 Dec 2026): `FusedSet` with strings for items, where a string that
is null is an item like any other, as in .NET's, and two strings are the same when their
code units are (.NET's set with no comparer); its order never depends on a string's hash,
which under .NET is another on every run. The methods that go over another collection
(`UnionWith` and its kin) are refused. A set of `int`, of `long` or of strings in a static
field is in the world, slot by slot ("Static fields"); a set of anything else is refused
there (`refuse/set-kept.cs`) and anywhere (`refuse/set-text.cs`).

**Strings, and which comparison each is.** Asked for by name: `ToUpperInvariant` and
`ToLowerInvariant` (the invariant culture), and everything with
`StringComparison.Ordinal`. Ordinal whatever is said, as .NET has them: `Split`,
`Replace`, `Contains`, `IndexOf(char)`, `LastIndexOf(char)` (since 6 Dec 2026), `string.Join`,
`string.CompareOrdinal`; `Trim` and
its kin take what `char.IsWhiteSpace` says, which is Unicode's and no culture's. By a
culture's rules in C# unless told, and by code units in the engine's .NET (invariant
globalization on every route), which is Fusion's answer too:
`StartsWith(string)`, `EndsWith(string)`, `IndexOf(string)`, `LastIndexOf(string)`, a
string's `CompareTo` (so `Sort()` of strings and a `SortedSet<string>` with no comparer)
and `string.Compare` of two strings ("Text compared by culture"). Not yet Fusion's,
though .NET answers them as their `Invariant` twins: `ToUpper()` and `ToLower()`. Each code point's case
is changed alone (a pair of surrogates is one), by two tables of runs of code points in
`Text.cs`, **made from .NET 11's own table, the one it has with invariant globalization**,
which is the same on every machine (before, they were the system's Unicode
library's, as the host then ran: 59 code points differ, U+017F, whose capital was `S` and
is itself, and letters of Unicode 16 that .NET's table does not know, U+A7CE to U+A7D5
and U+16EA0 to U+16ED3). The gate holds Latin to U+017F, Greek, Cyrillic and Armenian,
every code unit of them, and `casing_is_dotnet_s_for_every_code_point`, run by hand (it
is slow), holds all 65,536 code units and every pair of surrogates;
`tests/fusion_oracle/Casing.cs` prints the tables anew for another .NET. The
tables are text a call makes in the arena when the string has a letter outside ASCII
(1.6 KB); ASCII alone makes none. `string.CompareOrdinal` gives .NET's very number, which
is how far apart the first two code units that differ are, a string's end read as a zero
for its first two.

**What holds it.** `the_library_gives_what_dotnet_gives_on_what_a_seed_draws_and_stops_where_it_throws`:
`lib.cs` against .NET in node, 429 calls, 37 stops on .NET's lines; `lib.ir` held byte for
byte to the walk. One method for each thing first; then the same on what a seed draws:
160 lists of 9 to 920 cards of two, seven or as many keys as cards, sorted four ways, each
card's tag hashed where it landed; whole numbers, `long`s, doubles and floats with both
zeros and what is not a number; lists changed 400 times each every way the library changes
one; sets and dictionaries keyed by things and tuples added to, taken from and gone over;
strings of four alphabets cut, joined, changed and put in order. A sort by a method that
counts its calls is asked as often as .NET's asks it.

**What a module gains** (bytes of a module that gives out one method, against the same
method without the call): `Sort()` of a list of `int`s 4,547; `Sort(Method)` of structs
5,505; a set made, added to, asked and gone over 3,447; `Insert`, `Reverse` and
`RemoveRange` 1,213; `Trim`, `Split`, `Join` and `Replace` of strings 5,387;
`ToUpperInvariant` 15,499 (its tables); `Math.Clamp` and `Sign` are a few instructions.

**Refused, each with its reason** (`refuse/list-*.cs`, `array-sort-keys.cs`, `set-*.cs`,
`text-upper.cs`, `text-split.cs`, `text-join.cs`): a comparer object; `Sort()` of an `enum`
and of objects by their own `CompareTo`, `BinarySearch` of strings and `Sort` of a part of an array of them (.NET's sort of objects looks for none among them:
not written yet); `AddRange` of another sequence; the rest of a list's and an
array's methods; a set of what is neither a whole number nor a string, a set made from a
collection, a set's other methods, a set of strings in a static field; `ToUpper()`, `Split` with options or several separators,
`string.Join` of what is not strings.

**Not held.** Where the arena is full inside the library the stop names no line of the script's, as for
the dictionary.

## Maths in the module

Since 9 Dec 2026 (the maintainers' "see musl"): the sine, cosine, tangent, arc
tangent (of one number and of two), exponential, natural logarithm and power of a
`double` are **musl's routines written in C#** (`dotnet/lib/Musl.cs`, a `[FusionCompile]`
class of the engine's library), and no longer a call out of the module to the engine.

- **One routine on every route.** `Maths.Sin` and its seven kin are those methods. .NET
  runs the same lines, on the runtime and ahead of time; Fusion compiles them into the
  game's module, so arm64, x86-64 and a browser run the one module's code. And the
  system's own names are pointed at them, as a number's bits are (`Handles.cs`,
  `Redirects`): `Math.Sin(x)` and `MathF.Sin(x)` in a game's C# are `Musl.Sin(x)` at every
  call, by an interceptor on .NET's routes and by the walk here, with the source
  untouched. Of a `float` each is the `double`'s, rounded once. `Math.Sin` taken as a
  delegate cannot be pointed and is an error on its line (CW110); the eight the engine has
  no C# of yet (`Asin`, `Acos`, `Sinh`, `Cosh`, `Tanh`, `Log2`, `Log10`, `Cbrt`) are still
  refused under the system's names (CW104) and still a call to the engine as `Maths.Asin`.
- **The engine's own bits.** Luau's `math.sin` is the `libm` crate, which is musl's code
  in Rust; the C# is the same operations in the same order (FreeBSD's routines, as musl
  had them before its table-driven `exp`, `log` and `pow`: the crate's are the older
  ones, so these are). No recorded game's checksum moved: a sine is the number it was.
- **How it is held** (`tests/fusion_oracle/musl.cs`, `RunMusl.cs`, `musl.rs`): nine
  families of numbers (the high words every routine branches on, each with three low
  words and both signs; a turn; up to a million; any 64 bits; beside multiples of half of
  pi; what an exponential takes; any positive; beside 1; small wholes and halves), 1,024
  of each, and for the two-number routines each family against another. The bits of every
  answer are folded into a number a block, 360 numbers in all, which the `libm` crate in
  the test, the C# under .NET and Fusion's module in node (every pass, none, each left
  out) must each give; `Math.` and `MathF.` are among them, so the pointing is held too.
- **What every machine agrees on** (since 23 Dec 2026). The rest of `Math` and `MathF`
  whose answer is defined to the last bit is .NET's own on its routes and the engine's C# in
  Fusion (`dotnet/lib/Exact.cs`, in the trees only of a script that calls some): `BitIncrement`,
  `BitDecrement`, `MaxMagnitude`, `MinMagnitude`, `ILogB`, `ScaleB`, `IEEERemainder`,
  `FusedMultiplyAdd` (one rounding: of `double`s the product in 128 bits), and `Round` by a
  `MidpointRounding` written in the code and to up to nineteen places, rounding all the
  number's digits as .NET 11 does. `CopySign` and `SinCos` are the engine's on every route, the
  first because a not-a-number's sign is the processor's; and the same names stand on `float`,
  `double` and the whole numbers' types (`float.Min`, `int.Max`). `gaps.cs` holds each to .NET
  on 10,240 numbers, half of them edges. Still refused: the estimates (`ReciprocalEstimate`),
  which are the processor's.
- **The library is in the trees where it is reached** (`Fusion.More.cs`, `Spared`): a
  static method of the engine's library that no method of the script's calls, through
  however many of the library's own, is left out of the trees. So a script that asks no
  sine has none (the routines are 60 KB of trees), and the kept `.ir` files lost what
  they never called (`Maths`, `NumberBits`).
- **Licence.** musl is MIT; the routines are FreeBSD's under Sun's notice, which the file
  carries. A game whose module has them says so in its `licences.txt` with musl's licence
  (`crates/frost_script/musl/LICENSE`), and so does a game compiled by .NET ahead of
  time, whose library is compiled from the same file. DEPS.md has the reason.

**The sine and the cosine four rows at a time** (since 12 Dec 2026). A loop over rows that
asks musl's sine or cosine of a `double` (`Maths.Sin(a)`, `Math.Cos(a)`; of a `float`,
the `double`'s rounded once) goes four rows at a time, each pair of rows through the
engine's own routine of two lanes (`crates/frost_script/src/fusion/lanes.ir`,
`musl_turns`), and every row gets the bits the one-row routine gives it:

- **The same operations in the same order, lane by lane.** A sine is branches on its
  number's size; two lanes take no branch of their own. So each way some lane takes is
  worked out for both lanes, and each lane keeps what its own way gives, picked whole by a
  mask: within a quarter of pi, the polynomials of the number itself (or the number, or 1
  for a cosine, when it is tiny); up to nine quarters of pi, `Near`'s one round with its
  multiple of half of pi known from the range; up to 2^20 halves of pi, `Medium`'s rounds,
  its second and third only when a lane's own test asks. `Near` is `Medium`'s first round
  with the multiple given, so one round serves both. Each is IEEE arithmetic of doubles,
  which two lanes do as one does, and there is no fused multiply-add.
- **Nearly every pair goes straight** (since 23 Dec 2026). Before any of those ways the
  routine does `Medium`'s first round for both lanes, whatever their size, and takes its
  answer where what is left is under 0.785, a little less than a quarter of pi, and not
  under the number itself over 2^16. Then no range names another multiple, no second round
  is asked and the number is far inside `Medium`; not-a-number and infinity fail both
  compares. So both polynomials of that one round are the one-row routine's answer, bit
  for bit, with no question of a number's size. Any other pair takes the ways above
  (`musl_turns_any`). `lanes.ir` has the argument; `musl.rs` holds 120,000 numbers of
  every size, and close to every eighth of a turn, to the one-row routine, and 2.4 billion
  were held once by hand: no bit differed.
- **Beyond, the one-row reduction.** A lane past 2^20 halves of pi is reduced by the
  script's own `RemPio2` (24-bit digits of 2/pi, a loop over an array), alone, and then
  takes the polynomials as any lane does; a lane that is not a number or is infinite is
  `x - x`, as the one-row routine answers. Such a lane is 0 for the two-lane reduction.
- **The sine and the cosine of one number are one reduction.** The routine gives both, and
  a loop that asks both of the same number under the same rows asks the routine once
  (`emit/wide/musl.rs`), until a statement writes something.
- **What the loop's `if` leaves out asks nothing.** Under an `if`, a row whose condition
  does not hold asks of 0, so `RemPio2` (which may take from the step's arena) is only ever
  asked of a row the one-row loop asks it of too.
- **Only a module that uses it has it.** The emitter adds the routine to a module when a
  loop four rows at a time asks it, and to no other, so a page's module carries nothing it
  cannot use. musl's sine and cosine of a `double` and `RemPio2` are now never folded into
  their callers (`tree.rs`, `folds`), so that a loop sees what it asks and the routine has
  the reduction to ask.
- **Lanes of a `double` and of a `long`** (`f64x2`, `i64x2` in the trees) are what the
  routine is written in: each lane's own arithmetic, compares that give a mask, splats,
  lanes taken out and put in, shifts, and a double's bits seen as a `long`'s, the way
  musl's one-lane routine reads its high word (`emit/held.rs` says why no not-a-number's
  bits matter). The C# walk does not give a game `Vector128<double>` or `<long>` yet.

- **Called from one place.** A loop calls the routine in one place, the low half and then
  the high half in a loop of two turns (`wide/write.rs`), so the C compiler folds it into
  the loop and makes its forty-odd constants once, not at every call.

**Measured** (12 Dec 2026, 02:32, load 42 to 46, the engine before and after taken in turn, medians
of nine): the maths kernel's step alone 0.142 -> 0.124 ms, from 2.04x to 1.77x its C
ceiling (0.0698 ms, the system's sine, in the same window); no other kernel moved. Short
of the 1.2x aimed at: this kernel asks the sine of 0 to 3.2, where musl's one-row routine
takes one well-predicted way, while two lanes work out the masks, both polynomials and the
picks for every pair. Next: a pair whose lanes are both small or `Near` skips
`Medium`'s work, then four lanes a call. The open world, which asks no sine four rows at a
time: library 2,395,528 bytes as before, module 2,200,863 -> 2,200,786.

**How it is held:** `musl.rs` folds the routine's sines and cosines of `musl.cs`'s 9,216
numbers of the sine and the cosine, from either lane while the other holds another
family's number at the same place (tiny beside large, not a number beside near), into the
72 sums of the sine and the cosine, and each must be the `libm` crate's, with every pass,
none and each left out. The fixture `turns` (a sine, a cosine of a `float`, a cosine under
an `if`, of numbers of every size) is held four rows at a time to one row at a time in
node, and as machine code for arm64, for x86-64 under Rosetta and with every mark held to
node.

## Exceptions

A step may `throw` with a message, and have `try`, `catch`, `finally` and
`using`. The walk's side is `dotnet/Fusion.Flow.cs`, the emitter's `src/fusion/emit/caught.rs`
and `src/fusion/copies.rs`.

**No exception objects, and none of WebAssembly's exceptions** (under wasm2c each
`try_table` would be a `setjmp`). What is thrown is kept as three numbers: the line it was
thrown on, its kind, and the address of its words. A stop is a flag and a branch:

```text
(stop LINE)                 a stop with nothing said, as before
(throw LINE KIND SAID)      `throw new X(message)`: X's kind, and the words "X: message"
(try LINE NAME BODY...)     BODY; NAME is then 0, or the kind of the stop that ended BODY
(rethrow LINE NAME)         what NAME caught, again as it was
(leave LINE NAME)           out of NAME's BODY with nothing caught
```

- **Inside a `try`'s body** no stop traps. Every stop the emitter writes goes through one
  function (`Writer::stop`), so every one is caught the same way: an index past the end, no
  object, a division by zero, a call the engine refused, a `throw`. It leaves its line,
  kind and words in three locals of the `try` and branches to the body's end.
- **A method a `try` calls**, however far down, is written a second time under its name
  with `~caught` after it (`copies.rs`). In that copy a stop writes the three into the
  module's own memory (words 32, 36 and 40 of its 64 KiB, below the engine's buffers) and
  returns; whoever called a copy looks at word 32 after the call, and a stop on its way is
  then its own: into its `try`'s locals, or back to its own caller. A method no `try`
  reaches has no copy and no check. **A module with no `try` is byte for byte what it
  was** (`modules.txt`, the held `.ir` files): only a `try` costs anything.
- The step's arena and the persistent heap being full are their allocators' own stops and
  trap always: .NET has no such exception to catch. So does the stop of one call's texts
  past the call's buffer ("Calls into the engine"). A text of none handed to the engine is
  kind 1, not the engine refusing: .NET's library throws its own exception reading it, so
  `catch (EngineError)` does not take it (`more.cs`, `Tried` and `LongTried`).

**Kinds.** 1 is every stop of Fusion's own checks and every one of .NET's exceptions a
script throws (which of .NET's it would be is not kept); 2 is the engine refusing a call,
.NET's `EngineError`; from 3 up, each of the script's own exception classes, in the order
the script declares them. So a clause is `catch (X)` of one of the script's classes (it
takes the classes below X too) or `catch (EngineError)`; it is tried in the order written,
and what none takes is thrown again as it was.

**What a stop says.** Under .NET the engine reports a script's exception as its class's
name, a colon and its message (`dotnet/Host.cs`, `Threw`; `EngineError`'s message alone).
A `throw new X(message)` makes those same words where it stops: `DataError: no item is
named ...`. A null message, and a class of the script's given none, say what .NET says
(`Exception of type 'Game.Core.DataError' was thrown.`). Such a class's constructor that
only hands its message on (`: base(message) { }`) has no code of Fusion's, as an abstract
method has none: Fusion makes no exception object, and the `throw` says its words. One of .NET's own made with
anything but its one message says nothing, as before, and stops on its line.

**What crosses the door: nothing new.** The door's ABI is 3, and `door.c` is as it was.
A stop that says something adds 2^27 (`fusion::SAID`) to its line, as the arena's full
stop adds 2^29, and leaves the address of its words (a `str` of the arena) in the module's
own memory at 40 (`fusion::SAID_AT`). A desktop's and a phone's player reads the words out
of the buffer it lent, in safe code, each address held to the buffer (`fusion_room.rs`,
`said`), and they are the error's message. **A web player does not read them yet**: there
the module's memory is the player's own, which safe Rust cannot read at an address; the
page would have to hand the words on (`web/fusion.js`), which is a change to the page's
door and was left for the maintainers. Until then a page's stop names the line with the old
sentence.

**`finally`** is written once, after the `try`. The body's stops come to it as everything
else does; a `return`, `break` or `continue` out of the body leaves a number saying which
(and what is returned), leaves the body (`leave`), and is done after the `finally`. What
stopped the body is thrown again after the `finally`. So a `finally` runs before the step
stops, as under .NET, where the host sees an exception only once the `finally`s have run:
what it asks of the engine is asked. (`flow.cs` holds that it ran by a static field it
writes, read in the call after each stop, in node, where nothing is put back; in a player
a stopped step's static fields are put back as they were, as "Static fields" says.) `throw;` throws what
the clause caught again, with its first line. What a `catch` or a `finally` throws takes
the place of what was thrown.

**`using`**, as a statement and as a declaration, of the script's own classes and structs
whose `Dispose` is one method the script wrote: a `try` and a `finally` that calls it (not
for a null object), the resources let go of in the other order.

**Refused, each with its reason** (`refuse/throw-*.cs`, `catch-*.cs`, `using-other.cs`):

- `catch`, `catch (Exception)` and a clause of any other of .NET's classes: it would take
  an index past the end or leave it by its class, which Fusion does not keep;
- `when`: .NET asks it before the `finally`s between the throw and the clause have run;
- a clause that reads the exception it names: there is no object, and its message is
  words for the player, not a string of the step's (so nothing made for a `throw` can come
  to be kept anywhere);
- `throw` of what is not made where it is thrown (`throw e;`), and of one of the script's
  classes that keeps something of its own or whose constructor does more than hand its
  message on: .NET would run it, and Fusion makes no object;
- `using` of anything else, and `await using`.

### The write buffer: what the engine refuses later (8 Dec 2026, the maintainers' decision)

Under .NET a step's library does not ask every change at once. `Spawn`, `Send`,
`Scene.Load`, `Ui.Focus`, `Emit`, `Timer` and `Place` (each after a few checks made at
once: its parts known, a timer's time, a burst's count, a game in 3D) and a `World.Set`
whose component and field are written in the code (of a value the field takes) are written
down (`dotnet/lib/Writes.cs`, `FieldSite.cs`) and handed to the engine at a read that must
see them (`World.Placed`, `Bone`, `Screen.Project`, `Ray`) and when the step ends. The
engine refuses one only then: the read throws that refusal, where a `catch (EngineError)`
takes it, or the step fails with it; either way it names the line that asked for the change,
and every change asked after it in the step is dropped, those answered at once among them.

**Fusion's host keeps the same buffer** (`crates/frost_script/src/csharp/calls/pending.rs`),
so a game's checksums are the same under .NET, Fusion's module in a page and its machine
code. Every route a compiled step takes (the native door, the page's glue) is answered by
one function, `Calls::answer`; while a step Fusion compiled runs, what .NET's library would
write down is written down there as the same record, by the same rule, and handed over by
the same `Calls::drain` at the same moments: before a flushing read, whose refusal is then
that read's and can be caught, and when the module returns, whose refusal is the step's
and takes the place of whatever else stopped it, as under .NET. Nothing new crosses the door
and the page's glue is as it was. The walk tells the host one thing the library knows from
the syntax: a `World.Set` whose component and field are string literals is marked (number
13 of its call), as the generator puts a `FieldSite` at such a call (`Handles.cs`). A stop
that is the engine's refusal and that nothing caught says so on its line
(`fusion::ENGINE_REFUSED`), so the host gives the engine's sentence and the refused change's
line for that stop alone.

**Since 15 Dec 2026 the module writes the sets down itself**, as .NET's library does, with
no call of the engine. With each step the host lends a ring (`pending.rs`, `lend_ring`;
the loan's word 10, which `frost_step` keeps in the module's own memory at 44): a head of
four words (how many records it holds, how many it can, 256; how many keys its table has;
where its records begin), the table, the field key each site's `World.Set` resolved to the
first time it crossed (`sites.rs`; `u32::MAX` for none yet), and room for the records, each
where `queue.rs`'s `Record` has its fields. A `World.Set` of a number or a truth from a
site of names written in the code calls one function of the module's
(`fusion/emit/written.rs`): with the site's key known, a value that fits the field as
`FieldSite.Fits` says, and room in the ring, it writes the record there (the call and the
kind, the key, the thing's place and uses, the value, the line) and the engine is not
called; otherwise the call crosses as it did. At every call that crosses, and when the
step ends, the host first takes the ring's records into the same buffer (`gather`), so
there is one buffer in the order the step asked, and numbers each, and then the call, in
that order: the host keeps the step's order itself (`Pending::next`), on the page as on a
desktop, so the page's glue no longer counts it (`fusion-engine.js`). What is handed over,
when, through what, and what a read in between sees (the world without them, columns
copied back by `READS`) are as before. The module trusts its table's key for a site, as
`FieldSite` trusts the key it resolved once: the host writes one only from a call of that
site whose names it resolved. Vigil (release, steps 200 to 1200): 77.3 crossings a step to
25.0, 232,249 instructions a step to 212,848, the same run checksums. Held by
`crates/frost_remote/tests/fusion/buffered` (sets written down between a `Find` and a `Get`
of the same field and sets of it by made names, which cross; one step of 600 sets, more
than the ring holds), .NET against the native door every byte after each of 120 steps, and
`pending.rs`'s `the_ring_is_written_down_before_the_call_that_finds_it`.

So `catch (EngineError)` is compiled around anything. It was refused around a change .NET
writes down until 8 Dec, and, from 6 Dec, around a flushing read; both refusals are gone.
`fixtures/csharp/written` holds it: refusals handed over at a read and
caught, with a write, a thing made, a thing let go and an event asked after them, all
dropped; refusals .NET asks at once (names made as the step runs, a value the field does
not take, a part the game has not, a timer of no time, a place in 2D), caught at once; and
timers that make things to come. .NET against the native door, every byte after each of
120 steps (`recorded_worlds_match_dotnet_and_the_native_door_...`), and the same game with
a refusal nothing catches at step 10 (its tuning `fail`), at a read and when the step
ends: the same line (the change's), the same sentence and the same world as .NET
(`a_change_refused_when_it_is_handed_over_stops_the_step_on_its_line_as_under_dotnet`).
Its recorded run (120 steps) is held on every other route as every C# fixture's is:
compiled ahead of time for a desktop (`csharp_aot.rs`), exported as Fusion's machine code
(`tests/fusion_native.rs`), and in a browser as .NET and as Fusion's module, WebGPU and
WebGL2 (`web_csharp.rs`).

The open world: 826 of its 832 methods compile where 808 did (153 of its 155 files whole), all
826 in one module of 2,603,107 bytes that node takes: the 11 of its `try`s around a
flushing read, and with the same day's other changes seven more: a virtual method's `ref`
and `out` ("A `ref` to a place"), an exception's constructor that hands its message on,
`foreach` over `Concat`, a column's row handed by `ref` to a method that finds a thing by a
dictionary and by `World.Find` ("A `ref` to a place"), and a public method that takes
columns and gives something back, which is the script's own and no longer taken for one
the engine calls (the engine calls a `Step`, which gives nothing back; `Shots.Run`).

**What holds it.** `what_a_step_throws_catches_and_lets_go_of_is_what_dotnet_gives_line_and_words`:
`flow.cs` (22 methods) against .NET in node, 114 calls, each carrying on from the one
before; 33 stops, each on the line the .NET host would name (the test's runner reads it
from .NET's own stack, `RunFlow.cs`), 22 of them with the host's words, character for
character; `flow.ir` held byte for byte to the walk. A refusal of the engine's caught and
not, with node's stand-in for the engine. `a_try_takes_the_stops_of_what_it_calls_and_the_rest_stop_the_step_with_their_words`:
trees by hand, folded and not. `what_a_throw_says_comes_through_the_door_in_the_host_s_words`
(`tests/fusion_native.rs`): through the native door. A `catch (EngineError)` against .NET with an
engine under both: "The write buffer", above.

## Coroutines (since 12 Dec 2026)

A coroutine (a `static` method that returns `IEnumerator` with `yield` in it, run by the
engine's `Coroutine`, `lib/Coroutine.cs`) is kept in the world where it stopped, on every
route, as an object of the `Coroutine` class's static fields: its class's number, `state`
(its k-th `yield` in the source, which is .NET's own `<>1__state`), then a slot for each
parameter and each local read after some `yield` before it is written, in the order
declared. A slot is its value where it is live at that `yield`, else zero.
`Fusion.Coroutines.cs` works out the slots and where each is live once, on Roslyn's
control-flow graph with a struct's fields apart as definite assignment counts them, for
both routes:

- **Under .NET** the coroutine is the compiler's own iterator. `Kept.Dyn` finds its class
  by the method's `[IteratorStateMachine]` and reads `<>1__state`, each parameter's field and
  each live local's `<name>5__N` by reflection. The slots are exactly what a Release build
  hoists, and a Release build gives a local the field of another of its type whose block
  has ended: the plan works that owner out as Roslyn hands its fields out, and the field of
  the local's own name (a Debug build's) is taken first. Checked on .NET 11, Release and
  Debug alike.
- **In Fusion** `fusion/resume.rs` makes the method a class of those fields and a function
  `next` run from where it stopped: a statement before the one holding that `yield` is
  passed over, a loop holding it is entered without its condition, an `if` takes the
  branch holding it; every other local is declared once at the top. A slot that is not
  live is zeroed at the `yield`, so the plain object writer (`kept.rs`) writes .NET's run.
  `coroutine.next` chooses a class's `next` by its number, and the walk writes
  `Coroutine`'s call of .NET's `MoveNext` as that call. The trees stay structured: a page
  and machine code need nothing new.

**What a wait keeps (since 15 Dec 2026, the maintainers' decision).** A wait is the pass it is
due in (`waits`), against one counter of the passes ended (`passes`), not the passes left: a
pass writes nothing of a coroutine that sleeps on, so what the world keeps changes only where
something woke (one number a step, the counter). The counter begins again from 0 every 2^22
passes, each due pass less as much, so a due pass is a whole number a `float` holds exactly.
A world kept before the counter was (its run has one number fewer, and the fields' mark
without `passes`) is put back by both readers with `passes` at -1 (`AddedStatics` in
`Fusion.Kept.cs`, `ADDED` in `fusion/kept.rs`), and the library then takes its waits for
the passes left from the pass after (`Converted`); a run of any other fields Fusion refuses
in words rather than read its numbers as other fields (.NET passes over it, as for new
code). Held by `frost_remote`'s `session/fusion/kept.rs` (the coroutines game's run kept at
step 300 by the engine before the change, put back on both routes: the same columns as the
game played on for 60 steps; another mark refused) and by the game's columns at every one of
its 600 steps, the same before and after the change on both routes.

**Waits in order of when each is due (since 15 Dec 2026, the maintainers' decision).** The
coroutines are kept by place (`running`, `numbers`, `waits`, a place let go in `free`), and
those waiting for a pass in a heap (`order`) by the pass each is due in and then the order
they were kept in (`ranks`: how many numbers `Start` had given when each was kept, the higher
number first among equals, since one started while another starts is kept before it), as
`Awaits` keeps a job's; those waiting for seconds wait in `later` until the pass after they
asked counts them. Every pass still waited for is the pass that runs or later, so the due
come off the heap in exactly the order the old scan ran them, and a pass in which nothing is
due is one comparison: a coroutine asleep costs nothing until it is due. The count of passes
begins again every 2^22 passes with every pass waited for lowered by as much, which keeps the
heap a heap (the oracle's `Wrapped` runs 4,194,400 passes across it: every wait ends when
asked). A world kept by an engine from before the heap (no `free`, `order`, `later`, `ranks`)
or from before that (no `passes` either) is put back by both readers with what it lacks empty or -1 (`ADDED` and
`AddedStatics` are now the fields each change added, oldest first), and `Converted` sorts its
places into the heap. Held by `session/fusion/kept.rs` (the coroutines game at step 300 and
`tests/fusion/onscene` at step 0, every coroutine unsettled, from both older runs on both
routes) and by the coroutines game's columns at every one of its 600 steps, the same before
and after on both routes. Sleeping, 10,000 coroutines, instructions a step (release, steps 100
to 300, interleaved medians of three): Fusion as played 1,124,372 before, 540,218 after
(112 to 54 an item; what is left is the compare of the kept area, which grows with what is
kept); with the checksum 9,650,152 and 12,041,265, and .NET as played 67.7M and 93.7M,
because two lists more are kept and handed over every step (`order`, `ranks`); jobs did not
move (660,239 and 655,176).

**A step that changed nothing kept is not walked (since 15 Dec 2026).** Before a step the
player copies the statics area and the persistent heap as far as it is used, for a step that
stops (`fusion_room.rs`). After a step that ended, it compares them: when they are the same
bytes but for the library's two counters of passes (`COUNTERS` in `fusion/kept.rs`:
`Coroutine.passes` and `Awaits.now`, whole numbers that change in every pass, whose places
the export writes as `counter` lines of the description and whose places in the run the
keeper gives after it), the run is a function of those bytes, so the walk would give the last
run with the counters' new numbers: that is kept, and nothing is walked
(`fusion_host.rs`, `Module::statics`; such steps are counted as
`fusion.quiet`; since 24 Dec 2026 the run is written when the fields are read, next paragraph). A world put back, new code or a
step that stopped makes the world's run another than the one last handed out, and that step
is walked. For a pass to write nothing the library writes a list only where it changes (a
list written in place still counts a change, which is not kept but is a byte): `Coroutine`'s
compaction leaves a coroutine in its place be, and `Awaits` empties its lists of seconds
only when they hold some. The checking mode walks every such step all the same and stops it
on any difference: on in every build with debug assertions (every test, `frost test` of a
checkout) and with `FROST_FUSION_CHECK_KEPT=1` in a release one. A page walks every step.
Held by `frost_remote`'s `session/fusion/quiet.rs` (`tests/fusion/asleep`: the first steps,
a step that throws, lists made anew and collected, a snapshot put back, a seek, a game
loaded again, every byte against .NET; most steps quiet) and `kept.rs`'s test that only the
two counters are left out.

**What a script keeps is owed to the world, and written down when something reads it (since
24 Dec 2026).** Until then every step that changed a static field walked all of them, though
in a shipped game nothing reads the result. Now the step only marks the script's state as
changed (`World::owe_state`, `frost_core`'s `world/states.rs`), and the first read of it (a
checksum, a copy of the world, a save, a seek, the protocol) walks the module and keeps what
it gives until the next change (`fusion_host/owed.rs`). No reader can tell an owed state from a
written one: each goes through `World::state` or `World::states`. What is read is what the last
step that ended left:

- a step that stops, and one that ended and then had a change it asked for refused, leave the
  static fields as they were before it. The refused one is put back page by page from what it
  wrote over (`fusion_room.rs`, `Over`); in a browser the whole area is, from the copy made
  before every step;
- before the module takes another world's static fields, and before an `OnRestore`, what is still
  owed to anyone is written down, so a world set aside keeps its own;
- a copy of a world holds data, never a debt.

Static fields that cannot be written down (more numbers than there is memory for, 4 GiB of it, or
2 GiB in a page) are met at the read, which no reader can be refused at: the
state then reads as the words of why, and the next step, having played, stops with them. They
name the step the fields are from. A snapshot taken of such a world is not refused yet: it holds
those words in the place of the script's state. The checking mode still walks them at the end of every step
and holds what is read later to that, so there it is the step itself that stops;
`FROST_FUSION_CHECK_KEPT=0` turns that off in a build with debug assertions, for the tests of what a
shipped game does. .NET's route writes them down each step, as before.

Held by `session/fusion/refused.rs` (`tests/fusion/refused`: a refused change every fifth and
seventh step, first read at each of eight steps, put back to a refused step;
`tests/fusion/chained`: fields that cannot be written down), `linked.rs` (objects that hold one
another thousands deep), `quiet.rs` (a world set aside while
the module plays another) and `world/states.rs`.

Measured (release, machine code, instructions a step, before and after):

| | nothing asks | a checksum every step |
| --- | ---: | ---: |
| `benches/fusion`'s `arrays` (57,000 numbers kept) | 880,000, 462,000 | 24.63 million, 24.64 million |
| `fixtures/csharp/vigil` | 172,000, 161,000 | 184,000, 189,000 |

The step that changed nothing, measured 15 Dec 2026 (release, steps 100 to 300, interleaved
medians of three, instructions a step):

| 10,000 items | .NET as played | Fusion as played, before | after | Fusion with the checksum, before | after |
| --- | ---: | ---: | ---: | ---: | ---: |
| coroutines asleep | about 67,000,000 | 4,467,762 | 1,119,083 | 12,998,996 | 9,656,666 |
| jobs asleep | about 124,000,000 | 3,907,166 | 658,357 | 17,247,987 | 14,200,401 |
| coroutines asleep, one awake | about 67,000,000 | 3,758,922 | 2,841,274 | 12,355,323 | 11,418,974 |
| jobs asleep, one awake | about 122,000,000 | 2,567,298 | 2,568,957 | 15,976,524 | 16,144,127 |

What is left of a sleeping coroutine (112 an item) is `Coroutine.Pass` looking at each of
them every pass; a job (66) is in a heap by its due pass, and pays the compare (about half
an instruction a byte) and the copy before the step (about a fifth). With the checksum, the
world's hashing of the kept numbers is most of the step (`frost run`, not a played game).
The compare costs about 32,000 instructions at 64 KiB kept, 525,000 at 1 MiB and 8,400,000
at 16 MiB: past about 1 MiB a mark the module sets where it writes a static field or the
heap would cost less. One awake among them is walked whole.

Proof: `tests/fusion_oracle/coroutines.cs` (ten scenarios, pass by pass, against .NET in
node with every pass on, off and each left out, and a stop on its line);
`fixtures/csharp/coroutines`, the same world as .NET at every step through the page's door
(put back twice) and as machine code, every byte; `tests/csharp/coroutines.rs`, put back
mid-coroutine under .NET, Release and Debug.

Measured 12 Dec 2026, load 45 to 70 (rough), a step that only runs coroutines, median ms a
step over 570 steps: as machine code, 2,000 resumed each step 0.053 and 2,000 waiting 0.051
(about 26 ns a coroutine, nearly all of it handing the kept numbers to the world; a resume
itself about 3 ns more); under .NET 0.96 and 0.71 (about 0.5 µs, the kept text written by
reflection).

## Functions inside methods, and delegates

A method may have functions inside it and lambdas, and a method, a function
inside or a lambda may be given where a `Func`, an `Action`, a `Predicate` or any delegate
of the script's own is wanted. All of it is the walk's (`dotnet/Fusion.Delegate.cs`): the
emitter sees only functions, objects and structs, and needed no change.

**A function inside a method is lifted**: written as a function of its own, named after
the method and its place among the functions inside it (`blows_ribbon.tip.1`,
`game_load.lambda.2`), and handed what it uses of the method around it:

- a name it only reads goes by value at each call, under the same name, after the call's
  own values, so that it is read once those have been worked out (the method around it is
  not running meanwhile, so the value at the call is the value);
- **a name a function inside writes is boxed**: it lives in a closure object of the step's
  arena, `(class closure.METHOD.N ...)`, made where its block begins, and the method and
  every function inside reach it there. Each turn of a loop makes its own, as C# gives
  each turn its own name; a `for`'s own name has one for the whole loop, as in C#; a boxed
  parameter is put into its object as the method begins. A loop whose end reads a boxed
  name reads it each time round ("A counted loop", above).

**A delegate is a number and a target**: `(struct delegate.Func<i32,i32> (id i32) (target
delegate.target))`. The number says which function, counted from 1 for each delegate type
in the order the script gives them (0 is no delegate). The target is an object holding
what the function is handed before the call's own values: its closure objects, its `this`,
and the names nothing writes after they are declared (a `foreach`'s, one given its value
where it is declared), by value; none for a method that needs nothing. A name a delegate's
function uses that anything writes later is boxed, so the delegate reads it as it is when
called, as C# does.

**No indirect calls.** A call of a delegate calls its type's chooser, `(fn
invoke.Func<i32,i32> ...)`, written once for each delegate type that is called: it reads the
number once and goes to each function by a test, the last taking what is left, as a `virt.`
chooser goes by a class's number. The module has no table. A function whose every maker
was left out (with every method tried) is left out of the chooser: no delegate of its
number is ever made. C# works the delegate out, then what it is given, and only then
finds it to be none: so does the call, and stops on its line (`lift.cs`, `Made`).

**Held by the escape proof as an object is.** A delegate holds an address of the arena
(`Holds`), so it is never in what a script keeps, never crosses an entry, and its closure
objects are ordinary objects to `escape.rs` and `lasting.rs`. It may be in a name, a
parameter, what a method gives back, an array, a list and a field of an object.

**Refused, each with its reason** (`refuse/lambda.cs`, `closure-*.cs`, `delegate-*.cs`): a
delegate in a static field; a name that must be boxed and is a `foreach`'s, a `ref`, an
`out` or a pattern's (no block is its own); a method of a struct, or a `virtual`,
`abstract`, `override` or interface method, given as a delegate; a method given as a
delegate of other types than its own (C#'s variance); two delegates compared; delegates
joined with `+=`; a function inside a method of a generic. `refuse/lambda.cs` said a
lambda that captures what the step made was refused; it now says what is still refused of
that, a lambda kept in a static field.

A name a place is found by (an array, an object, an index) that a function inside may
write is read before the value is worked out, as any such name is ("Held to what C# says,
again").

**What holds it.** `functions_inside_methods_and_delegates_give_what_dotnet_gives`:
`lift.cs` (31 methods, an object's and a struct's) against .NET in node, 70 calls, eight
stops on .NET's lines, four of them with the words of .NET's sort; `lift.ir` held byte for
byte to the walk.

## Queries

A query of `System.Linq` is the one loop it means (since 24 Dec 2026, `dotnet/Fusion.Linq.cs`):
no enumerator and no delegate. All of it is the walk's; the emitter sees a counted loop.
`foes.Where(f => f.Hp < 10f).Sum(f => f.Hp)` is written where its answer is wanted, as

```
source held in a name, .NET's stop where it is none
answer = 0
for each row: item = source[row]; if (item.Hp < 10) { answer += item.Hp }
```

The body of each lambda stands in the loop, its parameter the item's own name, so what it
reads of the method around it is read there and nothing is boxed. What is taken:
`Where` and `Select`, with or without the item's place, over an array, a list or a
string, also as `from x in xs where ... select ...`; and at the end `Count`, `Any`, `All`,
`First`, `FirstOrDefault`, `Sum`, `Min`, `Max`, `Average`, `ToArray`, `ToList` or a `foreach`.

**Held to .NET's own answers**, which are not always the obvious ones: a `float` is summed as
a `double`; a sum of whole numbers stops where it passes the largest; the least of floats
is the first NaN there is and nothing is asked after it, and the greatest passes NaNs by; with
only `Select`s before it, `Any` asks none of their lambdas and `Count` asks each. How often
each lambda is asked, and in which order, is part of what is compared, and a lambda that
stops names its own line.

**Refused, with what to write instead** (`NoQuery`): a query kept in a name, handed on or given
back (.NET runs it anew each time it is asked, over what the list holds then); a lambda with
statements, or a method's name for one; one that changes a list of the same items; and every
operator that is no single loop (`OrderBy`, `GroupBy`, `Join`, `Distinct`, `MinBy`, `Take` and
the rest). The nine replacements the refusals name are held to .NET as the queries are.

Held by the oracle's `linq.cs` (10,916 calls, 41 of them stops, with every pass and with none), 20
files of the must-refuse corpus, and `frost_remote`'s `tests/fusion/queries`, a whole game that
asks a changing list in every step, as machine code, every byte against .NET.

Measured 24 Dec 2026: machine instructions an item (the least of nine counts of 20 calls over
8,192 items, wasm2c and Apple's clang with the export's flags), the query and the loop a
person writes for the same answer:

| | query | by hand |
| --- | ---: | ---: |
| `Count` of floats below a number | 2.80 | 2.80 |
| `Where` and `Sum` of floats | 6.35 | 6.35 |
| `Sum`, `Average` of floats | 4.30 | 4.30 |
| `Sum` of `int`, stopped where it is too large | 11.05 | 11.05 |
| `Max` of `int`; `Any` | 10.05 | 10.05 |
| `foreach` over a list's `Where` | 11.05 | 11.05 |
| `Where`, `Select`, `ToList` | 20.02 | 31.52 |
| `Min` of floats (by hand with no thought of a NaN; with `Math.Min` 17.05) | 11.05 | 10.05 |
| `Select`, `ToArray` | 3.00 | 3.00 |
| `Count` of a struct of 2 numbers by one of them | 10.05 | 10.05 |
| `Count` of a struct of 12 numbers by one of them | 10.05 | 10.05 |

The last three were 4.06, 13.05 and 43.05 until a copied struct came to be the numbers of it that
are used, and a value named for one use that use's own ("The optimiser"). A hand-written loop that
names the item first (`foreach (Foe foe in foes)`) cost the same as the query, and has come down with it.

## Calls into the engine

A `[FusionCompile]` class may ask the engine what any C# script asks it (docs/csharp.md,
"The API against Luau's"), with texts written in the code or made while the step runs:

| | calls |
| --- | --- |
| `World` | `Find`, `Has`, `Get`, `GetBool`, `GetString`, `Set` (a number, a truth, a text), `Spawn`, `Despawn`, `Send`, `Random`, `Emit`, `Tween`, `Timer`, `Play`, `Place`, `Placed`, `Bone`, `Print` |
| `Input` | `Get`, `Held`, `JustPressed`, `JustReleased`, `Capture`, `Captured`, `Keys` |
| `Events`, `Ui` | `Events.Count`, `At`; `Ui.Focus` |
| `Sound`, `Music` | `Sound.Play`, `Loop` and what it gives (`Set`, `Stop`, `Id`, kept as its number), `Volume`, `Effects`; `Music.Play`, `Stop`, `Pause`, `Resume`, `Volume` |
| `Scene`, `Frame`, `Screen`, `Tuning`, `Physics` | `Scene.Load`, `Loaded`, `Hold`, `Name`; `Frame.Size`, `Safe`, `Background`; `Screen.Project`, `Ray`; `Tuning.Get`; `Physics.Linecast` (2D and 3D), `Pause` |
| `Data` | `Data.Get`, and what its `Table` answers ("Data tables") |
| `Quat`, `Ground` | `Quat.Turn`, `Look`, `Mul`, `Slerp`, `Rotate`; `Ground.At` |
| `Maths` | `Sin` to `Cbrt`, the sixteen the engine carries out |

Also since: `switch` as a statement (on a number, an `enum`, a `char` or a string; a
section ends with `break`, `return`, `continue` or `throw`).

**In the trees** (`dotnet/Fusion.Engine.cs`) a call is one form, with what the engine's
library for C# would have put in its buffer (`dotnet/lib/World.cs` and its kin: the same
numbers at the same places, the same texts in the same order, the same line), and what the
engine answered is read with `(out AT)`:

```text
(engine OP LINE ((AT number) ...) ((text ...) ...))     World.Find("hero") is (engine 1 0 () ((text 0068 0065 0072 006f)))
(engine OP LINE (...) ((local asked.5)))                World.Find("torch_" + k): the string is in a local
(out AT)                                                a `double` of the answer
(math WHICH x)   (math WHICH x y)                       Maths.Sin(x) is (math 0 x)
```

**In the module** (`src/fusion/emit/engine.rs`) they are calls of two imports, with the
signatures the C# web route already has (`dotnet/Web.cs`'s `[JSImport]`s, the player's
`frost_cs_call` and `frost_cs_math`):

```text
engine.call(op, numbers, texts, lengths, many, back, room, line) -> i32
engine.math(which, x, y) -> f64
```

A call's buffers are in the module's own 64 KiB, below the kept struct: sixteen `double`s
at 64 (zeroed before each call, as the library's own buffer is), the length of each text
at 192, the texts' code units from 256; so one call hands the engine at most 16 texts of
384 code units together.

**A call's site** (since ABI 6). A call whose texts are all written in the code carries,
above its number in the first word (from bit 16), the number of its site: made from the
call and its texts alone (FNV-1a into 1 to 4095, `emit/heap.rs`'s `Data::site`), so the
same for every call of the same call with the same texts in any script, and the same
whatever the game's other scripts say. Numbered in order of first use over the whole module
(until 15 Dec 2026), one engine call with a written text added to the first script moved
the numbers of every later script, and so their C: 50 of a game's 58 units were compiled
again where bigcs's units kept by content compile one (`frost_cli`'s `tests/fusion_many.rs`
holds it now). Two calls that say different things may share a number, which only makes
them slower; two `World.Set`s never do, since the module writes a set down with its
number's field key: a set takes the next number no set of the module has. The
host reads such a call's texts the first time and keeps them with the bytes they came
from; a later call from the site whose bytes are those is given the kept strings, nothing
decoded and nothing allocated, and a `World.Set` from it the field key it named, held each
time to the names (`csharp/calls/sites.rs`; the native host and the page's
`_frost_cs_call` alike). A number given wrongly only makes a call slower. Vigil, steps
200 to 1200, release `frost`: 353,783 instructions a step before, 234,875 after (.NET
188,983); the same run checksums.

**A call with a text the step made has a site too** (since 16 Dec 2026): its number is
made from the call and its texts written in the code, each made text a mark of its own
(`emit/engine.rs`, `site`). The host keeps each of a site's texts with the bytes it was
read from, and reads again only a text whose bytes differ, into the room the string it
kept had (`sites.rs`, `texts`): a HUD's `World.Set(t, "Text", "text", $"SCORE {s}")` whose
score did not change is read with nothing decoded and nothing allocated, and one that did
reads the one text; the component and the field are resolved once for the site as for a
call of written texts. A `World.Get` from a site reads a number by the field key its site
resolved (`World::number_at_key`), with no name looked up (a truth, which the step's copy
may hold, and a text go the way they went). An equal text set writes nothing as before:
the world compares (`World::write`); what it cost was the host's reading. Per call
(instructions, a step of 100 such calls less a step of none, `frost run` steps 300 to 1300,
medians of three; Fusion before, Fusion after, .NET ahead of time, .NET's JIT as played):

| call | before | after | .NET AOT | .NET JIT |
| --- | ---: | ---: | ---: | ---: |
| `World.Set` of the same made text each call | 5,911 | 2,851 | 2,191 | 2,127 |
| `World.Set` of a made text that changes | 6,553 | 4,266 | 2,736 | 3,329 |
| `World.Set` of a text written in the code | 2,805 | 2,865 | 2,242 | 2,155 |
| `World.Find` of a made name (`"heart" + i % 3`) | 2,071 | 1,591 | 1,907 | 1,900 |
| `World.Get` of a number | 1,281 | 778 | 152 | 270 |
| `World.Set` of a number | 552 | 542 | 646 | 592 |
| `World.Find` of a name written in the code | 647 | 635 | 1,724 | 1,759 |

Vigil (`fixtures/csharp/vigil`, steps 200 to 1200, release `frost`, the run checksum
`e1b3e5375d95ec4c` on every route): Fusion 216,273 a step before, 198,750 after (as played,
212,910 and 192,839); .NET ahead of time 199,314 (193,317); .NET's JIT 194,934 (188,180).
What is left of a text set beside .NET's: the text is decoded into a string, written down
again as UTF-16 for the drain (`pending.rs`, `written_texts`) and decoded again there, where
.NET's library writes its UTF-16 once; and a `World.Get` against .NET's 152, which reads
what it lends in place.

**What a call costs the host, cut again** (16 Dec 2026, `fusion_room.rs`, `calls/sites.rs`).
Before a call that reads the world the host copied back every column the step may write,
whatever the call read: a `World.Get` in a step lent a part of 1,000 rows copied the part
back each time. A `World.Get` now copies back only the part it names, and nothing when the
step is not lent that part; every other call that reads copies back as before, and the step's
end copies back every column, so a call that reads a column still finds what the step wrote
and the world after the step is the same. A site's field key is held to the component's and
the field's names once a step (no schema changes while a step runs; `Pending::steps`), and
again only when the site's first two texts differ; a site's texts are held to the bytes they
came from in two comparisons; and a site's text handed to the drain is its units as lent, not
encoded again from the string. Per call (instructions, a step of the calls less a step of
none, `frost run` steps 300 to 1300, medians of three interleaved; the same run checksums):

| call | before | after | .NET AOT |
| --- | ---: | ---: | ---: |
| `World.Get` of a number, the step lent no part | 797 | 664 | 92 (158 as played) |
| `World.Get` of a number, the step lent a part of 1,000 rows it writes (10 a step) | 3,960 | 721 | 314 (250 as played) |
| `World.Set` of the same made text each call | 2,853 | 2,649 | 2,191 |
| `World.Set` of a made text that changes | 4,269 | 4,176 | 2,736 |

A drained text (a `World.Set` of a text, on .NET's route and Fusion's alike, `queue.rs`) is
decoded into a string made with room for every unit first, where `from_utf16_lossy` grew it
as it went (two reallocations a call): a changing made text 4,164 -> 3,677 a call on Fusion's
route, 455 less on .NET's ahead of time, the same run checksums.

What is left of a `World.Get`: the module's call (its sixteen numbers zeroed, its texts
copied), the door, the host's copy of the sixteen numbers in and out, the texts held to their
bytes, and the answer itself (the thing checked, the key, the read).

**A `World.Get` read by its key, and a text set written down** (16 Dec 2026, ABI 8). Where
a `World.Get` of a number spent its instructions (release `frost`, `calls-get-100` less
`calls-get-0`; the host's part by a build that answered at each point in turn, the module's
counted in its machine code; 712 a call in that build):

| part of one call | instructions |
| --- | ---: |
| the module: 128 bytes zeroed, the thing, two lengths, the texts' units copied, the call | 45 |
| `w2c_engine_call`: the eight words onto the stack, the stack's guard, the host's function | 30 |
| the host's callback and its closure (`fusion_native::asked`, the panic guard) | about 40 |
| what the ring holds taken first, the call numbered (`crossing`) | 63 |
| the texts read, held to the bytes kept for the site (`Calls::texts`) | 179 |
| which part the call reads, held to the parts the step is lent (`first`) | 51 |
| the sixteen numbers copied in | 11 |
| the answer (written down or not, the thing, the site's key, the read), the numbers copied out | about 292 |

.NET's 150 is none of that but the last row's read: the generator puts a `FieldSite` at a call
of names written in the code, which resolves its key once a scene and reads by it with
`frost_get_number(place, uses, key, &value)`, no text, no buffer, no number in the step's
order. Fusion now does the same: a `World.Get` of a number with its names written in the code
looks its site up in the table of keys the host lends with the ring (`written.rs`; the host
lends a `World.Get`'s key once it has read one by the names, `sites.rs`), and with a key asks
the engine `ENGINE_READ` with the thing and the key in three of the call's numbers and nothing
else (`emit/engine.rs`, `read_first`). The host answers it before anything else
(`fusion_room.rs`, `read`; on a page `Calls::answer`): the key held to the site's names once a
step, as a set's site is held; a part the step is lent, a truth, a text, a thing that is gone
or one without the part are not read so, and the call by names follows, as before (it copies
a lent part back first). A get's site takes a number no other get or set has, as a set's did.
A `World.Get`, a call: 656 to 290 (.NET ahead of time 123 in the same runs), the same run
checksums; a number's set is as it was (548 and 532, .NET 645).

A set of a text the step made, with its names written in the code (a HUD's
`World.Set(t, "Text", "text", $"SCORE {s}")`), is written down by the module as a number's
set is: the setter copies the text's units into a text area after the ring's records (4,096
units; `pending.rs`, `TEXT_UNITS`), as the write buffer's texts are laid out, and the record
says where; a text that does not fit, or one longer than a call's buffer takes (which stops
the step on its line, as before), is asked by the names. Per call: the same made text 2,171 to
1,526 (.NET 1,687), a made text that changes 3,677 to 2,184 (.NET 2,216).

The keys a step is lent were written one at a time, as many as the largest site's number
(Vigil's sets go to 3,756): they are kept as the bytes the module reads and lent in one copy.
Vigil as played, steps 300 to 1300, that change alone: 191,509 to 189,744 a step; with the
rest, interleaved with the base and .NET: 189,242 to 188,243 (.NET 180,225), inside the spread
of one build's runs (up to 10,000), so not shown to move Vigil. That .NET number is no gap
either: over 3,400 steps Fusion and .NET are level ("Vigil against .NET over its whole
recording", 17 Dec 2026). (Interleaved medians of three,
release `frost`, `calls-get`, `calls-ns`, `calls-ts`, `calls-text` each less its game of no
calls.)

**A text the step made** (`"torch_" + k`, `$"SCORE {n}"`, what a method gave) is a string
of the step's arena (or of the persistent heap, for one a static field holds). The walk
works it out where it is written, among what else the call is given and in that order,
into a local; the module copies its code units into the same buffer when the call is
made, after the texts written in the code that stand before it. Where the library reads
a text and is given none (`null`), .NET throws inside the call, after everything the call
is given was worked out: the step stops on that line. `World.Spawn`'s `name` may be none,
as in the library (an empty text). **.NET's library takes texts of any length; Fusion's
buffer is 384 code units**, so texts longer than that together stop the step on the line
that asked, with the buffer's own sentence (`Fusion stopped: this line hands the engine
more than 384 characters of text in one call ...`; the line crosses the door with 2^26
added, `fusion::ENGINE_FULL`), before anything is copied. This is where Fusion and .NET
part. A call of texts written in the code alone is the bytes it was (`calls.ir`,
`modules.txt`). Numbers 14 and 15 are the host's: the order of the call among the
step's, and how many things the step has made. An answer below zero is the engine refusing
what was asked: the step stops on the line that asked. **A module that asks nothing brings
nothing in and is byte for byte what it was** (`modules.txt`; two imports move every
function's number by two, so a module is written a second time only when it asks).

**Who answers.** On a desktop and a phone, the door's host ("The door"). **On the web**
the module shares the player's memory, so the page's glue (`frost_platform`'s
`web/fusion-engine.js`, in the page only of a game whose module asks; `web/fusion.js` is
what it was) hands `engine.call` straight to the player's `_frost_cs_call` and
`engine.math` to `_frost_cs_math`, the functions .NET's runtime in a page is answered by;
it fills numbers 14 and 15 as the library does. The player is the one with C#'s calls and
Fusion's door both (`csweb,fusion`), which `frost export web` picks for a module that
asks; while the module steps, the host says which world, calls and loan are running
(`dotnet.rs`, `fused`). The columns are lent in place there, so a read sees what the step
wrote with nothing copied.

**`World.Spawn` with components the step makes** (since 8 Dec 2026): the library hands
the engine the components up to the first that is empty (none is an empty one), so a
component worked out while the step runs may end the list. The call is written once for
each place the list can end, in an `if` on each made component's length, from the last
such place to the first, after every text was worked out in its turn: the engine is
handed what .NET's library hands it (`more.cs`, `Parts`).

**Every question the games ask** (since 24 Dec 2026). Six of the engine's recorded games stayed on
.NET, and what kept each was read off by code and line: `Physics.Cast`, `Overlap` and their balls and
capsules (`asked`, `quarry`), `Physics.Wheels` (`wheels`, `track`), `Mesh.Make` and `Mesh.Rewrite`
(`track`), `Thing.Equals` (`embers`), and methods nobody ran, `Thing.IsNone` and properties written by
code of their own (`kit`). All six are whole now and play to the checksums .NET recorded, with
resets and seeks. Beside those the walk writes `Physics.Linecast`, `Raycast`, `Ground`, `Mass`, `Joint`,
`Impulse`, `Force` and `Paused`, `World.Tagged` and `Checksum`, `Ui.Measure`, `Frame.Fps`, `Scale` and
`Tier`, `Nav.Request`, `Path` and `Cancel`, and `Net.Player` and `Cancel`.

- **A list** the engine gives is an array in the step's arena: how many, then each thing asked for by
  its place, as .NET's library asks (`Listed`). A path's points come a few a call (`Path`).
- **A list handed to the engine** (a mesh's corners) may be longer than any call's buffer. It goes over
  where it is: a call that is none of .NET's (`fusion::ENGINE_RUN`) names the array as one text of its
  numbers' bits, the host keeps them in the order given, and `Mesh.Make` then takes them, as the one
  record .NET's library writes down (`csharp/calls/mesh.rs`), refused where .NET refuses it.
- **A `Step(float dt)` that is lent nothing** and keeps nothing is the script's step all the same (`Bare`):
  it asks for all it needs. Such a script had every method compiled and no step.
- **A property written by its own code**: `view.position = place;` calls its `set`, a method of the
  value. C# finds what the property is on, works the value out, and only then calls, reading a struct as
  it is by then; `+=` reads the property before the value (`CodedSet`). A `set` that changes its struct
  gives the struct back, as a method that does so. Refused still: one chosen while the step runs, one
  written as a value (`a.P = b.P = c`), and `++`.
- **`new Vec3(1, 4, -1)`** of a `record struct` that is what it is given and nothing more, the script's
  own too (`Recorded`).
- **The world's checksum** is worked out only for a game whose scripts name it. A script exported as
  machine code is its description, so that says `checksum` when a method asks for it.

`every_question_a_step_asks_is_answered_in_machine_code_as_under_dotnet` plays two games (2D and 3D)
that ask all of these, and counts that each answered something.

**Refused**, each with its reason: the calls that are not Fusion's yet (`Net.Host`, `Net.Join`,
`Net.State`, `World.GetText`, and names calls had before they were renamed: `refuse/engine-not-yet.cs`;
`Events.Read`: `engine-events-read.cs`), and a `break` that leaves a
`switch` from inside one of a section's statements (`refuse/switch-break.cs`).

`a_step_s_calls_of_the_engine_are_its_library_s_number_for_number` holds
`tests/fusion_oracle/calls.cs` (every call above, some in each of their forms) to the walk
byte for byte (`calls.ir`) and its module, in node with a stand-in for the engine that
writes down every call, to `calls.txt`: 138 calls over three steps, four rows at a time,
one at a time and with nothing folded, one step refused by the stand-in and stopped on its
line.

`more_of_the_language_gives_what_dotnet_gives_and_hands_the_engine_the_same_texts` holds
the made texts to .NET (`more.cs`, "More of the language" below): .NET's own library
runs each method and asks a stand-in for the engine (`RunMore.cs`), Fusion's module asks
one in node (`more.mjs`), and both write down every call's number, line and texts, which
must be the same, call for call: found, set, spawned, sent, timed, played, tweened,
loaded, heard and read, each text saying the turn it was worked out in, six calls given
none stopped on .NET's lines, and 384 characters handed over where 385 stop. The game
`crates/frost_remote/tests/fusion/texts` writes a text field, finds, spawns, sends and
prints with made texts every step, and is held to .NET through the native door, every
byte of every column after each of 120 steps.

### What each call costs the host, counted, and made cheaper (21 Dec 2026)

Vigil's whole step was level with .NET ahead of time (about 209,000 instructions a step, as
played), and the host was thought to be most of Fusion's step. **Counted first.** A
throwaway build (not in the engine) read the calling thread's instructions retired
(`thread_selfcounts`) around each part of a step and of each call the host answers, kept by
the call's number, and wrote the sums at steps 300 and 3700 of Vigil's recording (`frost
bench --warm 10`, as played; the difference over the 3,400 steps). Each probe's own cost (about
1,580 a read) is taken off; the inner parts were counted in runs of their own, so no probe
sits inside another counted one, but a call's row still carries the switched-off probes
around its parts (about 150). The door's own crossing, C's side (the module's call, the
import, the callback: about 115 a call, "A `World.Get` read by its key" above), is outside
these rows.

Where Fusion's step went (instructions a step):

| part | before | after |
| --- | ---: | ---: |
| the script's whole turn (`run_fused`: the step, what it asked done, the hand-out) | 184,240 | 156,785 |
| the module's call (`fusion.native`): its own code and every call the host answers in it | 77,377 | 50,779 |
| of which the host's answers to the calls | 47,333 | 20,196 |
| the ring's records handed over at the step's end (`end_pending`: 64 number sets at 195, 4 text sets at 920, a spawn at 5,800) | 27,735 | 27,601 |
| what was asked done after the step (`csharp::done`: 77 sets at 271) | 31,634 | 29,626 |
| the columns copied in, and back | 8,478 + 7,362 | 9,408 + 7,421 |
| the static fields handed out, what the script keeps stored | 12,796 | 13,056 |
| the rest of the engine's step (systems, the frame), the whole less the turn | about 25,000 | about 29,000 |

So the host's answers were a quarter of the turn, not most of it; as much again is the
step's changes handed over and done after it, which .NET's route pays the same way (its
library writes the same records, the same drain and the same changes take them).

Per call (instructions in the host, a call; calls a step, Vigil):

| call | a step, before / after | whole, before | after | its texts read | the answer, the name looked up in it | the ring gathered first |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `World.Find` | 8.96 / 6.00 | 1,829 | 1,275 | 581 -> 198 | 350 -> 214 | 333 -> 429 |
| `World.Set` by names (a field name the step made: Vigil's `Write` of a new mote) | 7.84 / 7.84 | 2,706 | 1,088 | 1,009 -> 186 | 1,141 -> 397 | 70 -> 71 |
| `Input.Get` | 1.91 / 0 | 1,011 | none asked | 125 | 290 | 61 |
| `Input.Held` | 1.96 / 0 | 1,013 | none asked | 130 | 282 | 63 |
| `World.Random` | 1.15 / 1.15 | 1,006 | 901 | 149 | 179 | 143 |
| `Sound.Play` of a sound at no thing and no place | 0.12 / 0.12 | 15,263 | 2,299 | 142 | 1,461 | 309; and the columns copied back first, 12,898 -> 37 |
| `World.Spawn` | 0.48 / 0.48 | 3,838 | 3,691 | 268 | 2,973 | 64 |
| `World.Despawn` | 0.48 / 0.48 | 2,010 | 1,906 | 149 | 210 | 1,115 |

What a set by names asked to change cost again after the step: 501 a change (by the names)
before, 271 after (by the key). The ring gathered before a `Find` grows because fewer calls
cross: the records it gathers were written down all the same, and are gathered once.

**What changed** (the same worlds; every run checksum the same):

- **A site keeps up to 16 sets of names, each with what it resolved to** (`csharp/calls/
  sites.rs`, `Site`, `Said`). A site whose texts the step makes may give several: Vigil's
  `World.Set(one.E, "Mote", fields[at], numbers[at])` names sixteen fields in turn, and
  `Words(name, text)`'s `World.Find(name)` three things. A site kept one set and read its
  texts again whenever they changed: every call of such a site decoded its texts, looked the
  component and the field up by name and made the field's name a `String`. Now each set is
  kept with its bytes, its field key (held to the names once a step, as before) and the thing
  a `Find` of it found, held to `World::names_version`; a call whose bytes are one of them
  (the last call's first, then the one after it, as a loop over a list of names gives them)
  is answered with nothing decoded, nothing allocated and no name looked up. A text that
  changes beside the same names (a HUD's) is read again in its own room, as it was. A set by
  names from a site is the change by its key (`Change::SetKey`, as a set the module writes
  down), which is what the change by names did: the same checks, said the same way, at the
  same moment, and the same write. A `World.Find` from a site looks the name up again only
  when the world's names changed, which no step does while it runs (what it spawns, names
  and despawns is done when it returns).
- **A `World.Find` of a name written in the code, and an `Input.Get` or `Input.Held` of an
  action written in the code, are read where the step runs, with no call** (`emit/engine.rs`,
  `steady_first`; `csharp/calls/sites.rs`, `Steady`; ABI 9). Their answer holds for the
  whole step: the world's names do not change while it runs, and neither does the frame's
  input. Asked with a ring (a native door or a page), such a call is marked
  `fusion::ENGINE_STEADY` beside its number; the host answers it as before and lends the
  answer with the ring from the next step on: the table's word for the site (the table a
  set's key is in) says where after the text area two numbers are, the thing's place and
  uses, or the player and the answer. As each step begins, a thing is found again when the
  world's names changed, and an input read for the step; one that cannot be (an action or a
  player the game no longer has) is lent as none, and the call is asked and refused on its
  line as ever. In the module the site's word is read; with a word, the two numbers are the
  answer (an input's only for the player lent), and nothing crosses and nothing is numbered
  in the step's order, as for a read by a key. Such calls take numbers no other of them has
  (`Data::site`, as sets and gets did), so a site's word is one call's. A module with no
  ring (node's stand-in, `calls.txt`) asks by the names as before, unmarked.
- **A `Sound.Play` at no thing and no place copies nothing back** (`fusion_room.rs`,
  `reads`): it reads no column (`rules::placed_in` pans it to the middle), and the copy back
  of every column the step may write was almost all of what it cost.

Vigil, as played (`frost bench --warm 10`, steps 300 to 3700, five rounds of the four in
turn, medians; release `frost`; loads 15 to 17), run checksum `f17753dfd5475a42` on every
route:

| Vigil, a step | before | after |
| --- | ---: | ---: |
| Fusion | 209,695 | 185,930 |
| .NET ahead of time | 208,715 | 204,227 |
| Fusion / .NET | 1.00 | 0.91 |

.NET's moves too: its `World.Set` of a field name the step made is the change by its key now
on every route (`calls.rs`, looked up by the names each call there, for its calls have no
site), 501 to 271 a change.

**The kernels**: none asks the engine, and their module, its C and its units are byte for
byte what they were (`benches/fusion`, exported before and after: `game.c`, `game.wasm` and
every unit the same; only `door.c`'s ABI number differs, which no step runs), so their step
alone is what it was (the table of 15 Dec above).

**What is left**, from the counts after:

- The step's changes handed over and done after it: about 57,000 instructions a step, most of
  it Vigil's 77 sets (195 to read a set's record into a change, 271 to do the change), the
  same on .NET's route.
  A set's record could be done as it is read, with no change between; it is the engine's
  core, shared by both routes, and was not touched here.
- A call that still crosses costs the host 900 to 1,300 and C's side about 115: the six
  `World.Find`s of a name the step made (`"heart" + at`, a name handed to `Words`) and the
  sets by a made name. Only an answer known before the call avoids the call.
- **The arena storage change would take** what the columns cost to copy: 9,408 in and 7,421
  back a step for Vigil's one lent part (16 columns), 9% of its step, and the copy back
  before a call that reads the world (`World.Get` of a lent part, `Placed`, a sound at a
  thing or a place). `World.Find`, the inputs and the sets gain nothing from it.
- The static fields handed out and what the script keeps stored, 13,000 a step, and the
  turn's beginning (what the script keeps read from the world, the random source), 7,900.

### A step's sets handed over and done for less, on both routes (21 Dec 2026)

After the calls, the next part of Vigil's step was what both routes pay alike: the sets a
step writes down (.NET's library and Fusion's module write the same 96-byte record), read
into a change at the step's end (`queue.rs`, `drain`) and done once the step has
returned (`apply.rs`). Vigil writes down 77 a step. Counted (a throwaway test that drains
and does 77 sets of a 16-field part on 1,000 things, 2,000 times, instructions retired
per set; the probe's own cost spread over the 77, about 20, is in each number):

| a set | before | after |
| --- | ---: | ---: |
| read into a change (`drain`) | 197 | 148 |
| done (`apply`) | 244 | 227 |
| `World::set_at_key` alone | 209 | 205 |
| `World::put` alone (the write and its change marks) | 177 | 177 |

What went: a set's record made into a call's sixteen numbers before it was read
(`set_record` reads the record itself); the thing's check (`writable`) a call that was
not inlined, with its error's text in line (now `#[cold]`, `gone`); the key checked
against the schema's field, by name of its type, twice (`World::key_component` looks
at the column once, in `drain` and in `set_at_key`); and two aliveness checks where a
set to a live thing needs one. The checks are the same and said the same way, at the
same moment; what is written, and every change mark, is the same.

What is left is the write itself (`World::put`: the column, the row's tick, the
column's version, the row's stamp and the journal of writes, about 130 of the 177),
and the change between `drain` and `apply`, which must be: a set is checked against
the world the step saw, as .NET's library checks it, and done after what came before it
in the step's order (a thing it made, a thing it despawned), when that is done.

Vigil, as played (`frost bench --warm 10`, steps 300 to 3700, five rounds of the four in
turn, medians; release `frost`; loads 7 to 9), run checksum `f17753dfd5475a42` on every
route:

| Vigil, a step | before | after |
| --- | ---: | ---: |
| Fusion | 185,948 | 180,436 |
| .NET ahead of time | 206,596 | 200,073 |
| Fusion / .NET | 0.90 | 0.90 |

### A made name's `World.Find` looked up in the module: measured, and dropped (21 Dec 2026)

Built, measured and taken out again the same day; do not build it again for this gain.
Vigil still asks about six `World.Find`s a step of a name the step makes
(`World.Find("heart" + at)`). The host lent each such site's names (up to 16: length,
units, a hash, the thing found) with the ring and the module looked the name up itself,
with no call (ABI 10). It took about 1,000 instructions off Vigil's step (180,968 to
180,098 at loads 11 to 14; 180,213 to 178,741 in three rounds at loads 7 to 9: about
0.5%, near the noise) for some 250 lines in the emitter and the host and a new ABI. The
counts above had promised more: their probes left about 150 a part in each call's row,
so such a `Find` costs the host about 700 and C's side 115, not 1,275, and the module's
own lookup (the hash, a walk over the names, one comparison of units) costs a few hundred
in its place. A `World.Set` of a field whose name the step made must cross whatever is
lent: .NET's library makes its checks on its line, where a `try` catches their refusal.

### A step runs over the world's own memory: the columns are not copied (21 Dec 2026)

The maintainers' decision of 21 Dec 2026: the copies go by changing how the world stores
its columns, in safe Rust, not by another file with `unsafe`. So the world keeps every
column of numbers in one arena (`frost_core`, `arena.rs`; docs/design/world-arena.md),
and the memory of a step under Fusion's machine code is that arena: a head the room lays
out below the columns (the module's own memory, the step's arena, the statics area, the
loan, the ring, the tables, the three lists), then every column where it is. A column
the step takes is lent as its place in that buffer. `copy_in!`, `back` and the list of
calls that had to see a copy back first are deleted: there is one way. The C is the
same (ABI 9; a game exported before plays as it is) and is still checked against the
one buffer before every load and store.

What it took, in the order it landed:

1. **Views.** A column is read and written through `Rows` and `RowsMut`, not a slice:
   safe Rust has no way from bytes to `&[f32]`.
2. **The arena.** Rows of bytes, least first, a part's columns one block; the checksum
   and a snapshot are of the values and did not move, on any route.
3. **The door hands over the world.** `fusion_native.rs`'s callback hands safe code the
   buffer's owner where it handed it the buffer (allowed by the maintainers the same
   day): no file and no block more, C goes on only over the address and length it was
   told, and the world refuses to move its arena while a step holds it.
4. **What is left of the copies.** After a step the columns of the parts it was lent
   are taken as written (the marks, as before), each column of numbers the script may
   write is read once for a not-a-number that is not the one, and a truth is made 0 or 1.
   The three lists are still copied in: they are the world's index. A module with a
   persistent heap keeps the columns it takes and may write before each step, as whole
   runs of bytes, because such a step may stop and run again. The statics area stays
   the room's own between steps: copied into the head only when the head's mark says
   the last step did not leave it there, and taken back after a step that ended.

**Measured.** An M4 Max, release builds, the machine shared with five other builders
all day (load 10 to 80), so times are ROUGH and instructions are the steadier number.
`before` is the branch at `bd4f67556`, before any of the above.

The kernels, `frost bench`'s `csharp` span in milliseconds a step (100,000 rows; medians
of five processes of 600 steps, the two builds taken in turn, load 9 to 13; both builds
end on the same world for every kernel), and the hand-written C beside it
(`scripts/fusion-bench`, three rounds, the same hour):

| kernel | Fusion before | Fusion now | | .NET AOT before | .NET AOT now | times C, now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 0.0690 | 0.0448 | -35% | 0.2087 | 0.2101 | 2.47x |
| bounds | 0.0961 | 0.0739 | -23% | 0.3725 | 0.3836 | 2.61x |
| branchy | 0.0955 | 0.0730 | -24% | 0.1696 | 0.1794 | 1.22x |
| nested | 0.1072 | 0.0818 | -24% | 0.4187 | 0.4042 | 1.19x |
| table | 0.1293 | 0.1207 | -7% | 0.2630 | 0.2703 | 1.62x |
| text | 0.0188 | 0.0118 | -37% | 0.0710 | 0.0711 | 8.77x |
| maths | 0.1476 | 0.1350 | -9% | 0.3490 | 0.3479 | 1.87x |
| fill | 0.0620 | 0.0509 | -18% | 0.3310 | 0.3311 | 1.58x |
| arrays | 0.0697 | 0.0722 | +4% | 0.2555 | 0.2554 | 2.41x |
| vectors | 0.0925 | 0.0718 | -22% | 0.1361 | 0.1431 | 2.47x |
| sums | 0.0415 | 0.0280 | -33% | 0.0843 | 0.0844 | 1.47x |

A second run of the same table at a load of 40 to 80 was too rough to read and is not
kept. By instructions the kernels do not agree with the clock: over 2,000 steps
`integrate` retires 3.5% fewer a step (817,956 to 789,559), `bounds` 6.5% more
(1,394,072 to 1,484,006) and `fill` 22% more (525,691 to 639,857). A copy is few
instructions a byte and much time; the pass that reads a written column for a
not-a-number, and the columns a heap module keeps before its step, are the other way
round. `arrays` is the one kernel no faster by the clock: its statics area is 400 KB of
arrays written anew each step, taken back page by page.

Vigil, instructions a step over steps 300 to 3,700 of its recording as played (seven
processes a build, in turn): **181,984 to 182,611 under Fusion** (spread 2 to 3%: no
change), and 202,265 to 205,418 under .NET ahead of time (+1.6%). Vigil lends one small
part, so the copies were 17,000 of its instructions, and what replaced them (the marks,
the pass for a not-a-number, the columns kept before each step because its module has a
heap, the statics area taken back) costs about the same; the rest of its step is calls
of the engine, which read and write the world through rows of bytes now. That is the
+1.6% under .NET, and it is the cost of the arena to a game in C#: looked for in the
samples and not found in any one function.

Games that never use Fusion, instructions a step as played (`frost bench`, steps 60 to
300, the builds in turn): `stress/sprites` 5,307,219 to 5,249,214, `stress/bodies`
34,536,278 to 34,382,845, `stress/scripted` 59,066,453 to 59,499,330 (+0.7%, spread
0.15%). The journal of writes became a ring in a plain list on the way (a `VecDeque`'s
push was 8% of `sprites` once the rest was level), which is why two are under.

**Held.** Every recording replays: 283 games under `frost test fixtures demos stress
docs/examples`, the 32 in C# (Vigil `f17753dfd5475a42`), and no checksum, picture or
budget was written. The oracle (`session::fusion`) holds Fusion to .NET at every step.
New tests: the arena against plain lists through 6,000 seeded changes
(`world/store.rs`), a head and a hold (`arena.rs`, `world/memory.rs`), a step that
writes a row where it is, sets the same field through the engine and makes a thing each
step while the part outgrows its block twice, and a step that writes a row and then
fills the heap, so that it runs again (`tests/fusion_native.rs`).

**Not done.** .NET's host still lends a truth column as a copy of bytes (`lent.rs`),
which the arena makes needless. The pass for a not-a-number reads every written column
whole; the C could say whether it made one. A module with a heap could keep its columns
only once its heap is nearly full.

## As a scene starts

Since 8 Dec 2026 a script Fusion compiles may have an `OnScene(string scene)` or
`OnScene(string scene, ref State state)`, which the engine calls as each scene starts, with
the scene's things in place, as it calls one .NET runs. **It is a second way into
the module of the step's own shape**, and nothing else is new:

- **The door.** A script's `OnScene` is a step of the script `3 * count + 2 + at`
  (`fusion/emit/door.rs`, beside the numbers static fields already use): what the script
  keeps goes in and comes back as for its step, and it is lent no columns and no dt. The
  door's ABI, the page's glue and `door.c` are as they were.
- **The name.** `OnScene` is not handed the name across the door: the walk writes its first
  lines as `Scene.Name()`, an engine call that gives text (`Fusion.Engine.cs`, the same
  `engine.text` as `World.GetString`), answered by `Calls::answer` from the scene the host
  has just said started. Under .NET that call answers the very text `OnScene` is handed
  (`CsharpHost::scene_started` sets it first). So the name is made where the method runs, as
  any text it asks for is, and the proofs of what lasts hold it unchanged: a name a static
  field keeps is made in the persistent heap (`fusion/lasting.rs`). `Scene.Name()` is
  Fusion's in any method since.
- **The host.** `FusionHost::run` is one function for both ways in (`Way::Step`,
  `Way::Scene`): the statics put back first, the write buffer, what was asked done after,
  a thing made kept as the thing it became, the static fields kept with the world. The C#
  host calls every script's `OnScene` in the order the scripts step, whichever compiled it
  (`csharp.rs`, `scene_started`), so a mixed game's run in the project's order too. A
  description says `scene` for a script that has one; a script with none is not called.
- **Refused**: an `OnScene` in a class not marked `[FusionCompile]` of a script Fusion
  compiles, which would never run (`refuse/scene-unmarked.cs`). Before this, such a method,
  and an `OnScene(string scene)` of a marked class, compiled and was never called on any
  route of Fusion's.

Held by a game, `fixtures/csharp/scenes` (recorded, 120 steps, eight scenes): `OnScene`
counts the scenes in what it keeps, makes a thing under a name of the scene's and keeps
it, moves the new scene's post and writes the name into a static field; the step finds the
thing by that name and loads the other scene every 17 steps. .NET against the native door,
every byte after each step (`session::fusion`); `frost export desktop` as machine code to
.NET's run (`tests/fusion_native.rs`); desktop ahead of time (`csharp_aot.rs`); in Chrome on
WebGPU and WebGL2 as Fusion's module and as .NET (`web_csharp.rs`).

The open world: 827 of its 832 methods compiled by this, where 826 did: `Game.OnScene`, `Folk.Run`'s
call by one part under two names ("Bundles"), and `RulesProbe.Run`'s `var a = f.Actor;`.
The five left read a float's bits; since a number's bits are read by the engine's rule on
every route ("Reading the bits" above), all **832 of 832** compile, in one module of
2,822,125 bytes that node takes, and every one of its 155 files is whole.

### After a put back

Since 9 Dec 2026 a script's `public static void OnRestore()` is called after the game
was put back (a snapshot, a seek, a rollback), before the script next steps, in the order
the scripts step, whichever compiled it, as .NET calls it (`csharp.rs`, `step`). Before,
Fusion compiled it and never called it: the gap `OnScene` had. It is a third way in of the
same shape, a step of the script `4 * count + 2 + at` lent no columns and given nothing
(`emit/door.rs`, `Way::Restore` in `fusion_host.rs`). As under .NET it runs before what the
world keeps of the static fields is put back, and hands nothing out: what it writes of a
marked class's fields is undone by the put back, and of the module's own kept, so it is for
the caches a script keeps of its own. The walk names it `(restore NAME)`
beside `(step ...)` and `(scene ...)`, and a description says `restore`. The page's glue and
`door.c` are as they were. Held by `crates/frost_remote/tests/fusion/restored`, whose
`OnRestore` empties a cache and counts its calls into the world: put back under .NET and
through the native door, both worlds are the same bytes and the count is one
(`session::fusion`, `a_script_s_on_restore_is_called_after_a_put_back_as_under_dotnet`).

## Mixed games

A game need not be Fusion's whole. **By script**: a script with `[FusionCompile]` on a
class is Fusion's, any other .NET's, and one host steps them all in the order the project
lists them (`crates/frost_script/src/csharp/mixed.rs`): the C# host, which owns the one
`Calls` that answers both kinds. After each script's step, whichever compiled it, what it
asked of the world is done (`csharp::done`): the same changes in the same order as under
.NET alone, so the same world. Nothing crosses between two scripts but the world: an
event one sends, a column one writes, a thing one makes is the next one's to read in the
same step. The two kinds are told apart by what the file says: an export writes a
description (`compiled N`) in place of each script Fusion compiled, and leaves the others
as C#. A thing a Fusion step made and keeps in its `[State]` struct is kept as the thing
it became, as for .NET (`Keeping::arrived`; the module's door writes a thing to come as
its place less one).

**Per method is not done**, and is not the next step: a method of one kind calling a
method of the other would set the module up again at each crossing (the door instantiates
it a call) and copy the columns across, which for small methods costs more than staying
in .NET.

`every_game...` aside, `a_mixed_game_exported_to_the_desktop_has_both_libraries_and_plays_
to_dotnet_s_checksum` (`crates/frost_cli/tests/fusion_native.rs`) holds the export: both
libraries, the marked scripts' descriptions and the other's C#, both licences, the
exported game played by `frost run` and `frost test` to the run .NET alone records, the
exported player itself with no .NET on its path, and, not asked, .NET's whole as before.

`fixtures/csharp/calls/fusion.toml` is the same game without the script that is .NET's,
which Fusion has whole: held to .NET through the native door (the same test), through
`frost export desktop` (`every_game_fusion_has_whole_...`), and in both browser players,
WebGPU and WebGL2, where the page's glue answers its calls (`a_game_fusion_has_whole_that_
asks_the_engine_plays_its_recording_in_a_browser_as_on_a_desktop`: world
`c67e88c2b2988d1b` at step 180 and run `33adafe53459ab12`, the desktop's under .NET).

`fixtures/csharp/calls` is such a game: `spawn.cs` (Fusion's: find, input, tuning, a read
of what it wrote, spawn, set, send, despawn, random, a sound at a thing, the engine's
sine and power, a timer, a tween, a `switch`), `judge.cs` (.NET's: the events the first
sent in the same step, a text made at run time) and `tally.cs` (Fusion's: a read through
the engine of what .NET's span wrote in the same step, `Frame.Size`, `World.Placed`,
`Has`, `GetBool`, `Music.Volume`). `recorded_worlds_match_dotnet_and_the_native_door_to_
the_last_bit_at_every_step` holds it, mixed through the native door, to the same game
under .NET alone: every byte of every column, what the scripts keep, the checksum and
what is heard, after each of its 180 steps, and its 181 kept checksums.

## The door

One C function is the whole surface between the player and the game's code
(`crates/frost_script/src/fusion/door.c`, ABI version 9, which `door.c` says what each
version added to: 1 until the step's arena came, 2 until the game's code could ask the
engine, 3 until the module counted its own calls, 4 until a loop's chunks could run on
threads, 8 until a `World.Find`'s and an input's answer was lent with the ring):

```c
int32_t frost_fusion_door(uint8_t* base, uint64_t size, uint32_t at, const struct frost_fusion_host* host);
```

- `base`, `size`: one buffer, the memory the module's 32-bit addresses are offsets into.
  The player owns it. Nothing in C keeps `base` after the call returns.
- `at`: where eight 32-bit words are in that buffer (ten for a module with the step's
  arena or static fields: word 8 is where the arena starts, word 9 where it ends and the
  statics area starts; and word 10, where the ring of a step's sets is, "The write
  buffer"; the player's kept numbers follow the twelfth): the script, the table of columns,
  the counts, the kept numbers, `dt`, the slots (the six the module's own door takes on a
  page), then word 6, the operation (0 count, 1 fresh, 2 step, 3 the ABI's version), and
  word 7, where the answer is written: 0 for done; minus the C# line for a script that
  stopped (calls nested deeper than 500 are such a stop, with no line and the module's
  mark, below); `-0x7FFF0002` for an address
  outside the buffer.
- `host`: who answers what the game's code asks of the engine while the step runs ("Calls
  into the engine"): two functions and a word of the player's. `asked(context, words)`
  is the module's `engine.call`, its eight words in order, every address an offset into
  the buffer; `maths(which, x, y)` is `engine.math`. Both are called on the calling
  thread, inside the call, never after it. A module that asks nothing never looks at it
  (its library is compiled without `-DFROST_FUSION_ENGINE`, and is what it was). Since
  ABI 5 a third function, `chunks(context, run, job, count)`, runs a loop's chunks of
  rows, on the program's pool of workers and the calling thread ("Threads"); a module
  with no such loop never calls it (`-DFROST_FUSION_CHUNKS` is not given).
- returns 0, or 1 when `at` is not eight words inside the buffer (then nothing was read
  or written).

**What the game's code asks is answered in safe code** (`fusion_room.rs`, `answered`):
the call's sixteen numbers and its texts are read out of the buffer, each address checked
against its length, `Calls::answer` answers as it answers a script .NET runs
(`csharp/calls.rs`), and the numbers go back. A call changes nothing of the world: what it
asks to change is done when the step returns, in the order asked, as for .NET. Some calls
read the world's columns, where under .NET a step's own writes already are, so before
`World.Get`, `Placed`, `Bone`, `Ground.At`, `Screen.Project`, `Screen.Ray` and a
`Sound.Play` at a thing, **the columns the step may write are copied back into the
world** (the sealed route: copies, no column in place). A call the engine refuses answers
below zero: the step stops on the line that asked, and the error is the engine's own
sentence. The maths are the engine's `libm`, the bits Luau gets.

The buffer (`fusion_room.rs`): the module's own 64 KiB, the step's arena when the module
has one, its statics area when it has static fields, the eight words, the kept numbers, the tables, then each column on a 16-byte
boundary. **Columns are copied**: the columns
the step takes (its description's `uses` line: a part, then the places of its columns,
fields then lists) go in before the call, and those it may also write come back after it.
Every other column of the part is taken for writing all the same, as .NET's host takes
it, so that the world's marks of what changed are the same under both hosts, and is held
to the rule of one not-a-number where the script may write it. A description with no
`uses` line (an older export) has every column copied, as before 4 Dec, when every column
and the three lists went in and every column came back.
A 64-bit player's columns are not inside a 32-bit module's memory, so today they cannot
be lent where they are; that is the next step (below).

### The one `unsafe` file

`crates/frost_script/src/fusion_native.rs`, 145 lines, six `unsafe` blocks: `dlopen`,
`dlsym`, turning the symbol into the function's type, the call, and two in the function C
calls back for `engine.call` (the call's own record, and the buffer as a slice again while
C waits). It is in
`crates/frost_cli/tests/layering.rs`'s list and is DISCIPLINE.md's tenth exception (owner,
3 Dec 2026). Built only with the `fusion-native` feature, which a player has only for
such a game. Why it is sound, as the file says and as can be checked:

- **Library.** Opened once, never closed, so the function stays where it is. The symbol
  is given the one type `door.c` declares for that name.
- **Memory.** C is handed one `&mut [u8]` that safe code owns, with its true length, for
  the length of the call. No pointer into the world crosses. `door.c` checks `at` before
  reading it, and the game's code is compiled with a compare against `size` before every
  load and store (`WASM_RT_MEMCHECK_BOUNDS_CHECK`), so C reads and writes inside the
  buffer only. wasm2c's bounds checks are **on** in what ships.
- **Return.** A trap in the game's code is a `longjmp` to `door.c`'s own `setjmp`, inside
  C: it never unwinds through a Rust frame. Calls are counted and stop at 500 deep, so
  the call returns instead of running off the stack: **the module counts them itself**
  (since 9 Dec 2026, `fusion/emit/depth.rs`, ABI 4), in a global of its own, so a page
  stops at the same depth as the machine code, where before a page went as deep as its
  engine's stack held. All of a program is known and every call is by name, so how far a
  function can lead is known too: one that leads at most four calls deeper, on no loop
  of calls, is not counted, and such frames can only be at the top of the stack (at most
  four past the 500). wasm2c's own count is off
  (`WASM_RT_NONCONFORMING_UNCHECKED_STACK_EXHAUSTION`): it was a thread-local, which a
  library on macOS reaches through a call to the system's lookup on entering and leaving
  every function. The module's instance and the
  memory's description are on the call's own stack and the trap state is the thread's, so
  two threads, or two games in one process, do not meet.
- **Host.** The callback is handed the address of a record on the calling function's own
  stack, alive for the whole call, with the buffer's address and true length. C waits in
  the callback and touches nothing, so the buffer is the player's again for as long as
  the callback runs: it makes the one slice over it and hands it to safe code, which
  checks every address the game's code gave. `door.c` keeps the host on its own stack. A
  panic in the answer is caught, the call refused (which stops the step inside C), and
  the panic raised again once the door has returned: it never unwinds through C.

What it cannot check is that a file with that export is one `frost export` made: as with
.NET's library, the game's own code is trusted to be the game's. An ABI check
(operation 3) refuses a library made by another engine version, with a sentence.

The door's own tests (`crates/frost_script/tests/fusion_native.rs`, 9): the library
missing; a file that is no library; a library with no door; a door of another version
(a later one, and an export of before the calls); what a step asks of the engine (a find,
a read of a column the step has just written, the engine's sine, a thing made, kept and
set, a call refused on its line with the engine's sentence, what was asked before it done); a
door that refuses the memory; a script that stops (its C# line, the world as it was); an
index outside a column, read and written, eleven ways, among them -1, 2^31 - 1, one made
from `dt` and a counted loop whose body writes its counter (each stops on its line, the
world as it was); calls nested without end (a sentence, four times over); not-a-numbers in a column the
script writes and in one it only reads; two games stepped from two threads at once; and
what Arm and x86 make of `0/0`. Each is an error with a sentence, never a crash.

## Columns in place: measured, and not taken (the maintainers, 4 Dec 2026)

The question was whether a native player should lend the world's columns where they are,
as .NET's host does, instead of copying them. It was built and measured on 4 Dec: a second
memory in the module, the world, starting at address 0 and spanning every address, so that
a column's address in the module was the player's own pointer, with every gate held to it
and a second door (version 2) to call it. It was faster (the cheap step through the
player: 24.7 ms against 32.1 copied), and it changed what keeps the compiled code in its
box: wasm2c's check of a memory that spans every address can refuse nothing, so inside a
column only Fusion's own compare of each index with the rows would have stood between a
fault of Fusion's emitter and any memory of the player's.

**The maintainers chose the sealed route**: the copies, with wasm2c's check of the buffer around
everything the compiled code can reach, as DISCIPLINE.md's tenth exception says. The
second door was taken out. What it left behind is safe code that makes the sealed route
stricter: the emitter no longer trusts a comment that a counted loop leaves its counter
alone; it checks (`rebinds` in `fusion/emit/stmt.rs`), and a loop whose body writes its
counter, or names something else after it, has every index compared.

**If a game ever needs more**, the way that keeps the box sealed is a reserved region: the
world lends a step's columns from one reservation that is the module's memory, so wasm2c's
check bounds them and nothing is copied. It needs an allocator for those columns inside one
reservation in the engine's core (an unsafe file of its own, the maintainers' to allow) or the
columns stored in one arena by index. What each way measured:

| way | the bound on the compiled code | unsafe it needs, and where | cheap step, alone / host | heavy, alone / host |
| --- | --- | --- | ---: | ---: |
| copies, as landed | wasm2c's check of the buffer | none beyond the door | — / 54.1 ms | — / 307.4 ms |
| **copies, only what the step takes (what ships, since 4 Dec)** | the same | none beyond the door | — / **32.1** | — / **294.2** |
| one region: the engine lends from a region that is the module's memory, checked | wasm2c's check of that region | an allocator for every column of every lent part inside one reservation, in `frost_core` (a new unsafe file, the maintainers'), or columns stored in one arena by index (a change of the world's storage for every game) | **8.5** / about 23 | 263.2 / about 284 |
| the same region with guard pages | the reservation's unmapped pages | the above, plus an 8 GiB reservation (`mmap`) and a signal handler that turns a fault into a stop, in the player (signals and `longjmp` across them: the riskiest of these) | **5.2** / about 20 | 259.7 / about 281 |
| in place, the world as memory 1 (built, measured, not taken) | Fusion's compare | none beyond the door: the call holds `&mut World` | 9.7 / 24.7 | 263.5 / 284.5 |


The "about" figures for a region are the in-place host's, moved by the difference between
the two "alone" rows. Copying only the columns a step writes while reading the rest in place
is not a separate way: whatever is read in place must be inside the bounded memory, so it
needs the region; without one, it is the copy route.

### Asked again on 9 Dec 2026: a note for the maintainers, nothing built

The benchmark set ("What was measured") put a number on the copies: for a loop over
100,000 rows of two `float` columns the machine code takes 0.02 to 0.06 ms a step and the
player's copies of what the step takes about 0.12 ms more (`fusion.copy`), so on the
cheapest kernels two thirds of Fusion's time is not Fusion's code (Fusion is still ahead
of both .NET routes on them). Nothing was changed: what crosses the `unsafe` door is the maintainers' (DISCIPLINE §2, the
tenth exception), and this is what a change would be.

- **The rule to keep.** One buffer that safe code owns, handed with its true length, and
  C compiled with a bounds check before every load and store, so a fault of Fusion's
  emitter cannot reach memory outside it. The second door of 4 Dec broke exactly that
  (a memory spanning every address bounds nothing) and was taken out.
- **What it would take, with the rule held to the letter: the lent columns live in the
  buffer.** The world keeps the columns of the parts a compiled step takes inside one
  allocation, which is the module's memory; the door hands that allocation, with its
  length, as it hands the buffer today, and wasm2c's check bounds every access to it.
  Nothing is copied in or out. Two ways to have such an allocation:
  1. *Columns stored by index in one arena of the world's* (safe Rust throughout: a
     column is a range of one `Vec`, read and written through the world's own accessors).
     No new `unsafe`; a change of `frost_core`'s storage that every game runs on, so every
     recorded game and every snapshot format is in its blast radius, and a column that
     grows must move inside the arena (the module's addresses for a step are taken after
     the world stops changing, as they are today).
  2. *An allocator of the world's that lends columns out of a reserved region* (a new
     `unsafe` file in `frost_core`, the thirteenth exception): smaller change to the
     world, larger to the discipline.
  Either way the door, the C and the check stay as they are; what changes is where the
  world keeps a column.
- **What stays to pay either way** (measured 4 Dec, in the in-place host): the rule of
  one not-a-number over the columns a step may write (about 5 ms of 600 cheap steps) and
  the world's marks of change when a column is lent for writing. The in-place host was a
  quarter faster than the copying one on the cheap step (24.7 against 32.1 ms for 600
  steps), not three times: the copy is not the whole of the 0.12 ms.
- **What should be measured before deciding** (not done): `fusion.copy` cut into the
  copy in, the copy out, the not-a-number pass and the marks, on this benchmark set; and
  the same kernels with the columns in the buffer (way 1 can be mocked in the tape's
  replay, where the columns already are in the buffer: the "step alone" column is that
  number).
- **A smaller thing that needs no decision**: a column a step only reads is copied in
  and never out, and a column it writes whole (every row, never read: `fill`) need not be
  copied in. The trees say which is which (`mut`, and a loop that writes before it
  reads); the first is done, the second is not.

### 10 Dec 2026: what the copies cost each kernel, and the one way that keeps the rule

Nothing is built. This is the note for the maintainers' decision.

**The cost today** (ROUGH, load 40 to 76, `scripts/fusion-bench`, medians of three; ms a
step). The engine's span around a compiled step, the step's own machine code from a tape
(where the columns already are in the buffer), and what is left, which is the player's:

| kernel | through the player | the step alone | the player's part | its share |
| --- | ---: | ---: | ---: | ---: |
| integrate | 0.139 | 0.020 | 0.119 | 86% |
| bounds | 0.163 | 0.031 | 0.132 | 81% |
| branchy | 0.164 | 0.053 | 0.111 | 68% |
| nested | 0.185 | 0.083 | 0.102 | 55% |
| table | 0.309 | 0.221 | 0.088 | 28% |
| text | 0.090 | 0.007 | 0.083 | 92% |
| maths | 0.248 | 0.156 | 0.092 | 37% |
| fill | 0.495 | 0.080 | 0.415 | 84% |
| arrays | 1.238 | 0.030 | 1.208 | 98% |

On seven of nine kernels most of a step is not the game's code, and no work on the
compiler can touch it: `arrays` would be 40 times faster with nothing copied. (`fill` and
`arrays` carry arrays of the step's arena as well as columns: what is kept between steps
is copied in and out too.)

**The way proposed: the lent columns live in the one buffer** (way 1 of 9 Dec, columns by
index in one arena of the world's). The rule is kept to the letter, and nothing is added
to it:

- *The bound.* The module still has one memory, handed with its true length, and the C
  still checks every load and store against it ("Checks proved away" removes a check only
  behind another check of the same memory). A second region with its own check would also
  hold, but it is a second memory in the module: wasm2c then turns off its fast path for
  every access, and the page's module would differ from today's. One buffer is simpler
  and is what the checks are already proved over.
- *What the compiled code could then reach that it cannot today:* every column in the
  arena, not only the ones lent for this step, and the arena's spare room. All of it is
  the world's own plain numbers, none of it the player's pointers, lengths or code. A
  fault of the emitter could then corrupt a column the script was never lent, where today
  it could corrupt only its own copies. That is the real price, and it is why the
  not-a-number rule and the marks of change must keep running over what was lent.
  A stricter variant: only the lent parts' columns are in the buffer the door hands
  (parts laid end to end, the door given the stretch that holds this step's), at the cost
  of an order of parts the world must keep.
- *The `unsafe` door (DISCIPLINE's tenth exception).* Its words do not change: one buffer
  that safe code owns, its true length, checked C. What changes is who owns the buffer:
  the world's arena instead of the room's copy (`fusion_room.rs`), so the call borrows the
  world for writing while the step runs, as .NET's host already does. No new `unsafe`
  file. Way 2 (an allocator over a reservation) would need one, and is not proposed.
- *Snapshots and checksums.* A checksum reads columns by part and field, row by row, not
  by where they are kept, so no recorded game's checksum moves, and that is the test: every
  recording in the repository and the ports must replay to its kept checksum before and
  after. A snapshot writes a part's columns in the same order and need not change format;
  spare room in the arena is never written out, and is zeroed when a column moves, so
  nothing of an earlier step can be read back from it. What does change is every place in
  `frost_core` that holds a column as its own `Vec`: growth (a column that grows moves
  inside the arena, so addresses are taken after the world stops changing, as today),
  removal of rows, and the borrow of two columns at once.
- *What stays to pay*: the not-a-number pass over written columns and the marks of
  change (measured 4 Dec at about a sixth of the cheap step's overhead), and the arena's
  own state kept between steps (arrays in a static field), which is a second question:
  the same answer serves it if what is kept lives in the buffer too.
- *What it takes*: `frost_core`'s column storage (the largest part: every game runs on
  it), `fusion_room.rs` and the door's caller, the web's door (`web/fusion.js`, where the
  module's memory would have to be the world's arena inside the engine's own memory: on a
  page the engine and the module are two modules, so the page either keeps its copies or
  the game's module imports the engine's memory, which widens what a page's game can
  reach to the whole engine; the page should keep its copies at first). It is weeks, not
  days, and it should land behind the replay of every recorded game.
- *Before deciding, worth a day*: `fusion.copy` cut into copy in, copy out, the
  not-a-number pass and the marks on these nine kernels, so the table's third column is
  known by part; and whether writing a column whole (never read: `fill`) without copying
  it in, which needs no decision, already takes most of `fill`'s 0.4 ms.

## The optimiser

Fusion's rule holds for its optimiser as for everything else: a module with a pass gives
the same bits as one without it, and wherever the step stopped (an index out of range,
none, a division by zero) it stops on the same line with the same words. A pass that
cannot prove that for a place leaves the place as it was. Each pass has a name, and a
test's build turns passes off by them: `FROST_FUSION_OPT=none`, or `no-checks`,
`no-scalars`, `no-once`, `no-wide` (`src/fusion/passes.rs`; a word that names no pass stops the build,
and a released `frost` reads nothing: its modules have every pass). The ideas are
NetWasm's (its compiler is under its Community License: ideas only, nothing of it is
copied), named with each pass.

**Two routes, one module each** (since 11 Dec 2026). A page's engine checks every load and
store whatever the module says, and a page downloads its module; machine code (a
desktop's or a phone's) is made by the C stage from a module of its own. So the module is
made for one route or the other (`fusion::game_for`, `Passes::machine`): what only machine
code can use goes into machine code's module alone, and a page's module is byte for byte
the one without it. An export for a desktop or a phone, and `frost fusion`, ask for
machine code's; a page's export and everything else ask for the page's.

**`checks`: checks proved away** (`src/fusion/emit/sure.rs`). While the emitter writes a
method it keeps what is known of its locals: an address made by `new` or already found
not to be none; an array made with `new T[n]` as long as `n` (a local or a written
number); the counter of a counted loop from a written number not below zero up to an
array's, a span's or a list's own length, or to the `n` an array was made with, as inside
it. A fact is about locals alone (a `ref` is never to a local, so only a `let`, a `set`
or a loop's own name changes one) and is let go of where its local is named or written,
at the top of any loop that writes it, and after any code that may not have run (an arm,
the right of `&&`, a body, a `try`, a folded method that may return early). A list's
count can change: a loop whose body may make it shorter (`Clear`, `RemoveAt`, any call)
keeps its checks. Where an index or an address is known, the comparison and its stop are
not written. From NetWasm's `Analysis/Arrays/ArrayBoundsCheckEliminationPlanner.cs` and
`Analysis/NullChecks/`; there a proof over a graph of blocks, here a walk in the order
the code is written.

**`scalars`: an object that never leaves its method is its fields** (`src/fusion/scalars.rs`).
`new C(...)` held in a local that is named once and never written, used only by its
fields and by other names given to it (each named once, never written), and only after
the `let` that made it on every way there (not from an earlier turn of a loop, not after
an arm or a `try` it was made in), becomes a struct of the class's fields kept in the
function's locals. Anything else (given to a call that was not folded, returned, stored,
compared with none or with another object, taken by `ref`, picked by a condition) leaves
it an object. The two cannot be told apart: a new object's fields are zero and so are the
struct's, and none of its names is ever none. One thing differs, toward .NET: a step that
made so many that the arena was full stopped on Fusion's own mark, and now goes on. From
NetWasm's `Analysis/Allocations/NonEscapingAllocationReplacer.cs` and
`Analysis/AddressTakenValues/StructLocalScalarReplacer.cs`; folding has already put the
constructor and the small methods in the method, so the pass reads no other.

**A struct copied into a name is the numbers of it that are used** (`src/fusion/emit/taken.rs`,
with `scalars`, since 24 Dec 2026). `Foe foe = foes[i]`, the name of a `foreach` and the item of
a query are copies of the element, and each number copied is a load held to the memory's end,
which the C compiler cannot leave out. Now only what the method's trees use of the name is
loaded: the fields named after it, and all of it where the name stands alone. The element is
still found, so an index outside, none and a changed list stop as before.

**`once`: a static field read once a loop** (`src/fusion/once.rs`). A counted loop that
reads an array or a list a static field holds, whose bound and body cannot write the
field (no `s = ...` there or in a method folded in, no call that stayed a call, none of
the engine's own trees that find things by address) and whose method takes no `ref` to it
(the walk refuses one to a static field anyway), reads it into a local before it starts.
Reading a static field never stops, so moving the read stops nothing; every check is
still made where the field is used, on its line, and the local is then a local like any
other, so `checks` proves the index of `for (i = 0; i < marks.Length; i++) marks[i]`. From
NetWasm's `Analysis/LoopInvariantFields/` (any field a loop never writes, read once);
here a static field alone, which nothing but a call or a `ref` can reach by another name.

**A value a loop over arrays names for one use is that use's** (`src/fusion/emit/wide/alone.rs`, with
`wide`, since 24 Dec 2026): `float x = xs[i]; ys[i] = x * 2;` is written as `ys[i] = xs[i] * 2`, which
a turn does four vectors of where the name had made it two.

**How it is held.** `taken.cs` holds the last two rules to .NET: 333 calls, 60 of them stops, with
every pass and with none. The whole Fusion oracle, `--test fusion_native` and `frost_remote`'s
`session::fusion` pass with every pass, with none and with each left out. `sure.cs` is a
method per edge of a proof (an index one past the end on the last turn, a list made
shorter by another name or a call, a bound or an array written in the loop, none met on
the second turn, an object named in an arm and used after, a static array swapped by a
folded method and by one that stays a call), compared with .NET call by call, stops and
their lines included, under every pass and with each left out (`sure.rs`). `loops.rs`
writes random loops over arrays, lists, objects that may be none and small objects made
and dropped (`program(seed)` is the same text everywhere) and holds each, on eight pairs
of inputs, to .NET the same way, and each pass to the module with none, bit for bit, and
machine code to node. Its bodies give the names its loops go over another value, and its
operands the name they belong to (`xs[(xs = other)[0]]`); each such shape is also there
alone (`RENAMED`). The gate runs 300 seeds, and
`FROST_ORACLE_FIRST=400 FROST_ORACLE_SEEDS=400 cargo test -p frost_script --features dotnet --test fusion random_loops`
runs more (400 at a time: the walk of one file of thousands is slow). 3,200 seeds of the
generator as it then was were run for the three passes with no difference. Two of them grew a
list in a loop that never ended: .NET throws `OutOfMemoryException` after minutes, Fusion's step stops
when its arena is full, and where each runs out is how much room it has (and `scalars`
takes less of the arena, so it runs out later), so such a stop is held to .NET's and to the
module with no pass as out of room, on whatever line. A module none of the passes touch is the same bytes as before (`modules.txt` and
every held `.ir` did not move).

**What was measured** (6 Dec 2026, an M-series Mac shared with other builds, load 10 to
21: instructions retired, which a busy machine moves little; cycles moved too much to say
anything). `speed.rs` counts a turn of a loop's innermost body, in node (V8, as a browser
runs the module) and as machine code (wasm2c and clang with the export's flags), the
least of three of a long run less a short one:

| method | pass | node: before, after | machine code: before, after |
| --- | --- | ---: | ---: |
| `speed_sum` (an array by its length) | `checks` | 9.83, 7.30 | 9.14, 9.10 |
| `speed_fill` | `checks` | 10.50, 8.00 | 13.02, 10.02 |
| `speed_listed` (a list by its count) | `checks` | 10.08, 7.92 | 9.32, 9.32 |
| `speed_pairs` (two arrays of one length) | `checks` | 25.45, 15.41 | 34.27, 21.18 |
| `speed_divided` | `checks` | 42.04, 37.97 | 23.15, 23.11 |
| `speed_vectors` (two small objects a turn) | `scalars` | 83.68, 6.03 | 122.02, 0.00 |
| `speed_marked` (a static field's array by its length) | `once` | 10.21, 7.42 | 9.02, 9.02 |

"Before" is the module with that pass left out and the others in; the rest of the
methods (`each`, `grid`, `fields`, `tabled`) moved by no more than their spread, up to 9%
in node and under 0.5% as machine code. clang had already taken the checks out of the
plainest loops and the static field's read out of `speed_marked`; V8 had not. With
`scalars` the objects of `speed_vectors` are locals, and clang works the loop out to
nothing. The module of `speed.cs`: 6,762 bytes with no pass, 5,659 with all three.

And a whole game's step (`session::fusion`'s `the_measured_games` and
`the_modules_of_the_measured_games` write what a person times): node asked again what
the page's door asked it, and `frost run --headless` (release) of a desktop export, a long
run less a short one, the least of five, instructions a step with what the engine does
around the step included:

| game | pass | the module | machine code a step | node a step |
| --- | --- | ---: | ---: | ---: |
| `churn` | none to all | 68,960 to 64,487 bytes | 733,205 to 723,247 (spread 0.2%) | 2.04 M to 1.92 M (spread 4 to 12%) |
| `churn` | `checks` | 68,946 to 64,487 | 733,451 to 723,247 | within the spread |
| `churn` | `once` | 64,533 to 64,487 | 724,024 to 723,247 (under the spread) | within the spread |
| `statics` | none to all | 83,326 to 78,001 | 435,707 to 434,695 (spread 0.7%) | within the spread (18 to 55%) |
| `heap` | none to all | 28,867 to 26,495 | 96,254 to 93,945 (spread 1%) | within the spread (5 to 15%) |
| `heap` | `scalars` | 26,597 to 26,495 | 94,599 to 93,945 (spread 1.3%) | within the spread |

`scalars` does not change `churn` or `statics` (the same bytes), `once` does not change
`heap`. In node a step is mostly the door's JSON and the page around it: two runs of the
same module were further apart than any pass moves a step.

`demos/bunnymark-fusion` is the same module with every pass and with none (891 bytes): its
step is a loop over columns, which none of the passes is about.

**Measured and not built.** A divisor written in the code needs no check, and leaving it
out changed nothing on either route: both compilers fold it. `wasm-opt` is not a
dependency (no new one may be); measured beside the passes (Binaryen 133's `wasm-opt -O3`, by
hand), it makes the modules a little more than half as long (`churn` 64,487 bytes to
35,962, `statics` 78,001 to 43,694, `heap` 26,495 to 14,789; the same answers), and what
it does to a step in node was inside the spread. What it changes in the machine code was not measured.

### Twins written once (14 Dec 2026)

Every script is compiled with its own copy of what it uses: the game's libraries, the
engine's C# library, and the functions the engine writes for it (what keeps and collects
its static fields, `fusion/kept.rs`, `fusion/collect.rs`). A big game had the same function
dozens of times. The emitter now writes each function once (`fusion/emit/twins.rs`): two
functions are twins when they take and give the same, have the same locals and the same
code, and each call of one goes to a twin of what the other's calls. That grouping is found
by the bytes with the callees left out, then split by the callees' groups until nothing
splits (so functions that call themselves or each other are twins too). Each group keeps its
first; every call goes there. A function the module gives out by name is never folded.

Nothing a game can see moves: a twin is the same instructions, so the same world, the same
stop on the same line (a constant in the code), the same kept text. The emitter's list of
methods (`Emitted::functions`) keeps every method with the function it now is, so the
inspector, `--functions` and a stop's message still name the author's method; two methods
may now name one function. The inspector says so, so that two methods are not read as
costing twice: a twin after the first is listed with the method it shares its body with
(`the same function as ... written once`; `twin_of: {script, method}` in `--functions
--json`, null for the first), and its size is that one's.

The bench of 50 scripts (`benches/bigcs/make.py`): 1,987 functions became 268, the
module 4.37 MB became 1.05 MB. The largest groups were the engine's own per-script functions
(the keepers of static fields' types: 1,300 functions in 127 groups).

### Units of C (14 Dec 2026)

wasm2c writes a module as one file of C, and a C compiler compiles one file on one core.
For a big game that was the export's whole wait, and a line changed in one script paid all of
it again. An export now cuts wasm2c's file into units by owner (`csharp/units.rs`), by a
rule of ours, never wasm2c's `--num-outputs` (its files follow the functions' sorted names,
so one function more moves many):

- a function whose every method is one script's (Fusion's map, `Game::owners`,
  `fusion/methods.rs`) is in that script's unit and is named by the script and the method;
- a script of 512 KB of C or more is several units (since 23 Dec 2026): each function of 48 KB
  or more is one, with the smaller ones only it calls; one two of them call is copied into
  both, as the shared ones are, and what is called from outside the script is in its own;
- a function of several scripts (twins written once) or of none (`#collect`, the routines of
  two lanes) is in one of eight shared units by its name, and is named by its content (its
  code with every callee left out, and the same of each callee);
- what has no method (the door, the allocators, the beginning) and the rest of wasm2c's file
  (the instance, the exports, the data, which every unit names as `extern`) is the unit `rt`.

Names and units follow from what a function is and whose it is, never from its place in the
module, so a line changed in one script changes that script's unit alone. Every unit includes
`split.h` (the top of wasm2c's file) and declares what it defines and calls in the order of
their names. The units are compiled at once on every core; each object is kept under a key of
its C, every header it includes, the compiler's own words for its version and every flag
(`fusion-native/objects/KEY/unit.o`), made beside its place and renamed in whole, never
written again, the 2,500 used last kept. The door is one more unit. The library is
still kept by the keys of them all, so an export of a game that did not change compiles and
links nothing. `frost fusion inspect --functions` builds one unit, as before, since it names
the machine code by wasm2c's own names.

### Checks proved away, never dropped (10 Dec 2026)

**The guarantee stays as it is**: compiled game code cannot read or write outside the
memory the player lent it. What changes is how often that is asked. A check is left out
only where it is proved that an earlier one already answered it, and what proves it is one
fact about the memory: **it is one stretch of bytes from address 0, and it does not get
shorter or move while a call runs.** So an access that ends at or below where a checked
access has already ended is inside, whatever it reads. Nothing is ever assumed about the
game's own objects (that an array is as long as it says, that an address is an object's):
were the module wrong about those, the checks that remain stop it exactly as before.

Three steps use the one fact, each smaller than the last in what it trusts:

1. **The memory's size is read once a function** (built, `once` in `machine.rs`). wasm2c
   reads it again after every call, in case the call made the memory longer. A Fusion
   module never does: wasm2c writes `wasm_rt_grow_memory` wherever a module asks for more,
   and the C is left as it was if that name is in it; the door never changes what it lent
   during a call; and no store can reach the size, which is on the door's stack, outside
   the memory every store is checked against. With the size one value for the whole
   function, the C compiler itself drops a check that an earlier check of the same
   function covers, across calls too. Every check is still in the C: the compiler proves,
   Fusion removes nothing.
2. **A function is kept whole** (built, `WHOLE` in `machine.rs`, Apple's clang only).
   Apple's clang moved every place a step may stop into a function of its own, with a name
   and an entry in the unwinding table: 44,000 of them for the open world, a third of its
   library. `-Xclang -fno-split-cold-code` keeps them in the function, where they are two
   instructions. (`-mllvm -hot-cold-split=false` is accepted and does nothing.)
3. **Fusion marks what it proves, and the C stage believes only the marks** (built for the
   loop four rows at a time, 10 Dec; for fields and elements, 11 Dec).
   The emitter knows what the C compiler cannot see through wasm2c's 32-bit sums: that two
   accesses are fields of one object, that an element's fields follow one index check,
   that a counted loop goes up an array whose last element was reached before it began.
   `emit/sure.rs` keeps, beside what it knows of a local (not none, as long as `n`), how
   far from the address in it an access has already reached; an access no further is
   marked in the module by an alignment of one byte, which costs no bytes and which every
   engine ignores (a page's engine goes on checking all of them). Where a whole extent is
   known and nothing has reached its end (an array before a counted loop over it, an
   element of several fields), the emitter writes one read of its last byte, the sum made
   in 64 bits so that it cannot wrap. `c_of` reads the marks from the module and writes
   wasm2c's own unchecked access for a marked one; a function whose accesses it cannot
   pair one for one with the C's stays as wasm2c wrote it. Built so far: before a loop
   four rows at a time, one read of the last byte the loop touches from each column or
   array it goes up (`reach` in `emit/wide/write.rs`), and every vector load and store of
   the loop marked (`csharp/covered.rs`). The probe moved the bytes of the `sim`, `step`,
   `wide` and `sim3` fixtures and of the two sims with the measured exports, re-pinned
   under the maintainers' rule of 10 Dec.

   **One check covers all of an object's or an element's fields** (built, 11 Dec; in
   machine code's module alone, "Two routes, one module each": a page's engine checks
   every access whatever the module says, so a page's module has neither the marks nor
   the reads below, and is byte for byte what it was). A place in memory is known by the locals that find it: an object or what a `ref` stands
   for by its local, an element of an array or a span by the array's local and an index
   that is a local or a written number, the state the script keeps, the static fields.
   `sure.rs` keeps, for each, how far from its address a checked access has ended, and
   lets it go where any of those locals is named or written (writing an object's field
   writes no local), and where code that may not have run ends, as for every other fact.
   A later access of the same thing that ends no further is marked. One that does end
   further wants the first access to have reached the thing's end: the method is then
   written a second time, and that first access reads the thing's last byte before it, a
   checked read of one byte, after which every access of the thing is marked. A method
   in which no access wants that is written once, and no probe costs a byte where nothing
   uses it. An element found so was found inside its array, and the array not none: a
   second `a[i]` compares neither again. A store is judged before its value is worked
   out, since its address is taken first, and teaches what it reached only if the value
   wrote none of the locals that find the thing.

   A probe reads the last byte of a thing that was made whole in the memory (by the
   arena, the persistent heap, the statics area or the loan), so it stops the step only
   where the first access would; that is what keeps the stop on the same line. Were it
   ever otherwise, the probe is a checked read: the memory is never read outside.

   Measured on the open world's desktop export (11 Dec, before and after): its
   `fusion.dylib` 2,461,576 -> 2,395,528 bytes, 938,321 -> 898,016 gzipped, 669,972 ->
   641,709 with brotli; machine code's module 2,218,903 -> 2,202,233 bytes (fewer index
   and none compares outweigh the probes). The page's module does not move.

   **Loops written four rows a turn by hand** (built, 11 Dec, machine code's module). A
   `Vector128` loop `for (; i + k <= part.Rows; i += s)`, whose counter is not below zero as
   it starts (a written number), is written nowhere in its body, and whose body has no loop
   inside, has rows `i` to `i + k - 1` of the part inside at every turn: the four lanes of a
   column at `i` are not compared with the rows, each column it goes up has its last byte
   read before the loop (`reach`, as a loop four rows at a time has), and every vector load
   and store of it is marked (`strided` in `emit/sure.rs`). `vectors` went from 0.037 to
   0.030 ms a step (ROUGH, load 114-124, the builds taken in turn, medians of nine).

   **Sixteen rows a turn, only where a loop reads nothing** (built, 10 Dec). With no check
   left in it, a loop that only writes (a fill, a clear) is written four vectors a turn
   first: `fill` went from 0.036 to 0.020 ms a step, 0.75 times the C ceiling. A loop that
   reads too was slower written so, and stays four rows a turn: the step alone, the two
   builds taken in turn, medians of nine, `arrays` 0.027 -> 0.035 ms and `bounds` 0.030 ->
   0.0365. The likely cause is the C compiler keeping each vector's loads after the stores
   before it, since it cannot know the columns do not overlap; Fusion knows they do not
   (each is its own stretch of the loan). Next to try: tell the C stage so for those loops
   (`restrict` on the column pointers of a marked loop), and measure again.

**The oracle for the marks** (built with step 3; `FROST_FUSION_HELD` in a test's build, and
the native fixtures run under it as well as as exported): a build of the same C that keeps every check
and gives each function a high-water mark, raised by each checked access to where it
ended; a marked access must end at or below it, or the step stops on a mark of its own
that no oracle expects. That is the fact above, tested as it is stated, not the
emitter's reasoning repeated. The whole Fusion oracle, the random loops and the native
tests run under it.

**Measured** (the open world's 832 methods as one module of 2,854,829 bytes, one object,
this machine's compiler, the export's flags; and its library as linked):

| built | code | object | library | gzipped | library as times NativeAOT's |
| --- | ---: | ---: | ---: | ---: | ---: |
| before | 3,004,988 | 4,492,352 | 5,013,264 | 1,154,291 | 1.78 |
| no names but the door's (`-Wl,-x`) | 3,004,988 | 4,492,352 | 3,135,208 | 865,665 | 1.12 |
| and functions kept whole | 2,250,392 | 2,282,896 | 2,329,832 | 675,585 | 0.83 |
| and the size read once | 2,127,268 | 2,163,120 | 2,197,720 | 628,778 | 0.78 |
| no checks at all (the floor; measurement only) | 1,635,468 | 1,695,384 | 1,718,792 | 436,204 | 0.61 |

The library is the one object linked as the export links it, without the door (96 lines).
NativeAOT's library for the same game is 2,810,816 bytes, 1,253,497 gzipped, and holds
.NET's runtime and collector with the game; Fusion's holds the game's methods alone, its
collector among them. Gzipped, the fourth row is half of NativeAOT's.

**No kernel is slower** (ROUGH, load 32: the step alone from each kernel's tape, medians of
five, ms a step; before, as built now, and with no checks at all):

| kernel | before | now | no checks |
| --- | ---: | ---: | ---: |
| integrate | 0.021 | 0.020 | 0.018 |
| bounds | 0.031 | 0.031 | 0.030 |
| branchy | 0.071 | 0.070 | 0.065 |
| nested | 0.108 | 0.114 | 0.088 |
| table | 0.229 | 0.214 | 0.162 |
| text | 0.007 | 0.007 | 0.006 |
| maths | 0.156 | 0.155 | 0.153 |
| fill | 0.094 | 0.094 | 0.044 |
| arrays | 0.030 | 0.030 | 0.030 |

The first two steps are about size. The time is in the last column: `fill`, `table` and
`nested` spend a quarter to a half of their step on checks of addresses that change every
turn of a loop, which only step 3 can prove.

What is left between the fourth row and the floor, 492 KB of code, is what step 3 is for.

### A walk's numbers held in registers (16 Dec 2026)

On arm64 a C compiler makes a floating-point constant that `fmov`'s eight-bit immediate
cannot hold (480, 1600, 0.3: the immediate holds 1/8 to 31 in sixteenths, either sign) as two
instructions: its bits into a whole-number register, then `fmov` into a floating-point one.
LLVM's loop pass (MachineLICM) lifts the first out of a loop, being something it can always
make again, but the second, a cheap copy between the register files, only while it judges the
pressure on registers low, and in a function with a deep nest of loops and many live doubles
it does not: Boids' list walk copied six constants on every candidate (six of its 39
instructions) while eight floating-point registers stood unused. `-mllvm -hoist-cheap-insts`
and `-mllvm -avoid-speculation=false` change nothing; a small function with the same loop has
them all lifted. Apple clang 21 and the NDK's clang 18.0.3 do the same (6 and 10 such copies
in the walk's loop).

So inside a `while` (a walk, which no C compiler makes lanes of), machine code's module writes
a float constant that is compared with, added to, taken from or multiplied by another, is not
0 and is not one the immediate holds, as its bits made a float (`i64.const`,
`f64.reinterpret_i64`; `emit/binary.rs`, `held_bits`); the page's module is as before. The C
stage (`csharp/constants.rs`) gives each such pair a variable of the function's, set from the
same bits before the outermost loop around it and passed through an empty `asm` that says it
is in a floating-point register (`FROST_HELD`, on arm64 alone; elsewhere the compiler folds the
bits back into the constant). The same bits made a float the same way; the `asm` does nothing
to them. Not for any loop: holding a constant in a loop the compiler makes lanes of put the
lanes' copy (`dup`) back into the loop (the `nested` kernel, 7% more), and a loop alone was
already served (Vigil, 0.8% more when every loop's constants were held).

Measured (instructions a step, release `frost`, the scoreboard's rows, three rounds
interleaved, medians): Boids at 1,024 7,691,713 to 6,568,217; Vigil, the sprite scene, the
sleepers and ten of the eleven kernels have no such constant and the same machine code; the
`maths` kernel has two, 2,456,576 to 2,455,782. Held by `tests/fusion_oracle/looked.rs`:
`looked_held` (either side of the immediate's edges, -0, the least double and float, the
greatest float, not-a-numbers with payloads) and `looked_boids` give .NET's columns as machine
code with the hold, and the same raw bits, payloads included, as the C without it
(`-DFROST_HELD(x)=(void)0`); and `looked_boids`' machine code has no constant copied into a
floating-point register inside a loop with the hold, and has some without it, so a C compiler
that comes to lift them itself, or to undo the hold, fails the test.

**Vectors too (16 Dec 2026).** A loop four rows at a time (the emitter's own lanes) spreads a
number the same for every row over the lanes once, before the loop, into a local. To the C
compiler a float written in the code so is a constant vector, made again where it is used: a
`dup` from a whole-number register, which the loop pass leaves in the loop as it leaves the
`fmov`. The sprite scene's library had 17 `dup`s from whole-number registers in its loops'
blocks; read from its machine code, only one of them is on the path every turn takes (524.0,
the floor's test), the others in the arms of a bounce, which few turns take, or are not
constants (a counter spread for a turn, the remainder by 1,000's magic number). So machine
code's module spreads a float that `holdable` allows (the walk's rule above: compared with,
added to, taken from or multiplied by, not 0, not the immediate's) from its bits as whole
numbers (`i64.const`, `i64x2.splat`, a float's bits twice in each 64; `wide/shape.rs`,
`held_lanes`), and the C stage holds the local it is set into where it is set
(`FROST_HELD(var_lN)`). A whole number is never held: the C compiler turns a division by a
constant into a multiplication, and a held divisor would be divided by. Apple clang 21: the six
`dup.2d` of such floats in the sprite step's loops are gone; the NDK's clang 18.0.3: six to
none. The step alone (the tape of 12 steps of 20,000 critters replayed through the door, with
the calls less without, interleaved medians of three): 551,075 to 545,287 instructions a step,
0.29 a sprite, 1%. Of the eleven kernels six have such a float and other machine code; none
moved past its runs' spread (`arrays` 245,892 to 240,602, `bounds` 883,088 to 885,540). Held
by `looked.rs`: the sprite step (`looked_slots`) gives .NET's columns with the hold, the same
raw bits without it, and has no `dup.2d` from a whole-number register in its loops with the
hold and some without; a C without `FROST_HELD(var_l` fails it.

### A covered element read as one scaled load (16 Dec 2026)

wasm2c writes an element's address in WebAssembly's 32-bit arithmetic: the array's address
plus the index times the element's size, then the load at that sum widened to 64 bits, so the
C compiler makes the sum (a shift and an add) before a load that widens it. For a covered
access (above: it lies inside a stretch a checked read already reached, in a memory shorter
than 4 GiB) the 32-bit sum does not wrap, so the sum made in 64 bits of the same two locals is
the same address, and arm64 reads it in one instruction (`ldr d0, [x1, x2, lsl #3]`).
`csharp/scaled.rs` gives a covered load or store that sum when the lines just before it make its
address from two locals and a size of 1, 2, 4, 8 or 16 (a product or, since 17 Dec, a shift; and
nothing between writes a whole number, below); any other shape is left as wasm2c wrote it. The oracle's C (`FROST_FUSION_HELD`) rewrites nothing
and instead holds each such access to its 32-bit sum equalling the 64-bit one, ending the
process where it would not. Boids at 1,024, instructions a step as played: 6,414,163 to
5,812,565 (two loads a candidate lose their shift and add).

### Loops four rows at a time walk a pointer (17 Dec 2026)

Read from the machine code of the kernels against the C ceiling: in every loop four rows at a
time, each column's address was WebAssembly's 32-bit sum (`l4 + (i << 2)`), which arm64 can
only use as a register offset widened in place (`ldr q2, [x8, w12, uxtw]`). Such an access
cannot be paired with the next (`ldp`, `stp`) nor move its own pointer, so `fill` stored 16
rows in 8 instructions where the C stores them in 5 (`stp q0, q0, [x6], #0x40` twice), and
`arrays` read and wrote 16 in 21. Nothing in the loop was a check: those were already proved
away. `scaled.rs` already made a covered load's sum in 64 bits, but only for a product
(`C *= D`), and only for a load with its sum on the lines just before it; the loops write a
shift (`C <<= (D & 31)`), and a store has its value between the sum and the store. It now takes
both, the same proof (a covered access's 32-bit sum does not wrap), for loads and stores, and
the oracle's C holds each such sum as before. The module's bytes do not change.

The step alone (12-step tapes, 200 plays, instructions a step, interleaved medians of three;
every call left the tape's bytes; release `frost` of `2cc8ad8bc` against the change):

| kernel | before | after | after / before | C ceiling | Fusion / C before, after |
| --- | ---: | ---: | ---: | ---: | ---: |
| integrate | 429,491 | 404,520 | 0.942 | 250,503 | 1.71, 1.61 |
| bounds | 880,132 | 804,979 | 0.915 | 675,342 | 1.30, 1.19 |
| branchy | 1,138,036 | 1,037,884 | 0.912 | 2,000,113 | 0.57, 0.52 |
| nested | 2,086,107 | 1,789,609 | 0.858 | 1,270,382 | 1.64, 1.41 |
| table | 3,147,424 | 3,027,474 | 0.962 | 1,511,278 | 2.08, 2.00 |
| text | 45,901 | 45,798 | 0.998 | 24,070 | 1.91, 1.90 |
| maths | 2,415,345 | 2,395,352 | 0.992 | 1,787,025 | 1.35, 1.34 |
| fill | 268,295 | 169,985 | 0.634 | 131,253 | 2.04, 1.30 |
| arrays | 278,070 | 196,830 | 0.708 | 154,000 | 1.81, 1.28 |
| vectors | 850,264 | 775,224 | 0.912 | 675,465 | 1.26, 1.15 |
| sums | 275,225 | 250,242 | 0.909 | 231,123 | 1.19, 1.08 |

Vigil, the whole step (steps 300 to 1300, medians of three): 188,321 before, 188,108 after,
.NET ahead of time 187,744 (its loops are few; the same run checksum on all three). The
libraries' code is the same size to the byte on every kernel and on Vigil.

The C ceiling is `ceiling.c` with `-O3 -ffp-contract=off -fno-fast-math`, as
`scripts/fusion-bench` builds it. Built without `-ffp-contract=off` (as one table of 16 Dec
was) clang fuses each multiply and add (`fmla`): `integrate` 200,441 and `nested` 1,123,866,
which no route that keeps .NET's bits may do.

What else was tried, each alone against the same base, and not taken:

| candidate | what it did | why not |
| --- | --- | --- |
| `-O3` in place of `-O2` | `table` -3.2%, every other kernel within 0.3%, Vigil the same; `table`'s code 8% larger, Vigil's 4% | the rule above ("never `-O3`") is the maintainers'; 3% on one kernel does not ask for it |
| `-funroll-loops` | nothing: the same instructions to within 0.05% and the same code size | the loops' counts are not known to the compiler (a 32-bit counter that may wrap) |
| link-time optimisation across the units (`-flto`) | `branchy` +6.6%, `maths` +0.4%, `arrays` +0.8%, Vigil +1.1% | slower, and an edit would compile the whole library again at the link |
| the memory's base and size in locals | already so: wasm2c keeps both in locals of each function, and `once` reads the size once a function | nothing left to do |
| `restrict` between the memory, the statics and the host's structs | the statics are in the same memory; LLVM gives `restrict` on a local no meaning, only on a parameter, and wasm2c's accesses take the base as a local | no place where it is both true and seen |
| checks hoisted out of loops | none left in these loops: the covering read already stands before each | nothing left to do |

### Arrays of linked lists: indices known below their length (16 Dec 2026)

A list kept in arrays (Boids' `heads` and `nexts`: each element the next index, or -1 at the
end) is walked by `while (j != -1) { ..xs[j].. j = nexts[j]; }`, and `xs[j]` compared `j`
with `n` although every element of both arrays is -1 or below `n`. `emit/ranged.rs` finds
such a family in a method's trees: `int[]` locals named once and never written, made
`new int[n]` (`n` a local named once, never written) or `new int[k]` whose zeros
`Array.Fill(a, -1)` overwrites before anything else names it (the call, where it is not
folded, recognised by what the called method is: a counted loop from 0 to the length writing
each element the value and nothing else); never leaving under any name given to them (only
an element read or written, a length, a test for none); and every element written -1, an
element of the family, or the counter of a counted loop around the write from a number not
below 0 to `n` (a fixpoint drops any other, and what it fed). A local given such an element
is -1 or below `n` (`sure.rs`, ranged); inside a `while` on it being not -1 whose body writes
it only with such elements and does not write `n`, it is below `n`, so `xs[j]` and every array
as long is not compared again. Held by `looked.rs`: `looked_boids` (heads filled by
`Array.Fill`, nexts given heads and rows) gives .NET's columns, and `looked_spoilt` (a head
written past the rows by another path) is no family and stops where .NET stops, on 16 worlds
of 11 row counts; `ranged.rs`'s test reads both families. Boids at 1,024, instructions a step
as played: 5,812,565 to 5,368,922 (.NET ahead of time 6,957,595, .NET's JIT 6,230,067).

## Four rows at a time

A counted loop over a part's rows is written twice: four rows at a time with
WebAssembly's 128-bit instructions (`emit/wide/`), then one row at a time for the rows a
whole four does not cover. The one module is what every route runs: a page's engine takes
the instructions as they are, and for machine code simde's header gives each as NEON on
Arm and SSE on x86 ("The pipeline"). Each four-row instruction computes what the one-row
instruction computes, to the bit, so nothing here is a trade: there is no fast-math
switch, floats are never added in another order, and a multiplication and an addition
are never fused (`-ffp-contract=off`).

**What a loop may hold** (since 9 Dec 2026; before, only straight arithmetic and picks):

- **Arithmetic, compares, conversions, picks** of `float`, `double`, `int`, `uint` and
  truths; `Math.Abs`, `Sqrt`, `Min`, `Max`, `Floor`, `Ceiling`, `Truncate`, `Round`. The
  lesser and the greater are .NET's (a not-a-number if either is one, -0 below 0), which
  is what the instruction gives.
- **`if`s.** Both arms are worked out for all four rows and what an arm writes (a local, a
  column of the row) is picked row by row by the truth of its condition; the other rows
  keep what they had. Nothing a loop of this shape may hold can stop the step or be seen
  from outside its row (no division of whole numbers, no call that stayed a call, no
  array), so an arm worked out where its condition does not hold changes nothing.
- **Small methods folded in**, with `return`s wherever they are: each `return` gives its
  value to the rows that reach it, which are then out of what follows in that method.
- **musl's sine and cosine** of a `double` (`Maths.Sin`, `Math.Cos`, and of a `float`
  through its `double`), two rows at a time by the engine's routine of two lanes:
  "Maths in the module" says how each row keeps its bits.
- **Sums kept between rows.** Whole numbers added up or taken away (`n++` under an `if`,
  `bits += ...`) wrap, so their order does not matter: four sums side by side, added into
  the local after the loop. Floats added up (`sum += x * dt`) are added **in the rows'
  order**, one after the other, by the one-row instruction, exactly as the one-row loop
  adds them; only what is added is worked out four rows at a time. A row an `if` leaves
  out adds the number that changes nothing: 0 for whole numbers, -0 for floats added
  (`x + -0` is `x` for every `x`, and -0 for -0), +0 for floats taken away.
- **Any start and end.** A loop that does not run from a written number to its part's
  row count (`for (i = 1; i < some; i++)`) does four rows at a time up to the lesser of
  its end and the part's rows, and nothing when it starts below zero; the rows after are
  the one-row loop's, which stops the step where there is no such row, as before.
- **A loop inside a loop**: the inner one is looked at as any other, with what the outer
  one holds the same for all of its rows.
- **Arrays and lists** of `float`, `int` and `uint`, read and written at the loop's
  counter (`a[i]`), beside a part's columns or with none (`emit/wide/arrays.rs`): a local,
  a field of an object (`this.Items[i]`), a static field's. The array is found once before
  the loop without stopping the step, and the four-row loop runs up to the least of the
  loop's end and every array's length, so where the loop as written would stop (no array,
  an index past its end) the one-row loop after it stops on the same row and line. A list
  counts each write to it, four a turn.
- **The counter as a number** (`i * 3`, `(float)i`): the four rows' own.
- **An end the walk could not call read once** (`emit/wide/counted.rs`): `for (int i = 0;
  i < Count; i++)` where `Count` is a `long`, or a field the walk could not see would stay
  as it is, is a loop that reads its end at every turn in the trees. A body of this shape
  can write nothing but its rows, so an end that names nothing the body writes is read
  once for the four-row loop, and the loop as written goes on from where that one left.

**What keeps a loop one row at a time**, each said to the author by the inspector below: a
call that was not folded in (a tangent, an exponential and the rest of musl's but the sine and
the cosine: "Maths in the module" says why), a whole number
divided by what may be 0 or -1, another part's column or another row than the counter's
(`body.X[i + 1]`, `a[i - 1]`; a row looked up by a thing or a slot is not, below), a `long`, a column or an array of
`double`s or of truths, a span, a value carried from one row to the next that is not a
sum, a loop inside it, `break`, `continue`, `throw`.

**Why two names being one memory cannot matter here.** A loop of this shape reads and
writes one part's columns at the counter's row, elements at the counter's index, and
nothing else in memory. Two columns of a part are two buffers of the world's, and two
names for one part ("One part under two names") name the same row of the same buffers.
Two names for one array are the same element in the same row; two arrays are two
allocations of the arena, which never overlap; a list's elements are an array only the
list holds; and an element is never an array's own length, an object's field or a static
field, since the arena lays each out apart. So no row's lanes can read what another row's
wrote, the end a loop read once is its end at every row, and the array a field named
when the loop began is the one it names throughout. None of this is a promise asked of
the author: there is no keyword to get wrong, and where the proof fails (two spans, which
may be one array a row apart) the loop stays one row at a time and the inspector says so.
`tests/fusion_oracle/rows.cs` holds the three classic cases to .NET: an array filled
through a member whose count is a field beside it (of an `int` and of a `long`), two
arrays added into a third and into one of themselves, and a list's own array.

**The widest that every route has.** The lanes are 128 bits: four `float`s or `int`s, two
`double`s (a `double` of four rows is a pair of vectors). WebAssembly has no wider
instruction, and one module for every route is the same-result rule's ground, so AVX2's
eight rows would be a second module for one processor family: not taken.

**How it is held.** `tests/fusion_oracle/lanes.cs` has an entry for each of these, with
awkward numbers in every column (both zeros, infinities, not-a-numbers, subnormals, the
edges of `int`), on sixteen row counts from 0 up so that the rows a four does not cover
are met, and a loop that starts below zero and one that runs past its part's rows. Each
entry's module four rows at a time, one row at a time and with nothing folded must leave
what .NET leaves of the same C# (`RunLanes.cs`), every word of every column and of what is
kept, and stop where .NET throws. Four rows at a time is one of the optimiser's passes
(`wide`, "The optimiser"), so every oracle that runs with each pass left out runs with
loops one row at a time too; the Rust compiler's reading of the same trees agrees
(`rust.rs`); and the machine code for arm64, and for x86-64 under Rosetta, leaves what
node leaves (`harness.rs`).

### Lanes that look up their row (16 Dec 2026)

A loop over one part's rows that finds another part's row for each of its own goes four
rows at a time too (`emit/wide/looked.rs`):

```csharp
for (int i = 0; i < critter.Rows; i++)
{
    int row = transform.Row(critter.Slot(i));      // or transform.Row(critter.Thing(i))
    transform.X[row] += critter.Vx[i] * dt;
}
```

**The lookup.** `int row = ...` at the top of the body whose value reads the world's own
lists (`SlotOfRow`, `RowOfSlot`, `UsesOfSlot`, which nothing a script runs can write) at a
place other than the counter, and is otherwise numbers the same for every row, the counter,
and what it declares itself: the engine's `Row` of a `Slot` or of a `Thing`, folded, or any
such arithmetic of the author's. One lookup a loop. `row` is then a number of four lanes, and
another part's column read or written at `row` is four rows at the four rows found.

The inspector says such a loop is "four rows at a time, looking up `transform`'s rows"
(`--json`: `"looks_up"`).

**A turn.** First the four lookups, in the rows' order, by the one-row code, except that an
index outside its list marks the lane instead of stopping. Then one test: every lane whole,
every row found inside every column the loop reaches at it, and the four lanes independent.
Only then does the turn go on four rows at a time. Otherwise the loop leaves those four rows
and every row after them to the one-row loop, before the turn has written anything, and that
loop does each row whole, in order, and stops on the line and row where .NET throws (rows
before it whole, as under .NET).

**Independent lanes.** Four rows found must be four rows, none twice: two things a part has
once each never share a row, but the test asks nothing of the world being right, so a list
that names one slot twice leaves the turn to the one-row loop. And the part looked into may
be the loop's own under another name ("One part under two names"): before the loop, a column
reached at the loop's rows is compared with each reached at the rows found, by address; where
one is the other, each lane must have found its own row (`row == i + lane`), which the
world's lists always say.

**Reads and writes.** WebAssembly has no gather: four rows of a column at the rows found are
four loads and three lane inserts, and a write is four lane extracts and stores, in the rows'
order. The lists the lookup reads and the columns it reaches have their last byte read once
before the loop, so each such access in a turn is covered ("Checks proved away").

The scoreboard has the two rows (`step_sprites_dotnet`, `step_sprites_fusion`: the sprite
scene's C# at 20,000 critters exported for the desktop on each route, as played, steps 100 to
300): 1.365 M and 0.764 M instructions a step on their first run (16 Dec 2026, b6b03430, three
counts each, spread 3.5% and 1.1%). A key for `perf.step_sprites_fusion_instructions` is
proposed to the maintainers, not written.

**Rows that are the loop's own, moved on** (`emit/wide/aligned.rs`). When the lookup is
the engine's own `Row` of a `Slot` or of a `Thing` of the loop's part (its folded trees are
the generator's, matched whole), the loop first reads, four rows at a time, whether every row
it will do looks up row `i + c`, one `c` for all: each slot inside every list it is read
from, the row it names `i + c` and inside every column reached there, a thing's count of uses
the same in both parts' lists, and `c` 0 where the part is the loop's own under another name.
That is the lookup's own arithmetic, so where it holds each row finds row `i + c` exactly as
the one-row loop does and stops nowhere for it, and the turns read and write the other part's
columns as one load and one store each, with no lookup and no test. Where any row is not so,
the loop is the lookup's, turn by turn. It asks nothing of the host: the lists are read, and
what they say decides. The sprite scene is such a loop (`c` is 1: the floor's transform is
the part's first row). `looked.cs`'s worlds 11 to 15 put the transforms in the critters'
order after 0 to 3 others, three of them with a fault; taking the check away fails the test.

**An arm no row takes.** An `if`'s arm of more than one step is skipped in a turn where its
truth holds for none of the four rows: there every step of the arm leaves each row what it
had, so skipping it is exact. Not an arm with a `return` of a folded method (it says which
rows go on after it). The four clamps of the sprite scene, which rarely fire, are then one
compare and a branch each.

**A whole number divided by a number written** that is not 0 (and for `int` not -1) cannot
stop, and goes four rows at a time, each lane by the one-row instruction.

**How it is held.** `tests/fusion_oracle/looked.cs`: the sprite scene's step, a lookup by a
thing with a column of whole numbers written under an `if`, and the loop's own part looked
up under another name; `RunLooked.cs` (.NET), `looked.mjs` (node) and `looked.c` (machine
code, with and without every covered access held to what was reached) make the same eleven
worlds of each of eleven row counts (0 to 1,001): one consistent, and one each with a thing
missing at lanes 0 to 3 of a turn and at the last row, a slot past the lists, a row past the
part, two critters of one slot, a thing used again since, and two critters each other's own
row. Every column, every stop and every line as .NET leaves them, four rows at a time, one
at a time and with nothing folded (where, unfolded, a stop inside the engine's own `Thing`
names a line of its own: words and stops held, that entry's lines not). Each of the turn's
three rules (leave the turn on a bad lane, four rows none twice, its own row in its own part)
was taken out once and the test failed each time.

**Measured** (16 Dec 2026, the sprite scene `demos/sprites/csharp.toml` at 20,000 critters,
`frost bench --warm 30` of 330 steps less 90, over 240 and the count; release `frost`, Apple
M4 Max, loads 40 to 100; instructions retired, run checksums the same on every route):

| a sprite | instructions |
| --- | ---: |
| .NET, the JIT route `frost` plays | 55.1 (53.1 to 55.5) |
| .NET ahead of time, the desktop export | 65.6 to 67.0 |
| Fusion before | 72.5 to 72.9 |
| Fusion, lookups four rows at a time, every arm worked out | 67.7 |
| Fusion, and an arm no row takes skipped | 51.8 |
| Fusion, and the rows found to be the loop's own moved on, checked once a loop | 37.5 (36.8 to 38.1) |

Of a turn of four (the path where no clamp fires, read from its machine code): the four
lookups 44 instructions, the turn's test 25, the other part's reads 24 and writes 16, the
loop's own part 16, arithmetic 12, the four clamps' tests 29, the loop 4; and outside the loop
about 9 a sprite, the host's copies of the columns in and out of the memory the module runs in.

## Vectors written by hand (10 Dec 2026)

A game writes .NET's own vector types and each operation is one instruction of the
module's 128-bit set: no new API, and the .NET routes run the same C#. Burst has its own
vector library; Fusion takes .NET's, so the code a game ports already compiles.

```csharp
var x = Vector128.Create(body.X.Slice(i));          // four rows of a column, one load
var left = Vector128.LessThan(x, Vector128<float>.Zero);
Vector128.ConditionalSelect(left, Vector128<float>.Zero, x).CopyTo(body.X.Slice(i));
```

**What compiles** (`dotnet/Fusion.Lanes.cs`, the walk; `emit/vector.rs`, the emitter): values
of `Vector128<float>`, `Vector128<int>`, `Vector128<uint>` and `System.Numerics.Vector4`
(which is four floats, `f32x4` in the trees) in locals, parameters, results and fields of a
script's structs; the operators `+ - * /` (of floats; a vector and a number for `*` and `/`),
unary `-` and `~`, `& | ^`, `<< >> >>>` of whole numbers, `==` and `!=` (every lane equal);
`v[n]` and `GetElement`, `WithElement`, `ToScalar` of a written lane; `Vector128.Create` of
one number, of four, and of four elements (`part.Column.Slice(i)`, `column[i..]`, an array,
`array.AsSpan(i)`, a span's `Slice`, `Create(array, i)`), and `CopyTo` the same places;
`Zero`, `One`, `AllBitsSet`, `Count`, `UnitX` to `UnitW`; `Add` to `Divide`, `Negate`,
`Abs`, `Sqrt` and `SquareRoot`, `Floor`, `Ceiling`, `Round` (a tie to the even), `Truncate`,
`Min`, `Max`, `Equals`, `LessThan`, `LessThanOrEqual`, `GreaterThan`,
`GreaterThanOrEqual`, `EqualsAll`, `BitwiseAnd`, `BitwiseOr`, `Xor`, `AndNot`,
`OnesComplement`, `ConditionalSelect`, `ShiftLeft`, `ShiftRightArithmetic`,
`ShiftRightLogical`, `Sum` of whole numbers, `ConvertToSingle`, `ConvertToInt32`,
`ConvertToUInt32`, and `As`, `AsInt32`, `AsUInt32`, `AsVector4`, `AsVector128` between
whole numbers of either sign, or between `Vector4` and `Vector128<float>` (the same
bits). `v += w` and its kin find the place once.

**Why each is the same bits everywhere.** Each lane's operation is the one-lane
instruction's, which every processor and a browser compute alike; they are the
instructions the loops four rows at a time already use (`wide/shape.rs` gives both their
codes), and machine code gets them as NEON or SSE through simde's header, held to the bit
by the oracle. A comparison gives every bit of a lane set where it holds, as .NET's does.
`Min` and `Max` are .NET's since .NET 9: a not-a-number if either is one, -0 below 0, which
is the instruction's. A float made a whole number goes towards zero, stops at the nearest
end and makes 0 of a not-a-number, as .NET's own since .NET 9. A load or a store of four
elements stops the step unless all four are there (the index not below zero and four from
it not past the length, worked out in 64 bits), where .NET throws; the buffer is the one
checked buffer as ever.

**What is refused, by name** (`CW100` at the line, with the reason): `Dot`, `Length`,
`LengthSquared`, `Distance`, `Normalize` and `Sum` of floats (.NET adds the lanes in
another order on each processor, so its own routes would differ), `Lerp`,
`FusedMultiplyAdd` and `MultiplyAddEstimate` (rounded once on some processors and twice on
others), a lane that is not a written number (`GetElement(i)`), whole numbers divided, a
vector in a static field or in what a script keeps (the world keeps those as numbers), and
floats seen as whole numbers or made from them bit for bit (`AsInt32` of floats), floats
mixed with bits where a not-a-number's own bits could decide a lane (`&` and `|` need a
mask on one side, `AndNot` and `ConditionalSelect` a mask where they choose, `^` and `~`
masks only; a mask is what a compare gives, or masks put together, or a local only ever
given one: "One not-a-number", `emit/held.rs`), and anything else of `Vector128` not
above.

**Not yet:** `Vector2` and `Vector3` (twelve bytes, not a whole vector: a column of them
would be laid out apart), `Vector128<double>`, `<long>` and the narrow lanes, writing a
`Vector4`'s field (`v.X = 1`), a list's elements as a span, `Vector64` and `Vector256`
(WebAssembly has no wider vector, "Four rows at a time").
Neither game ported so far writes these types: the kart racer's maths is the kit's own
`Vector3` and `Quaternion`, and the open world's has none.

**How it is held.** `tests/fusion_oracle/simd.cs` has an entry for each group (floats,
whole numbers, masks and picks, `Vector4` with a vector in a struct and handed to a method,
loads and stores of columns that stop at the end), on the oracle's awkward numbers and
sixteen row counts; its module, folded and not, must leave what .NET leaves of the same C#
(`RunSimd.cs`), every word, and stop where .NET throws; and as one of the fixtures its
machine code for arm64 and x86-64 must leave what node leaves (`harness.rs`).
`simdheap.cs` holds arrays and spans of the step's arena the same way, call by call, with
the lines where .NET throws. `refuse/vector-dot.cs` and `refuse/vector-bits.cs` hold two
refusals. The inspector says a loop written so is "written by hand with vectors,
four rows at a time". The benchmark set has `vectors.cs`: `bounds.cs` written by hand, whose
ceiling is the same C.

### Sums in four lanes, written by hand (10 Dec 2026)

A float sum added in another order than the rows' is faster (four lanes at once) and gives
another last bit. The order must then be the same on every route, and it must be asked
for: a plain `total += x` keeps the rows' order and is never changed. With vectors written
by hand, the code itself says the order, and every route runs it:

```csharp
var sum = Vector128<float>.Zero;                        // lane k takes rows 4t + k
int i = 0;
for (; i + 4 <= body.Rows; i += 4) sum += Vector128.Create(body.X.Slice(i)) * dt;
float total = (sum[0] + sum[1]) + (sum[2] + sum[3]);    // as written, everywhere
for (int j = i; j < body.Rows; j++) total += body.X[j] * dt;
```

.NET's `+` and `*` of two `Vector128<float>` are each lane's own IEEE operation on arm64,
x86-64 and in its software fallback, and Fusion writes each as one instruction; nothing is
fused into a multiply-add. `Vector128.Sum` and `Dot` of floats stay refused: .NET adds
those lanes in its own order on each processor. `benches/fusion/sums.cs` is this sum over
the benchmark's rows, against a C ceiling with the same four sums in the same order: 0.018
ms a step against the ceiling's 0.019 (0.93x; ROUGH, load 28 to 50). A type
of the engine's (`Lanes4`, an `Add` of one row that the four-rows pass would make four
lanes) is designed on the issue and not built: it would be a second way to write this.

### Telling the C stage the columns do not overlap: measured, not taken (10 Dec 2026)

Sixteen rows a turn made loops that read rows slower (`arrays` 0.027 to 0.036 ms), and the
reason guessed was that clang reloads each vector after the stores before it, not knowing
that two columns never overlap ("Four rows at a time", why two names cannot matter). Rather
than a `restrict` in the C (which wasm2c's one memory has no place for), the emitter was
made to read all sixteen rows of every column and array first, before the turn's first
store: exactly what `restrict` would let clang do, and valid by the same proof. Alternating
A/B against main, medians of 9 (load 56 to 74, ROUGH): integrate, bounds, branchy, nested
and fill unchanged; `arrays` 0.028 to 0.037, slower again; the `sim` fixture's module 477 to
722 bytes. The reloads were not the cost, so `restrict` would buy nothing; a loop that reads
rows stays four rows a turn, and the change was dropped.
## Threads

A desktop's or a phone's export runs a four-row loop's rows on several threads, and the
results are the same bits on one thread as on eight (the maintainers' decision, 10 Dec 2026). A page
runs them on its one thread.

**Which loops.** Those the four-rows pass already proves row by row (above): each row
reads and writes only its own row of the part's columns and its own element of arrays
found before the loop, calls nothing, makes nothing and cannot stop. Of those, a loop that
adds up a float is not cut (its sum is kept in the rows' order, which is its result), nor
one that marks a list changed (every row writes the same word), nor one inside another
loop (it would hand its rows over at every turn of the loop around it: the benchmark's
`nested`, 768 turns of a loop of 768 rows, took 18% longer so on one thread). A
whole-number sum is cut:
each chunk adds its rows into four lanes of its own, then into its worker's place (the
door runs at most eight at once, and says which runs a chunk, so no two add to one place
at once), and after the chunks the loop adds the eight places into the sum. Whole numbers
wrap, so any grouping and any order of the same additions is the same number.

**Fixed chunks.** Such a loop's rows are cut into chunks of 4,096 (`passes::CHUNK_ROWS`,
written in the module; the last one shorter), chunk `k` being the rows from `first + 4096k`.
Which thread does which chunk is free: each does the same work on the same numbers in the
same order on any thread, so 1, 2, 4 and 8 threads run the same instructions on the same
numbers. The same bits by construction, not by luck.

**How it runs** (`emit/wide/chunks.rs`). The emitter writes the loop's turns a second
time, as a function of their own, `chunk(k)`, which has the loop's function's locals one
place further on (its first is `k`). In the loop's place: one read of where every chunk
ends, as before every four-row loop (`reach`); the locals the chunk reads before it writes
them, into the module's own memory at byte 64 (the engine's call buffers, which nothing
uses while such a loop runs); then a call of the import `env.chunks(which, count)`. The
door has each chunk run through the module's `frost_chunk(which, k, worker)`: on a page and in the
oracle's node, in order on the one thread; in the native door, by the host's `chunks`
(ABI 5), which runs them on the program's pool of workers (`frost_platform::workers`, the
pool the 2D physics steps on, not a second one) and the calling thread, and returns when
all have run. A module with no such loop brings in nothing and is byte for byte what it
was.

**The checked buffer and the stop.** Every access of a chunk is to the one checked
buffer. A chunk reads where its own rows end before them, so the function proves its own
accesses inside the memory (`csharp/covered.rs`), and that read cannot fail: the loop's
read before it, on the calling thread, has already stopped the step on the loop's line if
any row would be outside, before any chunk ran. A trap in a chunk all the same (none can
happen) is kept by `door.c`, which gives each chunk its own `setjmp`, and once every chunk
has run it is the calling thread's: the step stops as it would on one thread.

**No data race.** Chunks write disjoint rows and read only their own; the locals handed
to them are written before the first is handed over (the pool's lock orders that write
before every read) and only read after; the module's instance is only read (a chunk calls
nothing, so it touches no global, and allocates nothing, so the memory does not grow); and
each thread's trap state is its own (and the module's count of nested calls, a global,
is not touched: a chunk calls nothing).

**Only machine code.** A page has one thread, so its module is the one with no chunks,
byte for byte: only machine code's module (the route flag, `Passes::machine`, which a
desktop's or a phone's export asks for) has its loops cut (the maintainers' decision,
10 Dec 2026). A test holds a page's module to bringing in no `env.chunks`.

**How many threads.** At most the machine's cores, and 8 (`frost_script::script_threads`
says another number). A loop takes as many as its rows fill: one more for each 32 chunks
(`PER_THREAD` in `fusion_native.rs`, as the physics' steps share theirs), so a loop of
fewer than 64 chunks (262,144 rows) runs on the calling thread alone and the pool is not
woken for it. The first loop of a step handed over wakes the pool once
(`frost_platform::workers::awake`), held until the step's call returns: the step's other
loops find the workers looking for work, not parked. Waking a parked worker costs tens of
microseconds (measured on 10 Dec, load 12 to 15: a median of 15 us for one worker, 24 for
three, 47 for seven, with a p90 of up to 2 ms after 2 ms parked), more than a loop of
fewer rows takes on one thread. Measured through the door on a quiet machine on 10 Dec
(load 6 to 12), 1 thread against 8 with a wake for every loop, ms a step: at 100,000 rows
integrate .017/.035, bounds .032/.037, branchy .052/.032; at 400,000 rows (the most the
benchmark's setup makes in one step) integrate .072/.068, bounds .136/.088, branchy
.210/.122. Threads pay only for loops of hundreds of thousands of rows, or of much work
a row; a typical game's loops are below the line and cost nothing. A line weighed by the
work of a row (counted at compile time) would let branchy's loop gain at 100,000 rows
too: not built.

The inspector says such a loop is "four rows at a time, on threads in chunks of 4,096
rows" (`--json`: `"on_threads": true`).

**Held by.** The oracle's machine code against node, for every fixture, with chunks of 16
rows so its row counts (0 to 4,099) cross many of them, on 1, 2, 4 and 8 threads, with
every check and every mark held; the door's test of a step at 0, 1, 4,095, 4,096, 4,097,
12,293 and 100,003 rows on 1, 2, 4 and 8 threads, to the bit.

## One loop at each stage

18 Dec 2026, `benches/fusion/integrate.cs` as `scripts/fusion-bench` exported it for an Apple
M4 Max. The inspector does not show these stages yet; they were read from the build by hand:
the module with `wasm2wat`, the machine code with `otool -tv` on the library the player loads.
The numbers in the instructions are written here without the sign `otool` puts before them.

The C#:

```csharp
// A column loop: every row moved by its own speed.
using Coldwave;
[FusionCompile]
public static class Integrate
{
    public static void Step(float dt, BodyColumns body)
    {
        for (int i = 0; i < body.Rows; i++)
        {
            body.X[i] += body.Vx[i] * dt;
            body.Y[i] += body.Vy[i] * dt;
        }
    }
}
```

The module's loop for four rows a turn, as WebAssembly text (the X column; Y follows it the
same way, then the counter goes up by four):

```wat
loop  ;; label = @2
  local.get 2
  local.get 3
  i32.ge_s
  br_if 1 (;@1;)
  local.get 4
  local.get 2
  i32.const 2
  i32.shl
  i32.add
  local.get 4
  local.get 2
  i32.const 2
  i32.shl
  i32.add
  v128.load align=1
  local.get 5
  local.get 2
  i32.const 2
  i32.shl
  i32.add
  v128.load align=1
  local.get 6
  f32x4.mul
  f32x4.add
  v128.store align=1
  ;; the same eleven lines for Y and Vy
  local.get 2
  i32.const 4
  i32.add
  local.set 2
  br 0
end
```

The same loop as arm64 machine code, sixteen instructions a turn of four rows, both columns:

```asm
ubfiz    x15, x9, 2, 32
ldr      q2, [x11, x15]
ldr      q3, [x14, x15]
fmul.4s  v3, v0, v3
fadd.4s  v2, v2, v3
str      q2, [x8, w13, uxtw]
ldr      q2, [x16, x15]
ldr      q3, [x17, x15]
fmul.4s  v3, v1, v3
fadd.4s  v2, v2, v3
str      q2, [x8, w12, uxtw]
add      w9, w9, 0x4
add      w12, w12, 0x10
add      w13, w13, 0x10
cmp      w9, w10
b.lt     0xb60
```

`f32x4.mul` and `f32x4.add` are `fmul.4s` and `fadd.4s`: one multiply and one add for four rows,
kept apart (no fused multiply-add), which is why the four rows are the bits one row gives.

## The inspector

`frost fusion inspect GAME.toml` says what Fusion made of a game's C# (`--json` for a
tool; `crates/frost_cli/src/fusion.rs`), as an export compiles it (every script of a game it
compiles whole, marked or not; else the scripts marked `[FusionCompile]`): the scripts it compiles, the module's size, and
a line for each loop over a part's rows or over an array:

```text
$ frost fusion inspect benches/fusion/game.toml
Fusion compiles integrate.cs, bounds.cs, branchy.cs, nested.cs, table.cs, text.cs, maths.cs, fill.cs, arrays.cs, vectors.cs, sums.cs: a module of 49,404 bytes; 13 of 18 loops over rows go four rows at a time.
  arrays.cs:14    arrays_step     four rows at a time
  branchy.cs:10   branchy_step    four rows at a time, on threads in chunks of 4,096 rows
  fill.cs:14      fill_step       four rows at a time
  maths.cs:11     swung_step      four rows at a time
  nested.cs:10    nested_step     one row at a time: a loop inside it
  nested.cs:14    nested_step     four rows at a time
  sums.cs:14      sums_step       written by hand with vectors, four rows at a time
  text.cs:14      lines_step      one row at a time: it calls a method that gives back or changes more than a number of the row
  ...
```

The reason is the first thing in the loop's way, in the author's terms (`emit/wide/
names.rs`): the name of what is carried between rows, the method that stayed a call, the
column that is another part's. A method folded into another is said under the one it is
folded into, at its own line. Only the loops of a script's own file are said: one in a library of the game's or of the
engine's that was folded in has another file's lines. The output is the same for the same
game, so two runs diff clean, and `benches/fusion/inspect.txt` is held by a test
(`crates/frost_cli/tests/fusion_native.rs`). There is no switch for fast maths, by rule; the JSON says `"fast_math": false`.

`--functions` says each method Fusion compiled as the module and this computer's machine
code have it (`crates/frost_cli/src/fusion/functions.rs`): its function's index and the
first and last of its lines (the emitter's), its body's bytes (read from the module's own
code section), its WebAssembly as text (printed from the module's bytes by `wasmprinter`, so it
cannot differ from the module; an access Fusion proved inside the memory reads `align=1`), and
its machine code as an export makes it: the module
through `wasm2c` and the C compiler, then `otool -tV`, or `objdump -d` where there is no otool. A method the
C compiler took into its caller has no code of its own: it says so, and which functions call
it. `exports` has each way in's machine code, and `took_ms` what reaching the module and the
machine code took here. With `--json` the editor's Fusion panel reads it; without, one line
a method.

### Asked by an agent: `fusion.inspect` (17 Dec 2026)

The protocol's `fusion.inspect {script?, method?}` (MCP `fusion_inspect`; `tools.more
{group: "fusion"}` lists it) is the inspector's answer for an agent, with no editor running
and no game stepped (`crates/frost_remote/src/inspect.rs`; `frost fusion inspect` reads the
same, `Session::fusion_inspected`). For each loop: `rows_at_a_time`, `why` in the words above,
and `next`, the change that takes the reason out of the way. Every reason the emitter gives is
one of `fusion::Why` (`crates/frost_script/src/fusion/why.rs`), each with its words and its
change in one row; the emitter can say a reason no other way, and a test reads each back from
its words. For each call of the engine a script's method makes: its line (the statement it is
written in), `call` as the script writes it, `how` the module asks it (`key`, a `World.Get`
read by its site's key; `number`, `truth`, `text`, a `World.Set` the module writes down;
`written` or `made`, by its names; `maths`), as the emitter wrote it (`fusion::Call`, which
changes no byte of the module), and `instructions` with `measured_on`, from the one table of
what a call costs (`inspect.rs`'s `COSTS`, printed on the `optimize` reference page,
`docs/reference/optimize.md`, which the reference check holds to it); every call not in it
says `"measured_on": "not measured"`. The tables above are the measurements it was taken
from, each with its before and after.

The loop an agent runs, on `fixtures/csharp/churn` as it is:

```text
> {"method":"fusion.inspect","params":{"script":"churn.cs","method":"Step"}}
< loops: {"line":157,"method":"yard_step","rows_at_a_time":4,"why":"four rows at a time, on threads in chunks of 4,096 rows","next":null}
<        {"line":162,"method":"yard_step","rows_at_a_time":1,"why":"one row at a time: it reads a length that may change",
<         "next":"Read the length into a local before the loop and use the local in the body."}
```

Line 162 writes `drift.Load[i] = (log.Count + names.Count * 3 + i) & 31;` in the loop. Taking
the hint, `int counted = log.Count + names.Count * 3;` before it and `(counted + i) & 31` in it,
the same ask (`frost serve` takes the saved file in first) answers:

```text
<        {"line":163,"method":"yard_step","rows_at_a_time":4,"why":"four rows at a time, looking up `transform`'s rows","next":null}
```

and the game plays its 1,200 recorded steps to the same run checksum, `432c7c18f44ea7a1`.
`crates/frost_cli/tests/fusion_native/inspector.rs` holds the same loop on a game of its own
(a `Tuning.Get` in a loop, `next` taken, the loop four rows at a time, the call at its new
line), a script Fusion does not compile (`E0413`) and a game in Luau (empty lists).

Not built yet: the list of every method with its verdict (the walk's `--auto`
has it, `tests/fusion_oracle/Walk.cs`), Fusion's trees before and after the optimiser,
what the optimiser proved at each place (the checks proved away or kept, the calls folded
or kept), a line table from each instruction to its line, the cost of each call measured
per call rather than from the tables above, and a library's own loops and calls (only a
script's own file is said).

## What we learned from Burst

Ideas from a public talk about Unity's Burst compiler (GDC, "C# to Machine Code"); no
code or text of Unity's is in this project, and none was read (DISCIPLINE, section 9).

- **Aliasing decides speed, and a promise is the wrong tool.** In C a loop that stores
  through one pointer and reads through another is only made wide when the author swears
  they do not overlap, a promise nothing checks and every caller must keep. A compiler
  for game code should derive it. Fusion's answer is by construction: a loop four rows at
  a time touches one part's columns at one row ("Four rows at a time"), a `for` whose
  bound is a field the body cannot write reads the bound once whatever the bound's type,
  an array's elements are never its length or an object's field (the arena lays them
  apart), and where a fact cannot be proved the loop stays one row at a time and the
  inspector says what was in the way. No attribute, no keyword.
- **The C compiler's guesses must not decide our speed.** Fusion's C comes from wasm2c:
  every load and store is of one memory, so the C compiler can prove nothing about what
  overlaps and makes no loop wide by itself. That is why the four-row code is written by
  Fusion, from its own proofs, and not hoped for from `-O2`.
- **A subset that costs nothing.** Burst takes a subset of C# with no classes, no
  collector and no exceptions. Fusion takes more (classes, a collector between steps,
  `try`), so the columns-and-structs path has to be as fast as if it took only that: a
  loop over columns allocates nothing, checks nothing a row, and is four rows at a time.
- **An inspector.** Performance an author can read, not guess: for each loop, wide or the
  reason ("The inspector"). Burst's has a fast-maths switch; ours has none, and says so.
- **Memory layout apart from how the code is written.** Columns already are that for a
  game's parts. A game's own arrays of structs are laid out as written; turning them into
  columns where the program cannot tell is not built and not measured.
- **The same answer on every machine** is where Fusion asks more than Burst: every
  four-row loop is held bit for bit to .NET, on arm64, x86-64 and WebAssembly.

## How to debug

- **A script stopped.** The error names the C# file and line, as under .NET:
  `main.cs: line 7: invalid column index`. Fusion writes the line down before each
  operation that can stop, so no map from C to C# is needed.
- **Read what your C# became.** The export's line ends with the folder: `game.c` there is
  the C that was compiled. Every exported function is `w2c_game_NAME`, and each C#
  method is one function. `wasm-objdump -d game.wasm` (WABT) shows the module.
- **Keep a step and play it again.** `FROST_FUSION_TAPE=tape.bin frost run --headless
  build/game/game.toml` appends every call to the file: the memory before, and after.
  `crates/frost_script/tests/fusion_oracle/replay.c` plays a tape through a library and
  says which call first leaves other bytes (`FROST_FUSION_C=DIR` on the export keeps the C
  in DIR, not in the cache any export on the machine writes). Build the kept C with `-O0 -g` and the same
  defines, replay the tape under a debugger, and a step that went wrong is stopped in
  outside the player. The same tape through a library built for another processor is how
  x86_64 is held to arm64.
- **Is it the collector?** A `frost` built with its checks on (a checkout's, a test's; a
  released one reads nothing) takes `FROST_FUSION_COLLECT` when it makes a module: `every`
  for one that collects its persistent heap before every step, `never` for one with no
  collector ("The collector"). A game that goes another way under `every` has found a
  fault of the collector's. The tests' page door (`crates/frost_remote/tests/fusion/node.mjs`)
  writes how much of the heap is used after each step, and how long the step took, into
  the file `FROST_FUSION_HEAP_LOG` names.
- **Is it Fusion or .NET?** `frost run` of the export says which, a line a script;
  `frost export ...` without the switch (or with `FROST_FUSION_NATIVE=0`) gives the .NET
  export of the same game to compare, and the two must come to the same checksum.

## What was measured

### Against C and .NET, in instructions and in time (23 Dec 2026)

Fusion here is commit 7066c6611: the dictionary, the sine and cosine and the loops written
with vectors of the parts dated 23 Dec below; `nested`, `integrate`, `bounds` and `table`
changed again after it, in the parts that name them. 100,000 rows, one thread, arm64: an Apple
M4 Max, macOS 27.2.1, .NET 11.0.100, Apple clang 21.0.0. `scripts/fusion-bench` measures each
of these sides (the step alone, the C, .NET ahead of time); benches/fusion/README.md is its
method.

**In time Fusion is ahead of plain C on five of the eleven (`branchy`, `table`, `maths`, `fill`,
`sums`), level on two (`nested`, `vectors`) and behind on four (`integrate`, `bounds`, `text`,
`arrays`).** Instructions and time do not agree on every row, and time is what a game has.

A step alone, on both sides:

| kernel | Fusion, µs | C, µs | Fusion / C | Fusion, instructions | C, instructions | Fusion / C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 18.3 | 17.0 | 1.08 | 279,819 | 250,159 | 1.12 |
| bounds | 30.2 | 28.1 | 1.07 | 679,820 | 675,224 | 1.01 |
| branchy | 54.0 | 57.3 | 0.94 | 1,012,767 | 2,000,153 | 0.51 |
| nested | 66.3 | 65.7 | 1.01 | 1,494,760 | 1,270,449 | 1.18 |
| table | 58.5 | 74.0 | 0.79 | 1,212,005 | 1,511,530 | 0.80 |
| text | 1.4 | 1.2 | 1.13 | 30,232 | 24,086 | 1.26 |
| maths | 63.9 | 69.2 | 0.92 | 1,105,372 | 1,786,913 | 0.62 |
| fill | 16.7 | 21.6 | 0.77 | 137,241 | 131,384 | 1.04 |
| arrays | 22.6 | 18.5 | 1.23 | 185,145 | 153,893 | 1.20 |
| vectors | 28.3 | 27.9 | 1.01 | 650,202 | 675,198 | 0.96 |
| sums | 15.5 | 18.8 | 0.82 | 87,715 | 231,459 | 0.38 |

What belongs beside any of these numbers:

- **The C** is `clang -O3` with no fast maths and no fused multiply-add: Fusion's bits are
  .NET's, and it takes neither. The C checks no bound; Fusion stops where .NET does.
- **Answers.** Fusion's are held to .NET's world and to its tape, byte for byte.
- **How the time was taken.** The median step, then the median of five rounds with the sides
  in turn, between 22:20 and 22:23. The machine was not empty: a load of 10 to 11 in the
  first three rounds, up to 30 in the last two. Fusion's rounds lie 3 to 6 % apart, 12 % on
  `fill`, so a ratio within some 5 % of 1.00 is neither ahead nor behind. `text` takes 1.4 µs,
  and its ratio is rough.
- **The clock was corrected, in our favour.** Until this day Fusion's replay
  (`tests/fusion_oracle/replay.c`) used a clock of whole microseconds, read the count of
  instructions inside the timed part, some 1 µs a step, and copied the step's whole memory
  before each play, which pushed the step's rows out of the cache. The C was never timed so.
  Both now read the count outside the clock, and between two plays only what the step
  changed is put back, outside the clock too. Times of Fusion's step alone in the older parts
  below carry the old cost; their instructions do not. What was put back still cost
  `integrate` about 1 µs in this table, found later the same day ("Two vectors read before
  either is written"): step after step, as the C is timed, it is level with C.
- **The steps are not the same ones.** Fusion's are the twelve of its tape, C's those after the
  thirtieth of four hundred. The same step inside the running game takes the same time within
  3 % on every row but `text`.
- Eleven small loops that we chose, on one machine and one processor.

Against .NET compiled ahead of time the step alone cannot be had, so both run in the engine
and both numbers hold the engine's own work for a script (the lending and the marks of what
was written). **They cannot be put beside the C's.** Instructions are the medians of three
rounds of `frost bench`, a long run less a short one, less the same game with no C#; time is
the script's span, the median of five rounds:

| kernel | Fusion, instructions | .NET, instructions | Fusion / .NET | Fusion, µs | .NET, µs | Fusion / .NET |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 680,293 | 4,284,848 | 0.16 | 44.3 | 209.0 | 0.21 |
| bounds | 1,373,525 | 7,435,305 | 0.18 | 73.1 | 383.3 | 0.19 |
| branchy | 1,261,880 | 3,730,685 | 0.34 | 72.1 | 180.2 | 0.40 |
| nested | 1,592,671 | 7,635,597 | 0.21 | 77.8 | 405.3 | 0.19 |
| table | 1,308,665 | 5,014,873 | 0.26 | 68.4 | 260.2 | 0.26 |
| text | 132,940 | 587,848 | 0.23 | 11.4 | 70.2 | 0.16 |
| maths | 1,203,105 | 5,125,538 | 0.23 | 73.7 | 347.3 | 0.21 |
| fill | 565,894 | 6,596,023 | 0.09 | 34.3 | 327.5 | 0.10 |
| arrays | 842,076 | 4,056,941 | 0.21 | 42.9 | 251.1 | 0.17 |
| vectors | 1,336,295 | 2,635,765 | 0.51 | 69.7 | 139.8 | 0.50 |
| sums | 212,856 | 1,070,100 | 0.20 | 25.4 | 83.3 | 0.31 |

(In five of the rows, `bounds`, `branchy`, `fill`, `vectors` and `sums`, one or two of the five
rounds took two or three times as long: read "a tenth to a half of .NET's time" and no single ratio.) Every
kernel ends on the same world on both routes.

A whole game, Vigil over steps 300 to 3,700 of its recording: 189,978 instructions a step
against .NET's 210,280 (0.90), and 7.1 µs against 7.8 (0.91), the same world. Most of such a
step is the engine's; the script's own part is 4.0 µs against 6.2 (0.65).

### Against C and Burst (21 Dec 2026)

The eleven kernels were measured against Unity's Burst as well as against C, each written
once more as a Burst job, by `benches/fusion/burst` (its README is the method and the
clean-room rule: our own C# against the public API, nothing of Unity's read). The base is
the release, 0.5.1. Instructions retired a step, the step alone, 200 plays of the twelve
steps, medians of three interleaved rounds at a load of 34; Burst's are its Default
(Unity 6000.7.0f1, Burst 2.0.0, safety checks off), **measured on 0.5.1's day and not
since**:

| kernel | C, clang -O3 | Fusion, 0.5.1 | Fusion / C | Burst, on 0.5.1's day | Burst / C |
| --- | ---: | ---: | ---: | ---: | ---: |
| integrate | 250,182 | 354,339 | 1.42 | 299,790 | 1.20 |
| bounds | 675,250 | 754,367 | 1.12 | 749,787 | 1.11 |
| branchy | 2,000,183 | 1,037,581 | 0.52 | 2,299,020 | 1.15 |
| nested | 1,270,426 | 1,788,828 | 1.41 | 1,490,206 | 1.17 |
| table | 1,511,504 | 3,027,448 | 2.00 | 1,286,902 | 0.85 |
| text | 24,115 | 30,963 | 1.28 | 30,879 | 1.28 |
| maths | 1,787,013 | 2,435,270 | 1.36 | 2,239,784 | 1.25 |
| fill | 131,327 | 170,009 | 1.29 | 262,119 | 2.00 |
| arrays | 153,854 | 196,374 | 1.28 | 462,745 | 3.01 |
| vectors | 675,138 | 775,165 | 1.15 | 649,780 | 0.96 |
| sums | 231,459 | 250,194 | 1.08 | 149,765 | 0.65 |

What follows is what was done about it, a change a part.

#### The dictionary: 2.00 to 1.27 times C

`table` was the furthest behind: some 50 instructions for a lookup where the C has 25. Read
from its machine code, none of it was hashing or probing twice. It was what the step did
not know: the dictionary's arrays and their length were fields of a struct in locals,
which no proof looks into, and the loop that fills the table is the loop that makes it
larger, so whatever was known of the arrays was let go of at its top. So every bucket and
every entry read its array's length from memory, compared, and was checked again by the C.
Four things, each small:

- **A dictionary that never leaves its method is plain locals** (`fusion/scalars.rs`): a
  field of an object that does not escape was a field of a struct local; it is a local of
  its own, `d.buckets`, so everything `emit/sure.rs` knows of a local it knows of it.
- **Sized arrays** (`emit/sized.rs`). Over a whole method: an array's local is *sized by*
  a local `n` when every statement that names or writes the array gives it `new T[n]`
  (that `n`) or none, and every statement that names or writes `n` is followed at once,
  in the same block, by statements that give each such array `new T[n]` or none again,
  and by nothing else until they have. Neither is a parameter, a loop's counter or a
  `foreach`'s element, and the method has no `try`. A local is written by statements
  alone (no `ref` is to a local), so wherever a statement begins such an array is none or
  exactly `n` long, and in machine code's module its last byte was read by a checked read
  when it was made. Those two facts are then known from the method's first line and never
  let go of, through any loop; whether the array is none is still asked where it is used.
  `FusedDictionary` keeps its slots' count in a field `size`, written only right before
  both arrays are made again, so its `buckets` and `entries` are sized by it.
- **What a walk's own test says.** In the body of `while ((uint)at < (uint)slots.Length)`
  the index is below the length: the dictionary's chain now ends as .NET's does, at an
  index that is no slot, so the loop's test is the index's compare and there is no second.
  A local named with `x % n` is below `n`; a local named with another array's local is
  known as that one is; `a.Length` of an array known to be `n` long is `n`, not a read;
  and a `ref` to an element inside an array read whole is covered for all it refers to.
- **The library** (`dotnet/lib/FusedDictionary.cs`): `Find`, `Insert` and `Resize` take the
  arrays into locals once and work out a bucket from the local's length.

The order of the entries, the free list, what is kept from step to step (`kept.rs`: the
count, the free list and the slots, not `size`) and every stop are as they were, and the
oracle's trees were made again by the walk. No check is dropped: an index is still
compared (with the local, once), and an access the C no longer checks lies inside an array
whose end a checked read reached.

| instructions a step | C | Fusion before | Fusion after | after / C |
| --- | ---: | ---: | ---: | ---: |
| table | 1,511,528 | 3,027,448 | 1,923,694 | 1.27 |

(One round of 200 plays at a load of 70; a count does not move with the load.) What is
left over the C, which is the same table (a prime count of slots, a division for the
bucket): the tests for a table not made yet and for a remainder by zero at each lookup,
the entry's stored hash compared before its key where the C compares the key alone, and
the arrays made larger through the arena's checked allocation.

#### The loop's shape: counted down, one pointer a column

A four-row loop cost ten instructions a vector in `sums` where six do it, and fourteen in
`integrate` where twelve do. Read from the machine code, the four over were the loop
itself: each turn built every address again from a 32-bit counter (`ubfiz`), added to the
counter and compared it. An earlier try (15 Dec, below: "measured with one counter and
with each sum known not to wrap, 10 instructions a vector either way") gave the C compiler
one 32-bit counter and stopped there. What it needs is a counter it can see does not wrap, and WebAssembly's
32-bit one, as wasm2c writes it, is unsigned and may: tried by hand on the kept C, a
count-down alone, an unsigned test and a test against a known limit each left the ten;
an index that is a 64-bit number in the C gave the six. So, in machine code's module
(`emit/wide/down.rs`):

- **The turns are counted once and counted down.** Before the loop, in 64 bits where
  nothing wraps: `(last - i)` rounded up to whole turns, exactly as many as `i < last`
  would have passed, since the body writes neither. A turn takes one off and goes round
  while any is left.
- **The counter has a twin in 64 bits**, as much as the counter when the loop starts and
  going up with it, and a row's address is the column's address plus four times the twin,
  summed in 64 bits by the module itself. `csharp/scaled.rs` hands the C compiler that sum
  as the address of a covered access.
- **A loop written by hand with vectors** (`for (; i + 4 <= rows; i += 4)`) keeps its own
  test and is counted down inside it: when the test passes, the turns it will go on
  passing are counted (`(rows - k - i) / s + 1`, in 64 bits), an inner loop does them,
  and the test as written is asked again and fails. One turn where the count is not
  above zero, so it is the loop as written for every `i` and `rows` there are.

**The bound is still checked, once, before the loop, and it is what proves the sum.**
Nothing about a check changed: `reach` reads, with wasm2c's own check, the last byte the
loop touches from each address it goes up from, the address plus four bytes for every row
below `last`, summed in 64 bits, and stops the step if that is past the memory or past an
address at all. The memory is one stretch shorter than 4 GiB. The twin is a row from the
loop's first, which is zero or more, to below `last`. So the column's address plus four
times the twin is below the end that read reached: the 64-bit sum has no high half, it is
the very address the 32-bit sum was, and it lies inside the memory. The oracle's C keeps
every check and also holds each such sum to having no high half; it ran every fixture.
The same operations run on the same numbers in the same order: no sum is split, no
multiply and add fused, and the outputs are the tapes' bits.

Proving that showed a hole in the loop written by hand, closed here: its proof took any
step and any start not below zero, and `i += 2147483647` makes the test's sum wrap below
zero, pass, and read a row far outside the memory with no check. A step is now at most 64
rows and the start a written number up to 2^30; with `rows` under 2^30 (the read before
the loop found four bytes a row) nothing in the test can wrap (`sure.rs`, `strided`).

| instructions a step | C | Fusion, 0.5.1 | after the dictionary | after the loop's shape | / C |
| --- | ---: | ---: | ---: | ---: | ---: |
| integrate | 250,222 | 354,339 | 354,339 | 304,543 | 1.22 |
| bounds | 675,173 | 754,367 | 754,367 | 704,605 | 1.04 |
| branchy | 2,000,236 | 1,037,581 | 1,037,581 | 1,012,769 | 0.51 |
| nested | 1,270,502 | 1,788,828 | 1,788,828 | 1,640,669 | 1.29 |
| table | 1,511,527 | 3,027,448 | 1,923,694 | 1,923,883 | 1.27 |
| text | 24,101 | 30,963 | 30,963 | 30,990 | 1.29 |
| maths | 1,787,015 | 2,435,270 | 2,435,270 | 2,435,333 | 1.36 |
| fill | 131,327 | 170,009 | 170,009 | 137,185 | 1.04 |
| arrays | 153,904 | 196,374 | 196,374 | 185,122 | 1.20 |
| vectors | 675,141 | 775,165 | 775,165 | 675,320 | 1.00 |
| sums | 231,392 | 250,194 | 250,194 | 150,233 | 0.65 |

(One round of 200 plays, all eleven, at a load of 13 to 25. "After the dictionary" was
measured for `table` alone; the others' code did not change in it.) `sums` is at Burst's
count of 0.5.1's day (149,765) and `integrate` within 2% of it (299,790); `fill`,
`vectors` and `bounds` are at the C. The page's module is byte for byte what it was: a
browser's engine checks every access itself and makes its own loop.

#### Two vectors a turn

`nested` counts into a whole number, eight rows a turn in Burst's code (the study's
listing of our kernel) and four in ours. A turn that only holds values, adds whole numbers up and writes its own
rows now does two vectors (`turning` in `emit/wide/write.rs`): the second vector's steps
after the first's, each as a turn of its own would have done them. So every operation is
done on the same numbers in the same order, and only the counting between the two is
gone; a whole-number sum is still one sum, added to twice. **A turn that adds floats up
is never one of these** (its rows are added one after the other into one sum, and stay
so), nor one that looks rows up, has an `if`'s arm or calls a routine. A loop that only
writes keeps its sixteen rows a turn. Machine code's module alone.

| instructions a step | C | Fusion, 0.5.1 | after the loop's shape | two vectors a turn | / C | Burst, 0.5.1's day / C |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 250,196 | 354,339 | 304,543 | 279,843 | 1.12 | 1.20 |
| bounds | 675,172 | 754,367 | 704,605 | 679,925 | 1.01 | 1.11 |
| branchy | 2,000,189 | 1,037,581 | 1,012,769 | 1,012,785 | 0.51 | 1.15 |
| nested | 1,270,441 | 1,788,828 | 1,640,669 | 1,496,270 | 1.18 | 1.17 |
| table | 1,511,546 | 3,027,448 | 1,923,883 | 1,923,888 | 1.27 | 0.85 |
| text | 24,051 | 30,963 | 30,990 | 30,967 | 1.29 | 1.28 |
| maths | 1,786,986 | 2,435,270 | 2,435,333 | 2,435,327 | 1.36 | 1.25 |
| fill | 131,352 | 170,009 | 137,185 | 137,247 | 1.04 | 2.00 |
| arrays | 153,857 | 196,374 | 185,122 | 185,222 | 1.20 | 3.01 |
| vectors | 675,223 | 775,165 | 675,320 | 675,280 | 1.00 | 0.96 |
| sums | 231,471 | 250,194 | 150,232 | 150,232 | 0.65 | 0.65 |

(One round of 200 plays, all eleven, at a load of 16 to 22.) Against Burst's counts of
0.5.1's day Fusion is now ahead on `integrate`, `bounds`, `branchy`, `fill` and `arrays`,
level on `sums`, `nested` and `text`, and behind on `table` (1.27 against 0.85: the job
counts into Unity's own native hash map, another table than .NET's, which the C and ours
are), `maths` (the sine and cosine, not in this work) and `vectors` (1.00 against
0.96). Burst was not measured again: these are its numbers from the study.

What is left in `nested` over the C was not read from the machine code this time; the
outer loop's rows go one at a time in both.

#### Sums side by side: `nested` 1.00 times C (23 Dec 2026)

`nested` counts, for each of 256 rows, how many of the rows are near it: two columns read, one
whole number added up, nothing written. Machine code's module did two vectors of rows a
turn, and both added into one sum.

- **Eight vectors a turn where a loop only adds up.** The C compiler then loads two of a
  column at once, and the counting is one part in eight. A loop that also writes its rows
  stays at two: more was measured and is worse, each column's pointer is stepped apart.
- **Two sums, not one.** Added into one, each vector waits for the one before it. Whole
  numbers wrap, so two added up after the loop are the one sum, bit for bit. A sum of
  floats is never split: its order is its result.

| instructions a step | C | Fusion before | Fusion after | after / C |
| --- | ---: | ---: | ---: | ---: |
| nested | 1,270,449 | 1,494,676 | 1,275,059 | 1.00 |

(One round of 200 plays.) **The time hardly moved: 70.7 to 69.2 µs, in turn on a busy
machine.** What holds it is the arithmetic, seven operations a vector as the source writes
them, and C's take as long.

#### Two vectors read before either is written: `integrate` 1.02 times C (23 Dec 2026)

A loop that reads and writes its rows did two vectors a turn, the second's loads after the
first's stores. The C compiler cannot know that the two never meet, so it moved one vector
at a time, where C moves two with one instruction (`ldp`, `stp`). The counters say what that
costs: 60 % of `integrate`'s cycles wait for memory (C's 53 %), and a core has room for only so
many loads and stores under way.

Now each statement of such a turn works out both vectors first and then writes both
(`together`, `emit/wide/turns.rs`). Each row's statements stay in their order, and no row reads
what another wrote: a column or an array is read and written at the counter's own index
alone, and two of them are one place or two that never overlap. It is what a loop that
writes arrays alone had already; there is one way now. Machine code's module alone.

| | C | Fusion before | after | after / C |
| --- | ---: | ---: | ---: | ---: |
| integrate, instructions | 250,259 | 279,868 | 254,805 | 1.02 |
| integrate, µs, step after step | 18.54 | | 18.79 | 1.01 |
| bounds, instructions | 675,216 | 679,820 | 629,822 | 0.93 |

(Medians of five rounds in turn with C, on a busy machine: for the ratio alone.) `bounds` has
fewer instructions than C and still takes 1.07 times its time.

Looked at and not the cause: where the columns lie (ten layouts, within 2 %), the loop's
pieces of 4,096 rows (the same time as in one piece), and the size of the pages.

**Our replay still cost us 1 µs here.** Before each play it puts back what the step wrote, and
`integrate` writes 800 KB: that pushes its columns out of the nearest cache right before the
clock starts. The C is timed step after step, so now `replay.c` is too, for every kernel: each
play goes on from what the last one left. Only the count of instructions puts the memory
back. For `fill` that is the slower of the two.

#### A bucket with no division, and four of them a slot: `table` in time (23 Dec 2026)

The processor's own counters (`xctrace`, the template CPU Counters, one step played over and
over) said where `table`'s time went: 11 % of the cycles to wrong guesses, a third to
waiting. 840 keys lay in 1,361 buckets, so one look-up in five went on to a second entry of
its chain, and which one does cannot be foreseen.

- **Four buckets a slot**, both a power of two (`Sized`, `lib/FusedDictionary.cs`). It costs
  16 bytes a slot where it was 4. Timed alone at 200 to 625,000 keys, in a grid and at
  random, four is quicker than two at every size but one, and than one at all of them.
- **The bucket is the high bits of the hash times 0x9E3779B1**, 2^32 over the golden ratio,
  where it was the remainder by a prime. Over 84 sets of a game's kinds of keys (numbers in
  a row, by a step, the squares of fields) 4 % of the keys are not the first of their
  bucket, where it was 10 %.
- `HashSet` has the same (`FusedSet.cs`, `FusedStrings.cs`).

| | instructions before | after | µs before | after | after / before |
| --- | ---: | ---: | ---: | ---: | ---: |
| `table` | 1,212,022 | 1,210,370 | 59.7 | 49.6 | 0.83 |
| the same loop on a `HashSet<int>` | 2,455,052 | 2,426,451 | 100.9 | 82.2 | 0.81 |

The times are medians of seven rounds, the two builds in turn, on a busy machine: only their
ratio says anything. The order of entries does not depend on a bucket, so it and every
checksum are as before.

Tried and left out, each measured: twice as many buckets (0.90); the remainder replaced by a
mask of low bits (it lays the squares of a field on each other), or by a rotation and a mask,
which would need no check of the index (as slow, and it spreads worse); and the keys of
several rows worked out ahead with vectors (no gain in a loop of its own).

#### The dictionary again, and a loop up to `some`: `table` 0.80 times C (23 Dec 2026)

What was left in `table`'s machine code was work done twice and tests whose answer is known:

- **A key just looked up is not looked up again** (`Fusion.Dictionary.cs`, `Looked`).
  `d.TryGetValue(key, out int had); d[key] = had + 1;` hashed and walked the chain twice.
  Now the set writes to the slot the look-up found (`FusedDictionary.Put`), or puts a new
  entry in with no second walk. Only where nothing can have changed between: the look-up
  is the statement right before, or the test of the `if` whose arm the set begins, of the
  same local, parameter or field and the same key, each named alone and not written by the
  look-up, and what is given can neither call a method nor write. `d[key] += x` and
  `d[key]++` set by their own look-up's slot. Any other set looks its key up as before
  (`generic.cs`, `Looked`, has each near miss, held to .NET).
- **A whole-number key is compared alone.** Its hash is the number, so the kept hash says
  nothing the key does not. `typeof(TKey) == typeof(int)` is now known when a generic is
  written out for its types, as .NET knows it.
- **`i < some` is inside the rows** (`rows_over`, `emit/stops.rs`), where `some` is
  `body.Rows < 20000 ? body.Rows : 20000`, `Math.Min` of the two, or another local so
  made, not written since. A loop up to it asked at every row whether there is such a
  row. `nested` and `text` have such loops too. This is so on a page as well.

The order of entries, what is kept from step to step and every stop are .NET's as before.

| instructions a step | C | Fusion before | Fusion after | after / C |
| --- | ---: | ---: | ---: | ---: |
| table | 1,511,475 | 1,923,884 | 1,211,963 | 0.80 |
| nested | 1,270,418 | 1,496,204 | 1,494,676 | 1.18 |
| text | 24,373 | 30,980 | 30,264 | 1.24 |

(One round of 200 plays.)

Tried and left out: the last slot found, kept in the dictionary, so that any later set
could use it. It writes to a static dictionary at every look-up, so a step that only reads
one is no longer quiet, and its statics would be written out to the world every step.

#### The sine and the cosine in a straight line: `maths` 0.62 times C (23 Dec 2026)

The routine of two lanes worked out each way some lane's size asks and picked by masks: 122
instructions a row. A number a game asks for takes the same way as its neighbour, whatever
range it is in, once it is reduced by a round that holds in all of them. That round and the
two polynomials are now straight code with one test before them ("The sine and the cosine
four rows at a time", above). The same bits on every machine and both routes, a page's too,
no fast maths and no fused multiply-add.

| instructions a step | C | Fusion before | Fusion after | after / C |
| --- | ---: | ---: | ---: | ---: |
| maths | 1,786,956 | 2,435,238 | 1,105,284 | 0.62 |

(One round of 200 plays.) A pair with a lane past 51,446, within 0.0004 of an odd eighth of
a turn, or as near to a quarter turn as a 65,536th of itself, pays the test and then goes as
before.

#### Several turns at once of a loop written with vectors: `sums` 0.38, `vectors` 0.96 (23 Dec 2026)

A loop written by hand with vectors is counted down inside its own test ("The loop's shape").
Its turns now stand several times in that inner loop (`strides_closed`,
`emit/wide/down.rs`), one after the other as written, and the turns left over come first, in
a loop of their own. So every operation is done on the same numbers in the same order, sums
of floats too: the author wrote which lane adds what. Machine code's module alone.

- **A short turn four times** (up to 256 bytes of the module, one or two columns read): the
  C compiler then loads two vectors at once.
- **A longer one twice** (up to 1,024). Four was measured on `vectors` and is worse, 662,699:
  the pointer of each column is then stepped by an instruction of its own, where with two
  the last load or store steps it.
- **A long one once**: the count is nothing beside it, and twice is only size.

| instructions a step | C | Fusion before | Fusion after | after / C |
| --- | ---: | ---: | ---: | ---: |
| vectors | 675,226 | 675,203 | 650,204 | 0.96 |
| sums | 231,483 | 150,210 | 87,705 | 0.38 |

(One round of 200 plays.) What `vectors` has left is 25 instructions a vector of the
arithmetic as written and one of counting. One of the 25 copies a mask the C compiler could
have picked in place, as it does for the other column; nothing in the module asks for it.

### Kernels against C, and real games against .NET: the one method (15 Dec 2026)

Every number here is **instructions retired**, never a time: a time on this machine is a
shared builder's (loads of 30 to 150 that day), and a ratio of two times was how the
tables below this one came to say several kernels were at or under C (`fill` "0.75 times
the C ceiling" on 9 Dec was milliseconds under load), which no count ever said: the counts
of 9 Dec's base and of 14 Dec are the same within 1%.

- **A kernel, the step alone.** The kernel exported alone with Fusion (the benchmark's
  game, `scripts = ["setup.luau", "KERNEL.cs"]`, `FROST_FUSION_NATIVE=1 frost export
  desktop --files loose`), a tape of 12 steps (`FROST_FUSION_TAPE`), the kept C built
  into a library with the export's flags, and the tape replayed through it
  (`tests/fusion_oracle/replay.c`'s way): instructions of a run less those of the same run
  with every call skipped, over the calls. **Each run plays the tape 200 times, and the
  number is the median of three runs.** The tape's memory is copied afresh before every
  call, and the kernel's work on that copy moves by tens of thousands of instructions from
  run to run: with 5 plays and the least of three, `text` (about 146,000) was counted at
  75,864 once, which was then written down as a 49% gain that never happened.
- **The ceiling.** `benches/fusion/ceiling.c` at `-O3`, a run of 400 steps less one of 100,
  over 300, 100,000 rows; the least of three (a whole run, so the noise is small).
- **A real game.** `frost run --headless` of the game (under .NET from its C#, and the
  Fusion export's `game/game.toml`), a run to step B less one to step A, over B - A: the
  whole step as a player plays it, the host's work and the checksum included. The same
  run checksums on both routes are part of the number.
- **A real game, as it is played.** `frost run` sums the world into the run checksum
  after every step, which a game played normally does not (a player works it out only to
  hold a recording). `frost bench --warm 199 --steps B GAME.toml` less the same with
  `--steps A`, over B - A, steps the game as it is played, with no checksum each step (it
  keeps the profiler's frames and asks `ps` for the memory, the same on both routes).
  Measured on Vigil (15 Dec 2026, steps 200 to 1200, three runs each, interleaved): the
  checksum is 7,000 to 8,000 instructions a step on both routes, not more; a sample of a
  run played far past its recording (`sample`, 400,000 steps) gives the checksum a third
  of the time, because that world is another one, and says nothing of the measured steps.
  Counts of one route move by up to 3,000 a step from run to run here (loads of 10 to
  15): quote the median of runs interleaved with the other build's.

| kernel | Fusion | C ceiling | Fusion / C |
| --- | ---: | ---: | ---: |
| arrays | 321,434 | 153,935 | 2.09 |
| bounds | 882,423 | 674,229 | 1.31 |
| branchy | 1,082,065 | 1,999,465 | 0.54 |
| fill | 192,540 | 127,985 | 1.50 |
| integrate | 430,367 | 250,081 | 1.72 |
| maths | 2,458,625 | 1,786,278 | 1.38 |
| nested | 2,094,877 | 1,268,641 | 1.65 |
| sums | 275,922 | 231,513 | 1.19 |
| table | 3,353,147 | 1,511,385 | 2.22 |
| text | 146,005 | 24,763 | 5.90 |
| vectors | 852,113 | 673,230 | 1.27 |

| game, steps | .NET | Fusion | Fusion / .NET | what is most of Fusion's step |
| --- | ---: | ---: | ---: | --- |
| Vigil (`fixtures/csharp/vigil`), 200 to 1200 | 244,002 | 499,039 | 2.05 | the host: each engine call has its names looked up and its texts made into Rust strings (not yet counted per call) (`fusion_room.rs` `answered`, `calls.rs`); the game's own code is a few percent of the samples |
| Vigil, release `frost`, with the checksum (15 Dec 2026, after the write buffer) | about 200,000 | 216,822 | 1.08 | the host's answers to 25 calls a step and the drain of 56 records; the module's own code a few percent |
| Vigil, release, as played (`frost bench`, no checksum each step) | about 192,600 | 208,549 | 1.08 | the same |
| Vigil, release, as played, steps 300 to 3700, medians of five (17 Dec 2026) | 209,185 | 209,004 | 1.00 | see "Vigil against .NET over its whole recording" |
| churn (`fixtures/csharp/churn`), 200 to 1200 | 966,782 | 443,308 | 0.46 | the static fields handed to the world after each step |

**Later on 15 Dec 2026** (release `frost`, the method above; single kernel runs moved by up
to 12% at a load of 40, so each change was decided by interleaved medians of three of the
two builds' libraries on one tape). Three changes:

- *A float widened and a double narrowed as arm64's one `fcvt`* (`csharp/machine.rs`,
  `WIDENED`). wasm2c sets a not-a-number's quiet bit before each conversion; the conversion
  sets the same bit and keeps the payload, so no bit changes (held over every float
  not-a-number and 2^28 doubles' against wasm2c's own and Rust's `as`). An x86-64 build
  keeps wasm2c's quieting as it was; a page's engine (V8) converts by its own instruction,
  its module unchanged.
- *A counted loop's columns covered by one read before it* (`emit/stops.rs`, `cover`;
  the proof in `emit/sure.rs`, "a column's rows"): machine code alone.
- *Sixteen rows a turn, loads first, in a four-row loop that writes arrays alone*
  (`emit/wide/write.rs`, `loaded`): on every route, the page's module too.

| kernel | Fusion | C ceiling | Fusion / C |
| --- | ---: | ---: | ---: |
| arrays | 242,795 | 153,935 | 1.58 |
| bounds | 880,870 | 674,229 | 1.31 |
| branchy | 1,081,099 | 1,999,465 | 0.54 |
| fill | 192,970 | 127,985 | 1.51 |
| integrate | 430,204 | 250,081 | 1.72 |
| maths | 2,456,221 | 1,786,278 | 1.38 |
| nested | 2,088,421 | 1,268,641 | 1.65 |
| sums | 275,923 | 231,513 | 1.19 |
| table | 3,151,115 (interleaved: 3,396,855 before, 3,207,063 after) | 1,511,385 | 2.08 |
| text | 146,985 | 24,763 | 5.94 |
| vectors | 851,606 | 673,230 | 1.26 |

| game, steps | .NET | Fusion | Fusion / .NET |
| --- | ---: | ---: | ---: |
| Vigil, 200 to 1200, with the checksum (run checksums the same both ways) | 201,847 | 218,493 | 1.08 |
| the sprite scene (`demos/sprites`, 20,000 critters, `frost bench`, a sprite) | 54 | 73 (117 to 120 in a run earlier that day) | 1.35 |

Where the sprite's 73 are (its machine code): the row's lookup, about 8 (`Row`'s index
list is checked: not a column); loads and stores with their conversions, 19; arithmetic,
6; the four clamps, 20 (the C compiler makes each `if` that sets a place and turns a
velocity round branch-free, where .NET's code branches, about 8: each `if` does two things,
so no single least or greatest instruction is it, and wasm2c 1.0.42 has no hint for a
branch); the loop, about 6 (three wrapping 32-bit addresses, one register each, which the C
compiler keeps however the loop is written: measured with one counter and with each sum
known not to wrap, 10 instructions a vector either way); the copies in and out, about 8,
already about one instruction an element. Below that is columns in place (the world's
columns of such a part kept in the lent memory), not taken. `fill` and `arrays` are at
their floor of the same kind: four stores and the three or four address registers a turn.

Vigil was 588,223 before 15 Dec (the statics area copied as far as its uncollected heap
reached, "The collector"). `shapes` is 120 steps, too short for .NET's step to settle
(its runtime still compiles), and is left out. Taken from `arrays` and `fill`: the first
step now collects their heap (the limit starts at 0), about 1% of a 12-step tape.

**Boids against .NET (15 Dec 2026)**. The Android test builds' game
(`demos/boids`' C# with 1,024 boids, a step that walks each cell's linked list of boids),
exported for this Mac on both routes, `frost bench --warm 199` steps 100 to 360 less to 100
("as played"), interleaved medians of three; the run checksums the same before and after.

| boids | .NET ahead of time | Fusion before | Fusion after | Fusion / .NET, before and after |
| --- | ---: | ---: | ---: | ---: |
| 64 | 220,264 to 239,159 | 255,059 | 235,365 | 1.07, about 1.0 (within the runs' spread) |
| 1,024 | 6,979,534 | 10,899,828 | 7,530,044 | 1.56, 1.08 |
| 4,096 | 61,210,870 | 97,938,146 | 66,591,935 | 1.60, 1.09 |

Nearly all of the step is the inner `while` over a cell's list (about 187,000 candidates a
step at 1,024 boids). A candidate that is no neighbour cost Fusion 56 instructions, .NET 36:
each of `xs[j]`, `ys[j]`, `nexts[j]` read its array's length from memory and compared, and
had wasm2c's address check, none of it hoisted (no counted loop). Two changes: an index into
an array made `new T[n]` is compared with `n` itself and is then below `n`, inside every
array as long (`xs[j]` then `ys[j]` compare once, as .NET does), and one checked read of the
array's last byte as it is made covers its elements at such an index ("Checks proved away");
and where `if (j != i)` was false, `j` is `i`, a counter below `n`. Now 39 a candidate. What
is left against .NET's 36: the wraps (`if (rx > 480) rx -= 960; else if ...`) compiled
branch-free by the C compiler where .NET branches (about 4), and wasm's 32-bit addresses
(an add and a shift before each load, where .NET has one scaled load; about 2), less the
compare Fusion no longer makes at the list's end. With the address checks left out
altogether (no `WASM_RT_MEMCHECK_BOUNDS_CHECK`, guard pages: measured, never shipped) the
step was 18% smaller before these changes (8,987,420 against 10,953,780) and 2% after
(7,864,161 against 8,038,742): the marks now take nearly all that guard pages would.

The scoreboard has the two rows (`step_boids_dotnet`, `step_boids_fusion`: `demos/boids` at
1,024 boids, exported for the desktop on each route, steps 100 to 360 with the checksum):
7.144 M and 7.702 M on their first run, at ff0c02cc.

### Where `arrays` and `fill` go outside the step (17 Dec 2026)

The 15 Dec whole-step counts put `arrays` at 66 times C and `fill` at 34, nearly all of it
outside Fusion's code. **No part of it is a static field read or written through the host:**
the fields are in the module's statics area and a step reaches them where they are. It is
the hand-out after every step ("Kept with the world", above): the module walks every static
field into a run of numbers (`fusion/kept.rs`), the host reads the run out and compares it
with what the world keeps, and `frost run` then sums the world, run included, into its
checksum. Cut one at a time in a throwaway build (instructions a step, `frost run`, base
2cc8ad8bc): the checksum's hash of the run was 7.6 million of `arrays`' 10.2 (133 a number:
each written as `x` and sixteen hexadecimal digits, FNV-1a a byte at a time) and 2.2 million
of `fill`'s 4.5; a game as played sums no checksum each step. As played (`frost bench`,
which is what a shipped game pays), the hand-out itself was 1.2 million of `arrays`' 1.6 and
0.27 of `fill`'s 0.60. A tape of the module's own hand-out (`FROST_FUSION_TAPE`, replayed)
puts the walk at 224,000 for `arrays` (3.9 a number) and 136,000 for `fill` (4.2).

Changed (the Fusion host alone; module bytes, every player without Fusion, and every
checksum the same):

- The run is read into a buffer kept between hand-outs and compared with the run last
  handed out a block of 64 numbers at a time with no stop inside the block
  (`fusion_host.rs`, `same_numbers`), which the compiler makes vector compares; only a block
  that differs is read number by number, for the one not-a-number. A run that reads the
  same is the kept run, shared, and not a new copy; one that differs is kept without being
  compared a second time.

Instructions a step (100,000 rows), medians of three, interleaved, base and after on one
machine state (loads 30 to 60; the medians moved by under 2% between two such sets); C from
15 Dec (`ceiling`, -O3):

| kernel | how | base | after | after / C | .NET ahead of time (after) |
| --- | --- | ---: | ---: | ---: | ---: |
| arrays | `frost run` (a checksum each step) | 10,228,070 | 9,486,743 | 61.5 | 12,659,877 |
| arrays | as played (`frost bench`, steps 20 to 520) | 1,604,551 | 905,458 | 5.9 | 3,972,433 |
| fill | `frost run` | 4,447,378 | 4,407,894 | 33.3 | 10,493,439 |
| fill | as played | 602,988 | 607,577 | 4.6 | 6,614,073 |

**Measured and not taken: the checksum's hash fed from the digits' registers.** A number
written as its bits fed to FNV-1a from the two words `hexadecimal` makes (the same bytes,
the same hash) took `arrays` under `frost run` from 10.27 to 6.83 million and .NET's from
12.64 to 10.00 (`fill`'s whole numbers: no change). It is `frost_core`'s, so it changes the
code of every player, Luau's too, which then differ from the last release's byte for byte;
and a game as played sums no checksum each step. Left for the maintainers to decide.

C: `arrays` 154,167, `fill` 132,293. `fill` did not move: its numbers are whole, and its run
changes every step, so it is walked, compared (which stops at once), copied and kept as
before. What is left as played: the module's walk (about 4 a number), reading the run out,
one copy for a run that changed, and the statics area's copy and compare around the step.
**Within 3 times C as played is not reachable while every static number is handed to the
world by value after every step**: a floor of the walk plus one compare of the run is about
3.3 times C for `fill` and 3.6 for `arrays`. A spare run reused in place of a new one (no
large allocation a step) was built and measured: no change (886,481 against 885,656), so it
was not kept.

### Vigil against .NET over its whole recording (17 Dec 2026)

Vigil had been put at 4% behind .NET ahead of time (188.2 k against 180.2 k a step, steps 300
to 1300), and the gap taken to be its reads of the world. Neither holds. **Vigil makes no
`World.Get`**: its engine calls are 55 `World.Set` sites, 9 `World.Find`, 8 `World.Random`, 5
`World.Spawn` and a `World.Despawn`, and it reads its motes through the lent `MoteColumns`. And
a window of 1,000 steps cannot tell the two routes apart: three runs of one build there spread
by 5 to 10% with `frost run` and by 30 to 39% as played (`notes/vigil.txt` of the round).
Over steps 300 to 3700 of its recording (3,400 steps, `frost bench --warm 10` as played and
`frost run` with a checksum each step, five rounds of the two routes and two builds in turn,
medians; release `frost`, base 2cc8ad8bc and after this day's hand-out change, the same
exports), every spread is 2.1% or less:

| Vigil, a step | Fusion | .NET ahead of time | Fusion / .NET |
| --- | ---: | ---: | ---: |
| as played, base | 209,004 | 209,185 | 1.00 |
| as played, after | 207,162 | 206,024 | 1.01 |
| `frost run` (a checksum each step), base | 215,185 | 219,639 | 0.98 |
| `frost run`, after | 214,959 | 219,331 | 0.98 |

Fusion's whole step is level with .NET's as played, and ahead when the world is summed every
step. Nothing is left to explain.

### The benchmark set, before and after the loops of 9 Dec 2026

`scripts/fusion-bench` (`benches/fusion/README.md` says what each column times), on an
Apple M4 Max shared with other builds: five rounds of 240 steps a route, the median.
**ROUGH: the load average was 35 to 39 for "before" (`main` with the harness alone) and 75
falling to 50 for "after" (`b8a30f72`); no window under 8 came that day.** So read ratios
within a row of one run, and the step alone (a tape's replay, which a busy machine moves
least), before a number across the two runs. Every replay left the bytes its tape kept,
on arm64, as x86-64 under Rosetta and in node, and the three engine routes ended on one
world for every kernel, in both runs.

The step alone, Fusion's code and nothing of the player, in milliseconds a step:

| kernel | arm64: before, after | x86-64 under Rosetta: before, after | node (V8): before, after | loops four rows at a time: before, after |
| --- | ---: | ---: | ---: | ---: |
| `integrate.cs` | 0.025, 0.020 | 0.024, 0.020 | 0.020, 0.019 | 1, 1 |
| `bounds.cs` | 0.030, 0.031 | 0.046, 0.047 | 0.030, 0.030 | 1, 1 |
| `branchy.cs` | 0.098, 0.062 | 0.178, 0.104 | 0.100, 0.073 | 0, 1 |
| `nested.cs` | 0.324, 0.113 | 0.384, 0.089 | 0.326, 0.082 | 0, 1 |
| `fill.cs` | 0.308, 0.097 | 0.311, 0.096 | 0.212, 0.050 | 0, 1 |
| `arrays.cs` | 0.194, 0.049 | 0.272, 0.045 | 0.195, 0.043 | 0, 4 |
| `table.cs` | 0.278, 0.254 | 0.409, 0.435 | 0.197, 0.206 | 0, 0 |
| `text.cs` | 0.161, 0.149 | 0.175, 0.172 | 0.108, 0.117 | 0, 0 |

`integrate`, `bounds`, `table` and `text` are the same code in both runs: their spread
(up to a fifth) is how far the machine's load moves a number here. `maths.cs` asks the
engine for its sine and cosine, which a tape cannot answer: no step alone.

Through the engine, the "after" run, in milliseconds a step (the script's whole span:
what the player does for it too), and of Fusion's how much is its machine code:

| kernel | .NET runtime (JIT) | .NET ahead of time | Fusion native | of which its machine code | Fusion's module, its library; .NET's library (bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `integrate.cs` | 0.151 | 0.220 | **0.142** | 0.021 | 508, 51,496; 1,319,168 |
| `bounds.cs` | 0.211 | 0.402 | **0.164** | 0.030 | 918, 51,496; 1,319,168 |
| `branchy.cs` | 0.219 | 0.213 | **0.188** | 0.062 | 934, 51,368; 1,319,168 |
| `nested.cs` | 0.514 | 0.567 | **0.252** | 0.112 | 735, 51,416; 1,319,168 |
| `table.cs` | 0.559 | **0.273** | 0.349 | 0.260 | 4,179, 56,456; 1,319,184 |
| `text.cs` | **0.078** | 0.080 | 0.225 | 0.141 | 5,605, 57,320; 1,319,168 |
| `maths.cs` | **0.311** | 0.368 | 0.330 | 0.228 | 519, 51,704; 1,319,168 |
| `fill.cs` | 1.109 | 1.281 | **0.462** | 0.073 | 7,390, 62,200; 2,416,048 |
| `arrays.cs` | 5.727 | 6.215 | **1.233** | 0.038 | 11,358, 83,464; 2,416,048 |

What the table says, and what it does not:

- **Fusion is ahead on six of nine, and where it is, most of its time is not its code.**
  For a loop over 100,000 rows the machine code is 0.02 to 0.06 ms and the player's
  copies of what the step takes are about 0.12 ms more (`fusion.copy`); for the two
  kernels with static arrays the rest is larger (0.39 and 1.2 ms), and a tape of them
  shows the door handing the static fields out to be kept after every step; how that time
  divides was not measured. .NET's routes are slowest on those two as well (1.1 and 5.7
  ms for loops that take 0.07 and 0.04 as Fusion's code), which is more than the loops
  can explain: the host's keeping of static arrays is the likely cost, not separated out
  here. Nothing done to the loops can move that part: it is the "columns in place" question below, measured and not
  taken.
- **Behind on `text.cs`, three times.** A `StringBuilder` is a string local in Fusion and
  each `Append` makes a new string, so a text of n appends takes n²/2 characters of work
  and of the step's arena (400 such lines filled its 4 MiB, the arena's size until it was made 8; the kernel builds 64). The cure
  is a builder that is one: the engine's own class with a buffer that doubles.
- **Behind on `table.cs`** against .NET ahead of time (0.349 against 0.273; ahead of the
  JIT): the dictionary is the engine's C# compiled by Fusion, every load and store of it
  behind wasm2c's bounds check. Looked into on 9 Dec (below, "Why the table kernel is
  behind").
- **Level on `maths.cs`** (0.330 against 0.311, inside the spread): each sine is a call
  out of the module to the engine's routine. A port of that routine in Fusion's own C#
  would make it a call inside the module.
- **Not measured:** the open world (its export under this harness was not run this
  round), .NET in a browser (no browser packages on this machine), a phone, allocations.

### After musl's maths and `StringBuilder` (9 Dec 2026, `513ac281`)

`scripts/fusion-bench`, five rounds of 240 steps, medians. **ROUGH: load 40 before, 50
after.** Every replay left its tape's bytes and the three engine routes ended on one world.

| ms a step | .NET runtime (JIT) | .NET ahead of time | Fusion native (of which its machine code) | Fusion, the step alone | Fusion x86-64 (Rosetta), the step alone | Fusion in node (V8), the step alone | Fusion module, library; .NET library (bytes) | loops four rows at a time |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate.cs | 0.1760 | 0.2177 | 0.1391 (0.0203) | 0.0200 | 0.0210 | 0.0185 | 508, 51,496; 1,319,216 | 1 |
| bounds.cs | 0.2109 | 0.4223 | 0.1634 (0.0304) | 0.0300 | 0.0470 | 0.0301 | 918, 51,496; 1,319,216 | 1 |
| branchy.cs | 0.1771 | 0.1804 | 0.1626 (0.0530) | 0.0530 | 0.0830 | 0.0560 | 934, 51,368; 1,319,216 | 1 |
| nested.cs | 0.3876 | 0.4197 | 0.1866 (0.0828) | 0.0810 | 0.0830 | 0.0755 | 735, 51,416; 1,319,216 | 1 |
| table.cs | 0.5502 | 0.2691 | 0.3388 (0.2534) | 0.2660 | 0.4160 | 0.1994 | 4,180, 56,456; 1,335,744 | 0 |
| text.cs | 0.0749 | 0.0782 | 0.0848 (0.0065) | 0.0060 | 0.0100 | 0.0103 | 3,997, 56,584; 1,319,216 | 0 |
| maths.cs | 0.2211 | 0.3528 | 0.2374 (0.1541) | 0.1560 | 0.2840 | 0.1452 | 10,414, 53,736; 1,319,216 | 0 |
| fill.cs | 1.0222 | 1.1121 | 0.4648 (0.0723) | 0.0700 | 0.0710 | 0.0402 | 7,407, 62,200; 2,432,608 | 1 |
| arrays.cs | 3.7071 | 3.9987 | 1.1105 (0.0339) | 0.0290 | 0.0290 | 0.0269 | 11,379, 83,464; 2,432,624 | 4 |

Fusion is ahead of the best .NET route on six of nine. `text.cs`'s code went from 0.141
to 0.0065 ms (n appends are n units of work); through the engine it is 0.085 against
0.075, the player's fixed work around a step. `maths.cs`'s step alone went from 0.228 to
0.156 (a sine is a call inside the module); through the engine it is level with the JIT
within the spread. `table.cs` is the next section.

### Why the table kernel is behind (9 Dec 2026, read from its machine code)

The step alone, replayed from a tape of the exported kernel (`tests/fusion_oracle/replay.c`)
at a load of 40 to 50 (ROUGH): **0.40 ms a step as shipped, 0.30 with wasm2c's bounds
checks compiled out** (for the measurement only; what ships keeps them). A sample of the
replay puts about half of the step's time in the dictionary's `Find`, which the optimiser
leaves a call (the rest is folded into the step), and the C of `Find` shows why it costs
more than .NET's:

- **Four arrays where .NET has one.** `FusedDictionary` keeps `hashes`, `nexts`, `keys` and
  `values` side by side; .NET keeps one array of entries (hash, next, key, value
  together). Each turn of `Find`'s chain reads three of them: three fields of the object
  loaded again, three null checks, three length checks of Fusion's, three of wasm2c's,
  and three cache lines where .NET touches one.
- **wasm2c's check before every load**, a quarter of the step here (above). It is the
  sealed route's rule and stays.
- Not the cause: wasm2c's count of nested calls (a thread-local, on entering and leaving
  every function that is not inlined): the step calls two functions a row and neither
  pays much. That count does cost code size (below), and it is the subject of branch
  `fusiondepth`.

**One array of entries, built the same day** (`lib/FusedDictionary.cs`): the slots are one
array of `FusedEntry<TKey, TValue>` (hash, next, key, value, the layout .NET's dictionary
has), each turn of a chain one `ref` to its slot; `fusion/kept.rs` keeps and puts back a
static field's dictionary by those fields. Held by the oracle as before (`table.cs`,
`collect.cs`, `statics.cs`, `generic.cs`, `lib.cs`, `more.cs` and both sound fixtures
against .NET; their trees written again). Measured from one tape at a load of 34 to 60
(ROUGH), five rounds each: **0.245 ms a step before, 0.220 after (10% less)**. Still
behind .NET ahead of time through the engine (Fusion's code is now about 0.22 of a step
of about 0.31, the player's work around it the rest; .NET's whole step is 0.27): what is
left is wasm2c's check before every load (a quarter, above) and the player's fixed work,
which "Columns in place" is about. `FusedSet` keeps four arrays; the same change suits it.

**A bucket by multiply and shift: measured, not taken (14 Dec 2026).** .NET's `FastMod`
(`HashHelpers.cs`, MIT: `((((m * hash) >> 32) + 1) * size) >> 32` with `m = ulong.MaxValue /
size + 1` kept beside the buckets) in place of `Bucket`'s `%`, in `FusedDictionary`,
`FusedSet` and `FusedStrings`, held by the oracle against .NET (keys over the whole of `int`
too). The step alone of the `table` kernel, from one tape: **5,589,116 instructions retired a
step before, 5,830,879 after** (about four more a lookup, of the 60,000 a step: the
multiplier's load with its check and two 64-bit multiplies, where `udiv` and `msub` were
two), and timed alternately at a load of 49 to 51: 185 to 190 microseconds before, 190 to
199 after. An Apple core divides 32 bits fast enough that the multiply does not pay here;
the `%` stays.

**What one lookup costs, read again (14 Dec 2026).** Counted from one tape, the step
alone: 5,594,170 instructions a step where the C ceiling (`ceiling.c`, clang -O3) retires
1,510,000: 276 a row against 75. Both walk a bucket's chain three times a row, so the
gap is what stands around each walk, read from the machine code and measured by compiling
the exported C again with one thing changed at a time (same tape, same bytes): a float made
a whole number is seven instructions where arm64 has one (11%), `Find` stays a call (it is
called from two places and is bigger than `fold.rs`'s `SMALL`; folded: 14%), and wasm2c's
check before every load and store, three instructions each, is 20% (4,436,687 with them
compiled out, for this measurement only: the checks are the sealed route's rule). The first
is taken: on arm64 the exported C makes each of WebAssembly's saturating conversions the one
instruction it is (`machine.rs`, `saturating`), 4,972,201 instructions a step. The second
too: a method called from two places is folded into both when it is no bigger than twice
`SMALL` (`fold.rs`), and with `Find` in the step Fusion's own optimiser and the C compiler
see through it: 3,333,645 (the module 72 bytes longer). What is left against the ceiling
(2.2 times its instructions): wasm2c's checks, 21% of the step (2,559,436 without them,
measured as above), the buckets' and entries' null and length checks of each lookup, which
the C has not, and `ValueAt` checking again what `Find` proved.

### Where the open world's bytes go (9 Dec 2026)

The open world's 832 methods, every one compiled, as one module of 2,854,829 bytes (the
by-hand count, `FROST_REACH_MODULE`), through wasm2c and this machine's compiler with the
export's flags, one object each way (the code, `__text`, and the whole object):

| built | code | object |
| --- | ---: | ---: |
| as shipped: wasm2c's check before every load and store, its count of nested calls | 3,004,988 | 4,492,352 |
| without the count of nested calls (the trial below) | 2,929,060 | 4,425,376 |
| without the bounds checks (measurement only: the sealed route keeps them) | 1,624,480 | 1,795,976 |
| `-Os` in place of `-O2` | 2,804,324 | 4,237,776 |

**The bounds checks are the largest cause by far**: 46% of the code and 60% of the object
(each check is a compare, a branch and a call that stops, with what the call needs to
unwind). They are the sealed route's guarantee and stay. What could make them smaller
without loosening it, none of it built: one stop per function that every check of it
branches to (today each check calls the stop itself), loads of the memory's size the C
compiler may keep in a register (a store through the memory can change it in C's eyes,
so it is read again after every store), and checks the emitter proved needless left out
of the module's own accesses, which wasm2c cannot see. `-Os` saves 7% of the code at an
unmeasured cost in speed. NativeAOT's library for the same game is 2,810,816 bytes.

### Calls counted by the module itself (a trial of 9 Dec 2026, not in the engine)

wasm2c counts nested calls in a thread-local, which a library on macOS reaches through a
call to the system's lookup on entering and leaving every function, and only the machine
code counts: a page goes as deep as its engine's stack holds, so a method that calls
itself 600 deep stops natively and runs in a browser. The trial moves the count into the module: a global of its own, the stop marked on its line
(`fusion::DEEP`) and read by the player on every route, wasm2c's count off
(`WASM_RT_NONCONFORMING_UNCHECKED_STACK_EXHAUSTION`), the door's thread-local and its
`FROST_FUSION_DEEP` answer gone (ABI 4). A function that leads at most four calls deeper
and is on no loop of calls is not counted, so frames past the 500 are at most four. Held
by a node test (498 deep runs, 600 stops with the mark, the next call runs) and the
door's deep test. Measured: the kart racer's compiled methods as one object, 406,984
bytes with wasm2c's count and 363,168 without (11% less). **Why it is not in:**
`tests/fusion_oracle/modules.txt` pins the bytes of the `all` fixture's module, and
`all_fact` calls itself, so that module now counts (3,135 bytes where the pin says
2,959), and moving that pin is a maintainer's call.

### The open world, Fusion against .NET (9 Dec 2026)

Its desktop export, the same game both ways (`frost export desktop --recording`, a debug
`frost` with C#; the players and the libraries are built as shipped):

| | Fusion's machine code | .NET ahead of time (NativeAOT) |
| --- | ---: | ---: |
| the game's library | `fusion.dylib` 7,469,912 bytes | `scripts.dylib` 2,810,816 bytes |
| the library with gzip | 1,942,679 bytes | 1,253,497 bytes |
| the player | 8,041,824 bytes | 7,992,144 bytes |
| the run of 1,704 recorded steps | `765740dff6e9adc2` | `765740dff6e9adc2` |

The rest of the folder (about 870 MB) is the game's pictures and models, the same both ways.
Fusion's library is larger: wasm2c's C of a 2.5 MB module, a bounds check before every load
and store. Not measured yet, for a load that stayed between 50 and 230 all day: the start
to the first frame and the median step. Not measured: the web route's .NET download
(the machine has none of .NET's packages for a browser) and the phones'.

### The open world's library after the size cuts (10 Dec 2026)

The same game's desktop export both ways once its library left out the module's own names
(`-Wl,-x`), kept every function whole and read the memory's size once a function ("Checks
proved away, never dropped", steps 1 and 2; landed as `a7d2ee24` and `14e766ad`). Made by
`crates/frost_cli/tests/fusion_native.rs` with `FROST_CSHARP_GAME` naming the game, which
exports it with Fusion's machine code and again with `FROST_FUSION_NATIVE=0`, from the
branch whose two commits landed as those; the files are the export's
`game/csharp/fusion.dylib` and `game/csharp/scripts.dylib`, and gzip is `gzip -9`:

| | Fusion's machine code | .NET ahead of time (NativeAOT) |
| --- | ---: | ---: |
| the game's library | `fusion.dylib` 3,254,136 bytes | `scripts.dylib` 2,810,864 bytes |
| the library with gzip | 1,188,291 bytes | 1,253,974 bytes |

Fusion's library went from 7,469,912 bytes to 3,254,136: it is now about 16% larger than
NativeAOT's as it is, and about 5% smaller with gzip.
NativeAOT's holds .NET's runtime and collector with the game; Fusion's holds the game's
methods alone. Of what is left, the checks before loads and stores are what step 3 of
"Checks proved away" is for: it proves where one is needless, and drops none that is not.

### Texts written in the script, from the data segment (10 Dec 2026)

A module had no data segment: a string written in the script was made by one store a code
unit, so a text of 40 characters was some 320 bytes of code. Now a module with texts has one
passive data segment (`emit/heap.rs`, `Data`): each text of three code units or more is put
there once, however often it is written, and copied by `memory.init` into the array the
arena has just made for it, or into the engine call's buffer for a text said to the engine
(`emit/engine.rs`). A shorter text is still written unit by unit, which is smaller. The copy
is checked as every write is (one that would end beyond the memory stops the step and writes
nothing), and it is on the list of what Fusion writes (`emit/held.rs`): it moves bytes as
they are. wasm2c writes it as its own checked copy, so the native route compiles it as the
page does. A module with no such text has no segment and is byte for byte what it was; the
pinned modules (`tests/fusion_oracle/modules.txt`, the two sims of `tests/fusion/fixtures.rs`)
have none and do not move.

The kart racer's module (its 1,334 methods the walk compiles, held to the emitter by
`reach`), before and after; gzip is `gzip -9`, brotli `brotli -q 11`:

| | raw | gzip | brotli |
| --- | ---: | ---: | ---: |
| unit by unit | 1,852,604 | 753,731 | 418,391 |
| from the data segment | 1,732,057 (-6.5%) | 697,138 (-7.5%) | 389,307 (-7.0%) |

Its data segment is 27,081 bytes. Constant arrays (a static constructor's table of 3,884
numbers is still that many stores) are the next slice.

### Constant arrays, from the data segment (10 Dec 2026)

`new T[] { 1, 2, x }` is written by the walk as a new array and a `set` of each element in
order, so a table of 3,884 numbers was 3,884 stores. Before any code is written
(`filled.rs`) such an array of numbers (whole numbers of 32 and 64 bits, floats,
doubles, characters, truths, bytes) becomes one form of the trees
(`Expr::Filled`, each element's bits as `Expr::Const` holds them): the array the arena makes,
whose elements are copied whole by `memory.init` from the same data segment as the texts, each
element's bytes as the array holds them (a float's bits as written: a not-a-number and a
negative zero stay what they were). An element that is not a number written in the script is
a zero there and is still set after it, in order; no one sees the array before it is whole. A
text is the same form of its code units, so both go through one path (`emit/heap.rs`,
`filled`), and an array of fewer than three elements is still written element by element,
which is smaller. The walk's trees are as they were (the stored walks do not move); the
array's length is known where it is held, as a new array's is (`sure.rs`). A
static field's table is made in the persistent heap as before (`statics.rs`, `lasts`). Held
by `crates/frost_remote/tests/fusion/constants` (tables of 3,000 whole numbers, 1,500
floats, 1,200 doubles with a not-a-number, a negative zero, the smallest and the largest, 500
longs, and short, partly worked out and per-step ones), against .NET every byte for 120 steps
and put back to steps 40 and 20.

The kart racer's module (its 1,416 methods, on the same main):

| | raw | gzip | brotli | largest function |
| --- | ---: | ---: | ---: | ---: |
| an array a store an element | 1,937,707 | 788,748 | 447,323 | 235,813 |
| constant arrays from the data segment | 1,732,021 (-10.6%) | 688,203 (-12.7%) | 400,708 (-10.4%) | 127,226 |

Its data segment is 51,389 bytes (27,537 of them texts).

### Exported, against NativeAOT (4 Dec 2026)

Two games, each of one Body part of 100,000 things laid out as the programs below lay them
out (`x = i % 320`, `vx = ((i % 7) - 3) * 20`, spawned by Luau at the scene's start) and
one C# script: the cheap step (`step.cs`) and the heavy one (`sim3`'s C#). Each exported to
the desktop twice by a release `frost` with C#: with .NET ahead of time
(`FROST_FUSION_NATIVE=0`: `csharp/scripts.dylib`, NativeAOT) and with Fusion's machine code
(`FROST_FUSION_NATIVE=1`: `csharp/fusion.dylib`, copies of what the step takes). Each export
is played by `frost bench --steps 600` (the exported player has no timing mode; `frost`
plays the exported game with the same host and the game's own library), five alternating
rounds, the median of the median step. Both routes end on the same world: `ec19d38bacfd9643`
(cheap) and `f048168d30d52a70` (heavy), every round. Load 8: ROUGH. (A first run, at
loads 12 to 13, gave 54.6 against 32.4 and 504.6 against 291.6.)

| 600 steps, through the exported game | .NET ahead of time (NativeAOT) | Fusion's machine code, copies of what the step takes |
| --- | ---: | ---: |
| cheap (`step.cs`) | 54.6 ms (10,777 steps a second) | **33.0 ms** (17,875) |
| heavy (`sim3`) | 502.8 ms (1,172 steps a second) | **292.8 ms** (2,023) |

Both include everything the player does for a step (lending, the rule of one
not-a-number, the world's marks of change), which .NET's host pays too; that is why .NET
here is slower than its step alone below (23.9 and 471 ms).

### What the copies are made of, and two cheap fixes (10 Dec 2026)

The player's part of a compiled step (what `fusion` takes beyond `fusion.native`) was
85% of `integrate` and 98% of `arrays`, and "columns in place" was proposed to remove it.
Before deciding, it was cut into its parts with spans inside `fusion.copy`, which `frost
bench` and the profiler show: `fusion.in` (the columns copied in), `fusion.out` (copied
back, with the one not-a-number in the same loop) and `fusion.marks` within it (the
world's marks of change), `fusion.statics` (the static fields kept in case the step
stops) and `fusion.saves` (the static fields handed out for the world to keep, then each step
of a script that has them, and since 24 Dec 2026 only when something reads them).

**Before** (ROUGH, load 43 before and 30 after, `scripts/fusion-bench --only fusion`,
medians of three; ms a step; the share is of the whole span):

| kernel | through the player | machine code | copy in | copy out | marks | static fields kept | static fields handed out |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 0.155 | 0.023 | 0.031 (20%) | 0.017 (11%) | 0.082 (53%) | | |
| bounds | 0.175 | 0.032 | 0.031 (18%) | 0.031 (18%) | 0.080 (46%) | | |
| branchy | 0.165 | 0.054 | 0.022 (13%) | 0.013 (8%) | 0.075 (46%) | | |
| nested | 0.184 | 0.083 | 0.021 (11%) | 0.007 (4%) | 0.074 (40%) | | |
| table | 0.370 | 0.269 | 0.017 (5%) | 0.001 | 0.082 (22%) | | |
| text | 0.088 | 0.007 | 0.007 (8%) | 0.000 | 0.074 (84%) | | |
| maths | 0.279 | 0.169 | 0.016 (6%) | 0.000 | 0.081 (29%) | | |
| fill | 0.513 | 0.079 | 0.000 | 0.000 | 0.083 (16%) | 0.002 | 0.342 (67%) |
| arrays | 1.232 | 0.033 | 0.000 | 0.000 | 0.080 (6%) | 0.004 | 1.106 (90%) |

The copies proper were never most of it. The largest part on seven kernels was the
**marks**: after a step the player takes every column of each lent part for writing, as
.NET's host does, so that what the world says changed is the same under both hosts; each
column was taken with `column_*_mut`, and each take filled the part's change ticks and
write stamps over every row. Seven fields, seven fills of 1.2 MB, every step, whatever
the step wrote. On `fill` and `arrays` it was the **static fields handed out**: their
arrays written out as text for the world to keep, every step.

**Built, exact, landed:**

- `World::take_columns`: several columns of a part taken at once; each gets its own new
  version as before, and the rows' marks are written once, at the newest. The world after
  it is the world after taking each in turn, to the byte of a snapshot
  (`columns_taken_together_are_marked_as_columns_taken_one_by_one`); the door's copy-back
  takes a part's columns together. Marks 0.074-0.083 → 0.011 ms on every kernel.
- What static fields hold is written out by hand rather than with `write!`: a number that
  is not whole about three times faster, the same text to the byte
  (`a_number_s_bits_are_written_as_formatting_writes_them`). `arrays` 1.10 → 0.42 ms.

**After** (ROUGH, load 128 before and 71 after; every kernel ends on the same checksum
as before, and the Fusion oracles, the native door's tests, the statics games and the
recorded fixtures of `frost_cli`'s `fusion_native` pass):

| kernel | through the player | machine code | copy in | copy out | marks | static fields handed out | was |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| integrate | 0.078 | 0.021 | 0.030 | 0.015 | 0.011 | | 0.155 |
| bounds | 0.102 | 0.031 | 0.030 | 0.030 | 0.011 | | 0.175 |
| branchy | 0.100 | 0.054 | 0.022 | 0.013 | 0.011 | | 0.165 |
| nested | 0.127 | 0.086 | 0.022 | 0.007 | 0.011 | | 0.184 |
| table | 0.247 | 0.221 | 0.015 | 0.000 | 0.011 | | 0.370 |
| text | 0.025 | 0.007 | 0.007 | 0.000 | 0.011 | | 0.088 |
| maths | 0.182 | 0.156 | 0.015 | 0.000 | 0.011 | | 0.279 |
| fill | 0.396 | 0.071 | 0.000 | 0.000 | 0.011 | 0.307 | 0.513 |
| arrays | 0.461 | 0.030 | 0.000 | 0.000 | 0.011 | 0.416 | 1.232 |

**Looked at, not built:**

- *Not copying in a column the step writes whole.* The door knows only which columns a
  step takes (`uses`) and may write (`writes`); "every row written before any is read"
  is not in the description, and would need the emitter to prove it, and the door to
  copy the column in after all when the step stops part way or asks the engine for
  something that reads the columns (`READS`), since both copy back rows the step has not
  yet written. No kernel of the nine writes a column whole without reading it (`nested`
  writes 768 rows of `cell`), so it would save nothing here. It belongs to the emitter.
- *The not-a-number pass and copy-back of columns never written* are already left out:
  only the columns a step may write come back, and the one not-a-number rides in the
  same loop as the copy. It is within the copy-out column.
- *The last 0.011 ms of marks* (one fill of the ticks and one of the stamps) goes only if
  a whole-column write is kept as one number beside the rows (rows read as the greater
  of their own and it), which changes `frost_core`'s marks and how they are written to a
  snapshot, for every host. Small to say, not small to prove; not a door change.
- *Taking for writing columns a step never writes* (`fill` and `arrays` write no column,
  and pay the marks) is the rule of one set of marks under both hosts; dropping it
  changes what the world says changed, and is the maintainers' to decide, for both hosts.
- *The static fields handed out each step* (0.31 ms of `fill`, 0.42 of `arrays`) is the
  second question of the note above: text made of every number the fields hold, for the
  world to keep. Only keeping them as numbers, or where they already are, removes it.

**What only "columns in place" would remove** is the copy in and the copy proper of the
copy out (the one not-a-number pass over written columns and the marks stay, as the
proposal says), per kernel, in ms a step and as a share of the step after the fixes:
integrate 0.045 (58%), bounds 0.059 (58%), branchy 0.035 (35%), nested 0.029 (23%),
table 0.015 (6%), text 0.007 (29%), maths 0.015 (8%), fill 0 and arrays 0 (their cost is
the static fields, which it does not touch). At most 0.06 ms a step at 100,000 rows, and
it scales with the rows lent: a part of 10,000 rows saves a tenth of that.

**Recommendation.** Not now. The part of the step that was not the game's code was
mostly marks and static fields, not copies; with both cheaper, the copies proper are
0.007-0.060 ms a step at 100,000 rows, a few percent of a 16.7 ms frame at most, and the
kernels where they are most of a step are the ones whose step is already shortest. For
weeks in `frost_core`'s storage, a wider reach for the emitter's faults, and a page that
must keep its copies anyway, that is not worth it yet. Worth more first: the static
fields kept as numbers rather than text (what `fill` and `arrays` pay), and the emitter
saying which columns a step writes whole. Revisit "columns in place" if a ported game
lends parts of several hundred thousand rows to steps that do little with each.

### Columns in place, and the ways that keep a sandbox (4 Dec 2026)

Apple M4 Max, the same
tools as below. Five alternating rounds, each row a fresh process doing five repeats of
600 steps over 100,000 rows and reporting its least; the median of the five. Every run
of a step ended on the same checksum (`c528b1d345d7c5b5`, `dea9f340e84da7bd`). Loads 7 to
11 for the cheap step and 7 to 23 for the heavy one: ROUGH. The cheap step's trees say it
writes `x` only, as an export's do; the heavy step writes both columns.

| 600 steps, median ms | cheap | heavy | what it times |
| --- | ---: | ---: | --- |
| .NET runtime (JIT) | 23.7 | 444.8 | the step alone, a program of its own |
| .NET ahead of time (NativeAOT) | 23.6 | 474.4 | the same |
| node, the page's module | 5.4 | 287.8 | the same module from JavaScript |
| in place (a second door, not taken), the step alone | 9.7 | 263.5 | the export's library through its door, columns at hand |
| a region, checked (door 1, columns living in the module's memory) | 8.5 | 263.2 | the page's library through its door, nothing copied |
| a region with guard pages (no bounds checks; 8 GiB reserved) | 5.2 | 259.7 | the same library built for guard pages |
| in place, with the rule of one not-a-number after each step | 14.6 | 271.9 | the pass on the columns the script may write |
| the engine's host, copies as landed (main, a0715317) | 54.1 | 307.4 | `FusionHost::step`: lending, the step, the rule, the copies |
| **the engine's host, copies of only what the step takes (what ships)** | **32.1** | **294.2** | the same, this branch |
| the engine's host, in place (not taken) | 24.7 | 284.5 | the same, nothing copied |
| the engine's C# host under .NET's runtime, the same world | 156.4 | 3,948.8 | `CsharpHost::step` (the host `frost run` uses, not an export's) |

In the engine's host the cheap step's time that is not the step is the rule's scan (about
5 ms, which every host pays) and the world's own marks of change when a column is lent for
writing (every row, `World::column_f32_mut`), which .NET's host pays the same way. The
programs and raw lines were not kept in the repository.

### 3 and 4 Dec, the first measurements

Measured again on 4 Dec 2026 on the rebased tip (the same programs, the same method, the
engine's host rebuilt): loads 19 to 22, ROUGH. The two tables below are the first
measurement; the second one's numbers were within 2% of these but for the last row.

| 600 steps, 4 Dec, median (least) | .NET JIT | NativeAOT | node | in place | **as shipped** | load |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `sim3` | 439.9 (437.7) | 471.3 (465.9) | 290.2 (286.5) | 266.0 (262.9) | 309.5 (308.7) | 21 21 20 20 19 |
| `step.cs` | 23.9 (23.8) | 23.9 (23.6) | 5.4 (5.3) | 8.2 (8.1) | 55.2 (53.4) | 22 22 22 22 21 |

The cheap step as shipped measured 55.2 ms against 47.1 the day before, at a load of 22
against 18: the copy is memory traffic, which a busier machine slows most. Checksums
`dea9f340e84da7bd` and `c528b1d345d7c5b5` every run.

3 Dec 2026, Apple M4 Max, macOS 26.5.1, Apple clang 21, .NET 11.0.100, node 24.19, wasm2c
1.0.42. The machine was shared with other work the whole time: the 1-minute load was
17 to 25, so **every number here is ROUGH** (the rule: ROUGH above 6). Five alternating
rounds, each a fresh process doing five repeats of 600 steps over 100,000 rows and
reporting its least; the table gives the median of the five rounds, and the least. Every
run of a step ended on the same checksum.

The third game's step (`sim3`: three loops, a sine and a cosine by polynomial, a square
root), checksum `dea9f340e84da7bd`:

| 600 steps | median ms | least | a step | load at each round | |
| --- | ---: | ---: | ---: | --- | --- |
| .NET runtime (JIT, Release) | 446.0 | 439.9 | 0.74 ms | 25 24 22 21 20 | ROUGH |
| .NET ahead of time (NativeAOT, Speed) | 495.8 | 470.2 | 0.83 ms | 25 24 22 21 19 | ROUGH |
| node (V8), the same module | 292.9 | 290.6 | 0.49 ms | 23 23 21 20 19 | ROUGH |
| machine code, columns in place (not what ships) | 266.3 | 263.7 | 0.44 ms | 23 23 21 20 20 | ROUGH |
| **machine code as shipped: through the door, columns copied in and out** | 309.5 | 304.1 | 0.52 ms | 23 23 21 20 20 | ROUGH |

The cheapest step there is (`step.cs`: `x += vx * dt`, and two kept numbers), checksum
`c528b1d345d7c5b5`:

| 600 steps | median ms | least | a step | load at each round | |
| --- | ---: | ---: | ---: | --- | --- |
| .NET runtime (JIT, Release) | 23.9 | 23.4 | 40 µs | 19 18 18 18 17 | ROUGH |
| .NET ahead of time (NativeAOT, Speed) | 23.8 | 23.6 | 40 µs | 19 18 18 18 17 | ROUGH |
| node (V8), the same module | 5.4 | 5.3 | 9 µs | 19 18 18 18 17 | ROUGH |
| machine code, columns in place (not what ships) | 8.2 | 8.1 | 14 µs | 19 18 18 18 17 | ROUGH |
| **machine code as shipped: through the door, columns copied in and out** | 47.1 | 46.8 | 78 µs | 19 18 18 18 17 | ROUGH |

Read plainly:

- The copy costs about 65 to 70 microseconds a step for 100,000 rows of this part (two
  columns in and out, and three index lists in, 2.8 MB a step). On the heavy step that
  is a seventh of the time, and what ships is still faster there than both of .NET's
  compilers. **On the cheapest step the copy is most of the time, and what ships is about
  twice as slow as .NET**, which is lent the columns where they are. That is why the
  route is opt-in: by default the export is .NET's. In-place columns remove the copy
  ("Not done" 1), and then native becomes the default.
- The two .NET rows and the "in place" row time the step alone, in a small program of
  their own with the columns in arrays. The last row times the engine's own host (`cargo
  test --release ... -- --ignored measure`, in `crates/frost_script/tests/fusion_native.rs`).
  node's row is the module called from JavaScript, not a web player.
- No claim is made beyond these two steps on this machine under this load.

Sizes, in bytes:

| | before | after |
| --- | ---: | ---: |
| desktop player of the empty game (`wgpu,render`) | 3,656,160 | 3,656,160 |
| desktop player with C# by .NET (`wgpu,render,script,anim,csharp`) | 5,292,208 | 5,292,208 |
| desktop player with Fusion's door (`...,fusion-native`) | none | 5,192,416 |
| desktop player with both (the download with C#'s) | none | 5,308,864 |
| web player, WebGPU, every part, Fusion (`.wasm`; with gzip) | 3,191,858; 1,312,997 | 3,192,577; 1,313,347 |
| the fixture game's own library: .NET ahead of time / Fusion | 887,264 / none | 887,264 / 53,680 |
| Android: `libvenfusion.so` of the fixture game | none | 15,352 |
| `wasm2c` in the download with C# | none | 1,662,008 |
| text built into a `frost` with C# (the door, two headers, two licences) | none | 678,731 |

On 4 Dec, rebased onto main's web speed work (more crates at opt-level 2), the shipped web
player with Fusion (`players/gpu/frost_player.wasm` of the release) is 3,409,839 bytes,
1,396,796 with `gzip -9`; main's own was not built again to compare, so the rise from the
row above is main's and this route's together. The iOS frameworks built again from the
tip are 53,680 bytes (simulator, platform iOS simulator) and 69,504 (device), arm64,
minimum 14.0, linking only `libSystem` and exporting only `_frost_fusion_door`.

The web player's 719 bytes are the pass that makes not-a-numbers one, as first written; the
sizes were not measured again after the pass was narrowed to the columns a script may
write, which adds a little to every player with C#. An export of a
Fusion game takes 0.4 to 1 second more than its player's copy: wasm2c in milliseconds, the
C compiler for the rest.

## Licences

In a game exported this way, `licences.txt` lists two more libraries, each with its text
and the note that it is in the game's own library and not in the player: **wasm2c 1.0.42
(WABT)**, Apache-2.0, whose text is in the C it writes, and **simde 0.8.2**, MIT, whose
header the four-row loops are compiled with. A game whose C# sorts a list or an array
lists **.NET's sort** (MIT, the .NET Foundation), as one that draws from a seeded `Random`
lists .NET's seeded `Random`. The door is ours. .NET's runtime is not
mentioned, because none is shipped. `scripts/licences/libraries.txt` has a kind for them
(`game`), which also puts their texts in a download's `licences/`; DEPS.md has the
reasons.

## How wasm2c gets into a release

Not vendored: the smallest part of WABT that builds wasm2c is about 2.1 MB of C++, and
the whole source is 93 MB unpacked. `scripts/release` builds it instead, from WABT
1.0.42's own source archive (`wabt-1.0.42.tar.xz`, 7,568,944 bytes), which `FROST_WABT`
names and the script holds to its SHA-256
(`a76cda3c174a43097863a07fc0b0c202f770f53e21806ea2636f167d1ffb1e30`, the release's own).
It is built with cmake, with WABT's own copy of picosha2 in place of OpenSSL
(`-DUSE_INTERNAL_SHA256=ON`), and the script refuses a program that wants any library but
the system's. (The program WABT's release ships for macOS wants Homebrew's OpenSSL, which
a person's machine may not have.) It goes into the download with C# as `fusion/wasm2c`,
with WABT's and picosha2's licences in `licences/`. Then the release proves it: the
fixture game is exported from the unpacked download with a `PATH` of `/usr/bin:/bin`,
must say nothing was built, and must play to its recorded checksum.

## Built, and not run

- **iOS, simulator and device**: `frost export ios [--device]` of the fixture game was
  built. Checked: the framework is arm64 for platform iOS (and iOS simulator), minimum
  14.0, exports only `_frost_fusion_door`, links only `libSystem`, is signed ad hoc by the
  linker, and the player imports `dlopen` and `dlsym`. **Run in the simulator** (6 Dec):
  `fixtures/csharp/calls`' `fusion.toml`, held at step 180 on iOS 27.0, comes to
  `frost run`'s world checksum (`c67e88c2b2988d1b`) and run checksum (`33adafe53459ab12`,
  the `replay`'s): `tests/mobile/csharp.rs`, `a_game_fusion_compiled_plays_to_frost_run_s_checksums_in_the_iphone_simulator`
  (`FROST_IOS_TESTS=1`, `--features dotnet`, wasm2c 1.0.42). Its picture is not judged:
  the game draws a few pixels of shots, which the phone's scaling blends away. **Not
  run**: no phone was used.
- **Android**: `frost export android` was built. Checked: `lib/arm64-v8a/libvenfusion.so`
  is in the apk, an aarch64 ELF with 16 KiB pages, needing `libc` and `libdl`, exporting
  `frost_fusion_door`. **Run on the emulator** (6 Dec): the same game on an arm64
  Android 16 emulator (API 36, 16 KB pages) comes to the same two checksums, both
  libraries stored on 16 KB in the apk: `a_game_fusion_compiled_plays_to_frost_run_s_checksums_on_android`
  (`FROST_ANDROID_TESTS=1`). **Not run**: no phone.
- **x86_64**: the C was compiled and run under Rosetta at the level of the door (the two
  tests above). No x86_64 player was built: the pinned Rust toolchain here has no
  `x86_64-apple-darwin` target installed.
- **Linux, Windows**: Linux's path is written (`cc -shared`) and never ran. Windows has
  no `dlopen`, by which Fusion and the .NET host both open their library, so a build with C#
  does not link there yet.

## The language, feature by feature (22 Dec 2026)

What of C# a `[FusionCompile]` class may be written in, tried one at a time with the released
0.5.3 (`frost 0.5.3 r649`, the download with C#, on an Apple M4 Max). Each try is a game of
one script whose `Step` holds the lines below (`s` is its `[State]` struct of two whole
numbers) and whose project asks for `fusion = "native"`; `frost check` then says of the script
"Fusion compiles all of it", or the line and what is not in Fusion.

| Compiles | Tried as |
| --- | --- |
| Local function, lambda that captures | `int Two(int a) => a * 2;`, `Func<int, int> f = a => a + k;` |
| Abstract class, interface | a sealed class under each, called through it |
| Operator, extension method | `P operator +(P a, P b)`, `3.Twice()` (the class that declares it marked too) |
| Nullable value | `int? a = s.N > 3 ? s.N : null; s.N = a ?? 4;` |
| `try` with `finally`, `using` | `try { s.N = 10 / (s.N + 1); } finally { s.M++; }` |
| Index from the end, array of two ranks, span on the stack | `a[^1]`, `new int[3, 4]`, `stackalloc int[4]` |
| `HashSet<int>`, a list sorted by a lambda | `l.Sort((a, b) => a.CompareTo(b));` |
| Text | `" Ab,c ".Trim().ToUpperInvariant()`, `Split`, `StringBuilder` |
| `Vector4` | `new Vector4(1, 2, 3, 4) * 2f` |
| `Events.Count` | `s.N = Events.Count("x");` |

| Does not compile yet | Tried as |
| --- | --- |
| LINQ | `l.Where(a => a > 1).Sum()` |
| `record`, `record struct`, `with`, a primary constructor | `record P(int A, int B)`, `p with { A = 5 }`, `class P(int a)` |
| Property pattern, `??=`, collection expression | `p is { A: 3 }`, `name ??= "a"`, `List<int> l = [1, 2, 3];` |
| `yield` outside a coroutine | a method that returns `IEnumerable<int>` |
| Catching an exception of .NET's own | `catch (DivideByZeroException)` |
| `+=` on a delegate | in a local and in a static field |
| `Queue<int>`, `Vector2` | `q.Enqueue(2)`, `new Vector2(1, 2) + new Vector2(3, 4)` |
| `Events.Read`, `Save` | `foreach (var e in Events.Read("x"))`, `Save.Keys()` |

**Tried again on 26 Dec 2026**, the same way, with a build of 0.5.4 r791 with C#. Compile now:
`l.Where(a => a > 1).Sum()` and a `foreach` over a `Where` and `Select`, `p is { A: 3 }`, a
`record struct` made and read, `Stack<int>`. Refused still, each on its own line: `OrderBy`,
`GroupBy`, a `record` class, `==` between two record structs (its `op_Equality` is not
compiled, so the script is .NET's), `with`, a primary constructor of a class or a struct,
`new P { A = 4 }` of a struct whose `A` is `{ get; init; }`, `a is [1, 2]`, `??=`, `nameof`,
`List<int> l = [1, 2, 3];`, `yield` outside a coroutine, `catch (DivideByZeroException)`, `+=`
on a delegate, `Queue<int>`, `Vector2` and `Vector3`, a tuple in a tuple taken apart by a
`foreach`, `Events.Read`, `Net.State`. The site's table is held to the oracle's `kinds.txt` and
must-refuse corpus (`fusion` in `scripts/site_lib/claims.py`); a build fails when one changes sides.

Found while the example below was written: a tuple inside a tuple taken apart by a `foreach`
(`foreach (var ((x, y), n) in crowd)`) and a part's column handed on as a span
(`Sum(fly.Glow)`) do not compile either. `Task` is refused in every script (`CW111`); the
engine's own `Job` is what `async` returns (docs/guide/guides/csharp.md, "Jobs").

**All of it at once**: `docs/examples/fireflies-cs`, 135 lines in one file, which is shown at the
top of the site's Fusion page: classes behind an interface, a generic struct over
`INumber<T>`, tuples, switch patterns, a list of objects made each step, a dictionary keyed by
a tuple, a sort by a lambda, an exception of its own, a coroutine, `Vector128` by hand and
calls of the engine. With the same download:

- `frost check`: Fusion compiles all of it.
- `frost fusion inspect`: a module of 72,894 bytes; 2 of 6 loops over rows go four rows at a
  time, the one at line 65 by itself and the one at line 102 written by hand.
- `frost test --exported`: its 600 recorded steps come to the run checksum `b011ea60e7cc60e1`
  under .NET and as Fusion's machine code, from the start, after a reset and after seeks.
- The exported game holds no .NET; its library is 116,408 bytes.

Not measured: its speed, and nobody has judged its picture.

## Not done, in the order it should be

1. **The default.** A game Fusion compiles whole is Fusion's when asked; making it the
   default is `BY_DEFAULT`, once the open world's speed is measured beside its size.
   A mixed game's marked scripts are Fusion's only when asked. The columns are lent in
   place since 21 Dec 2026 ("A step runs over the world's own memory").
2. **Mixed games on a phone, and run in a browser.** A desktop export compiles a mixed
   game two ways ("Which games", "Mixed games"). A phone's is .NET's whole (two libraries
   in an app are built and signed two ways, not tried). The web's is written, asked for
   with `FROST_CSHARP_WEB=mixed`, and was not run in a browser ("Which games"). Per method is not planned ("Mixed
   games").
3. **What a call costs, and what is not asked yet.** Natively a call goes through the
   door's callback, with the world (nothing is copied back for it since 21 Dec 2026);
   calls answered as direct C calls with typed handles, and link-time optimisation across
   them (the spike: 60 million calls from 46 ms to 31 ms), are not done. What each call
   costs the host is counted ("What each call costs the host, counted, and made cheaper",
   21 Dec 2026): a call that crosses is 900 to 1,300 instructions there; the step's changes
   handed over and done after it are as much again as all its calls, on both routes. Not Fusion's yet: `Events.Read`, `Net.Host`, `Net.Join`, `Net.State` and `World.GetText`. A tape
   (`FROST_FUSION_TAPE`) does not keep the engine's answers, so the replay through another
   processor's library is no proof of a step that asks: the x86_64 gate holds only steps
   that ask nothing.
4. **Windows and Linux**, run and gated. Windows needs `LoadLibrary` in the one `unsafe`
   file and MSVC or clang-cl to take the C (wasm2c writes for both).
5. **Consoles.** The output is C11 with no runtime library, which is the reason to
   expect it to work; nobody has tried.
6. **A sweep of every four-row instruction on x86.** The gate holds what the six kept
   modules exercise. The simde finding says a per-instruction sweep on x86 (and a real
   x86 processor, not Rosetta) is worth doing before a game ships for x86.
7. **The kart racer's roots** (measured 9 Dec 2026 by the walk over its 90 files, 1,608
   methods: 1,101 compile, 1,068 before `StringBuilder`; 1,093 of them in one module of
   679,258 bytes that node takes). By first refusal: 99 at a `ref` given back into an
   object's array (design above, "A `ref` given back into an object's memory"), 88 at the
   `[State]` struct's `List<double>` (this keeps `Main.Step` out), 19 at a class's
   beginning that does not compile, 14 at `foreach`, 12 at a `HashSet<string>` in a static
   field. **A fault of the emitter's**: three methods of one of its classes compile by the
   walk and the module node is handed for them does not validate ("expected 0 elements on
   the stack for fallthru"): long chains of calls on a new object inside a list's
   initialiser. It was there before `StringBuilder` (six such methods then).

## Decision record

**The question**: how does a desktop or a phone run the module Fusion already writes
for the web?

**Chosen: wasm2c, then the platform's C compiler, at export.** Measured (above, and
the spike of 3 Dec 2026): the same bytes as node and .NET on six modules and two games;
as fast as V8's optimising compiler on the heavy step in place (266 against 293 ms) and
faster than both .NET compilers; 50 KB of library for a small game; nothing at run time
but the code itself: no JIT (so it is allowed on iOS and consoles), no runtime library,
no allocation. The cost: a C compiler on the exporting machine, 0.4 to 1 second an
export, and one `unsafe` file to call a library.

**Not chosen: our own machine-code emitter** (Fusion writing arm64 and x86_64 itself).
It would need no C compiler and no wasm2c. Not measured, because the work is of another
size: two instruction sets now and more later, a register allocator, and every object
format (Mach-O, ELF, PE) with each platform's rules for signing and loading, all of it
ours to keep correct to the bit. clang's `-O2` is what makes the measured numbers; a
first emitter of ours would be slower than it for a long time. It stays possible later:
the door's ABI does not care who made the code behind it.

**Not chosen: a WebAssembly runtime inside the player** (wasmtime, WAMR, wasm3 and
their kin). It would need nothing at export. Not measured here. A runtime that compiles
(a JIT) cannot run on iOS or a console at all; one that compiles ahead of time is this
route with a larger dependency; and any of them is megabytes in every player and a new
dependency to hold to the same-result rule, where today the player gains 16 KB.

**Not chosen: an interpreter** (in the player, over the module or the trees). It runs
everywhere and needs nothing at export. Not measured here; an interpreter is commonly
ten or more times slower than compiled code on loops like these, and the point of
Fusion is the step's speed. The spike did measure the nearest thing we have: the same
module one row at a time (no four-row loops) is 665 ms against 320 ms compiled, and that
is still compiled code.

**Kept beside it: .NET ahead of time**, for every game Fusion does not have whole and
every machine that cannot make the code. It is the fallback and it is not deprecated.

**What would change the decision**: a platform whose C compiler refuses wasm2c's C; a
same-result difference that neither flags nor the world's rule can close; or in-place
columns turning out to need more than a second ABI.
