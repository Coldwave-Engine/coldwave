# Measured results

Measured 2026-11-28 from base `2d0e47bb` plus these demos, on macOS arm64.
A shared, busy machine: one-minute load averages in these runs span 7.93–18.71.
CPU model and RAM queries were denied by the sandbox. These are single-run observations,
**not regression baselines**. No budgets changed. No GPU was available.

Builds: `cargo build --offline -p frost_cli --features dotnet -j 6` and the same with
`--release`, each requested through `nice -n 10`. The sandbox rejected the priority
change (`setpriority: Operation not permitted`); Cargo still ran. Debug uses the
repository's unoptimized engine/optimized dependency profile; release is ordinary
Cargo release, not `ship`. C# uses the installed .NET 11.0.100 SDK/runtime path,
not Native AOT. No dependency, package or artwork was downloaded.

## Throughput and step latency

`frost bench --json --warm 30 --steps 360` for the 2D demos, `--steps 900` for
pyramid. The warm-up is part of the total: 330 and 870 steps are timed.
Population is constant for Bunnymark measurements; boids keeps its recorded
gather pulse and pyramid its shot. Loading/C# compilation are outside step timing.
The separate profile runs use the same tuned project and recording.

| Demo / size | Debug steps/s | Debug median / p99 ms | Release steps/s | Release median / p99 ms |
| --- | ---: | ---: | ---: | ---: |
| bunnymark Luau: 100 | 2,594 | 0.384 / 0.411 | 10,773 | 0.092 / 0.109 |
| bunnymark Luau: 1,000 | 268 | 3.721 / 3.855 | 1,107 | 0.903 / 0.944 |
| bunnymark Luau: 5,000 | 54 | 18.605 / 19.208 | 220 | 4.519 / 5.062 |
| boids Luau: 64 | 1,325 | 0.568 / 2.078 | 4,797 | 0.203 / 0.279 |
| boids Luau: 256 | 250 | 3.028 / 13.142 | 664 | 1.095 / 3.658 |
| boids Luau: 1,024 | 39 | 17.712 / 97.102 | 79 | 7.958 / 32.201 |
| pyramid: 4 layers / 30 boxes | 11,039 | 0.063 / 0.450 | 72,352 | 0.004 / 0.064 |
| pyramid: 8 layers / 204 boxes | 1,875 | 0.079 / 4.999 | 8,395 | 0.011 / 0.960 |
| pyramid: 12 layers / 650 boxes | 449 | 0.259 / 12.671 | 1,329 | 0.033 / 3.260 |
| boids C#: 64 | 37,828 | 0.025 / 0.048 | 33,292 | 0.019 / 0.125 |
| boids C#: 256 | 5,903 | 0.123 / 0.433 | 5,253 | 0.132 / 0.532 |
| boids C#: 1,024 | 398 | 1.720 / 9.806 | 693 | 0.945 / 3.658 |

Steps/s is the inverse of the **mean step span**, not the inverse of the median.
Even with `--draw`, that field excludes drawing: inspect the `frame` span for
the combined cost. Nested spans overlap and must not be added together.

Bunnymark: the largest of the three tested populations below a 16.667 ms p99
full measured frame was **1,000 in debug and 5,000 in release, simulation only**.
Neither is a measured rendered 60 Hz capacity or the maximum sustainable count.
The runner reports this distinction itself. `frost bench --draw --steps 2 --warm 0
demos/bunnymark/game.toml` exited 2 with `E0201: no graphics adapter is available`.

## Where the time goes

| Largest size | Debug median ms | Release median ms |
| --- | ---: | ---: |
| bunnymark: `scripts` | 18.585 | 4.515 |
| boids: `scripts` | 17.673 | 7.955 |
| pyramid: `physics` | 0.238 | 0.030 |
| pyramid: `physics.sync` | 0.002 | 0.000 |
| pyramid: `physics.solve` | 0.002 | 0.001 |
| pyramid: `physics.write` | 0.226 | 0.028 |
| pyramid: `scripts` | 0.010 | 0.001 |
| boids C#: `scripts` | 1.689 | 0.944 |

