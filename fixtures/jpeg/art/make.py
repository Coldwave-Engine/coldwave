"""Writes the jpeg fixture's models and pictures, each picture a JPEG file:

  boards.jpg  64 by 64, baseline, colour halved both ways (4:2:0): four boards of warm
              wood, a dark seam between, a red square in the top left corner, so which
              way up a face is drawn shows. The base colour of box.gltf, beside it.
  box.gltf    a box one unit each way, sitting on its base, each face its own corners and
              its uvs across the whole picture; its buffer inside it, its picture beside
  crate.glb   the same box as one binary file with its picture inside it (`image/jpeg`):
              64 by 64, progressive, colour whole (4:4:4), blue and white tiles with a
              green square in the top left corner
  sign.jpeg   96 by 48, baseline, grey: light bars on dark, and a white block top left.
              The sprite of sign.toml

Run it from anywhere: python3 make.py, with Pillow. The pictures are kept, not made by a
test: another libjpeg writes other bytes for the same picture, and the fixture's shots
hold what the engine reads from these bytes. Run it again only to change the fixture,
and then take its shots again.
"""

import base64
import io
import json
import os
import struct

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))


def boards():
    image = Image.new("RGB", (64, 64))
    for y in range(64):
        for x in range(64):
            if x < 12 and y < 12:
                colour = (220, 40, 40)
            elif y % 16 >= 14:
                colour = (70, 45, 25)
            else:
                shade = 12 * ((x // 16 + y // 16) % 2) + (x * 7 + y * 3) % 5
                colour = (188 + shade, 138 + shade, 78 + shade)
            image.putpixel((x, y), colour)
    return image


def tiles():
    image = Image.new("RGB", (64, 64))
    for y in range(64):
        for x in range(64):
            if x < 12 and y < 12:
                colour = (40, 190, 70)
            elif x % 16 == 0 or y % 16 == 0:
                colour = (60, 70, 90)
            elif (x // 16 + y // 16) % 2:
                colour = (70, 120, 210)
            else:
                colour = (235, 238, 245)
            image.putpixel((x, y), colour)
    return image


def sign():
    image = Image.new("L", (96, 48), 30)
    for y in range(48):
        for x in range(96):
            if x < 16 and y < 16:
                image.putpixel((x, y), 250)
            elif 8 <= y % 16 < 12 and x >= 24:
                image.putpixel((x, y), 90 + x)
    return image


def jpeg(image, **how):
    out = io.BytesIO()
    image.save(out, "JPEG", **how)
    return out.getvalue()


def box():
    faces = [
        ((1, 0, 0), [(0.5, 0, 0.5), (0.5, 0, -0.5), (0.5, 1, -0.5), (0.5, 1, 0.5)]),
        ((-1, 0, 0), [(-0.5, 0, -0.5), (-0.5, 0, 0.5), (-0.5, 1, 0.5), (-0.5, 1, -0.5)]),
        ((0, 1, 0), [(-0.5, 1, 0.5), (0.5, 1, 0.5), (0.5, 1, -0.5), (-0.5, 1, -0.5)]),
        ((0, -1, 0), [(-0.5, 0, -0.5), (0.5, 0, -0.5), (0.5, 0, 0.5), (-0.5, 0, 0.5)]),
        ((0, 0, 1), [(-0.5, 0, 0.5), (0.5, 0, 0.5), (0.5, 1, 0.5), (-0.5, 1, 0.5)]),
        ((0, 0, -1), [(0.5, 0, -0.5), (-0.5, 0, -0.5), (-0.5, 1, -0.5), (0.5, 1, -0.5)]),
    ]
    # Bottom left, bottom right, top right, top left of the picture (v runs down it).
    uvs = [(0, 1), (1, 1), (1, 0), (0, 0)]
    positions, normals, coords, indices = [], [], [], []
    for normal, corners in faces:
        first = len(positions)
        for corner, uv in zip(corners, uvs):
            positions.append(corner)
            normals.append(normal)
            coords.append(uv)
        indices += [first, first + 1, first + 2, first, first + 2, first + 3]
    floats = lambda rows: b"".join(struct.pack("<" + "f" * len(row), *row) for row in rows)
    return [floats(positions), floats(normals), floats(coords), struct.pack("<" + "H" * len(indices), *indices)], len(positions), len(indices)


def gltf(image, extra=b""):
    """The box's JSON and its one buffer: its four streams, then `extra` (a picture)."""
    parts, count, indices = box()
    views, offset = [], 0
    for part in parts + ([extra] if extra else []):
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(part)})
        offset += len(part)
    blob = b"".join(parts) + extra
    blob += b"\0" * (-len(blob) % 4)
    root = {
        "asset": {"version": "2.0", "generator": "fixtures/jpeg/art/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "box"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.8}}],
        "textures": [{"source": 0}],
        "images": [image],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": [-0.5, 0, -0.5], "max": [0.5, 1, 0.5]},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": indices, "type": "SCALAR"},
        ],
    }
    return root, blob


def glb(root, blob):
    text = json.dumps(root, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    body = struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(blob), 0x004E4942) + blob
    return b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body


def write(name, data):
    with open(os.path.join(HERE, name), "wb") as out:
        out.write(data)


write("boards.jpg", jpeg(boards(), quality=90, subsampling="4:2:0"))
inside = jpeg(tiles(), quality=92, subsampling="4:4:4", progressive=True)
write("sign.jpeg", jpeg(sign(), quality=90))

root, blob = gltf({"uri": "boards.jpg"})
root["buffers"][0]["uri"] = "data:application/octet-stream;base64," + base64.b64encode(blob).decode()
write("box.gltf", (json.dumps(root, indent=1) + "\n").encode())

root, blob = gltf({"bufferView": 4, "mimeType": "image/jpeg"}, inside)
write("crate.glb", glb(root, blob))
