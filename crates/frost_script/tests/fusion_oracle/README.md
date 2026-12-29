# Fusion's kept trees and independent oracle

The source of the move is `coldwave-checkpoint/fusion/prototype` (25 Nov 2026).
`sim.ir` and `sim2.ir` are its **early handwritten trees**, unchanged. They expose only
`Sim.Step`; they are not the missing walk-produced files used in the measurements.
The tests additionally restore Move as an entry and the export names in prototype
`run.sh`: that reproduces the published 587 and 1,042 bytes, 589 and 1,044 now that the stop
export is `frost_stopped` (two letters longer), and the published 600-step checksums.

`all.cs` and `RunAll.cs` are the prototype's sources. RunAll's column constructor was
adapted to main's generated three index lists and two row counts; its inputs and hash
algorithm are unchanged. `all.ir` is main's walk over `all.cs` and the generated library.
The four published .NET hashes in `harness.rs` still agree, verified on .NET 11 arm64.
`step.cs` exercises the game's door; `wide.cs` exercises vector pairs, mixed-width
truth masks and conversions. These two are new gate fixtures, not replacements for sim3.
Their trees, and all's, are held byte for byte to main's walk with the `dotnet` feature.
The supplied snapshot has no sim.cs, sim2.cs, sim3.cs or hail.ir. The recovered
`sim3.ir` comes from `prototype/try/sim3-mutant.ir`, restoring its single changed
constant from `0x3d4ccccc` to `0x3d4ccccd`. Evidence: the untouched prototype's
`--rust` output then matches its saved `oracle/sim3.printed.rs` byte for byte.
The prototype emits 4,683 bytes (four widened loops), and its 600-step checksum is
`dea9f340e84da7bd`, exactly the published result. This recovers the tree, not its
missing C# source; source-to-tree staleness is checked only for all/step/wide.

`modules.txt` is the FNV-1a of each entire WebAssembly module (plus byte count and number
of widened loops), measured with the **unchanged prototype executable** on these trees.
A change to those numbers requires review; the tests never update them.

The tests run with no external tool for parsing, encodings, folding, instruction bytes,
layout, entries, door signatures, descriptions, refusals and whole-module hashes.
`differ.mjs` runs when node is installed: four-row versus scalar, scalar versus calls,
then the independent Rust oracle. For sim/sim2 it restores Move as an entry in
memory for these comparisons too, exercising both measured entries. It compares 16 row counts, six fillings, five dt
values and three steps, including traps. NaN payload/sign differences are counted
separately, as in the original harness; other byte differences fail. `hashall.mjs`
compares the scalar module to the .NET hashes. `checksum.mjs` is the checksum portion
of prototype `run3.mjs`, with a selectable entry name and no timing loop.

`rust.rs` prints the original trees, without folding or the emitter's remainder helper.
`oracle.sh` compiles that print with rustc's wasm32-unknown-unknown target, which is a
core module directly loadable by node. The prototype used wasm32-wasip2 with a custom
linker to obtain a core module. The printer now escapes the early trees' dotted function
names as Rust identifiers while retaining their exported names. The generated pointer-entry wrapper is kept in `entry.rs.txt`, a text template
compiled only into that separate oracle module, so the engine unsafe-source scan
does not mistake generated text for engine code. This code is test-only.
Missing node, rustc/target or .NET prints a skip sentence. An available tool that fails
is a test failure. No installation, download, network or runtime dependency is added.

`walk.sh` compiles main's generator and four Fusion files using only SDK reference
assemblies; it runs no package restore. It asks MSBuild (evaluation only) what the SDK
defines for a script's project built in Release (`defined.txt`: `NET`, `NET5_0_OR_GREATER`
and the rest), and `Walk.cs` parses with those symbols, as the engine's Fusion export and
`frost`'s own compile do (`src/csharp/sdk.rs`'s `defined`). `Walk.cs` runs that
generator, the same walk and its unchanged refusals. The emitted code never uses the oracle or any compiler tool.