The separate `profile.steps` captures locate the work:

- **Bunnymark:** at 5,000, release `step()` at `main.luau:21` took 1,515.549 ms
  over 330 steps; `each` at line 24 accounts for 125.580 ms of that. The script
  does four scalar reads and four scalar writes per rabbit per step, plus bounce
  arithmetic/random draws. The call boundary is
  [`api.rs`](../crates/frost_script/src/api.rs) (`get`/`set`, lines 638–667): entity
  conversion, component/field resolution, typed value conversion and a world write.
  At this baseline there was no Luau column update. The merged column path
  is measured separately below, on the same scalar and column algorithms. The
  present profiler does **not** time `get`/`set` individually, so these results do
  not establish how much of the remaining script time each call consumes.
- **Boids:** at 1,024, release `step()` at `main.luau:18` took 4,176.456 ms over
  330 steps; `each` at line 21 was only 26.757 ms. The remaining work includes the
  grid, neighbour traversal, arithmetic, allocation and scalar component access.
  The peak deterministic `script_work` is 469,815, identical in both builds,
  against Luau's 1,000,000-work-per-call limit. Raising density can reach that
  hard engine limit even on a faster CPU; the grid is not a guarantee of linear
  work. C# at the same 1,024-boid recording has a release median step of 0.945 ms
  and p99 of 3.658 ms, with the **same final world checksum**. It exercises the
  existing component-column path and a different language runtime; this comparison
  alone cannot separate VM execution from API-call overhead. Per-step C# scratch
  allocation also remains visible in its tails. The smaller C# release runs were
  not consistently faster than debug on this busy machine: do not infer a general
  build-speed ratio from them.
- **Pyramid:** at 650 boxes, the release profile totals are 643.130 ms physics:
  583.858 ms solve, 58.201 ms write and 0.099 ms sync over 870 steps. The debug
  equivalents are 1,942.894, 1,060.127, 869.703 and 2.576 ms. This separates the
  solver from the engine's bridge; synchronization is not the dominant cost here.
  `physics.write` includes
  [`Sim::write_back`](../crates/frost_physics/src/sim3d.rs) (line 486: visits every
  non-static body and reads Jolt motion, even when unchanged) and
  [`Sim::send_events`](../crates/frost_physics/src/sim3d/touch.rs) (line 66: preserves
  sleeping contacts, sorts and compares pairs). Even late resting frames retain
  that per-body/contact cost: median release solve is 0.001 ms versus write
  0.028 ms. An active-body/contact fast path is a concrete engine investigation,
  while preserving snapshot determinism and the existing sleeping-contact tests.
  The span combines both operations; their individual shares were not measured.
  During impacts the solver dominates: release solve p99 is 3.105 ms, write p99
  0.153 ms. A low median is not evidence that all 650 boxes collide that cheaply.

No render batching, GPU throughput or 3D-boid draw-cost conclusion is supported
by these runs. The renderer could not be opened. The existing shared-image quad
batch is exercised only when someone runs these demos with drawing enabled.

## Evidence and correctness

Raw `frost bench` JSON, the exact temporary project text, command, load average,
memory counters and (for Luau) separate `profile.steps` output:

