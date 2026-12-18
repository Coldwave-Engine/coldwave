#!/usr/bin/env python3
"""Plays Embers through the protocol (`frost serve`, JSON-RPC on standard streams) from the
title to the last ember, then saves the session's input as run.toml, the project's
recording, so `frost run --headless` and `frost test` replay the whole game.

  FROST=path/to/frost python3 tools/bot.py [--no-save]

Each step it reads where the hero, the wardens and the embers are, picks the ember that
is nearest by the way it must walk (the one on the raised floor by its ramp), and of
sixteen headings walks the one that gets there soonest while keeping out of the wardens'
reach over the next second; it turns towards it and walks when it faces it.
Standard library only.
"""
import json
import math
import os
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
FROST = os.environ.get("FROST", "frost")
WALK, TURN = 5.0, 160.0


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

    def where(self, kind):
        found = self.call("world.query", **{"with": [kind, "Transform"], "fields": ["Transform.x", "Transform.y", "Transform.z"]})
        return [(e["name"], e["components"]["Transform"]["x"], e["components"]["Transform"]["y"], e["components"]["Transform"]["z"]) for e in found["entities"]]

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=10)


def raised(ember):
    """Whether an ember is the one on the raised floor (not one on a rise of the ground)."""
    name, x, y, z = ember
    return y > 2 and abs(z + 6) < 1


def safer_side(wardens):
    """The ramp whose foot is further from the nearer warden."""
    def room(side):
        return min(math.hypot(side * 9.3 - wx, -6 - wz) for n, wx, wy, wz in wardens)
    return 1 if room(1) >= room(-1) else -1


def route(hx, hy, hz, ember, side):
    """Where to walk next for an ember: the one on the raised floor is reached by a ramp."""
    name, x, y, z = ember
    if not raised(ember) or (hy > 1.2 and abs(hz + 6) < 2.5):
        return x, z
    if abs(hz + 6) < 1.3 and 2.5 < abs(hx) < 9.6 and hx * side > 0:
        return side * 1.5, -6
    return side * 9.3, -6


def cost_of(ember, hx, hz):
    name, x, y, z = ember
    if raised(ember):
        side = 1 if hx >= 0 else -1
        # Early, while the wardens are far off, it is worth the climb first.
        return math.hypot(hx - side * 9.3, hz + 6) + 9.3 - 30
    return math.hypot(hx - x, hz - z)