`bundle.cs` is a step that makes a bundle (a `ref struct` of two parts' columns and two
numbers) and hands it by `ref` to helpers; `RunBundle.cs` runs it under .NET and
`bundle.mjs` runs its module in node, each printing one hash of every column and of what
is kept after each step, which `harness.rs` holds equal. It has two parts, so a schema of
its own (`bundle-schema.txt`); `bundle.ir` is held to the walk byte for byte.

`lanes.cs` is what a loop four rows at a time takes beyond `wide.cs` (`if`s, methods folded
in with several `return`s, the lesser and the greater, rounding, sums, the counter as a
number, any start and end); `RunLanes.cs` runs it under .NET on `hashall.mjs`'s numbers
(which takes another script's entries as arguments), and `lanes.rs` holds the module four
rows at a time, one at a time and with nothing folded to .NET's lines. It is one of the
fixtures too, so `differ.mjs` and the machine code for both processors hold it; the Rust
printer does not (it has no rounding and no lesser or greater with no library). `rows.cs`
is the same for arrays and lists, call by call as `sure.cs` is held (`RunRows.cs`,
`rows.rs`): each loop says on its line which way it must go (`// four`, `// one: WHY`).

`stacks.cs` is `Stack<T>`, which is the trees' list used from its end (`Fusion.Stack.cs`):
a pool in an object's field, a static field's, one handed on, gone over and changed
meanwhile; `RunStacks.cs` and `stacks.rs` hold it to .NET call by call with each pass on
and off, as `sure.cs` is held.

`builders.cs` is `StringBuilder`, which is the trees' list of characters
(`Fusion.Builder.cs`): made three ways, every kind of thing appended, in an object's field,
in a static field from call to call, handed on, read and written by place, null, and
20,000 lines; `RunBuilders.cs` and `builders.rs` hold it to .NET the same way.

`native.c` and `words.mjs` are Fusion native's gate (docs/fusion-native.md): the same
module as machine code (wasm2c, this machine's C compiler, the export's own flags) and in
node, on the 480 runs of `differ.mjs`, one line an entry; `harness.rs` holds the two
equal on this processor and, on a Mac with Rosetta, on x86_64. A float that is not a
number is read as the one quiet not-a-number on both sides, the world's rule after a
step. `replay.c` plays a tape of a player's calls (`FROST_FUSION_TAPE`) through a library.
These need wasm2c 1.0.42 and a C compiler, and are skipped with a sentence without them.

`calls.cs` is a step that asks the engine (docs/fusion-native.md, "Calls into the
engine"); `calls.ir` is held to the walk byte for byte, and `calls.mjs` runs its module in
node with a stand-in for the engine that writes down every call (its number, line, numbers
and texts) and answers numbers made from the call's own: `calls.txt` keeps what it wrote,
reviewed against `dotnet/lib/*.cs` when it was first kept.

`rem.mjs` holds the engine's own remainder (`src/fusion/prelude.ir`), the one place
Fusion reads a float's bits, to answering a not-a-number for every not-a-number.

`heap.cs` and `RunHeap.cs` are the step's arena against .NET (docs/fusion-native.md, "The
step's arena"): every method makes arrays, lists, spans, objects or a seeded `Random` and
gives a whole number, which `heap.mjs` gets of Fusion's module in node and `RunHeap.cs` of
.NET, call by call; where .NET throws, Fusion must stop on the same line. `heap.ir` is held
to the walk byte for byte. `generic.cs` and `RunGeneric.cs` do the same for the script's own generics (one copy for
each list of types used) and `Dictionary` of `int`, `long` and `string` keys, with seeded
runs of adds, removes and clears that hold the order of going over one to .NET's;
`generic.ir` is held to the walk byte for byte. `refuse/` is the must-refuse corpus: one C# file for each thing
Fusion must refuse, its first line the refusal expected, word for word.

`kinds.txt` is the audit of kinds: every kind of operation the C# compiler has,
each once, as compiled (with a fixture method that has it), refused (with a file of
`refuse/` refused at one), never met in a script, or open (a finding). `Walk.cs --kinds`
prints what the fixtures and the corpus have, and the must-refuse test holds the file to it.

`sound.cs` and `RunSound.cs` are what an outside reading found Fusion to accept and compile
to another result than .NET's (docs/fusion-native.md, "Held to what C# says"), each now
.NET's: two types of one name, a call through a constraint on an object of a class below,
`is` of a generic class, a `byte` that wraps, what a call is given worked out before its
null check, its `ref`s and its `out`s, a `case` beside `default`, a constant that is not a
number, a loop whose end moves. `sound.ir` is held to the walk byte for byte.

`sound2.cs` and `RunSound2.cs` are what a second such reading found ("Held to
what C# says, again"): what a method wrote through a `ref`, an `out` or its own struct
before it threw, a place found before its value, taking apart into elements, a string's
`Equals` on none, and what a list asks of its items; `flow.mjs` runs its module, and
`sound2.ir` is held to the walk byte for byte. What that reading found and Fusion now
refuses is nine files of `refuse/`.

`more.cs` and `RunMore.cs` are more of the language against .NET (docs/fusion-native.md,
"More of the language"). Its methods hand the engine texts they make while they run, so
.NET's side runs the engine's own library for C# over a stand-in for the engine that
writes down each call's number, line and texts, and `more.mjs` is `heap.mjs` with the same
stand-in for Fusion's module: the two print the same line for a call, the texts included.
It also holds a parameter taken by `in`, `?.` and `?[]` as a value, patterns of a `T?`,
an assignment as a value, `IndexOf` and `Contains`, `foreach` over a string, a `throw`
given values, and `Quat` and `Ground.At` through the stand-in, which answers numbers made
of what it was handed. `more.ir` is held to the walk byte for byte.

`lib.cs` and `RunLib.cs` are .NET's library against .NET (docs/fusion-native.md, "The
library"): a list's, an array's, a set's and a string's methods and `System.Math`'s, each
the engine's own C# (`dotnet/lib/Fused*.cs`, `src/fusion/text/Text.cs`) compiled with the
script. One method for each thing and the lines .NET throws on, then the same on what a
seed draws: lists of many equal keys sorted by a key with a tag beside it, where each tag
lands being .NET's sort's own. `lib.ir` is held to the walk byte for byte. `Casing.cs`,
run by hand, prints the tables Text.cs changes a string's case by from the .NET it runs
on, with invariant globalization as `walk.sh` starts it (.NET's own table, the same on
every machine); `lib.rs` says when.

`virt.cs` and `RunVirt.cs` are classes above classes against .NET (docs/fusion-native.md,
"Classes above classes"): abstract, virtual and override methods and properties, the
script's interfaces, `base.`, and `is`, `as`, casts and type patterns, every call in node
and under .NET, stops on .NET's lines. `virt.ir` is held to the walk byte for byte.

`flow.cs` and `RunFlow.cs` are exceptions against .NET (docs/fusion-native.md,
"Exceptions"): `throw` with what it says, `try`, `catch`, `finally` and `using`, each call
in node (`flow.mjs`, which reads a stop's words out of the module's memory as a player
does, and stands in for the engine) and under .NET, which here says the line it throws on
and the words the engine's .NET host would report; `Walk.cs --run` compiles the runner
with its lines for that. `flow.ir` is held to the walk byte for byte.

`lift.cs` and `RunLift.cs` are functions inside methods and delegates against .NET
(docs/fusion-native.md, "Functions inside methods, and delegates"): what a function inside
reads and writes of the method around it, and lambdas, methods and functions inside given
as delegates, kept, handed on and called later. `lift.ir` is held to the walk byte for byte.

`reach.cs` and `RunReach.cs` are what the open world asked for next, against .NET
(docs/fusion-native.md, "Reach"): the engine's calls that give text back (a thing's text
field, an action's keys, an event's words), with `reach.mjs` the stand-in for the engine
on node's side that `RunReach.cs` is on .NET's, each answering text made of what it was
asked and writing down every call; and a number written with the culture named or with
digits that may be left out, one `char`'s case on every code unit, the infinities, tuples
widened, patterns that name what they matched, `text += more`, `params`, an object's
copy of itself, places read and written inside an expression, and an element counted
from the end. `reach.ir` is held to the walk byte for byte.

`table.cs` and `RunTable.cs` are a data file's table against .NET (docs/fusion-native.md,
"Data tables"): `Data.Get`, what a `Table` answers, a loader of a file's rows into static
fields that throws a `DataError` where a row is wrong, and a sorted set of strings.
`RunTable.cs` runs the engine's own library for C# over a stand-in for the engine and
`table.mjs` is the same stand-in for Fusion's module in node: both answer `Data.Get` from
`tables.txt`, the data files as the engine hands them to a script (its head says how it
is written), and write down every call. A stop's line is .NET's, and its words where it
says something. The numbers of `tables.txt` are held to the engine's own text of each by
a test of `src/csharp/tables.rs`. `table.ir` is held to the walk byte for byte.

