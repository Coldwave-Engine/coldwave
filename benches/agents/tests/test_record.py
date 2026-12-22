"""The bench's own code with no model and no engine: recorded transcripts replayed through
the accounting give the numbers their runs recorded; the published page's table is the one
the recorded runs make; a run with the agent is never started without `--yes`; the scrub
leaves no name of who ran it; the one-prompt check's rules read readings as they say.

Runs in `scripts/verify changed` through `scripts/verify stage bench` (no model is ever
called: the runner is given a `claude` that fails if it is started)."""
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
RESULTS = AGENTS / "results"
PAGE = ROOT / "docs" / "agents" / "benchmark.md"
sys.path.insert(0, str(AGENTS / "lib"))
import record  # noqa: E402


def runner():
    loader = importlib.machinery.SourceFileLoader("agent_bench", str(ROOT / "scripts" / "agent-bench"))
    spec = importlib.util.spec_from_loader("agent_bench", loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    return module


def runs():
    return [json.loads(l) for l in (RESULTS / "runs.jsonl").read_text().splitlines() if l.strip()]


def check_module():
    loader = importlib.machinery.SourceFileLoader("one_prompt_check", str(AGENTS / "one-prompt" / "check"))
    spec = importlib.util.spec_from_loader("one_prompt_check", loader)
    module = importlib.util.module_from_spec(spec)
    sys.argv[1:] = []
    source = (AGENTS / "one-prompt" / "check").read_text().replace("\nmain()\n", "\n")
    exec(compile(source, str(AGENTS / "one-prompt" / "check"), "exec"), module.__dict__)
    return module


class Replay(unittest.TestCase):
    def test_each_kept_transcript_gives_what_its_run_recorded(self):
        kept = sorted((RESULTS / "transcripts").glob("*.jsonl"))
        self.assertGreaterEqual(len(kept), 2)
        by_id = {r["id"]: r for r in runs()}
        for path in kept:
            r = by_id[path.stem]
            stream = record.read(path)
            usage = stream.result["usage"]
            self.assertEqual(usage["output_tokens"], r["tokens"]["output"], path.name)
            self.assertEqual(usage["cache_read_input_tokens"], r["tokens"]["cache_read"], path.name)
            self.assertEqual(stream.calls, r["tool_calls"], path.name)
            self.assertEqual(stream.tools, r["tools"], path.name)
            self.assertEqual(stream.model, r["model"], path.name)
            # Tool results' characters are counted before the scrub, which shortens a path.
            again = {k: v for k, v in stream.breakdown().items() if k != "result_chars_by_tool"}
            self.assertEqual(again, {k: v for k, v in r["breakdown"].items() if k != "result_chars_by_tool"}, path.name)

    def test_the_breakdown_adds_up(self):
        stream = record.Stream()
        stream.take({"type": "system", "subtype": "init", "tools": ["Bash", "mcp__frost__game_step"]})
        for i, (context, out) in enumerate([(1000, 50), (1100, 40), (1500, 10)]):
            stream.take({"type": "assistant", "message": {"id": "m%d" % i, "content": [], "usage": {
                "input_tokens": 0, "cache_read_input_tokens": context, "output_tokens": out}}})
        b = stream.breakdown()
        self.assertEqual(b["fixed"], 3000)  # the first context, sent with each of 3 requests
        self.assertEqual(b["own"], 50 * 2 + 40 * 1)  # outputs read again by later requests
        self.assertEqual(b["results"], 50 * 2 + 360 * 1)  # what each request added beyond the output before it
        self.assertEqual(b["fixed"] + b["results"] + b["own"] + b["other"], 3600)
        self.assertEqual(b["mcp_tools_listed"], 1)


class Page(unittest.TestCase):
    def test_the_page_s_table_is_the_recorded_runs_table(self):
        """The table in docs/agents/benchmark.md is printed by `scripts/agent-bench table`
        from benches/agents/results/runs.jsonl, never typed: this fails when they differ."""
        made = subprocess.run([sys.executable, str(ROOT / "scripts" / "agent-bench"), "table", "--runs",
                               str(RESULTS / "runs.jsonl")], capture_output=True, text=True, check=True).stdout
        page = PAGE.read_text()
        start, end = "<!-- table: scripts/agent-bench table --runs benches/agents/results/runs.jsonl -->", "<!-- end of table -->"
        self.assertIn(start, page)
        between = page.split(start, 1)[1].split(end, 1)[0]
        self.assertEqual(between.strip(), made.strip(), "run the command above and paste its output between the marks")

    def test_no_recorded_run_names_who_ran_it(self):
        home = os.path.expanduser("~")
        user = os.environ.get("USER", "")
        for path in [RESULTS / "runs.jsonl"] + sorted((RESULTS / "transcripts").glob("*.jsonl")):
            text = path.read_text()
            self.assertNotIn(home, text, path.name)
            self.assertNotIn("/Users/", text, path.name)
            self.assertNotIn("/var/folders/", text, path.name)
            if len(user) >= 3:
                self.assertNotIn(user, text, path.name)


class NoModel(unittest.TestCase):
    def test_a_run_without_yes_prints_its_plan_and_its_cost_and_starts_nothing(self):
        with tempfile.TemporaryDirectory() as out:
            fails = Path(out) / "claude"
            fails.write_text("#!/bin/sh\necho started >> %s/started\nexit 1\n" % out)
            fails.chmod(0o755)
            done = subprocess.run([sys.executable, str(ROOT / "scripts" / "agent-bench"), "run", "one-prompt", "--engine",
                                   "coldwave", "--coldwave", out, "--out", out, "--runs", "5", "--claude", str(fails),
                                   "--history", str(RESULTS / "runs.jsonl")], capture_output=True, text=True, check=True)
            self.assertIn("plan: 5 runs", done.stdout)
            self.assertIn("estimated:", done.stdout)
            self.assertIn("not started", done.stdout)
            self.assertFalse((Path(out) / "started").exists())
            self.assertFalse((Path(out) / "runs.jsonl").exists())

    def test_a_budget_stops_a_batch_before_the_run_that_would_pass_it(self):
        bench_runner = runner()
        rows = [{"task": "t", "engine": "coldwave", "cost_usd": 2.0}]
        self.assertEqual(bench_runner.estimate("t", "coldwave", rows)[0], 2.0)
        self.assertIsNone(bench_runner.estimate("t", "coldwave", [])[0])


class Scrub(unittest.TestCase):
    def test_paths_and_names_are_replaced(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp) / "run"
            (run / "game").mkdir(parents=True)
            pairs = record.scrubs(run)
            home = os.path.expanduser("~")
            f = run / "game" / "notes.txt"
            f.write_text("cwd %s/game; home %s/x; real %s/game\n" % (run, home, os.path.realpath(run)))
            self.assertEqual(record.scrub_tree(run, pairs), [])
            self.assertEqual(f.read_text(), "cwd $RUN/game; home ~/x; real $RUN/game\n")


class OnePrompt(unittest.TestCase):
    """The check's rules on readings made by hand: no engine is played."""

    def test_a_reset_counts_only_next_to_the_hazard(self):
        check = check_module()

        def r(step, x, y, hx=300.0):
            return {"step": step, "player.x": x, "player.y": y, "hazard.x": hx, "hazard.y": 48.0}

        near = [r(0, 80, 56), r(1, 250, 56), r(2, 280, 56), r(3, 80, 56)]
        self.assertEqual(check.reset_by_hazard(near), 3)
        far = [r(0, 80, 56, hx=900), r(1, 250, 56, hx=900), r(2, 280, 56, hx=900), r(3, 80, 56, hx=900)]
        self.assertIsNone(check.reset_by_hazard(far))
        fell = [r(0, 80, 56), r(1, 290, -60), r(2, 290, -120), r(3, 80, 56)]
        self.assertIsNone(check.reset_by_hazard(fell), "a fall off the screen is not the hazard")

    def test_texts_are_read_as_the_prompt_writes_them(self):
        check = check_module()
        self.assertEqual(check.score_of({"texts": ["HOP", "SCORE 12"]}), 12)
        self.assertEqual(check.score_of({"texts": ["Score: 3"]}), 3)
        self.assertIsNone(check.score_of({"texts": ["3"]}))
        self.assertTrue(check.won({"texts": ["You Win!"]}))
        self.assertFalse(check.won({"texts": ["WINDOW"]}))


class Trips(unittest.TestCase):
    """The scripted trips' round trips (trips.json): played with an engine by frost_cli's
    test `agent_trips`; here, with none, each is held to the count it records."""

    def test_each_trip_makes_the_calls_it_counts_and_fewer_than_before(self):
        import trips
        scripted = trips.load()
        self.assertGreaterEqual(len(scripted), 3)
        for task, trip in scripted.items():
            self.assertTrue((AGENTS / task / "prompt.md").is_file(), task)
            for call in trip["calls"]:
                trips.kind(call)
                # Writing a run is not proof that it holds: `--write` skips the stretch
                # played twice from a snapshot and the stored checkpoints, which a plain
                # `frost test` after it, in the same call, plays.
                if "frost test --write" in call.get("sh", ""):
                    after = call["sh"].split("frost test --write", 1)[1]
                    self.assertIn("frost test game.toml", after, task)
            self.assertEqual(len(trip["calls"]), trip["count"], task)
            self.assertLess(trip["count"], trip["before"]["calls"], task)
        self.assertEqual({task: trip["count"] for task, trip in scripted.items()},
                         {"double-jump": 5, "regression": 4, "tune-jump": 3, "two-goals": 3})


if __name__ == "__main__":
    unittest.main()
