#!/usr/bin/env python3
"""Plays Flint through the protocol (`frost serve`, JSON-RPC on standard streams) from the
title through a whole round to the end screen, then saves the session's input as run.toml,
the project's recording, so `frost run --headless` and `frost test` replay the whole game.

  FROST=path/to/frost python3 tools/bot.py [--no-save]

It plays as a person with a mouse would: the game asks to hold the pointer and the bot
grants it (`input.capture`), so the recording says the pointer was held. Each step it reads
where the player and the standing targets are, picks the one nearest its aim that it can
see (a line from the eye to the plate's middle that meets none of the yard's boxes, read
from yard.toml), turns towards it by mouse motion (a few degrees a step, as a hand moves),
and fires when the aim is on it and it stands still. It walks a route for each wave: the
first from the start, the second from the middle of the yard (with a jump on the way), the
third from the walkway, up the ramp. Standard library only (Python 3.11 or later).
"""
import json
import math
import os
import pathlib
import subprocess
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent.parent
FROST = os.environ.get("FROST", "frost")
PROJECT = tomllib.loads((HERE / "game.toml").read_text())
TUNING = {name: (entry["value"] if isinstance(entry, dict) else entry) for name, entry in PROJECT["tuning"].items()}
SENSITIVITY, RECOVER, DT = TUNING["sensitivity"], TUNING["recover"], 1 / 60
EYE = 0.7

# How the bot gets to each wave (x, z), walked in order: a jump on the way to the second,
# the ramp to the walkway for the third. Then the places it stands to shoot, the next one
# whenever it sees no target from where it is.
ROUTES = {1: [], 2: [(0.5, 5.0)], 3: [(6.0, 1.0), (11.0, 1.0), (13.5, 1.5), (13.5, -9.7)]}
STANDS = {1: [(0.0, 8.0), (-3.0, 3.0)], 2: [(1.0, 2.0), (-1.0, -3.0)], 3: [(6.0, -9.7), (-3.0, -9.7)]}


def boxes():
    """The yard's solid boxes as (min, max) corners: every unturned box with a collider."""
    scene = tomllib.loads((HERE / "yard.toml").read_text())
    found = []
    for name, thing in scene.items():
        place, mesh = thing.get("Transform"), thing.get("Mesh", {})
        if place is None or "Collider" not in thing or mesh.get("file") != "box" or "turn" in place:
            continue
        middle = [place.get(k, 0.0) for k in ("x", "y", "z")]
        half = [place.get(k, 1.0) / 2 for k in ("sx", "sy", "sz")]
        found.append(([middle[i] - half[i] for i in range(3)], [middle[i] + half[i] for i in range(3)]))
    return found


BOXES = boxes()


def clear(a, b):
    """Whether the line from a to b meets none of the boxes (the slab test)."""
    for lo, hi in BOXES:
        t0, t1 = 0.0, 1.0
        for i in range(3):
            d = b[i] - a[i]
            if abs(d) < 1e-9:
                if a[i] < lo[i] or a[i] > hi[i]:
                    break
                continue
            u, v = (lo[i] - a[i]) / d, (hi[i] - a[i]) / d
            t0, t1 = max(t0, min(u, v)), min(t1, max(u, v))
            if t0 > t1:
                break
        else:
            if t0 < 0.999:
                return False
    return True


def wrap(angle):
    return (angle + 180) % 360 - 180


class Game:
    def __init__(self, project=HERE / "game.toml"):
        self.proc = subprocess.Popen([str(FROST), "serve", str(project)], stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, text=True, bufsize=1)
        self.next = 0

    def call(self, method, **params):
        self.next += 1
        self.proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.next, "method": method, "params": params}) + "\n")
        self.proc.stdin.flush()
        reply = json.loads(self.proc.stdout.readline())
        if "error" in reply:
            raise RuntimeError(f"{method}: {reply['error']}")
        return reply["result"]

    def things(self, kind, fields):
        found = self.call("world.query", **{"with": [kind, "Transform"], "fields": fields})
        return found["entities"]

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=10)