`starts.cs` and `RunStarts.cs` are text compared with no rule named against .NET
(docs/fusion-native.md, "Text compared by culture"): `StartsWith`, `EndsWith`, `IndexOf`,
`LastIndexOf`, `CompareTo` and `string.Compare` of 51 texts each against each, and lists,
arrays and sorted sets of them in their own order. Every call gives .NET's number, the
code units' own, or stops on .NET's line for a text that is null. `starts.ir` is held to
the walk byte for byte. `StartsProof.cs` is the proof: compiled with the engine's
`Text.cs` and run under the oracle's .NET, which has invariant globalization as the
engine's has on every route (`walk.sh`), 87 million cases of three questions each.

`sets.cs` and `RunSets.cs` are a set of strings against .NET (docs/fusion-native.md,
"The library"): `HashSet<string>` as the engine's own `FusedStrings`, a string that is
null among its items, the order it is gone over after slots were freed and taken again,
and what 40 seeds draw. `sets.ir` is held to the walk byte for byte. A set of whole
numbers or of strings in a static field is held by a game of `frost_remote`'s
(`crates/frost_remote/tests/fusion/sets`), under .NET and as machine code.

Lists kept in the `[State]` struct (docs/fusion-native.md, "Lists in the kept struct")
are held the same way, by a game of `frost_remote`'s
(`crates/frost_remote/tests/fusion/lists`): a list of each of the five kinds of number,
a struct of numbers and a `uint`, under .NET and as machine code, the same world after
every step. `src/fusion/lists.rs` has a test of the trees alone, and
`refuse/kept-list-text.cs` is the kept list Fusion refuses, one of texts.

