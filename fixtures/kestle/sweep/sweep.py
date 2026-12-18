"""The grip sweep: one snapshot of Kestle's recorded run, taken mid-cycle as its fingers
close on the second thing (a can), and 64 values of grip force played on from it.

Over the engine's own protocol (`frost serve`): play to the snapshot's step and keep it
(`game.snapshot`); then for each value put it back (`game.restore`), set the force
(`tuning.set grip`, which a script reads each step; a snapshot holds the tuning too, so it
is set after the restore), and play on until the yard is tidy or the steps run out
(`game.step` with `until`), reading what came of it from the script's state. Every
variant is played from the same snapshot, and a second pass plays some again, which must
come to the same checksum.

  python3 sweep/sweep.py [FROST] [--servers N]

It prints the table and writes sweep/results.toml, which the film's overlay reads, with the
replay's proof beside it: the recorded run's steps and run checksum (from game.toml) and
the world checksum at four steps, each from a `frost run` of its own. FROST
is the `frost` program (left out: `frost` on PATH, or $FROST). The servers each load the
game and play to the snapshot themselves; the snapshot's checksum is printed per server
and must be the same.
"""

import json
import os
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.abspath(__file__))
GAME = os.path.join(HERE, "..", "game.toml")
AT = 2340  # the step the snapshot is taken at: the fingers about to close on the can
MOST = 9000  # the most steps a variant plays from there
VALUES = [round(0.5 * 2 ** (6 * k / 63), 3) for k in range(64)]  # 0.5 N to 32 N


class Game:
    def __init__(self, frost):
        self.p = subprocess.Popen([frost, "serve", GAME], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.DEVNULL, text=True)
        self.n = 0

    def call(self, method, **params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.p.stdin.flush()
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError("frost serve ended")
            answer = json.loads(line)
            if answer.get("id") == self.n:
                if "error" in answer:
                    raise RuntimeError(json.dumps(answer["error"]))
                return answer["result"]

    def close(self):
        self.p.stdin.close()
        self.p.wait()


def variant(game, snapshot, grip):
    game.call("game.restore", id=snapshot)
    game.call("tuning.set", name="grip", value=grip)
    stepped = game.call("game.step", steps=MOST, until={"state": "done_at", "op": ">", "value": 0})
    kept = game.call("script.state")["states"]["main.luau"]
    done = kept.get("done_at", 0)
    return {
        "grip": grip,
        "sorted": kept.get("sorted", 0),
        "dropped": kept.get("dropped", 0),
        "seconds": round(done / 60, 2) if done else None,
        "step": stepped["step"],
        "checksum": stepped["checksum"],
    }


def server(frost, values, out, said):
    game = Game(frost)
    game.call("game.step", steps=AT)
    snap = game.call("game.snapshot")
    said.append(snap["checksum"])
    for grip in values:
        out[grip] = variant(game, snap["id"], grip)
    game.close()


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    frost = args[0] if args else os.environ.get("FROST", "frost")
    servers = 4
    if "--servers" in sys.argv:
        servers = int(sys.argv[sys.argv.index("--servers") + 1])
    out, said = {}, []
    started = time.time()
    threads = []
    for k in range(servers):
        t = threading.Thread(target=server, args=(frost, VALUES[k::servers], out, said))
        t.start()
        threads.append(t)
    for t in threads:
        t.join()
    took = time.time() - started
    # Again: every eighth value from a fresh server, which must come out the same.
    again, said2 = {}, []
    server(frost, VALUES[::8], again, said2)
    same = all(again[g]["checksum"] == out[g]["checksum"] for g in again)
    print(f"snapshot at step {AT}: checksum {', '.join(sorted(set(said + said2)))}")
    print(f"{'grip N':>8} {'sorted':>6} {'dropped':>7} {'time s':>7} {'step':>6}  checksum")
    for g in VALUES:
        r = out[g]
        t = f"{r['seconds']:.1f}" if r["seconds"] else "-"
        print(f"{g:8.3f} {r['sorted']:6d} {r['dropped']:7d} {t:>7} {r['step']:6d}  {r['checksum']}")
    print(f"{len(VALUES)} variants in {took:.0f} s on {servers} servers; played again: "
          f"{len(again)} of them, {'the same checksums' if same else 'DIFFERENT checksums'}")
    replay = {}
    with open(GAME) as g:
        for line in g:
            if line.startswith("replay = {"):
                parts = dict(p.strip().split(" = ") for p in line.strip()[len("replay = {"):-1].split(","))
                replay = {"steps": int(parts["steps"]), "run": parts["checksum"].strip('"')}
    sums = []
    for n in (2048, 6144, 10240, replay["steps"]):
        said_run = subprocess.run([frost, "run", "--headless", "--steps", str(n), GAME], capture_output=True, text=True).stdout
        sums.append((n, [l.split(": ")[1] for l in said_run.splitlines() if l.startswith("world checksum:")][0]))
    print(f"replay: {replay['steps']} steps, run checksum {replay['run']}; world checksums " +
          ", ".join(f"{n}: {c}" for n, c in sums))
    with open(os.path.join(HERE, "results.toml"), "w") as f:
        f.write("# Written by sweep.py: the grip sweep from one snapshot of the recorded run.\n")
        f.write(f"at = {AT}\nsnapshot = \"{said[0]}\"\nagain = {str(same).lower()}\n")
        f.write(f"steps = {replay['steps']}\nrun = \"{replay['run']}\"\n")
        f.write("sums = [" + ", ".join(f"[{n}, \"{c}\"]" for n, c in sums) + "]\n")
        for g in VALUES:
            r = out[g]
            f.write("[[variant]]\n")
            f.write(f"grip = {g}\nsorted = {r['sorted']}\ndropped = {r['dropped']}\n")
            f.write(f"seconds = {r['seconds'] if r['seconds'] else -1}\nchecksum = \"{r['checksum']}\"\n")
    if not same or len(set(said + said2)) != 1:
        sys.exit(1)


if __name__ == "__main__":
    main()
