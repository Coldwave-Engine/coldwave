# Coldwave: instructions for agents

Coldwave is a small, fast, source-available game engine for 2D and 3D. Rust underneath, Luau for
gameplay, a Tauri editor, and one protocol that people and agents drive equally.

## Making a game: start here

Run `frost reference`: the small game-making core and page index. Read one page with
`frost reference drawing`, one call with `frost reference sound.play`, or find entries with
`frost reference --search camera`. Inside the editor the same text is `reference.read`
and `reference.search`. `frost reference --all` keeps the whole reference, also in
`docs/scripting.md`; generated pages live under `docs/reference/`.

`docs/first-game.md` walks through making one. A new game's own `AGENTS.md` points at
these commands. `frost new NAME --agent claude|codex|cursor` sets a game up for that harness,
and `frost skills --here [--agent NAME]` installs its skills and MCP configuration
in an existing game; see `docs/agent-harnesses.md`. `frost skills --port`, run in a Unity, Godot,
Defold or Unreal project, installs the skills that port it (`crates/frost_cli/port`, tested by
`fixtures/port` and `scripts/verify`'s `port` stage; `docs/porting/`). Nothing below is required to make a game; it is for engine contributors.

# Changing the engine

Everything from here on is for contributors: people and agents changing Coldwave itself.
Read `DISCIPLINE.md` before changing anything. It is short and it is binding.

## Where things stand

`STATE.md` says what each of the fifteen crates does today, in detail, with its files and its
error numbers. It is long: find the crate you are about to touch there (`grep -n "frost_NAME"
STATE.md`) and read that part before you change it; do not load the whole file. When a change
alters what a crate does, bring its part of `STATE.md` up to date in the same change.

## Layout (target)

```
crates/
  frost_core    world, schema, math, time, events          layer 0
  frost_platform  window, input, files, threads, lifecycle  layer 1
  frost_profile  timed spans, counters                     layer 1
  frost_gfx     the only crate that touches wgpu           layer 2
  frost_assets  importers, content cache, hot reload       layer 2
  frost_scene   text scenes, prefabs, overrides            layer 2
  frost_script  script host interface, Luau                layer 2
  frost_render  2D and 3D on one render graph              layer 3
  frost_physics  Box2D (2D) now, Jolt (3D) later, one API  layer 3
  frost_audio   mixer, spatial audio                       layer 3
  frost_ui      game UI as entities                        layer 3
  frost_anim    sprites, skeletons, tweens                 layer 3
  frost_remote  protocol, MCP, replay, net sessions        layer 4
  frost_cli     the `frost` binary                         layer 5
  frost_player  the runtime binary games ship              layer 5
  frost_editor  the editor, in its own repository          layer 5
budgets.toml    size, time and API budgets enforced by CI
DEPS.md         every direct dependency and why it exists
CHANGES.md      what an author notices on upgrade, newest first
```

A crate depends only on lower layers. Layer 3 crates never depend on each other.

## Commands (the contract)

| Command | Does |
| --- | --- |
| `frost new NAME [--template T] [--agent A] [--verbose]` | Starts a game as a copy of a template: a fixture that holds a `template.toml` with one `about` line (`pong`, the default; `platformer`; `arena`; `breaker`; `shooter`; `ballast`; `embers`; `flint`; `blank`). Built; works from a checkout. Prints the game made and the next three commands; `--verbose` also names each agents' guide written. `--agent claude|codex|cursor` (claude when none) writes the files that harness reads, as its makers document them: its skills folder and its MCP file, each naming this `frost` by its absolute path (`crates/frost_cli/src/skills/agents.rs`, which cites the pages); `frost skills --here --agent A` adds one to a game and keeps the others. `frost skills --plugins DIR` writes the same skills as a plugin and marketplace for the three (`tools/plugins`, held to it by `tests/skills.rs`); `tools/install/install.sh --agent A [GAME]` fetches a download, checks its sha256, installs it, has it install the parts chosen (`--csharp`, or its questions) and sets the game up (`tests/harnesses.rs` against a server on this machine). The template's `id = "com.example.TEMPLATE"` becomes `com.example.` and the folder's name. Refuses a folder that exists (`E0514`) and lists the templates for a name that is not one (`E0515`). What a tool left in the template is not copied: dot-files, `__pycache__`, `.pyc`, editors' backups, `stills`. A downloaded `frost` with no templates beside it says where they belong (`E0519`) |
| `frost add scene NAME [--from SCENE] [GAME.toml]`, `frost add script NAME [--empty] [GAME.toml]` | Adds a scene or a script to a game, as the protocol's `project.add` does: writes the file from the engine's stub and names it in the project file (left out: `game.toml` here) after the last of `scenes` or `scripts`, every comment kept. `--from SCENE` starts the scene as a copy of a scene the project file names; `--empty` writes a script with nothing in it. Built. `E0446` when the name is taken, is not a plain path, or is outside the project |
| `frost add kit [GAME.toml]` | Writes the kit for C# brought from another engine into the game's `kit/` (six files; the view of a thing for 2D or 3D by the project's `space`) and names them under `libraries`, every comment kept. A file already there is the game's own and is left. Built. `frost reference kit` |
| `frost add tests [GAME.toml]` | Writes `tests/` beside the project: an xUnit project (`Tests.csproj`, a first `GameTests.cs`, the game's own once written) and `Coldwave.Testing.cs`, the engine's client, written again each time (`crates/frost_script/dotnet/testing/`; `fixtures/csharp/vigil`, `embers` and `docs/examples/swirl-cs` carry it, held byte for byte by `frost_cli`'s `tests/csharp/testing.rs`). A test's `Game.Load` starts `frost serve` (`FROST` names the program) and drives the game by the protocol; `fusion: true` also serves `frost serve --fusion` (the game's `[FusionCompile]` classes as Fusion's machine code, `frost_remote::fused_copy`, the copy the oracle in `session/fusion.rs` holds to .NET) and holds the two worlds' checksums equal at every step, naming the first value that differs. `frost test` runs `dotnet test` there for each game (`crates/frost_cli/src/unit_tests.rs`), built with `Coldwave.Rules.dll` (CW105 alone, `dotnet/Rules.Unreplayable.cs`), on the game's line. Built. docs/guide/guides/csharp-testing.md |
| `frost remove scene NAME [GAME.toml]`, `frost remove script NAME [GAME.toml]` | Takes back what `frost add` made, as the protocol's `project.remove` does: the name leaves the project file (its line, when the list was only it) and the file is deleted, only while it is still exactly the engine's stub and no scene, script or library names it. Built. `E0446` otherwise, with nothing changed |
| `frost new --list` | Names every template for a program, one a line: `NAME`, a tab, and the `about` line of its `template.toml`, in the order of their names (the order `E0515` lists them). Exit status 2 and nothing on standard output when there are none (`E0519`). The editor's start screen reads it. Built |
| `frost reference --all` | Prints the scripting reference: `crates/frost_script/reference.md`, `crates/frost_render/reference.md` and the project file's `crates/frost_remote/reference.md` under one title. `docs/scripting.md` is its output, checked in and compared by a test; `frost budgets` holds the core plus index to 3,500 tokens and every page to 8,000; the whole output has no total limit |
| `frost reference --types [GAME.toml]` | Prints the script API as a Luau definitions file for an editor's language server: `crates/frost_script/types.d.luau` (held to the reference's table by a test), then `get`, `set`, `each` and `spawn` typed from the game's components, the engine's and the project's (read without needing the scripts to load, so a half-written script does not cost the editor its completion), and `library("kit.luau")` typed as the table that library returns (its members seen by running it, their parameters by name, values `any`). Every declaration's comment is a `---` one above it, which the server shows on hover. Save it beside the game and give it to luau-lsp as a definitions file; make it again when the components or the libraries change. A test reads every template's with Luau's own parser; luau-lsp itself is not run by any test |
| `frost check GAME.toml` | Lists what is wrong with a game, playing its first second. Built: see `STATE.md`. Script types are not; `--json` prints the protocol's `game.check` object (with `--shots` also `shots`, `{path, step, outcome}` each, and `wrote`, `{path, sha256}` of each picture `--write-shots` wrote). `--costs` adds what the game's files cost a download (by kind, the ten largest with what pictures a model holds, how much a page waits for before its first picture and the five files that are the most of it, and estimated savings: a picture with a palette, a long WAV as Ogg, a model's pictures that nothing shows or that are wide; nothing is changed), which `frost export` also prints at its end (`crates/frost_cli/src/costs.rs`) |
| `frost cook GAME.toml [--profile desktop\|web] [--cache DIR] [--check]` | Cooks the game's assets into the content-hashed cache (`crates/frost_assets`): each file's importer, named in `crates/frost_assets/importers/*.toml`, makes it into what a player loads, kept under the SHA-256 of the file, the importer, its version and the code that cooks (one number for `frost_assets`' source and `Cargo.lock`, folded by `frost --version`'s fold in its `build.rs`), its settings and the profile, so a second cook of unchanged files cooks nothing and two machines' caches can be shared. Pictures (PNG or JPEG to a `VTEX` texture, `crates/frost_assets/src/texture.rs`: a 2D picture one level, the same for every profile; a JPEG is read by `crates/frost_assets/src/jpeg.rs` in the tools and in the player of a game that ships one, to the same bytes; `frost export` ships it as the file it is, and one it cannot read is `E0534`) and models (glTF 2.0 to a `VMSH` model, `crates/frost_assets/src/mesh.rs`: the default scene's meshes placed, welded (a triangle with a vertex twice once welded left out and counted, in the model and in what `frost cook` prints; a part left with none is `E0527`), normals and tangents made where missing, materials, extra streams such as `COLOR_0`; one level of the mesh; the pictures inside it with every level, averaged in linear light by a table, halved to 2048 on a side for `--profile web` and there packed, level 0 as a PNG file whose levels are made again on reading (VTEX format 2) or, for a JPEG no longer than 2048, as that JPEG file (format 4), which `frost check` and `frost export web` say of each such picture, `W0455`: checksums are the same in a browser, the pictures are not) and atlases (a `.atlas.toml` file to a `VATL` atlas, `crates/frost_assets/src/atlas.rs`: the PNG files its patterns match packed onto pages of at most 4096 by 4096 (`page`) with their edges copied out, by shelves, or tightly by MaxRects when it trims or turns (`atlas/pack.rs`), more pages where one is full; or one sheet cut by a grid; a frame a name, with its first size, its trim, its turn and its pivot (`[pivots]`), which `frost_render`'s `frames.rs` draws back to its picture's pixels; `E0530` a frame larger than a page, `E0532` a pattern that matches nothing; an atlas asking for nothing new cooks to the VATL 1 bytes it always did; patterns are `crates/frost_assets/src/pattern.rs`; docs/atlases.md); other files are read as written. `frost cook FILE.png|FILE.glb|FILE.gltf|FILE.shape.toml|FILE.atlas.toml` cooks one asset alone and says what it became (`E0526` when it cannot); a `.shape.toml` is a model written as text (`crates/frost_assets/src/shape.rs`, `frost reference shapes`), and `--stills OUT.png` beside a model file draws it from four sides with no game. `--check` cooks every file again in an empty cache and requires the same bytes (gate G6 on one machine). The cache is `--cache`, `FROST_CACHE`, or the system's folder for caches (`E0525` with none). Over 20 GB of blobs, those used longest ago go, never one read within a day or left unread for less long than it had been read (`crates/frost_assets/src/cache/room.rs`): looked at once by a program that cooked something, once an hour a folder. Built. `frost run`, `frost dev`, `frost test`, `frost serve` and every other command that loads a game read its pictures through the same cache (`crates/frost_remote/src/cooking.rs`): the same pixels, decoded once; `FROST_CACHE=off` decodes at every load as before. Beside the blobs the cache keeps an `importers` file (each importer's name, version and code as the last program to cook there knew them), so a load that cooked anything now says why: `game.info`'s `cooked` is `{fresh, cached, ms, why}`, `why` one of `importers`, `files`, `first`, `off` (null when nothing was cooked now), and `frost` prints one line on stderr when such a load, or the first frame (a model's pictures are cooked when first drawn), took over half a second (`cooked 100 models and 26 pictures again in 2.0 s: the engine's model and image importers changed; the next run takes them from the cache`). Under `cargo` (every test, `cargo run`, `scripts/verify`) the cache is `target/frost-cache`, set in `.cargo/config.toml`; nothing we run writes into the system's folder for caches, and a test fails if a run does Under `cargo` (every test, `cargo run`, `scripts/verify`) the cache is `target/frost-cache`, set in `.cargo/config.toml`; nothing we run writes into the system's folder for caches, and a test fails if a run does |
| `frost schema [--kind scene\|project\|ground] [GAME.toml]` | Prints a file's JSON Schema (`frost_remote::schema`). A scene's (the default kind) is made from what the reference is made from and nothing written by hand: each component's `frost_core::Schema` (a field's type, default, range and `words`, the words a text field is meant to hold, declared beside the field from the list its reader reads) and `About` (the reference tables' rows; a game's comments). Every top-level table is a thing, its keys components, their keys fields, no other key; a 3D game's `Transform` has its `turn`. What the loader refuses is in the schema's own keywords (types, `enum`, a whole number's limits, unknown keys); a range is advice under `x-frost` (`{type, role, range}`), because a scene outside it loads. With a game, its own components and comments; with none, what an empty 2D scene has (no physics, no interface). `schema/tests.rs` holds it to the loader: every scene of every fixture game fits its game's schema. For Taplo and Even Better TOML: write it to a file and start a scene with `#:schema ./scene.schema.json`. A project file's (`schema/project.rs`) is `project/keys.rs`: every key the reader takes, once, with its `Kind`; each reader's `only` is given its list from there, so a key added to the reader is in the schema and one not there is refused. A `Kind` is never tighter than the reader (`Any` where unsure). A key's words are read out of `crates/frost_remote/reference.md`'s example projects: the comment after it or the `#` block right above it (a blank line ends a block; a key left as a comment counts), else the sentence of its table's block that begins with the key in backticks; `description` is the first sentence and `x-frost.about` the whole. To give a key words, write them there. With a game: its `actions` are the `enum` of every action key and the only keys of `[input.keys]`; a file that does not parse yet gets the plain schema. Tests hold every fixture project file the reader takes, and the reference's example, to it. A ground file's (`schema/ground.rs`) is `frost_assets::ground::KEYS` and `LAYER_KEYS`, the lists the cook refuses by; its descriptions are pieces of the reference's sentence about the file, which a test holds them to. |
| `frost projects [DIR] [--deep [N]] [--json]` | Lists the project files at the top of a folder, in the order `frost test` walks them: each `.toml` whose `scene` is a string (`frost_remote::outline`), with its `space` ("2d" when it says none) and how many scenes it lists (`scene` and `scenes`). `--json` prints `[{file, space, scenes, test_of}]` (`test_of` null for a game, the project file a saved test tests; the plain listing says "a test of game.toml"), `[]` for a folder with none, exit 0 either way: what an editor's menu of games reads, so it never reads TOML by its own rule (`crates/frost_cli/src/projects.rs`). `--deep [N]` looks in the folders under it too, N down (3 with no number; never a link, a hidden folder, `target`, `node_modules`, `build`, `downloads` or `bin`): a repository whose game is a folder down gives `[]` without it. Each row's `file` is then from the folder asked about (`mygame/mygame.toml`) and it also has `folder`, `replay` (it has a recorded run) and `main`: true for one file of each folder, its game as a guess a tool can open without asking (never a saved test; one with a `replay` before a bench or a sweep without; then the one named after its folder, then `game.toml`, then the first by name). |
| `frost test [--write [--accept-shots] \| --restore] [--against DIR] [GAME.toml \| FOLDER]...` | Tests every `game.toml` under a folder, and every other project file there that has a `replay` (a second recording of one game): loads it, plays its recorded input for the steps its `replay = { steps, checksum }` gives and requires that checksum of the whole run (and each of its `checkpoints` on the way), and compares its `shots` with their pictures. `--write` writes the checksum and the checkpoints into the project file instead of requiring them, takes each shot that has no picture kept yet (its first), and holds a kept picture that changed (`HELD:`, exit status 1, the frame now in `shots/NAME.new.png` and what changed in `shots/NAME.diff.png` beside it) unless `--accept-shots` says to write over it; the game's line then says `ACCEPTED:` and lists the pictures that changed, exit status 0. A project with a `replay` and no `checkpoints` is held to the world of its last step alone, and its line says so. One line a game, exit status 1 when one failed. A project with `work` (which `--write` writes beside `checkpoints` for a game whose scripts work: loop turns and calls up to each checkpoint) is held to it too: work that differs while every checksum holds fails, at the first step that differs from the accepted or committed game and the lines whose work changed (`crates/frost_cli/src/worked.rs`); one with no `work` is held to none. A `game.toml` with no `replay` has no recorded run to be held to and is neither passed nor failed: its line says `no recorded run:` where another says `ok:` or `FAILED:`, and the last line counts it apart and never among those that pass (`tested 2 games: 1 passes, 1 has no recorded run`; `all passed` only when every game has a run and held to it); it still fails when it does not load or a shot differs, and alone it leaves the exit status 0. `--json` prints one line for the whole test instead: `{runs: [{run, passed, state, steps, against, differs, stretch, reason, accept_sound, test_of, wrote, dotnet, said}], passed, failed, no_replay}`, `state` being `"passed"`, `"failed"` or `"no_replay"` (and `passed` false only for a failure, kept for the programs that read it: read `state` to tell a pass from no recorded run), the three counts adding up to the runs, `against` being what a failure was told against (`accepted`, `git`, or `checkpoints` when nothing could be played beside it), `differs` the first difference `{step, until, thing, part, field, now, was, more, written: {kind, file, line, function}, what}` or null (`until` the last step the run still differs at, null when it differs to the end), `stretch` `{from, to}` the checkpoints between which the run's checksum first differs (null when a step fails or the project records only its last world), `reason` one plain sentence with no code saying why no step could be named (null when `differs` names one), `test_of` the project file a saved test is a test of (its top-level `test_of`, which `--write` writes into a project file other than game.toml whose recording is under `tests/`; null for a game; `frost check` refuses one naming no project file in the folder, E0445), `accept_sound` whether `frost test --write` would accept the run as it stands (false when the game does not load or a step fails), `wrote` the game's files `--write` wrote, `{path, sha256}` each, the path as `run` names it (`.frost/accepted` is the engine's own and not listed), `dotnet` `{accepted, here}` the major version of .NET a game with C# was accepted on and the one it runs on here when they are two (null when they are one, and for a game with no C#), and `said` the line `frost test` prints (`crates/frost_cli/src/test.rs`, `Note`). `--write` also keeps the game as accepted, in `.frost/accepted/NAME/` beside the project file (and the copy it replaces in `.frost/accepted/NAME.before`, one level: a second Accept replaces it, and an Accept of the same files keeps it; `frost test --unaccept RUN.toml [--json]` puts it back, once, only while the run's project file hashes as that copy has it, else it refuses naming the file and changes nothing; after the game's first Accept it takes the copy away with the folders that Accept made, to the byte (the manifest's `over`); `.before` is the engine's own and never goes with an export) (NAME is the project file's name without `.toml`): `manifest.json` names every file the game loaded with a hash of its bytes, and `files/` holds the text files whole (pictures, sounds and fonts by hash only). A checksum that fails is followed by where, against the accepted game first (or the one kept in the folder `--against DIR` names), with no git needed, and then, in a folder with changes git has not committed, against git HEAD: the witness's files are played beside those on disk, and the line says the first step that differs, the first value (`ball.Transform.x is 131.5 and was 131.0`) and the script line that last wrote it; it says so instead when the committed game does not hold its own checksum with this engine. Built. `frost test fixtures` is the engine's own run of it. The games of a folder are played up to six at the same time, each on a thread of its own, and their lines printed in the folder's order, the same lines as one after another (`each_in_order` in `test.rs`; `--write` plays one at a time, since it writes): the engine's 131 fixtures, demos and stress games in 23 s where a process each, one after another, took 97, at a load of 6. A machine with no graphics adapter skips shots and says so. `frost test GAME.toml --recordings DIR [--write]` plays every recording under DIR (a recording's own file with the `replay` and `checkpoints` it comes to beside it) against the game as it is now, up to six at once, and prints one line for all, after the first that fails with its step, value and line (`crates/frost_cli/src/recordings.rs`); `--write` writes each one's run. `--restore` asks another question of the same recording and neither holds the checksum nor takes shots: whether the game, put back to a snapshot at each checkpoint, goes on as it did (a script that keeps state in a `local` does not). `--says PART[@STEP]... [--against REV] [--json]` holds a change to what it said instead: the game on disk, played beside the game at REV (HEAD) on the recorded input, may differ only in the parts said (as `world.checksum` names them), each from its step on; the first step where another part differs fails with the value and the line that wrote it, a shot whose picture changed fails unless a said part differs at its step, a part said that never differs is a warning, and without a repository, a change or a `replay` it says so (`E0523`, exit status 2). Nothing is written: it is the line an agent runs before it reports a change. The protocol's `change.test {says: [PART[@STEP]...], against?}` (an MCP tool too) is the same test with the same answer, plus its `line` and `warnings`, for the game the session serves: it reads that game's files, not what the session changed in memory, and a program without the command line's code (a browser) refuses it (`E0452`). `change.test {says, folder, with?, before?}` needs no repository: `folder`'s files read over the served game's (`Session::load_over`, a `Source::Over` that reads each file from the first folder that has it), each folder of `with` under it on both sides, played beside the game's own files; `before: {folder}` is a whole game kept elsewhere played as the unchanged side, the files on disk then the changed one. The answer adds `stages` (`loads`, `plays`, `said`, `pictures`, each `{name, passes, line}`, `passes` null where the test did not reach), `steps`, `on: {landing, with}`, `hands` (each folder's changed lines, `{path, from, to}`) and `ms`; a change that does not load or fails a step is an answer that fails its stage, not a refusal; a folder it cannot test is `E0472`; `copy: NAME` tests a copy's changes the same way, and `with` takes `{copy: NAME}` too (see copies, above) (`crates/frost_remote/src/change.rs`, `crates/frost_cli/src/over.rs`, `crates/frost_cli/tests/folder.rs`, whose ignored test times it in a release build: a 600-step Ballast run in 116 ms, its whole 2,009 steps in 427 ms, at a load of 21). Script unit tests are not built |
| `frost playtest [GAME.toml \| FOLDER] [--steps N] [--json]` | Says whether a game can still be won: the pilot its `[playtest]` table names (a Luau script, for a game in C# too, that reads the game from beside it and holds its inputs) plays it from the start with no window, to won, lost, stuck (nothing of `progress` changed for `stuck` steps), out of steps or failed, with the step, the last values that changed, a picture, and what the pilot held as a recording that plays again without it to the same checksum (`.frost/playtest/NAME.toml`). The protocol's `game.playtest` for a terminal: `--json` prints its answer, at most 4 KB. Exit status 0 only for won, 1 for any other end or with no `[playtest]`, 2 when nothing was learnt of the game (`E0613` the table, `E0614` the pilot). Built (`crates/frost_remote/src/playtest.rs`, `crates/frost_script/src/host/pilot.rs`, `crates/frost_cli/src/playtest.rs`); `frost reference playtest` |
| `frost run --headless --steps N` | Runs the game for N fixed steps with no window. Built: see `STATE.md` |
| `frost blame GAME.toml [--input RUN.toml] [--step N] (ENTITY.COMPONENT.FIELD [--history N] \| --pixel X,Y) [--json]` | Plays the game on its recorded input to step N with the world keeping who writes, and says who wrote a field last and what it was before, or what is drawn at a pixel of the frame, who made it and who placed it. `--json` prints the answer of `blame.value` or `blame.pixel`. `frost help blame` is the whole of it. Built |
| `frost film GAME.toml --cameras FILE.toml --out DIR [--size WxH] [--fps N] [--shutter K] [--takes] [--check] [--still STEP]` | Films the recorded run from cameras in a TOML file that are not in the game (keys, follow, orbit, the game's own), cut, slowed or held still while a camera moves, `--shutter` moments a frame averaged in linear light (motion blur), the game's sound under it, each film an MP4 by the ffmpeg on PATH, raw frames piped (`E0592` with none). Reads the world, never writes it: refuses a run whose checksum is not the recording's (`E0593`). `--check` and the protocol's `film.check` plan it and name every error at its line (`E0596`, `E0591`); `--still` and `film.still` draw a camera at a step. docs/film.md. Built (`crates/frost_remote/src/film/`, `crates/frost_cli/src/film.rs`, `tests/film.rs`); `scripts/site_films` draws the site's films with it. Not built: a film camera's own focus, `--input` |
| `frost sim GAME.toml --worlds N [--steps S] [--seed-from K] [--threads T] [--checksum step\|every N\|end\|off] [--profile] [--json] [--speed]` | Plays N worlds of a game at once, each from its own seed, with no window: see above. Built |
| `frost bench [--steps N] [--warm N] [--draw] [--sound] [--json] [--check] [GAME.toml \| FOLDER]...` | Measures a game on its recorded input: steps a second, and the median, 99th percentile and worst milliseconds a step of the whole step, of each stage (`input`, `ui`, `physics`, `scripts`, `animation`, `events`: one `frost_profile` span each, taken in every step by every program) and of the spans inside them; with `--draw` the off-screen draw, quads and draw calls; the process's memory (asked of `ps`, the most seen), with `--draw` what the engine counted on the graphics device beside it (pictures, buffers and targets: `ps` leaves them out where the card shares the processor's memory, as on Apple silicon), and the scripts' (Luau's count). Several games are each measured in a process of their own. `--check` holds a game to `perf.NAME_step_ms`, `perf.NAME_draw_ms` and, for a game with screens (UI 2), `perf.NAME_compile_ms` (what its load spent compiling them, printed beside the load) in `budgets.toml` (medians, over by at most `perf.tolerance_percent`, 10 when left out), and only reports while no key names it. Built. With `--draw` each frame waits for the graphics card (`gpu.wait`), so `frame` is the whole cost, and `gpu` and `gpu PASS` are the card's own times by its timestamps where the device has them; `triangles` is counted. Not measured: allocations (no counting allocator: it would need `unsafe`). The games it is for are in `stress/` (sprites, bodies, scripted, interface, tilemap, voices), each made by its script from a count in a component and held to a checksum by `frost test stress`; they are not fixtures, so no test of the fixtures plays them. The gate's `perf` stage runs both with a release build, and holds `scripts/scoreboard`'s rows that `budgets.toml` names (`perf.ROW_instructions`, instructions retired, the key the limit itself) at any load; the times only when the machine is quiet |
| `frost fusion inspect [--json] GAME.toml` | What Fusion made of a game's C# (`crates/frost_cli/src/fusion.rs`; docs/fusion-native.md, "The inspector"): the scripts it compiles, the module's size, and a line for each loop of the scripts over a part's rows or an array: four rows at a time, or one with the first thing in the way (`frost_script::fusion::Loop`, said by `emit/wide/`). No switch for fast maths. Built with the `dotnet` feature; `tests/fusion_native.rs` holds the benchmark game's report (`benches/fusion/inspect.txt`). `scripts/fusion-bench` measures that game route by route (`benches/fusion/README.md`). Not built: every method's verdict, the stages side by side, the protocol's `fusion.inspect` |
| `frost doctor [GAME.toml] [--android] [--ios] [--json] [--why NAME]` | Says whether this machine and this `frost` are ready to make, play and ship a game, one line a check (`ok`, `FIX` with the command or link that fixes it, `warn`, `skip` and why): this frost (version, features, on PATH, `templates/` and `players/` beside it, quarantine, .NET, Rust targets for a checkout), the GPU (adapter, timestamp queries for the profiler's GPU time, half-float targets, 4 samples), the web (emcc, a browser with WebGPU by its installed version), iOS (Xcode, simulators, whether a signing identity exists) and Android (SDK, adb, NDK, Java, emulators made, phones when adb's server already runs) with `--ios` and `--android` or for a game made for that phone, named or in the folder it runs in (`profile = "phone"`, an `[ios]` or `[android]` table), else each `skip` with how to have it (`Of::Phone`), disk (free space, the cook cache), agents (Claude Code, Codex); with a game, whether it loads, its recording (`frost test` with the cache off, when it finishes in time) and the engine that wrote it, `.mcp.json` naming an absolute frost, skills current (`frost skills --here` would change N files, worked out without writing), C# and where it exports to. The checks run at once, each on a thread, each program stopped after 1.5 s, the whole in under 2 s; one late is `skip` with what to run. `--json` is held to 4 KB and is the protocol's and MCP's `doctor` (`frost_remote/src/doctor.rs`, handed the checks by `serve_doctor`); `--why NAME` prints a check's long explanation. Changes nothing (no file, window, browser, server or network; a test snapshots a fake machine and game before and after); exit status 1 when something is to fix. After the checks, the parts (`frost install`, below; `parts` in the JSON, `{name, here, next}`), which change neither. Built (`crates/frost_cli/src/doctor.rs`, `doctor/`; the GPU probe is `frost_gfx::probe`) |
| `frost install PART`, `frost remove PART`, `frost update [--check \| --undo]` | Gets or takes away a part: a row of `PARTS` in `crates/frost_cli/src/parts.rs` (name, what it gives, what it needs from outside, how it is found here, how it is got), which `frost doctor` lists after its checks, here or not here with the command or link that gets it, never a FIX. `csharp` is ours: the download with C# of this frost's own version and system, fetched from its release on GitHub (or `FROST_PARTS_FROM`, `https://` or `file://`) by the system's `curl` (the workspace has no HTTP client and takes none on), held to the `.sha256` published beside it by frost's own sha256, unpacked by the system's `tar` into `~/.coldwave/parts/csharp/` (or `FROST_PARTS`), and refused, with nothing left behind, when the sum differs or its `players/source.txt` is not this frost's source number. A frost built without `dotnet` that has it gives every command but these two to the part's `frost` (`hand_over`, first thing in `main`; on Unix by `exec`), with `FROST_STARTED` naming the one a person started, which `frost doctor`'s `path` and a game's `.mcp.json` name. `dotnet`, `debugger` (netcoredbg), `ios` (Xcode) and `android` (SDK and NDK) are others': found, named with their link, never installed. `tools/install/install.sh --csharp`, its questions on a terminal (`--yes`: none) and an upgrade run `frost install` for each part. Built; `parts.rs`'s tests fetch from a folder (no network), `tests/harnesses.rs` runs the installer with `--csharp`. `frost update [--check | --undo]` brings a frost a download installed and its parts to the newest release, the one `releases/latest.txt` of the installer's site names (`COLDWAVE_FROM`), by the same fetch, sum and unpacking, switched in only when whole, the old folder kept once as `FOLDER.before` (`crates/frost_cli/src/update.rs`; `E0581` a checkout's build, `E0586` anything that differs, nothing changed, `E0587` nothing to undo), and prints the CHANGES.md entries since. Not built: `frost doctor --fix`, the checksum inside the program, a part for the editor or an agent |
| `frost test --exported [web] [--json] [GAME.toml \| FOLDER]...` | Holds what ships to the game `frost` plays (`crates/frost_cli/src/exported.rs`, its top says the whole of it). Each game with a `replay` is played under `frost` for the world's checksum at every step, exported for the desktop with its recording into `exported/` of the cache, and the exported folder is loaded in this program, which takes a C# game's library compiled ahead of time (a `frost` with `dotnet`; the game fails when a script was compiled now instead), so the code is loaded once. Five moves, each world held to `frost`'s (`held`, over the `Route` trait, which a phone can be one more of): from the start to the end, after a reset to the end, a seek to the middle, to 0 and to the end. The first that differs fails the game with the step, which move, and the first value that differs (`differs::every_difference`). `web` adds the exported page in headless Chrome in both players (`exported/web.rs`, `exported/chrome.rs`: a DevTools client in `std`), by `frost.seek`, `frost.replay` and `frost.reset`; without Chrome or the Emscripten SDK the game says `NOT PLAYED` and the exit status is 1. It does not start the exported player program, and a page's world is not read value by value. The gate runs it for every fixture and demo (the `exported` stage, with C#: 140 games, 82 s at a load of 10 to 17 with the C# libraries compiled before, 166 s with all compiled anew at loads of 100 to 385), and `tests/csharp_aot.rs`, `tests/exported.rs`, `tests/web/exported.rs` and `tests/web_csharp.rs` hold it. Built |
| `frost store check ios\|android GAME.toml [--json]` | Says what a store still needs before the game can be built for it and sent, one item a line with its fix: the id (not `dev.coldwave.` or `com.example.`), `[export] version`, `build` and `icon`, Xcode's SDK and an Apple Distribution identity (counted, never named), or the Android SDK and `bundletool`, the release key `[android] keystore` and `key` with its password in `FROST_KEYSTORE_PASSWORD`, and on iOS the signed `.ipa`, not built yet. `--json` gives `{store, game, ready, items: [{name, state, says, fix}], next}`. Builds, signs and sends nothing; exit status 1 until ready. `frost store build android GAME.toml --out DIR` then writes the `.aab` (bundletool, jarsigner, validated) and the apk signed with that key, libraries stored on 16 KB in both, and refuses with the missing items listed while any is (`E0580` for a key that cannot sign). Built (`crates/frost_cli/src/export/store.rs`, `bundle.rs`), and `frost store build ios` too (`frost help store`); `upload` is not |
| `frost changes [REVISION]` | Prints `CHANGES.md` as the binary was built with it, for a maker who has no checkout; with a revision (the number after `r` in a replay's `engine`), only the entries added since. Built |
| `frost dev`, `frost serve`, `frost mcp`, `frost protocol` | Play a game in a window with live reload; serve it over the protocol or MCP; list the commands. Built: see `STATE.md` |
| `frost dap` | Debug a game's scripts from an editor: the Debug Adapter Protocol on standard streams, a bridge to the protocol's `debug.` commands of an engine it starts (`frost serve`, or `frost dev` for a window) or joins; for a game in C#, a relay to the person's own netcoredbg attached to that engine (`src/dap/csharp.rs`). Built: `frost dap --help` |
| `frost export web` | Writes the folder a static web host serves. Built: see `STATE.md` |
| `frost play DIR [--port N] [--exit-after SECONDS]` | Serves a folder `frost export web` wrote, as it is, on 127.0.0.1 for a browser to play: the export's page, players and game files, with the media types, `no-store` head and refusals of `frost dev --web`. Prints `serving http://127.0.0.1:PORT/` first; 0, the default port, picks a free one. No game is loaded: no protocol, no WebSocket, no reload, nothing written. A folder without `index.html`, `gpu/`, `gl/` and `game/` is refused in one sentence (E0520). Built |
| `frost profile summary GAME.toml [--steps N] [--warm N] [--budget-ms MS] [--json]` | Plays the recorded input, each step drawn off-screen and waited for, and prints `profile.summary` and `profile.spikes` of the frames, made by the protocol's own code (`crates/frost_cli/src/profile.rs`). Built. `frost profile ab GAME.toml (--copy NAME \| --folder DIR) [--steps N] [--rounds N] [--draw] [--json]` prints the protocol's `profile.ab`: the game and a change of it on the same recorded steps, the same world or where they part, work exactly, time as pairs. Built. `record` and `export` are designed, not built (`docs/design/profiling.md`) |
| `frost budgets` | Measures every budget and compares it to `budgets.toml` |
| `frost migrate` | Rewrites project files to the current version. Not built: until it is, `CHANGES.md` says what to change by hand |

Before you say a change works, run `frost check`, `frost test` and `frost budgets`, and report the
real output. If a command does not exist yet, say so instead of guessing its result.

## How to work here

- **Smallest change that solves it.** No speculative options, no new abstraction for one
  caller, no drive-by refactors.
- **Answer the no-bloat test** (DISCIPLINE.md, section 5) in the pull request for anything
  that adds a feature, an option, a dependency or public API.
- **Respect the layers.** If a change needs a sideways or upward dependency, the design is
  wrong. Stop and say so; do not add the dependency.
- **Keep third-party types inside their crate.** `wgpu` only in `frost_gfx`, physics engines
  only in `frost_physics`, Luau only in `frost_script`, Tauri only in `frost_editor`.
- **Never hand-write what the schema generates:** bindings, inspector UI, protocol schemas.
- **Editor parity.** Anything you add to the editor must also work through the protocol.
- **Prove performance with a replay.** Do not claim a speed-up without the numbers.
- **Verify by running.** Use headless runs, replays and screenshots. Do not report success
  from reading code alone.
- **Luau first** for samples, templates and gameplay examples.
- **Declare a command once.** Never hand-write a CLI verb, an MCP tool or a binding.
  Regenerate `protocol.snap` and commit it with the change.
- **The scripting reference has one source.** A new script global or drawn component is
  documented in its crate's `reference.md` (tests compare both tables with the code), then
  build `frost` and run `scripts/reference` to regenerate `docs/scripting.md` and every
  page under `docs/reference/` from that binary. A call's entry (`frost reference
  sound.play`, `reference.read`) is written nowhere: `crates/frost_remote/src/reference/calls.rs`
  makes it from the table's row, the call's type in `types.d.luau`, the C# library's own
  signature and the parity table's row (`reference/forms.rs`), and its example
  (`reference/examples.tsv`, each played for three steps in a fresh game by
  `crates/frost_cli/tests/examples.rs`, or marked `not run: WHY` there, said in its entry and
  counted by that test); a test holds every entry whole and to 500 tokens, a
  number proposed for `budgets.toml` and not yet there. `docs/first-game.md` is run by
  a test too: its code blocks are applied to a fresh `frost new` game.
- **Editor behaviour is an action** with a stable id. Shortcuts go in keymap data files.
- **Editor features never import each other.** Use actions, contributions and services.
- **A change an author notices goes in `CHANGES.md`.** Whatever moves a recorded game's
  checksum or changes what an existing game does gets a line there, newest first, with
  what to write for the old behaviour.
- **A new engine component's name is checked before it is chosen.** A game that declared
  that name stops loading (`E0528` names it, the revision that took it and says to rename
  the game's own), so grep every fixture and template for it first, and say in its
  `CHANGES.md` entry that a game's own of that name must be renamed (`E0528` finds the
  revision by that). `tests/owned.rs` fails when any fixture declares a name the engine
  owns in its space. No namespacing: a plain name, checked.
- **Keep files under 1,000 lines.**

## Iterating

- Check only what you touched while working: `cargo test -p <crate>` and
  `cargo clippy -p <crate>`. Run the full suite once, before the pull request.
- Every few minutes, `scripts/verify changed`: the fast checks, clippy and the tests your
  uncommitted and unpushed changes reach (by the push's own rules, `scripts/affected`),
  but the tests that export a player or drive a phone, which it says it leaves to the
  push. It prints its time and skips what it already passed for the same files.
- Before handing a tip on, `scripts/verify preflight`: what fails a push most (the format,
  the lengths, the banned words, public, the licences, the site's facts with the command that
  measures them again, clippy in every build the gate lints, `cargo doc`, `frost budgets`),
  in minutes, on record as `land` is. A landing runs it first. When the tests fail, each failed test runs once more alone and
  one that passes then is said FLAKY: the gate still fails; find its cause.
- After a rebase and before `git push`, `scripts/verify land`: every check of the push that
  compiles, lints, documents or reads text (clippy, with C# and for every player and
  target, `cargo doc`, the reference, `frost budgets`, the tests that read the shipped
  text), in minutes, and no test suite, which its last line says. It is the push's own
  first part (`scripts/affected check` holds that it runs nothing else), and what it
  passes is on record, so the push does not run it again.
- Use one git worktree per task. Keep its build output separate; never share a target
  directory between worktrees.
- Agents in parallel worktrees may share one cook cache: set `FROST_CACHE` to one folder
  outside them before `cargo` runs (`.cargo/config.toml` sets it only when it is not set),
  and a game's pictures and models cooked by one worktree are taken from the cache by the
  others. A key holds the code that cooks (`frost_assets`' source, `build.rs`) beside each
  importer's version, so worktrees whose cook differs never take each other's blobs; a
  change to an importer's output still raises its version (`crates/frost_assets/importers/`),
  for people. Copies and served games of one program share it already, and a
  file the program hashed once for a key is not hashed again (`sha256_known`).
- The players `frost export` builds are kept in `frost-players/` of the checkout's git
  folder (`.git`, shared by every worktree; `target/players/kept` with no git), whatever
  `FROST_CACHE` a test gives it, each under a key of what it was built from
  (`crates/frost_cli/src/export/key.rs` says what that is and why a kept one is sound): a
  change to a crate that is not in a player's graph, to a test or to a document keeps
  that player, and a worktree whose player has the same inputs as one another worktree
  built copies it. A change to `frost_core` is in every player's key: the tests then
  build thirty-four players and the C# check five more, each some 45 s of one processor
  (fat LTO), which is most of what the `tests` check takes after such a change. A player
  built from a file its key does not hold is not kept, and the export says so: add the
  file to `OUTSIDE` in `key.rs`.
- Stop only the processes you started. Never kill by process name.
- Run long checks one at a time, not chained in a single shell call.

## Pull requests

Follow `CONTRIBUTING.md` and `.github/pull_request_template.md`.

- One problem per pull request. Reproduce it first, with a failing test or a replay.
- Fix the class, not the case: check sibling cases before you call it done.
- Fill in **How it was verified** with the commands you ran and their real output.
  Visible changes need before and after screenshots.
- If the change needs a product decision, label it `needs-decision` and stop.

## Pitfalls

- A load is not always a new program to a game's C#. `frost` compiles a script at each
  load into a context of its own, so its static fields start as written; scripts compiled
  ahead of time (a web page's .NET, an exported game's library, which `frost` also takes
  when it lies beside the game) are loaded once, and a game loaded again finds them as
  the game before left them (a 3D game in C# in a page after `frost.seek(0)`). The host
  calls `OnRestore` of such a script before anything else of it (`adopted_before` in
  `crates/frost_script/src/csharp.rs`), so only a test that loads a game twice in one
  program with code compiled ahead of time sees a static that is not a cache:
  `fixtures/csharp/again`, `tests/csharp_aot.rs` and `tests/web_csharp.rs`; for any game,
  `frost test --exported` (it exports and plays the game again after a reset and seeks),
  and `frost check` warns of such a field on its line (`W0317`, `LeftBehind` in
  `crates/frost_script/dotnet/Scripts.Refusals.cs`, the one warning the compile lets through).
  What the world keeps of a `[FusionCompile]` class's statics is walked by reflection where
  the generated code cannot name a type (`Kept.Dyn` in `dotnet/Fusion.Kept.cs`), which
  Native AOT trims: each script's assembly is a trimming root (`ship.rs`), a tuple's fields
  and every collection the walk makes are named to the trimmer (`Made<T>`), and a field has
  no metadata token there. `frost test --exported fixtures/csharp` found all three. And a frame is
  input: a player that gave a filling game its screen's frame plays a recording in the
  recording's (`Session::reset_in`, `Shape`; `answer` in `crates/frost_player/src/main.rs`).
- Under Fusion's machine code a step of a module with a persistent heap (a static field
  that holds an array, a list, an object or a text) may run twice: one that fills the heap
  stops, the heap is made larger and the step runs again from where it began
  (`crates/frost_script/src/fusion_again.rs` lists what is made as it was). So what such a
  step prints is held and shows when the step ends (or stops), not at the line: a line
  printed before an engine's own line of that step, or before a debugger pauses, shows
  after it. .NET prints at once; the order of a step's own lines is the same.
- A C or C++ library's `qsort` is the machine's C library too, and keeps no order between
  things that compare equal: measured, Recast and Detour built with macOS's give a tile
  other bytes than with a sort that keeps their order (the `mesh` example's last stage).
  A vendored library that sorts is given a sort of ours under that name by its build
  (`build.define("qsort", "vr_sort")` in `crates/frost_physics/build.rs`). And Recast's
  ledge filter makes a slope steps: ground rising more than `climb` over two cells is not
  walked whatever `slope` says, so a default `climb` must be at least `2 * cell * tan(slope)`.
- Luau's `math.sin` and its kin are the machine's C library, and C libraries differ in
  the last digit: measured, macOS arm64 and the browser build disagree in every one of
  them, and in `%`, `math.lerp` and `math.noise` too, because a C++ compiler on arm64
  fuses a multiply and an add. The sandbox therefore replaces fourteen functions with
  the `libm` crate (`crates/frost_script/src/math.rs`) and `.cargo/config.toml` builds Luau
  with `-ffp-contract=off`. `fixtures/math` folds thousands of results of each into its
  checksum, pinned natively and held equal in both web builds. What is left is `^` with a
  power other than a written 2, 3 or 0.5: scripts use `math.pow`. The engine's own code is held
  to the same: what works out a world calls `frost_core::math`, never `f32::sin` or `hypot`
  (`crates/frost_cli/tests/layering.rs`). Tested: macOS arm64 and
  Chrome's WebAssembly. Not tested: Linux, Windows (where Luau compiles `%` under MSVC's
  fast floating point), x64.
- For the same picture on every backend keep every drawn edge on a whole frame pixel. A
  sprite with an odd width centred on a whole unit, or a 1-unit speck on one, puts its
  edges on pixel centres once a camera zooms by an odd number, and backends may round
  those differently. Give such sprites even sizes, or place them half a unit off.
- In 3D the same goes for depth. Both faces of a mesh are drawn, so at its outline a face
  turned away from the eye meets one turned to it, and a pixel whose middle lies on that
  edge is covered by both at one depth to the last bits: which wins is how each backend
  rounds (`fixtures/meadow`: a grass blade's back face natively, its front in both
  browsers, 35 levels apart). Comparing depths, or moving a vertex shader's sums, cannot
  settle it. A thing seen only from outside says `MeshDraw::solid`, as a scatter's places
  do, and its faces turned away are drawn a 4096th farther (`vertex.wgsl`). Turning it on
  for every mesh changes kept pictures of seven fixtures, at such edges.
- A Rust raw string holding Luau ends at the first `"#`, which Luau code with a `"#"`
  tile in it has: write such a script as `r##"..."##`.
- On Linux the workspace needs the ALSA headers to build (`libasound2-dev` on Debian and
  Ubuntu), because `frost` and the default player link the sound output. Without them the
  build stops in `alsa-sys` with a `pkg-config` error. The same goes for libudev
  (`libudev-dev`, the build stops in `libudev-sys`), which `frost` and a game that binds a
  gamepad read pads through. `frost export` names the package when a player fails to
  build for want of it (`E0512`). The workflow file installs both; no event starts it
  (CONTRIBUTING.md, "Linux").
- `unsafe_code = "forbid"` cannot be allowed for one file. The seven crates that cross a
  foreign function boundary (`frost_platform`, `frost_assets`, `frost_gfx`, `frost_physics`, `frost_render`, `frost_audio`,
  `frost_script`) copy the workspace lint table with `deny` instead; `crates/frost_cli/tests/layering.rs` keeps the
  copies equal to the original and keeps `unsafe` inside `frost_platform/src/web.rs`, `frost_platform/src/android.rs`, `frost_platform/src/ios.rs`,
  `frost_assets/src/basis.rs`, `frost_gfx/src/browser.rs`, `frost_physics/src/ffi.rs`, `frost_physics/src/jolt.rs`, `frost_physics/src/recast.rs`, `frost_render/src/ttf.rs`,
  `frost_audio/src/vorbis.rs` and `frost_script/src/debug.rs` (the script debugger's calls
  into Luau, built only with the `debug` feature).
- An Ogg Vorbis sound of ten seconds or less is decoded whole when the game loads. A
  longer one is kept as its file and decoded as it plays, 2,048 moments at a time, in the
  sound device's own thread (the decoder asks for no memory after it is opened), and goes
  round with no gap. Measured in that thread on an Apple M4 Max (callbacks of 512
  moments at 44,100, so 11.6 ms each; release build; `crates/frost_audio/src/timing.rs`
  is the measurement, run by hand): decoding one chunk takes 70 microseconds in the
  middle and 180 at worst, and the mixer's whole callback 15 and 205, under 2% of the
  callback's time. A debug build's callback is 103 and 421. No other machine was timed. There is one decoder for it, so it can be the music and not a sound
  over others: `sound.play` of one is `E0430`, on every machine. On the web the engine
  decodes every Ogg file whole when the game starts and hands the page the samples
  (`frost_platform::give_page`, the page's `frost.given`): no browser's decoder is asked, so
  every browser plays the same samples a desktop does, at the cost of holding a long
  track decoded (about 21 MB a minute of stereo at 44,100). `frost check` warns of a
  sound over three minutes in a project with a `[web]` table (`W0437`, in
  `crates/frost_remote/src/parts.rs`); the table is the one sign a project gives that it
  is meant for a browser, so a game exported without one is not warned.
- `fixtures/music`'s Ogg files are not written by its `make.py`: no encoder is in the
  repository. Encoding them again gives other bytes (the encoder stamps a serial number
  from the clock), and the hashes two tests pin (`frost_audio`'s `a_file_is_poured...` and
  the web test `music_is_held...`) move with them.
- Glyphs from a font file are the same pixels everywhere only at their own size: a text
  with `size` 2 or under a zoomed camera is enlarged by the graphics device, which blends
  to within one level of another device. Keep such text out of a picture that is
  compared between devices (`fixtures/fonts` has none). The renderer builds its batch
  before it uploads pictures, because the batch is what finds new glyphs.
- An entity's name is world state (`World::name`, `World::named`): the scene file's keys
  and `spawn({ name = "boss" })` both give one, `find` and the protocol both read it, a
  snapshot carries it and the checksum covers it. A name another living entity has is
  refused (`E0006`; `E0106` when a scene brings it). There is no list of names anywhere
  else: do not add one.
- `fixtures/kit.luau` is the one source of the script library templates share. Each
  template keeps a copy so its folder is a whole game; a test holds the copies equal.
  Edit the source, then copy it over each `fixtures/*/kit.luau`.
- `Rotation` is its own component, like `Opacity`, and not a field of `Sprite` or `Rect`:
  a new field in a component every game uses would move every game's checksum.
- The batch has one blend state: the shader multiplies colour by alpha and writes
  `alpha * (1 - add)`, and the target blends `colour + behind * (1 - alpha)`. That one
  state covers (add 0) and adds (add 1) with no second pipeline and no break in draw
  order, the same on wgpu and in `browser.c`. Do not add a pipeline for a blend mode this
  can express. `fixtures/glow` holds the three backends to one picture.
- A comparison sample (`textureSampleCompare`) or any sample that takes its level from
  the pixel's neighbours must be in uniform control flow: never after a `continue`,
  `break` or `return` that depends on the pixel's own values, in its loop or one around
  it. naga, which builds the native and WebGL2 shaders, does not always say so; Chrome's
  WebGPU compiler refuses the pipeline and the WebGPU build draws nothing (black, every
  pixel). Read such samples in a loop of their own before the loop that passes things
  over, as `lights.wgsl` reads the shadow atlas; a map of one level by
  `textureSampleCompareLevel`, which may be called anywhere, as `cascade_lit` reads the next
  cascade only where it fades in. And run the web tests that draw it.
- A pixel that asks its neighbours (`fwidth`, `dpdx`, the level a `textureSample` picks) is
  answered otherwise from one drawing to the next on Apple's cards where triangles are about a
  pixel wide: one world drawn twice is two pictures. Measured on a game with fur: hair, some 300
  pixels by up to 79 levels, until `fur.wgsl` worked its width out in the vertex; a hat of
  dense triangles far off, up to 413 pixels by up to 14, none with a fixed level. In a shader
  of thin triangles ask no derivative; give a dense model levels, so its triangles stay larger.
- Chrome's WGSL compiler also refuses constants naga takes: a decimal past `f32::MAX` that
  naga rounds down (`3.4028235e38`; write `0x1.fffffep+127f`) and a NaN made at compile time
  (`bitcast<f32>(0xffffffffu)`). A module it refuses draws nothing and a compute shader runs
  nothing, with no error natively. Keep a `u32` as a `u32` rather than in an `f32`'s bits.
  Operators it wants brackets between (`a * b ^ c`) are refused here too (`strict.rs`, `E0456`);
  for the rest the page's console names the game's file and line (`browser_module.h`).
- The pointer is input like any other: two axes from -1 to 1 and buttons that are keys,
  so it is recorded, replayed and set by a client with no path of its own. Do not hand a
  script the device, pixels or the window's size. Touch is the same pointer; a second
  finger is not followed yet. A gamepad is the same again: its buttons are keys and its
  sticks axes, one pad a player, laid out as the web's standard gamepad whatever the
  source. The page's pointer and gamepad code is checked by hand in headless
  Chrome, not by a test; the desktop's is not run at all without a window, and no pad has been plugged into a
  desktop build: only the seats (who is which player as pads come and go) are tested.
- A frame keeps its shape everywhere: a window or a target of another shape shows it as
  large as fits, in the middle, with the background colour beside it (`frost_render`'s
  `fit.rs`), and the pointer is found in that frame (`Pointer::in_frame`). The bars are
  quads drawn last, not a viewport, so both graphics backends do it with no code of
  their own. Checked on off-screen targets; in a real window it is not run.
- A frame that is late is dropped, never queued: keep only the newest and draw that.
  A queue turns one slow frame into lasting lag. `Play` runs at most four fixed steps per
  frame, discards excess whole-step debt and, under `frost dev` (`Play::tell_slow`), shows "Running slow"; a paused game owes
  nothing.
- Compiling is not booting. A check that only builds or loads a game has not shown that
  it starts: run it (`frost run --headless --steps N`, `frost check --shots`).
- A picture of 32-bit floats set to blend reads as nothing, with no error, on a WebGL2 that
  cannot blend them (no `OES_texture_float_linear`: iPhones, many Android phones; a Mac has
  it, so no test there sees it). wgpu 30 leaves such a texture on its default, which blends;
  the page sets it to `NEAREST` as its storage is made (`web/index.html`), and
  `driven::a_browser_that_blends_no_floats_draws_the_same_picture` hides the extension.
  Xcode's iPhone simulator has WebGL2 and no WebGPU: look there before you say "on a phone".
  It has no comparing samplers (its card is of Metal's family Apple2; WebKit asks for
  Apple3, an A9), so every shadow map reads as shade there: not a fault of ours.
- WebKit's snapshot of a page leaves the WebGL canvas out and shows the page behind it.
  Read the pixels from inside the page, in the task that drew the game's own frame, as
  `web/index.html` does with `canvas.toBlob`.
- A SIGTERM alone can end a child and leave the child's own child running, owned by
  nobody. To stop a tool you started, close its standard input first, then end every
  process under it, then it.
- Every function a script calls but `print` needs the world, so `find`, `each` and
  `math.random` work inside `step`, not at the top of the file. Fill `state` at the top;
  look entities up in `step`.
- After `scene.load` every entity number a script kept is dead. Fill the new scene in
  `on_scene(name)`, which the engine calls in the same step once the new entities are in
  place and before anything is drawn (and once for the scene a game starts in, as it is
  loaded, so a game sets itself up there and not in a first-step branch of `step`): look entities up again with `find` there and
  replace whatever in `state` held entities of the old scene. Do not carry a flag to the
  next step to do it; that draws one frame of the scene bare.
- What several scenes share goes in one scene file that the others include
  (`include = ["common.toml"]`), not in a copy per level. An included scene includes
  nothing itself.
- A long recording belongs in a file of its own (`recording = "run.toml"`), not in the
  project file. Players never read it and `frost export` leaves it out; the parity tests
  ask for it with `frost export web --recording`.
- A new field in a renderer component moves every game's checksum (`Tilemap.tile_h`
  did); a new component does not (`Rotation`, `Shadow`, `Pivot`, `Blend`, `Slice`, `YSort`, `Scale`). Prefer a component when the
  thing is optional.
- What the game is lives in the world or in `state`. A script's `local` is a cache: the
  checksum does not cover it, a reload empties it, and a world put back by a seek or a
  rollback will not bring it back. Anything kept in one must be rebuildable from the
  world and `state`, in `on_scene` or on first use. Breaker reads its
  brick map from the world again every step.
- Animation runs after the scripts, so an event it sends (a clip's frame event, a
  tween's `done`) is read by scripts in the next step, not the one that sent it. Such
  events outlive one clear of the queue (`World::keep_events`); whoever writes a step's
  events down reads `World::new_events`, which has each once. An easing uses `+ - * /`
  only: do not add one that needs a sine or a power.
- `repeat` is a Luau keyword and cannot be a key in `{ ... }`: an option a script
  writes in a table needs another name (a tween's is `loop`).
- A script's `state` holds plain data only (numbers, strings, booleans, tables of those).
  A function, a metatable or a vector in it stops the step with `E0307`.
- On the web a canvas the page has not sized yet is 0 by 0. The page calls `frost_resize`
  before the program starts; do not read the canvas size from Rust.

## Never

- Never read or paste Unity source, decompiled code, leaked code or console SDK material.
- Never commit a change to `budgets.toml` or to golden results. Propose the number; a
  maintainer commits it, in its own pull request.
- Never add a second way to do something that already has a way.
- Never weaken a test, a scenario or a timeout to pass a check. Never trade a budget
  miss for a degraded result.
- Never add telemetry, accounts, network calls to a vendor, or a bundled AI model.
- Never commit generated files that the build can regenerate.

## Ask a maintainer first

- A new crate, or a new direct dependency.
- Any breaking change to the public API or a file format.
- Anything that touches licensing, governance or the clean-room rule.

## References

- `DISCIPLINE.md`: the rules, budgets and definition of done.
- `CHANGES.md`: what an author notices on upgrade.
