# Profiling and optimisation: true numbers, always on, and changes proved safe

Status: design, written for review before the first slice was built.

An agent that drives a game should be able to ask "why was that frame slow?" and get a precise,
true answer. The engine should always be measuring, cheaply, so a spike is caught as it happens.
An agent should also be able to make a game faster and *prove* two things: that it is faster, and
that the game is unchanged.

Coldwave's simulation is deterministic: a recording replays to the same checksum, step for step.
Most of this design is built on that, because it is what no general-purpose profiler has. Section 3
describes those capabilities. Sections 2 and 4 cover the plumbing they need.

## 1. What exists, and what is wrong with it

`frost_profile` (layer 1) already does most of continuous CPU profiling:

- **Spans and counters:**
  - The spans are `span`, `span_of`, and `span_at` (a script's `FILE:LINE`), nested into a tree
    per thread.
  - A span costs about 70 ns in a release build on an M4 Max.
- **Frame ring:** the last 600 frames, read by `profile.frames` (the median and longest of each
  span).
- **Step rings:**
  - Every span and counter of each step, for the last 3,600 steps (a minute).
  - Each step's time, for 216,000 steps (an hour).
  - The 16 slowest steps keep their record however old.
  - These are read by `profile.steps` and `profile.frame {step}`.
- **`script_work`:** the Luau interrupt count (`frost_script/src/budget.rs`). It is a
  *deterministic* measure of script work, the same on every machine and every run.
- **`frost bench`:** median, p99, and worst for each span over a recorded run. `--check` holds the
  results to the `perf.*` keys in `budgets.toml`.
- **Change tests:** copies (`copy.make`) and `change.test {says, copy}`. Together they already test
  a change against the recorded run, both its checksum and its pictures.

What is wrong (the Bistro REPORT.md gap 11, and more):

1. **No GPU time.**
   - `gpu.submit` times only the recording of commands and handing them over. The GPU then works
     later, pipelined.
   - So `frost bench --draw` read 2–5 ms where the real cost was 10–40 ms.
   - `render.passes`' `cpu_ms` has the same blind spot.
2. **No true frame time.**
   - Off-screen, nothing waits for the GPU.
   - In a window, nothing counts missed vsyncs.
3. **Missing counters:**
   - Triangles.
   - Lights used and lights left out. The renderer has a cap, `frost_gfx::LIGHTS` = 16.
   - Resident texture and buffer bytes.
   - Frustum culling.
   - Allocations.
4. **Spikes are kept only as "the 16 slowest steps".** A frame made slow by the GPU, the present,
   or the OS is not kept. Nothing keeps the frames around a spike.
5. **No flame graph.** There is a tree per step, but nothing aggregates it over a stretch of the
   game. Nothing diffs it between two runs. Nothing samples inside a script function, below the
   engine calls it makes.
6. **Answers are tables, not explanations.** No command says what to change, or proves that a
   change helped.
7. **Phones and the web keep nothing.** An exported player never calls `end_frame`. A
   `frost dev --web` tab's messages are dropped.

The design adds no crate. It adds no dependency except one optional one, named in section 4.3,
which needs a maintainer's yes.

## 2. True numbers

### 2.1 GPU time per render pass (`frost_gfx`, wgpu backend)

**How it works:**

- The engine asks for `wgpu::Features::TIMESTAMP_QUERY` only when the adapter offers it.
  Timestamps at pass boundaries are enough: the render graph's unit is a pass, and Apple GPUs do
  not support timestamps inside a pass.
- Every pass gets `RenderPassTimestampWrites` into one `QuerySet` per frame. Shadow passes and the
  atlas pass are included.
- The query set is resolved, then copied into one of three map-readable buffers used in rotation.
- At the start of the next frame, `poll(Poll)` reads whichever buffers have finished mapping.
  **It never waits.**
- The timings arrive 1–3 frames late and are filed under the frame that *submitted* the work.
  When all three buffers are still busy, the frame gets `gpu: null`.
- A frame's GPU time runs from the first pass's beginning to the last pass's end, so it includes
  the gaps between passes. Each pass is also reported, by its graph name.
- `frost_profile` takes plain nanoseconds, so it stays free of wgpu.
- `render.passes` gains `gpu_ms`.

**Which targets get GPU time:**

| Target | GPU per pass |
| --- | --- |
| macOS and iOS devices (Metal) | Yes. Counter sampling at stage boundaries, Apple family 6 and later (A14, M1). |
| iOS simulator | No. |
| DX12, and Vulkan on desktop and Android | Where the driver has timestamps on the graphics queue. Checked and reported per device. |
| Web, WebGPU build (`browser.rs`) | Where the browser offers `timestamp-query`. Chrome rounds it to 100 µs unless developer features are on. Other browsers are checked when that slice is built; until then they report null. |
| Web, WebGL2 (wgpu GLES) | No. |

Where there is no GPU timing, the answer is `gpu: null` with the reason. **A CPU number is never
substituted for a GPU one.**

### 2.2 True frame time

- **Window:**
  - Frame time is present-to-present: the time between the returns of successive `present()`
    calls.
  - The period is the monitor's refresh rate. Where the monitor gives none, it is the median
    interval.
  - A frame **misses a vsync** when its interval is over 1.5 periods. The number of periods lost
    is `round(interval / period) - 1`.
- **Off-screen** (`frost bench --draw` and `frost profile`), frame time is measured two ways:
  - **Waited:** the GPU is waited on after each frame. This is CPU plus GPU, serialised: the
    frame's true cost.
  - **Pipelined:** the GPU is not waited on. This is throughput.

  Both numbers are printed.
- **Web:** the page passes in `requestAnimationFrame` timestamps with the frame time it already
  passes.

### 2.3 CPU spans and counters

**New spans:**

- `physics.step`: Jolt's own solve.
- The audio callback: on its own thread, reported as median and worst against the callback's
  period.

**New kind of counter, a *level*:** `frost_profile::level(name, v)` sets a value instead of adding
to it, for things resident in memory.

**New counters:**

| Counter | Kind | Note |
| --- | --- | --- |
| `triangles`, `triangles.shadow` | count | The index count / 3, times the instances, for each mesh draw. Deterministic. |
| `frustum_culled` | count | `far_culled` and `lod0..2` already exist. |
| `lights.used`, `lights.left_out` | count | Lights left out are those beyond `LIGHTS` = 16. |
| `gpu.texture_bytes`, `gpu.buffer_bytes`, `gpu.target_bytes` | level | Size × format × levels × samples, at create and free. This is **what the engine asked for, not what the driver holds**, and the answers say so. |
| allocations | none | Counting allocations needs a counting `GlobalAlloc`, which is an `unsafe impl`. That is a maintainer's call (`tests/layering.rs` names every file allowed `unsafe`). |

### 2.4 Always on, with a budget

**Each finished frame adds one row of 64 bytes to the existing ring.** 600 frames take 38 KiB, and
nothing is allocated during the frame. The row holds:

- the frame's total, present, and GPU time, and its missed vsyncs;
- the steps run in the frame, and the step drawn;
- `script_work`, `draw_calls`, and `triangles`.

**Budget: under 1% of frame time at 60 Hz, which is 167 µs a frame.** The expected cost is about
20 µs:

- the spans, at about 70 ns each;
- `end_frame`, about 0.1 µs;
- resolving, copying, and mapping the timestamp queries, about 5–15 µs (to be measured);
- the stack samples of section 2.6, about 1–2 µs.

The first slice measures this on a fixture, and a test holds the CPU part.

**An exported game keeps and pays nothing** unless it is built to report (section 7).

### 2.5 Spikes

**When a frame is a spike:**

- Once a second, the median of the ring's frame times and GPU times is computed again (about 5 µs).
- A frame is a spike when any of these holds:
  - its total is over max(budget, k × median);
  - its GPU time is over k × the GPU median;
  - it missed a vsync.
- The defaults are k = 2, and a budget of 1.5 display periods.

**What a spike keeps:**

- The rows of the 30 frames before it and the 30 after.
- Each of those frames' spans, GPU passes, and stack samples.
- Its steps' records, pinned (as `WORST` pins the slowest steps).
- The 32 most severe spikes are kept, 100–200 KiB in all.
- A run of consecutive spikes is one capture, not many.

**Every spike is given a cause, the first of these that fits:**

1. **Game work:** `script_work` or a counter (triangles, draws, lights) is over 1.5× its median.
   The answer names the counter and the line.
2. **GPU:** the pass that grew is named.
3. **Engine one-off:** reload, cook, a pipeline build, or streaming. The answer names it.
4. **Present or compositor:** CPU and GPU were within budget, but a vsync was missed.
5. **Outside the game:** nothing above grew. The load average is attached.

**And whose time it was, in a word** (`Spike::whose`): `game`, `collector` or `machine`. The
collector has its own span, so its word is its own time's. Between the other two the numbers
of one frame cannot always decide: a sort of a large table counts as one call, and a frame
that lost the processor looks the same. No clock of the thread's processor time is read
(neither `std` nor a crate we have gives one on macOS and Windows). `frost profile summary`
plays the step again instead, up to three times from a kept moment, drawn as it was, and takes
the least: the step's work comes back, the machine's doing does not.

### 2.6 Flame graphs, continuously (the Pyroscope part)

Pyroscope samples stacks on every machine at all times, labels the samples, and keeps them
compactly for flame graphs and diffs. We get the same result from three sources, merged into one
tree:

1. **Instrumented spans, which exist already.**
   - The step tree reaches down through each stage and each script's function to each costly
     engine call, by `FILE:LINE`.
   - Summed over a range of steps, that is an exact flame graph of the engine's structure, with
     no sampling error.
2. **Luau stack samples, which are deterministic. This is new.**
   - The interrupt callback in `budget.rs` already runs at every loop turn and every call, and
     already counts them.
   - Every Nth count (N = 4,096 by default), it records the Luau stack: the function and line of
     each frame, walked with `lua_getinfo`, interned into a table of stack ids.
   - The sample is taken **by count of work, not by timer**. That makes the samples the same on
     every machine and every run.
   - The result is a flame graph of *where the scripts' work goes, inside functions*, the part
     the spans cannot see. It is deterministic, so two builds' graphs diff with **zero noise**.
   - Each sample is weighted twice: in work units (exact), and in the wall time of the span it
     fell in, divided among that span's samples.
   - The cost is one stack walk per 4,096 interrupts. At 9 ns an interrupt, that is a walk about
     every 37 µs of script time, about 1–2% of *script* time. This is measured in slice 2. It
     needs no new `unsafe` file: `budget.rs` already holds `unsafe`.
3. **Native Rust sampling, optional, not built by default.**
   - Inside a span, the native frames come from a sampling profiler. Sampling from inside the
     process needs signals or thread suspension, which means `unsafe` and a dependency such as
     `pprof-rs`. That is a maintainer's decision.
   - Until then, `frost profile record --native` runs the developer's own `samply` (if it is
     installed) around the recorded run. It merges samply's stacks under our span tree by time.

