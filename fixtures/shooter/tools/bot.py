#!/usr/bin/env python3
"""Plays The Last Lamplighter through the protocol (`frost serve`, JSON-RPC on standard
streams) from the title to morning, then saves the session's input as run.toml, the
project's recording, so `frost run --headless` and `frost test` replay the whole game.

  python3 tools/bot.py [--no-save] [--shots]

`--no-save` leaves run.toml alone; `--shots` saves a still of each moment worth a look
into stills/ and prints the steps, for choosing the project's `shots`.

Each step it reads the script's state, puts the pointer on the foe that matters most (led
by how that foe moved last step), holds the button, and walks whichever of nine ways
keeps it furthest from everything that will be near in the next half second.
Standard library only.
"""
import math
import pathlib
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from frost_client import Game, HERE

LEFT, RIGHT, BOTTOM, TOP = 18, 302, 18, 154
WALK = 66 / 60
BOLT = 230 / 60
DASH = 170 / 60
SPEED = {"m": 26 / 60, "w": 42 / 60, "r": 22 / 60}
RADIUS = {"m": 6, "w": 5, "r": 8}
WAYS = [(0, 0)] + [(round(math.cos(a * math.pi / 4)), round(math.sin(a * math.pi / 4))) for a in range(8)]


def items(value):
    """A list from script.state: an empty Lua table arrives as {}."""
    return value if isinstance(value, list) else []


