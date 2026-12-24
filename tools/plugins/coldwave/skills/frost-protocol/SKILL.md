---
name: frost-protocol
description: Use when inspecting or driving a running game through MCP or JSON-RPC, debugging a dark pixel, profiling, or testing agent edits.
---

# protocol

Use when inspecting or driving a running game through MCP or JSON-RPC, debugging a dark pixel, profiling, or testing agent edits.

## Read, drive and inspect

`frost dev game.toml` plays and exposes a local protocol port. `frost serve game.toml`
serves JSON-RPC, one object per line on standard input/output; `frost mcp game.toml`
serves the same catalogue as MCP tools. Join an editor's session with
`frost mcp --join-file PATH`. A planning hand can read documentation without changing
its game. Use the join file the editor supplies; tokens belong to that session.

`frost protocol` lists commands; `frost protocol world.get` describes one.
`frost reference protocol.world.get` fetches the same declaration. Inside the editor:
`reference.read {name: "protocol.world.get"}`. Script names and protocol names can
differ: `get` is a script call, `protocol.world.get` is the protocol declaration.

Start with `game.info`, `world.entities`, `world.components`, `world.get` and
`script.state`. `input.set` holds actions and `game.step` advances; `game.seek`
replays the project's recording. `frame.capture` takes a picture; `frame.at` picks
what is there. `game.check` checks files; `game.playtest` says whether the game can still
be won: its pilot plays it from the start to won, lost or stuck (`frost reference playtest`).
`game.snapshot` and `game.restore` support trials.
`blame.on`, `blame.value` and `profile.steps` explain writes and time;
`blame.input` says where a key or a press that did nothing went.
`profile.summary` says why frames are slow (the bound, the largest costs by script line
or render pass, the graphics card's time per pass); `profile.spikes` lists slow frames
with their causes, and with `wait_ms` waits for the next one. `fusion.inspect {script?,
method?}` says why a game's C# is slow: each loop four rows at a time or one, why, and
`next`, the change that widens it; each engine call by line with its measured cost.
Fetch each declaration before using it: required fields, trust and limits are there.

To change the game and prove it in one ask, use `change.prove {says, edits, expect?}`:
the edits are played beside the game on its recording, nothing is written, and the
answer leads with how the run's ending changed, names every part that moved
(`differs_all`) and ends with the ask to make next. Write the edits once it passes.

## Bundled skills

`skills.search {query, limit?}` ranks names, descriptions and section headings across
reference and port skills; every word must match. `limit` is 1–10 (default 5), further
capped to fit 4 KB; `total` counts all matches. Refine the query for other results.
`skills.get {name, page?}` reads a skill in pages under 4 KB: `page` starts at 0,
`pages` is the count, and `file` names the file whose exact `text` this page holds.
Read every page and concatenate text per file to recover SKILL.md and its companions.
Both are reads, available to planning hands, and change no game state.

In a shell: `frost skills search physics`, `frost skills --list --json`,
`frost skills add frost-physics --json`, or `frost skills remove frost-physics --json`.
Use `--port` for port installs/lists and `--out DIR` for another skill folder.
`frost skills --index DIR` writes a static index and all bundled files for publication.

## Command names

- `protocol.reference.read`
- `protocol.reference.search`
- `protocol.skills.search`
- `protocol.skills.get`
- `protocol.tools.more`
- `protocol.game.info`
- `protocol.game.check`
- `protocol.game.playtest`
- `protocol.game.warm`
- `protocol.doctor`
- `protocol.game.step`
- `protocol.game.seek`
- `protocol.game.time`
- `protocol.game.reset`
- `protocol.game.snapshot`
- `protocol.game.restore`
- `protocol.game.forget`
- `protocol.game.try`
- `protocol.tuning.set`
- `protocol.input.set`
- `protocol.input.capture`
- `protocol.input.page`
- `protocol.input.keys`
- `protocol.input.history`
- `protocol.stream.read`
- `protocol.stream.await`
- `protocol.world.entities`
- `protocol.world.revision`
- `protocol.world.get`
- `protocol.world.bone`
- `protocol.world.series`
- `protocol.world.query`
- `protocol.world.set`
- `protocol.world.spawn`
- `protocol.world.move`
- `protocol.world.despawn`
- `protocol.world.insert`
- `protocol.world.remove`
- `protocol.world.apply`
- `protocol.world.components`
- `protocol.world.checksum`
- `protocol.change.test`
- `protocol.change.prove`
- `protocol.copy.make`
- `protocol.copy.list`
- `protocol.copy.drop`
- `protocol.copy.land`
- `protocol.copy.rebase`
- `protocol.copy.landed`
- `protocol.copy.queue`
- `protocol.copy.flush`
- `protocol.copy.events`
- `protocol.copy.stage`
- `protocol.copy.claim`
- `protocol.copy.diff`
- `protocol.copy.park`
- `protocol.copy.give`
- `protocol.sim.start`
- `protocol.sim.step`
- `protocol.sim.read`
- `protocol.sim.drop`
- `protocol.film.check`
- `protocol.film.still`
- `protocol.scene.load`
- `protocol.script.reload`
- `protocol.script.state`
- `protocol.save.list`
- `protocol.save.set`
- `protocol.project.add`
- `protocol.project.remove`
- `protocol.project.refs`
- `protocol.project.rename`
- `protocol.project.undo`
- `protocol.project.redo`
- `protocol.frame.capture`
- `protocol.frame.show`
- `protocol.frame.at`
- `protocol.frame.in`
- `protocol.frame.view`
- `protocol.render.passes`
- `protocol.render.reflections`
- `protocol.events.read`
- `protocol.events.since`
- `protocol.physics.read`
- `protocol.ground.at`
- `protocol.ui.tree`
- `protocol.ui.focus`
- `protocol.blame.on`
- `protocol.blame.value`
- `protocol.blame.entity`
- `protocol.blame.gone`
- `protocol.blame.pixel`
- `protocol.blame.input`
- `protocol.audio.requests`
- `protocol.assets.from`
- `protocol.assets.sources`
- `protocol.assets.cooked`
- `protocol.assets.pictures`
- `protocol.assets.picture`
- `protocol.script.reloads`
- `protocol.debug.attach`
- `protocol.debug.detach`
- `protocol.debug.breakpoints`
- `protocol.debug.pause`
- `protocol.debug.continue`
- `protocol.debug.step`
- `protocol.debug.state`
- `protocol.debug.stack`
- `protocol.debug.scope`
- `protocol.debug.expand`
- `protocol.debug.evaluate`
- `protocol.log.since`
- `protocol.graph.uses`
- `protocol.script.complete`
- `protocol.profile.frame`
- `protocol.profile.frames`
- `protocol.profile.steps`
- `protocol.profile.summary`
- `protocol.profile.spikes`
- `protocol.profile.watch`
- `protocol.profile.flame`
- `protocol.profile.ab`
- `protocol.optimize.levers`
- `protocol.optimize.try`
- `protocol.fusion.inspect`
- `protocol.session.hello`
- `protocol.session.hands`
- `protocol.session.writes`
- `protocol.session.mode`
- `protocol.session.token`
- `protocol.net.host`
- `protocol.net.join`
- `protocol.net.run`
- `protocol.net.condition`
- `protocol.net.status`
- `protocol.net.desync`
- `protocol.net.leave`
