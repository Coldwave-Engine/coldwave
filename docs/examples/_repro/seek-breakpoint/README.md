# Repro: game.seek plays through a breakpoint without stopping

Engine main `ea54e119`, macOS arm64, `target/debug/ven`. Run `./run.sh` in this folder.

The script's line 6 runs on every step of the recording (`go` is held for 120 steps).
`run.sh` attaches the debugger, sets a breakpoint on line 6, and asks `game.seek {step: 60}`.

**Expected.** One of these, and the declaration saying which:
- the seek stops at line 6 on step 1, as `game.step` does, answering with `stopped`; or
- `frost protocol game.seek` says that a seek does not stop at breakpoints.

**Seen.**
- `game.seek` answers `{"step":60, "replayed":60, "started":"here", ...}`.
- `debug.state` then says `"state":"running", "stops":0`: line 6 ran 60 times and nothing stopped.
- The next `game.step {steps: 10}` stops at once: `"stopped":{"file":"main.luau","line":6,"reason":"breakpoint"}` at step 61.
- A second point: `frost protocol game.seek` says the game "is loaded whenever ... a
  debugger is attached", yet this seek answers `"started":"here"`, not `"load"`.

**Why it matters.** The docs teach "seek to the step, then debug". Today the debugging
guide and the debug recipe use `game.step` to reach a breakpoint and make no claim about seek.