class Bot:
    def __init__(self, game):
        self.game = game
        self.held = {}
        self.before = {}  # where each foe was last step, by entity
        self.way = (0, 0)
        self.paused_once = False
        self.pause_until = None
        self.log = []

    def hold(self, action, value):
        if self.held.get(action) != value:
            self.held[action] = value
            self.game.call("input.set", player=0, action=action, value=value)

    def aim(self, state):
        hero, foes, boss = state["hero"], items(state.get("foes")), state.get("boss")
        best, target = None, None
        for foe in foes:
            far = math.hypot(foe["x"] - hero["x"], foe["y"] - hero["y"])
            urgency = far / (SPEED[foe["kind"]] * (4 if foe["kind"] == "r" else 1))
            if best is None or urgency < best:
                was = self.before.get(foe["e"], (foe["x"], foe["y"]))
                best, target = urgency, (foe["x"], foe["y"], foe["x"] - was[0], foe["y"] - was[1])
        if boss and boss.get("dying", 0) == 0 and (best is None or best > 100):
            was = self.before.get("boss", (boss["x"], boss["y"]))
            target = (boss["x"], boss["y"], boss["x"] - was[0], boss["y"] - was[1])
        self.before = {foe["e"]: (foe["x"], foe["y"]) for foe in foes}
        if boss:
            self.before["boss"] = (boss["x"], boss["y"])
        if target is None:
            return None
        x, y, vx, vy = target
        lead = math.hypot(x - hero["x"], y - hero["y"]) / BOLT
        x, y = x + vx * lead, y + vy * lead
        # The pointer: -1 to 1 across the frame, which shows the 320 by 180 yard. Rounded,
        # so that the recording stays short where the pointer rests.
        ax = max(-1, min(1, round((x / 160 - 1) * 200) / 200))
        ay = max(-1, min(1, round((y / 90 - 1) * 200) / 200))
        return ax, ay

    def walk(self, state):
        hero, foes, boss = state["hero"], items(state.get("foes")), state.get("boss")
        orbs, picks = items(state.get("orbs")), items(state.get("picks"))
        best, best_way = None, (0, 0)
        for way in WAYS:
            long = math.hypot(*way) or 1
            dx, dy = way[0] / long * WALK, way[1] / long * WALK
            cost = 0.0
            for t in (4, 8, 12, 16, 20, 26, 32):
                x = min(max(hero["x"] + dx * t, LEFT), RIGHT)
                y = min(max(hero["y"] + dy * t, BOTTOM), TOP)
                soon = 1.6 if t <= 12 else 1.0
                for foe in foes:
                    fx, fy = foe["x"], foe["y"]
                    if foe["kind"] == "r" and foe["act"] in ("wind", "dash"):
                        run = max(0, t - (foe["left"] if foe["act"] == "wind" else 0))
                        if foe["act"] == "dash":
                            run = min(run, foe["left"])
                        fx, fy = fx + foe["dx"] * run * DASH, fy + foe["dy"] * run * DASH
                        # The whole line it will run is to be kept off, not only where it is.
                        px, py = x - foe["x"], y - foe["y"]
                        along = px * foe["dx"] + py * foe["dy"]
                        if 0 < along < 100:
                            off = abs(px * foe["dy"] - py * foe["dx"])
                            if off < 18:
                                cost += (18 - off) * 30 * soon
                    else:
                        far = math.hypot(x - fx, y - fy) or 1
                        reach = min(far, SPEED[foe["kind"]] * t)
                        fx, fy = fx + (x - fx) / far * reach, fy + (y - fy) / far * reach
                    far = math.hypot(x - fx, y - fy)
                    near = RADIUS[foe["kind"]] + 14
                    if far < near:
                        cost += (near - far) * 60 * soon
                    cost += 900 / (far * far + 60)
                for o in orbs:
                    far = math.hypot(x - (o["x"] + o["vx"] * t), y - (o["y"] + o["vy"] * t))
                    if far < 12:
                        cost += (12 - far) * 70 * soon
                if boss:
                    far = math.hypot(x - boss["x"], y - boss["y"])
                    if far < 62:
                        cost += (62 - far) * 20
                    cost += abs(far - 85) * 0.05
                edge = min(x - LEFT, RIGHT - x, y - BOTTOM, TOP - y)
                if edge < 22:
                    cost += (22 - edge) * 1.6
                cost += math.hypot(x - 160, y - (60 if boss else 90)) * 0.015
            if picks:
                p = min(picks, key=lambda p: math.hypot(p["x"] - hero["x"], p["y"] - hero["y"]))
                gain = 9 if p["kind"] == 1 and hero["hp"] < 5 else 4
                cost += math.hypot(hero["x"] + dx * 20 - p["x"], hero["y"] + dy * 20 - p["y"]) * 0.08 * gain
            if way == self.way:
                cost -= 2.5
            if best is None or cost < best:
                best, best_way = cost, way
        self.way = best_way
        return best_way

    def look(self, step, state, taken):
        """Captures a frame the first time each moment worth seeing comes up."""
        hero, boss = state.get("hero") or {}, state.get("boss") or {}
        foes, mode = items(state.get("foes")), state["mode"]
        wants = {
            "title": mode == "title" and state["wait"] == 50,
            "wave1": mode == "play" and state["wave"] == 1 and len(foes) >= 3,
            "paused": state.get("paused") is True and step % 20 == 10,
            "wave3": mode == "play" and state["wave"] == 3 and len(foes) >= 4,
            "pickup": mode == "play" and len(items(state.get("picks"))) >= 1 and len(foes) >= 3,
            "power": mode == "play" and (hero.get("spread", 0) > 0 or hero.get("rapid", 0) > 0) and len(foes) >= 3 and hero.get("cool", 0) > 0,
            "ram": mode == "play" and any(f["kind"] == "r" and f["act"] == "dash" for f in foes),
            "boss1": boss.get("phase") == 1 and len(items(state.get("orbs"))) >= 20,
            "boss2": boss.get("phase") == 2 and len(items(state.get("orbs"))) >= 12 and boss.get("stun") == 0,
            "boss3": boss.get("phase") == 3 and len(items(state.get("orbs"))) >= 28,
            "breaking": boss.get("dying", 0) == 40,
            "win": mode == "win" and state["wait"] == 110,
            "over": mode == "over" and state["wait"] == 110,
        }
        for name, now in wants.items():
            if now and name not in taken:
                taken[name] = step
                (HERE / "stills").mkdir(exist_ok=True)
                self.game.shot(HERE / "stills" / f"{name}.png")

    def run(self, limit=30000, shots=None):
        game = self.game
        step, last, checksum = 0, None, None
        while step < limit:
            state = game.state() if step else {"mode": "boot", "wait": 0}
            mode = state["mode"]
            mark = (mode, state.get("place"), state.get("wave"), (state.get("boss") or {}).get("phase"))
            if mark != last:
                last = mark
                hp = (state.get("hero") or {}).get("hp")
                self.log.append((step, *mark, state.get("score"), hp))
                print(f"step {step}: {mode} {state.get('place')} wave {state.get('wave')} phase {mark[3]} score {state.get('score')} hp {hp}", flush=True)
            if mode in ("win", "over") and state["wait"] > 150:
                break
            if mode == "title":
                self.hold("start", 1 if state["wait"] > 80 and step % 20 < 2 else 0)
            elif mode == "play":
                self.hold("start", 0)
                # Once, in the second wave, the game is paused for a second and taken up again.
                if not self.paused_once and state["wave"] == 2 and len(items(state.get("foes"))) >= 3:
                    self.paused_once, self.pause_until = True, step + 62
                    self.hold("pause", 1)
                elif self.pause_until is not None and step >= self.pause_until:
                    self.hold("pause", 1)
                    self.pause_until = None
                else:
                    self.hold("pause", 0)
                if state.get("hero") and not state.get("paused"):
                    aim = self.aim(state)
                    if aim:
                        self.hold("aim_x", aim[0])
                        self.hold("aim_y", aim[1])
                    self.hold("fire", 1 if aim else 0)
                    way = self.walk(state)
                    self.hold("move_x", way[0])
                    self.hold("move_y", way[1])
            else:
                for action in ("fire", "move_x", "move_y", "start", "pause"):
                    self.hold(action, 0)
            result = game.call("game.step", steps=1)
            step, checksum = result["step"], result["checksum"]
            if shots is not None and step > 1:
                self.look(step, state, shots)
        return step, checksum, last[0]


def main():
    started = time.time()
    game = Game()
    bot = Bot(game)
    shots = {} if "--shots" in sys.argv else None
    step, checksum, mode = bot.run(shots=shots)
    if shots:
        print("stills at steps:", shots)
    history = game.call("input.history")
    state = game.state()
    print(f"ended in {mode} at step {step}, checksum {checksum}, score {state['score']}, hp {(state.get('hero') or {}).get('hp')}, seed {history['seed']}")
    print(f"bot took {time.time() - started:.1f} s")
    game.close()
    if mode == "win" and "--no-save" not in sys.argv:
        (HERE / "run.toml").write_text("# A whole game from the title to morning, played by tools/bot.py over the protocol and\n# saved from input.history. game.toml names this file as its recording.\n" + history["recording"].rstrip() + "\n")
        print("recording saved as run.toml")
    return 0 if mode == "win" else 1


if __name__ == "__main__":
    sys.exit(main())
