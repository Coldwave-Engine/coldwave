# The landing page's claims, and where each comes from

Written by `scripts/site` from `docs/site/landing/index.html` (the front page) and `docs/site/parts/`, against facts measured from Coldwave 0.5.5 r792, 2026-12-29. Do not edit: change the page or its sources, and build.

- 293 text blocks. 17 state no fact (headings, labels, calls to act); the other 276 are claims: 270 sourced to a document and 43 with numbers measured into `docs/site/facts.json` (a block can be both).

| Claim | Source |
| --- | --- |
| The game engine that runs cold. | none |
| Tiny, fast and exact. Make 2D and 3D games in Luau or C#, with your coding agent at the controls. | README.md#what-it-is README.md#licence docs/guide/start/install.md docs/guide/showcase.md |
| Version {{facts:engine.version}} for macOS on Apple silicon. Free for any game. What is new | facts README.md#licence docs/guide/start/install.md + facts |
| Four places, drawn frame by frame by the engine | README.md#what-it-is README.md#licence docs/guide/start/install.md docs/guide/showcase.md |
| Small numbers. | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame docs/guide/start/templates.md docs/agents/benchmark.md#results |
| Measured on an {{facts:perf.chip}}. How each was measured | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame docs/guide/start/templates.md docs/agents/benchmark.md#results + facts |
| {{said:docs/guide/start/templates.md#what-a-browser-downloads\|2.0}}MBA whole game, downloaded by a browser.Pong on WebGPU, as this site ... | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame docs/guide/start/templates.md docs/agents/benchmark.md#results + facts |
| {{facts:perf.starts.platformer.cold_ms}}msFrom the command to the first frame.Cinder, a whole platformer, nothing cooked yet | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame docs/guide/start/templates.md docs/agents/benchmark.md#results + facts |
| {{facts:perf.scenes.game.frame_ms\|.2}}msOne frame of a stress scene.2,000 sprites, 300 physics bodies and 200 scripted units | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame docs/guide/start/templates.md docs/agents/benchmark.md#results + facts |
| {{facts:agents.one_prompt.median_s\|.0}}sFrom one prompt to an exported game.For the desktop and the web; the median of {{facts:agents.on... | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame docs/guide/start/templates.md docs/agents/benchmark.md#results + facts |
| Every pixel came out of the engine. | docs/guide/showcase.md docs/guide/start/templates.md |
| The drowned hall | docs/guide/showcase.md docs/guide/start/templates.md |
| Film, 16 seconds. Water that mirrors, moss, ivy and shafts of sun. A script models the hall, the ivy and the stag. | docs/guide/showcase.md docs/guide/start/templates.md |
| CinderCarry the last ember through the ruins and light the beacon: a side-scroller with enemies, lives and music, and a template to start... | docs/guide/start/templates.md#games-to-start-from fixtures/platformer/game.toml |
| A marsh before sunrise | docs/guide/showcase.md docs/guide/start/templates.md |
| Film. Lanterns in the mist along a wet boardwalk, and a heron on its post. | docs/guide/showcase.md docs/guide/start/templates.md |
| Ballast | docs/guide/showcase.md docs/guide/start/templates.md |
| Still, from the game. A physics puzzle in three rooms: a crate, a lift, a seesaw, a drawbridge on a chain. | docs/guide/showcase.md docs/guide/start/templates.md |
| Made from text | docs/guide/showcase.md docs/guide/start/templates.md |
| Film, 30 seconds. The fox, the lantern and the rover are three text files of 469, 114 and 291 lines. | docs/guide/showcase.md docs/guide/start/templates.md |
| The Last Lamplighter | docs/guide/showcase.md docs/guide/start/templates.md |
| Still, from the game. A top-down shooter aimed with the pointer: four waves and a boss. | docs/guide/showcase.md docs/guide/start/templates.md |
| The snow halt | docs/guide/showcase.md docs/guide/start/templates.md |
| Film, 16 seconds. Falling snow, steam and lamplight, on a station high in the mountains. | docs/guide/showcase.md docs/guide/start/templates.md |
| The last note | docs/guide/showcase.md docs/guide/start/templates.md |
| Film, 33 seconds. Wool grown strand by strand, a beard that swings, a lens that keeps one distance sharp. | docs/guide/showcase.md docs/guide/start/templates.md |
| The armada | docs/guide/showcase.md docs/guide/start/templates.md |
| Still. One figure before an immense gate, and ships as tall as mountains. | docs/guide/showcase.md docs/guide/start/templates.md |
| Films are drawn frame by frame by the engine, not in real time. Cinder runs live, here in the page; Ballast and The Last Lamplighter are ... | docs/guide/showcase.md docs/guide/start/templates.md |
| Say what you want. Watch it land. See the proof. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| One line installs frost, the one program you need. A second makes a finished small game, set up for your agent. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| curl -fsSL https://coldwave.sh/install \| sh | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| frost new mygame --template platformer --agent claude | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| frost dev mygame/game.toml | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Six of the nine templates, each a finished game to start from. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| platformer | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| ballast | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| arena | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| shooter | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| breaker | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| flint | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Ask in plain words. Your agent plays the game through the engine's own protocol: it steps it, holds its input and reads its world. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| When he lights a lantern, turn the moon red. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| game_tryPlays input and reads what came of it, in one call. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| change_proveAdds one line to the game's script and proves the change. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| frame_captureTakes the picture at the step it changed. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Works with Claude Code, Codex and Cursor. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| The engine plays the recorded run again with the same presses, and names the first step that differs. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Identical to step 266. First difference at step 267: the tint of the sky. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| frost testReplays the recorded run and names the first step that differs. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| frost playtestPlays the game from its start and answers won, lost or stuck. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Left, the run as recorded. Right, the run with the agent's line. | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| As recorded | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| With the new line | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| One plain prompt in an empty folder became a platformer exported for the desktop and the web in {{facts:agents.one_prompt.median_s\|.0}} ... | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test + facts |
| That is the median of {{facts:agents.one_prompt.runs}} runs by {{facts:agents.one_prompt.harness}} with Opus 5.5 on frost {{facts:agents.... | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test + facts |
| On small game changes the same agent took a median of 0.8 minutes with Coldwave and 1.2 with Godot 4.5: the same words, 26 runs each, all... | docs/agent-harnesses.md docs/agents/benchmark.md#results docs/guide/index.md#ask-for-a-change-watch-it-land-see-the-proof docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Other engines run hot. | none |
| How Coldwave differs from the engines you may be coming from. | none |
| The other engines are as their own documentation and pricing pages describe them; Unity's CLI and Unreal's MCP server as read on 29 Decem... | https://docs.unity.com/en-us/unity-cli/replace-mcp-server-unity-cli@2026-12-29 https://dev.epicgames.com/documentation/unreal-engine/unreal-mcp-in-unreal-editor@2026-12-29 |
| Five things it does the light way. | README.md#what-it-is |
| Tiny | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is |
| A whole game in {{said:docs/guide/start/templates.md#what-a-browser-downloads\|2.0 MB}}. | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is |
| An export takes the smallest prebuilt player that has every part your game uses, and leaves the rest out. | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is |
| {{said:docs/guide/start/templates.md#what-a-browser-downloads\|2.0 MB}}Pong, as this site sends it to a browser; {{facts:templates.pong.w... | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is + facts |
| {{facts:templates.pong.desktop_bytes\|mb}}Pong, on the desktop | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is + facts |
| {{facts:templates.embers.web.webgpu.brotli\|mb}}Embers, a third-person arena in 3D, in a browser, at the strongest Brotli | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is + facts |
| At the strongest Brotli3DWith gzipBuilt with frost {{facts:engine.version}}. The templates | docs/guide/start/templates.md docs/guide/performance.md#the-numbers README.md#what-it-is + facts |
| Fast | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame |
| {{facts:perf.scenes.game.frame_ms\|.2}} ms of a 16.67 ms frame. | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame + facts |
| A stress scene stepped, drawn and waited for: 2,000 sprites, 300 physics bodies and 200 scripted units. The rest of the frame is yours. | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame |
| {{facts:perf.starts.platformer.cold_ms}} msfrom the command to the first frame of Cinder, cold | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame + facts |
| {{facts:perf.starts.empty.cold_ms}} msthe same, for an empty scene | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame + facts |
| {{rest:perf.scenes.game.frame_ms/16.67}}of a frame at 60 Hz left for your game | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame + facts |
| {{facts:perf.machine}}, {{facts:perf.build}}, at 960 × 540 unless said. All the numbers | docs/guide/performance.md#the-numbers docs/guide/performance.md#start-to-the-first-frame + facts |
| Exact | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| Every run replays, to the checksum. | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| The same input plays out the same game, on the desktop and in a browser. So a recorded play session is your test. | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| 60fixed steps a second | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| 1checksum a step: a 16-digit fingerprint of the whole game | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| 16players in a room by rollback, each sending only input | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| frost test mygame | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| mygame/game.toml: FAILED: at step 2881 e3.21.Transform.x is 232.0 and was 233.0 (57 more values differ there); last written by script mai... | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| One number of this game's script changed: the speed of the rings of orbs, 38 to 76. As recorded he passes between them; with the faster r... | docs/guide/concepts/runs.md#the-recorded-run-is-the-test docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/guides/networking.md docs/guide/index.md#a-play-session-is-your-test |
| Agent-native | docs/guide/concepts/protocol.md docs/agent-harnesses.md docs/agents/index.md |
| Your agent gets the same controls you do. | docs/guide/concepts/protocol.md docs/agent-harnesses.md docs/agents/index.md |
| The engine is a server. The editor, the terminal and a coding agent are equal clients of one protocol: step the game, hold its input, rea... | docs/guide/concepts/protocol.md docs/agent-harnesses.md docs/agents/index.md |
| {{facts:protocol_commands}}protocol commands | docs/guide/concepts/protocol.md docs/agent-harnesses.md docs/agents/index.md + facts |
| {{facts:mcp_tools}}tools an agent is listed first; it asks for more when a task needs them | docs/guide/concepts/protocol.md docs/agent-harnesses.md docs/agents/index.md + facts |
| 2,600tokens for the core of the reference, which lives offline in frost | docs/guide/concepts/protocol.md docs/agent-harnesses.md docs/agents/index.md |
| One protocol{{facts:protocol_commands}} commands | measured: facts.json |
| {{protocol:game.step game.seek input.set world.get world.set world.spawn script.reload frame.capture frame.at blame.value blame.pixel cha... | measured: facts.json |
| Fusion, an opt-in preview | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| Your C#, with no .NET in the game. | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| Fusion is Coldwave's own C# compiler. It compiles the C# you already write to machine code for desktops and phones and to one WebAssembly... | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| {{said:docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026\|3,972,433/905,458}}×fewer instructions a step than .N... | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| {{said:docs/fusion-native.md#the-inspector\|13 of 18}}benchmark loops go four rows at a time: 11 by the compiler itself, 2 written so by ... | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| 1line in game.toml asks for it: fusion = "native" | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| {{facts:fusion.fusion_bytes\|n}} as Fusion's machine code{{facts:fusion.dotnet_bytes\|n}} with .NET's runtime inside | measured: facts.json |
| the line for Xthe line for Ythe loop | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| integrate.cs, as you write it | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| arm64, what a Mac or a phone runs | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| A line of C# becomes one multiply and one add for four rows at once, with no call into a runtime and no collector in between. Where Fusio... | docs/fusion-native.md#the-inspector docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/guide/guides/fusion.md#measured docs/guide/guides/fusion.md#what-fusion-does-without-asking docs/guide/guides/fusion.md#known-faults docs/fusion-native.md#the-inspector |
| Small, and all there. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| 2D and 3D, physics, light, animation, interface, sound and multiplayer, in Luau or C#. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Write it in Luau or C# | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| The same calls in both. Save a script and the running game takes the change, with the score kept. From the basics example, with its middl... | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| 3D, on Jolt | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Models, materials, shadows, a sky, baked light that follows a moving lamp, and ground 4 km a side. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| 2D, on Box2D | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Sprites, tilemaps, lights by layer, skeletons and skins. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Models as text | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| The same file gives the same model, byte for byte, on every machine we tested: arm64, x86-64 and in a browser. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Multiplayer by rollback | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| A link is a room for up to sixteen, on a relay you run. Bots play the empty seats. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| An editor, when you want one | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| The running game in the middle, with its things, code and recorded run around it. It is one more client of the same protocol. No download... | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Find out why | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| A script debugger, a profiler with a flame graph, and blame: which line last wrote this value, and what drew this pixel. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Ship it | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| To the web on WebGPU or WebGL2, to macOS, to an iPhone and to Android. One command each. | docs/guide/index.md#what-it-can-do docs/guide/start/editor.md docs/guide/guides/3d-rendering.md docs/guide/guides/networking.md docs/guide/guides/debugging.md |
| Keep what you earn. | README.md#licence |
| Make games with Coldwave and sell them. The source is available: change the engine and share it. You may not sell it as a game engine. Th... | README.md#licence |
| $0to usefor any game, commercial included | README.md#licence |
| 0%of your salesno fee and no revenue share | README.md#licence |
| 0accountsnothing to sign up for | README.md#licence |
| 0telemetrythe engine reports nothing | README.md#licence |
| Few parts, each chosen. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| And one program, frost, that makes, plays, checks, tests, profiles and exports a game. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Core | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Rust | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Gameplay | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Luau or C#live reload in both | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| C# compiler | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| .NET ahead of timeor Fusion, in preview | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Physics | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Box2D and Jolt2D and 3D | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Drawing | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| WebGPUWebGL2 where a browser has none | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Time | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| 60 fixed steps a secondone checksum each | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Network | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Rollbackplayers send only input | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| A game | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Texta project file, TOML scenes, scripts | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| frost, all {{facts:command_count}} commandsthe six of a first hour are lit | measured: facts.json |
| {{commands:new dev check test prove playtest export mcp}} | measured: facts.json |
| {{facts:session.0.command}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.0.output.0\|line}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.1.command}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.1.output.0\|line}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.2.command}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.2.output.0\|line}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.2.output.1\|line}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| {{facts:session.2.output.2\|line}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| Works today, in {{facts:engine.version}} | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs + facts |
| 2D and 3D games in Luau or C#, on macOS on Apple silicon, where everything is built and tested. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Export to the web, the desktop, an iPhone and Android. Played in the iPhone simulator and an Android emulator; no real phone yet. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Physics, navigation, interface, sound, animation, a profiler, a script debugger, and multiplayer by rollback. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Not yet | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| The download is for macOS on Apple silicon only, and is not signed. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Linux builds from source, and its tests passed on an earlier version; a window, sound and a real GPU are untried. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| Windows is early: built from source and run by hand, as an experiment, with no C# yet. Consoles are planned. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| What works today is the full list, area by area, kept true with each change. | README.md#what-it-is README.md#what-works-today-and-what-does-not docs/guide/concepts/runs.md#one-rule-fixed-steps docs/guide/status.md#where-your-game-runs |
| A running game in ten minutes. | docs/guide/start/install.md README.md#your-first-game-in-five-minutes |
| Paste one line. Then change a number in a script and watch the game take it while it runs. | docs/guide/start/install.md README.md#your-first-game-in-five-minutes |
| macOS on Apple silicon, or build it from source. | docs/guide/start/install.md README.md#your-first-game-in-five-minutes |
| A small, fast game engine for 2D and 3D. Rust, Luau and C#, one protocol for people and agents. | README.md#what-it-is |
| In this group: 3 films. | docs/guide/showcase.md#the-marsh-before-sunrise docs/guide/showcase.md#the-drowned-hall docs/guide/showcase.md#the-snow-halt |
| Film · 0:14The marsh before sunriseA place out of doors: mist that lies in layers, still water and wet boards that mirror the lamps, and ... | docs/guide/showcase.md#the-marsh-before-sunrise |
| Film · 0:16The drowned hallStill water that mirrors a fallen hall, sun in shafts through its windows, and a stag that walks out to a sea ... | docs/guide/showcase.md#the-drowned-hall |
| Film · 0:16The snow haltDeep snow at blue hour, warm windows, and a train that comes out of the falling snow with its lamp lit.3D | docs/guide/showcase.md#the-snow-halt |
| In this group: 1 film. | docs/guide/showcase.md#the-last-note |
| Film · 0:33The last noteSanta finds a pinball machine that is an orchestra, and plays Jingle Bells on it, all but its last note.Look at: ... | docs/guide/showcase.md#the-last-note |
| In this group: 1 film. | docs/guide/showcase.md#made-from-text |
| Film · 0:30Made from textThree text files. The engine makes game models of them: a lantern, a fox and a carrier, the last two with bones.... | docs/guide/showcase.md#made-from-text |
| In this group: 4 films. | docs/guide/showcase.md#earlier-places |
| Film · 0:18The armadaA fleet of ships as tall as mountains sails over a living world into the sunrise, and home to a gate where one perso... | docs/guide/showcase.md#earlier-places |
| Film · 0:40Last rain at OtherynA dark city at the end of the day, with another city hanging from a flying creature above it. One unbroken... | docs/guide/showcase.md#earlier-places |
| Film · 0:24Vaura CutA small light on the floor of a black crater. The view falls towards it from far above until the sun clears the rim a... | docs/guide/showcase.md#earlier-places |
| Film · 0:15SennarowA city of lanterns built into giant trees at night, its walks and bridges strung round a waterfall.Built for this film... | docs/guide/showcase.md#earlier-places |
| In this group: 3 films. | docs/guide/showcase.md#large-scenes |
| Film · 0:14The bistro's streetAbout two and a half million triangles: one glide down a Paris street after sunset, its sixty lamps lit and... | docs/guide/showcase.md#large-scenes |
| Film · 0:37The bistro, insideA test scene far larger than a small game: through the door of a Paris bistro and over its tables, lit by it... | docs/guide/showcase.md#large-scenes |
| Film · 0:40Zero-DayAbout six million triangles lit only by glowing panels, the light baked once before play, over a floor that mirrors th... | docs/guide/showcase.md#large-scenes |
| In this group: 1 plays live in this page, 1 film, 1 picture. | docs/site/MEDIA.md#the-front-pages-test-22-december-2026 docs/guide/start/templates.md#games-to-start-from docs/site/MEDIA.md#the-front-pages-change-22-december-2026 |
| $ frost test mygame mygame/game.toml: FAILED: at step 2881 e3.21.Transform.x is 232.0 and was 233.0 (57 more values differ there); last w... | docs/site/MEDIA.md#the-front-pages-test-22-december-2026 |
| Play in your browser · {{play:platformer.gpu}} CinderCarry the last ember through the ruins and light the beacon: a side-scroller with en... | docs/guide/start/templates.md#games-to-start-from + facts |
| As recordedWith the new linePlay both · 0:06Cinder, after one lineA coding agent adds one line to the game's script, and the recorded run... | docs/site/MEDIA.md#the-front-pages-change-22-december-2026 |
| Nothing here matches all of that. Clear the filters | none |
| In this group: 2 films. | docs/guide/showcase.md#scrap-riot |
| Film · 0:23Scrap RiotA whole game first made in Unity and ported, its gameplay rewritten in Luau: a factory brawler where a robot you sho... | docs/guide/showcase.md#scrap-riot |
| Film · 0:05Scrap Riot, the Head PressScrap Riot's last fight, at the end of the fourth floor.2DLuau | docs/guide/showcase.md#scrap-riot |
| In this group: 6 play live in this page, 1 plays live on another page. | docs/guide/start/templates.md#games-to-start-from docs/guide/guides/csharp.md#running-in-this-page |
| Play · {{play:shooter.gpu}} The Last LamplighterA top-down shooter aimed with the pointer, four waves and a boss.WASD or arrows move · th... | docs/guide/start/templates.md#games-to-start-from + facts |
| Play · {{play:ballast.gpu}} BallastA physics puzzle in three rooms: a crate on a switch, a lift, a seesaw, a drawbridge on a chain.← → or... | docs/guide/start/templates.md#games-to-start-from + facts |
| Play · {{play:arena.gpu}} VigilOne screen, waves of enemies, shooting, a score and lives.Arrows or WASD move · Space shines · Esc pausesT... | docs/guide/start/templates.md#games-to-start-from + facts |
| Play · {{play:breaker.gpu}} BreakerA brick breaker with three levels, capsules and a combo.A D or ← → move · Space or Enter launches · Es... | docs/guide/start/templates.md#games-to-start-from + facts |
| Play · {{play:pong.gpu}} PongTwo paddles and a ball for two players on one keyboard: the smallest whole game, one script.W and S move the... | docs/guide/start/templates.md#games-to-start-from + facts |
| Play · {{play:blank.gpu}} BlankOne square that moves: a project file with every key written out, to start from nothing.Arrows or WASD mov... | docs/guide/start/templates.md#games-to-start-from + facts |
| Live · on the C# pageA galaxy in C#C# in the browser: six thousand motes moved by C# that Fusion, the engine's own compiler, turned into ... | docs/guide/guides/csharp.md#running-in-this-page |
| In this group: 2 pictures. | docs/guide/showcase.md#the-box-look |
| BeforeAfterShopSettingsTitleHUDThe box lookRounded corners, borders, soft shadows and gradients for any panel or button. Drag the line to... | docs/guide/showcase.md#the-box-look |
| PictureThe box look, an inventoryA health bar, a settings panel and an inventory of item cards, each box with its own corners, border, gl... | docs/guide/showcase.md#the-box-look |
| Coldwave's own C# compiler, an opt-in preview | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#the-same-result-everywhere docs/fusion-native.md#decision-record docs/guide/guides/fusion.md#known-faults |
| Fusion compiles the C# you already write to machine code for desktops and phones and to one WebAssembly module for the web, with no .NET ... | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#the-same-result-everywhere docs/fusion-native.md#decision-record docs/guide/guides/fusion.md#known-faults |
| {{facts:fusion.fusion_bytes\|n}} bytesThe engine's small test game's own library on a desktop. With .NET's runtime inside, the same game'... | measured: facts.json |
| 4.4 times fewerInstructions a step than .NET ahead of time, adding two arrays into a third as a game plays it: 905,458 against 3,972,433.... | docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 |
| 13 of 18Of the benchmark's loops over rows go four rows at a time: 11 by the compiler itself, with nothing promised by the author, and 2 ... | docs/fusion-native.md#the-inspector docs/fusion-native.md#four-rows-at-a-time |
| What is measured, in instructions and not in timed speed: a whole game's step, Vigil's as played, takes 180,400 instructions as Fusion's ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion CHANGES.md#052 docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net docs/guide/guides/csharp.md#shipping-a-c-game |
| How to use itWhat of C# compiles todayWhat is measured, and where it is behind | none |
| One file, and Fusion compiles all of it. | none |
| Two thousand fireflies round three lanterns: the whole script of a small game. It uses much of C# on purpose, and the mark [FusionCompile... | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| No .NETIn the exported game. Its C# is a library of 116,408 bytes of machine code, bounds checks included. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| The same worldAfter 600 recorded steps, to the bit, as when .NET runs the same file, and again after a reset and after jumps in time. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| 2 of 6 loopsGo four rows at a time: one by itself, one written by hand. frost fusion inspect says of the others what is in their way. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| One fileThe whole script of a small game, in the C# you know. Coldwave is the engine's library; every other name is .NET's. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| State that rewindsThe struct marked [State] lives in the world, so a rewind or a save puts it back. | docs/guide/guides/csharp.md#what-your-script-keeps |
| Enums, interfaces, tuplesAn interface whose method gives back two named numbers. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| Classes, and switch patternsA lantern pulls or pushes by a switch over ranges. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| One sine everywhereMaths.Sin is compiled into the game, so it gives the same bits on a Mac, on a phone and in a page. | docs/fusion-native.md#maths-in-the-module |
| GenericsINumber<T>: written once, compiled for each type that uses it. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| ColumnsFlyColumns is the game's own component, lent as columns of numbers: all the X, then all the Y. | docs/guide/guides/fusion.md#what-fusion-compiles |
| Objects, and nothing to collectA list and four objects made in every step. They live in the step's own memory, which is let go whole when... | docs/fusion-native.md#the-steps-arena-arrays-lists-spans-and-objects |
| Four at a time, unaskedTwo moves, two bounces and a square root, as anyone would write them. The inspector says: four rows at a time. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 docs/fusion-native.md#four-rows-at-a-time |
| Dictionaries, lists, lambdasA dictionary keyed by a tuple, foreach that takes its pairs apart, and a sort by a lambda. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| Exceptions and textAn exception of the game's own, caught, and a text with formatted numbers in it, letter for letter what .NET writes. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| Vectors by handVector128 is .NET's own. Each operation is one instruction, and the lanes are added in the order you wrote. | docs/fusion-native.md#vectors-written-by-hand-10-dec-2026 |
| CoroutinesA walk told in order, waiting on the game's clock. The world keeps where it stopped, so a rewind puts that back too. | docs/fusion-native.md#coroutines-since-12-dec-2026 |
| The engine, from C#Things made while the game plays, their fields set, and chance from the game's own seed. | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| What to take from it: you write a class, a dictionary or a coroutine as you would anywhere, and the compiler takes the file whole or name... | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| What compiles, what does not yet, what is planned. | none |
| The C# in this list is held to the compiler's own tests: when something under "Not yet" starts to compile, this page is not built until t... | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 |
| Planned means written down as work to do, in the engine's own list; it has no date, and nothing here is promised for 1.0 yet. If you need... | docs/fusion-native.md#the-language-feature-by-feature-22-dec-2026 docs/fusion-native.md#not-done-in-the-order-it-should-be docs/fusion-native.md#built-and-not-run docs/guide/guides/fusion.md#loops-on-threads docs/guide/guides/fusion.md#writing-vectors-by-hand docs/guide/guides/csharp.md#jobs-async-and-await |
| One loop, from your C# to the processor. | none |
| One small loop from the benchmark set, at three stages of the same build. Each colour is one piece of the C#, followed across: the loop's... | docs/fusion-native.md#one-loop-at-each-stage |
| Assembly from zero: what you are looking at. | none |
| What it isMachine code is the list of steps a processor runs, and assembly is that list written as text. Each line is one small step: loa... | none |
| How to read a lineThe first word is what to do, the rest is where: fadd.4s v2, v2, v3 adds v3 to v2 and keeps the result in v2. Names lik... | none |
| Why look at itIt is where a claim about speed can be checked. You can count what one turn of your loop costs, see that it moves four rows... | none |
| You never write any of this. These are the instructions the loop above uses, in each language. | none |
| What to take from it: the shape of your loop survives. Its test, its two lines and its step are still there on the right, each as a few i... | none |
| What it is, and why. | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#why |
| Fusion is the engine's own compiler for the C# you already write for your game. It tries every method of every script and of the librarie... | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#why |
| On a desktop and a phoneMachine code, in one library beside the player. Nothing is compiled while the game plays, so it runs where a JIT ... | docs/fusion-native.md#decision-record docs/fusion-native.md#the-default-and-why |
| On the webOne WebAssembly module that the page runs beside the player. The browser downloads no .NET. | docs/guide/guides/fusion.md#exporting |
| While you workfrost dev, frost run and frost test go on running your C# under .NET, so live reload and the debugger work as for any C# sc... | docs/guide/guides/fusion.md#while-you-work |
| No .NET in the gameA game compiled ahead of time by .NET carries .NET's runtime in its library: {{facts:fusion.dotnet_bytes\|n}} bytes fo... | facts docs/fusion-native.md#why + facts |
| One compiler's code everywhereThe module a browser runs and the machine code a desktop runs are made from the same bytes, so the web and ... | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#why |
| Plain C at the endWhat is compiled for the target is C11 with no runtime library beside it, which every platform with a C compiler takes.... | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#why |
| .NET stays. It is the way that always works: any C# your game has, on any target. Fusion takes only what it compiles whole, and a game is... | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#why |
| From C# to machine code. | docs/fusion-native.md#the-pipeline-stage-by-stage docs/fusion-native.md#the-optimiser |
| Fusion's own stages are outlined. They make one module from your C#, the same bytes for every target. A page runs it as it is; for a desk... | docs/fusion-native.md#the-pipeline-stage-by-stage docs/fusion-native.md#the-optimiser |
| How its loops go wide. | none |
| Loops four rows at a timeA counted loop over a part's rows, an array or a list is written twice: four rows at a time with 128-bit instruc... | docs/fusion-native.md#four-rows-at-a-time |
| Proved, never promisedIn C, a loop that stores through one pointer and reads through another is only made wide when its author swears the... | docs/fusion-native.md#what-we-learned-from-burst docs/fusion-native.md#four-rows-at-a-time |
| Maths compiled into the gameSine, cosine, tangent, arc tangent, exponential, logarithm and power are musl's routines written in C# and co... | docs/fusion-native.md#maths-in-the-module |
| Bounds-checkedThe machine code works inside one buffer the player owns, and is compiled with a check before every load and store, so comp... | docs/fusion-native.md#the-door docs/fusion-native.md#the-pipeline-stage-by-stage docs/guide/guides/fusion.md#what-fusion-compiles |
| An array filled through a member whose count is a field beside it. A C compiler leaves this loop one element at a time unless its author ... | docs/fusion-native.md#four-rows-at-a-time docs/fusion-native.md#the-inspector |
| The inspector. | docs/fusion-native.md#the-inspector |
| Performance you can read, not guess. frost fusion inspect game.toml names the scripts Fusion compiles, the module's size, and each loop o... | docs/fusion-native.md#the-inspector |
| The output is the same for the same game, so two runs diff clean, and --json gives the same facts to a tool. There is no switch for fast ... | docs/fusion-native.md#the-inspector |
| Not built yet: every method with its verdict, the stages side by side from your C# to the machine code, what the optimiser proved at each... | docs/fusion-native.md#the-inspector |
| What frost fusion inspect printed for the engine's eleven benchmark kernels. Every loop over rows goes four rows at a time, or says the f... | docs/fusion-native.md#the-inspector benches/fusion/README.md#fusion-against-net |
| Numbers, honestly. | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| These numbers are rough. They were measured on 9 December 2026 on an Apple M4 Max, on a busy machine; treat them as rough. Five rounds of... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| Milliseconds a step through the engine, the lowest of a row in bold: one script's whole span, with what the player does for it (lending i... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| Fusion is ahead of both .NET routes on six of the nine kernels, level with .NET's JIT on one (maths.cs, inside the spread) and behind on ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| The step alone on arm64, in milliseconds: Fusion's machine code and nothing of the player, before and after its loops learnt ifs, sums an... | docs/fusion-native.md#the-benchmark-set-before-and-after-the-loops-of-9-dec-2026 |
| A whole game's step is a tenth less work: Vigil as played, 180,400 instructions a step against 200,100 for .NET ahead of time (21 Decembe... | docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion |
| Where it is behind today | none |
| A call of the engine. A single read of a number, World.Get by its site's key, costs 290 instructions against 123 for .NET ahead of time. | docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/fusion-native.md#calls-into-the-engine |
| A dictionary. 0.339 ms against 0.269 for .NET ahead of time (and ahead of .NET's JIT at 0.550). Since this table, Fusion's dictionary kee... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/fusion-native.md#why-the-table-kernel-is-behind-9-dec-2026-read-from-its-machine-code |
| Text. 0.085 ms against .NET's JIT at 0.075. Fusion's own code for it is now 0.007 ms of that: the rest is the player's fixed work around ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/fusion-native.md#the-same-object |
| Maths. Level: 0.237 ms against .NET's JIT at 0.221, inside the spread, and ahead of .NET ahead of time at 0.353. Since this table, a loop... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/fusion-native.md#maths-in-the-module |
| The size of a large game's code. For one 3D game written in C#, Fusion's desktop library is 3.25 MB (3,254,136 bytes; 1.19 MB with gzip) ... | docs/fusion-native.md#the-open-worlds-library-after-the-size-cuts-10-dec-2026 docs/fusion-native.md#checks-proved-away-never-dropped-10-dec-2026 docs/fusion-native.md#why + facts |
| Not measured yet. A whole game's start to its first frame and its median step, .NET in a browser, a phone, and allocations. And we have m... | docs/fusion-native.md#the-open-world-fusion-against-net-9-dec-2026 docs/fusion-native.md#the-benchmark-set-before-and-after-the-loops-of-9-dec-2026 |
| How to use it. | docs/fusion-native.md#what-an-author-types-and-sees |
| One line in the project file, for a game whose every C# script Fusion compiles whole. Every export of the game, desktop, iOS, Android and... | docs/fusion-native.md#what-an-author-types-and-sees |
| frost check says each script's way before any export. Here are its lines about the C# of two of the engine's test games. In the first, ev... | docs/fusion-native.md#what-an-author-types-and-sees |
| In the second, one script reads events with a foreach, which Fusion does not compile yet. The line names the method, the line and the rea... | docs/fusion-native.md#what-an-author-types-and-sees |
| Whole means wholeFusion tries every method of the script and of the libraries it is compiled with, marked [FusionCompile] or not, and eac... | docs/fusion-native.md#what-an-author-types-and-sees |
| A game that is not whole ships .NETOne method Fusion does not compile, for any reason, leaves the game to .NET, as it always was. The exp... | docs/fusion-native.md#what-an-author-types-and-sees |
| A machine that cannot make the codeWith no C compiler on the exporting machine, the export prints one line with the reason and compiles t... | docs/fusion-native.md#when-it-falls-back-to-net-and-how-you-know |
| Ask for .NETfusion = "dotnet" exports the game with .NET on every target. An exported game says which it is: frost run prints a line a sc... | docs/fusion-native.md#what-an-author-types-and-sees |
| Exporting C# needs frost with C# and the .NET SDK, version 10 or later, on the machine you export from; Fusion's machine code also needs ... | docs/guide/guides/fusion.md#exporting docs/fusion-native.md#when-it-falls-back-to-net-and-how-you-know |
| What it does not do yet. | docs/fusion-native.md#not-done-in-the-order-it-should-be |
| It is a preview, not the default. A game in C# ships compiled ahead of time by .NET, also a game Fusion compiles whole, unless it asks fo... | docs/fusion-native.md#the-default-and-why |
| Some of C# and some of the engine's calls. The table above names them. A game that uses one is not whole, and ships .NET. | docs/fusion-native.md#not-done-in-the-order-it-should-be |
| Some loops stay one row at a time. A column or an array of doubles, a long, a span, a call that was not folded in, a whole number divided... | docs/fusion-native.md#four-rows-at-a-time |
| Where it has run. macOS on Apple silicon is where it is built and tested. The iPhone simulator and an Android emulator have played a game... | docs/fusion-native.md#built-and-not-run |
| Games of both kinds. A game with some scripts whole and some not is .NET's whole by default. | docs/fusion-native.md#which-games |
| The Fusion guideGameplay in C#The engine's performanceWhat works today | none |

## Every number, and where it was measured

Each `{{facts:...}}` a page shows, its value as shown, and how it is measured: `scripts/site_facts` runs the engine itself (`--ven`, `--ven-csharp`) and reads the gate's output (`--budgets`) and the games' repositories (`--caravan`, `--scrap-riot`), and writes `docs/site/facts.json`.

| Fact | Shown as | Measured by |
| --- | --- | --- |
| `agents.one_prompt.engine` | 0.5.0 r556 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.harness` | Claude Code | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.median_s` | 92 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.model` | claude-opus-5-5 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.passed` | 5 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.runs` | 5 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `budgets.web_empty_gpu_mb` | 0.82 | exported with the 0.5.0 download (r575) in an empty home: fixtures/empty, the pong template, fixtures/csharp/again |
| `caravan.cs_files` | 167 | Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file |
| `caravan.run_checksum` | 765740dff6e9adc2 | Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file |
| `caravan.run_steps` | 1,704 | Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file |
| `command_count` | 38 | `frost help`, which names every command that `frost` runs |
| `csharp_web.webgl2.gzip` | 4.0 MB | `frost export web fixtures/csharp/again/game.toml` with C#, the gate's own measure |
| `csharp_web.webgpu.gzip` | 3.2 MB | `frost export web fixtures/csharp/again/game.toml` with C#, the gate's own measure |
| `empty_game.desktop_bytes` | 8.1 MB | the blank template exported with `frost export web` and `desktop` |
| `empty_game.web.webgl2.gzip` | 2.9 MB | the blank template exported with `frost export web` and `desktop` |
| `empty_game.web.webgpu.gzip` | 2.0 MB | the blank template exported with `frost export web` and `desktop` |
| `engine.revision` | r792 | `frost --version` |
| `engine.version` | 0.5.5 | `frost --version` |
| `fusion.dotnet_bytes` | 1,685,024 | `frost export desktop fixtures/csharp/fusion/game.toml --files loose` by `frost` with C#, with `FROST_FUSION_NATIVE=1` (Fusion's machine code, `csharp/fusion.dylib`) and `=0` (.NET ahead of time, `csharp/scripts.dylib`): the game's own library in bytes, Darwin arm64; the player is the same on both routes |
| `fusion.dotnet_bytes` | 1685024 | `frost export desktop fixtures/csharp/fusion/game.toml --files loose` by `frost` with C#, with `FROST_FUSION_NATIVE=1` (Fusion's machine code, `csharp/fusion.dylib`) and `=0` (.NET ahead of time, `csharp/scripts.dylib`): the game's own library in bytes, Darwin arm64; the player is the same on both routes |
| `fusion.fusion_bytes` | 50,168 | `frost export desktop fixtures/csharp/fusion/game.toml --files loose` by `frost` with C#, with `FROST_FUSION_NATIVE=1` (Fusion's machine code, `csharp/fusion.dylib`) and `=0` (.NET ahead of time, `csharp/scripts.dylib`): the game's own library in bytes, Darwin arm64; the player is the same on both routes |
| `fusion.fusion_bytes` | 50168 | `frost export desktop fixtures/csharp/fusion/game.toml --files loose` by `frost` with C#, with `FROST_FUSION_NATIVE=1` (Fusion's machine code, `csharp/fusion.dylib`) and `=0` (.NET ahead of time, `csharp/scripts.dylib`): the game's own library in bytes, Darwin arm64; the player is the same on both routes |
| `mcp_tools` | 11 | `frost mcp`'s `tools/list` |
| `measured` | 2026-12-29 | the day `scripts/site_facts` ran |
| `perf.build` | frost 0.5.2 r627, release build | `scripts/perf` with a release build of `frost`, read by `scripts/site_facts --perf`: the machine, chip and build it measured on |
| `perf.chip` | Apple M4 Max | `scripts/perf` with a release build of `frost`, read by `scripts/site_facts --perf`: the machine, chip and build it measured on |
| `perf.machine` | Apple M4 Max, 14 cores, 36 GB | `scripts/perf` with a release build of `frost`, read by `scripts/site_facts --perf`: the machine, chip and build it measured on |
| `perf.scenes.bodies.frame_ms` | 2.94 ms | `frost bench --draw --json stress/bodies/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 to 7.83 |
| `perf.scenes.bodies.load` | 7.56 to 7.83 | `frost bench --draw --json stress/bodies/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 to 7.83 |
| `perf.scenes.bodies.step_ms` | 1.84 ms | `frost bench --draw --json stress/bodies/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 to 7.83 |
| `perf.scenes.boids.frame_ms` | 0.473 ms | `frost bench --draw --json demos/boids/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.34 to 7.36 |
| `perf.scenes.boids.load` | 7.34 to 7.36 | `frost bench --draw --json demos/boids/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.34 to 7.36 |
| `perf.scenes.boids.step_ms` | 0.177 ms | `frost bench --draw --json demos/boids/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.34 to 7.36 |
| `perf.scenes.bunnymark.frame_ms` | 0.418 ms | `frost bench --draw --json demos/bunnymark/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.bunnymark.load` | 7.36 | `frost bench --draw --json demos/bunnymark/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.bunnymark.step_ms` | 0.13 ms | `frost bench --draw --json demos/bunnymark/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.crowd.frame_ms` | 0.929 ms | `frost bench --draw --json fixtures/crowd/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 |
| `perf.scenes.crowd.load` | 6.27 | `frost bench --draw --json fixtures/crowd/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 |
| `perf.scenes.crowd.step_ms` | 0.00733 ms | `frost bench --draw --json fixtures/crowd/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 |
| `perf.scenes.embers-1080.frame_ms` | 2.7 | `frost bench --draw --json fixtures/embers/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 5.84 to 6.01 |
| `perf.scenes.embers-1080.frame_ms` | 2.7 ms | `frost bench --draw --json fixtures/embers/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 5.84 to 6.01 |
| `perf.scenes.embers-1080.frame_ms` | 2.70 | `frost bench --draw --json fixtures/embers/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 5.84 to 6.01 |
| `perf.scenes.embers-1080.load` | 5.84 to 6.01 | `frost bench --draw --json fixtures/embers/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 5.84 to 6.01 |
| `perf.scenes.embers.frame_ms` | 1.38 ms | `frost bench --draw --json fixtures/embers/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.97 to 7.34 |
| `perf.scenes.embers.load` | 6.97 to 7.34 | `frost bench --draw --json fixtures/embers/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.97 to 7.34 |
| `perf.scenes.embers.step_ms` | 0.0506 ms | `frost bench --draw --json fixtures/embers/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.97 to 7.34 |
| `perf.scenes.figures.frame_ms` | 0.933 ms | `frost bench --draw --json stress/figures/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.figures.load` | 7.56 | `frost bench --draw --json stress/figures/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.figures.step_ms` | 0.0458 ms | `frost bench --draw --json stress/figures/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.game.frame_ms` | 0.97 | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.game.frame_ms` | 0.97 ms | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.game.load` | 7.83 | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.game.overlapped_ms` | 0.684 ms | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.game.step_ms` | 0.236 ms | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.interface.frame_ms` | 0.328 ms | `frost bench --draw --json stress/interface/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.interface.load` | 7.36 | `frost bench --draw --json stress/interface/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.interface.step_ms` | 0.0467 ms | `frost bench --draw --json stress/interface/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.meshes-1080.frame_ms` | 1.19 ms | `frost bench --draw --json stress/meshes/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 6.27 |
| `perf.scenes.meshes-1080.load` | 6.27 | `frost bench --draw --json stress/meshes/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 6.27 |
| `perf.scenes.meshes.frame_ms` | 0.719 ms | `frost bench --draw --json stress/meshes/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.meshes.load` | 7.56 | `frost bench --draw --json stress/meshes/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.meshes.step_ms` | 0.00504 ms | `frost bench --draw --json stress/meshes/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.office-1080.frame_ms` | 0.959 ms | `frost bench --draw --json stress/office/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 6.01 |
| `perf.scenes.office-1080.load` | 6.01 | `frost bench --draw --json stress/office/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 6.01 |
| `perf.scenes.office.frame_ms` | 0.879 ms | `frost bench --draw --json stress/office/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.office.load` | 7.56 | `frost bench --draw --json stress/office/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.office.step_ms` | 0.0917 ms | `frost bench --draw --json stress/office/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.56 |
| `perf.scenes.platformer.frame_ms` | 0.586 | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 to 6.73 |
| `perf.scenes.platformer.frame_ms` | 0.586 ms | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 to 6.73 |
| `perf.scenes.platformer.frame_ms` | 0.59 | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 to 6.73 |
| `perf.scenes.platformer.load` | 6.27 to 6.73 | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 to 6.73 |
| `perf.scenes.platformer.step_ms` | 0.0877 ms | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 6.27 to 6.73 |
| `perf.scenes.pyramid-1080.frame_ms` | 0.541 ms | `frost bench --draw --json demos/pyramid/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 6.01 |
| `perf.scenes.pyramid-1080.load` | 6.01 | `frost bench --draw --json demos/pyramid/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1920x1080; 1-minute load 6.01 |
| `perf.scenes.pyramid.frame_ms` | 0.553 ms | `frost bench --draw --json demos/pyramid/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.34 |
| `perf.scenes.pyramid.load` | 7.34 | `frost bench --draw --json demos/pyramid/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.34 |
| `perf.scenes.pyramid.step_ms` | 0.00796 ms | `frost bench --draw --json demos/pyramid/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.34 |
| `perf.scenes.sprites.frame_ms` | 1.83 ms | `frost bench --draw --json stress/sprites/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 to 7.83 |
| `perf.scenes.sprites.load` | 7.36 to 7.83 | `frost bench --draw --json stress/sprites/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 to 7.83 |
| `perf.scenes.sprites.step_ms` | 0.238 ms | `frost bench --draw --json stress/sprites/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 to 7.83 |
| `perf.scenes.tilemap.frame_ms` | 0.424 ms | `frost bench --draw --json stress/tilemap/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.tilemap.load` | 7.36 | `frost bench --draw --json stress/tilemap/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.scenes.tilemap.step_ms` | 0.00271 ms | `frost bench --draw --json stress/tilemap/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 960x540; 1-minute load 7.36 |
| `perf.starts.embers.cold_ms` | 211 | `frost run --headless --steps 1 --shot FILE.png fixtures/embers/game.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.embers.load` | 5.56 | `frost run --headless --steps 1 --shot FILE.png fixtures/embers/game.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.embers.warm_ms` | 198 | `frost run --headless --steps 1 --shot FILE.png fixtures/embers/game.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.empty.cold_ms` | 31 | `frost run --headless --steps 1 --shot FILE.png fixtures/empty/scene.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.empty.load` | 5.56 | `frost run --headless --steps 1 --shot FILE.png fixtures/empty/scene.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.empty.warm_ms` | 30 | `frost run --headless --steps 1 --shot FILE.png fixtures/empty/scene.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.platformer.cold_ms` | 62 | `frost run --headless --steps 1 --shot FILE.png fixtures/platformer/game.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.platformer.load` | 5.56 | `frost run --headless --steps 1 --shot FILE.png fixtures/platformer/game.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `perf.starts.platformer.warm_ms` | 59 | `frost run --headless --steps 1 --shot FILE.png fixtures/platformer/game.toml`, wall clock to the first frame written, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.5.2 r627, release build; 1-minute load 5.56 |
| `protocol_commands` | 137 | `frost protocol`, one line a command |
| `scrap_riot.run_checksum` | 62f6505fa4385ff7 | Scrap Riot's repository, read only: its scripts and the `replay` of its project file |
| `scrap_riot.run_steps` | 24,231 | Scrap Riot's repository, read only: its scripts and the `replay` of its project file |
| `session.0.command` | ven new mygame --template embers | docs/site/facts.json |
| `session.0.output.0` | made mygame from the template `embers`: 36 files | docs/site/facts.json |
| `session.1.command` | ven check mygame/game.toml | docs/site/facts.json |
| `session.1.output.0` | checked 22 files: <span class="ok">no problems</span> | docs/site/facts.json |
| `session.2.command` | ven test mygame | docs/site/facts.json |
| `session.2.output.0` | mygame/game.toml: <span class="ok">ok</span>: 2653 steps to run checksum 8837e2296bf76c1f, 4 shots the same | docs/site/facts.json |
| `session.2.output.1` | mygame/phone.toml: <span class="ok">ok</span>: 300 steps to run checksum 4532821ba3054850, 1 shot the same | docs/site/facts.json |
| `session.2.output.2` | tested 2 games: all passed | docs/site/facts.json |
| `template_count` | 9 | `frost new --list` |
| `templates.arena.test.steps` | 3,732 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.arena.web.webgpu.brotli` | 1.59 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.arena.web.webgpu.gzip` | 2.08 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.arena.web.webgpu.gzip` | 2.1 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.ballast.test.steps` | 2,009 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.ballast.web.webgpu.brotli` | 2.17 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.ballast.web.webgpu.gzip` | 2.85 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.ballast.web.webgpu.gzip` | 2.9 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.blank.test.steps` | 60 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.blank.web.webgpu.brotli` | 1.52 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.blank.web.webgpu.gzip` | 2.0 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.blank.web.webgpu.gzip` | 2.00 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.breaker.test.steps` | 7,236 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.breaker.web.webgpu.brotli` | 1.61 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.breaker.web.webgpu.gzip` | 2.1 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.breaker.web.webgpu.gzip` | 2.10 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.embers.test.steps` | 2,653 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.embers.web.webgpu.brotli` | 2.1 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.embers.web.webgpu.brotli` | 2.12 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.embers.web.webgpu.gzip` | 2.79 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.embers.web.webgpu.gzip` | 2.8 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.flint.test.steps` | 1,380 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.flint.web.webgpu.brotli` | 2.05 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.flint.web.webgpu.gzip` | 2.7 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.flint.web.webgpu.gzip` | 2.70 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.platformer.test.checksum` | a1c8d2c55f03d320 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.platformer.test.steps` | 3,509 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.platformer.web.webgpu.brotli` | 1.64 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.platformer.web.webgpu.gzip` | 2.1 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.platformer.web.webgpu.gzip` | 2.13 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.pong.desktop_bytes` | 8.1 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.pong.test.steps` | 2,124 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.pong.web.webgpu.brotli` | 1.5 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.pong.web.webgpu.brotli` | 1.54 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.pong.web.webgpu.gzip` | 2.0 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.pong.web.webgpu.gzip` | 2.01 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.shooter.test.steps` | 4,098 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.shooter.web.webgpu.brotli` | 1.59 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.shooter.web.webgpu.gzip` | 2.08 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |
| `templates.shooter.web.webgpu.gzip` | 2.1 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with Brotli and with gzip) and `frost bench --json` |

## Code examples not pulled from a checked file

Each block below is written in a page rather than included from a game or example that `frost check` and `frost test` pass. Move it into a checked file and include it with `::: include PATH` (or `PATH#REGION`).

128 blocks.

- `docs/guide/start/first-game.md` (lua): `local TUNING = {`
- `docs/guide/walk/2d.md` (lua): `function step(dt)`
- `docs/guide/walk/2d.md` (toml): `replay = { steps = 285, checksum = "0000000000000000" }`
- `docs/guide/walk/3d.md` (lua): `function step(dt)`
- `docs/guide/walk/3d.md` (toml): `replay = { steps = 240, checksum = "0000000000000000" }`
- `docs/guide/walk/first-person.md` (toml): `rate = { value = 3, min = 1, max = 20, step = 1, about = "the most shots a secon`
- `docs/guide/walk/first-person.md` (lua): `local WAVES = 4`
- `docs/guide/walk/first-person.md` (toml): `[target_16]`
- `docs/guide/walk/first-person.md` (toml): `[cover_d]`
- `docs/guide/from/unity.md` (csharp): `public class Hero : MonoBehaviour`
- `docs/guide/from/unity.md` (csharp): `using Coldwave;`
- `docs/guide/from/unity.md` (csharp): `Instantiate(coinPrefab, new Vector3(40, 90, 0), Quaternion.identity);`
- `docs/guide/from/unity.md` (csharp): `Thing coin = World.Spawn("Transform", "Sprite", "Coin");`
- `docs/guide/from/godot.md` (gdscript): `extends Node2D`
- `docs/guide/from/godot.md` (lua): `function step(dt)`
- `docs/guide/from/godot.md` (gdscript): `signal picked(value)`
- `docs/guide/from/godot.md` (lua): `send("picked", coin, 5)`
- `docs/guide/from/defold.md` (lua): `go.property("speed", 90)`
- `docs/guide/from/defold.md` (lua): `function step(dt)`
- `docs/guide/from/defold.md` (lua): `msg.post("/score", "picked", { value = 5 })`
- `docs/guide/from/defold.md` (lua): `send("picked", coin, 5)`
- `docs/guide/from/unreal.md` (cpp): `void AHero::Tick(float DeltaTime)`
- `docs/guide/from/unreal.md` (lua): `function step(dt)`
- `docs/guide/concepts/things.md` (toml): `[coin]`
- `docs/guide/concepts/things.md` (toml): `[components]`
- `docs/guide/concepts/runs.md` (toml): `[input]`
- `docs/guide/concepts/ecs.md` (toml): `[components]`
- `docs/guide/concepts/protocol.md` (json): `{"jsonrpc":"2.0","id":1,"method":"game.step","params":{"steps":60}}`
- `docs/guide/concepts/protocol.md` (json): `{"jsonrpc":"2.0","id":1,"method":"game.step","params":{"steps":60}}`
- `docs/guide/concepts/protocol.md` (json): `{"jsonrpc":"2.0","id":1,"method":"game.step","params":{"steps":60}}`
- `docs/guide/concepts/protocol.md` (json): `{"id":1,"jsonrpc":"2.0","result":{"checksum":"a3728cc2465e2d08","reached":false,`
- `docs/guide/guides/terrains.md` (toml): `[terrains.shore]`
- `docs/guide/guides/terrains.md` (toml): `[terrains.meadow]`
- `docs/guide/guides/terrains.md` (toml): `[meadow]`
- `docs/guide/guides/terrains.md` (toml): `rows = """`
- `docs/guide/guides/lights2d.md` (toml): `[night]`
- `docs/guide/guides/lights2d.md` (toml): `[lamp]`
- `docs/guide/guides/lights2d.md` (toml): `[torch]`
- `docs/guide/guides/lights2d.md` (toml): `[lamp]`
- `docs/guide/guides/lights2d.md` (toml): `[lamp]`
- `docs/guide/guides/3d-rendering.md` (toml): `[render]`
- `docs/guide/guides/3d-rendering.md` (wgsl): `fn fragment(world: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>`
- `docs/guide/guides/3d-rendering.md` (toml): `[sky]`
- `docs/guide/guides/3d-rendering.md` (toml): `Sky = { model = "physical", look = "desert", time = 17.75 }`
- `docs/guide/guides/3d-rendering.md` (toml): `Sky = { look = "clear", time = 17, shadows = true, reach = 60, land_shadow = tru`
- `docs/guide/guides/3d-rendering.md` (toml): `Sky = { look = "overcast", clouds = "soft", time = 16 }`
- `docs/guide/guides/3d-rendering.md` (toml): `[sky]`
- `docs/guide/guides/3d-rendering.md` (toml): `[render]`
- `docs/guide/guides/3d-rendering.md` (toml): `[render]`
- `docs/guide/guides/3d-rendering.md` (toml): `[eye]`
- `docs/guide/guides/3d-rendering.md` (json): `{"name": "floor", "mesh": "box", "material": "shape", "distance": 11.324,`
- `docs/guide/guides/models-as-text.md` (toml): `detail = 0.004`
- `docs/guide/guides/models-as-text.md` (toml): `[lantern]`
- `docs/guide/guides/models-as-text.md` (toml): `roof = { cone = [0.19, 0.04, 0.07], at = [0, 0.285, 0], round = 0.004, material `
- `docs/guide/guides/models-as-text.md` (toml): `[bone.body]`
- `docs/guide/guides/models-as-text.md` (toml): `[swing]`
- `docs/guide/guides/models-as-text.md` (lua): `function step(dt)`
- `docs/guide/guides/models-as-text.md` (toml): `# art/fox.rig.toml`
- `docs/guide/guides/animation.md` (toml): `[hero]`
- `docs/guide/guides/animation.md` (lua): `tween(entity, "Transform", "x", 280, 2.5, { ease = "in_out_quad" })`
- `docs/guide/guides/animation.md` (toml): `[sparks]`
- `docs/guide/guides/animation.md` (toml): `[scorch]`
- `docs/guide/guides/animation.md` (toml): `[flame]`
- `docs/guide/guides/animation.md` (toml): `[rain]`
- `docs/guide/guides/animation.md` (toml): `[fire]`
- `docs/guide/guides/animation.md` (lua): `emit(find("flash"), 1)`
- `docs/guide/guides/animation.md` (toml): `[components.Hero]`
- `docs/guide/guides/animation.md` (toml): `strike = { seconds = 1.5, from = "art/Ranger.glb" }`
- `docs/guide/guides/animation.md` (toml): `# art/guard.rig.toml, beside art/guard.glb`
- `docs/guide/guides/physics-start.md` (lua): `local hit = physics.linecast(x, y, x, y - 40, nil, hero) -- what the hero stands`
- `docs/guide/guides/joints.md` (toml): `[upper]`
- `docs/guide/guides/joints.md` (lua): `set(find("upper"), "Joint", "target", 60)`
- `docs/guide/guides/joints.md` (lua): `local elbow = physics.joint(find("fore"))`
- `docs/guide/guides/input.md` (lua): `-- [input.keys] look_x = "MouseDeltaX"  look_y = "MouseDeltaY"  turn_x = "PadRig`
- `docs/guide/guides/ui.md` (toml): `[apply]`
- `docs/guide/guides/ui.md` (toml): `[panel]`
- `docs/guide/guides/ui2.md` (toml): `# game.toml`
- `docs/guide/guides/ui2.md` (toml): `# title.toml: the title scene shows the menu`
- `docs/guide/guides/ui2.md` (toml): `# game.toml: the styles the theme names, and the file they are drawn from`
- `docs/guide/guides/game-feel.md` (lua): `function on_scene(name)`
- `docs/guide/guides/networking.md` (toml): `[input]`
- `docs/guide/guides/networking.md` (toml): `# Player 1's camera, behind their hero. Player 0 has the same with 0.`
- `docs/guide/guides/networking.md` (lua): `spawn({ Transform = {}, Camera = { fov = 60 }, Follow = { of = "hero-" .. p }, F`
- `docs/guide/guides/networking.md` (lua): `for _, event in ipairs(events("buy")) do`
- `docs/guide/guides/networking.md` (lua): `function step()`
- `docs/guide/guides/networking.md` (toml): `[net]`
- `docs/guide/guides/networking.md` (toml): `id = "com.example.duel"`
- `docs/guide/guides/networking.md` (lua): `local now = net.state()`
- `docs/guide/guides/networking.md` (lua): `function on_scene()`
- `docs/guide/guides/csharp.md` (csharp): `using Coldwave;`
- `docs/guide/guides/csharp.md` (csharp): `static IEnumerator Open(Thing door)`
- `docs/guide/guides/csharp.md` (csharp): `static async Job Open(Thing door)`
- `docs/guide/guides/fusion.md` (csharp): `using System.Runtime.Intrinsics;`
- `docs/guide/guides/fusion.md` (csharp): `// a part's columns are handed in: a lambda cannot hold them`
- `docs/guide/guides/fusion.md` (csharp): `int near = foes.Count(f => f.Hp < 10f);`
- `docs/guide/guides/ship.md` (toml): `title = "Lanterns"`
- `docs/guide/guides/ship.md` (toml): `[export]`
- `docs/guide/guides/debugging.md` (json): `{"method":"debug.attach","params":{}}`
- `docs/physics.md` (toml): `[belt]`
- `docs/physics.md` (toml): `[hero]`
- `docs/physics.md` (luau): `local kit = library("kit.luau")`
- `docs/export.md` (toml): `profile = "phone"`
- `docs/export.md` (toml): `[window]`
- `docs/export.md` (toml): `[window]`
- `docs/export.md` (toml): `[input.keys]`
- `docs/export.md` (toml): `[android]`
- `docs/atlases.md` (toml): `# art/hero.atlas.toml: the PNG files the patterns match, packed onto pages; each`
- `docs/atlases.md` (toml): `# art/coins.atlas.toml: one sheet cut into cells, row by row from the top left; `
- `docs/atlases.md` (toml): `[clips]`
- `docs/atlases.md` (toml): `[hero]`
- `docs/film.md` (toml): `# Keys: places at steps, eased between. A key's place carries on until one chang`
- `docs/film.md` (toml): `[[cut]]`
- `docs/guide/new.md` (toml): `kinds = [`
- `docs/guide/new.md` (toml): `[mia]`
- `docs/agents/recipes/third-person.md` (toml): `[floor]`
- `docs/agents/recipes/profile-a-frame.md` (json): `{"method":"game.seek","params":{"step":127}}`
- `docs/agents/recipes/debug-a-script.md` (json): `{"method":"debug.attach","params":{}}`
- `docs/party.md` (toml): `# game.toml`
- `docs/party.md` (toml): `# s.toml`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":1,"method":"copy.make","params":{"name":"x"}}`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":3,"method":"world.get","params":{"copy":"stage","entity":"`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":5,"method":"copy.make","params":{"name":"z","follow":true}`
- `docs/party.md` (toml): `# game.toml`
- `docs/party.md` (toml): `# s.toml`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":1,"method":"copy.make","params":{"name":"x"}}`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":2,"method":"copy.land","params":{"copy":"x","says":["ball.`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":4,"method":"copy.land","params":{"copy":"y","says":["ball.`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":6,"method":"change.test","params":{"copy":"thud","with":[{`
