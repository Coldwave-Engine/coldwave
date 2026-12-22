"""Writes the land of fixtures/copse: land.png, 65 by 65 heights of 16-bit grey over 256
metres, two low swells from 0 to 12 metres. The pines, their two lower levels, grass.png
and tree.wgsl are stress/woods' own files, copied (its art/make.py writes them).

No clock and no random number: python3 make.py writes the same bytes on one machine (its
sines are the machine's, so the file is kept).
"""
import math
import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE, SIZE, HIGH = 65, 256.0, 12.0


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


rows = b""
for j in range(SIDE):
    z = -SIZE / 2 + j * SIZE / (SIDE - 1)
    rows += b"\0"
    for i in range(SIDE):
        x = -SIZE / 2 + i * SIZE / (SIDE - 1)
        metres = 3.0 * (2 + math.sin(x / 41.0) + math.cos(z / 53.0))
        rows += struct.pack(">H", min(65535, round(metres / HIGH * 65535)))
with open(os.path.join(HERE, "land.png"), "wb") as file:
    file.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", SIDE, SIDE, 16, 0, 0, 0, 0)))
    file.write(chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))
