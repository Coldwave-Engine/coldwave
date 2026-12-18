#!/usr/bin/env python3
"""Compare every boid and HUD field at every step, including gather and reset. Whole-world checksums must also match at every step.

Requires frost built with --features dotnet. Neither script keeps private state,
so whole-world checksums can match too, including float signs and random state.
"""
import argparse
from pathlib import Path
import tomllib
from session import ROOT, Session

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--frost', type=Path, default=ROOT / 'target/debug/frost')
parser.add_argument('--steps', type=int, default=360)
args = parser.parse_args()
folder = ROOT / 'demos/boids'
project = tomllib.loads((folder / 'game.toml').read_text())

with Session(args.frost.resolve(), folder / 'game.toml') as lua, \
        Session(args.frost.resolve(), folder / 'csharp.toml') as cs:
    for step in range(args.steps + 1):
        checksums = []
        if step:
            # The recorded gather pulse, followed by a reset to exercise deferred
            # C# spawning and subsequent entity traversal after slot reuse.
            gather = 1 if 90 <= step < 150 else 0
            reset = 1 if step == 250 else 0
            for session in (lua, cs):
                session.ask('input.set', player=0, action='gather', value=gather)
                session.ask('input.set', player=0, action='reset', value=reset)
                checksums.append(session.ask('game.step', steps=1)['checksum'])
        else:
            checksums = [session.ask('game.info')['checksum'] for session in (lua, cs)]
        fields = ['Transform', 'Boid', 'Sprite', 'Text']
        a = lua.ask('world.query', fields=fields, limit=10000)
        b = cs.ask('world.query', fields=fields, limit=10000)
        if a != b:
            for left, right in zip(a['entities'], b['entities']):
                if left != right:
                    raise AssertionError(f'step {step}: Luau {left}; C# {right}')
            raise AssertionError(f'step {step}: entity counts differ: {a["total"]}, {b["total"]}')
        assert checksums[0] == checksums[1], f'step {step}: world checksums differ: {checksums}'
    covered = 'gather and reset included' if args.steps >= 250 else 'short run; full control coverage needs 250 steps'
    print(f'PASS: {project["tuning"]["count"]["value"]} boids; every component and world checksum at steps 0..{args.steps}; {covered}')
