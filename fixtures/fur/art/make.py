#!/usr/bin/env python3
"""Writes sky.png: an overcast sky, brighter overhead and softly to one side, no sun; and for
combed.toml ball.gltf, a ball with a skin of its own, and ball.comb.png, which combs it."""
import base64
import json
import math
import pathlib
import struct
import zlib

WIDE, HIGH = 256, 128


def pixel(x, y):
    up = math.pi / 2 - (y + 0.5) / HIGH * math.pi
    turn = (x + 0.5) / WIDE * 2 * math.pi
    way = (math.cos(up) * math.sin(turn), math.sin(up), -math.cos(up) * math.cos(turn))
    base = 0.62 + (0.3 * way[1] if way[1] >= 0 else -0.22 * min(-way[1] * 3, 1))
    side = max(-0.5 * way[0] + 0.6 * way[1] + 0.62 * way[2], 0) ** 3
    rgb = (base + 0.132 * side, base + 0.12 * side, base + 0.03 + 0.08 * side)
    return bytes(max(0, min(255, int(255 * c + 0.5))) for c in rgb)


def chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def png(wide, high, pixel, kind=2):
    """A PNG of `kind` 2 (RGB) or 6 (RGBA), its rows from the top."""
    rows = b"".join(b"\0" + b"".join(pixel(x, y) for x in range(wide)) for y in range(high))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", wide, high, 8, kind, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


COMB, FACE = 512, 0.62


def comb(x, y):
    """Hair round the ball and a little down, longer towards the top; none on its face."""
    x, y = x // 4 * 4 + 2, y // 4 * 4 + 2
    turn, up = (x / COMB - 0.5) * 2 * math.pi, (0.5 - y / COMB) * math.pi
    ahead = math.cos(up) * math.cos(turn)
    if ahead > math.cos(FACE):
        return bytes((128, 128, 0, 0))
    return bytes((128 + 100, 128 - 60, int(120 + 135 * (0.5 + 0.5 * math.sin(up))), 255))


def ball(radius=0.1, around=48, rings=24):
    """A ball of `radius`, u round it from the back and v down, painted with a small picture."""
    at, faces, uvs, corners = [], [], [], []
    for ring in range(rings + 1):
        for step in range(around + 1):
            u, v = step / around, ring / rings
            turn, up = (u - 0.5) * 2 * math.pi, (0.5 - v) * math.pi
            way = (math.cos(up) * math.sin(turn), math.sin(up), math.cos(up) * math.cos(turn))
            at += [radius * n for n in way]
            faces += way
            uvs += [u, v]
            if ring < rings and step < around:
                a, below = ring * (around + 1) + step, around + 1
                corners += [a, a + below, a + 1, a + 1, a + below, a + below + 1]
    skin = png(4, 4, lambda x, y: bytes((0xB9, 0x86, 0x5A)))
    lists = [struct.pack(f"<{len(n)}f", *n) for n in (at, faces, uvs)]
    lists += [struct.pack(f"<{len(corners)}H", *corners), skin]
    views, whole = [], b""
    for part in lists:
        views.append({"buffer": 0, "byteOffset": len(whole), "byteLength": len(part)})
        whole += part + b"\0" * (-len(part) % 4)
    many = len(at) // 3
    return {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.8}}],
        "textures": [{"source": 0}],
        "images": [{"bufferView": 4, "mimeType": "image/png"}],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": many, "type": "VEC3", "min": [-radius] * 3, "max": [radius] * 3},
            {"bufferView": 1, "componentType": 5126, "count": many, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": many, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": len(corners), "type": "SCALAR"},
        ],
        "bufferViews": views,
        "buffers": [{"byteLength": len(whole), "uri": "data:application/octet-stream;base64," + base64.b64encode(whole).decode()}],
    }


HERE = pathlib.Path(__file__)
HERE.with_name("sky.png").write_bytes(png(WIDE, HIGH, pixel))
HERE.with_name("ball.gltf").write_text(json.dumps(ball()) + "\n")
HERE.with_name("ball.comb.png").write_bytes(png(COMB, COMB, comb, 6))
