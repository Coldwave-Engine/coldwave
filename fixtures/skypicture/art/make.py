"""Writes sky.png beside this file: a 2048 by 1024 sky (equirectangular, +x at its middle,
y up) with what a coarse sky loses: a ridge line of thin towers on the horizon, a grid of
small stars above it, and a banded dusk behind them. No clock and no random numbers: the
same bytes every time. Run it from any folder: python3 -I make.py"""
import os, struct, zlib

W, H = 2048, 1024
rows = []
for y in range(H):
    up = 1.0 - y / (H / 2)  # 1 overhead, 0 at the horizon, -1 underfoot
    row = bytearray()
    for x in range(W):
        if up < 0:
            r, g, b = 26, 24, 30
        else:
            band = int(up * 24) % 2
            r = int(250 - 190 * up) - 6 * band
            g = int(150 - 90 * up) - 4 * band
            b = int(110 + 60 * up)
            if y % 32 == 16 and x % 32 == 16 and up > 0.15:
                r, g, b = 255, 255, 240
            tower = 6 + (x * 7919 % 97) * 0.9 if x % 16 < 5 else 0
            if up * (H / 2) < tower:
                r, g, b = 18, 16, 28
                if x % 16 == 2 and int(up * (H / 2)) % 6 == 3:
                    r, g, b = 255, 210, 120
        row += bytes((max(0, min(255, r)), max(0, min(255, g)), max(0, min(255, b))))
    rows.append(b"\x00" + bytes(row))

def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", W, H, 8, 2, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "sky.png"), "wb") as out:
    out.write(png)