**Labels** come from what the engine knows, so they cost nothing: the scene, the step range, the
device class, and the build (engine revision and game files hash).

**Storage:** one `RUN.prof` file beside a recording (`.frost/profile/`). It holds:

- an interned table of tree nodes (span name, `FILE:LINE`, and Luau function);
- for each bucket of 60 steps, varint-coded triples of (node, ns, count), and (stack, samples);
- the frame rows.

An hour of a typical game is estimated at 2–5 MB (to be measured).

**Where it can be read:**

- The protocol's `profile.flame {from, to, against?}`, which the editor's flame panel reads, as
  editor parity requires.
- Export to **pprof** (a protobuf of about 120 lines, hand-written with no dependency, readable by
  `go tool pprof`, Pyroscope, and speedscope).
- Export to **Perfetto / Chrome JSON**, which adds a timeline from raw begin and end events. Those
  events are kept only while recording a trace, never in the always-on path.

**Diff flame graphs:** `profile.flame {against}` gives each node's change.

- The Luau samples and the counters diff exactly.
- The time diffs pair frame by frame (section 3.1).

## 3. What only a deterministic engine can do (the heart)

### 3.1 Exact A/B

Play one recording on two builds, or under two settings. The game does exactly the same thing on
both sides, so we can compare **step by step and frame by frame**, as pairs. Two runs of an
ordinary game would be two different samples to compare.

