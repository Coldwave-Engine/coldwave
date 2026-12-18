"""Probes: one neutral way for a check to look at a game, whatever its engine.

A probe is a JSON object:

    {"place": {"hero": {"x": 760, "y": 420}},          # optional, before the first step
     "segments": [{"steps": 30, "input": {"move_x": 1, "jump": 1}}, ...],
     "read": ["hero.x", "hero.y", "state:score", "exists:coin_1", "texts"]}

A probe may read a costly name only every N steps (`"every": {"texts": 12}`), and at the
first and last readings. Each segment holds its input (every action it does not name is released) for its steps.
A segment may name keys in place of actions, `{"steps": 30, "keys": ["Right", "Space"]}`,
for a game whose actions the check does not know: the adapter presses those keys as a
player does, and the game's own bindings decide what they do (Coldwave: the actions bound
to them, read with `input.keys`; Godot: key events, which its input map turns into actions).
The answer is a list of readings, one before the first step and one after each step:
{"step": N, "hero.x": ..., ...}. Positions are the game's units with y up.

`run(engine, project, probe)` plays it with that engine's adapter: `frost serve` for
Coldwave, `probe.gd` under `godot --headless` for Godot. `project` is a folder (its
`game.toml`, or Godot's `project.godot`), a Coldwave project file, or a Godot `.pck` that
an export wrote (played with `--main-pack`). Standard library only.
"""

import json
import os
import subprocess
import tempfile
from pathlib import Path


class ProbeError(Exception):
    """The game could not be played as the probe asks (it does not load, an action is missing)."""


def segments_steps(probe):
    return sum(s["steps"] for s in probe["segments"])


def wanted(probe, names, step, total):
    """The names read after a step: all, but those the probe reads only every N steps
    (`"every": {"texts": 12}`), which are read at steps that are multiples of N and at
    the last; a reading leaves out a name not read."""
    every = probe.get("every") or {}
    return [n for n in names if n not in every or step % every[n] == 0 or step == total]


class Coldwave:
    """Plays a probe through `frost serve GAME.toml`, the engine's public protocol."""

    def __init__(self, frost, project):
        self.frost = frost
        project = Path(project)
        game = project if project.suffix == ".toml" else project / "game.toml"
        self.project = game.parent
        if not game.exists():
            raise ProbeError("no %s in the project" % game.name)
        env = dict(os.environ)
        env.setdefault("FROST_CACHE", str(self.project.parent / ".probe-cache"))
        self.proc = subprocess.Popen(
            [frost, "serve", game.name],
            cwd=self.project,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            text=True,
            env=env,
        )
        self.n = 0
        info = self.call("game.info", {})
        self.actions = list(info.get("actions") or [])
        self.held = {}
        self.bindings = None

    def call(self, method, params):
        self.n += 1
        line = json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params})
        try:
            self.proc.stdin.write(line + "\n")
            self.proc.stdin.flush()
        except BrokenPipeError:
            raise ProbeError("the game stopped (it may not load)")
        while True:
            out = self.proc.stdout.readline()
            if not out:
                raise ProbeError("the game stopped (it may not load)")
            try:
                msg = json.loads(out)
            except ValueError:
                continue
            if msg.get("id") == self.n:
                break
        if "error" in msg:
            raise ProbeError(msg["error"].get("message", "error"))
        return msg["result"]

    def close(self):
        try:
            self.proc.stdin.close()
        except OSError:
            pass
        try:
            self.proc.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()

    def place(self, entity, fields):
        for field, value in fields.items():
            self.call("world.set", {"entity": entity, "component": "Transform", "field": field, "value": value})

    def hold(self, inputs):
        wanted = {a: 0 for a in self.held}
        wanted.update(inputs)
        if wanted:
            self.call("input.set", {"actions": wanted})
        self.held = {a: v for a, v in wanted.items() if v}

    def press(self, keys):
        """Holds these keys (and no others) through the project's bindings: a button action
        is 1 while one of its keys is down, an axis the sum of its two sides."""
        if self.bindings is None:
            self.bindings = self.call("input.keys", {}).get("keys") or []
        wanted = {}
        for b in self.bindings:
            action = b.get("action")
            if b.get("player", 0) not in (0, None) or not action:
                continue
            value = wanted.get(action, 0)
            if b.get("key") is not None and b["key"] in keys:
                value = 1
            elif b.get("key") is None:
                value += (b.get("positive") in keys) - (b.get("negative") in keys)
            wanted[action] = max(-1, min(1, value))
        self.hold(wanted)

    def step(self):
        self.call("game.step", {"steps": 1})

    def read(self, names):
        out = {}
        states = None
        parts = {}
        for name in names:
            if name == "texts":
                listed = self.call("world.entities", {"with": ["Text"]})
                texts = []
                for e in listed.get("entities", []):
                    got = self.call("world.get", {"entity": e["id"], "component": "Text"})
                    texts.append(str(got["components"].get("Text", {}).get("text", "")))
                out[name] = texts
            elif name.startswith("state:"):
                if states is None:
                    states = self.call("script.state", {}).get("states", {})
                key = name[len("state:"):]
                out[name] = next((s[key] for s in states.values() if isinstance(s, dict) and key in s), None)
            elif name.startswith("exists:"):
                entity = name[len("exists:"):]
                out[name] = self._transform(entity, parts) is not None
            else:
                entity, field = name.rsplit(".", 1)
                t = self._transform(entity, parts)
                out[name] = None if t is None else t.get(field)
        return out

    def _transform(self, entity, cache):
        if entity not in cache:
            try:
                got = self.call("world.get", {"entity": entity, "component": "Transform"})
                cache[entity] = got["components"].get("Transform")
            except ProbeError:
                cache[entity] = None
        return cache[entity]


