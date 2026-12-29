# Discipline

The rules that keep Coldwave small, modular and fast. They bind people and agents equally.
A pull request that breaks one is not merged, however good the feature is.

Budget numbers that are measured live in `budgets.toml`, and the gate, `scripts/verify`,
enforces them (there is no hosted CI); the others are targets.

## What every change is for: four fasts, and the cost

The builder: whoever makes the game, a person, an agent, or both together. A change makes at
least one of these better and none of them worse, and says by how much.

| | What the builder gets | Measured as |
| --- | --- | --- |
| **Fast to play** | The game starts early and never stops for a slow connection or a slow disk: it draws coarser for a moment instead | Bytes before the first play, frame times |
| **Fast to develop** | Nothing to set up. It works with no setting written, there is one way to do it, and an error says the next step | Steps and time from nothing to a running game |
| **Fast to build** | Work is done once and used again: by the next run, by a copy, by another agent | The first build and the second |
| **Fast to iterate** | A saved change shows in the running game within the time section 3 gives it | Time from save to screen |
| **Cost effective** | Small downloads, and one short answer where an agent would need many | Bytes sent, tokens an agent spends |

- A number not measured yet is a target, and is called one.
- Better at one and worse at another is a trade. The pull request says both numbers, and a
  maintainer decides.

## 1. The four rules

1. **One of everything.** One world, one renderer, one UI system, one input system, one
   scene format. A replacement ships only at full parity, in one release, with an automatic
   migration, and the old one is deleted in that same release.
2. **Text is the source of truth.** Every project file is readable, diffable text. Binary
   files are caches that can be rebuilt from text.
3. **The engine is a server.** Editor, CLI and agents are equal clients of one protocol.
   The editor gets no private API.
4. **No JIT, anywhere.** What runs on a desktop runs the same way on iOS and consoles.

## 2. Modularity

### Layers

A crate may depend only on crates in a lower layer. Never sideways, never up.

| Layer | Crates | Holds |
| --- | --- | --- |
| 5 | `frost_cli`, `frost_player`, `frost_editor` | Binaries. No logic that another crate needs |
| 4 | `frost_remote` | Protocol server, MCP adapter, capture, replay |
| 3 | `frost_render`, `frost_physics`, `frost_audio`, `frost_ui`, `frost_anim` | Subsystems |
| 2 | `frost_gfx`, `frost_assets`, `frost_scene`, `frost_script` | Services subsystems build on |
| 1 | `frost_platform`, `frost_profile` | OS seam, timed spans |
| 0 | `frost_core` | World, schema, math, time, events |

### Rules

- **Sixteen crates, maximum.** Adding a crate needs a written reason and removes the need
  for something else.
- **Subsystems do not know each other.** Layer 3 crates never depend on one another. They
  meet only through components and events in `frost_core`.
- **Every subsystem is optional.** Each layer 3 crate is a Cargo feature of `frost_player`.
  A game that does not use physics does not ship physics.
- **One door per crate.** A crate's public API is what `lib.rs` re-exports. Everything else
  is `pub(crate)` or private.
- **Third-party types stay inside.** `wgpu` appears only in `frost_gfx`. Box2D and Jolt
  only in `frost_physics`. Luau only in `frost_script`. No dependency's types
  cross a crate's public API, so any of them can be swapped.