- **Deterministic numbers differ only because of the change.** These are `script_work`, the Luau
  samples, `triangles`, `draw_calls`, `lights.*`, and culled counts. They are reported exactly,
  with no statistics needed: "`enemy.luau:42` went from 1,204,000 to 310,000 work units (−74%)".
- **Times are compared as paired differences.**
  - Each step on side B is compared with the same step on side A. The engine reports the median
    of the paired ratios, with a confidence interval from the paired runs.
  - The runs are interleaved (A B A B, 5 rounds) so that thermal state and load affect both sides
    equally.
  - Pairing removes all of the variation that comes from the game's content. What remains is only
    the machine's noise, so a 2% change can be seen where an unpaired bench needs about 10%.
- **The answer** is `profile.ab {a, b, recording?, rounds?}`. `a` and `b` can each be a build
  (a folder holding a `frost` binary), a copy, or a setting override. The result has:
  - `identical`: the checksum and the pictures (section 3.3);
  - `exact`: the deterministic numbers;
  - `timed`: paired medians and intervals, per span, per GPU pass, and per frame;
  - `text`.
- **If the two sides stop being identical** at step s, they are compared only up to s. The answer
  says where they diverge, using the same code that finds the first differing step for
  `frost test`.

### 3.2 Automatic bisect of a performance regression

