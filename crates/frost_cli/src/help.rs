//! What `frost --help`, `frost help COMMAND` and `frost COMMAND --help` print: the short
//! list, every command's lines, and the word a mistyped command most likely meant. [`HELP`]
//! is the one list of the commands: `main` runs no other, and the short list names each.

use crate::{blame, dap, new, skills};

/// The commands a game is made with, in the order they are first used: what [`short_help`]
/// begins with.
const MAKING: &str = "\
frost: the Coldwave command line

Making a game:
  frost new NAME [--template T]        start one from a template (`frost new --list`)
  frost dev GAME.toml                  play it in a window, and change it while it runs
  frost check GAME.toml                load it, play one second, say what is wrong
  frost test GAME.toml|FOLDER          play its recording to its checksum and shots
  frost playtest [GAME.toml]           whether it can still be won: a pilot plays it
  frost profile [GAME.toml]            measure, read the verdict and try a lever
  frost optimize try [GAME.toml]       prove a speed-up against HEAD (or --copy NAME)
  frost prove [GAME.toml|FOLDER]       see what changed; --says holds it
  frost review [GAME.toml]             review shots; frost land accepts the run
  frost run --headless --steps N GAME.toml
                                       run it with no window; --state prints `state`
  frost export web|desktop GAME.toml --out DIR
                                       the folder to give a player; `android ...
                                       --play` plays it on your phone (`frost devices`)
  frost reference [PAGE|CALL]          the scripting reference; --search WORDS finds
  frost mcp GAME.toml, frost serve     the game for an AI agent (MCP), or a tool
";

/// What `frost`, `frost help` and `frost --help` print: the commands a game is made with
/// ([`MAKING`]), then the name of every other one [`HELP`] lists, so none this frost has is
/// missing here (the relay is a feature a build may leave out).
pub(crate) fn short_help() -> String {
    let word = |rest: &'static str| rest.split(|letter: char| !letter.is_ascii_lowercase()).next();
    let named: Vec<&str> = MAKING.split("frost ").skip(1).filter_map(word).collect();
    let mut others: Vec<&str> = commands().filter(|verb| word(verb) == Some(verb)).collect();
    others.retain(|verb| !named.contains(verb) && (*verb != "relay" || cfg!(feature = "relay")));
    others.sort_unstable();
    others.dedup();
    let others: Vec<String> = others.chunks(11).map(|line| line.join(", ")).collect();
    format!(
        "{MAKING}
Also: {}.
Something not working: `frost doctor` says what to fix.
Every command: `frost help --all`. One command: `frost help COMMAND` or `frost COMMAND --help`.",
        others.join(",\n      ")
    )
}

/// Every command's lines: what `frost help --all` prints.
pub(crate) const HELP: &str = "\
frost: the Coldwave command line

