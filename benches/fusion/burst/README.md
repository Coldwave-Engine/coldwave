# Fusion, plain C and Unity's Burst on the same kernels

The comparison of 21 Dec 2026 (docs/fusion-native.md, "Against C and Burst"),
kept so that anyone with Unity can take it again. What it says is read there; this page is
how it is taken.

## The clean-room rule

Nothing of Unity's or Burst's source or package code is opened, read, searched or
decompiled, here or to make this (DISCIPLINE.md, section 9). What is used: Unity's public
manual, Unity run as a user, and our own C# written against the public API. Only the
machine code Burst makes of **our own** kernels may be read, and not of `table` and
`text`, which are mostly Unity's containers once compiled. Nothing of Unity's is in this
folder: no package, no `Library`, no project settings, no built player. Unity makes those
again when it opens `unity/`.

## What is here

| File | What it is |
| --- | --- |
| `unity/Assets/Bench/Kernels.cs` | the eleven kernels of `benches/fusion` on Unity's public containers: the same arithmetic in the same order. `Vector128<float>` is `float4`. Two are another algorithm, because Burst refuses the C#: `table` uses `NativeHashMap<int, int>` for `Dictionary<int, int>`, `text` uses `NativeText` for `StringBuilder` and `"row " + i` |
| `unity/Assets/Bench/Bench.cs` | the player: steps every kernel on every route, times and counts each step, hashes every output |
| `unity/Assets/Editor/BenchBuild.cs` | builds the player in batch mode: macOS arm64, IL2CPP release, Burst ahead of time |
| `unity/Packages/manifest.json` | the three packages asked for (Burst 2.0.0, Collections 6.7.0, Mathematics 1.4.0; Unity 6000.7.0f1 was the editor) |
| `cref.c` | the C: `../ceiling.c` as it is, stepped, counted and hashed the way `Bench.cs` does it. `scripts/fusion-bench` counts its ceiling with it too |
| `bench` | the driver: `jobs`, `build`, `measure`, `report`, `compare` |

## To take it again

```sh
# Fusion's side: each kernel exported alone, its tape and its library (about 3 GB)
scripts/fusion-bench --only fusion,door --plays 200
# the player (about 2 minutes); UNITY is the editor's program, yours
UNITY=/Applications/Unity/Hub/Editor/6000.7.0f1/Unity.app/Contents/MacOS/Unity benches/fusion/burst/bench build
# five rounds of C, Fusion and the player in turn, then the tables and the outputs
benches/fusion/burst/bench measure --wait-minutes 120
benches/fusion/burst/bench report
benches/fusion/burst/bench compare
```

`bench measure` without a built player measures C and Fusion alone and leaves Burst's
columns empty. Everything written goes under `target/burst-bench`.

## The method

- **Rows.** 100,000, laid out by `../setup.luau`'s rule on every route.
- **Routes.** Each kernel as a Burst `IJob` (`job.Run()` on the main thread,
  `OptimizeFor.Performance`) in FloatMode Default, Strict, Fast and Deterministic, and as
  plain IL2CPP with no Burst; the C at `-O3 -ffp-contract=off -fno-fast-math`; Fusion's
  step alone, the kept C of the kernel's export replayed from its tape 200 times
  (`crates/frost_script/tests/fusion_oracle/replay.c`): no world, no copies.
- **Instructions retired.** The process's count (`proc_pid_rusage`), read around each
  step, a read's own cost taken off. C and Burst: the least step of steps 100 to 399.
  Fusion: the replay's number over its tape of 12 steps. A busy machine does not move it.
- **Time.** The median step after the first 30, the routes in turn within a round, the
  median of the rounds. `measure` waits for a load average under `--most-load` (6) for as
  long as `--wait-minutes` says and writes down whether it got it.
- **Outputs.** Every output array hashed after 400 steps (FNV-1a) and held to C's by
  `compare`, which fails if any route but Burst's Fast differs. Fusion's outputs are held
  another way: every replay must leave the bytes its tape kept, and `scripts/fusion-bench`
  holds the world's checksum under Fusion to .NET's.

## What it does not say

One thread on both sides. arm64 only. Burst's Deterministic mode is held to C on the
machine that ran it, not across platforms. A time taken on a shared machine is rough: read
the instructions.
