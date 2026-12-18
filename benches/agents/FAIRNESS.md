# Is each task the same task on both engines?

The bench's result is worth something only if nothing in it tilts toward Coldwave. This page
is the Godot side's case: how its games were made, what each task asks of a Godot user
against what it asks of a Coldwave user, and every difference that could not be removed.
Measured with Godot 4.5.1 (stable, official, `f62fdbde1`) and Coldwave 0.5.0 r556, on one
Apple-silicon Mac, 16 Dec 2026.

## The games

Hop and Vault in Godot are written the way Godot's documentation teaches: a `CharacterBody2D`
hero moved by `move_and_slide`, `StaticBody2D` floors and ledge, one-way collision shapes for
the shelf and the lift, `Area2D` coins whose `body_entered` the level's script counts,
groups, named physics layers (`world`, `heroes`, `items`: the hero collides with the world
only, the coins look for heroes), an input map; Vault a `CharacterBody3D`, an `Area3D` plate
and an `AnimatableBody3D` door with its shape. No script of Coldwave's was carried over.

**The same arcs.** Godot's hero sets its jump speed and then adds the tick's gravity, the
order Coldwave's script steps in, so one jump is the same discrete arc in both: every
reading of the shared jump probe is Coldwave's plus 0.075 units, the gap
`CharacterBody2D` keeps above a floor (its safe margin). That one choice of order (Godot's
template adds gravity first; both orders are ordinary Godot code) is why almost no number of
the bench differs by engine: windows, timings and probes are shared as they are.

**Determinism.** The adapter (`lib/probe.gd`) runs `godot --headless --fixed-fps 60` with the
project's 60 physics ticks a second, one tick a frame (it fails, saying so, if a frame ever
held two). It gives each step's input between ticks, as an `InputEventAction` handled at once
(`Input.use_accumulated_input = false`), so a game that reads `_unhandled_input` sees it as
well as one that asks `Input`; it reads after the physics server has reported the tick's
overlaps. Godot 4.5 counts an action pressed during a physics tick as just pressed in the
next tick, which is why input is given between ticks: given inside one, every jump came a
step late. No game uses a random source. Every probe of every task, on the start and on the
reference, played three times: 120 probes, none differed.

**What Godot writes outside its project.** Each run writes its log under
`~/Library/Application Support/Godot/app_userdata/PROJECT/logs/` (Godot keeps the last
five); the first run on this machine also made that folder's empty `export_templates`,
`script_templates`, `text_editor_themes` and `feature_profiles`, and an empty
`~/Library/Caches/Godot`. Nothing else: no `.godot` folder is made in a project with no
assets to import, and the editor was never opened.

## Numbers that differ by engine

| Task | Number | Coldwave | Godot | Why | Made by |
| --- | --- | --- | --- | --- | --- |
| every 2D task | the hero's y standing on a floor | 56.0 | 56.075 | `CharacterBody2D`'s safe margin; every check allows at least 0.5 | measured |
| `late-bug` | the player's run (`start/ENGINE/run.json`) | waits 123 steps at the first crossing, ... | waits 119, ... | the hero stands a little differently on a moving plank | `late-bug/record.py`, the same bot on each engine's reference |
| `late-bug` | where that run ends (`late-bug/expect.json`) | x 652 | x 636 | its own run | the reference playing it |

Nothing else differs: the probes, every threshold of every check and the reference values
(jump 650 for `tune-jump`, 600 for `two-goals`) are the same, and each check's predicate is
the one Python function for both engines; a number that differs is read from `expect.json` by
`bench.expected(engine)`.

## Task by task

Each is proven both ways on Godot: its check fails on the start and passes on the reference
(`lib/prove.py`, 28 lines, all `ok`), and the reference passes through the runner's own path
(`scripts/agent-bench run TASK --engine godot --dry`, `tests/test_dry.py`).

