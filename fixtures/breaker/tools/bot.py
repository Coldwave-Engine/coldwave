#!/usr/bin/env python3
"""Plays Breaker through the protocol (`frost serve`, JSON-RPC on standard streams) from the
title to the last brick of level 3, then saves the session's input as run.toml, the
project's recording, so `frost run --headless` and `frost test` replay the whole game.

  python3 tools/bot.py [--no-save] [--shots]

`--no-save` leaves run.toml alone; `--shots` saves a still of each moment worth a look
into stills/ and prints the steps, for choosing the project's `shots`.

It reads the script's state (balls, paddle, capsules) and the brick Tilemap each step,
works out where the next ball comes down with a copy of the game's own bounce rules, and
chooses which eighth of the paddle to meet it with by trying all eight. Standard library only.
"""
import math
import pathlib
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from frost_client import Game, HERE

LEFT, RIGHT, TOP, PADDLE_TOP, BALL = 8, 216, 172, 15, 3
REACH = BALL - 0.1
AIM = [(-0.882948, 0.469472), (-0.719340, 0.694658), (-0.5, 0.866025), (-0.241922, 0.970296),
       (0.241922, 0.970296), (0.5, 0.866025), (0.719340, 0.694658), (0.882948, 0.469472)]
PADDLE_STEP = 210 / 60
FALL_STEP = 44 / 60


class Grid:
    """The bricks, as the script sees them: rows from the bottom, a tile 16 wide and 8 high."""

    def __init__(self, text):
        lines = text.split("\n")
        if lines and lines[-1] == "":
            lines.pop()
        if lines and lines[0] == "":
            lines.pop(0)
        self.rows = [list(line) for line in reversed(lines)]

    def copy(self):
        other = Grid.__new__(Grid)
        other.rows = [row[:] for row in self.rows]
        return other

    def char(self, x, y):
        column, row = math.floor((x - 8) / 16), math.floor((y - 68) / 8)
        if 0 <= row < len(self.rows) and 0 <= column < len(self.rows[row]):
            return self.rows[row][column]
        return ""

    def solid(self, x, y):
        return self.char(x, y) not in (".", "")

    def strike(self, x, y):
        """What the script's strike does to the bricks. Returns how many broke."""
        column, row = math.floor((x - 8) / 16), math.floor((y - 68) / 8)
        kind = self.rows[row][column]
        if kind == "x":
            return 0
        if kind == "s":
            self.rows[row][column] = "c"
            return 0.4
        broke, queue = 0, [(column, row)]
        while queue:
            c, r = queue.pop(0)
            if not (0 <= r < len(self.rows) and 0 <= c < len(self.rows[r])):
                continue
            kind = self.rows[r][c]
            if kind in "rgwsce":
                self.rows[r][c] = "."
                broke += 1
                if kind == "e":
                    queue += [(c + dc, r + dr) for dr in (-1, 0, 1) for dc in (-1, 0, 1) if dr or dc]
        return broke


def fly(grid, ball, far):
    """One half step of a ball, as main.luau's fly, without the paddle. Returns bricks broken."""
    x, y, dx, dy = ball
    broke = 0
    nx = x + dx * far
    if nx < LEFT + BALL:
        nx, dx = 2 * (LEFT + BALL) - nx, -dx
    elif nx > RIGHT - BALL:
        nx, dx = 2 * (RIGHT - BALL) - nx, -dx
    else:
        edge = nx + (BALL if dx > 0 else -BALL)
        low, high = grid.solid(edge, y - REACH), grid.solid(edge, y + REACH)
        if low or high:
            if low:
                broke += grid.strike(edge, y - REACH)
            if high and (not low or math.floor((y - REACH - 68) / 8) != math.floor((y + REACH - 68) / 8)) and grid.solid(edge, y + REACH):
                broke += grid.strike(edge, y + REACH)
            nx, dx = x, -dx
    x = nx
    ny = y + dy * far
    if ny > TOP - BALL:
        ny, dy = 2 * (TOP - BALL) - ny, -dy
    else:
        edge = ny + (BALL if dy > 0 else -BALL)
        left, right = grid.solid(x - REACH, edge), grid.solid(x + REACH, edge)
        if left or right:
            if left:
                broke += grid.strike(x - REACH, edge)
            if right and (not left or math.floor((x - REACH - 8) / 16) != math.floor((x + REACH - 8) / 16)) and grid.solid(x + REACH, edge):
                broke += grid.strike(x + REACH, edge)
            ny, dy = y, -dy
    ball[0], ball[1], ball[2], ball[3] = x, ny, dx, dy
    return broke


