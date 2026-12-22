# The agent bench

Do coding agents get more done with Coldwave than with other engines? The same agent and
model, on the same small game tasks with the same words, engine by engine: wall time, tokens
in and out, tool calls, turns, and whether a check a machine runs passed. Every run is kept.

| Folder | Holds |
| --- | --- |
| `TASK/` | `prompt.md` (the words the agent gets, the same for every engine), `start/ENGINE/` (a `BASE` game and the files that differ), `check`, `probes/`, `README.md` (why it is typical and fair, what a competent person would do) |
| `TASK/history/ENGINE/` | For a start that is a git history (`regression`): each commit an overlay with its `MESSAGE` |
| `games/` | The two games the tasks change, per engine: Hop (2D) and Vault (3D) |
| `probes/` | Probes several tasks share |
| `solutions/` | Reference solutions, overlays on a start. Never copied to an agent |
| `lib/` | `bench.py` (assembling a start, a check's frame), `probe.py` (the probe and the Coldwave adapter), `probe.gd` (the Godot adapter), `exported.py` and `search.py` (finding and playing an exported build; a seeded searched input), `record.py` (what a run records, read back from its transcript; the scrub; the table), `godot-AGENTS.md` (what a Godot run is given beside the game), `prove.py` (every check fails on its start and passes on its solution), `carried.py` (what the engine puts in every request of a run, and the trips' answers in bytes, counted with no model) |
| `tests/` | `test_dry.py`: `--dry` through the runner, for each task (needs the engines). `test_record.py`: the bench's code with no model and no engine, the `agentbench` stage of `scripts/verify` |
| `trips.json` | Scripted trips: for some tasks, the shortest calls that do it on Coldwave with what its first answers say, and how many (`lib/trips.py` plays them; `frost_cli`'s test `agent_trips` with the `frost` just built, `tests/test_record.py` holds the counts). No model, so no tokens or time |
| `results/` | `runs.jsonl`, every published run (superseded ones kept and marked), and two transcripts a test replays. The page `docs/agents/benchmark.md` shows their table |

Every file of a game, a start, a history or a solution is kept as `NAME.bench` and given to
the agent as `NAME` (`lib/bench.py`): the names engines give a game's files (`main.luau`,
`game.toml`, `project.godot`) are also written in the engine's own code, and the gate would
take each such file for one the engine reads and run most of its tests for it.

A check never reads an engine's files: it plays **probes** (input held for a number of steps,
values read at each step: `hero.y`, `state:score`, `texts`) through the engine's adapter on a
copy of what the agent left, and decides with Python shared by every engine.

The tasks: `double-jump`, `coin-twice` (a bug from its symptom), `tune-jump`, `pause`, `carry`,
`patrol`, `score-hud`, `two-players`, `fall-through` (a bug from its symptom), `door-3d`; and
apart, never in the headline, `keep-state` (a moment saved and put back plays on the same),
which only a deterministic engine can check by machine.

And `one-prompt`: one plain prompt in an empty folder to a small platformer exported for
the desktop and the web, checked by eight checks that play the exported build
(`one-prompt/README.md`).

The pilot found those ten easy (a median of 51 s, all passed), so four harder ones follow,
each a few times the work: `late-bug` (a fault that shows only after 1,200 steps of a
1,500-step input the agent is given, from a clock shared by two things), `new-enemy` (one
change in four places: the level, a behaviour, the enemy rule and a count on screen),
`two-goals` (a jump tuned into a window bounded on both sides: over a gap, and standing before
a saw arrives) and `regression` (a git history of five commits, one of which broke a recorded
run; the other four must stay).

Run (the runner is `scripts/agent-bench`; it needs the `claude` CLI and a Coldwave download):

```sh
scripts/agent-bench list
scripts/agent-bench run double-jump --engine coldwave --coldwave DOWNLOAD --out OUT --dry
scripts/agent-bench run double-jump --engine coldwave --coldwave DOWNLOAD --out OUT --runs 5 --model opus --yes --budget 5
scripts/agent-bench matrix --engines coldwave,godot --runs 5 --coldwave DOWNLOAD --godot DIR --out OUT --yes --budget 40
scripts/agent-bench table --runs OUT/runs.jsonl
FROST=DOWNLOAD/frost python3 benches/agents/lib/prove.py
FROST=DOWNLOAD/frost GODOT=GODOT_DIR/Godot.app/Contents/MacOS/Godot python3 benches/agents/lib/prove.py
FROST=DOWNLOAD/frost GODOT=... python3 -m unittest discover -s benches/agents/tests
```

The design, the engines, the costs and the threats to validity: the design note kept with the
runs (to be published with them). Godot 4.5.1 runs every task headless, proven both ways like
Coldwave; how each task compares on the two engines, task by task, and the tooling each arm
gets: `FAIRNESS.md`.
