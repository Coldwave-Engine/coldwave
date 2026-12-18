# Fusion: Bunnymark measurements

28 November 2026, macOS arm64; Node 26.5.1, .NET SDK 11.0.100.
CPU-model and memory queries were denied by the sandbox. Native one-minute load
averages ranged from 5.64 to 6.72; Node started at 9.90. Other work shared
this machine. Builds requested `nice -n 10`; the sandbox refused priority adjustment.
Measurements ran at default priority.
These are one-run measurements under load, not an idle-machine performance gate.

360 fixed steps at 60 Hz, first 30 samples discarded, median / p99 milliseconds.
No rendering, sound playback or checksum calculation is inside the timed region.
Initial population is fixed: the temporary benchmark copies omit interactive add
input. Spawn/setup and compilation are outside the timer. Every requested run finished.

| Things | Luau scalar: engine step | Luau columns | C# on .NET + Luau kicks: engine step | Fusion under Node + JS kicks | Fusion door alone |
| ---: | ---: | --- | ---: | ---: | ---: |
| 1,000 | 0.891 / 0.995 | not run: absent on this branch | 0.392 / 0.451 | 0.016 / 0.186 | 0.004 / 0.027 |
| 5,000 | 4.473 / 4.773 | not run: absent on this branch | 1.994 / 2.127 | 0.037 / 0.667 | 0.012 / 0.080 |
| 20,000 | 17.737 / 18.528 | not run: absent on this branch | 7.956 / 8.290 | 0.146 / 1.962 | 0.048 / 1.072 |
| 100,000 | 90.601 / 103.281 | not run: absent on this branch | 39.774 / 43.145 | 0.775 / 5.090 | 0.257 / 0.729 |

The two engine columns time `Session::step_recorded` in a release Rust build.
C# uses the existing hosted compilation setting (debug-friendly, unoptimized IL),
with `DOTNET_TieredCompilation=0`. This is not Native AOT or optimized C# evidence.
The Node column is a simulation harness around the actual exported module and page
door: JavaScript reproduces the Luau companion's SplitMix64 draws and floor-kick
preparation. It includes that work, but has no Rust world, scheduler, Luau boundary,
change tracking, input processing, or state storage. The last column excludes even
kick preparation. **Do not divide these columns to claim an end-to-end browser
speed-up.** Browser player timing and rendered FPS are **not run** (no Emscripten).

The demo module measured 883 bytes, with zero widened loops: it uses joins and
double intermediates to preserve Bunnymark's rules. The emitter has SIMD support;
no SIMD gain is claimed for this game. The .NET port improves the measured native
engine step, while its Luau random-preparation pass remains a substantial cost.

Reproduce from the repository root (one Cargo command at a time):

```sh
nice -n 10 cargo build --offline -j 6 --release -p frost_remote --example fusion_bench --no-default-features --features dotnet,render,anim,wgpu
CARGO_NET_OFFLINE=true DOTNET_TieredCompilation=0 python3 demos/bunnymark-fusion/measure.py
for n in 1000 5000 20000 100000; do
  node --no-liftoff demos/bunnymark-fusion/node-bench.mjs /tmp/bunnymark-fusion-module "$n"
done
nice -n 10 cargo test --offline -j 6 -p frost_remote --features dotnet --lib session::fusion -- --nocapture
```

`--no-liftoff` uses V8's optimizing Wasm compiler from the first call. Compilation
is outside the timer. Results include one warmup/run per population, not the best
of repeated attempts. Raw native results are written by `measure.py` to
`/tmp/fusion-measurements.json`; Node prints its JSON, including the motion hash
and final random-source state. The sandbox run also kept that output in
`/tmp/fusion-node-measurements.json`.

Correctness: the recorded fixture holds every complete world at steps 0–60 equal
under .NET and the emitted module. The demo test compares every position, velocity
and random state with the copied original over 360 steps, and validates the Node
benchmark's motion hash and random state against a fixed-population scalar run.
The demo's whole-world checksum differs from the Luau original: helper schema
and script/state names differ. Native engine checksums at 360 steps are:

- 1,000: scalar `1df4c019a675676e`, Fusion class on .NET `e28841a6de2e49ba`.
- 5,000: scalar `052b96c3029c8041`, Fusion class on .NET `15e3c5028e223112`.
- 20,000: scalar `f6e704789eccebd5`, Fusion class on .NET `d0253c77d05505de`.
- 100,000: scalar `c55f5f05f0221476`, Fusion class on .NET `78c389d3d442aa84`.

Copied from the unmerged `demos` branch: Bunnymark's scripts/project/scene and
generated bunny PNG, with changes described in its README. Boids was not ported:
its grid arrays and hosted input calls are outside this Fusion export connection.
No Luau column API exists on this branch, so that requested measurement is not run.