Usage:
  frost budgets [--root DIR] [--native EXPORTED] [--web EXPORTED]
        [--scripted-native EXPORTED] [--scripted-web EXPORTED] [--csharp-web EXPORTED]
                             Measure every budget and compare it to budgets.toml. With
                             --native, the native size budget is measured from a folder
                             written by `frost export desktop`; with --web, the web
                             download budget from one written by `frost export web`. The
                             --scripted ones print the size of an exported game with a
                             script beside them, which no budget holds: the empty game's
                             player has no Luau in it, every real game's has.
                             --csharp-web holds a web export of a small game in C# to
                             its own web download budget
  frost new NAME [--template TEMPLATE]
                             Start a game: make the folder NAME as a copy of a template,
                             a finished small game to change: pong when none is named,
                             or any template `frost new --list` names. They are read from
                             the `templates` folder beside `frost`, or else from the
                             checkout `frost` was built in
  frost new --list           Name every template, one a line: its name, a tab and what
                             it is, for a program to read. `frost new --help` says more
  frost add scene NAME [--from SCENE] [GAME.toml]
  frost add script NAME [--empty] [GAME.toml]
                             Add a scene or a script to a game: write the file from the
                             engine's stub and name it in the project file's `scenes`
                             or `scripts`, every comment kept (left out: game.toml
                             here). NAME is a path from the project file's folder, with
                             or without .toml or .luau. `--from SCENE` starts the scene
                             as a copy of a scene the project file names; `--empty`
                             writes a script with nothing in it. Refused (E0446) when
                             the name is taken, is not a plain path, or is outside the
                             project
  frost add kit [GAME.toml]  Give a game in C# the kit for code brought from another
                             engine (Vector3, Quaternion, Color, Mathf, a clock,
                             sequences, a thing as an object): written into kit/ as
                             libraries of the game's own. `frost reference kit`
  frost add tests [GAME.toml]
                             Give a game unit tests: an xUnit project in tests/ whose
                             tests load the game headless, step it and assert, and can
                             hold each [FusionCompile] class to .NET at every step.
                             `dotnet test` there runs them, and so does `frost test`.
                             `frost reference csharp`
  frost add shop [GAME.toml]
                             Give a game on the web accounts by passkey, a shop paid
                             through Stripe, and hooks: written into shop/ beside the
                             project file, which needs an `id`. shop/README.md says the
                             rest. Again with a newer engine: its files are written
                             anew, the game's shop.toml stays
  frost remove scene NAME [GAME.toml]
  frost remove script NAME [GAME.toml]
                             Take back what `frost add` made: the name leaves the project
                             file and the file is deleted, only while it is still the
                             engine's stub and nothing else names it (E0446 otherwise)
  frost check [--json] [--costs] [--shots [--write-shots]] [--explain-touch] [--tuning] GAME.toml
                             List what is wrong with a game: the project file, the
                             scene, the scripts, the pictures and the key names. It
                             runs what loading the game runs, in a game that is thrown
                             away: each script's top level, and `on_scene` for the
                             scene the game starts in; then, when that loaded, the
                             game's first second on its recording, and a step that
                             fails is an error. No file is written. One problem a line, as FILE:LINE: MESSAGE. Exit
                             status 1 when the game would not load. --shots then takes
                             the frames the project lists under `shots` and compares
                             each with its picture in shots/, the most changed first;
                             --write-shots keeps the frames as they are now instead;
                             with --json, the line carries `shots` ({path, step,
                             outcome} each) and `wrote` ({path, sha256} of each
                             picture written). Every --json line carries `took_ms`,
                             the engine's own time for the run in milliseconds: the
                             one field that differs from run to run, so compare two
                             answers without it.
                             The last line says what was checked: a game with no
                             error loads and plays its first second; `frost test`
                             plays the whole recording. --explain-touch prints, before
                             it, what the project's `profile` filled in and the touch
                             controls it has (`phone profile: fill, landscape, ...,
                             1 stick + 2 buttons from your actions`), those as
                             `fingers` a project file would write, each with what it
                             is for.
                             --costs then says what the game's files cost a player who
                             downloads them: bytes and bytes with gzip by kind, the five
                             largest, how much a page waits for before its first
                             picture and what the most of that is, and what could be
                             smaller (a picture written with
                             a palette, a long WAV as Ogg Vorbis), as estimates; nothing
                             is changed. With --json, the line carries it as `costs`.
                             `frost export --verbose` prints the same at its end.
                             --tuning lists the project's [tuning] values and switches,
                             each with its default, its range and its one line
                             (`about`), for `--set NAME=VALUE`; with --json, as `tuning`
  frost cook (GAME.toml | FILE.png | FILE.glb | FILE.gltf) [--profile desktop|web]
           [--cache DIR] [--check]
                             Make the game's assets into what a player loads and keep
                             them in the cache, each under the SHA-256 of everything
                             that went into it: a second cook of unchanged files cooks
                             nothing. Pictures (PNG to a texture) and models (glTF to a
                             model, placed, welded, with its materials); other files are
                             read as written. One file alone is cooked and described.
                             The cache is --cache, FROST_CACHE, or the system's folder for
                             caches. Over 20 GB it lets go of what was used longest
                             ago, never of anything used within a day. --check cooks
                             every file again in an empty cache and requires the same
                             bytes.
                             Every command that loads a game reads its pictures
                             through the same cache; FROST_CACHE=off decodes them
  frost projects [DIR] [--deep [N]] [--json]
                             List the project files at the top of a folder (. when
                             none is named), in the order frost test walks them: each
                             .toml whose `scene` is a string, with its space (2d when
                             it says none) and how many scenes it lists. With --json,
                             [{file, space, scenes, test_of}]; a folder with none is [].
                             --deep looks in the folders under it too, N down (3 when
                             no number is given; never a hidden folder, target,
                             node_modules, build, downloads or bin), for a repository
                             whose game is a folder down: each file from the folder
                             asked about, with its folder, whether it has a replay,
                             and main, true for the one file of each folder that is
                             its game (not a saved test; one with a replay first,
                             then the one named after its folder, then game.toml)
  frost test --unaccept RUN.toml [--json]
                             Undo the last Accept (--write) of a run as far as the
                             engine's copy goes: once the run's project file has its
                             bytes from before that Accept back, put back the game as
                             accepted then (.frost/accepted/NAME.before, one level);
                             after the game's first Accept, take the copy away with
                             the folders that Accept made, to the byte.
                             Refused, changing nothing, when nothing is kept or the
                             project file is not as it was. --json says what it wrote
  frost test [--write [--accept-shots] | --restore] [--against DIR] [--set NAME=VALUE]... [--json] [GAME.toml | FOLDER]...
                             Test every game.toml under a folder (left out: this one),
                             and every other project file there that has a `replay`:
                             load it, play its recorded input for the steps its `replay`
                             gives and require that checksum of the whole run, and
                             compare its `shots` with their pictures. One line a game;
                             exit status 1 when one failed. A game with no `replay`
                             has no recorded run: its line says so, it is counted
                             apart from those that pass, and it fails nothing. One stretch in the middle
                             is played twice, put back from a snapshot in between, and
                             has to go the same way both times. A game with tests/
                             (`frost add tests`) also has them run by `dotnet test`,
                             said on its line; one that fails fails the game. A failed checksum in
                             a folder with changes not yet committed to git is told the
                             first step, value and script line that differ from the
                             committed game. --write writes the checksum and its
                             `checkpoints` into the project file instead, and keeps
                             the game as accepted in .frost/accepted/NAME: a later
                             failure is told the first step, value and line that
                             differ from it, before git HEAD (--against DIR: kept
                             in DIR). It takes each shot's picture that is not kept.
                             A kept one that changed is not replaced: it is left, the
                             frame now written beside it as shots/NAME.new.png and
                             what changed as shots/NAME.diff.png (in magenta), and
                             the game's line says NOT FINISHED with the command that
                             accepts them, exit status 1. With --accept-shots it
                             writes over the kept one and removes the two beside it.
                             A game it wrote for says ACCEPTED, with the pictures
                             that changed; exit status 0.
                             --set NAME=VALUE plays every game with that tuning value
                             (a switch) in place of its own: the checksum holds when
                             what it changes is in no part of the world, and the
                             shots say what it changed. It does not go with --write.
                             --json prints one line for the whole test: each run's
                             result (`state`: passed, failed or no_replay, counted as
                             `passed`, `failed` and `no_replay`), length, what it was told against and the first
                             difference as values, for a program to read; for a run
                             that names no step, the stretch it first differs in, why,
                             and whether accepting it is sound, and `took_ms`, the
                             engine's own time for the whole test (the one field
                             that differs from run to run).
                             --restore asks instead whether the game can be put back to
                             a snapshot: at each checkpoint it takes one, plays on, puts
                             it back and plays again, also after a stretch of other
                             input, and fails a game that goes another way (a script
                             keeps state in a `local`, not in `state`)
  frost test GAME.toml --recordings DIR [--write] [--set NAME=VALUE]...
                             Play every recording under DIR against the game as it is
                             now, each held to the run it records: a recording's own
                             file (`recording = [...]`, what `input.history` returns)
                             with its `replay` and `checkpoints` beside it. Up to six
                             at once; one line for all, after the first that fails
                             with its step, value and script line, from the game as
                             accepted or committed. Exit status 1 when one failed.
                             --write writes what each comes to into its file (one with
                             none yet starts from `replay = { steps = N, checksum =
                             \"0000000000000000\" }`)
  frost test --exported [web] [--json] [GAME.toml | FOLDER]...
                             Hold what ships to the game `frost` plays: each game with
                             a `replay` is exported for the desktop with its recording
                             (into the cache; C# compiled ahead of time), and the
                             exported game is played to the end of the recorded run,
                             started again and played again, and put at a middle
                             step, at step 0 and at the last, every world's checksum
                             the one `frost` has at that step. A world that differs
                             fails the game, with the step and the first value that
                             differs. `web` also plays the exported page in headless
                             Chrome, in both of its players; without the Emscripten
                             SDK or Chrome it says NOT PLAYED, exit status 1
  frost test --says PART[@STEP]... [--against REV] [--json] [GAME.toml | FOLDER]...
                             Hold a change to what it said it changes: the game on
                             disk is played beside the game at REV (left out: HEAD)
                             on its recorded input, and must differ from it only in
                             the parts said, each from its step on (parts as
                             world.checksum names them: Transform.x, state:ball.luau,
                             entities). Fails at the first step where another part
                             differs, with the value and the line that wrote it, and
                             at a shot whose picture changed where no part said does.
                             A part said that never differs is a warning. --says is
                             given once a part, or with parts joined by commas.
                             Needs a git repository with changes (E0523, status 2)
  frost fusion inspect [--json] GAME.toml
                             What Fusion made of a game's C#: the scripts it compiles,
                             its module's size, and a line for each loop over a part's
                             rows: four rows at a time, or one, with the first thing in
                             the way. Needs a `frost` built with C# and the .NET SDK
  frost playtest [GAME.toml|FOLDER] [--steps N] [--json]
                             Play the game from its start with the player its project
                             file names, with no window, and say how that ends by the
                             project's [playtest] table: won, lost, stuck (nothing of
                             its `progress` changed for `stuck` steps), out of steps,
                             or failed. The player is a pilot, a Luau script that
                             reads the game and holds its inputs (`pilot =
                             \"pilot.luau\"`), so it plays on after a change; with none
                             named the project's recording plays, and the answer says
                             so. Prints the step and why, the last things that changed,
                             and the files it wrote beside the project file: what was
                             held, as a recording that plays the same run again with no
                             pilot (.frost/playtest/NAME.toml, for `frost run --input`
                             and `frost test --recordings .frost/playtest`), and a
                             picture of the end (NAME.png). --steps N plays N steps at
                             most (left out: the table's `steps`, 36000 with none).
                             --json prints the protocol's `game.playtest` answer, at
                             most 4 KB, with the picture named and not in it. Exit
                             status 0 only when the game was won, 1 for any other end
                             or with no [playtest] table to say one, 2 when the game
                             does not load or the table or the pilot has a mistake.
                             `frost reference playtest` has the table and a pilot to
                             start from
  frost bench [--steps N] [--warm N] [--draw] [--sound] [--json] [--check]
          [--set NAME=VALUE]... [GAME.toml | FOLDER]...
                             --set measures the game with that tuning value in place
                             of its own, as frost run --set plays it.
                             Measure a game: play its recorded input (for its `replay`
                             steps, or N, or 600) and print how long a step takes, as
                             the median, the 99th percentile and the worst over the
                             steps: the whole step, each stage of it (input, ui,
                             physics, scripts, animation, events) and the spans inside
                             them; steps a second; the process's memory and the
                             scripts'. The first 30 steps warm up and are not measured
                             (--warm). --draw draws each step off-screen too, as a
                             window draws it, and adds the renderer's spans, quads,
                             draw calls and triangles, and
                             waits for the graphics card each frame so `frame` is its
                             whole cost, and adds `gpu` (and `gpu PASS`), the card's own
                             time by its timestamps where it has them; --sound mixes
                             each step's sound as --wav does and prints its peak. --json prints one JSON
                             object. --check holds each game to `perf.NAME_step_ms`,
                             `perf.NAME_draw_ms` and `perf.NAME_compile_ms` (a game's
                             screens compiled at load) in budgets.toml (NAME is the game's
                             folder), and the exit status is 1 when one is over. The
                             load average is printed: a busy machine's numbers lie
  frost sim GAME.toml --worlds N [--steps S] [--seed-from K] [--threads T]
          [--checksum step|every N|end|off] [--profile] [--json] [--speed]
                             Play N worlds of the game at once, world i from seed K + i
                             (K left out: the project's seed, so world 0 is the game
                             frost run plays), each on the project's recording for its
                             `replay` steps or S or 600, with no window, sound or
                             picture, spread over T threads (left out: one a core), each
                             world's physics on one. Prints each world's checksum (the
                             first four and a digest of all; --json every one): its
                             world at the end (end, the default), its run as frost run
                             sums it (step), every N steps, or none (off); and steps a
                             second per world and in all, the start's time, the wall
                             time, the memory and the threads. --profile has the
                             profiler time the worlds' steps; --speed prints the shape
                             MuJoCo's speed test prints. Not for a game in C# (E0485).
                             docs/simulate.md has the numbers
  frost prove [GAME.toml|FOLDER] [--says PART,...] [--against REV|accepted] [--after N] [--json]
                             Report the working tree's proof; --says holds it.
  frost optimize try [GAME.toml] [--copy NAME] [--against REV|accepted]
        [--steps N] [--rounds N] [--draw] [--metric time|work] [--json]
                             Accepted (0), rejected (1), or a picture trade (2).
  frost land [GAME.toml] [--copy NAME] [--says PART,...] [--undo] [--json]
                             Accept the run and commit; in a copy, copy.land.
  frost review [GAME.toml] [--copy NAME]
                             Review pending shot pictures: accept, reject or skip.
  frost profile [GAME.toml] [--target desktop|phone|web] [--tier NAME] [--budget-ms MS] [--json]
                             Verdict, top three costs, levers and the next command.
                             Every frame is drawn on this machine, off-screen:
                             --target phone or web holds them to that budget (11 or
                             14 ms) and measures no phone or browser, as the verdict says
  frost profile summary GAME.toml [--steps N] [--warm N] [--budget-ms MS] [--json]
                             Say why a game's frames take what they take: play its
                             recorded input, each step drawn off-screen and waited for
                             (with no graphics adapter not drawn, and it says so),
                             and print the protocol's profile.summary of the frames
                             (what bounds them, the largest costs with their script
                             line or render pass, the work a frame does, what changed)
                             and its spikes, each with its cause. --budget-ms sets
                             what a spike must go over (0: twice the median alone).
                             --json prints {game, summary, spikes}
  frost profile ab GAME.toml (--copy NAME | --folder DIR) [--steps N] [--rounds N] [--draw] [--json]
                             Play the game and a change of it (a copy, or a folder of
                             changed files) on the same recorded steps and compare them
                             step by step: the same world or where they part, the
                             scripts' work exactly, the time as pairs (profile.ab)
  frost run --headless --steps N [--shot [STEP=]FILE.png]... [--frames DIR
          [--from N] [--to M] [--every K]] [--overlay physics] [--input FILE.toml]
          [--reload STEP=FILE.luau] [--sounds] [--wav FILE.wav] [--state]
          [--record FILE.jsonl] [--saves DIR] [--size WxH] [--frame WxH] [--player N]
          [--safe L,R,T,B[@STEP]]... [--touch]
          [--set NAME=VALUE]... [--beside REF.png] [--compare NAME=VALUE]
          GAME.toml
                             Run a game for N fixed steps with no window and print the
                             step count and two numbers: `world checksum`, of the world
                             after the last step (what `game.info` reports), and `run
                             checksum`, of every world from the start to there (what a
                             project's `replay` holds when N is its `steps`, and `frost
                             test --write` writes). The lines are `steps:`, `world
                             checksum:` and `run checksum:`, in that order: read one
                             by its name, since options add lines after. GAME.toml is a project
                             file (scene, Luau scripts, components, recorded input) or
                             a bare scene. --shot writes the last frame as PNG, or the
                             frame after step STEP as STEP=FILE.png, and can be given
                             more than once. --frames writes every frame into DIR, or
                             those from step N to step M, every Kth. Frames of steps in
                             a row are what a player sees: each keeps what the one before
                             left (`taa`, live light), from the first written or the last
                             --shot on. A --shot, and each frame with --every 2 or more,
                             is a still: its step alone. --overlay physics
                             draws every collider, joint and contact over each picture
                             written: a bare scene whose bodies have no Rect or Sprite
                             is black without it. --input plays the
                             recording in FILE.toml (the `recording` text that
                             input.history returns) in place of the project's.
                             --reload swaps in the code of the
                             script with that file name just before step STEP.
                             --sounds also prints each sound and haptic the game asks
                             for, with its step (nothing is played: a run has no sound
                             output). A run that asked for haptics ends with a line that
                             counts them, `haptics: 14 (light 9, medium 4, success 1)`.
                             --wav writes what the run would sound like as a WAV file:
                             16-bit stereo, 48,000 moments a second, 800 to a step, the
                             same bytes every run; and prints its peak, where 1 is
                             all a machine can play and more is cut off (W0438).
                             --state prints what the scripts keep in `state` at the
                             end, as one line of JSON after `state: `, by script; a
                             thing's field at a step is `frost blame`'s to read.
                             --record writes the session record: JSON lines of the
                             input, events, sounds and reloads of each step, and a
                             checksum every 60 steps, on the game's clock.
                             A run starts from the saves its recording declares
                             (`saves` beside `recording`), or none, and writes none;
                             --saves reads them from DIR instead and writes them there.
                             --set NAME=VALUE runs the game with one number of its
                             [tuning] table changed (`frost check --tuning` lists them),
                             and can be given more than once; a picture written says
                             each value not at its default in its `frost set` text.
                             --beside REF.png writes each --shot with the reference
                             picture beside it, made its height: a model as the game's
                             camera and light draw it, by what it is drawn to match.
                             --compare NAME=VALUE plays the run again with that value
                             set too and writes each --shot as the two frames and where
                             they differ, side by side, then says whether the run
                             checksum moved: whether it changed a value of the world.
                             --size draws the pictures W by H, the frame filling
                             them: the same game and checksums at any size (a video
                             at 1920x1080). --frame runs the game in a frame of W by
                             H in place of its own, to see it at another shape: the
                             game sees its frame, so a recording plays differently
                             there (W0456 says so).
                             --player N draws the pictures player N sees: through
                             their camera, with their HUD (`frost reference For`). The
                             game and its checksums are the same whoever looks.
                             --safe runs the game with its frame's safe part that far
                             in from its left, right, top and bottom, in its units, as
                             a phone's notch and home bar give a frame that runs under
                             them ([window] safe = under): frame.safe() says it and
                             the interface's anchors keep clear; input, as the frame is.
                             --safe L,R,T,B@STEP turns the phone as the run reaches
                             that step: the insets change and the game goes on,
                             told by the event `reshaped`.
                             --touch draws the touch controls over every picture,
                             as a phone shows them (its 390 points of height):
                             with --size 1170x540, a phone on its side
  frost dev GAME.toml [--port N] [--exit-after SECONDS] [--player N]
                             Play the game in a window with the keys the project binds,
                             serve the protocol on 127.0.0.1 (the port is printed; 0, the
                             default, picks a free one), and reload a script the moment
                             its file is saved, keeping the game running. A game whose
                             scripts save keeps its saves in saves/ beside the project.
                             --player N shows what player N sees (`frost reference For`)
  frost dev GAME.toml [--size WxH] [--fullscreen] [--uncapped] [--replay]
                             Measure a window: --size opens it that many points (a
                             Retina screen draws two pixels a point each way),
                             --fullscreen covers the screen, --uncapped shows each frame
                             as soon as it is drawn (no vsync), --replay plays the
                             recorded input, as frost bench does. The window it got is
                             printed in points and pixels; profile.summary says it too
  frost dev GAME.toml (--host [IP:PORT] | --join IP:PORT|CODE) [--port N]
                             Play the game with other players over the network, by
                             rollback (docs/multiplayer.md): --host waits in its window
                             for the others and prints the address they join with,
                             127.0.0.1 and a free port unless one is given; --join plays
                             as the next player. The title bar says which player this is
                             and, when the game waits for someone, who and for how long.
                             Closing the window says goodbye: that player's input is at
                             rest from then on, alike on every machine.
  frost run --headless (--host [IP:PORT] | --join IP:PORT|CODE) --seconds S
          [--condition LATENCY_MS,JITTER_MS,LOSS] [--sums FILE] [--shown] GAME.toml
                             The same with no window, 60 steps a second by the clock,
                             each player's input its recording: prints the steps played
                             and confirmed, the rollback's counters and how many frames a
                             window would have shown of a world later taken back (with
                             --shown, how many of their pixels differ from the
                             confirmed picture). --sums writes the checksum of every
                             confirmed step, one a line (empty before a late joiner came
                             in). --condition makes what this
                             peer sends late, uneven and lossy, for a test.
  frost dev|run --headless GAME.toml (--host | --join CODE)
          [--relay ADDRESS --relay-key KEY [--token HEX]]
                             The same through the relay the project names (`[net] relay`)
                             or this one (wss://HOST, or HOST:PORT over UDP): --host makes
                             a room and prints its code, --join CODE plays in it. KEY is
                             the relay's public key (`frost relay --public-key`), the
                             token the game's server's
  frost dev GAME.toml --web [--port N] [--exit-after SECONDS]
                             The same in a browser: export the game for the web, serve
                             it at http://127.0.0.1:PORT/, and send each saved script to
                             the open tabs, which swap it in and keep playing
  frost export web GAME.toml --out DIR [--recording] [--slim] [--any-engine] [--fetch] [--player-name NAME] [--verbose]
                             Write the folder a static web host serves: the page, the
                             game's files and two builds of the player (WebGPU, WebGL2),
                             and print in one line where, and what a browser downloads.
                             --verbose prints each file each kind of browser downloads,
                             the players taken and the game's costs, as --costs says. A `frost`
                             with a `players` folder beside it (a download) copies
                             the players from there (for a 3D game with physics, the
                             ones with 3D physics) and needs nothing else. A game
                             with KTX2 pictures takes players that read them, a
                             download of their own: unpack it beside frost, or
                             --fetch gets it once into frost's cache from where
                             FROST_KTX2_PLAYERS_FROM says (E0554 says so);
                             `use = plain` under `[pictures]` does without them. --slim
                             builds them instead, with only what the game uses.
                             Without that folder, or with --slim, they are built:
                             that needs a checkout of the engine, Rust, and the
                             Emscripten SDK on PATH. Either way the players must be
                             of the source this `frost` was built from: when they are
                             not, the export is refused (E0517), since such a player
                             would play another engine than `frost run` does.
                             --any-engine exports all the same.
                             A recording kept in a file of its own is left out, since
                             players play live input; --recording exports it too.
                             Saves are kept in the browser's localStorage, by the
                             project's `id` (left out: the folder's name).
                             --player-name NAME builds a player with none of the
                             engine's names in what a browser is sent: its files are
                             NAME.js and NAME.wasm, the page's object is window.NAME
                             (not window.frost), a save's key starts with NAME.save.,
                             its lines start with `player: ` and its exports are
                             `player_…` alone. It is always built, never copied.
                             A site's own script drives the game through that object
                             (checksum, drive, advance, replay, reset, seek):
                             docs/web-page.md.
                             A game in C# (a `frost` with C#) runs in .NET's runtime
                             for a browser, exported beside the player; one whose every
                             script is marked [FusionCompile] is compiled to a module
                             with no .NET, as is every game with FROST_CSHARP_WEB=0.
                             --fetch lets the packages of .NET's that needs be fetched
                             once when neither frost nor the SDK has them (E0311):
                             docs/web-page.md.
                             To hold an export to `frost run`: export with --recording,
                             serve DIR (`frost play DIR`) and open /?hold=N. The page plays the recording
                             for N steps, stands still and prints to the console
                             `frost_player: holding at step N checksum X`, where X is
                             the `world checksum` of `frost run --headless --steps N`
                             (the world at that step, not the run's). More options:
                             &backend=gl or &backend=gpu picks the build, &size=WxH
                             the canvas, &mute plays no sound at all (no audio is
                             opened, so a script cannot turn it on: open the page
                             again without it to hear it), and &report=/path POSTs the held frame (a
                             PNG) to that path on the same host, with the printed
                             lines in the header X-Frost-Lines (percent-encoded) and
                             the build in X-Frost-Backend
  frost play DIR [--port N] [--no-qr] [--exit-after SECONDS]
                             Play a folder `frost export web` wrote: serve it as it is at
                             http://127.0.0.1:PORT/ (printed; 0, the default, picks a
                             free port) for a browser to open. Only that folder is
                             served, on this machine only; there is no protocol and no
                             reload, and nothing is written
  frost play GAME.apk [--device NAME|SERIAL] [--reinstall]
                             Play an apk `frost export android` wrote on a phone, as
                             `frost export android --play` does (`frost devices`)
  frost play GAME.app [--device NAME|UDID] [--sign IDENTITY] [--profile FILE] [-- ARGS]
                             Sign an app `frost export ios --device` wrote with your
                             development identity and profile, install it on your
                             iPhone and start it, ARGS going to the player; a picture
                             of `-- --picture-at N --out NAME.png` comes back beside it
  frost relay [--config relay.env] [--print-config | --public-key]
                             Run a relay for games played over the internet.
                             One UDP socket, and one for browsers (FROST_RELAY_WEB);
                             rooms by a 6-character code, every input held, every packet
                             encrypted (docs/guide/guides/relay.md).
                             Settings: FROST_RELAY_* or the same lines in --config's file
                             (tools/relay/relay.env.example); --print-config shows each
                             and where it came from, a key only by its fingerprint
  frost relay --new-key [--out FILE]
                             Make a relay's key: into FILE, which only its owner may
                             read, or to standard output; its fingerprint to stderr
  frost relay --token-key [--out FILE]
                             Write the key tokens are signed with, alone: what a
                             game's server holds instead of the relay's key
  frost relay token --game ID@VERSION [--room CODE] [--user TEXT] [--own 1,7] [--ttl S]
        [--token-key FILE]   Sign a connect token with the relay's key or that file, as a
                             game's server does: who plays and what they own, for one
                             room or (without --room) any
  frost relay --check HOST:PORT --game ID@VERSION
                             Prove a running relay of these settings' key: a room made,
                             listed and joined, 60 steps both ways, a checksum compared,
                             one line a check
  frost export desktop GAME.toml --out DIR [--recording] [--slim] [--any-engine] [--fetch] [--verbose]
                             Write a folder for this system: the player, named after the
                             game (the project's `title`, or its folder), and the game's
                             files beside it, and print in one line where and its size
                             (--verbose: each file, as the web export). Started with no
                             arguments it plays that game. The player comes from
                             where the web ones do. With --recording, `DIR/NAME --hold N` plays the
                             recording for N steps and prints the same line as the page.
                             Saves are kept in the system's folder for a person's data,
                             by the project's `id` (left out: the folder's name). A game
                             in C# (a frost with C#) has its scripts compiled ahead of time
                             into one library beside it, with no .NET under it; --fetch lets the one
                             package that needs be fetched when the SDK has it not
                             (docs/csharp.md). One whose every C# script is marked
                             [FusionCompile] is compiled by Fusion to machine code
                             instead (csharp/fusion.dylib, no .NET at all), on ios and
                             android too; without wasm2c or a C compiler the export says
                             so in one line and .NET compiles it (frost reference export)
  frost export ios GAME.toml --out DIR [--device] [--recording] [--any-engine] [--fetch] [--play [--sign ID] [--profile FILE]]
                             Write DIR/NAME.app for the iPhone simulator (--device: an
                             iPhone, unsigned; --device --play signs it and plays it
                             there, as `frost play GAME.app` does): the player, Info.plist and the game's
                             files. The download's player, else built from a checkout;
                             needs Xcode (E0500), and in a checkout `rustup target add
                             aarch64-apple-ios-sim`. Prints the
                             app's id. `xcrun simctl launch --console-pty SIM ID --hold N`
                             prints the same line as the page. docs/export.md. A game
                             in C# has its scripts compiled ahead of time into a
                             framework of the app's, which the player opens; --fetch lets
                             the phone's .NET runtime package be fetched once (docs/csharp.md)
  frost export android GAME.toml --out DIR [--recording] [--any-engine] [--fetch] [--play [--device NAME|SERIAL] [--reinstall]]
                             Write DIR/NAME.apk for arm64 Android 8.0 and later, signed
                             with a debug key: GameActivity, whose Java (androidx's) --fetch
                             fetches once (E0556), and the game in its assets. It targets Android 16 (API 36) with libraries
                             linked for 16 KB pages, as Google Play asks (E0553). The
                             download's player, else built from a checkout; needs the
                             Android SDK with platform 36 and the NDK (E0535), and in a
                             checkout `rustup target add aarch64-linux-android`.
                             The player prints to `adb logcat -s frost_player` and takes its
                             arguments from `adb shell setprop debug.frost.args.APP_ID \"'--hold N'\"`
                             A game in C# is compiled as for ios, into libvenscripts.so beside the player.
                             --play (ios too) installs the app and starts it: on a
                             phone (`frost devices`) before an emulator, one started with no
                             window when no device is there; --device NAME|SERIAL picks one
                             of several, --reinstall replaces a copy signed with another
                             key (and its saves). At a terminal the game's own lines follow,
                             errors in red, until it ends or Ctrl-C. On iOS: the booted
                             simulator, one booted with no window when none is
  frost export ... --files pack|loose
                             How every export writes the game: `pack` (the default) seals
                             its files in one, game/game.pack, which the player checks whole
                             before it loads anything and refuses changed by a byte (E0803):
                             no scene or script is read by opening the folder. It is not copy
                             protection: no key is hidden. `loose` writes each file as it is,
                             for a game that is to be read or modded. For the web the packs
                             are gzipped and under 24 MB each, for any host. The project's `[export]
                             files` says the same, and --files wins. `frost dev`, `frost run`
                             and the editor always read the game's own files
  frost pack list FILE.pack  Name each file in a pack and its size, never what is in them
  frost devices [--pair] [--json]
                             List the Android phones (USB and Wi-Fi), the emulators that
                             run, the booted iOS simulators and the iPhones the Mac knows
                             (--json: one row a device): each one's name and Android,
                             how it is connected and whether it is ready (\"waiting for you
                             to allow USB debugging on the phone\"). With no phone connected
                             it says how to connect one. --pair pairs a phone over Wi-Fi
                             (Wireless debugging, Android 11 and later): it waits for the
                             phone's \"Pair device with pairing code\", runs `adb pair` (adb
                             asks for the code) and connects it. An iPhone shows whether
                             it is reached and Developer Mode is on. Needs adb (E0536)
  frost store check ios|android GAME.toml [--json] [--ipa FILE]
                             What a store still needs before the game can be built for it
                             and sent: the id, version, build number and icon, the SDK, a
                             signing identity, bundletool; each missing one with its fix.
                             Builds, signs and sends nothing. Exit status 1 until ready.
                             --ipa reads a built .ipa back, item by item: its payload,
                             Info.plist keys, id and version, platform, icons, launch
                             screen, privacy manifest, profile and signature
  frost store build android GAME.toml --out DIR
                             Once nothing is missing, a signed .aab and apk for Google Play,
                             signed with the project's [android] keystore and key; the
                             password is read from FROST_KEYSTORE_PASSWORD (E0580 without).
                             The upload stays yours. `upload` is not built yet
  frost store build ios GAME.toml --out DIR [--sign IDENTITY] [--profile FILE]
                             Once nothing is missing but the package, DIR/NAME.ipa: the
                             device export, told the SDK and Xcode it was built with,
                             signed with an Apple Distribution identity and an App Store
                             profile from the keychain and ~/Library (or as named), zipped
                             as Payload/NAME.app, then checked as --ipa checks it.
                             `--sign -` signs ad hoc, which no store takes, to check the
                             rest on a Mac with no identity. The upload stays yours
  frost serve GAME.toml [--port N [--stdio]] [--join-file PATH [--read-join-file PATH]]
          [--saves DIR] [--progress] [--fusion]
                             Serve the game over the protocol: JSON-RPC 2.0, one object
                             per line, on standard input and output, or with --port on a
                             TCP socket bound to 127.0.0.1 (0 picks a free port). With
                             --stdio too, on both at once, for any number of clients of
                             the port; the address is then printed on standard error.
                             With --saves the game's saves are kept in DIR, and a
                             game.reset is one more launch from it; without, they end
                             with the session. --join-file serves both (port 0 unless
                             --port says) and writes PATH, for this user alone, with
                             the address and token before it says it listens; it is
                             removed when the session ends. --read-join-file writes
                             another with the read-only token: an agent that joins
                             by it changes nothing in the game (E0447) until the
                             editor's session.mode lets its hand. The editor's
                             session.token {tag} writes PATH.handN, a join file for
                             one hand alone: whoever joins by it is that hand, and
                             writes or only reads as session.mode last set it.
                             --progress tells the load first, a JSON line per file:
                             {\"event\":\"game.starting\",\"phase\":\"scene\"|\"scripts\"|
                             \"pictures\"|\"models\",\"done\":N,\"total\":M,\"file\":F},
                             then {\"event\":\"game.started\"}; on a terminal, one line
                             on standard error written over in place. --fusion serves
                             the game with each [FusionCompile] class (every C# script
                             of a game with none marked) as Fusion's machine code, as a
                             desktop export with fusion = \"native\" runs it: what a C#
                             test's parity mode holds to .NET
  frost mcp GAME.toml [--saves DIR] [--tools core|all]
                             Serve the game to an AI agent: the Model Context Protocol
                             on standard input and output, the same commands as tools.
                             The client is listed the core of the loop first (11 tools,
                             about an eighth of every tool's descriptions); the tool
                             tools_more {group} lists a group more, and --tools all
                             lists every tool from the start. Any tool can be called
  frost mcp (--join-file PATH | --join 127.0.0.1:PORT --token-file PATH) [--who NAME]
          [--tag TAG] [--mode plan|ask|trial|free] [--tools core|all]
                             The same tools for the game a running session plays (an
                             editor's `frost serve --port 0 --stdio`, or `frost dev`): the
                             agent and the person act on one game, and every write the
                             agent makes names it (session.hello: --who, or the MCP
                             client's own name). --join-file reads the file `frost serve
                             --join-file` writes, waiting up to ten seconds for it, so
                             the agent's arguments are the same at every start of the
                             game; with --join, PATH holds the token the session
                             printed. --tag (or FROST_HAND_TAG) is the editor's own
                             name for the agent's task, kept with its hand. --mode is
                             the editor's mode for it: in plan the session refuses
                             all it asks but reads (E0447). When the session ends
                             this says so (E0522) and exits
  frost blame GAME.toml [--input RUN.toml] [--step N] (ENTITY.COMPONENT.FIELD
          [--history N] | --pixel X,Y) [--json]
                             Say why a value is what it is at step N of the recorded
                             input: the scene line, script line, system or client that
                             wrote the field last, and what it was before. With --pixel,
                             say what is drawn at a pixel of the frame, who made it and
                             who put it there. `frost help blame` has the whole of it
  frost film GAME.toml --cameras FILE.toml [--cameras FILE.toml]... --out DIR
          [--size WxH] [--fps N] [--shutter K] [--angle DEGREES] [--only CAMERA]...
          [--player N] [--takes] [--codec x264|videotoolbox|prores] [--frames]
          [--check] [--still STEP]...
                             Film the recorded run from cameras that are not in the
                             game: keys, follow, orbit or the game's own, cut, slowed or
                             held while the camera goes on (docs/film.md). Eight moments
                             a frame (motion blur, no shimmer), the game's own sound
                             laid under, each film an MP4 by ffmpeg on PATH. Refuses a
                             run whose checksum is not the recording's (E0593). --player N
                             films what player N is shown (`For`). --check plans only;
                             --still writes each camera's picture at a step
  frost dap                  Debug a game's scripts from an editor: the Debug Adapter
                             Protocol on standard input and output. The editor's launch
                             request names the game. `frost dap --help` says how to set an
                             editor up
  frost protocol [COMMAND]   List the protocol's commands, or describe one in full.
                             The script debugger is its `debug.` commands, served by
                             dev, serve and mcp: debug.attach, debug.breakpoints, then
                             debug.state, debug.stack, debug.scope, debug.step and
                             debug.continue. It is never in an exported game
  frost skills [--out DIR | --here]  Install reference skills and agent harness files
  frost skills --port [--all | --engine ENGINE] [--out DIR]  Detect a Unity, Godot,
                             Defold or Unreal game and write the skill that ports it to
                             Coldwave, in that game's project
  frost reference [PAGE|CALL]  Read the small game-making core, a page or one entry
  frost reference --search WORDS
                             Find ranked entries with page names
  frost reference --all      Print the whole scripting reference
  frost reference --types [GAME.toml]
                             Print the script API as Luau types, with the game's
                             components, for an editor's language server (luau-lsp)
  frost schema [--kind scene|project|ground] [GAME.toml]
                             Print a file's JSON Schema, for Taplo and VS Code's Even
                             Better TOML: write it to a file and begin the TOML with
                             `#:schema ./scene.schema.json`. A scene's (the kind when
                             none is named) is made from the same component schemas
                             and reference rows as the reference: every thing,
                             component and field with its type, default, range, words
                             and what it is; with a game, its own components and
                             their comments, and a 3D game's Transform. A project
                             file's is the keys the reader takes, each with what the
                             reference says of it; with a game, its actions are the
                             words an action may be, and a 3D game's keys are there.
                             A ground file's (NAME.ground.toml) is the cook's keys
  frost doctor [GAME.toml] [--android] [--ios] [--json] [--why NAME]
                             Say whether this machine and this frost are ready, one
                             line a check: ok, FIX with the command or link that
                             fixes it, warn, or skip and why. This frost (version,
                             features, on PATH, templates/ and players/ beside it,
                             quarantine, .NET, Rust), the GPU (adapter, timestamp
                             queries for the profiler's GPU time, half-float targets,
                             MSAA), the web (Emscripten, a browser with WebGPU), the
                             disk (free space, the cook cache) and agents (Claude
                             Code, Codex). A phone's tools with --android (SDK, adb,
                             NDK, Java, emulators, phones) and --ios (Xcode,
                             simulators, whether a signing identity exists), or for
                             a game made for that phone, named or in this folder
                             (profile = \"phone\", or its [android] or [ios] table);
                             else each is skip. With a game: whether it loads, its
                             recording and the engine that wrote it, its .mcp.json
                             and skills, C#, and where it exports to. The checks run
                             at once, in about two seconds at most. Changes nothing:
                             no file, window, browser, server or network. --json
                             for an agent (4 KB at most; MCP's `doctor` tool too);
                             --why NAME explains one check at length. Exit status 1
                             when something is to fix. After the checks, the parts
                             (`frost install PART`): each here or not, never a fix
  frost install PART, frost remove PART
                             Get or take away a part: what a machine can have beyond
                             this program, which `frost doctor` lists. `csharp` (scripts
                             in C#) is fetched from this version's release over HTTPS
                             with the system's curl, held to the sha256 published
                             beside it, and unpacked into ~/.coldwave/parts (or the
                             folder FROST_PARTS names); from then on frost hands
                             every command to it. `dotnet`, `debugger`, `ios` and
                             `android` come from others: frost says the command or
                             link that gets each and installs nothing
  frost update [--check | --undo]
                             Bring a frost a download installed, and the parts it has
                             (`frost install`), to the newest release: the one
                             releases/latest.txt of https://coldwave.sh names (or of
                             COLDWAVE_FROM, as the installer reads it), fetched with
                             the system's curl, each file held to the sha256 published
                             beside it, unpacked beside this frost's folder and switched
                             in only when all of it is whole; then what changed since
                             (`frost changes`). The folder it replaced is kept once, as
                             FOLDER.before: --undo puts it back. Anything that differs
                             or fails changes nothing (E0586). --check only says which
                             release this is and which is newest. A frost built from a
                             checkout is not updated (E0581)
  frost changes [REVISION]   Print what changed between versions that a game's author
                             notices, newest first, with what to write to have the old
                             behaviour: the engine's CHANGES.md, as this `frost` was built.
                             With a revision (`r27` in a replay's `engine`), what was
                             added since
  frost --version            Print the version, the revision and the commit (with `+`
                             when it was built from changes not committed), then each
                             feature beyond the plain build: ` +csharp +dotnet` for
                             the download with C#, ` +nodevices` for one with no sound
                             device or gamepads
  frost --help, frost help   Print the commands a game is made with and the names of the
                             others; --all prints this, every command's lines
  frost COMMAND --help, frost COMMAND -h, frost help COMMAND
                             Print what one command takes, and exit 0; a command that
                             is not built exits 2. `frost help blame` has the whole of
                             blame, `frost help new` and `frost help dap` theirs

FROST_PHYSICS_WORKERS=N      Step each game's physics on N threads (1 to 16; left out:
                             1) in every verb that plays one. The results are the same
                             bits on any number; a step of many bodies is shorter. An
                             exported player and a web page always use one
FROST_SCRIPT_THREADS=N       Run a C# script's `Parallel` loops, and a compiled script's
                             chunks of rows, on N threads (1 to 8; left out: the
                             machine's cores, at most 8). The results are the same bits
                             on any number. A web page always uses one

Not built yet: migrate, ship.";

/// The word after `frost` of each of [`HELP`]'s commands, some more than once, and of its
/// options (`--version`).
fn commands() -> impl Iterator<Item = &'static str> {
    HELP.lines().filter_map(|line| line.strip_prefix("  frost ")?.split_whitespace().next())
}

/// Whether `verb` is a command: one [`HELP`] lists. `main` runs no other, so no command can
/// be made that the help does not have.
pub(crate) fn has(verb: &str) -> bool {
    commands().any(|known| known == verb)
}

/// ` Did you mean "X"?` for the command of `frost --help` that `verb` most likely meant.
pub(crate) fn verb_meant(verb: &str) -> String {
    frost_core::meant::did_you_mean(verb, commands())
}

/// What one command takes: its own help where it has one, else its lines of [`HELP`].
/// `None` for a word that is not a command.
pub(crate) fn help_of(verb: &str) -> Option<String> {
    match verb {
        "new" => return Some(new::HELP.to_owned()),
        "skills" => return Some(skills::HELP.to_owned()),
        "dap" => return Some(dap::HELP.to_owned()),
        "blame" => return Some(blame::HELP.to_owned()),
        "help" => return Some(short_help()),
        "--all" => return Some(HELP.to_owned()),
        _ => {}
    }
    // Each command's lines start `  frost VERB` and run until the next command's.
    let mut said = String::new();
    let mut ours = false;
    for line in HELP.lines() {
        if let Some(rest) = line.strip_prefix("  frost ") {
            ours = rest.split_whitespace().next() == Some(verb);
        } else if !line.starts_with("    ") {
            ours = false;
        }
        if ours {
            said.push_str(&line[2..]);
            said.push('\n');
        }
    }
    (!said.is_empty()).then(|| format!("Usage:\n{}", said.trim_end()))
}
