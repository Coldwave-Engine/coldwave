#!/usr/bin/env python3
"""Plays Keepfall through the protocol (`frost serve`, JSON-RPC on standard streams): the title,
the first castle until it is taken, the second until its stones run out, and the end card. Then it
saves the session's input as run.toml, the project's recording, which `frost test` replays.

  FROST=path/to/frost python3 tools/bot.py [--no-save] [--seed N]

Whenever it may loose a stone it picks a part of the castle still standing, and of that part one
of the highest pieces, works out where that piece is on the frame from the camera, points there and
throws: about what a person does. Standard library only.
"""
import json
import math
import os
import pathlib
import random
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
FROST = os.environ.get("FROST", "frost")
ASPECT = 1280 / 720


class Game:
    def __init__(self, project=HERE / "game.toml"):
        self.proc = subprocess.Popen([str(FROST), "serve", str(project)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.next = 0

    def call(self, method, **params):
        self.next += 1
        self.proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}) + "\n")
        self.proc.stdin.flush()
        reply = json.loads(self.proc.stdout.readline())
        if "error" in reply:
            raise RuntimeError(f"{method}: {reply['error']}")
        return reply["result"]

    def query(self, kinds, fields):
        return self.call("world.query", **{"with": kinds, "fields": fields})["entities"]

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=10)


def rotate(q, v):
    """The vector v turned by the unit quaternion q = (x, y, z, w)."""
    qx, qy, qz, qw = q
    x, y, z = v
    tx, ty, tz = 2 * (qy * z - qz * y), 2 * (qz * x - qx * z), 2 * (qx * y - qy * x)
    return (x + qw * tx + (qy * tz - qz * ty), y + qw * ty + (qz * tx - qx * tz), z + qw * tz + (qx * ty - qy * tx))


def on_screen(camera, point):
    """Where a world point is on the frame, -1 to 1 each way with y up, or None behind."""
    cx, cy, cz, q, fov = camera
    x, y, z = rotate((-q[0], -q[1], -q[2], q[3]), (point[0] - cx, point[1] - cy, point[2] - cz))
    if z > -0.5:
        return None
    t = math.tan(math.radians(fov / 2))
    return (x / -z) / (t * ASPECT), (y / -z) / t


def main():
    save = "--no-save" not in sys.argv
    seed = int(sys.argv[sys.argv.index("--seed") + 1]) if "--seed" in sys.argv else 5
    pick = random.Random(seed)
    game = Game()
    held = {}

    def hold(action, value):
        if held.get(action) != value:
            held[action] = value
            game.call("input.set", player=0, action=action, value=value)

    step, last_throw, card_at, castles, result = 0, -999, None, 0, None
    hold("aim_x", 0.0)
    hold("aim_y", 0.2)
    while step < 9000:
        state = game.call("script.state", name="main.luau")["states"]["main.luau"]
        mode = state["mode"]
        chunk = 4
        if mode == "title":
            # Look at the title a moment, then press start for two steps.
            hold("start", 1 if step >= 150 else 0)
            chunk = 2 if step >= 150 else min(8, 150 - step)
        elif mode == "play":
            card_at = None
            hold("start", 0)
            if held.get("throw") == 1:
                hold("throw", 0)
            elif state["stones"] > 0 and state["reload"] <= 0 and state["mode_t"] > 2.4 and step - last_throw >= 75:
                cam = game.query(["Camera", "Transform"], ["Transform.x", "Transform.y", "Transform.z", "Transform.qx", "Transform.qy", "Transform.qz", "Transform.qw", "Camera.fov"])[0]["components"]
                t = cam["Transform"]
                camera = (t["x"], t["y"], t["z"], (t["qx"], t["qy"], t["qz"], t["qw"]), cam["Camera"]["fov"])
                aims = []
                for b in game.query(["Piece", "Transform"], ["Transform.x", "Transform.y", "Transform.z", "Piece.down"]):
                    c = b["components"]
                    if c["Piece"]["down"] == 0:
                        p = (c["Transform"]["x"], c["Transform"]["y"], c["Transform"]["z"])
                        s = on_screen(camera, p)
                        if s and abs(s[0]) < 0.85 and -0.7 < s[1] < 0.75:
                            aims.append((p, s))
                if aims:
                    # A part of the castle chosen at random, and of it one of the highest pieces.
                    centre = pick.choice(aims)[0]
                    near = [a for a in aims if math.hypot(a[0][0] - centre[0], a[0][2] - centre[2]) < 5]
                    near.sort(key=lambda a: -a[0][1])
                    p, s = near[min(len(near) - 1, pick.randrange(0, 3))]
                    hold("aim_x", round(s[0], 4))
                    hold("aim_y", round(s[1], 4) - 0.02)
                    # Point for a moment first, as a hand does, then throw.
                    game.call("game.step", steps=6)
                    hold("throw", 1)
                    last_throw = step
                chunk = 2
        else:
            hold("throw", 0)
            if card_at is None and state.get("carded"):
                card_at = step
                castles += 1
                print(f"card at step {step}: {mode}, castle {state['level']}, score {state['score']}, felled {state['felled']} of {state['total']}, made {state['made']}, peak moving {state['peak']}", flush=True)
            if card_at is not None:
                if mode == "taken" and castles < 2:
                    hold("start", 1 if step >= card_at + 90 else 0)
                    chunk = 2 if step >= card_at + 90 else min(4, card_at + 90 - step)
                elif step >= card_at + 240:
                    break
        result = game.call("game.step", steps=chunk)
        step = result["step"]
    history = game.call("input.history")
    print(f"stopped at step {step}, checksum {result['checksum']}")
    if save:
        (HERE / "run.toml").write_text("# A whole game, from the title through two castles to the end card, played by tools/bot.py\n# over the protocol and saved from input.history. game.toml names this file as its recording.\n" + history["recording"].rstrip() + "\n")
    game.close()


main()
