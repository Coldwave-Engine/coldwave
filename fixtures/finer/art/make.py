"""Writes fixtures/finer's art: three boards, each a square of 2 by 2 with a picture of its
own, 1024 pixels a side: rings and stripes fine enough that each level of the picture is
another picture, beside their models; the far board's squares inside its model, where a web
or phone export packs a picture. Plain PNG and glTF, nothing but the standard library.

    python3 fixtures/finer/art/make.py
"""
import base64, json, os, struct, zlib

HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = 1024


def png(pixel):
    rows = bytearray()
    for y in range(SIDE):
        rows.append(0)
        for x in range(SIDE):
            rows.extend(pixel(x, y))
    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))
    head = struct.pack(">IIBBBBB", SIDE, SIDE, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(bytes(rows), 9)) + chunk(b"IEND", b"")


def rings(x, y):
    d = int(((x - 512) ** 2 + (y - 512) ** 2) ** 0.5)
    return (230, 120, 60) if d // 4 % 2 == 0 else (40, 30, 90)


def stripes(x, y):
    return (70, 190, 110) if (x // 2 + y // 16) % 2 == 0 else (20, 40, 30)


def squares(x, y):
    fine = (x // 1 + y // 1) % 2
    coarse = (x // 64 + y // 64) % 2
    return (220, 220, 80) if fine ^ coarse else (60, 60, 200)


def data(kind, held):
    return "data:%s;base64,%s" % (kind, base64.b64encode(held).decode())


def board(name, picture):
    corners = [(-1, 0, 0), (1, 0, 0), (1, 2, 0), (-1, 2, 0)]
    uvs = [(0, 1), (1, 1), (1, 0), (0, 0)]
    held = b"".join(struct.pack("<3f", *c) for c in corners)
    held += b"".join(struct.pack("<3f", 0, 0, 1) for _ in corners)
    held += b"".join(struct.pack("<2f", *uv) for uv in uvs)
    held += struct.pack("<6H", 0, 1, 2, 0, 2, 3)
    gltf = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"name": name, "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 1}}],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9729, "minFilter": 9987}],
        "images": [{"uri": picture}],
        "buffers": [{"byteLength": len(held), "uri": data("application/octet-stream", held)}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": 48},
            {"buffer": 0, "byteOffset": 48, "byteLength": 48},
            {"buffer": 0, "byteOffset": 96, "byteLength": 32},
            {"buffer": 0, "byteOffset": 128, "byteLength": 12},
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [-1, 0, 0], "max": [1, 2, 0]},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR"},
        ],
    }
    with open(os.path.join(HERE, name + ".gltf"), "w") as out:
        json.dump(gltf, out, indent=1)
        out.write("\n")


for name, pixel in (("rings", rings), ("stripes", stripes)):
    with open(os.path.join(HERE, name + ".png"), "wb") as out:
        out.write(png(pixel))
    board(name, name + ".png")
board("squares", data("image/png", png(squares)))
