"""Small stdio-only protocol client: never binds a socket."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


class Session:
    def __init__(self, frost, project):
        env = dict(os.environ, FROST_CACHE=str(ROOT / 'target/frost-cache'))
        self.errors = tempfile.TemporaryFile(mode='w+')
        self.process = subprocess.Popen([str(frost), 'serve', str(project)], text=True,
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=self.errors, env=env)
        self.serial = 0

    def ask(self, method, **params):
        self.serial += 1
        self.process.stdin.write(json.dumps(dict(jsonrpc='2.0', id=self.serial,
                                                method=method, params=params)) + '\n')
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            self.errors.seek(0)
            raise RuntimeError(self.errors.read() or 'frost exited without a response')
        answer = json.loads(line)
        if 'error' in answer:
            raise RuntimeError(answer['error'])
        return answer['result']

    def close(self):
        self.process.stdin.close()
        try:
            self.process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            self.process.wait(timeout=10)
        self.process.stdout.close()
        self.errors.close()

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()