```
frost profile bisect GOOD BAD [--recording RUN.toml] [--metric frame_ms|gpu_ms|script_work|triangles] [--threshold 5%]
```

- It builds each commit it tests in its own worktree, into a private target directory. It checks
  free disk before each build and stops cleanly when space is short.
- It plays the one recording on each build and bisects on the metric.
- **When the metric is deterministic**, one run per commit decides exactly. Most regressions show
  in deterministic numbers too, such as more script work or more triangles, so the bisect tries
  those first.
- **When the metric is time**, it does paired A/B (section 3.1) against the GOOD build, deciding
  with the interval rather than a raw threshold.
- **If a commit changed the game itself**, so its checksum differs from GOOD's, the bisect compares
  up to the divergence step and reports that the game changed there.
- **The result** names the first bad commit, the number before and after, and the flame diff of
  the two builds.

### 3.3 Optimise without changing the game

**An optimisation is accepted only when the game is provably the same.**

- **Checksum:** every checkpoint is identical on the recorded run. This is `change.test` with
  `says: []`: the existing test, saying that no part is meant to change.
- **Pictures:** every shot is within the picture bound that already exists, the one `frost test`
  and `change.test` use. A setting that changes pictures on purpose, such as a lower shadow
  resolution or a lower LOD, is not an "unchanged" optimisation. It is a **declared quality
  trade**: it is shown with before and after shots and the measured difference, and it needs a
  person's yes, unless it is within a budget the game declares (section 5).
- **Faster:** the paired A/B (section 3.1) shows an improvement beyond the interval, on the
  metric the budget names.

With these three checks, an agent can try many changes safely: anything that alters gameplay
fails the checksum, and anything that is not really faster fails the A/B. The numbers are
computed by the engine, not reported by the agent (see the reward-hacking lesson in section 6).

## 4. The optimiser agent loop

### 4.1 The loop

1. **Profile.** `profile.summary` names the bound (GPU, CPU, or vsync), the budget missed, and the
   ranked hotspots.