- **`unsafe` is forbidden, with thirteen named exceptions.** The workspace forbids
  `unsafe_code`. A crate that must call C copies the workspace lints with `deny` in place
  of `forbid` and allows `unsafe` in one file, with a `SAFETY` comment on every block:
  `frost_platform/src/web.rs` (the browser), `frost_gfx/src/browser.rs` (the WebGPU C file),
  `frost_physics/src/ffi.rs` (Box2D), `frost_physics/src/jolt.rs` (Jolt, for 3D, built only
  with the crate's `3d` feature), `frost_render/src/ttf.rs` (stb_truetype, which reads a
  game's font files), `frost_audio/src/vorbis.rs` (stb_vorbis, which decodes its Ogg
  sounds), `frost_assets/src/basis.rs` (Basis Universal's transcoder,
  which reads a game's KTX2 pictures; built only with the `basis` feature, which a game
  with none never ships), `frost_script/src/debug.rs` (Luau's debugging interface, which the binding
  does not wrap; built only with the `debug` feature, which tools have and a shipped
  game never does) and `frost_script/src/dotnet.rs` (the .NET runtime, which runs a C#
  script; built only with the `dotnet` feature, which is off unless a build asks for
  it). The reason for the third: the maintainers chose a
  proven C library over a Rust one on measurements (a fifth of the web size, a tenth of
  the build time, no dependencies, the same bits natively and in a browser), and a C
  library can only be called through `unsafe`. That file calls one C file of ours,
  `shim.c`, whose functions take numbers and arrays of numbers, so no Box2D structure is
  ever declared in Rust. The fourth is the same bargain for 3D physics (Jolt, a C++
  library): `jolt.cpp` is ours and takes numbers, arrays and a handle Rust never looks into.
  The fifth and sixth are that bargain for fonts and for sound: `ttf.c` and `ogg.c`. The
  ninth, `basis.rs`, is the transcoder's: it is C++ and we know of none in Rust that reads
  both ETC1S and UASTC; `basis.cpp` is ours and takes numbers and byte arrays. The maintainers
  allowed that one file on 3 Dec 2026, documented. The tenth,
  `frost_script/src/fusion_native.rs`, is the door to a game's own C# after Fusion compiled
  it to machine code (built only with the `fusion-native` feature, which a player has only
  for such a game): a library can only be opened and called through `unsafe`. It opens the
  game's library and makes one call, `frost_fusion_door(base, size, at, host)`, with one buffer
  that safe code owns and its true length, and the C is compiled with a bounds check before
  every load and store, so it cannot leave the buffer (docs/fusion-native.md). For a step
  that buffer is the world's one arena, in which every column of numbers is
  (`frost_core`'s `World::memory_mut`, safe code; docs/design/world-arena.md): its address
  is the one pointer that crosses, and nothing else of the world does. What the game's
  code asks of the engine meanwhile comes back through one callback of that same file,
  which hands safe code the buffer's owner (the world), and lets C go on only over the
  address and length it was told: the process stops otherwise, and the world refuses to
  move its arena while a step holds it. The maintainers allowed that one file on
  3 Dec 2026, documented, and on 21 Dec 2026 that its callback hands over the owner where
  it handed over the buffer: no other file, and no block more.
  The eleventh, `frost_physics/src/recast.rs`, is Jolt's bargain for 3D
  navigation (Recast and Detour, C++ libraries the maintainers chose on 6 Dec 2026;
  built only with the crate's `nav3d` feature, which only a 3D game with a `[navigation]`
  table ships): `recast.cpp` is ours and takes numbers, arrays and a handle Rust never
  looks into. Detour trusts a tile's bytes, so the file hands it only bytes Recast wrote
  in the same program: a tile is a type no other code can make or change. Allowed on
  6 Dec 2026, on the proof that
  the mesh and its paths are the same bytes on arm64, x86-64 and wasm.
  The twelfth, `frost_gfx/src/iosurface.rs`, makes the pictures `frame.show` shares with
  an editor on this machine (built only with the `shared` feature, which tools have and a
  player never does): macOS's IOSurfaces, with a Metal texture of the device on each,
  handed to wgpu as its own, which only `unsafe` can do. It calls the system through the
  bindings wgpu's Metal backend is built on, and declares no foreign function. The maintainers
  allowed that one file on 7 Dec 2026.
  The thirteenth, `frost_platform/src/ios.rs`, buzzes an iPhone in the player's hand
  (`haptic.play`): only UIKit's feedback generators can. It sends them four messages
  through the bindings `winit` is built on, which mark every message to UIKit `unsafe`,
  and declares no foreign function; it sends them on the main thread alone, and one of six
  kinds is all that crosses into it. The owner's decision of 4 December 2026, kept for
  haptics on 22 December 2026.
  A test names every file that has `unsafe` and fails on another.
- **Platform code lives in one place.** Any `cfg(target_os)` outside `frost_platform` is a
  bug, with one exception: `frost_gfx/src/iosurface.rs` (above), since IOSurfaces are
  macOS's and the texture on one is the graphics crate's; elsewhere it refuses (`E0209`).
  The maintainers allowed it with its `unsafe` on 7 Dec 2026; `banned` in
  `scripts/verify` names it.
- **The schema is the only source.** Inspector UI, scene format, script bindings, protocol
  and MCP schemas are generated from component schemas. Never hand-written.
- **Tauri stays in the editor.** `frost_editor` is the only crate that may depend on it.

## 3. Budgets

Targets until measured. A change that breaks a locked budget fails `scripts/verify`. The two
size budgets of the empty game are measured there by exporting `fixtures/empty` for a desktop
and for the web, so they need the Emscripten SDK, as the web tests do; without it the gate
says they went unmeasured. The C# one is measured by exporting `fixtures/csharp/again` for
the web, the larger of its two downloads, where the .NET SDK is on PATH (the maintainers' number,
7 Dec 2026; 4.25 since 9 Dec 2026).

| Budget | Target |
| --- | --- |
| Empty game, native release binary | 5 MB or less |
| Empty game, web download (gzip) | 2 MB or less |
| Small game in C#, web download (gzip) | 4.25 MB or less |
| Editor download | 40 MB or less |
| Editor cold start to an open project | 2 s or less |
| Script, scene, shader or asset change to on screen | 200 ms or less |
| Rust gameplay change to on screen | 3 s or less |
| Clean build of the engine on a laptop | 90 s or less |
| Scripting reference core plus index | 3,500 tokens or less |
| Each scripting reference page | 8,000 tokens or less |
| Crates in the workspace | 16 or fewer |
| Editor panel opens | 50 ms or less |
| Command palette answers a query | 120 ms or less |
| Editor typing latency, 95th percentile | 20 ms or less |

Raising a budget is a decision for a maintainer, made in its own pull request with the
measurement that justifies it. It is never bundled with a feature.

## 4. Dependencies

- **Every dependency is justified.** `DEPS.md` lists each direct dependency with one line:
  what it does and why we do not write it.
- **Adding one needs its cost stated:** added binary size, added clean-build time, licence,
  last release date, and what it pulls in transitively.
- **Licences:** MIT, Apache-2.0, BSD, Zlib or similar only. No copyleft in the runtime.
- **Pure Rust or portable C/C++ only** in the runtime, so console ports stay possible.
- **Stale is a risk.** A crate with no release in 18 months is vendored, replaced or dropped.

### Skills, plugins and tools for agents

What an agent reads it may follow, and what it follows may run. So a skill, a plugin, an MCP
server or a hook from outside is code from outside, also when it is only text.

- **Looked at before it is used.** `scripts/skill-guard OWNER/REPO` fetches a project at one
  commit, runs nothing of it and scans every skill in it. What it rates high or could not read
  whole, a person or an agent that does not need the tool reads by hand, with every script the
  skill runs.
- **A clean scan is not a yes.** A maintainer says yes, knowing who publishes it, its licence
  (and the countries it leaves out), what it reads, writes, runs and sends, and why we do not
  have it already.
- **One commit, never the newest.** It is installed at the commit that was looked at, and does
  not update itself. Another commit is another look.
- **It starts with nothing.** Its first run is in a sandbox, on a copy, with no keys and no
  network. It is given what it turns out to need, by name.
- **No installer from the network.** Never `curl ... | sh`, nor `npx` or `uvx` of a name with no
  version.
- **Its words do not outrank ours.** A skill that asks to skip a check, to hide what it did or to
  change an agent's permissions is refused, whatever else it does well.

## 5. The no-bloat test

Before adding a feature, an option or an API, answer in the pull request:

1. Which shipped or gate game needs this now?
2. What does it cost in each budget?
3. What does it replace or delete?
4. Can it live outside core, as a plugin or a script library?
5. Does it add a second way to do something that already has a way?

If 1 has no answer, it waits. If 5 is yes, it does not ship.

## 6. API

- **Small and orthogonal.** The scripting reference core plus index and each page must fit their token budgets.
- **Stable.** Before 1.0, a breaking change ships with a `frost migrate` step (not built yet: until it
  is, `CHANGES.md` says what to change by hand). After 1.0, old
  projects always build.
- **Luau first.** Samples, templates and docs use Luau. A game never requires its author to
  write Rust.
- **Plain access to the basics.** Input, audio and time are simple globals in scripts.

## 7. Performance

- **Data-oriented.** Components are plain data in packed columns. Logic is functions over
  queries. No per-entity heap objects in the engine.
- **Deterministic simulation.** Fixed timestep, seeded random, systems in declared order.
- **No allocation in the frame loop** of engine code, outside explicit arenas.
- **Nothing compiles while playing.** Shaders are built offline; pipelines warm at load.
- **Measured, not believed.** A performance claim comes with a replay that reproduces it.

## 8. Definition of done

A change is done when all of these hold:

- [ ] `frost check`, the test suite and the lints pass on every tier-1 platform
- [ ] No locked budget is exceeded
- [ ] What it does to the four fasts and to the cost is said, with the numbers
- [ ] New behaviour has a headless test, and a replay if it touches simulation
- [ ] Anything a person can do with it in the editor works through the protocol too
- [ ] Public API changes regenerate the bindings and the API reference
- [ ] Errors it can raise have a stable code, a location and a suggested fix
- [ ] It has a reference entry and a runnable sample
- [ ] Nothing was left behind: no dead code, no unused option, no TODO without an issue

## 9. Clean room

- No Unity source, no decompiled code and no leaked code is ever read into this project.
  Unity's reference licence does not allow using its source to build another engine.
- No console SDK code or documentation enters this repository. Console backends live in
  private repositories.
- Contributors confirm both in every pull request.
- Another engine is named only where a page helps somebody move from it, and in the front
  page's comparison: every other text of ours names none.

## 10. Licence and governance

- The Coldwave License (`LICENSE`): the Apache License 2.0 with one more condition, that
  the engine is not sold or otherwise commercialised as a game engine product. Free for
  any game, commercial included.
- No contributor licence agreement. Commits are signed off, and a contribution comes in
  under the same licence (its section 5, as Apache-2.0's).
- No fees, no revenue share, no account, no telemetry.
- The "Made with Coldwave" splash is on by default and never required: a game turns it
  off with one line (`[window] splash = false`), with no condition and no fee.

## 11. Iteration

Fast iteration is a feature with its own budgets (section 3). These rules protect it.

- **Declare once, derive the rest.** A protocol command is declared once, on its
  implementation. The CLI verb, the MCP tool, the editor binding and the docs entry are
  generated from it. Generated files that are checked in are compared in CI; a difference
  fails the build.
- **Data before code.** Anything that varies by kind is a data file, not a code branch:
  one TOML file per asset importer, per platform target, per project template, per render
  preset. Adding a kind means adding a file.
- **Editor features never import each other.** Each lives in `editor/features/<name>/`,
  exports one `activate()`, and talks to the rest through actions with stable ids,
  contribution points and services.
- **Fast debug profile.** Our code builds at opt-level 1 with debug assertions and
  overflow checks and no debug info (a panic still names its file and line); dependencies
  build optimised with none. This keeps rebuilds short and the game playable: measured,
  level 1 rebuilds faster than level 0 and plays three times as fast, and with no debug
  info macOS keeps no object file per compile (`Cargo.toml`).
- **Narrow checks while iterating.** Run tests and lints for the crate you touched. The
  full suite runs once, before the pull request.
- **Parallel work is isolated.** Each git worktree gets its own app identity, data folder,
  ports and build output, so several people or agents can run the editor side by side.
  Stop only the processes you started; never kill by process name.
- **A panic fails one task.** The editor and the server unwind, report the error with its
  code, and keep running.

## 12. Maintenance

- **One problem per pull request.** If the description does not fit in a few sentences,
  split it. Unrelated refactors go in their own pull request.
- **Reproduce first.** A fix starts with a failing test or a replay that shows the bug.
- **Fix the class, not the case.** Name the cause in one sentence of the form "X is wrong,
  so any Y hits it", then check every sibling case before closing.
- **"How it was verified" is required** in every pull request: the commands run, their real
  output, and what else the change could affect. Visible changes need before and after
  screenshots. A bot labels the pull request `needs-info` until the section is filled in.
- **Labels are the state.** `needs-info` waits on the reporter, `needs-decision` waits on a
  maintainer, `planned` is accepted. If a change needs a product decision, ask and stop.
- **Budgets and goldens are changed by people only.** `budgets.toml` carries a regression
  tolerance; an agent may propose a new number, never commit one.
- **Everything is pinned.** One file pins the Rust toolchain and every tool CI uses, so an
  upstream release cannot fail an unrelated pull request. Bumps are their own change.
- **Dependencies are policed by machine.** `cargo deny` enforces the licence list, bans
  unknown registries, and requires a pinned revision for any git dependency.
- **Dead code is found by machine.** Unused dependencies, exports and files fail CI.
- **A fixture per feature area.** `fixtures/` holds one small game per area (2D, 3D, UI,
  physics, audio). Smoke tests build and run each on every tier-1 platform.
- **Known traps are written down.** `AGENTS.md` keeps a Pitfalls list. When a mistake
  costs someone an hour, it gets a line there.
- **Repeated procedures are skills.** `.agents/skills/` holds the shared ones: `verify`
  (drive the running editor and capture evidence), `issue-fix` (issue to one pull request)
  and `perf` (measure, fix, prove on one machine).
- **Releases are one command** (a target: `frost release prepare` is not built).
  `frost release prepare <version>` makes every change the
  release commit needs.
- **Formatting commits are ignored in blame** through `.git-blame-ignore-revs`.

## 13. Friendliness

The engine should be loved for how it treats people. These are requirements, not polish.

- **Five minutes to a running game.** Download, open a template, press play. No account,
  no extra toolchain, no installer chain. This is a target until Phase 2 measures it.
- **Templates are finished small games.** A newcomer changes a working game instead of
  copying steps.
- **A calm first screen.** The editor opens with four panels: scene, viewport, inspector
  and timeline. Everything else is one search away.
- **Errors help.** Every error names what happened, where, and what to try, in plain words.
  It never blames the user.
- **Nothing is lost.** Every action can be undone, including an agent's. Work survives a
  crash, because the project is text on disk.
- **Docs ship with the feature.** A feature is not done without its reference entry and a
  runnable sample. Doc examples run in CI, so they cannot go stale.
- **Basics are included.** A small Luau standard library, outside the core, covers what
  every game needs: character controller, camera follow, save slots.
- **No previews in the core.** A feature is in and supported, or it lives in a plugin.
- **The same door for people and agents.** Anything the editor can do is one protocol call,
  so asking an agent is always an option and never a requirement.


## 14. Enforced, not written down

A rule that only lives in a document drifts. Every rule below is checked by a machine.
Most are taken from how OpenIDEA works; the ones marked **(gap)** are rules OpenIDEA
states but does not enforce, or surfaces it writes by hand, which we close from day one.

### Protocol

- **One catalogue.** Each command declaration carries its name, trust class, read-only
  flag, and whether it streams or can be cancelled. Every surface is generated from that
  catalogue: editor bindings, CLI verbs, MCP tools and their schemas, and the reference.
  **(gap)** No hand-written tool layer exists beside it.
- **The surface is a checked-in text file.** `protocol.snap` has one line per command.
  CI regenerates it and fails on any difference, so every API change shows in review.
- **Trust is checked at every transport.** Three classes: read, write, and trusted project
  only. A write from an agent becomes a changeset the user accepts or rejects.
- **Streams and cancellation are part of the declaration.** One stream type works over
  every transport. The client allocates request ids, and a cancel that arrives before its
  request starts is remembered.
- **Commands are namespaced by crate.** No flat list.

### Editor

- **One action registry.** Every menu item, button, shortcut, palette entry and agent call
  runs an action with a stable id. Keymaps are data files that map ids to keys.
- **Context keys and `when` clauses** decide where an action applies. A focused tool, such
  as the fly camera, can claim keys.
- **Contributions return disposers.** A feature registers panels and actions in
  `activate()` and gets back the function that removes them. Each feature owns its own
  extension points; the shared set stays small.
- **Features load on first use,** declared by a manifest, not all at start-up.
- **Streams are flushed once per frame** with a rate cap, into capped ring buffers, so a
  flood of log lines never costs input latency.
- **Design rules are tests that scan source:** spacing on the token scale, no undeclared
  variable, no colour literal, no selector that forces a wide restyle.
- **Feature isolation is a lint rule. (gap)** An import from one feature into another
  fails CI.

### Structure

- **Layering is a test. (gap)** A test reads `cargo metadata` and fails on any dependency
  that points sideways or up.
- **No file over 1,000 lines.** Split it before it grows a second job. Source that is
  another project's and kept unchanged (`crates/frost_physics/box2d`, `crates/frost_physics/jolt`,
  `crates/frost_physics/recast`) is not counted.
- **Budgets and goldens are guarded. (gap)** A CI path check and code owners stop any
  change to `budgets.toml` or golden files that a maintainer did not make.

### CI

**There is no hosted CI today** (a cost decision). The gate is `scripts/verify`, run on
the contributor's machine by the git hooks in `.githooks/` (`git config core.hooksPath
.githooks`): `pre-commit` runs its fast part and `pre-push` what the pushed change can
reach, everything for `main` (below). Wherever this
document says CI fails or enforces something, read: `scripts/verify` does, and a
maintainer runs it again before pushing. It runs on one kind of machine, macOS on Apple
silicon; Linux and x86-64 have been tested by hand (CONTRIBUTING.md, "Linux"), Windows
never, and no gate runs on them. The workflow file stays as a
record of what a hosted run would do. The rules below are the target for when one exists.

- **Only affected jobs run** on a pull request. Everything runs on `main` and in the merge
  queue. One always-reporting check is what the branch rule requires, and a test proves the
  path filters cover the real dependency closure. The gate does this today: a branch's
  push runs the checks and test binaries its changes reach (`scripts/affected`), a push of
  `main` runs everything, and neither runs again a check the same tree, by its hash, is
  on this machine's record as passed for. `scripts/affected check`, part of every run,
  is the test that the rules cover cargo's graph and every path the tests' code names.
- **Performance is gated. (gap)** A small set of replays runs on a fixed runner for every
  pull request. A regression needs both relative and absolute slack to fail. Results are
  medians, and a missing run fails rather than shrinking the sample. Baselines count only
  from the same machine.
- **Speed never buys a wrong answer.** A faster frame that drops results fails.
- **The editor UI is tested against three backends:** in memory, a headless engine server
  through a shim, and the real app.
- **Only `main` saves build caches.** Closing a pull request cancels its runs.

### Parallel agents

- **Worktree identity is a hash of the worktree path, baked in at build time.** The app
  id, data folder, asset and shader caches, logs and ports all follow it.
- **The session lock is a live socket,** so a crash leaves nothing stale.
- **`frost dev status`** (a target, not built) tells an agent which running editor and protocol port belong to its
  own worktree.

### Extensions

- **Capabilities are granted, not assumed.** An extension lists what it needs; anything
  else is denied. Grants are tied to the extension's version and content hash.
- **The extension API is frozen per release.** A snapshot test fails when a released type
  changes, and previously built extensions are loaded in CI to prove they still work.

Sections 11, 12 and 14 adapt practices read in the OpenIDEA repository (Apache-2.0) on
22 Nov 2026. Its crate count (48) and cold build time (about five minutes, by its own
guide) are what the crate cap and the build budget exist to avoid.
