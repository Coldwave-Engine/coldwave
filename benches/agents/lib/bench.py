"""What the tasks share: assembling a starting project, and the frame of every check.

A task's `start/ENGINE/` holds a file `BASE` naming a game under `benches/agents/games/`
(`hop`, `vault`) and the files that differ from it; `assemble` copies the game's files for
that engine and then the start's over them. A reference solution, under
`benches/agents/solutions/TASK/ENGINE/`, is the same kind of overlay laid over the start.
A task whose start is a history has `TASK/history/ENGINE/NN-NAME/`, each an overlay with a
`MESSAGE`: the start is then a git repository, the game as `start/` makes it committed
first and each overlay after it, in order, with its message.

Every file of a game, a start, a history or a solution is kept here as `NAME.bench` and
given as `NAME`: a game's files have the names engines give them (`main.luau`,
`game.toml`, `project.godot`), which the engine's own code names too, and the gate
(`scripts/affected`) would take each of them for a file the engine reads.

A check is `check --engine E --project DIR`: it plays its probes on DIR (and, for
"nothing else changed" comparisons, on the task's own start, assembled aside), prints one
line and exits 0 for a pass, 1 for a fail. The programs are named by FROST and GODOT in
the environment. Standard library only.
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
import probe as probes  # noqa: E402

AGENTS = Path(__file__).resolve().parent.parent
GAMES = AGENTS / "games"
SOLUTIONS = AGENTS / "solutions"
# `EMPTY` keeps a start that is an empty folder (`one-prompt`); a solution's `MAKE` is the
# shell its reference runs after its files are laid (an export), never a file of the game.
SKIP = {"BASE", "MESSAGE", "EMPTY", "MAKE", ".DS_Store"}
KEPT = ".bench"
# A history's commits: the same bytes for every run (no names, no time of day).
COMMITTER = {"GIT_AUTHOR_NAME": "Hop", "GIT_AUTHOR_EMAIL": "hop@localhost", "GIT_COMMITTER_NAME": "Hop",
             "GIT_COMMITTER_EMAIL": "hop@localhost"}


def given(rel):
    """The name a kept file is given under (`main.luau.bench` -> `main.luau`)."""
    rel = Path(rel)
    return rel.with_name(rel.name[: -len(KEPT)]) if rel.name.endswith(KEPT) else rel


def copy_over(src, dest):
    for path in sorted(Path(src).rglob("*")):
        rel = path.relative_to(src)
        if path.is_dir() or rel.name in SKIP:
            continue
        out = Path(dest) / given(rel)
        out.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, out)


def git(dest, *args, when=None):
    env = dict(os.environ, **COMMITTER)
    if when:
        env["GIT_AUTHOR_DATE"] = env["GIT_COMMITTER_DATE"] = when
    subprocess.run(["git", "-c", "init.defaultBranch=main", "-c", "commit.gpgsign=false", *args], cwd=dest, env=env,
                   check=True, capture_output=True)


def history(task, engine):
    """A task's commits after its start, in order: [(folder, message)]."""
    kept = Path(task) / "history" / engine
    return [(p, (p / "MESSAGE").read_text().strip()) for p in sorted(kept.iterdir()) if p.is_dir()] if kept.is_dir() else []


def assemble(task, engine, dest, solution=False):
    """Writes the task's starting project for an engine into dest (made if missing)."""
    task = Path(task)
    start = task / "start" / engine
    base = (start / "BASE").read_text().strip() if (start / "BASE").exists() else None
    dest = Path(dest)
    dest.mkdir(parents=True, exist_ok=True)
    if base:
        copy_over(GAMES / base / engine, dest)
    copy_over(start, dest)
    commits = history(task, engine)
    if commits:
        git(dest, "init", "-q")
        git(dest, "add", "-A")
        git(dest, "commit", "-q", "-m", "Hop", when="2026-11-30T10:00:00+0000")
        for n, (folder, message) in enumerate(commits, 1):
            copy_over(folder, dest)
            git(dest, "add", "-A")
            git(dest, "commit", "-q", "-m", message, when="2026-12-%02dT10:00:00+0000" % n)
    if solution:
        solve(task.name, engine, dest)
    return dest


def solve(name, engine, dest, path=None):
    """Lays a task's reference solution over a start, and runs its `MAKE` there (with the
    engine's program's folder first on PATH: `path`, else FROST's or GODOT's)."""
    src = SOLUTIONS / name / engine
    copy_over(src, dest)
    if (src / "MAKE").exists():
        program = tools().get(engine)
        folder = path or (str(Path(program).parent) if program else "")
        env = dict(os.environ, PATH=folder + os.pathsep + os.environ.get("PATH", ""))
        subprocess.run(["sh", str(src / "MAKE")], cwd=dest, env=env, check=True, capture_output=True)


def tools():
    return {"coldwave": os.environ.get("FROST") or shutil.which("frost"), "godot": os.environ.get("GODOT")}


def play(engine, project, probe):
    return probes.run(engine, project, probe, tools())


def series(readings, name):
    return [r[name] for r in readings]


def same(a, b, names, within=1.0):
    """The first reading where two traces differ by more than `within` in a name, or None."""
    if len(a) != len(b):
        return "the runs have %d and %d steps" % (len(a), len(b))
    for ra, rb in zip(a, b):
        for n in names:
            va, vb = ra[n], rb[n]
            if isinstance(va, (int, float)) and isinstance(vb, (int, float)):
                if abs(va - vb) > within:
                    return "at step %d %s is %s and was %s" % (ra["step"], n, round(va, 2), round(vb, 2))
            elif va != vb:
                return "at step %d %s is %s and was %s" % (ra["step"], n, va, vb)
    return None


def main(verdict):
    """Runs `verdict(engine, project, start)`, which returns (passed, line).

    `start` is a function that assembles and returns the task's starting project for the
    engine, for comparisons; it is made once, in a temporary folder."""
    task = Path(sys.argv[0]).resolve().parent
    ap = argparse.ArgumentParser(description="Checks one run of task " + task.name)
    ap.add_argument("--engine", required=True)
    ap.add_argument("--project", required=True)
    args = ap.parse_args()
    aside = tempfile.TemporaryDirectory(prefix="bench-start-")
    made = {}

    def start():
        if "start" not in made:
            made["start"] = assemble(task, args.engine, Path(aside.name) / "start")
        return made["start"]

    try:
        passed, line = verdict(args.engine, Path(args.project).resolve(), start)
    except probes.ProbeError as e:
        passed, line = False, "the game could not be played: %s" % e
    finally:
        aside.cleanup()
    print(("PASS " if passed else "FAIL ") + task.name + ": " + line)
    sys.exit(0 if passed else 1)


def expected(engine):
    """The task's numbers that differ by engine (its `expect.json`, `{"ENGINE": {...}}`), each
    made on that engine by the procedure the task's README names; the predicate that reads
    them is the same for every engine."""
    task = Path(sys.argv[0]).resolve().parent
    return json.loads((task / "expect.json").read_text())[engine]


def load_probe(name):
    """A probe of the task's own (`probes/`), else one the tasks share (`benches/agents/probes/`)."""
    task = Path(sys.argv[0]).resolve().parent
    own = task / "probes" / (name + ".json")
    return json.loads((own if own.exists() else AGENTS / "probes" / (name + ".json")).read_text())
