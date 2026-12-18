"""An all-pairs oracle on a seam case, independent of the game's grid search."""
import math
import struct
from session import ROOT, Session


def f32(value):
    return struct.unpack('<f', struct.pack('<f', value))[0]


def check_grid(frost):
    # Four neighbours straddle both seams; the fifth must be ignored by each.
    initial = [(2, 2, 60, 0), (958, 2, -60, 0), (2, 478, 0, 60),
               (958, 478, 0, -60), (480, 240, 40, 30)]
    with Session(frost, ROOT / 'demos/boids/game.toml') as session:
        entities = session.ask('world.entities', **{'with': ['Boid']})['entities']
        for entity in entities[5:]:
            session.ask('world.despawn', entity=entity['id'])
        for entity, values in zip(entities, initial):
            for component, field, value in zip(['Transform'] * 2 + ['Boid'] * 2,
                                                ['x', 'y', 'vx', 'vy'], values):
                session.ask('world.set', entity=entity['id'], component=component, field=field, value=value)
        session.ask('game.step', steps=1)
        actual = session.ask('world.query', **{'with': ['Boid'], 'fields': ['Transform', 'Boid']})['entities']
        for i, (x, y, vx, vy) in enumerate(initial):
            nearby = []
            for j, (other_x, other_y, other_vx, other_vy) in enumerate(initial):
                rx = (other_x - x + 480) % 960 - 480
                ry = (other_y - y + 240) % 480 - 240
                distance = rx * rx + ry * ry
                if j != i and 0 < distance < 1600:
                    nearby.append((rx, ry, other_vx, other_vy, distance))
            fx = sum(-rx / d for rx, _, _, _, d in nearby if d < 144) * 600
            fy = sum(-ry / d for _, ry, _, _, d in nearby if d < 144) * 600
            if nearby:
                n = len(nearby)
                fx += (sum(v[2] for v in nearby) / n - vx) * 0.8 + sum(v[0] for v in nearby) / n * 1.2
                fy += (sum(v[3] for v in nearby) / n - vy) * 0.8 + sum(v[1] for v in nearby) / n * 1.2
            dt = f32(1 / 60)
            vx += max(-180, min(180, fx)) * dt
            vy += max(-180, min(180, fy)) * dt
            speed = math.hypot(vx, vy)
            if speed > 100:
                vx, vy = vx / speed * 100, vy / speed * 100
            expected = [f32((x + vx * dt) % 960), f32((y + vy * dt) % 480), f32(vx), f32(vy)]
            parts = actual[i]['components']
            got = [parts['Transform']['x'], parts['Transform']['y'], parts['Boid']['vx'], parts['Boid']['vy']]
            assert all(abs(a - b) < 0.0001 for a, b in zip(expected, got)), (i, expected, got)
    print('PASS: grid agrees with all-pairs oracle across both seams; distant boid excluded')