`refs.cs` and `RunRefs.cs` are `ref` beyond a caller's own local against .NET
(docs/fusion-native.md, "A `ref` to a place"): a method that gives back a `ref` to a row
of a column it chooses, a row and a static field handed by `ref`, a virtual method handed
the bundle. It is `bundle.cs`'s two parts and its hash after each step; `refs.mjs` is
`bundle.mjs` with the columns above the step's arena, since this step makes objects.
`refs.ir` is held to the walk byte for byte.

`linq.cs` and `RunLinq.cs` are queries (`System.Linq`), each the one loop it means
(`Fusion.Linq.cs`): 10,916 calls, 41 of which stop, under .NET and as the module, with every
pass and with none. How often and in which order a lambda is asked is part of the number.
`linq.ir` is held to the walk byte for byte.

`small.cs` and `RunSmall.cs` are three small things a game's loaders asked for, against
.NET: `LastIndexOf` of a `char`, `FindLastIndex` of a list and a list made of a list or
of an array. `small.ir` is held to the walk byte for byte.

## The count, held to the emitter

`Walk.dll --auto` says of each method of a game whether it compiled; `reach.rs` holds
that to the emitter. `camp.cs` is the gate's game (with `bundle-schema.txt`): every
method the walk says compiled is put into one module (`fusion::reach`), which node must
take, and each method it refuses is refused for the words after `// refused: ` on its
line. For a game that is not in this repository, by hand, from the repository's root
(`GAME` the folder of its C#, `SCHEMA` its parts as `schema.txt` writes them, `OUT` a
folder of your own; `FILES` the game's own scripts and nothing else, joined with `+`,
for the open world: `Game.cs` and what is under `game/`, not its tests or its lab):