def main():
    save = "--no-save" not in sys.argv
    game = Game()
    held = {}

    def hold(action, value):
        if held.get(action) != value:
            held[action] = value
            game.call("input.set", player=0, action=action, value=value)

    step, ended_at, leg, wave_seen, jumped, reloaded, granted = 0, None, 0, 0, False, False, False
    settle = blind = 0
    while step < 9000:
        state = game.call("script.state", name="main.luau")["states"]["main.luau"]
        mode = state["mode"]
        look_x = look_y = 0.0
        walk_x = walk_z = 0.0
        fire = jump = reload = 0
        if mode == "title":
            hold("start", 1 if 45 <= step < 47 else 0)
        elif mode == "play":
            hold("start", 0)
            if not granted:
                game.call("input.capture", player=0, granted=True)
                granted = True
            wave = state["wave"]
            if wave != wave_seen:
                wave_seen, leg = wave, 0
            me = game.things("Mover", ["Transform.x", "Transform.y", "Transform.z", "Mover.vx", "Mover.vz", "Mover.grounded"])[0]["components"]
            px, py, pz = me["Transform"]["x"], me["Transform"]["y"], me["Transform"]["z"]
            speed = math.hypot(me["Mover"]["vx"], me["Mover"]["vz"])
            eye = (px, py + EYE, pz)
            view = state["view"]
            yaw, pitch, kick = view["yaw"], view["pitch"], view["kick"]

            # Walk the wave's route, then to where it stands.
            route = ROUTES[wave] + STANDS[wave]
            standing_at = leg >= len(ROUTES[wave])
            if standing_at:
                leg = len(ROUTES[wave]) + (leg - len(ROUTES[wave])) % len(STANDS[wave])
            gx, gz = route[leg]
            far = math.hypot(gx - px, gz - pz)
            if far < 0.5 and not standing_at:
                leg += 1
            elif far > 0.25:
                dx, dz = (gx - px) / far, (gz - pz) / far
                y = math.radians(yaw)
                fx, fz = -math.sin(y), -math.cos(y)
                walk_z = dx * fx + dz * fz
                walk_x = dx * -fz + dz * fx
                ease = min(1.0, far / 1.2)
                walk_x, walk_z = walk_x * ease, walk_z * ease
            walking = far > 0.25 or not standing_at
            if wave == 2 and leg == 1 and not jumped and me["Mover"]["grounded"]:
                jump, jumped = 1, True

            # The target to aim at: of those standing and seen, the nearest the aim.
            targets = game.things("Target", ["Transform.x", "Transform.y", "Transform.z", "Target.up", "Target.hit", "Target.wave"])
            best = None
            for t in targets:
                c = t["components"]
                if c["Target"]["wave"] != wave or c["Target"]["hit"] or c["Target"]["up"] < 0.98:
                    continue
                plate = (c["Transform"]["x"], c["Transform"]["y"] + 1.45, c["Transform"]["z"])
                if not clear(eye, plate):
                    continue
                dx, dy, dz = plate[0] - eye[0], plate[1] - eye[1], plate[2] - eye[2]
                want_yaw = math.degrees(math.atan2(-dx, -dz))
                want_pitch = math.degrees(math.atan2(dy, math.hypot(dx, dz)))
                off = abs(wrap(want_yaw - yaw)) + abs(want_pitch - (pitch + kick))
                if best is None or off < best[0]:
                    best = (off, want_yaw, want_pitch)
            if best is None and not walking and state["between"] == 0:
                blind += 1
                if blind > 30:
                    leg, blind = leg + 1, 0
            else:
                blind = 0
            if best is None and walking:
                # Nothing to shoot: look the way it walks, a little down.
                want_yaw = math.degrees(math.atan2(-(gx - px), -(gz - pz))) if far > 0.3 else yaw
                best = (0, want_yaw, -4.0 + kick)
            if best is not None:
                _, want_yaw, want_pitch = best
                # The kick settles by a share this step after the turn: aim for where it ends.
                settled = kick * (1 - min(1, RECOVER * DT))
                turn_yaw, turn_pitch = wrap(want_yaw - yaw), want_pitch - settled - pitch
                # A hand: quick when far off, fine when near, and never more than 3 degrees a step.
                turn_yaw = max(-3.0, min(3.0, turn_yaw * 0.14 if abs(turn_yaw) > 0.4 else turn_yaw))
                turn_pitch = max(-3.0, min(3.0, turn_pitch * 0.14 if abs(turn_pitch) > 0.4 else turn_pitch))
                look_x, look_y = -turn_yaw / SENSITIVITY, turn_pitch / SENSITIVITY
                on = abs(wrap(want_yaw - yaw - turn_yaw)) < 0.2 and abs(want_pitch - settled - pitch - turn_pitch) < 0.2
                ready = state["cool"] == 0 and state["reloading"] == 0 and state["rounds"] > 0
                if best[0] != 0 and on and ready and speed < 0.4 and step >= settle:
                    fire = 1
                    settle = step + 30
            # One reload by hand, between waves, with rounds still in it.
            if not reloaded and state["between"] > 0 and state["rounds"] < TUNING["magazine"]:
                reload, reloaded = 1, True
        else:
            if ended_at is None:
                ended_at = step
                print(f"{mode} at step {step}: score {state['score']}, {state['hits']} of {state['shots']}", flush=True)
            if step >= ended_at + 150:
                break
        hold("look_x", round(look_x, 3))
        hold("look_y", round(look_y, 3))
        hold("walk_x", round(walk_x, 2))
        hold("walk_z", round(walk_z, 2))
        hold("fire", fire)
        hold("jump", jump)
        hold("reload", reload)
        if os.environ.get("BOT_SAY") and mode == "play" and step % 60 == 0:
            print("  at", round(px, 2), round(py, 2), round(pz, 2), "leg", leg, "goal", gx, gz, "best", best, "walk", round(walk_x, 2), round(walk_z, 2), flush=True)
        result = game.call("game.step", steps=1)
        step = result["step"]
        if step % 600 == 0:
            print(f"step {step}: {mode} wave {state['wave']} score {state['score']} clock {state['clock']:.1f}", flush=True)
    history = game.call("input.history")
    print(f"ended at step {step}, checksum {result['checksum']}")
    if save:
        (HERE / "run.toml").write_text("# A whole round from the title to the end, played by tools/bot.py over the protocol\n# and saved from input.history. game.toml names this file as its recording.\n" + history["recording"].rstrip() + "\n")
    game.close()


main()
