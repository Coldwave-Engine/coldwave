#!/usr/bin/env python3
"""Behaviour tests for a port: play a recording, then hold what the scripts keep.

    python3 -I port_expect.py [port-tests.json] [--frost PATH] [--mark PORT-STATUS.md]

port-tests.json is a list of tests, each a behaviour of the original written down
from its source (or seen in it) and proven on the port:

    [{"row": "BH1", "name": "the player walks right and takes the first coin",
      "from": "player.gd:_physics_process, coin.gd:_on_body_entered",
      "game": "game.toml", "input": "tests/walk.toml", "steps": 150,
      "expect": {"main.luau.coins": 1, "main.luau.x": ">100", "main.luau.alive": true}}]

Each is played with `frost run --headless --steps N --state [--input FILE] GAME`, and
every `expect` key is a path into the printed state (script name, then keys; a list
index is a number), compared exactly, or with `>`, `<`, `>=`, `<=`, `!=` written
before a number, or `~` for a number within 0.01. With --mark, each passing test marks
its row verified in PORT-STATUS.md (by this test's name) and each failing one puts its
row back to `converted` with the failure as its note. Exits 1 when any test fails.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def find_frost(given):
    for c in (given, os.environ.get("FROST"), shutil.which("frost"), shutil.which("frost")):
        if c and os.path.isfile(c):
            return c
    return None


def lookup(state, path):
    cur = state
    parts = []
    # A script's name holds a dot (main.luau): join the first two parts when they make one.
    raw = path.split(".")
    if len(raw) >= 2 and raw[1] in ("luau", "cs") and isinstance(state, dict) and ".".join(raw[:2]) in state:
        parts = [".".join(raw[:2])] + raw[2:]
    else:
        parts = raw
    for p in parts:
        if isinstance(cur, dict) and p in cur:
            cur = cur[p]
        elif isinstance(cur, list) and re.fullmatch(r"\d+", p) and int(p) < len(cur):
            cur = cur[int(p)]
        elif isinstance(cur, list) and re.fullmatch(r"\d+", p) and 0 < int(p) <= len(cur):
            cur = cur[int(p) - 1]
        else:
            raise KeyError(path)
    return cur


def holds(actual, want):
    if isinstance(want, str):
        m = re.fullmatch(r"\s*(>=|<=|!=|>|<|~)\s*(-?[\d.]+(?:e-?\d+)?)\s*", want)
        if m and isinstance(actual, (int, float)) and not isinstance(actual, bool):
            op, n = m.group(1), float(m.group(2))
            return {">": actual > n, "<": actual < n, ">=": actual >= n, "<=": actual <= n,
                    "!=": actual != n, "~": abs(actual - n) <= 0.01}[op]
    if isinstance(want, (int, float)) and not isinstance(want, bool) and isinstance(actual, (int, float)):
        return float(actual) == float(want)
    return actual == want


def run_test(frost, base, test):
    game = os.path.join(base, test.get("game", "game.toml"))
    cmd = [frost, "run", "--headless", "--steps", str(int(test.get("steps", 60))), "--state"]
    if test.get("input"):
        cmd += ["--input", os.path.join(base, test["input"])]
    for k, v in sorted((test.get("set") or {}).items()):
        cmd += ["--set", "tuning.%s=%s" % (k, v)]
    cmd.append(game)
    res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    if res.returncode != 0:
        return False, (res.stderr or res.stdout).strip().splitlines()[-1:] or ["frost run failed"]
    line = next((l for l in res.stdout.splitlines() if l.startswith("state: ")), None)
    if line is None:
        return False, ["no `state:` line: is the game's script keeping its values in `state`?"]
    state = json.loads(line[len("state: "):])
    failures = []
    for path, want in (test.get("expect") or {}).items():
        try:
            actual = lookup(state, path)
        except KeyError:
            failures.append("%s: not in the state" % path)
            continue
        if not holds(actual, want):
            failures.append("%s is %s, wanted %s" % (path, json.dumps(actual), json.dumps(want)))
    return not failures, failures


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("tests", nargs="?", default="port-tests.json")
    ap.add_argument("--frost", default=None)
    ap.add_argument("--mark", default=None, help="PORT-STATUS.md to mark rows in")
    args = ap.parse_args(argv)
    frost = find_frost(args.frost)
    if frost is None:
        print("port_expect: no `frost` on the PATH; pass --frost PATH", file=sys.stderr)
        return 2
    with open(args.tests, "r", encoding="utf-8") as f:
        tests = json.load(f)
    base = os.path.dirname(os.path.abspath(args.tests))
    failed = 0
    for test in tests:
        ok, why = run_test(frost, base, test)
        print("%s %s %s" % ("PASS" if ok else "FAIL", test.get("row", "-"), test.get("name", "")))
        for w in why:
            print("     " + w)
        if not ok:
            failed += 1
        if args.mark and test.get("row"):
            import port_status
            cmd = ["set", test["row"], "verified" if ok else "converted", "--file", args.mark]
            if ok:
                cmd += ["--by", "port_expect.py: %s (%d steps)" % (test.get("name", ""), int(test.get("steps", 60))), "--note", ""]
            else:
                cmd += ["--note", "failing: " + "; ".join(why)]
            port_status.main(cmd)
    print("%d of %d behaviour tests pass" % (len(tests) - failed, len(tests)))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
