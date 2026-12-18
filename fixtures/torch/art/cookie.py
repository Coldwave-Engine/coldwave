"""Asymmetric RGB/alpha test mask: a warm upper-left window and dark bars."""
import struct
import zlib
from pathlib import Path


def chunk(kind, data):
    return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data))


side = 64
raw = bytearray()
for y in range(side):
    raw.append(0)
    for x in range(side):
        bar = 28 <= x < 36 or 28 <= y < 36
        color = (255, 180, 90) if x < 28 and y < 28 else (190, 220, 255)
        raw.extend((*color, 0 if bar else 255))
png = b'\x89PNG\r\n\x1a\n'
png += chunk(b'IHDR', struct.pack('>IIBBBBB', side, side, 8, 6, 0, 0, 0))
png += chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
Path(__file__).with_name('cookie.png').write_bytes(png)
