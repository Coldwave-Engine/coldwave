#!/usr/bin/env python3
"""Gameplay assertions beyond checksums, using the public stdio protocol."""
import argparse
from pathlib import Path
from session import ROOT, Session
from grid_check import check_grid

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--frost', type=Path, default=ROOT / 'target/debug/frost')
args = parser.parse_args()
frost = args.frost.resolve()
check_grid(frost)

with Session(frost, ROOT / 'demos/bunnymark/game.toml') as session:
    session.ask('game.seek', step=360)
    bunnies = session.ask('world.query', **{'with': ['Bunny'], 'fields': ['Transform'], 'limit': 10000})
    assert bunnies['total'] == 150, bunnies['total']
    for bunny in bunnies['entities']:
        pose = bunny['components']['Transform']
        assert 16 <= pose['x'] <= 944 and 30 <= pose['y'] <= 448, pose
    print('PASS: Bunnymark hold adds exactly 50 sprites; all 150 stay inside edges')

with Session(frost, ROOT / 'demos/boids/game.toml') as session:
    session.ask('game.seek', step=360)
    boids = session.ask('world.query', **{'with': ['Boid'], 'fields': ['Transform', 'Boid'], 'limit': 10000})
    assert boids['total'] == 64
    for boid in boids['entities']:
        pose, velocity = boid['components']['Transform'], boid['components']['Boid']
        assert 0 <= pose['x'] < 960 and 0 <= pose['y'] < 480, pose
        assert velocity['vx'] ** 2 + velocity['vy'] ** 2 <= 10000.002, velocity
    print('PASS: 64 boids stay in the torus and below the speed cap after gathering')

with Session(frost, ROOT / 'demos/pyramid/game.toml') as session:
    session.ask('game.seek', step=600)
    before = session.ask('world.query', **{'with': ['Body'], 'fields': ['Transform', 'Body'], 'limit': 10000})
    session.ask('game.seek', step=900)
    after = session.ask('world.query', **{'with': ['Body'], 'fields': ['Transform', 'Body'], 'limit': 10000})
    assert before['total'] == after['total'] == 31
    assert before['entities'] == after['entities'], 'bodies still move between steps 600 and 900'
    for body in after['entities']:
        velocity = body['components']['Body']
        assert all(velocity[key] == 0 for key in ('vx', 'vy', 'vz', 'spin_x', 'spin_y', 'spin_z')), velocity
    states = session.ask('script.state')['states']['main.luau']
    assert states['shots'] == 1 and states['down'] > 0, states
    print(f'PASS: pyramid hit once; {states["down"]}/30 boxes fell; all 31 dynamic bodies stationary at 600 and 900')
    print('Sleep flag is not exposed by the protocol; stationarity and zero velocity are the observable check.')
