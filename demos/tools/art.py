#!/usr/bin/env python3
"""Original tiny sprites; no image library or external artwork. Run from anywhere."""
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]


def png(path, rows):
    colors = {'.': (0, 0, 0, 0), '#': (255, 255, 255, 255),
              '+': (185, 200, 220, 255), 'o': (30, 40, 60, 255)}
    width, height = len(rows[0]), len(rows)
    assert all(len(row) == width for row in rows)
    raw = b''.join(b'\0' + bytes(v for c in row for v in colors[c]) for row in rows)

    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))

    path.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 6, 0, 0, 0))
                     + chunk(b'IDAT', zlib.compress(raw, 9)) + chunk(b'IEND', b''))


png(ROOT / 'bunnymark/art/bunny.png', [
    '..##....##..', '..#+....+#..', '..#+....+#..', '..#+....+#..',
    '..###..###..', '..########..', '.##########.', '.##o####o##.',
    '.##########.', '..###oo###..', '...######...', '..########..',
    '.##########.', '.##########.', '..+++##+++..', '.####..####.',
])
png(ROOT / 'boids/art/boid.png', [
    '##........', '.####.....', '..########', '..########', '.####.....', '##........',
])
