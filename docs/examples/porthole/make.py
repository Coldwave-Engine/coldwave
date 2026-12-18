#!/usr/bin/env python3
"""Draws the porthole sample's picture with the standard library: window.png, a round
window 24 pixels across whose edge fades out over two pixels, so a mask of it cuts where
the fade is half. Run it again to make the same bytes."""
import struct
import zlib
from pathlib import Path


def png(path, width, height, pixel):
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(width)) for y in range(height))
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    Path(path).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def window(x, y):
    d = ((x + 0.5 - 12) ** 2 + (y + 0.5 - 12) ** 2) ** 0.5
    alpha = max(0.0, min(1.0, (12 - d) / 2))
    return (255, 255, 255, round(alpha * 255))


png(Path(__file__).with_name("window.png"), 24, 24, window)
