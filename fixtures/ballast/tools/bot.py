#!/usr/bin/env python3
"""Plays Ballast through the protocol (`frost serve`, JSON-RPC on standard streams) from
the title through its three rooms to the last door, then saves the session's input as
run.toml, the project's recording, so `frost run --headless` and `frost test` replay the
whole game.

  python3 tools/bot.py [--no-save] [--shots]

`--no-save` leaves run.toml alone; `--shots` saves a still at each stage into stills/
and prints the steps, for choosing the project's `shots`.

Each step it reads where things are from the world and does the next thing a player
would. Room 1: push the crate onto the first switch, wait beside the lift until it is
down and about to go, ride it, tread on the second switch, wait for the seesaw to tip,
and walk up it to the door. Room 2: push the cart to the bank, climb from it, jump up
through the gratings to the switch, drop back down and cross the bridge. Room 3: push
the shield to the launcher, climb from it onto the block, and ride the platform over
the gap. Standard library only.
"""
import pathlib
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from frost_client import Game, HERE

LIMIT = 9000


class Bot:
    def __init__(self, game):
        self.game = game
        self.held = {}
        self.stage = "start"
        self.stuck = 0
        self.before = None
        self.tipped = 0
        self.room = 0
        self.stages = {}
        self.paused = None

    def hold(self, action, value):
        if self.held.get(action) != value:
            self.held[action] = value
            self.game.call("input.set", player=0, action=action, value=value)

    def read(self, entity, component):
        return self.game.call("world.get", entity=entity, component=component)["components"][component]

    def to(self, stage, step):
        self.stage = stage
        self.stages[stage] = step

    def act(self, step):
        game = self.read("game", "Game")
        if game["mode"] == "title":
            # A press is a step down and a step up.
            self.hold("jump", 1 if step % 2 == 0 and step >= 30 else 0)
            return game["mode"]
        if game["mode"] == "win":
            for action in ("move", "jump", "down"):
                self.hold(action, 0)
            return game["mode"]
        if game["mode"] == "pause":
            # Look at the menu for a while, then use the button the focus starts on.
            waited = step - self.paused
            for action in ("move", "jump", "down", "pause"):
                self.hold(action, 0)
            self.hold("accept", 1 if waited == 40 else 0)
            return game["mode"]
        self.hold("accept", 0)
        if self.room == 2 and self.paused is None and step >= self.stages["room2"] + 45:
            # Once in the game, mid-push: the pause menu, and back.
            self.paused = step
            self.stages["pause"] = step
            self.hold("pause", 1)
            return game["mode"]
        if game["room"] != self.room:
            self.room = game["room"]
            self.to(f"room{self.room}", step)
            self.before = None
        hero, mover = self.read("hero", "Transform"), self.read("hero", "Mover")
        move, jump, down = (self.room1, self.room2, self.room3)[self.room - 1](step, game, hero, mover)
        # A jump is a press: the button comes up before it can go down again.
        jump = jump and not self.held.get("jump")
        self.before = hero["x"]
        self.hold("move", move)
        self.hold("jump", 1 if jump else 0)
        self.hold("down", 1 if down else 0)
        return game["mode"]

    def stuck_for(self, hero):
        """How many steps the hero has not got further right."""
        self.stuck = self.stuck + 1 if self.before is not None and hero["x"] - self.before < 0.2 else 0
        return self.stuck

    def room1(self, step, game, hero, mover):
        move, jump = 0, False
        if self.stage == "room1":
            self.to("push", step)
        if self.stage == "push":
            # Walk into the crate until it is on the switch, which is at 44.
            move = -1
            if self.read("crate", "Transform")["x"] <= 46:
                self.to("wait", step)
        if self.stage == "wait":
            # Beside the lift, not on it: under it is where it comes down.
            lift = self.read("lift", "Transform")
            move = 1 if hero["x"] < 152 else 0
            if hero["x"] >= 152 and lift["y"] <= 13.01:
                self.to("board", step)
        if self.stage == "board":
            move = 1 if hero["x"] < 186 else 0
            if hero["y"] > 107:
                self.to("ledge", step)
        if self.stage == "ledge":
            # Over the second switch to the edge of the ledge, then wait for the weight
            # to land and the seesaw to come to rest with its right end up.
            move = 1 if hero["x"] < 322 else 0
            angle = self.read("plank", "Rotation")["angle"]
            self.tipped = self.tipped + 1 if angle > 18 else 0
            if hero["x"] >= 322 and self.tipped > 45:
                self.to("climb", step)
        if self.stage == "climb":
            move = 1
            # Whatever stops it (the weight lies on the seesaw's low end) is jumped.
            jump = self.stuck_for(hero) > 4 and mover["grounded"]
        return move, jump, False

    def hop(self, step, hero, mover, thing, top, then):
        """Backs off from a thing, runs at it, jumps onto it and from it up to what is beyond."""
        move, jump = 0, False
        if self.stage == "back":
            move = -1
            if hero["x"] <= thing["x"] - 44:
                self.to("hop", step)
        if self.stage == "hop":
            move = 1
            on_it = mover["grounded"] and hero["y"] > top
            jump = mover["grounded"] and (on_it and hero["x"] >= thing["x"] - 2 or not on_it and hero["x"] >= thing["x"] - 30)
            if mover["grounded"] and hero["y"] > 75:
                self.to(then, step)
        return move, jump

    def room2(self, step, game, hero, mover):
        move, jump, down = 0, False, False
        cart = self.read("cart", "Transform")
        if self.stage == "room2":
            self.to("cart", step)
        if self.stage == "cart":
            # Push the cart until it is against the bank, whose face is at 128.
            move = 1
            if cart["x"] >= 113.4:
                self.to("back", step)
        if self.stage in ("back", "hop"):
            move, jump = self.hop(step, hero, mover, cart, 38, "gratings")
        if self.stage == "gratings":
            # Under the middle of the gratings, and up through them to the switch.
            move = 1 if hero["x"] < 149 else -1 if hero["x"] > 155 else 0
            jump = move == 0 and mover["grounded"]
            if game["c"]:
                self.to("drop", step)
        if self.stage == "drop":
            # Back down through the gratings, and wait for the bridge to lie still.
            down = hero["y"] > 80
            angle = abs(self.read("bridge", "Rotation")["angle"])
            self.tipped = self.tipped + 1 if angle > 179 else 0
            if not down and mover["grounded"] and self.tipped > 30:
                self.to("cross", step)
        if self.stage == "cross":
            move = 1
        return move, jump, down

    def room3(self, step, game, hero, mover):
        move, jump = 0, False
        shield, platform = self.read("shield", "Transform"), self.read("platform", "Transform")
        if self.stage == "room3":
            self.to("shield", step)
        if self.stage == "shield":
            # Behind the shield all the way to the launcher, whose face is at 272.
            move = 1
            if shield["x"] >= 263.9:
                self.to("back", step)
        if self.stage in ("back", "hop"):
            move, jump = self.hop(step, hero, mover, shield, 50, "ride")
        if self.stage == "ride":
            # To the block's edge; onto the platform when it is at this side; with it
            # across; and off at the other side.
            aboard = abs(hero["x"] - platform["x"]) < 16
            if platform["x"] >= 411.9 and (aboard or hero["x"] > 400):
                move = 1
            elif aboard or platform["x"] <= 372.1 and hero["x"] >= 338:
                move = 1 if hero["x"] < platform["x"] - 2 else -1 if hero["x"] > platform["x"] + 2 else 0
            else:
                move = 1 if hero["x"] < 340 else 0
        return move, jump, False

    def run(self, shots=None):
        step, checksum, mode, won = 0, None, "title", None
        while step < LIMIT:
            seen = dict(self.stages)
            mode = self.act(step)
            if mode == "win":
                won = won or step
                if step - won >= 90:
                    break
            result = self.game.call("game.step", steps=1)
            step, checksum = result["step"], result["checksum"]
            if shots is not None and (self.stages != seen or mode == "win" and step == won + 1):
                folder = HERE / "stills"
                folder.mkdir(exist_ok=True)
                self.game.shot(folder / f"{step:05d}-{self.stage if mode != 'win' else 'win'}.png")
                shots[self.stage if mode != "win" else "win"] = step
        return step, checksum, mode


def main():
    started = time.time()
    game = Game()
    bot = Bot(game)
    shots = {} if "--shots" in sys.argv else None
    step, checksum, mode = bot.run(shots=shots)
    if shots:
        print("stills at steps:", shots)
    history = game.call("input.history")
    state = bot.read("game", "Game")
    print(f"ended in {mode} at step {step}, checksum {checksum}, stages {bot.stages}, game {state}")
    print(f"bot took {time.time() - started:.1f} s")
    game.close()
    if mode == "win" and "--no-save" not in sys.argv:
        (HERE / "run.toml").write_text("# A whole game from the title to the last door, played by tools/bot.py over the protocol and\n# saved from input.history. game.toml names this file as its recording.\n" + history["recording"].rstrip() + "\n")
        print("recording saved as run.toml")
    return 0 if mode == "win" else 1


if __name__ == "__main__":
    sys.exit(main())
