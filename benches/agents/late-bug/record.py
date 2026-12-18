"""How the player's run of late-bug was made: a bot plays the fixed game (the reference
solution) for N steps, back and forth over the level, over the gap on the bridge only when a
try says the bridge will carry it (26 steps of running on from where it stands, never below
the floor's top), a few jumps on the way, and prints the run as stretches. The same bot for
every engine; only how a try is made differs: from a snapshot in Coldwave (`game.snapshot`),
by playing the run so far again from the start in an engine with none (Godot).

    FROST=PATH/frost python3 benches/agents/late-bug/record.py 1500
    GODOT=PATH/godot python3 benches/agents/late-bug/record.py 1500 --engine godot
"""
import json
import os
import sys
import tempfile
from pathlib import Path

AG = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(AG / "lib"))
import bench  # noqa: E402
import probe  # noqa: E402

N = int(sys.argv[1]) if len(sys.argv) > 1 and sys.argv[1].isdigit() else 1500
ENGINE = sys.argv[sys.argv.index("--engine") + 1] if "--engine" in sys.argv else "coldwave"
TRY = 26  # steps a try runs on for
LOW = 55.5  # below this the hero is under the floor's top: falling


class Snapshots:
    """Coldwave: the game stepped live, a try made from a snapshot and put back."""

    def __init__(self, proj):
        self.g = probe.Coldwave(os.environ["FROST"], proj)

    def hero(self, inputs):
        r = self.g.read(["hero.x", "hero.y"])
        return r["hero.x"], r["hero.y"]

    def step(self, inputs, inp):
        self.g.hold(inp)
        self.g.step()

    def safe(self, inputs, d):
        snap = self.g.call("game.snapshot", {})["id"]
        held = dict(self.g.held)
        self.g.hold({"move_x": d})
        ok = True
        for _ in range(TRY):
            self.g.step()
            if self.g.read(["hero.y"])["hero.y"] < LOW:
                ok = False
                break
        self.g.call("game.restore", {"id": snap})
        self.g.call("game.forget", {"id": snap})
        self.g.held = held
        return ok

    def close(self):
        self.g.close()


class Replays:
    """An engine with no snapshot: the run so far is played again from the start, with the
    hero running on in its direction for a while after it; that one play answers where the
    hero is now and, at the gap's edge, the try."""

    AHEAD = 60

    def __init__(self, proj):
        self.proj = proj
        self.trace = None  # readings of `self.made` and then AHEAD steps of running on
        self.made = None

    def _play(self, inputs, d):
        segs = [{"steps": 1, "input": i} for i in inputs] + [{"steps": self.AHEAD, "input": {"move_x": d}}]
        self.trace = probe.run(ENGINE, self.proj, {"segments": segs, "read": ["hero.x", "hero.y"]}, bench.tools())
        self.made = (len(inputs), d)

    def _valid(self, inputs, d):
        if self.made is None or self.made[1] != d:
            return False
        at = self.made[0]
        return all(i == {"move_x": d} for i in inputs[at:]) and len(inputs) + TRY + 1 < at + self.AHEAD

    def hero(self, inputs, d=1):
        if not self._valid(inputs, d):
            self._play(inputs, d)
        r = self.trace[len(inputs)]
        return r["hero.x"], r["hero.y"]

    def step(self, inputs, inp):
        pass

    def safe(self, inputs, d):
        if not self._valid(inputs, d):
            self._play(inputs, d)
        return all(r["hero.y"] >= LOW for r in self.trace[len(inputs) + 1:len(inputs) + 1 + TRY])

    def close(self):
        pass


tmp = Path(tempfile.mkdtemp())
proj = bench.assemble(AG / "late-bug", ENGINE, tmp / "g", solution=True)
g = Snapshots(proj) if ENGINE == "coldwave" else Replays(proj)
inputs = []


def hold_step(inp):
    g.step(inputs, inp)
    inputs.append(dict(inp))


d = 1
jumps_at = {1: [300, 780], -1: [860, 380, 200]}
done = set()
lap = 0
while len(inputs) < N:
    x, y = g.hero(inputs, d) if ENGINE != "coldwave" else g.hero(inputs)
    if d == 1 and x >= 900:
        d, lap = -1, lap + 1
        done = set()
    elif d == -1 and x <= 100:
        d, lap = 1, lap + 1
        done = set()
    edge = (d == 1 and 532 <= x < 560) or (d == -1 and 640 < x <= 668)
    if edge:
        if g.safe(inputs, d):
            for _ in range(TRY):
                if len(inputs) < N:
                    hold_step({"move_x": d})
        else:
            hold_step({})
        continue
    j = next((j for j in jumps_at[d] if j not in done and abs(x - j) < 3 and abs(y - 56) < 0.5), None)
    if j is not None and (lap % 2 == 0 or j == 300):
        done.add(j)
        hold_step({"move_x": d, "jump": 1})
        continue
    hold_step({"move_x": d})
g.close()
stretches = []
for i in inputs:
    if stretches and stretches[-1]["input"] == i:
        stretches[-1]["steps"] += 1
    else:
        stretches.append({"steps": 1, "input": i})
print(json.dumps(stretches))
