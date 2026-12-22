"""Scripted trips: for some of the tasks, the shortest sequence of calls that does the task
on Coldwave with what its first answers say, played with no model.

`benches/agents/trips.json` holds, for each task it scripts, the calls an agent makes, one
entry a tool call: `read` (the files it reads, one call), `edit` (one file of the task's
reference solution laid over the start: an agent's one edit), or `sh` (one shell call in
the game's folder, with `frost` on PATH and TMPDIR a folder of the trip's own), with the
exit status it must end with (`exit`, left out 0) and the words its output must hold
(`says`). Each `sh` call may hold several commands, as an agent's does: what counts is
the round trip. `before` is the count the same task took on the surface before these
calls were possible, and why, for the record; it is not played.

What holds the count: `tests/test_record.py` (the `agentbench` stage, no engine) requires
every trip's call count to be the one it records, and `frost_cli`'s test `agent_trips`
plays every trip with the `frost` just built, so a change of the engine that takes away a
fact a call relies on fails there. Neither ever starts a model.

    python3 -I benches/agents/lib/trips.py --frost PATH/frost [TASK...]

Standard library only.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bench  # noqa: E402

TRIPS = bench.AGENTS / "trips.json"
KINDS = ("read", "edit", "sh")


def load():
    return json.loads(TRIPS.read_text())["tasks"]


def kind(call):
    """The one kind of a call: its key among `read`, `edit` and `sh`."""
    kinds = [key for key in KINDS if key in call]
    if len(kinds) != 1:
        raise ValueError("a call is one of %s, and this is %s" % (", ".join(KINDS), json.dumps(call)))
    return kinds[0]


def start(task, game):
    """The task's start as a run gets it: assembled, and a git repository with the start
    committed (a history's start is one already)."""
    bench.assemble(bench.AGENTS / task, "coldwave", game)
    if not (game / ".git").exists():
        bench.git(game, "init", "-q")
        bench.git(game, "add", "-A")
        bench.git(game, "commit", "-q", "-m", "start", when="2026-11-30T10:00:00+0000")


def play(task, trip, frost, work):
    """Plays one trip: what went wrong (None when every call did what it says), and each
    call's answer in bytes as the agent would read it (a file read: its bytes; an edit: 0,
    the harness's own short answer; a shell call: what it printed)."""
    game = work / task / "game"
    scratch = work / task / "tmp"
    scratch.mkdir(parents=True)
    start(task, game)
    env = dict(os.environ, PATH=str(Path(frost).parent) + os.pathsep + os.environ.get("PATH", ""),
               TMPDIR=str(scratch), FROST_CACHE=str(work / task / "cache"))
    solution = bench.SOLUTIONS / task / "coldwave"
    sizes = []
    for n, call in enumerate(trip["calls"], 1):
        what = kind(call)
        if what == "read":
            missing = [name for name in call["read"] if not (game / name).is_file()]
            if missing:
                return "call %d reads %s, which the start has not" % (n, ", ".join(missing)), sizes
            sizes.append(sum((game / name).stat().st_size for name in call["read"]))
        elif what == "edit":
            kept = solution / (call["edit"] + bench.KEPT)
            if not kept.is_file():
                return "call %d edits %s, which the solution has not" % (n, call["edit"]), sizes
            shutil.copyfile(kept, game / call["edit"])
            sizes.append(0)
        else:
            done = subprocess.run(["/bin/sh", "-c", call["sh"]], cwd=game, env=env, capture_output=True, text=True,
                                  timeout=600)
            said = done.stdout + done.stderr
            sizes.append(len(said.encode()))
            if done.returncode != call.get("exit", 0):
                return "call %d `%s` ended %d, not %d:\n%s" % (n, call["sh"], done.returncode, call.get("exit", 0), said), sizes
            for words in call.get("says", []):
                if words not in said:
                    return "call %d `%s` did not say %r:\n%s" % (n, call["sh"], words, said), sizes
    return None, sizes


def main():
    parser = argparse.ArgumentParser(description="Play the agent bench's scripted trips with a frost.")
    parser.add_argument("--frost", required=True)
    parser.add_argument("tasks", nargs="*")
    args = parser.parse_args()
    trips = load()
    failed = 0
    with tempfile.TemporaryDirectory(prefix="trips-") as work:
        for task in args.tasks or sorted(trips):
            wrong, sizes = play(task, trips[task], Path(args.frost).resolve(), Path(work))
            calls = len(trips[task]["calls"])
            if wrong:
                failed += 1
                print("%s: FAILED: %s" % (task, wrong))
            else:
                print("%s: %d calls, each as it says (%d before), %d bytes of answers" % (
                    task, calls, trips[task]["before"]["calls"], sum(sizes)))
    print("trips: %d played, %d failed" % (len(args.tasks or trips), failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