def run_coldwave(frost, project, probe):
    game = Coldwave(frost, project)
    try:
        for entity, fields in (probe.get("place") or {}).items():
            game.place(entity, fields)
        names = probe["read"]
        total = segments_steps(probe)
        readings = [dict(step=0, **game.read(names))]
        step = 0
        for seg in probe["segments"]:
            if "keys" in seg:
                game.press(set(seg["keys"]))
            else:
                game.hold(seg.get("input", {}))
            for _ in range(seg["steps"]):
                game.step()
                step += 1
                readings.append(dict(step=step, **game.read(wanted(probe, names, step, total))))
        return readings
    finally:
        game.close()


GODOT_PROBE = Path(__file__).with_name("probe.gd")


def run_godot(godot, project, probe):
    """Plays a probe with `godot --headless --fixed-fps 60 --script probe.gd` (`probe.gd`
    says how). The probe is handed over in a file beside the project, never in it; the
    script prints one JSON line a reading."""
    if not godot:
        raise ProbeError("no godot program named (GODOT)")
    project = Path(project)
    where = ["--main-pack", str(project)] if project.suffix == ".pck" else ["--path", str(project)]
    with tempfile.TemporaryDirectory(prefix="bench-probe-") as aside:
        probe_file = Path(aside) / "probe.json"
        probe_file.write_text(json.dumps(probe))
        try:
            done = subprocess.run(
                [godot, "--headless", "--fixed-fps", "60", *where, "--script", str(GODOT_PROBE), "--", str(probe_file)],
                capture_output=True, text=True, timeout=300, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            raise ProbeError("godot: the probe took over 300 s")
    readings = [json.loads(l) for l in done.stdout.splitlines() if l.startswith("{")]
    if done.returncode != 0 or len(readings) != segments_steps(probe) + 1:
        said = [l for l in done.stderr.splitlines() if l.strip() and not l.startswith("   at:")]
        raise ProbeError("godot: " + (said[-1].strip() if said else "no output"))
    return readings


def run(engine, project, probe, tools):
    """`tools` maps an engine to its program: {"coldwave": "/path/frost", "godot": None}."""
    if engine == "coldwave":
        return run_coldwave(tools["coldwave"], project, probe)
    if engine == "godot":
        return run_godot(tools.get("godot"), project, probe)
    raise ProbeError("no adapter for engine " + engine)
