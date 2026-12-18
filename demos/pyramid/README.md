# Pyramid

A square pyramid of boxes, and a heavy ball to knock it down. Let it settle, press
Space or the left mouse button to launch, and R to rebuild. The count shows boxes
that have fallen at least half a metre from their starting height. Repeated presses
replace the previous ball; holding the button fires just once.

```sh
frost dev demos/pyramid/game.toml
frost run --headless --steps 360 --set tuning.layers=12 demos/pyramid/game.toml
frost run --headless --steps 900 --state demos/pyramid/game.toml
frost test demos/pyramid
frost bench --steps 900 --warm 30 demos/pyramid/game.toml
```

`layers` selects 1–16 layers on load/reset. A square stack has
`N * (N + 1) * (2 * N + 1) / 6` boxes: 4, 8 and 12 layers mean 30, 204 and 650 boxes.
The floor is a static collider, and the projectile adds one dynamic sphere.
`speed` sets launch speed (5–60 metres/second, default 26). All visible geometry
comes from the engine's `box` and `sphere`; no models or textures are downloaded.
The camera moves back for larger stacks.

Jolt handles gravity, contacts, stacking, impacts and sleeping. One world unit is
one metre. The boxes have damping 0.15, the ball 1.5; the ball is a continuous
collision (`bullet`) body with twelve times the density. The script never rewrites
resting transforms or velocities. Its score poll is read-only and happens twice
per second. Shadows are off to isolate the baseline mesh and physics workload.

The small gate replay launches at step 120, then runs through step 900. It knocks
down 13 of the 30 boxes. `python3 demos/tools/check.py` checks that the 31 dynamic
bodies have zero linear/angular velocities and identical transforms at steps 600
and 900. Jolt's sleep flag is not exposed by the public game protocol: these are
observed rest checks, not a claimed read of that flag. `frost test --restore` also
checks replay after snapshots, including the physics state.

```sh
python3 demos/tools/measure.py --frost target/debug/frost --build debug \
  --demo pyramid --profile --out /tmp/pyramid-debug.json
python3 demos/tools/measure.py --frost target/release/frost --build release \
  --demo pyramid --draw --out /tmp/pyramid-draw.json
```

The 900-step benchmark includes stack settling, the shot and its aftermath;
30 warm-up steps are excluded. It is not a benchmark of all bodies awake for the
whole interval. Read `physics.sync`, `physics.solve` and `physics.write` separately,
and inspect the impact spike and late resting steps with `profile.steps`.
See [the measured results](../RESULTS.md) for numbers and limitations.

Shots `stack` (100), `impact` (150) and `settled` (900) are declared and untaken.
On a machine with a GPU, capture their first pictures with
`frost test --write demos/pyramid/game.toml`; inspect them before accepting them.
That command never replaces an existing kept picture.
