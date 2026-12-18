# Coldwave demos

Small playable workloads for judging an engine, with deterministic recordings and
repeatable measurements. They use Coldwave's own shapes and original tiny PNGs
made with Python's standard library. Each folder is a complete game.

The numbers below are **release simulation throughput on this busy macOS arm64
machine**, with no graphics adapter. They are not FPS claims or performance budgets.
[RESULTS.md](RESULTS.md) has debug and release results at three sizes, p99s,
profile evidence and raw JSON. Re-measure on an idle machine before comparing engines.

| Demo | What it stresses | Observed headline | Play |
| --- | --- | --- | --- |
| [Bunnymark](bunnymark/README.md) | Moving sprites, Luau calls; batching/fill when drawn | 5,000 sprites: 220 steps/s, p99 5.062 ms; rendered 60 Hz unmeasured | `frost dev demos/bunnymark/game.toml` |
| [Boids](boids/README.md) | Uniform-grid neighbours, separation/alignment/cohesion; Luau and C# | 1,024 Luau boids: 79 steps/s, p99 32.201 ms | `frost dev demos/boids/game.toml` |
| [Pyramid](pyramid/README.md) | Jolt stacking, impact, resting bodies; built-in 3D meshes | 650 boxes: 1,329 steps/s over settle/impact/rest, p99 3.260 ms | `frost dev demos/pyramid/game.toml` |
| Cornell Box | **Reserved — not built here** | — | — |
| Damaged Helmet | **Reserved — not built here** | — | — |
| A Beautiful Game | **Reserved — not built here** | — | — |
| Sponza | **Reserved — not built here** | — | — |
| Bistro | **Reserved — not built here** | — | — |

Space or the left mouse button adds sprites, gathers the flock or launches the
ball; R resets. Edit `[tuning]` or pass `--set tuning.count=N` (pyramid:
`--set tuning.layers=N`) to `frost run`. For live play, edit the tuning value in the project or use
`tuning.set` over the protocol and reset. Neither dev nor bench has `--set`;
`tools/measure.py` makes temporary tuned project copies and calls `frost bench`.

```sh
frost test demos
frost test --restore demos
python3 demos/tools/check.py --frost target/debug/frost
python3 demos/tools/parity.py --frost target/debug/frost  # build with --features dotnet
python3 demos/tools/measure.py --frost target/debug/frost --build debug \
  --profile --out /tmp/demos-debug.json
python3 demos/tools/measure.py --frost target/release/frost --build release \
  --profile --out /tmp/demos-release.json
```

The default gate runs are deliberately small: 100 rabbits plus 50 added, 64 boids,
and a four-layer pyramid of 30 boxes. The games stage of `scripts/verify` runs
`frost test fixtures demos`. C# is explicitly skipped by `frost` builds without
`dotnet`; its project has its own replay and is tested by a build with that feature.
The C# gate stage also runs the step-by-step boids parity check.
No budget was added or changed.

All six shot declarations (including the C# boids view) are untaken in this
sandbox. On a GPU machine, run `frost test --write demos` once and inspect the first
pictures; it will not replace kept pictures. For actual rendering measurements,
run the `--draw` commands in [RESULTS.md](RESULTS.md), then check the live window.