- [Debug](results/debug.json), [release](results/release.json)
- [C# debug](results/csharp-debug.json), [C# release](results/csharp-release.json)

All nine Luau final-world checksums agree across debug and release. All three C#
boids sizes agree with Luau's final-world checksums in both builds. A benchmark's
final-world checksum is not a whole-run checksum; the small gate projects also
have whole-run checksums and checkpoints. The boids parity tool compares every
component at every step 0–360, including gather and reset; it passes. The independent
all-pairs seam test, population/speed/bounce assertions and pyramid rest check pass.
This is native evidence on one machine, not a cross-platform determinism claim.

## Reproduce and finish GPU verification

Run from the repository root. Both builds are possible entirely offline here.
Build one at a time; keep compilation and other heavy work out of timed runs.
The priority warning above is specific to this sandbox.

```sh
CARGO_NET_OFFLINE=true nice -n 10 cargo build --offline -p frost_cli --features dotnet -j 6
CARGO_NET_OFFLINE=true nice -n 10 cargo build --offline --release -p frost_cli --features dotnet -j 6
python3 demos/tools/measure.py --frost target/debug/frost --build debug --profile --out /tmp/demos-debug.json
python3 demos/tools/measure.py --frost target/release/frost --build release --profile --out /tmp/demos-release.json
python3 demos/tools/measure.py --frost target/debug/frost --build debug --demo boids --csharp --out /tmp/boids-csharp-debug.json
python3 demos/tools/measure.py --frost target/release/frost --build release --demo boids --csharp --out /tmp/boids-csharp-release.json
```

On a machine with a GPU, these are the exact remaining draw commands.
They test the same three sizes per demo without changing the gate projects:

```sh
python3 demos/tools/measure.py --frost target/debug/frost --build debug --draw --out /tmp/demos-draw-debug.json
python3 demos/tools/measure.py --frost target/release/frost --build release --draw --out /tmp/demos-draw-release.json
python3 demos/tools/measure.py --frost target/debug/frost --build debug --demo boids --csharp --draw --out /tmp/boids-csharp-draw-debug.json
python3 demos/tools/measure.py --frost target/release/frost --build release --demo boids --csharp --draw --out /tmp/boids-csharp-draw-release.json
FROST_CACHE=target/frost-cache target/debug/frost test --write demos
FROST_CACHE=target/frost-cache target/debug/frost dev demos/bunnymark/game.toml
FROST_CACHE=target/frost-cache target/debug/frost dev demos/boids/game.toml
FROST_CACHE=target/frost-cache target/debug/frost dev demos/pyramid/game.toml
```

Inspect the first pictures and the live framing/controls. No shot was captured or
replaced in this sandbox. `--draw` includes offscreen rendering/readback and is
not a substitute for checking presentation in a real window. Repeat measurements
on an idle machine; keep its raw numbers separate from this busy-machine sample.

## fast2 merge: scalar and column variants (sandbox numbers)

Measured 2026-11-28 on the merged `fast2` working tree (main `488d606a` plus
`fast` and the numeric-type integration fix), macOS arm64. **Sandbox CPU simulation
numbers**, no GPU, no browser, no rendered-FPS claim. One run per cell on a shared
machine; load averages range 4.60–6.36. Builds and measurements ran separately,
one command at a time. These observations are not regression baselines and are
not a controlled before/after comparison against the earlier main-only results.

Both versions retain the same simulation and random draw order. `columns.luau`
is a second script beside each unchanged `main.luau`; `columns.toml` plays it.
The measurement tool copies either variant into a temporary game as `main.luau`,
so script-state filenames do not affect the comparison. Bunnymark measurements
use a constant population; boids keeps its gather pulse. Each run is 360 steps,
including 30 warm-up steps. Each cell is **steps/s; median / p99 step ms**;
steps/s is the reciprocal of the mean step span.

| Build | Demo | Count | Scalar | Columns |
| --- | --- | ---: | ---: | ---: |
| debug | bunnymark | 100 | 2,711; 0.368 / 0.392 | 5,344; 0.186 / 0.199 |
| debug | bunnymark | 1,000 | 280; 3.559 / 3.713 | 608; 1.641 / 1.684 |
| debug | bunnymark | 5,000 | 56; 17.828 / 21.338 | 119; 8.202 / 9.748 |
| debug | boids | 64 | 1,869; 0.524 / 0.618 | 2,194; 0.449 / 0.566 |
| debug | boids | 256 | 340; 2.389 / 5.590 | 404; 1.929 / 5.288 |
| debug | boids | 1,024 | 51; 13.900 / 45.968 | 56; 12.005 / 41.096 |
| release | bunnymark | 100 | 9,381; 0.098 / 0.173 | 18,253; 0.053 / 0.076 |
| release | bunnymark | 1,000 | 1,184; 0.841 / 0.897 | 2,039; 0.490 / 0.532 |
| release | bunnymark | 5,000 | 233; 4.288 / 4.409 | 410; 2.431 / 2.590 |
| release | boids | 64 | 5,025; 0.191 / 0.262 | 5,554; 0.172 / 0.240 |
| release | boids | 256 | 691; 1.031 / 3.504 | 735; 0.938 / 3.491 |
| release | boids | 1,024 | 80; 7.637 / 32.776 | 83; 7.165 / 32.411 |

All six measured final-world checksums match across scalar/column and debug/release.
`python3 demos/tools/columns.py` also holds the default recorded whole-run sums
(Bunnymark `58bc179729535695`, boids `a2245aefd06c65de`) and compares every live
step 0–360, including additions/gather, snapshot restore, script reload and reset.
The standalone `columns.toml` projects have no accepted replay or shots; the tool
uses temporary games to compare against the scalar recording without changing it.
No kept shot or accepted replay was replaced. GPU comparison remains unmeasured.

The debug build uses the repository's normal unoptimized engine/optimized dependency
profile, with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0`
to reduce build artifacts. Release is ordinary Cargo release, not `ship`. Neither
build enables dotnet. All builds were offline with six jobs, requested through
`nice -n 10`; this sandbox denies the priority adjustment. Raw reports include
commands, temporary project text, load, work counters, script heap readings and
checksums. No allocation-free or zero-copy claim is made: columns are copied buffers.

Reproduce sequentially from the repository root (no Cargo alongside measurements):

```sh
export CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=6
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
nice -n 10 cargo build --offline -p frost_cli -j 6
nice -n 10 cargo build --offline --release -p frost_cli -j 6
python3 demos/tools/columns.py --frost target/debug/frost
python3 demos/tools/columns.py --frost target/release/frost
for build in debug release; do
  for demo in bunnymark boids; do
    python3 demos/tools/measure.py --frost "target/$build/frost" --build "$build" --demo "$demo" --out "target/fast2/$build-$demo-scalar.json"
    python3 demos/tools/measure.py --frost "target/$build/frost" --build "$build" --demo "$demo" --columns --out "target/fast2/$build-$demo-columns.json"
  done
done
```

Raw measurements:

- [debug bunnymark scalar](results/fast2-debug-bunnymark-scalar.json)
- [debug bunnymark columns](results/fast2-debug-bunnymark-columns.json)
- [debug boids scalar](results/fast2-debug-boids-scalar.json)
- [debug boids columns](results/fast2-debug-boids-columns.json)
- [release bunnymark scalar](results/fast2-release-bunnymark-scalar.json)
- [release bunnymark columns](results/fast2-release-bunnymark-columns.json)
- [release boids scalar](results/fast2-release-boids-scalar.json)
- [release boids columns](results/fast2-release-boids-columns.json)

On a GPU machine, repeat the measurement commands with `--draw`, saving separate
reports; check both live column projects with `frost dev`. For native/WebGL2/WebGPU
checksum and picture parity of both column demos, with Emscripten and Chrome:

```sh
FROST_WEB_TESTS=1 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=6 nice -n 10 cargo test --offline -p frost_cli --test web column_demos_match_natively_and_in_both_web_builds -j 6 -- --test-threads=1 --nocapture
```

That test compares fresh temporary captures, never rewrites a kept shot. Existing
kept fixture/demo shots are checked separately with `frost test fixtures demos`;
stop and report any difference, without `--write` or `--write-shots`.