def descend(grid, ball, speed, limit=900):
    """Flies a ball until it comes down to the paddle's top. Returns (steps, x, broke, first)
    where `first` is the step of the first brick broken, or None if the limit ran out."""
    grid, ball, far = grid.copy(), list(ball), speed / 60 / 2
    broke, first = 0, None
    for step in range(1, limit + 1):
        for _ in range(2):
            got = fly(grid, ball, far)
            if got and first is None:
                first = step
            broke += got
            if ball[3] < 0 and ball[1] - BALL <= PADDLE_TOP:
                return step, ball[0], broke, first
    return None


class Bot:
    def __init__(self, game):
        self.game = game
        self.held = {"move": 0, "launch": 0}
        self.plan = None  # (key, paddle x to be at)
        self.log = []
        self.spins = 0

    def hold(self, action, value):
        if self.held[action] != value:
            self.held[action] = value
            self.game.call("input.set", player=0, action=action, value=value)

    def choose(self, state, grid, x, speed):
        """The paddle position that sends a ball landing at x where it breaks the most."""
        reach = state["pw"] / 2 + BALL
        low, high = LEFT + state["pw"] / 2, RIGHT - state["pw"] / 2
        best, best_px = None, min(max(x, low), high)
        for zone in range(8):
            off = (zone + 0.5) / 4 - 1
            px = x - off * reach
            if px < low - 1.5 or px > high + 1.5:
                continue
            px = min(max(px, low), high)
            flown = descend(grid, [x, PADDLE_TOP + BALL, AIM[zone][0], AIM[zone][1]], speed, 700)
            if flown is None:
                value = -5
            else:
                steps, _, broke, first = flown
                value = broke * 10 - (first or 400) / 40 - steps / 200
                if broke == 0:
                    value = -1 - ((zone + self.spins) % 8) / 10  # nothing in reach: try another line each time
            if best is None or value > best:
                best, best_px = value, px
        return best_px

    def play(self, state):
        game = self.game
        rows = game.call("world.get", entity="bricks", component="Tilemap")["components"]["Tilemap"]["rows"]
        grid = Grid(rows)
        speed = state.get("speed", state["base_speed"])
        px = state["px"]
        # Which ball comes down first, and where.
        soonest = None
        for at, ball in enumerate(state["balls"]):
            if ball["y"] < PADDLE_TOP - 1:
                continue  # already past the paddle
            flown = descend(grid, [ball["x"], ball["y"], ball["dx"], ball["dy"]], speed, 400)
            if flown and (soonest is None or flown[0] < soonest[0]):
                soonest = (flown[0], flown[1], at)
        target = px
        if soonest:
            steps, x, at = soonest
            key = (state["hits"], at, len(state["balls"]), round(x / 2), state["left"])
            if self.plan is None or self.plan[0] != key:
                if steps < 70 or self.plan is None:
                    self.spins += 1
                    self.plan = (key, self.choose(state, grid, x, speed))
                else:
                    self.plan = (None, min(max(x, LEFT + state["pw"] / 2), RIGHT - state["pw"] / 2))
            target = self.plan[1]
            # A capsule on the way down is worth a detour when there is time to come back.
            for pill in state["pills"]:
                fall = (pill["y"] - PADDLE_TOP) / FALL_STEP
                if fall < 0:
                    continue
                there = max(0, abs(pill["x"] - px) - state["pw"] / 2 + 2) / PADDLE_STEP
                back = abs(pill["x"] - target) / PADDLE_STEP
                if there <= fall + 3 and fall + back + 6 < steps:
                    target = pill["x"]
                    break
        delta = target - px
        self.hold("move", 0 if abs(delta) < PADDLE_STEP / 2 else (1 if delta > 0 else -1))

    def look(self, step, state, taken):
        """Captures a frame the first time each moment worth seeing comes up."""
        wants = {
            "title": state["mode"] == "title" and state["wait"] == 70,
            "play": state["mode"] == "play" and state.get("left") == 40,
            "multiball": len(state.get("balls", [])) >= 3 and len(state.get("pills", [])) >= 1,
            "showcase": len(state.get("balls", [])) >= 3 and len(state.get("pills", [])) >= 1 and all(24 < b["y"] < 150 for b in state["balls"]) and all(30 < q["y"] < 150 for q in state["pills"]),
            "manyballs": len(state.get("balls", [])) >= 5,
            "boom": state.get("shake", 0) >= 12 and state["mode"] == "play",
            "combo": state.get("combo", 0) >= 9,
            "clear": state["mode"] == "clear" and state["wait"] == 70,
            "level2": state["mode"] == "play" and state.get("level") == 2 and state.get("left") == 45,
            "level3": state["mode"] == "play" and state.get("level") == 3 and state.get("left") == 45,
            "win": state["mode"] == "win" and state["wait"] == 100,
        }
        for name, now in wants.items():
            if now and name not in taken:
                taken[name] = step
                (HERE / "stills").mkdir(exist_ok=True)
                self.game.shot(HERE / "stills" / f"{name}.png")

    def run(self, limit=40000, shots=None):
        game = self.game
        step, last_mode, checksum = 0, None, None
        while step < limit:
            state = game.state() if step else {"mode": "boot", "wait": 0}
            mode = state["mode"]
            if mode != last_mode:
                self.log.append((step, mode, state.get("level"), state.get("score"), state.get("lives")))
                print(f"step {step}: {mode} level {state.get('level')} score {state.get('score')} lives {state.get('lives')}", flush=True)
                last_mode = mode
            if mode == "win" and state["wait"] > 150:
                break
            if mode == "over" and state["wait"] > 150:
                break
            if mode in ("title", "clear"):
                self.hold("move", 0)
                self.hold("launch", 1 if state["wait"] > 90 and step % 20 < 3 else 0)
            elif mode == "serve":
                self.hold("move", 0)
                self.hold("launch", 1 if state["wait"] > 30 and step % 20 < 3 else 0)
                self.plan = None
            elif mode == "play":
                self.hold("launch", 0)
                self.play(state)
            else:
                self.hold("move", 0)
                self.hold("launch", 0)
            result = game.call("game.step", steps=1)
            step, checksum = result["step"], result["checksum"]
            if shots is not None and step > 1:
                self.look(step, state, shots)
        return step, checksum, last_mode


def save(recording):
    """Writes the recording as run.toml, which game.toml names as its recording."""
    head = "# A whole game from the title to the last brick of level 3, played by tools/bot.py over\n# the protocol and saved from input.history. game.toml names this file as its recording.\n"
    (HERE / "run.toml").write_text(head + recording.rstrip() + "\n")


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
    print(f"ended in {mode} at step {step}, checksum {checksum}, score {state['score']}, lives {state['lives']}, seed {history['seed']}")
    print(f"bot took {time.time() - started:.1f} s")
    if "--again" in sys.argv:
        # From the last screen Space starts a new game: scene.load("level1.toml") from level 3.
        game.call("input.set", player=0, action="launch", value=1)
        game.call("game.step", steps=2)
        game.call("input.set", player=0, action="launch", value=0)
        game.call("game.step", steps=3)
        again = game.state()
        print("after Space on the last screen:", again["mode"], "level", again["level"], "score", again["score"], "lives", again["lives"], "left", again["left"])
    game.close()
    if mode == "win" and "--no-save" not in sys.argv:
        recording = history["recording"]
        if not recording.lstrip().startswith("recording"):
            recording = "recording = " + recording
        save(recording)
        print("recording saved as run.toml")


if __name__ == "__main__":
    main()
