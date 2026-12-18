# C# calls

Run `scripts/csharp-interop` from the checkout. It builds offline, runs three fresh
processes per language and exports the C# game for desktop NativeAOT. `--rounds N`
changes the number of processes; `--debug` measures a dev build; `--jit-only` leaves
out the export when its SDK package is unavailable. No package is downloaded.

Each step does 8,192 operations of one kind. The script's step count selects six
blocks of 120 steps. The first 20 steps of each block warm that loop; the tool prints
the median of the remaining 100 step times divided by 8,192. The clock surrounds the
whole step, including deferred writes, state storage and the loop. It is not a timer
around an isolated crossing. The `World.Find` used once per step is included. Each
result is kept in state or a column, so the loop's answer remains observable.

The column loop walks the scene's one-row Transform column 8,192 times. Luau has no
lent column API: its last line explicitly measures a get/set walk instead. Their
other five loops make the same calls, with the same arguments.

`csharp.runtime.start` plus `csharp.runtime.load` measures CoreCLR startup and loading
the first compiled script; it excludes running the SDK compiler. `csharp.runtime.native`
measures opening and binding the exported NativeAOT library. The first-step line
includes the first Get loop. The NativeAOT runner loads the export's exact library
through the player's Session loader, without opening a window. This also works on a
machine without a graphics adapter; it is not a measurement of window startup.

For sampling just the Get block, use an installed profiler around:

```
samply record --save-only -o get.json.gz target/release/frost run --headless --steps 120 benches/csharp-interop/game.toml
```

Keep the machine, build profile, SDK version and full output with a comparison.
Do not infer a crossing's time by subtracting unrelated loop medians, or assign
percentages to functions the profiler could not resolve.
