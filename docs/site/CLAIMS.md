# The landing page's claims, and where each comes from

Written by `scripts/site` from `docs/site/landing/index.html` (the front page) and `docs/site/parts/`, against facts measured from Coldwave 0.5.2 r627, 2026-12-22. Do not edit: change the page or its sources, and build.

- 209 text blocks. 48 state no fact (headings, labels, calls to act); the other 161 are claims: 158 sourced to a document and 9 with numbers measured into `docs/site/facts.json` (a block can be both).

| Claim | Source |
| --- | --- |
| The picture: Frozen Horizon, a scene made and drawn by the engine: a stone ring standing on dark ice at night under an aurora, the moon d... | none |
| Every run, replayed exactly. | docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| A free game engine for 2D and 3D, with gameplay in Luau or C#. Give a game the same input and it plays out the same way, every time. So a... | README.md#what-it-is docs/guide/concepts/runs.md#one-rule-fixed-steps |
| Make your first gameInstallPlay a game here | none |
| Source available under the Coldwave License · free for any gameFrozen Horizon, drawn by the engine | README.md#licence docs/guide/index.md#coldwave-every-run-replayed-exactly |
| {{facts:agents.one_prompt.median_s\|.0}} sfrom one prompt to a game exported for the desktop and the web: the median of {{facts:agents.on... | facts docs/agents/benchmark.md#results + facts |
| {{facts:templates.pong.web.webgpu.gzip\|mb}}Pong, a whole game, downloaded by a browser with WebGPU, with gzip ({{facts:templates.pong.we... | facts docs/guide/showcase.md#games-to-start-from + facts |
| {{facts:perf.starts.platformer.cold_ms}} msfrom the command to the first frame of Cinder, a whole platformer, with nothing cooked yetHow ... | facts docs/guide/performance.md#start-to-the-first-frame + facts |
| {{facts:perf.scenes.game.frame_ms\|ms}}a frame of a whole game, drawn and waited for: 2,000 sprites, 300 bodies, 200 units a script drive... | facts docs/guide/performance.md#the-numbers docs/guide/performance.md#the-stress-scenes + facts |
| Made with it | none |
| A whole engine. | none |
| Five places, made for Coldwave and drawn by it. | docs/guide/performance.md#the-films-on-the-front-page |
| Five placesDrawn frame by frame by the engine, not in real time. Each film, whole | docs/guide/performance.md#the-films-on-the-front-page |
| Caravan: an open world in 3D, its gameplay in C#, held to its recorded run. | docs/guide/showcase.md#caravan |
| Scrap Riot: a twin-stick game ported from Unity to Luau, held to its recorded run. | docs/guide/showcase.md#scrap-riot |
| The showcase · Watch the reel · All the numbers | none |
| Test | none |
| A play session is your test. | docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Every game keeps a recording of someone playing it. After a change, frost test plays the recording again and names the first moment the g... | docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| Pong after its ball was made faster, 420 to 700, at step 141 of the same recorded match. As recorded, the left paddle returns the ball; w... | docs/guide/start/first-game.md#4-see-what-your-change-did |
| What the engine marks: the frame in grey, and in magenta each pixel that differs from the same step before the change. | docs/guide/start/first-game.md#4-see-what-your-change-did |
| WhenStep 46under a second into the match, at sixty steps a second | docs/guide/start/first-game.md#4-see-what-your-change-did docs/guide/concepts/runs.md#one-rule-fixed-steps |
| Whatball.Transform.xwas 473.6132, is 469.35532 | docs/guide/start/first-game.md#4-see-what-your-change-did docs/guide/concepts/runs.md#one-rule-fixed-steps |
| Wherepong.luau:112in move_ball, the line that wrote it 112 set(ball, "Transform", "x", nx) 113 set(ball, "Transform", "y", ny) 114 set(ba... | docs/guide/start/first-game.md#4-see-what-your-change-did docs/guide/concepts/runs.md#one-rule-fixed-steps |
| Try it on your own game in ten minutes | docs/guide/start/first-game.md |
| Change it while it runs | none |
| Ask for a change. Watch it land. See the proof. | docs/agents/recipes/prove-a-change.md |
| Here a coding agent changes the script of Tethys Run while the game replays its recording. Left: the run as recorded. Right: the same run... | docs/guide/concepts/runs.md#when-a-change-is-meant docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| YouMake it bank harder and leave a longer trail. | none |
| As recorded | none |
| New script from step 240 | docs/guide/concepts/runs.md#when-a-change-is-meant |
| Checked by the engine: identical to step 239, first difference at step 240 | docs/guide/concepts/runs.md#the-recorded-run-is-the-test |
| The agent uses the same controls you do: pause, step, read any value, take a picture, try a change from a saved moment. It comes back wit... | docs/guide/concepts/protocol.md#the-commands-by-what-they-are-for |
| In a browser | none |
| The same game, in this page. | none |
| Keepfall, exported for the web by the engine; its Play button says how much it downloads. A game in a browser replays to the same checksu... | docs/guide/status.md#where-your-game-runs docs/guide/concepts/runs.md#the-checksum |
| KeepfallA castle on a sea cliff at sundown, a trebuchet across the water, and ten stones. Every wall, tower and roof is a body of the phy... | docs/guide/showcase.md#demos docs/examples/keepfall/README.md#keepfall docs/examples/keepfall/README.md#what-it-shows |
| Multiplayer comes from the same rule: players send each other only their input, and every machine plays the same game. Today that is for ... | docs/guide/guides/networking.md |
| Also | none |
| What else you get. | none |
| Luau or C#Write your gameplay in either language. Gameplay in C# | README.md#what-it-is |
| Changes while it runsSave a script and the running game takes the change, with the score kept. | docs/guide/start/first-game.md#3-change-it-while-it-runs |
| {{facts:budgets.web_empty_gpu_mb\|.2}} MBan empty game for the web, with gzip, on WebGPU. | measured: facts.json |
| C# compiled ahead of timeA game in C# ships compiled ahead of time by .NET. Fusion, the engine's own C# compiler, is an opt-in preview. F... | docs/guide/guides/csharp.md#shipping-a-c-game docs/fusion-native.md#the-default-and-why |
| An editorThe running game in the middle, its things, code and recorded run around it. The editor | docs/editor/index.md |
| Free for any gameSource available, under the Coldwave License. The licence | README.md#licence |
| Start | none |
| From nothing to a running game. | none |
| About ten minutes. frost is the one program that makes, plays, tests and exports a game: download it, or build it from source. | docs/guide/start/install.md docs/guide/start/first-game.md |
| Get frostDownload it, or build it from source with git, Rust and a C compiler. Installgit clone https://github.com/Coldwave-Engine/coldwa... | docs/guide/start/install.md#or-build-it-from-source |
| Start from a finished gameA template that plays and passes its test.frost new mygame --template embersmade mygame from the template `embe... | docs/guide/showcase.md#games-to-start-from |
| Play it, change itSave a change and the running game takes it. Your first gamefrost dev mygame/game.tomlthe game, in a windowCopy | docs/guide/start/first-game.md |
| Test itIt plays its recording again and compares.frost test mygameok: {{facts:templates.embers.test.steps}} steps to run checksum {{facts... | measured: facts.json |
| With a coding agent, paste Read https://coldwave.sh/llms.txt. | docs/guide/start/install.md#working-with-an-ai-agent |
| Status | none |
| Where it runs today. | none |
| Pre-release, and plain about it. What works today lists what is built, area by area. | docs/guide/status.md |
| TestedmacOS on Apple silicon; the web in Chrome, on WebGPU and WebGL2; Ubuntu 24.04 on arm64, built from source. | docs/guide/status.md#where-your-game-runs README.md#what-works-today-and-what-does-not |
| Works, with limitsiPhone and Android: played on real phones, tested in the simulator and the emulator. | docs/guide/status.md#where-your-game-runs README.md#what-works-today-and-what-does-not |
| Not proven yetWindows: nothing has run there yet. Consoles are planned. | docs/guide/status.md#where-your-game-runs README.md#what-works-today-and-what-does-not |
| For | README.md#what-it-is |
| People making 2D and 3D games for the desktop, the web and phones, alone or with a coding agent, who want to know their game still does w... | README.md#what-it-is |
| Not yet for | docs/guide/status.md#where-your-game-runs |
| Consoles, or a team that needs Windows tested today. | docs/guide/status.md#where-your-game-runs |
| Coming from Unity, Godot, Defold or Unreal? frost skills --port gives your agent the port skills. | docs/agent-harnesses.md#porting-a-game-from-another-engine |
| Community | none |
| Ask, report, contribute. | none |
| Ask a question, or show what you made, on Discord. | none |
| Report a bug in the issues, with steps that reproduce it from a fresh start. | CONTRIBUTING.md#issues |
| To contribute, read how to contribute: one problem per pull request, with how you verified it. | CONTRIBUTING.md#pull-requests |
| Start with a game that already works. | none |
| Make your first gameRead the docs | none |
| Source available under the Coldwave License: free for any game, commercial included. | README.md#licence |
| This site sets no cookies and runs no analytics. The typeface is Instrument Sans, under the SIL Open Font License. | docs/guide/credits.md#sil-open-font-license-11 |
| Product | none |
| Docs | none |
| Showcase | none |
| Fusion | none |
| What works today | none |
| Community | none |
| Discord | none |
| GitHub | none |
| Contribute | none |
| Project | none |
| Changelog | none |
| Licence | none |
| Credits | none |
| For AI agents | none |
| In this group: 5 films. | docs/guide/showcase.md#five-places |
| Film · 0:34The armadaA fleet of ships as tall as mountains sails over a living world into the sunrise, through a pass of blue ice, and ho... | docs/guide/showcase.md#five-places |
| Film · 0:39The river of bellsThe clouds part over a city of terraces and waterfalls. The flight comes down to the river, passes under the... | docs/guide/showcase.md#five-places |
| Film · 0:40Last rain at OtherynA dark city at the end of the day, with another city hanging from a flying creature above it. One unbroken... | docs/guide/showcase.md#five-places |
| Film · 0:24Vaura CutA small light on the floor of a black crater. The view falls towards it from far above until the sun clears the rim a... | docs/guide/showcase.md#five-places |
| Film · 0:35SennarowA city of lanterns built into giant trees at night, its walks and bridges strung round a waterfall.Built for this film... | docs/guide/showcase.md#five-places |
| In this group: 5 films. | docs/guide/showcase.md#large-scenes docs/guide/showcase.md#depot-nine docs/guide/showcase.md#solwarden |
| Film · 0:40The bistro's streetAbout two and a half million triangles: a Paris street at golden hour, then the same street after sunset wi... | docs/guide/showcase.md#large-scenes |
| Film · 0:37The bistro, insideA test scene far larger than a small game: through the door of a Paris bistro and over its tables, lit by it... | docs/guide/showcase.md#large-scenes |
| Film · 0:40Zero-DayAbout six million triangles lit only by glowing panels, the light baked once before play, over a floor that mirrors th... | docs/guide/showcase.md#large-scenes |
| Film · 0:25Depot NineGame menus written as interface components and drawn by the engine: a title screen, a logbook, a sledge manifest, a ... | docs/guide/showcase.md#depot-nine |
| Film · 0:18SolwardenA game launcher drawn by the engine: news cards, patch notes, settings, and an update that downloads, checks itself a... | docs/guide/showcase.md#solwarden |
| In this group: 1 plays live in this page, 2 films, 1 picture. | docs/guide/start/first-game.md#4-see-what-your-change-did docs/guide/showcase.md#demos docs/guide/concepts/runs.md#when-a-change-is-meant docs/guide/showcase.md#kestle |
| $ frost test mygame mygame/game.toml: FAILED: at step 46 ball.Transform.x is 469.35532 and was 473.6132 (5 more values differ there); las... | docs/guide/start/first-game.md#4-see-what-your-change-did |
| Play in your browser · {{play:keepfall.gpu}} KeepfallA castle on a sea cliff at sundown, a trebuchet across the water, and ten stones. Ev... | docs/guide/showcase.md#demos |
| As recordedNew script from step 240Play both · 0:05Tethys Run, changed while it playsA coding agent changes the game's script while the g... | docs/guide/concepts/runs.md#when-a-change-is-meant |
| Film · 0:41KestlePhysics that replays exactly: a small robot of 15 bodies on hinges and sliders sorts six objects, holding each by fricti... | docs/guide/showcase.md#kestle |
| In this group: 4 films. | docs/guide/performance.md#the-films-on-the-front-page docs/guide/showcase.md#demos |
| Film · 0:15Night CityA city of 87,329 things, built from one seed, so it is the same city every time it loads.3D | docs/guide/performance.md#the-films-on-the-front-page |
| Film · 0:10KeepPhysics at scale: a stone keep of 1,893 bodies brought down by a wrecking ball, in Jolt.3D | docs/guide/performance.md#the-films-on-the-front-page |
| Film · 0:05Frozen HorizonIce under an aurora, the moon on its edge, and its reflection in the ice.3D | docs/guide/showcase.md#demos |
| Film · 0:08The woodA large scene made by a script: nine thousand trees, a column of three hundred soldiers and a running herd, seen from ... | docs/guide/showcase.md#demos |
| Nothing here matches all of that. Clear the filters | none |
| In this group: 5 films. | docs/guide/showcase.md#demos docs/guide/performance.md#the-films-on-the-front-page |
| Film · 0:08A dayLight that follows the time of day: a farm from dawn to night in eight seconds, the sun crossing, the shadows turning, th... | docs/guide/showcase.md#demos |
| Film · 0:08A camp at nightThree lights that each cast shadows: a fire, a lantern and a guard's lamp in a camp at night.3D | docs/guide/showcase.md#demos |
| Film · 0:08InkA line drawn round every thing, as a cel-shaded game draws it: a ranger at sword practice.3D | docs/guide/showcase.md#demos |
| Film · 0:10MurmurThirty thousand birds over the sea, each steered by its neighbours, in C#.3DC# | docs/guide/performance.md#the-films-on-the-front-page |
| Film · 0:08Meadow hopA 2D level drawn from one atlas (one sheet of pictures), every creature a flipbook.2D | docs/guide/showcase.md#demos |
| In this group: 3 films, 1 picture. | docs/guide/showcase.md#caravan docs/guide/showcase.md#scrap-riot docs/guide/showcase.md#demos |
| Film · 0:06CaravanA whole 3D game made with the engine, all its gameplay in C#: a hired guard walks a salt-and-silk caravan across one da... | docs/guide/showcase.md#caravan |
| Pictures · 3Caravan, one dayOne day of Caravan as the engine draws it: the steppe at dawn, the dunes at golden hour and the Pass-Keeper a... | docs/guide/showcase.md#caravan |
| Film · 0:23Scrap RiotA whole game first made in Unity and ported, its gameplay rewritten in Luau: a factory brawler where a robot you sho... | docs/guide/showcase.md#scrap-riot |
| Film · 0:05Scrap Riot, the Head PressScrap Riot's last fight, at the end of the fourth floor.2DLuau | docs/guide/showcase.md#demos |
| In this group: 9 play live in this page, 1 plays live on another page. | docs/guide/showcase.md#games-to-start-from docs/guide/guides/csharp.md#running-in-this-page |
| Play in your browser · {{play:embers.gpu}} EmbersThe 3D template, exported for the web by the engine and played in this page: gather eigh... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:flint.gpu}} FlintThe first-person template, exported for the web by the engine and played in this page: thr... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:platformer.gpu}} CinderA side-scroller with a tilemap level, a camera, enemies, pickups, lives and music.← ... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:arena.gpu}} VigilOne screen, waves of enemies, shooting, a score and lives.Arrows or WASD move · Space shin... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:breaker.gpu}} BreakerA brick breaker with three levels, capsules and a combo.A D or ← → move · Space or Ent... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:shooter.gpu}} The Last LamplighterA top-down shooter aimed with the pointer, four waves and a boss.WASD or ... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:ballast.gpu}} BallastA physics puzzle in three rooms: a crate on a switch, a lift, a seesaw, a drawbridge o... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:pong.gpu}} PongTwo paddles and a ball for two players on one keyboard: the smallest whole game, one script.... | docs/guide/showcase.md#games-to-start-from |
| Play in your browser · {{play:blank.gpu}} BlankOne square that moves: a project file with every key written out, to start from nothing.Ar... | docs/guide/showcase.md#games-to-start-from |
| Live · on the C# pageA galaxy in C#C# in the browser: six thousand motes moved by C# that Fusion, the engine's own compiler, turned into ... | docs/guide/guides/csharp.md#running-in-this-page |
| In this group: 5 pictures. | docs/guide/showcase.md#depot-nine docs/guide/showcase.md#flints-front-end docs/guide/showcase.md#frosted-glass-and-the-box-look |
| Pictures · 5Depot Nine, every screenEvery Depot Nine screen over the same live scene: the logbook's expedition days, the sledge manifest,... | docs/guide/showcase.md#depot-nine |
| Pictures · 4Flint's front endMenus written as interface components, the way a web page's are, and drawn by the engine: Flint's title, pau... | docs/guide/showcase.md#flints-front-end |
| Pictures · 2Frosted glassWords that stay readable over a busy scene: panels that blur what moves behind them.Interface3DMoreType: Fraunce... | docs/guide/showcase.md#frosted-glass-and-the-box-look |
| BeforeAfterShopSettingsTitleHUDThe box lookRounded corners, borders, soft shadows and gradients for any panel or button. Drag the line to... | docs/guide/showcase.md#frosted-glass-and-the-box-look |
| PictureThe box look, an inventoryA health bar, a settings panel and an inventory of item cards, each box with its own corners, border, gl... | docs/guide/showcase.md#frosted-glass-and-the-box-look |
| In this group: 3 pictures. | docs/guide/showcase.md#the-held-pistol docs/guide/showcase.md#smoother-edges docs/guide/showcase.md#the-mannequin |
| BeforeAfterWide screenFiringAt a wallThrough glassThe held pistolIn first person, the hands and pistol no longer sink into walls or stret... | docs/guide/showcase.md#the-held-pistol |
| BeforeAfterA cut-outA model's outlineSmoother edgesSmoother edges in 3D: ask for four samples a pixel (msaa = 4 under [render]) and the e... | docs/guide/showcase.md#smoother-edges |
| Pictures · 2The mannequinFree animations made for another skeleton, fitted to a character as the game loads: the mannequin runs, jumps, c... | docs/guide/showcase.md#the-mannequin |
| Coldwave's own C# compiler, an opt-in preview | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#the-same-result-everywhere docs/fusion-native.md#decision-record |
| Fusion compiles the C# you already write to machine code for desktops and phones and to one WebAssembly module for the web: the same resu... | docs/fusion-native.md#fusion-native-a-games-c-as-machine-code-with-no-net docs/fusion-native.md#the-same-result-everywhere docs/fusion-native.md#decision-record |
| {{facts:fusion.fusion_bytes\|n}} bytesThe engine's small test game's own library on a desktop. With .NET's runtime inside, the same game'... | measured: facts.json |
| 4.4 times fewerInstructions a step than .NET ahead of time, adding two arrays into a third as a game plays it: 905,458 against 3,972,433.... | docs/fusion-native.md#where-arrays-and-fill-go-outside-the-step-17-dec-2026 |
| 8 of 14Of the benchmark's loops over rows go four rows at a time, proved by the compiler with nothing promised by the author. The other s... | docs/fusion-native.md#the-inspector docs/fusion-native.md#four-rows-at-a-time |
| What is measured: ahead of both .NET routes on six of the nine benchmarked loops; against .NET ahead of time, a single engine read costs ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/fusion-native.md#vigil-against-net-over-its-whole-recording-17-dec-2026 benches/fusion/README.md#fusion-against-net docs/guide/guides/csharp.md#shipping-a-c-game |
| How to use itWhat is measured, and where it is behind | none |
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
| What frost fusion inspect printed for the engine's nine benchmark kernels. Every loop over rows goes four rows at a time, or says the fir... | docs/fusion-native.md#the-inspector benches/fusion/README.md#fusion-against-net |
| Numbers, honestly. | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| These numbers are rough. They were measured on 9 December 2026 on an Apple M4 Max, on a busy machine; treat them as rough. Five rounds of... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| Milliseconds a step through the engine, the lowest of a row in bold: one script's whole span, with what the player does for it (lending i... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| Fusion is ahead of both .NET routes on six of the nine kernels, level with .NET's JIT on one (maths.cs, inside the spread) and behind on ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 benches/fusion/README.md#fusion-against-net |
| The step alone on arm64, in milliseconds: Fusion's machine code and nothing of the player, before and after its loops learnt ifs, sums an... | docs/fusion-native.md#the-benchmark-set-before-and-after-the-loops-of-9-dec-2026 |
| A whole game's step is level: Vigil as played over its whole recording, 207,162 instructions a step against 206,024 for .NET ahead of time. | docs/fusion-native.md#vigil-against-net-over-its-whole-recording-17-dec-2026 |
| Where it is behind today | none |
| A call of the engine. A single read of a number, World.Get by its site's key, costs 290 instructions against 123 for .NET ahead of time. | docs/reference/optimize.md#what-a-call-of-the-engine-costs-in-fusion docs/fusion-native.md#calls-into-the-engine |
| A dictionary. 0.339 ms against 0.269 for .NET ahead of time (and ahead of .NET's JIT at 0.550). Since this table, Fusion's dictionary kee... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/fusion-native.md#why-the-table-kernel-is-behind-9-dec-2026-read-from-its-machine-code |
| Text. 0.085 ms against .NET's JIT at 0.075. Fusion's own code for it is now 0.007 ms of that: the rest is the player's fixed work around ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/fusion-native.md#the-same-object |
| Maths. Level: 0.237 ms against .NET's JIT at 0.221, inside the spread, and ahead of .NET ahead of time at 0.353. A loop that asks a sine ... | docs/fusion-native.md#after-musls-maths-and-stringbuilder-9-dec-2026-513ac281 docs/fusion-native.md#maths-in-the-module |
| The size of a large game's code. For one 3D game written in C#, Fusion's desktop library is 3.25 MB (3,254,136 bytes; 1.19 MB with gzip) ... | docs/fusion-native.md#the-open-worlds-library-after-the-size-cuts-10-dec-2026 docs/fusion-native.md#checks-proved-away-never-dropped-10-dec-2026 docs/fusion-native.md#why + facts |
| Not measured yet. A whole game's start to its first frame and its median step, .NET in a browser, a phone, and allocations. And we have m... | docs/fusion-native.md#the-open-world-fusion-against-net-9-dec-2026 docs/fusion-native.md#the-benchmark-set-before-and-after-the-loops-of-9-dec-2026 |
| How to use it. | docs/fusion-native.md#what-an-author-types-and-sees |
| One line in the project file, for a game whose every C# script Fusion compiles whole. Every export of the game, desktop, iOS, Android and... | docs/fusion-native.md#what-an-author-types-and-sees |
| frost check says each script's way before any export. Here are its lines about the C# of two of the engine's test games. In the first, ev... | docs/fusion-native.md#what-an-author-types-and-sees |
| In the second, one script reads events with a foreach, which Fusion does not compile yet. The line names the method, the line and the rea... | docs/fusion-native.md#what-an-author-types-and-sees |
| Whole means wholeFusion tries every method of the script and of the libraries it is compiled with, marked [FusionCompile] or not, and eac... | docs/fusion-native.md#what-an-author-types-and-sees |
| A game that is not whole ships .NETOne method Fusion does not compile, for any reason, leaves the game to .NET, as it always was. The exp... | docs/fusion-native.md#what-an-author-types-and-sees |
| A machine that cannot make the codeWith no C compiler on the exporting machine, or on Windows, the export prints one line with the reason... | docs/fusion-native.md#when-it-falls-back-to-net-and-how-you-know |
| Ask for .NETfusion = "dotnet" exports the game with .NET on every target. An exported game says which it is: frost run prints a line a sc... | docs/fusion-native.md#what-an-author-types-and-sees |
| Exporting C# needs frost with C# and the .NET SDK, version 10 or later, on the machine you export from; Fusion's machine code also needs ... | docs/guide/guides/fusion.md#exporting docs/fusion-native.md#when-it-falls-back-to-net-and-how-you-know |
| What it does not do yet. | docs/fusion-native.md#not-done-in-the-order-it-should-be |
| It is a preview, not the default. A game in C# ships compiled ahead of time by .NET, also a game Fusion compiles whole, unless it asks fo... | docs/fusion-native.md#the-default-and-why |
| Some of the engine's calls. Calls that give a list back, Events.Read, Save, multiplayer, the rest of Ui and of Physics, and Sound.Loop ar... | docs/fusion-native.md#not-done-in-the-order-it-should-be |
| Some loops stay one row at a time. A column or an array of doubles, a long, a span, a call that was not folded in, a whole number divided... | docs/fusion-native.md#four-rows-at-a-time |
| Where it has run. macOS on Apple silicon is where it is built and tested. The iPhone simulator and an Android emulator have played a game... | docs/fusion-native.md#built-and-not-run |
| Games of both kinds. A game with some scripts whole and some not is .NET's whole by default. | docs/fusion-native.md#which-games |
| The Fusion guideGameplay in C#The engine's performanceWhat works today | none |

## Every number, and where it was measured

Each `{{facts:...}}` a page shows, its value as shown, and how it is measured: `scripts/site_facts` runs the engine itself (`--ven`, `--ven-csharp`) and reads the gate's output (`--budgets`) and the games' repositories (`--caravan`, `--scrap-riot`), and writes `docs/site/facts.json`.

| Fact | Shown as | Measured by |
| --- | --- | --- |
| `agents.one_prompt.harness` | Claude Code | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.median_s` | 92 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.model` | claude-opus-5-5 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.passed` | 5 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `agents.one_prompt.runs` | 5 | `benches/agents/results/runs.jsonl`, the `one-prompt` runs on Coldwave that `scripts/agent-bench table` counts (not dry, not superseded): wall time from the prompt to the agent's last message, the median of every run; docs/agents/benchmark.md says the method |
| `budgets.native_empty_mb` | 3.969 | exported with the 0.5.0 download (r575) in an empty home: fixtures/empty, the pong template, fixtures/csharp/again |
| `budgets.web_csharp_gpu_mb` | 3.04 | exported with the 0.5.0 download (r575) in an empty home: fixtures/empty, the pong template, fixtures/csharp/again |
| `budgets.web_empty_gl_mb` | 1.519 | exported with the 0.5.0 download (r575) in an empty home: fixtures/empty, the pong template, fixtures/csharp/again |
| `budgets.web_empty_gpu_mb` | 0.82 | exported with the 0.5.0 download (r575) in an empty home: fixtures/empty, the pong template, fixtures/csharp/again |
| `caravan.cs_files` | 167 | Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file |
| `caravan.run_checksum` | 765740dff6e9adc2 | Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file |
| `caravan.run_steps` | 1,704 | Caravan's repository, read only: its models, pictures and C# files, and the `replay` of its project file |
| `csharp_web.webgpu.gzip` | 3.2 MB | `frost export web fixtures/csharp/again/game.toml` with C#, the gate's own measure |
| `empty_game.desktop_bytes` | 7.4 MB | the blank template exported with `frost export web` and `desktop` |
| `empty_game.web.webgl2.gzip` | 2.5 MB | the blank template exported with `frost export web` and `desktop` |
| `empty_game.web.webgpu.gzip` | 1.7 MB | the blank template exported with `frost export web` and `desktop` |
| `engine.revision` | r627 | `frost --version` |
| `engine.version` | 0.5.2 | `frost --version` |
| `fusion.dotnet_bytes` | 1,651,712 | `frost export desktop fixtures/csharp/fusion/game.toml --files loose` by `frost` with C#, with `FROST_FUSION_NATIVE=1` (Fusion's machine code, `csharp/fusion.dylib`) and `=0` (.NET ahead of time, `csharp/scripts.dylib`): the game's own library in bytes, Darwin arm64; the player is the same on both routes |
| `fusion.fusion_bytes` | 50,168 | `frost export desktop fixtures/csharp/fusion/game.toml --files loose` by `frost` with C#, with `FROST_FUSION_NATIVE=1` (Fusion's machine code, `csharp/fusion.dylib`) and `=0` (.NET ahead of time, `csharp/scripts.dylib`): the game's own library in bytes, Darwin arm64; the player is the same on both routes |
| `measured` | 2026-12-22 | the day `scripts/site_facts` ran |
| `perf.build` | frost 0.0.1 r478, release build | `scripts/perf` with a release build of `frost`, read by `scripts/site_facts --perf`: the machine, chip and build it measured on |
| `perf.machine` | Apple M4 Max, 14 cores, 36 GB | `scripts/perf` with a release build of `frost`, read by `scripts/site_facts --perf`: the machine, chip and build it measured on |
| `perf.scenes.bodies.frame_ms` | 2.57 ms | `frost bench --draw --json stress/bodies/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.bodies.load` | 7.6 | `frost bench --draw --json stress/bodies/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.bodies.step_ms` | 1.64 ms | `frost bench --draw --json stress/bodies/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.boids.frame_ms` | 0.414 ms | `frost bench --draw --json demos/boids/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.boids.load` | 7.39 | `frost bench --draw --json demos/boids/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.boids.step_ms` | 0.158 ms | `frost bench --draw --json demos/boids/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.bunnymark.frame_ms` | 0.372 ms | `frost bench --draw --json demos/bunnymark/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.bunnymark.load` | 7.39 | `frost bench --draw --json demos/bunnymark/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.bunnymark.step_ms` | 0.116 ms | `frost bench --draw --json demos/bunnymark/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.crowd.frame_ms` | 0.837 ms | `frost bench --draw --json fixtures/crowd/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.31 to 6.6 |
| `perf.scenes.crowd.load` | 6.31 to 6.6 | `frost bench --draw --json fixtures/crowd/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.31 to 6.6 |
| `perf.scenes.crowd.step_ms` | 0.00525 ms | `frost bench --draw --json fixtures/crowd/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.31 to 6.6 |
| `perf.scenes.embers-1080.frame_ms` | 3.86 ms | `frost bench --draw --json fixtures/embers/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 5.59 to 6.31 |
| `perf.scenes.embers-1080.load` | 5.59 to 6.31 | `frost bench --draw --json fixtures/embers/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 5.59 to 6.31 |
| `perf.scenes.embers.frame_ms` | 2.4 ms | `frost bench --draw --json fixtures/embers/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.8 to 7.2 |
| `perf.scenes.embers.load` | 6.8 to 7.2 | `frost bench --draw --json fixtures/embers/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.8 to 7.2 |
| `perf.scenes.embers.step_ms` | 0.0434 ms | `frost bench --draw --json fixtures/embers/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.8 to 7.2 |
| `perf.scenes.figures.frame_ms` | 0.647 ms | `frost bench --draw --json stress/figures/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.figures.load` | 7.6 | `frost bench --draw --json stress/figures/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.figures.step_ms` | 0.0288 ms | `frost bench --draw --json stress/figures/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.game.frame_ms` | 0.716 ms | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.game.load` | 7.6 | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.game.step_ms` | 0.212 ms | `frost bench --draw --json stress/game/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 |
| `perf.scenes.interface.frame_ms` | 0.315 ms | `frost bench --draw --json stress/interface/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.interface.load` | 7.39 | `frost bench --draw --json stress/interface/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.interface.step_ms` | 0.037 ms | `frost bench --draw --json stress/interface/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.meshes-1080.frame_ms` | 0.837 ms | `frost bench --draw --json stress/meshes/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 6.31 |
| `perf.scenes.meshes-1080.load` | 6.31 | `frost bench --draw --json stress/meshes/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 6.31 |
| `perf.scenes.meshes.frame_ms` | 0.673 ms | `frost bench --draw --json stress/meshes/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.meshes.load` | 7.83 | `frost bench --draw --json stress/meshes/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.meshes.step_ms` | 0.00392 ms | `frost bench --draw --json stress/meshes/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.83 |
| `perf.scenes.office-1080.frame_ms` | 0.697 ms | `frost bench --draw --json stress/office/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 6.31 |
| `perf.scenes.office-1080.load` | 6.31 | `frost bench --draw --json stress/office/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 6.31 |
| `perf.scenes.office.frame_ms` | 0.683 ms | `frost bench --draw --json stress/office/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 to 7.83 |
| `perf.scenes.office.load` | 7.6 to 7.83 | `frost bench --draw --json stress/office/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 to 7.83 |
| `perf.scenes.office.step_ms` | 0.0705 ms | `frost bench --draw --json stress/office/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.6 to 7.83 |
| `perf.scenes.platformer.frame_ms` | 0.503 ms | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.6 to 6.65 |
| `perf.scenes.platformer.load` | 6.6 to 6.65 | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.6 to 6.65 |
| `perf.scenes.platformer.step_ms` | 0.0834 ms | `frost bench --draw --json fixtures/platformer/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 6.6 to 6.65 |
| `perf.scenes.pyramid-1080.frame_ms` | 0.47 ms | `frost bench --draw --json demos/pyramid/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 6.31 |
| `perf.scenes.pyramid-1080.load` | 6.31 | `frost bench --draw --json demos/pyramid/game.toml` (a copy whose `[window] size` is 1920 by 1080), the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1920x1080; 1-minute load 6.31 |
| `perf.scenes.pyramid.frame_ms` | 0.373 ms | `frost bench --draw --json demos/pyramid/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.2 to 7.39 |
| `perf.scenes.pyramid.load` | 7.2 to 7.39 | `frost bench --draw --json demos/pyramid/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.2 to 7.39 |
| `perf.scenes.pyramid.step_ms` | 0.0065 ms | `frost bench --draw --json demos/pyramid/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.2 to 7.39 |
| `perf.scenes.sprites.frame_ms` | 1.17 ms | `frost bench --draw --json stress/sprites/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.sprites.load` | 7.39 | `frost bench --draw --json stress/sprites/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.sprites.step_ms` | 0.224 ms | `frost bench --draw --json stress/sprites/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.tilemap.frame_ms` | 0.286 ms | `frost bench --draw --json stress/tilemap/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.tilemap.load` | 7.39 | `frost bench --draw --json stress/tilemap/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.scenes.tilemap.step_ms` | 0.002 ms | `frost bench --draw --json stress/tilemap/game.toml`, the median of 3 runs' medians; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 960x540; 1-minute load 7.39 |
| `perf.starts.embers.cold_ms` | 190 | `frost run --headless --steps 1 --shot FILE.png fixtures/embers/game.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5 |
| `perf.starts.embers.load` | 5 | `frost run --headless --steps 1 --shot FILE.png fixtures/embers/game.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5 |
| `perf.starts.embers.warm_ms` | 190 | `frost run --headless --steps 1 --shot FILE.png fixtures/embers/game.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5 |
| `perf.starts.empty.cold_ms` | 30 | `frost run --headless --steps 1 --shot FILE.png fixtures/empty/scene.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5.27 |
| `perf.starts.empty.load` | 5.27 | `frost run --headless --steps 1 --shot FILE.png fixtures/empty/scene.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5.27 |
| `perf.starts.empty.warm_ms` | 30 | `frost run --headless --steps 1 --shot FILE.png fixtures/empty/scene.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5.27 |
| `perf.starts.platformer.cold_ms` | 50 | `frost run --headless --steps 1 --shot FILE.png fixtures/platformer/game.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5 to 5.27 |
| `perf.starts.platformer.load` | 5 to 5.27 | `frost run --headless --steps 1 --shot FILE.png fixtures/platformer/game.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5 to 5.27 |
| `perf.starts.platformer.warm_ms` | 50 | `frost run --headless --steps 1 --shot FILE.png fixtures/platformer/game.toml`, wall clock to the first frame written to the hundredth of a second, the median of 5 runs; cold with an empty cook cache (`FROST_CACHE`), warm with the cache it left; Apple M4 Max, 14 cores, 36 GB; frost 0.0.1 r478, release build; 1-minute load 5 to 5.27 |
| `protocol_commands` | 134 | `frost protocol`, one line a command |
| `scrap_riot.run_checksum` | 62f6505fa4385ff7 | Scrap Riot's repository, read only: its scripts and the `replay` of its project file |
| `scrap_riot.run_steps` | 24,231 | Scrap Riot's repository, read only: its scripts and the `replay` of its project file |
| `template_count` | 9 | `frost new --list` |
| `templates.arena.test.steps` | 3,732 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.arena.web.webgpu.gzip` | 1.7 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.ballast.test.steps` | 2,009 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.ballast.web.webgpu.gzip` | 2.4 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.blank.test.steps` | 60 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.blank.web.webgpu.gzip` | 1.7 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.breaker.test.steps` | 7,236 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.breaker.web.webgpu.gzip` | 1.8 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.embers.test.checksum` | 8837e2296bf76c1f | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.embers.test.steps` | 2,653 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.embers.test.steps` | 2653 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.embers.web.webgpu.gzip` | 2.5 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.flint.test.steps` | 1,380 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.flint.web.webgpu.gzip` | 2.4 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.platformer.test.steps` | 3,509 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.platformer.web.webgpu.gzip` | 1.8 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.pong.test.steps` | 2,124 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.pong.web.webgl2.gzip` | 2.5 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.pong.web.webgpu.gzip` | 1.7 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.shooter.test.steps` | 4,098 | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |
| `templates.shooter.web.webgpu.gzip` | 1.7 MB | each template made with `frost new`, then `frost test --json`, `frost export web` (the download it prints, with gzip) and `frost bench --json` |

## Code examples not pulled from a checked file

Each block below is written in a page rather than included from a game or example that `frost check` and `frost test` pass. Move it into a checked file and include it with `::: include PATH` (or `PATH#REGION`).

96 blocks.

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
- `docs/guide/guides/3d-rendering.md` (toml): `[render]`
- `docs/guide/guides/3d-rendering.md` (json): `{"name": "floor", "mesh": "box", "material": "shape", "distance": 11.324,`
- `docs/guide/guides/animation.md` (toml): `[hero]`
- `docs/guide/guides/animation.md` (lua): `tween(entity, "Transform", "x", 280, 2.5, { ease = "in_out_quad" })`
- `docs/guide/guides/animation.md` (toml): `[sparks]`
- `docs/guide/guides/animation.md` (toml): `[scorch]`
- `docs/guide/guides/animation.md` (toml): `[flame]`
- `docs/guide/guides/animation.md` (toml): `[fire]`
- `docs/guide/guides/animation.md` (lua): `emit(find("flash"), 1)`
- `docs/guide/guides/animation.md` (toml): `[components.Hero]`
- `docs/guide/guides/animation.md` (toml): `strike = { seconds = 1.5, from = "art/Ranger.glb" }`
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
- `docs/guide/guides/networking.md` (toml): `[input]`
- `docs/guide/guides/networking.md` (toml): `[net]`
- `docs/guide/guides/csharp.md` (csharp): `using Coldwave;`
- `docs/guide/guides/csharp.md` (csharp): `static IEnumerator Open(Thing door)`
- `docs/guide/guides/csharp.md` (csharp): `static async Job Open(Thing door)`
- `docs/guide/guides/fusion.md` (csharp): `using System.Runtime.Intrinsics;`
- `docs/guide/guides/fusion.md` (csharp): `// a part's columns are handed in: a lambda cannot hold them`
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
- `docs/agents/recipes/third-person.md` (toml): `[floor]`
- `docs/agents/recipes/profile-a-frame.md` (json): `{"method":"game.seek","params":{"step":127}}`
- `docs/agents/recipes/debug-a-script.md` (json): `{"method":"debug.attach","params":{}}`
- `docs/party.md` (toml): `# game.toml`
- `docs/party.md` (toml): `# s.toml`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":1,"method":"copy.make","params":{"name":"x"}}`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":2,"method":"copy.land","params":{"copy":"x","says":["ball.`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":4,"method":"copy.land","params":{"copy":"y","says":["ball.`
- `docs/party.md` (json): `{"jsonrpc":"2.0","id":6,"method":"change.test","params":{"copy":"thud","with":[{`
