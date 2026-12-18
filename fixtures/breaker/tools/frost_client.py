"""A small client for `frost serve` over standard streams: JSON-RPC 2.0, one object a line.
It runs `frost` from the PATH, or the program the FROST environment variable names."""
import base64
import json
import os
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent.parent
FROST = os.environ.get("FROST", "frost")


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

    def state(self):
        return self.call("script.state", name="main.luau")["states"]["main.luau"]

    def shot(self, path):
        result = self.call("frame.capture")
        pathlib.Path(path).write_bytes(base64.b64decode(result["png"]))

    def close(self):
        self.proc.stdin.close()
        self.proc.wait(timeout=10)