```sh
bash crates/frost_script/tests/fusion_oracle/walk.sh "$OUT"
FILES=$( (echo Game.cs; cd "$GAME" && find game -name '*.cs' | sort) | sed "s|^|$GAME/|" | paste -sd+ -)
dotnet "$OUT/Walk.dll" "$(cat "$OUT/compiler.txt")" "$OUT/references.rsp" "$OUT/Coldwave.Generator.dll" \
    "$SCHEMA" "$FILES" "$OUT/game.ir" --auto --functions > "$OUT/verdicts.tsv"
FROST_REACH_TREES="$OUT/game.ir" FROST_REACH_VERDICTS="$OUT/verdicts.tsv" cargo test -p frost_script \
    --features dotnet --test fusion -- --ignored --nocapture a_game_s_count_by_the_walk_is_held_to_the_emitter
```

`--functions` adds each method's name in the trees to its line; `FROST_REACH_MODULE=PATH`
also writes the module there, for what its machine code costs (wasm2c, then the export's
flags in `src/csharp/machine.rs`). The test prints `N
methods; the walk says C compiled; H of those are in a module of B bytes that node
takes`, and before it one line for each method the walk says compiled that the emitter
does not take, or writes as what node refuses, with what was said: such a line is a fault
of the walk's or of the emitter's, never the game's. The open world (a 3D game in C#, outside this repository) on 6 Dec 2026: `832 methods;
the walk says 641 compiled; 641 of those are in a module of 1085876 bytes that node takes`. With
its loaders compiled, the same day: `832 methods; the walk says 699 compiled;
699 of those are in a module of 1435848 bytes that node takes`. With `StartsWith` and
`EndsWith` of a string, the same day: `832 methods; the walk says 758 compiled; 758 of
those are in a module of 1817275 bytes that node takes`. With sets of whole numbers in
static fields and sets of strings: `832 methods; the walk says 769 compiled; 769 of those
are in a module of 1882972 bytes that node takes`. With a `ref` to a place: `832 methods;
the walk says 788 compiled; 788 of those are in a module of 1997409 bytes that node takes`. With the three of
`small.cs`: `832 methods; the walk says 789 compiled; 789 of those are in a module of
2051680 bytes that node takes`. On 7 Dec 2026, with text compared by code units and no
stop for a character outside ASCII: `832 methods; the walk says 789 compiled; 789 of those
are in a module of 2004730 bytes that node takes`. On 8 Dec 2026, with two objects compared for being the
same one, `World.Spawn` of components made as the step runs, `List.FindAll`, what is kept
given a whole value and a field of it handed by `ref`, and a beginning that reads how long
another class's array is: `832 methods; the walk says 806 compiled; 806 of those are in a
module of 2346764 bytes that node takes`. With a method's own `StringBuilder`, the same day: `832
methods; the walk says 808 compiled; 808 of those are in a module of 2371072 bytes that
node takes`. With .NET's write buffer kept by the host (`catch (EngineError)` anywhere), a
virtual method's `ref` and `out`, an exception's constructor that hands its message on and
a `foreach` over `Concat`, a column's row handed by `ref` to what finds a thing, and a
public method that gives something back taken for the script's own, the same day: `832
methods; the walk says 826 compiled; 826 of those are in a module of 2603107 bytes that
node takes`. With `OnScene` a way in, one part under two names in a call and a local that names a
bundle's part: `832 methods; the walk says 827 compiled; 827 of those are in a module of
2669014 bytes that node takes`; the five left are `RulesProbe`'s reads of a float's bits and
what calls them (its `Run`, and `Game.Step`, which calls that). With a number's bits read by the engine's
rule on every route (`lib/NumberBits.cs`, pointed at by `Handles.cs`'s `Redirects`): `832
methods; the walk says 832 compiled; 832 of those are in a module of 2822125 bytes that node
takes`.
