"""A searched input: how a check finds a way to a place in a game it has never seen.

A candidate is a list of moves, each a direction held (Right, Left or none) for 12, 24 or
48 steps, with Space held for its first 14 steps or not at all; every candidate starts
with 30 steps of nothing, for the game to settle. It is played from the start of the game
(the probe's own adapter, the same for every engine), and judged by `aim(run)`, which
answers (reached, distance). Kept inputs are grown one random move at a time from a fixed
seed (`search` says how they are picked), so the same game gives the same search on every machine and engine.
The budget is counted in plays, never in time.

Standard library only.
"""

import random

DIRECTIONS = ("Right", "Left", None)
MOVES = [(d, j, s) for d in DIRECTIONS for j in (0, 14) for s in (12, 24, 48)]
SETTLE = 30
SEED = 712


def segments(moves):
    out = [{"steps": SETTLE, "keys": []}]
    for d, j, s in moves:
        held = [d] if d else []
        if j:
            out.append({"steps": min(j, s), "keys": held + ["Space"]})
        if s > j:
            out.append({"steps": s - j if j else s, "keys": held})
    return out


def cell(reading):
    """Where the player is, coarsely: its place in 60 by 40 squares (None if it has none)."""
    x, y = reading.get("player.x"), reading.get("player.y")
    return None if x is None or y is None else (int(x // 60), int(y // 40))


def ends(moves):
    """The step at which each move ends: the readings a prefix of the input comes to."""
    out, step = [], SETTLE
    for _, _, s in moves:
        step += s
        out.append(step)
    return out


def search(play, reached, distance, plays, seed=SEED, seen=None):
    """(moves, run, plays used) of the first input whose run `reached(run)` says reached the
    aim, or (None, the closest run, plays used).

    An archive keeps, for each place the player has stood at the end of a move, the
    shortest input that brought it there (every prefix of every run played counts) and how
    far that place is from the aim (`distance(reading)`). Each play grows one kept input by
    one random move, picking among them by how seldom each was grown, three times as often
    among the three closest to the aim. So the search spreads over the level, onto each
    platform in turn, rather than pressing against the nearest wall. `play(segments)`
    answers a run's readings from the start; `seen(moves, run)`, when given, is told of
    every run (a check notes what else each showed on the way)."""
    rng = random.Random(seed)
    kept = {None: ([], float("inf"))}
    grown = {}
    used = 0
    best = (float("inf"), None)
    while used < plays:
        places = sorted(kept, key=lambda c: (kept[c][1], len(kept[c][0]), str(c)))
        close = set(places[:3])
        weights = [(3.0 if c in close else 1.0) / (1 + grown.get(c, 0)) for c in places]
        parent = rng.choices(places, weights)[0]
        grown[parent] = grown.get(parent, 0) + 1
        moves = kept[parent][0] + [rng.choice(MOVES)]
        run = play(segments(moves))
        used += 1
        if seen:
            seen(moves, run)
        if reached(run):
            return moves, run, used
        for k, step in enumerate(ends(moves), 1):
            r = run[min(step, len(run) - 1)]
            d = distance(r)
            if d < best[0]:
                best = (d, run)
            c = cell(r)
            if c not in kept or k < len(kept[c][0]) or (k == len(kept[c][0]) and d < kept[c][1]):
                kept[c] = (moves[:k], d)
    return None, best[1], used
