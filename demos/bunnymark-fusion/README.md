# Bunnymark in Fusion

`game.toml` keeps the rules and starting state of `demos/bunnymark`, with motion in the
`[FusionCompile]` column loop in `motion.cs`. `setup.luau` handles input, spawning, the
counter, and seeded floor kicks. Hold Space or click to add; R resets.

The scalar copy (`scalar.toml`, `scalar.luau`, `scalar-scene.toml`) is `demos/bunnymark`'s
game, scene and script, with its reset file name adjusted, its kept replay numbers left out,
and the starting count's range raised to 100,000 for measurements. The art is
`demos/bunnymark`'s generated 12×16 bunny.

```sh
frost dev demos/bunnymark-fusion/game.toml
frost export web demos/bunnymark-fusion/game.toml --out /tmp/bunnymark-fusion-web
frost play /tmp/bunnymark-fusion-web --port 8081
```

Build `frost` with `--features dotnet` for those commands. Export also needs the
Emscripten SDK and `wasm32-unknown-emscripten` target, as every web export does.

Fusion cannot call the engine's random source, read input or spawn. The Luau pass
predicts which bunnies hit the floor, drawing exactly the original random numbers
in the original order. It stores the kick as a double. Fusion then uses the original
double arithmetic and rounds only when writing float columns. The 360-step test
compares every position, velocity and the random state against the scalar copy.
The whole-world checksum is **different**: the extra kick field and control
component, and the different script names/state keys, are part of the world.
This is a mixed Luau/Fusion game, not a claim that all Bunnymark runs in Fusion.

For measurements and exact commands see [RESULTS-fusion](../RESULTS-fusion.md).
Boids is not ported: its arrays/grid scratch and input calls need a design beyond
this export connection. No substitute flock with different rules is included.
