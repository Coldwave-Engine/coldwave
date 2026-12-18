#!/usr/bin/env python3
"""Compare scalar and column demos, without changing projects or kept pictures.

Both temporary games use main.luau: its name keys script state in the checksum.
Compare the recorded whole run, then every live step with controls, a restore,
a script reload and a scene reset. Only standard streams; no graphics or sockets.
"""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from session import ROOT, Session

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--frost', type=Path, default=ROOT / 'target/debug/frost')
args = parser.parse_args()
frost = args.frost.resolve()
env = dict(os.environ, FROST_CACHE=str(ROOT / 'target/frost-cache'))

for demo, action in [('bunnymark', 'add'), ('boids', 'gather')]:
    with tempfile.TemporaryDirectory(prefix='frost-columns-') as tmp:
        projects = []
        for variant in ('scalar', 'columns'):
            folder = Path(tmp) / variant
            shutil.copytree(ROOT / 'demos' / demo, folder,
                            ignore=shutil.ignore_patterns('.frost', 'shots'))
            if variant == 'columns':
                shutil.copyfile(folder / 'columns.luau', folder / 'main.luau')
            projects.append(folder / 'game.toml')
        runs = [subprocess.check_output(
            [str(frost), 'run', '--headless', '--steps', '360', str(project)],
            env=env, text=True) for project in projects]
        sums = [[line for line in run.splitlines() if 'checksum:' in line] for run in runs]
        assert len(sums[0]) == 2 and sums[0] == sums[1], (demo, sums)
        with Session(frost, projects[0]) as scalar, Session(frost, projects[1]) as columns:
            sessions = (scalar, columns)
            snapshots = []
            for step in range(361):
                if step == 160:
                    snapshots = [s.ask('game.snapshot')['id'] for s in sessions]
                if step == 200:
                    for s, snapshot in zip(sessions, snapshots):
                        s.ask('game.restore', id=snapshot)
                if step == 220:
                    for s, project in zip(sessions, projects):
                        s.ask('script.reload', name='main.luau',
                              source=(project.parent / 'main.luau').read_text())
                if step:
                    for s in sessions:
                        s.ask('input.set', player=0, action=action,
                              value=int(40 <= step < 45 if demo == 'bunnymark' else 90 <= step < 150))
                        s.ask('input.set', player=0, action='reset', value=int(step == 250))
                        s.ask('game.step', steps=1)
                checksums = [s.ask('game.info')['checksum'] for s in sessions]
                assert checksums[0] == checksums[1], (demo, step, checksums)
        print(f'PASS {demo}: recorded world/run {sums[0]}; every live step 0..360; '
              'controls, restore, reload and reset', flush=True)
