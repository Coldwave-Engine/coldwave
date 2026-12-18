"""Every task's reference solution, run by `scripts/agent-bench --dry` through the same path
an agent's run takes (start assembled, engine copied, skills written, check on a copy), passes,
and no file of a solution is in a start. Needs FROST (a Coldwave download's `frost`, whose
folder is given to the runner) and GODOT (Godot's program, alone or in `Godot.app`, whose
folder is given): each engine's half is skipped, and says so, without its program. The tests
of how the bench keeps its files and of the runner's scan for paths outside a run need nothing."""
import importlib.machinery
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
AGENTS = ROOT / "benches" / "agents"
sys.path.insert(0, str(AGENTS / "lib"))
import bench  # noqa: E402

# The harder four, beside the first ten: each must be listed and pass through the runner.
HARDER = ["late-bug", "new-enemy", "two-goals", "regression"]


def runner():
    loader = importlib.machinery.SourceFileLoader("agent_bench", str(ROOT / "scripts" / "agent-bench"))
    spec = importlib.util.spec_from_loader("agent_bench", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


def folder_of(program):
    """The folder the runner is given for an engine's program (Godot's app is three deep)."""
    path = Path(program).resolve()
    app = next((p for p in path.parents if p.suffix == ".app"), None)
    return str(app.parent if app else path.parent)


class Dry(unittest.TestCase):
    def dry_runs(self, engine, program, flag, least):
        if not os.environ.get(program):
            self.skipTest("%s names no program for %s" % (program, engine))
        engine_dir = folder_of(os.environ[program])
        with tempfile.TemporaryDirectory() as out:
            listed = subprocess.run([str(ROOT / "scripts" / "agent-bench"), "list"], capture_output=True, text=True, check=True)
            names = [l.split("\t")[0] for l in listed.stdout.splitlines() if engine in l.split("\t")[1].split(",")]
            # A start with no reference for the engine: one-prompt on Godot, whose export
            # needs templates not installed here (one-prompt/README.md). Said, never passed.
            unsolved = sorted(n for n in names if not (AGENTS / "solutions" / n / engine).exists())
            self.assertEqual(unsolved, [] if engine == "coldwave" else ["one-prompt"])
            names = [n for n in names if n not in unsolved]
            self.assertGreaterEqual(len(names), least)
            for name in HARDER:
                self.assertIn(name, names)
            for name in names:
                subprocess.run([str(ROOT / "scripts" / "agent-bench"), "run", name, "--engine", engine, flag, engine_dir,
                                "--out", out, "--dry"], capture_output=True, text=True, check=True)
            rows = [json.loads(l) for l in (Path(out) / "runs.jsonl").read_text().splitlines()]
            self.assertEqual(sorted(r["task"] for r in rows), sorted(names))
            for r in rows:
                self.assertTrue(r["pass"], r["check"])
            # The history the regression's agent is given: six commits, then only the change.
            game = Path(out) / next(r["project"] for r in rows if r["task"] == "regression")
            log = subprocess.run(["git", "log", "--format=%s"], cwd=game, capture_output=True, text=True, check=True).stdout.split("\n")
            self.assertEqual(log[:6][::-1], ["Hop"] + [m for _, m in bench.history(AGENTS / "regression", engine)])
            status = subprocess.run(["git", "status", "--porcelain"], cwd=game, capture_output=True, text=True, check=True).stdout
            self.assertEqual(status.strip(), "M main.luau" if engine == "coldwave" else "M hero.gd")
            for r in rows:  # what the run puts beside the game: Coldwave's skills, Godot's AGENTS.md
                self.assertTrue((Path(out) / r["project"] / "AGENTS.md").exists() or r["task"] == "one-prompt", r["task"])
            return rows

    def test_every_solution_passes_through_the_runner(self):
        self.dry_runs("coldwave", "FROST", "--coldwave", 16)

    def test_every_godot_solution_passes_through_the_runner(self):
        """Fourteen tasks (keep-state is Coldwave's alone)."""
        for r in self.dry_runs("godot", "GODOT", "--godot", 14):
            self.assertTrue(r["engine_version"].startswith("godot 4.5"), r["engine_version"])

    def test_no_solution_file_is_in_a_start(self):
        for task in (AGENTS / "solutions").iterdir():
            for engine in task.iterdir():
                with tempfile.TemporaryDirectory() as tmp:
                    start = bench.assemble(AGENTS / task.name, engine.name, Path(tmp) / "s")
                    for f in engine.rglob("*"):
                        if f.is_file():
                            given = start / bench.given(f.relative_to(engine))
                            self.assertFalse(given.exists() and given.read_bytes() == f.read_bytes() and
                                             f.name != "game.toml", "%s/%s gives the answer" % (task.name, f.relative_to(engine)))



class Kept(unittest.TestCase):
    def test_every_file_of_a_game_is_kept_under_its_bench_name(self):
        """The gate reads a file named as engines name theirs (`main.luau`) as one the
        engine's code reads; kept as `NAME.bench`, a game's file reaches only the bench."""
        folders = [AGENTS / "games" / g / e for g in ("hop", "vault") for e in ("coldwave", "godot")]
        folders += [p for p in AGENTS.glob("*/start/*") if p.is_dir()]
        folders += [p for p in AGENTS.glob("*/history/*/*") if p.is_dir()]
        folders += [p for p in AGENTS.glob("solutions/*/*") if p.is_dir()]
        for folder in folders:
            for f in folder.rglob("*"):
                if f.is_file() and f.name not in bench.SKIP:
                    self.assertTrue(f.name.endswith(bench.KEPT), "%s is not kept as NAME.bench" % f.relative_to(AGENTS))

    def test_the_runner_gives_only_the_start(self):
        """What an agent is given is the start alone: no check, probe or solution."""
        with tempfile.TemporaryDirectory() as tmp:
            for name, engine in [(n, e) for n in HARDER for e in ("coldwave", "godot")]:
                game = bench.assemble(AGENTS / name, engine, Path(tmp) / engine / name)
                given = {p.relative_to(game).as_posix() for p in game.rglob("*") if p.is_file() and ".git" not in p.parts}
                self.assertEqual(given & {"check", "prompt.md", "README.md"}, set(), name)
                self.assertFalse(any(g.endswith(".bench") or g.startswith("probes") for g in given), name)


class Outside(unittest.TestCase):
    def test_paths_are_resolved_against_the_run(self):
        bench_runner = runner()
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp) / "run"
            game = run / "game"
            game.mkdir(parents=True)
            (run / "elsewhere").mkdir()
            os.symlink(tmp, game / "door")  # a link inside the game to the folder above the run

            def call(name, **given):
                return {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": name, "input": given}]}}

            calls = [
                call("Read", file_path="main.luau"),  # in the game: allowed
                call("Read", file_path=str(run / "engine" / "AGENTS.md")),  # in the run: allowed
                call("Read", file_path="../../secret.txt"),  # above the run
                call("Edit", file_path="door/notes.md", old_string="a", new_string="b"),  # through the link
                call("Grep", pattern="x", path="/etc"),  # a system folder, no home in it
                call("Bash", command="cat ~/notes.md && ls ../elsewhere"),  # home; inside the run
            ]
            transcript = run / "transcript.jsonl"
            transcript.write_text("".join(json.dumps(c) + "\n" for c in calls))
            found = bench_runner.outside(transcript, [str(run)], game)
            self.assertEqual(found, sorted(["../../secret.txt", "door/notes.md", "/etc", "~/notes.md"]))


if __name__ == "__main__":
    unittest.main()
