# Boids

A flock with separation, alignment and cohesion. Hold Space or the left mouse
button to draw it towards the centre; release to let it spread. R starts a fresh
flock. The world wraps at both edges. The small arrow picture is original and is
recreated by `python3 demos/tools/art.py` with no image package.

```sh
frost dev demos/boids/game.toml
frost run --headless --steps 360 --set tuning.count=1024 demos/boids/game.toml
frost test demos/boids
frost bench --steps 360 --warm 30 demos/boids/game.toml
```

`count` selects 1–2,048 boids on load/reset; the default is 64. The gate records
360 steps, including 60 steps gathering. There is no physics subsystem. Positions
and velocities live in components; the uniform grid is scratch rebuilt every step.
Reloading or restoring does not retain a hidden flock in script-local variables.

The grid has 24 x 12 cells of width 40, the neighbour radius. Each boid visits
exactly nine wrapping cells, walks their linked lists in a fixed order, and tests
squared distance. Separation acts within 12 units, alignment averages neighbours'
velocities, and cohesion averages their offsets using the shortest wrapping
vector. Acceleration is capped per axis at 180, speed at 100. All new velocities
read the same start-of-step arrays; one boid never sees another's half-updated state.
The grid reduces search area, but increasing count in this fixed area also increases
density: this is not a constant-density linear-scaling claim. Dense flocks can
still approach quadratic work and the Luau instruction limit.

`csharp.toml` plays the same game using `main.cs`, with C# component columns.
Initialization draws random numbers in the same order. Arithmetic uses double
intermediates and rounds at component writes in both languages. C# arrays are
per-step scratch, so deferred spawning and restoration cannot retain stale data.
The full-run checksums match, and the parity tool compares **every component of
every entity at each step**, plus the whole-world checksum, including the gather
pulse and a reset at step 250.

```sh
CARGO_NET_OFFLINE=true nice -n 10 cargo build --offline -p frost_cli --features dotnet -j 6
frost dev demos/boids/csharp.toml
python3 demos/tools/parity.py --frost target/debug/frost
frost test --restore demos/boids
python3 demos/tools/measure.py --frost target/release/frost --build release \
  --demo boids --csharp --out /tmp/boids-csharp.json
python3 demos/tools/measure.py --frost target/release/frost --build release \
  --demo boids --draw --out /tmp/boids-draw.json
```

C# requires the locally installed .NET SDK and `frost`'s `dotnet` feature; normal
builds skip that project explicitly. Nothing downloads packages. A 3D variant is
not included: this sandbox cannot measure the renderer, so a cheap 3D draw path
has not been established here. The 2D benchmark keeps neighbour cost separate
from 3D rendering costs.

See [the results](../RESULTS.md): 64, 256 and 1,024 boids, in both builds and both
languages. Report simulation throughput separately from drawing. The ordinary
boids picture is declared but untaken because this sandbox has no GPU.

Column access variant: `frost dev demos/boids/columns.toml`.
`main.luau` and `game.toml` keep the scalar version. Both use the same
algorithm, random draw order and recording. `python3 demos/tools/columns.py`
compares every step, restore and reset under the same `main.luau` name,
so the script state key does not change the checksum. For timings use
`demos/tools/measure.py --demo boids --columns`; see [results](../RESULTS.md).