def main():
    save = "--no-save" not in sys.argv
    game = Game()
    held = {}

    def hold(action, value):
        if held.get(action) != value:
            held[action] = value
            game.call("input.set", player=0, action=action, value=value)

    step, won_at, jumped, side, was, lives = 0, None, False, None, None, 3
    still, bold = None, -1
    while step < 6000:
        state = game.call("script.state", name="main.luau")["states"]["main.luau"]
        mode = state["mode"]
        if mode == "title":
            hold("start", 1 if 40 <= step < 43 else 0)
        elif mode == "play":
            hold("start", 0)
            hero = game.where("Mover")
            wardens = [w for w in game.where("Warden")]
            names = {w[0] for w in wardens}
            hx, hy, hz = next((x, y, z) for n, x, y, z in hero if n == "hero")
            embers = game.where("Ember")
            last = (hx, hy, hz, None, [(round(w[1], 1), round(w[3], 1)) for w in wardens])
            target = min(embers, key=lambda e: cost_of(e, hx, hz))
            # The ramp is chosen once a try: again only after being caught.
            if state["lives"] != lives:
                if os.environ.get("BOT_SAY"):
                    print("caught near", [round(n, 1) for n in seen[:3]], "target", seen[3], "wardens", seen[4], "step", step, flush=True)
                side, lives = None, state["lives"]
            if raised(target) and side is None:
                side = safer_side(wardens)
            gx, gz = route(hx, hy, hz, target, side)
            seen = (hx, hy, hz, target[0], last[4])
            speed = 2.2 + 0.25 * state["gathered"]
            # Stood still two seconds (cornered between the goal and a warden): go for the
            # goal for a second, wardens or not.
            if step % 60 == 0:
                if still is not None and math.hypot(hx - still[0], hz - still[1]) < 0.3:
                    bold = step + 60
                still = (hx, hz)
            fear = 0 if step < bold else 6
            # Up on the raised floor no warden reaches it but by a ramp: straight for it.
            up = raised(target) and hy > 1.2 and abs(hz + 6) < 2.5
            if up:
                fear, was = 0, None
            yaw = state["yaw"]
            # Each choice: a heading walked forwards once the hero faces it, or the way it
            # faces now walked backwards at once. Scored by the distance left to the goal
            # after a second and by how near the wardens could come on the way.
            best, choice = None, None
            for k in range(17):
                back = k == 16
                a = math.radians(yaw + 180) if back else k * math.pi / 8
                diff = 0 if back else (math.degrees(a) - yaw + 540) % 360 - 180
                wait = max(0.0, abs(diff) - 50) / TURN
                fx, fz = math.sin(a), math.cos(a)
                cost, px, pz = 0.0, hx, hz
                nearest = math.hypot(px - gx, pz - gz)
                for t in (0.25, 0.5, 0.75, 1.0):
                    moving = max(0.0, min(0.25, t - wait))
                    # The nearest it comes to the goal on the way, in tenths of the stretch.
                    for tenth in range(1, 11):
                        nearest = min(nearest, math.hypot(px + fx * WALK * moving * tenth / 10 - gx, pz + fz * WALK * moving * tenth / 10 - gz))
                    px, pz = px + fx * WALK * moving, pz + fz * WALK * moving
                    # The walls stop it: a way into one goes nowhere, and a corner is a trap.
                    px, pz = max(-11.6, min(11.6, px)), max(-11.6, min(11.6, pz))
                    for n, wx, wy, wz in wardens:
                        far = math.hypot(px - wx, pz - wz) - speed * t
                        if far < 3:
                            cost += (3 - far) * fear
                    edge = 11.6 - max(abs(px), abs(pz))
                    if edge < 1.5:
                        cost += (1.5 - edge) * fear / 3
                cost += nearest + 0.25 * math.hypot(px - gx, pz - gz)
                # Hold to a choice a little, so that it does not flicker between two.
                if not up and was is not None and (back, round(math.degrees(a))) != was:
                    cost += 2.0
                if best is None or cost < best:
                    best, choice, chose = cost, (back, diff), (back, round(math.degrees(a)))
            back, diff = choice
            was = chose
            if up:
                # Straight at the goal: the heading to it, not the nearest of sixteen.
                back = False
                diff = (math.degrees(math.atan2(gx - hx, gz - hz)) - yaw + 540) % 360 - 180
            # Turning right is a positive `turn` and lowers the yaw.
            turn = 0 if back else max(-1, min(1, round(-diff / (TURN / 60) / 2) / 2))
            hold("turn", turn)
            hold("walk", -1 if back else (1 if abs(diff) < 50 else 0))
            # One hop, for the sound and the record of it.
            want_jump = not jumped and state["time"] > 1.5
            hold("jump", 1 if want_jump else 0)
            jumped = jumped or want_jump
        else:
            for action in ("turn", "walk", "jump"):
                hold(action, 0)
            if won_at is None:
                won_at = step
                print(f"{mode} at step {step}: {state}", flush=True)
            if step >= won_at + 120:
                break
        result = game.call("game.step", steps=1)
        step = result["step"]
        if step % 300 == 0:
            print(f"step {step}: {mode} gathered {state['gathered']} lives {state['lives']}", flush=True)
            if os.environ.get("BOT_SAY") and mode == "play":
                print("   hero", round(hx, 2), round(hy, 2), round(hz, 2), "goal", gx, gz, "target", target, "held", held, "yaw", round(state["yaw"]), "wardens", [(round(w[1],1),round(w[2],1),round(w[3],1)) for w in wardens], flush=True)
    history = game.call("input.history")
    print(f"ended at step {step}, checksum {result['checksum']}")
    if save:
        (HERE / "run.toml").write_text("# A whole game from the title to the last ember, played by tools/bot.py over the protocol\n# and saved from input.history. game.toml names this file as its recording.\n" + history["recording"].rstrip() + "\n")
    game.close()


main()