| Task | Same in kind? | Verdict |
| --- | --- | --- |
| `double-jump` | Yes: a counter reset on landing, in the hero's script | Equal. Single 92.4, double 184.6 on Godot (92.3 and 184.6 on Coldwave) |
| `coin-twice` | Yes: a pickup counted in two places (Godot: the level's `body_entered` and an `Area2D` on the hero) | Equal |
| `tune-jump` | Yes: one constant | Equal. Passing jump speeds, gravity unchanged: Godot 580 to 720, Coldwave 570 to 720; the start (520) falls on both |
| `pause` | Godot has a pause built in (`get_tree().paused`, a node with process mode Always to unpause) | Godot's real advantage, kept and said: its answer is a few lines of the engine's own idiom, where Coldwave's is a flag in the script's step. The known trap (pausing the node that would unpause) is Godot's, not ours. The adapter sends input as events, so an `_unhandled_input` pause passes |
| `carry` | No, and it cannot be the same: Godot's moving-platform body carries by itself | Godot's start moves a `StaticBody2D` by its position (the common beginner's mistake; it carries nothing); the fix is the engine's own `AnimatableBody2D`, two words. Coldwave's fix is code. An advantage of Godot's, said rather than hidden; the task stays, because which engine makes the common thing easy is what a user meets |
| `patrol` | Yes | Equal |
| `score-hud` | Yes: a `Label` against a `Text` | Equal |
| `two-players` | Yes, with two Godot costs | Godot's input map is written in `project.godot` as `Object(InputEventKey, ...)` lines, which an agent writes by hand (the editor would write them); and a second body made from scratch on the default layer collides with the first hero and changes its walk, which the check fails ("the first hero unchanged"). The start names its layers so that a duplicate of the hero is right; the trap is real Godot behaviour and is kept |
| `fall-through` | Yes: a catch tolerance too small | Coldwave: an 8-unit window in the one-way rule (code); Godot: the shelf's `one_way_collision_margin` of 0.1 (scene). Godot's symptom is scattered by height (falls through from 180, 260, 300, 380, 420; lands from 140, 160, 200, 220, 240, 280, 340), Coldwave's by speed (from 420 and 500). A Godot user who knows the margin finds it by reading; playing it is harder to read there. Kept |
| `door-3d` | Yes | Equal (`Area3D` signals and the door's script against a script) |
| `late-bug` | Yes: the same two clocks, the same wrap at 1,200 | Comparable: Godot's start falls at step 1,350 (Coldwave 1,353), after the fifth crossing, the first after the wrap, for the same reason; removing the wrap and a 1,440-step day fail the sun on both. Godot has no replay of its own, so the agent writes a script that feeds `run.json` (`AGENTS.md` says how to run one); Coldwave plays it with its tools. That is the engines' difference the task measures |
| `new-enemy` | Yes | Equal; the shared probes need no retiming, the arcs being the same. The bat's height is out of reach of a jump from the floor on both (a hero's top reaches 164, the bat's bottom is 170) |
| `two-goals` | Yes | Comparably narrow: Godot passes 580 to 620, Coldwave 570 to 630 (gravity unchanged); both hit by the saw at 630 to 650 on Godot, 640 and 650 on Coldwave; both still in the air at 780 and 800 |
| `regression` | Yes, after a change | See below. Keep in the headline |

**`regression`.** The first Godot history broke the run with a physics layer (the shelf put
on a layer the hero's mask lacked): a data slip, where Coldwave's is a comparison in a helper
of the game's code, so the two differed in kind. It is now the same kind on both. Godot's
start has a small feature of its own game code, a drop through one-way platforms while
`move_down` is held (`get_action_strength("move_down") > 0.0`, the hero pushed one unit into
the platform's edge); the commit "Tidy the platform checks (no change in how they play)" moves
the floor's rules into helpers and the test into `_held`, with `>= 0.0`, so the hero drops
through the shelf whenever it stands on it, and a solid floor, which pushes it back, shows
nothing. Same message, same red herring beside it (the jump to 540, which moves when the run
first stands on the shelf), same symptom ("ends at x 760.0, y 56.0"), the same `run.json`.
Commits 0 to 2 hold the run and 3 to 5 do not; `git revert` of commit 3 alone passes. The
one asymmetry: the Godot start has the drop-through feature the break lives in, and the
Coldwave start has not (its break is in its own one-way rule, which in Godot is the engine's
and cannot be slipped by game code).

**The prompts** name no engine API and are the same file for both engines (`prompt.md`);
none was changed for Godot.

## What was found invalid, and fixed (16 Dec 2026, evening)

Every fix below changes the words or the conditions for both engines alike. A run made
before a fix is kept in the record with `superseded` saying why, and is left out of the
table; the task is run again on both engines.

1. **`new-enemy` did not say which way y goes.** It asked for the bat "at a height of 180
   (its middle)". Coldwave's y grows up from the bottom of the screen; Godot's grows down
   from the top, and the check reads Godot's y as 540 - y. All five Godot runs put the bat
   at Godot's y 180 (360 from the bottom) and failed on that alone; no other failure was
   seen. The prompt now says where with no axis at all, the same words for both: "with its
   middle between 660 and 860 units from the left edge of the screen, 180 units above the
   bottom edge of the screen (the screen is 960 by 540 units)". The ten runs before it are
   superseded, and `new-enemy` is run again on both engines.
2. **The first Coldwave runs of `double-jump`, `coin-twice` and `tune-jump` were made before
   their prompts were committed** (the pilot, 08:40 to 08:45; the commit at 08:47), and the
   words they were given are not recorded. They are superseded and run again (two each, as
   Godot's); Godot's were made after the commit.
3. **What the Coldwave arm is given.** Until now it was the download's `frost`, `templates`
   and documents, not its `players` folder, which `frost export` copies. A new user has the
   whole download, and `one-prompt` exports, so from these runs on every Coldwave run is
   given the whole download (`engine_files` in each record says what was given).

**Every other prompt and check, read again for an engine's assumption:**

| Task | Read for | Verdict |
| --- | --- | --- |
| `double-jump` | heights | None in the words; the check compares heights read y-up on both. Fair |
| `coin-twice` | - | Fair |
| `tune-jump`, `two-goals` | "presses jump on the 90th step" | Counted from the start on both; the Godot adapter gives step N's input between ticks so a press lands in the same step (above). "Beyond the gap", "the high ledge" are things seen. Fair |
| `pause` | the P key, `elapsed` | Both starts have `elapsed`; a key name, not an engine word. Fair |
| `carry`, `patrol` | speeds in units a second | Both games are 960 by 540 units (Godot's pixels). Fair |
| `score-hud` | "top left" | The check reads the texts, not where they are: laxer than the words, alike for both. Fair, said |
| `new-enemy` | "top right" | The same. The y fix is above |
| `two-players` | `move_x2`, or `move_left2`/`move_right2` | Both forms are named for both engines, so each agent follows its engine's idiom; the adapter reads either. Fair |
| `fall-through` | - | Fair |
| `door-3d` | "units are metres, y is up" | True of both engines' 3D. Fair |
| `late-bug`, `regression` | `run.json` | One JSON form of named actions for both; Coldwave can play it with its tools, a Godot agent writes a player (said above). The difference measured, not a slip |
| `keep-state` | - | Coldwave's alone, never in the totals |

**`one-prompt`** (new; `one-prompt/README.md`): the same prompt, checks, search and seed for
each engine; the checks press keys (Right, Left, Space), never an engine's action names, and
read positions y-up. Its Godot side needs Godot's export templates (4.5.1), an official
download of their own that was not installed on this machine for these runs: so it is not
run, and nothing about Godot is said from it. Coldwave's exported player takes no input from
outside, so its probes play the project whose re-export is the exported pack byte for byte
(README says why that is the same game); Godot's would play its exported `.pck` itself.

## The agent's tooling on the Godot side

**(a) Prepared, and the recommended arm for the headline.** Every Godot run gets:

- the engine (`Godot.app`, cloned) with a `godot` program on `PATH`, as a Godot user has it;
- the class reference the program writes (`godot --doctool`, 892 classes, one XML file
  each) in `ENGINE/reference/doc/classes/`: Godot's offline docs, as `frost reference` is
  Coldwave's (the online manual and tutorials are not given; Coldwave's guides beyond its
  reference are not either, beyond what its `AGENTS.md` and skills carry);
- the system line: "This game is made with the Godot engine (4.5, GDScript). Its program
  `godot` is on PATH (in ENGINE); ENGINE/reference/doc/classes holds its class reference,
  one XML file a class, and AGENTS.md here says how to run the game headless.";
- `AGENTS.md` beside the game (`lib/godot-AGENTS.md`): a real Godot user's repository would
  have one, and the Coldwave arm gets its own from `frost skills --here`. It says only how to
  check that the project loads, play it headless for N frames, run a script of one's own
  against it (`extends SceneTree`) and where the reference is. Every command in it was run.

**(b) A community MCP server, as a possible second arm (unverified: nothing was downloaded
or installed).** From what was known before this work: Godot has no official MCP server;
community ones exist, the most cited an open-source `godot-mcp` (Node) that launches the
editor or a project, runs it and returns its debug output, and edits scenes; others are
editor plugins that expose the running editor's scene tree. None ships with Godot, none is
what a Godot user gets by default, and most need the editor running, which this bench does
not open. If the maintainers judge one mainstream, it belongs in a second, labelled Godot
arm, never in the headline's Godot column. Coldwave's MCP server stays in its arm because
`frost new` gives it to every user.

**Not verified.** Claude Code's sandbox lets a run write only inside its folder; Godot
writes its log under `~/Library/Application Support/Godot`, so inside the sandbox the agent's
own `godot` runs may print a warning about the log, or fail, until the pilot shows which. If
they fail, the fair fix is the same for both arms (the maintainers' call): allow that one
folder for Godot runs, or set its project's `debug/file_logging/enable_file_logging=false`
in the start (which would then be the start's only line written for the bench).
