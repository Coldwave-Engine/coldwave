"""Proves each task's check both ways: it fails on the start and passes on the reference.

    FROST=PATH/frost GODOT=PATH/godot python3 benches/agents/lib/prove.py [TASK...] [--engine E]

An engine whose program is not named is said SKIPPED on a line of its own, never passed.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import bench  # noqa: E402

NOT_TASKS = {"games", "lib", "probes", "solutions", "tests"}


def main():
    args = sys.argv[1:]
    only = None
    if "--engine" in args:
        at = args.index("--engine")
        only = args[at + 1]
        del args[at:at + 2]
    programs = bench.tools()
    names = args or sorted(p.name for p in bench.AGENTS.iterdir() if p.is_dir() and p.name not in NOT_TASKS)
    bad = 0
    for name in names:
        task = bench.AGENTS / name
        for engine in sorted(p.name for p in (task / "start").iterdir() if p.is_dir()):
            if only and engine != only:
                continue
            if not programs.get(engine):
                print("SKIPPED %s %s: no program named for it" % (name, engine))
                continue
            with tempfile.TemporaryDirectory() as tmp:
                for solution, want in ((False, 1), (True, 0)):
                    project = bench.assemble(task, engine, Path(tmp) / ("solution" if solution else "start"), solution)
                    done = subprocess.run([str(task / "check"), "--engine", engine, "--project", str(project)], capture_output=True, text=True)
                    ok = done.returncode == want
                    bad += not ok
                    print("%s %s %s %s: %s" % ("ok  " if ok else "BAD ", name, engine, "solution" if solution else "start", done.stdout.strip() or done.stderr.strip()[-300:]))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
