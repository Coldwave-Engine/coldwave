"""Flat 128-sample height field: four ground chunks, no image library needed."""
import struct
import zlib
from pathlib import Path

side = 128

def chunk(kind, payload):
    return struct.pack('>I', len(payload)) + kind + payload + struct.pack('>I', zlib.crc32(kind + payload))

raw = (b'\0' + b'\0\0' * side) * side
png = b'\x89PNG\r\n\x1a\n'
png += chunk(b'IHDR', struct.pack('>IIBBBBB', side, side, 16, 0, 0, 0, 0))
png += chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
Path(__file__).with_name('floor.png').write_bytes(png)