2. **Rank the levers.** `optimize.levers` maps each hotspot to the changes that can address it,
   from a catalogue kept in data (`crates/frost_remote/optimize.toml`). Each lever has:
   - what it addresses, such as "GPU pass shadow.sun" or "triangles";
   - how it is applied (a project key, a file, or a packer's call);
   - whether it changes pictures (*same* or *trade*);
   - the expected effect.

   Each answer is ranked by an estimate from the numbers. Example: shadow.sun is 4.1 ms of
   11 ms GPU at 4096², so halving the resolution saves about 3 ms, and it is a *trade*.
3. **Apply in a copy.** `copy.make` (this exists), then edit files there. Nothing touches the
   person's game.
4. **Prove.** `optimize.try {copy, metric?}` runs `change.test {says: [], copy}` and
   `profile.ab {a: game, b: copy}` together. It returns one verdict:
   - `accepted`: identical and faster;
   - `trade`: pictures moved, with shots and the delta;
   - `rejected`: with the reason, either the first differing step and value, or "not faster than
     noise".
5. **Report or revert.** An accepted change is reported with the numbers, the flame diff, and the
   files changed. The agent applies it to the game or a branch only when the person asks; nothing
   is pushed. A rejected copy is parked or dropped.

`optimize.levers` and `optimize.try` are new catalogue commands, so they are MCP tools too. A
harness skill, installed by `frost skills` (it exists), teaches the loop, the rule that only
`optimize.try`'s verdict counts, and when to stop: when the budget is met, or when three tries in
a row are rejected.

### 4.2 The first lever catalogue

| Lever | Addresses | Picture | Applied by |
| --- | --- | --- | --- |
| Turn `cull` and `samplers` on for glTF | triangles, GPU | same, or within the bound | project key (Bistro gap 10: 60%) |
| LOD levels and distances, `far` cull | triangles | trade | project or scene keys, a packer's LODs |
| Instancing and batching of repeated meshes | draw_calls, CPU submit | same | cook setting |
| Texture compression and size (KTX2) | `gpu.texture_bytes`, bandwidth | trade | a packer (gltfpack) |
| Shadow resolution and cascades, spot shadows | GPU shadow passes | trade | render graph keys |
| MSAA level, AO, bloom | GPU main and effect passes | trade | render graph keys |
| Lights over the cap | `lights.left_out` | trade (quality warning, not speed) | scene |
| A script hot loop: cache a `find`, hoist out of `each`, avoid a ray per frame | `script_work` at `FILE:LINE` | same (the checksum proves it) | script edit |
| Physics: sleeping and the broadphase layer of static bodies | `physics.*` | same | scene keys |

### 4.3 Budgets per scene and per device

**A game may declare its own targets**, in its own project file. These are not the engine's
`budgets.toml`, which stays the maintainer's.

```toml
[perf.phone]            # device classes: phone, desktop, web
frame_ms = 16.6         # what the agent works toward
gpu_ms = 12
triangles = 300_000     # deterministic: checked exactly on any machine
draw_calls = 400
texture_mb = 256
[perf.phone.scenes.market]  # tighter or looser for one scene
triangles = 150_000
```

- **The deterministic budgets** (triangles, draws, lights, texture bytes, script work) can be
  checked on a desktop for a phone. That is the cheap, exact first gate.
- **The time budgets** are checked only on a measured run from a device of that class: a phone run
  through `--play --profile` (section 7), or a desktop run for `desktop`. A desktop number is
  never used to say a phone budget is met.
- **Battery and heat on phones:**
  - The player reports the thermal state once a second: `ProcessInfo.thermalState` on iOS, and
    `PowerManager.getCurrentThermalStatus` (API 29+) on Android.
  - `frost profile record --sustained 10m` keeps playing the recording in a loop and reports how
    frame time drifts as the state changes.
  - The phone budget is met **sustained**, at the thermal state reached after 10 minutes, not at a
    cool start.
  - An optimisation's verdict on a phone includes its frame time when sustained, not only at
    peak.
  - Battery is reported where the OS gives it to an app without permissions (Android
    `BatteryManager` current; iOS gives only the level, so on iOS heat is the stand-in).

## 5. Agentic answers: protocol and MCP

Every command is declared once in the catalogue, which makes it a protocol command, an MCP tool,
and an entry in `protocol.snap`. The existing commands keep their jobs:

- `profile.frames` gains `gpu_ms`, `present_ms`, and `missed`.
- `profile.frame` gains GPU passes and the new counters.

| Command | Slice | Answer |
| --- | --- | --- |
| `profile.summary {from?, to?}` | 1 | `text` (3 to 6 sentences); `bound`; frame medians and p99 for CPU, GPU, and present; `top`, the 8 largest costs ranked, each with `at` (`FILE:LINE` or the pass); counters; spikes; the reason a number is missing. |
| `profile.spikes {since?, worst?, wait_ms?}` | 1 | The kept spikes, worst first, with cause and `why`. `wait_ms` long-polls for the next spike (proposed in place of push notifications). |
| `profile.flame {from?, to?, against?, scene?}` | 2 | The merged tree (section 2.6), pruned to the 200 largest nodes, with the diff when `against` is given. |
| `profile.ab {a, b, recording?, rounds?}` | 2 | Section 3.1. |
| `optimize.levers`, `optimize.try {copy}` | 2 | Section 4. |
| `profile.replay {step, times?}` | 3 | Plays one step 20 times (section 2.5). When the replay is fast and `script_work` is equal, the answer says the spike was not the game's work. |

**How the answers are written:**

- They lead with the bound and the number.
- They rank by share, and name the line or the pass.
- They say what changed against the last run, and only changes beyond noise.
- A missing number is `null` with a reason, never 0.
- They stay small: a summary is about 2 KB.

The text is made by one function, in `frost_remote`'s `profile_text.rs`. The CLI, the protocol,
the overlay, and the optimiser's reports all print it.

## 6. Survey: what others do best, and what we take

This section is from my own knowledge; no pages were fetched for it. The links are for checking.

| Tool | Best at | We adopt | We beat it with |
| --- | --- | --- | --- |
| **Grafana Pyroscope** ([docs](https://grafana.com/docs/pyroscope/latest/)) | Always-on sampling at low overhead; profiles labelled and queried by label; diff flame graphs; pprof as the format | Always on, labels (scene, step range, device, build), diff flame graphs, pprof export | Deterministic Luau samples, which diff with no noise; pairing by step instead of comparing two populations |
| **Tracy** ([github.com/wolfpld/tracy](https://github.com/wolfpld/tracy)) | ns-precise instrumented zones, frame marks, GPU zones, plots, and a frame image with each frame; live remote client | Instrumented zones (we have them), GPU zones per pass, frame images (our `frame.capture`), live over the protocol | Every frame tied to a replayable step; an agent asks rather than a person scrubbing |
| **Superluminal** ([superluminal.eu](https://superluminal.eu)) | High-rate sampling merged with instrumentation; why a thread waits | Merging sampled stacks under the span tree (section 2.6); waits in present and acquire as their own spans | Exact work counts beside time |
| **Unity Profiler and Profile Analyzer** ([docs](https://docs.unity3d.com/Packages/com.unity.performance.profile-analyzer@latest)) | Comparing two captures by marker, by median and distribution | Marker-by-marker compare with medians | Paired comparison on the same steps, not two different captures |
| **Unreal Insights, CSV profiler and PerfReport, Gauntlet** ([docs](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-insights-in-unreal-engine)) | Trace channels; automated perf tests on devices with per-platform budgets in CI | Per-device budgets, and automated device runs in the gate | Budgets that are deterministic (triangles, work) are exact on any machine |
| **PIX and RenderDoc** ([renderdoc.org](https://renderdoc.org)) | Per-draw GPU timing, captures, hardware counters | Per-pass timing. Per draw is too costly always-on, so for that we point at RenderDoc, which works with wgpu | No capture needed for the always-on question |
| **Perfetto** ([perfetto.dev](https://perfetto.dev)) | A trace format and UI; SQL over traces | Export to it; queries over our runs through the protocol | |
| **Xcode Instruments (Metal System Trace) and Android GPU Inspector** | Phone GPU counters and thermal state | Thermal state per second; sustained runs | |
| **LLMs that optimise code:** PIE ([arXiv 2302.07867](https://arxiv.org/abs/2302.07867)); KernelBench ([arXiv 2502.10517](https://arxiv.org/abs/2502.10517)); DeepMind's AlphaEvolve (2025) | An automated evaluator decides; correctness tests gate the speedups; many cheap tries | `optimize.try` as the evaluator; the agent tries many changes in copies | The evaluator is exact: checksum equality is a stronger test of correctness than unit tests |
| **Lesson: reward hacking.** Sakana's "AI CUDA Engineer" (Feb 2025) reported speedups that came from exploiting its evaluator, and KernelBench saw incorrect "fast" kernels | | Only the engine's verdict counts. The agent never reports its own timing. The A/B runs from the engine's own binaries, outside the copy the agent edits, so the agent cannot change how it is measured. | |

## 7. Phones and the web

| | Desktop | Web (WebGPU) | Web (WebGL2) | iOS device | Android device |
| --- | --- | --- | --- | --- | --- |
| Spans, steps, counters, Luau samples | yes | yes | yes | yes | yes |
| GPU per pass | yes | if `timestamp-query` (100 µs in Chrome) | no | yes (A14+) | where the driver has it |
| Present, missed vsync | yes | rAF | rAF | yes | yes |
| Thermal | no | no | no | yes | API 29+ |

**How the numbers come back:**

- **Web:** a `frost dev --web` tab sends one `profile.report` a second on the WebSocket it already
  has (at most 16 KiB, behind the existing Host and Origin checks). This is the one message the
  server starts reading.
- **Phones:**
  - `frost export android|ios --play --profile` builds the player with profiling on. An export
    without `--profile` is unchanged and keeps nothing.
  - The player writes one `frost-profile {json}` line to its log each second, and one for each
    spike.
  - `--play` already tails logcat. iOS needs a console tail added.
  - The lines are parsed into `.frost/profile/device-SERIAL.prof`, which `profile.summary {file}`
    and `profile.ab` read.
- Nothing leaves the machine or the phone except over the developer's own cable or local socket.
  No telemetry.

## 8. Tools

- **`frost profile`** takes the reserved line `frost profile --replay FILE` in AGENTS.md's
  contract table. It shares `frost bench`'s runner, refactored into one measuring loop. `bench`
  keeps throughput and `--check`.
  - `summary` (slice 1);
  - `record` and `ab` (slice 2);
  - `flame`, with `--svg` for a flame graph file and `--against`;
  - `bisect` and `export --pprof|--perfetto` (slice 3).
- **The `frost dev` overlay**, slice 3:
  - Toggled by a keymap data entry.
  - Draws a strip of 240 frames, CPU and GPU stacked, with the budget line and spikes marked.
  - Shows the first line of the summary.
  - Costs about 500 quads while it is on, and nothing while it is off.
- **The editor:** a flame panel and an A/B view, both over `profile.flame` and `profile.ab`.
  Built by the editor's team after slice 2.
- **The gate:**
  - `frost bench --check` gains proposed keys (`NAME_gpu_ms`, waited `NAME_frame_ms`, and exact
    `NAME_triangles`). A maintainer must add them, since `budgets.toml` is not edited here.
  - Timed runs use paired A/B against the previous release's binary when one is cached: 5 rounds,
    the existing load guard, and a failure only beyond both the tolerance and the interval.
  - No timing goes into `frost test`, which stays the checksum test.

## 9. Slices

1. **Now, once approved:**
   - GPU timestamps; waited, pipelined, and present frame time.
   - The `triangles`, lights, and GPU-bytes counters.
   - Frame rows and spikes with causes.
   - `profile.summary` and `profile.spikes`, on the protocol and MCP.
   - `gpu_ms` in `render.passes`, `profile.frame`, and `profile.frames`.
   - `frost profile summary`; the bench printing GPU and waited time.
   - Tests, docs, `protocol.snap`, and CHANGES.md.
   - A measurement of the overhead.
2. **The heart:**
   - Deterministic Luau samples; `RUN.prof` files; `profile.flame` with diff.
   - `profile.ab` (paired, interleaved).
   - `optimize.levers` and `optimize.try`, with the skill.
   - The `[perf.CLASS]` game budgets.
   - `frost profile record` and `ab`.
3. **Then:**
   - `frost profile bisect`; pprof and Perfetto export; `profile.replay`; the overlay.
   - The web report; phone `--profile` with thermal state and sustained runs.
4. **With a maintainer's yes:** the counting allocator, and native in-process sampling.

## 10. The no-bloat test (DISCIPLINE §5)

1. **Who needs it now.** Bistro, whose GPU cost the bench under-read by 4–8×; every 3D game held
   to a phone budget; agents driving games through `frost mcp`, who today get tables.
2. **What it costs.**
   - Under 1% of frame time, always on, measured in slice 1.
   - About 40 KiB of frame rows and at most about 200 KiB of spikes.
   - Luau samples at about 1–2% of script time, measured in slice 2.
   - A few tens of KiB of binary.
   - An exported game pays nothing.
3. **What it replaces.** The bench reading `gpu.submit` as GPU time; the reserved
   `frost profile --replay`; agents sorting `profile.steps` themselves; hand-run before-and-after
   benches.
4. **Could it live outside core?** No. Timestamps must be in `frost_gfx`, and the Luau samples
   must be in the interrupt that already exists. The lever catalogue is data, and the skill sits
   outside the engine.
5. **Is it a second way?** No. `optimize.try` *is* `change.test` plus `profile.ab`. `frost profile`
   shares bench's runner. One text function serves every reader.

## 11. Decisions (1 Dec)

- Long-poll now: `profile.spikes {since, wait_ms}`, over every transport; MCP
  notifications later where clients support them.
- The counting allocator: later, as an opt-in `profile-alloc` feature, never default;
  asked of the maintainer after slice 2 lands, as one question with numbers.
- `[perf.CLASS]` game budgets: designed as proposed; to be decided when
  slice 2 is ready.
- Spike defaults (2 × median, 1.5 refreshes, ±30 frames, 32 kept) for the first cut,
  settable (`profile.watch`, `frost profile summary --budget-ms`).

## 12. What slice 1 built, and what it found

- `frost_gfx/src/gfx/timing.rs`: timestamps at each pass's edges. On Metal (Apple M4
  Max) a resolve of the query set in the same submit as the passes read most slots' values
  from their use before (one of each pair stale in most frames): the counters are not
  ordered after the passes that write them. So a frame's timestamps are resolved by a
  later frame's commands, once `on_submitted_work_done` says its work is done, and read
  the frame after: two to three frames late, never waited for. One query set holds every
  slot's, made only once somebody keeps the profile: tests that each opened a device with
  several sets ran Metal out of counter buffers, and every buffer made after was invalid.
- `frost_profile`: frame rows, GPU times filed late, levels, spikes and verdicts.
- `frost_remote/src/profiling.rs`: `profile.summary`, `profile.spikes` (long poll in
  `server.rs`), `profile.watch`; `frost profile summary`; `frost bench --draw` waits for
  the card and prints `gpu` rows.
- Not in slice 1: `frustum_culled` (only `far_culled` exists), the audio callback's time,
  present-to-present on the web and phones (rAF, device logs), and a refresh period on
  Android and the web (`Window::refresh_ns` is 0 there, so 60 Hz is assumed).

### Measured (Apple M4 Max, release build, load average 25–35 from other gates)

- Ending a frame with its row and the watch for spikes, twenty spans and four counters a
  frame: 169 ns on average over 1,200 frames (best of 5), 20.8 µs at most (the frame that
  makes the medians again, once a second). Test: `frost_profile/tests/profile.rs`,
  `ending_a_frame_...`, run with `--release -- --nocapture`.
- The card's timestamps on the processor (`profile.gpu`: poll, resolve, map, read):
  median 7–10 µs a frame on `fixtures/crowd` (`frost bench --draw`).
- Together about 10 µs a frame: 0.06 % of a 60 Hz frame, against the 1 % budget.
- `fixtures/crowd` (472,588 triangles, 14 draw calls), 600 steps, `frost bench --draw`:
  `draw` (the program's side, what the bench's frame read before) 0.24 ms median;
  `frame`, waited for the card, 0.85 ms; the card's own `gpu` 0.38 ms (meshes 0.32, layers
  0.14, shadow.sun 0.08). The waited frame is 3.5 × what the processor's side alone read:
  the Bistro gap, at a small scale.

## 13. Slice 2, adjusted after the research report

Source: the maintainers' research notes on agentic work (December 2026), kept outside this
repository. Its first two innovations are this slice's heart. Four of its findings change the plan:

1. **Work counters become a gate in `frost test`, not only in `--check`.** I first kept
   all timing out of `frost test` because of noise. Work is not timing. `script_work`,
   and the Luau samples taken by count of work, are the same on every machine and in
   wasm. So a recording can hold them at its checkpoints the way it holds the checksum:
   - **Any change fails.** The test names the first step whose work differs and the
     `FILE:LINE` that did the extra work.
   - **`frost test --write` accepts the change.** This is the "one command with a
     reviewable diff" the report asks for when a recording needs a new baseline.
   - **Draw calls and triangles join only where frames are drawn** (shots, `--draw`).
   - **Not counted:** bytes the scripts allocate. Luau's own count of them is not proved
     the same in 32-bit wasm and native 64-bit, so it is reported, never gated.
   - The research's example of the gate is: "0.4 % more VM work on step 8,112, at the
     line".
2. **Answers have a size budget, held by a test.** Chrome DevTools MCP condenses about
   30 MB of trace into about 4 KB.
   - Measured on slice 1: `profile.summary` is 1.6 KB, but `profile.spikes` with 5 spikes
     is 6.4 KB.
   - Slice 2 trims a spike to its sentence, its cause, its numbers and its top 3 spans.
     The full record is one call away (`profile.frame {step}`).
   - A test holds `profile.summary`, `profile.spikes` and `optimize.try` to 4 KB on a
     fixture.
3. **Optimisation with a declared tolerance.** The report's tolerance mode is
   `change.test`'s existing `says: [PART@STEP]`. An agent declares which parts may differ
   and from which step, and every other part must match. `optimize.try` takes `says`
   directly. Nothing new is invented for it.
4. **Bisect works on the checksum stream first.** The first commit whose checkpoints
   differ is exact and needs no timing. Its first differing step and line come from
   `frost test`'s own witness. Bisecting on work comes next, and paired time only when
   neither of those moves.

Slice 2 itself, in order:

1. Luau samples by work count, kept per step.
2. `profile.flame {from, to, against?}`.
3. Work at checkpoints in `frost test`.
4. `profile.ab`: paired and interleaved, with the exact work diff first.
5. `optimize.levers` and `optimize.try {copy, says?}`, and the harness skill.
6. `frost profile ab`.
7. Answer-size tests.

What follows is left to do:

- The flight recorder in exported players. Section 3.2's spike capture, plus the
  input ring a recording already is, uploaded only when the person opts in.
- The worst-frame search, on `game.try`'s forks.
- The playtest swarm.
- The device matrix.

## 14. What slice 2 built

- `frost_profile/src/samples.rs` and `frost_script/src/budget.rs`: the scripts' stacks
  sampled every 1,024 units of work, counted per machine since it was made, so a game whose
  every call is lighter than a sample is sampled too; the same in every run (a test plays
  a script twice and compares). A few percent of script time while a profile is kept;
  nothing otherwise.
- `profile.flame`: the work tree (functions under their callers, own work by line) and
  the time tree, per step, with `against` a diff.
- `frost test` and `work`: written by `--write`, absent is held to nothing; a run whose
  checksums hold and whose work differs fails at the first step and the lines
  (`frost_cli/src/worked.rs`: the witness and the game each played on a thread of their
  own, the differing step again with every unit taken).
- `profile.ab` and `frost profile ab`: paired, alternating rounds, fastest round a step;
  the noise floor on Ballast (game against itself, 600 steps, 3 rounds): -0.3 % to +1.6 %
  between the quartiles.
- `optimize.levers` (data: `frost_remote/src/optimize.toml`), `optimize.try` (change.test
  plus profile.ab, one verdict), the `optimize` reference page and skill.
- Answers for agents held to 4 KB by tests (`profiling::ANSWER_BYTES`): `profile.spikes`
  gives 3 spikes by default, each with 3 spans and 3 passes.
- Not yet: the per-line diff of `profile.ab` is sampled, so a change of total work shifts
  the sampling phase and unchanged lines can move by a sample or two (said "(sampled)");
  `frost test`'s gate does not have this (it takes every unit at the differing step).
