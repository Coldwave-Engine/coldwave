"""Writes what the film "Made from text" (docs/site/films/fromtext) is drawn from, out of
the three shape files as they are written (art/lantern.shape.toml, art/fox.shape.toml,
art/rover.shape.toml, never changed here):

  art/stages/NAME.N.shape.toml  the file as it stood at each save on the way: some of the
                                finished file's own lines, in their order, and no other
                                line. The last save is the finished file itself (held
                                below). The engine cooks each as it cooks any model.
  text_NAME.luau                every line of the finished file, and for each tick of the
                                writing which of those lines came with it: what
                                director.luau writes on the screen, so no line shown is
                                typed a second time.
  art/ground.glb, floor.luau    the set's ground: a sheet with hollows that hold water, in
                                the scan of art/earth*.jpg, and its heights for the script.
  art/sky.png, art/veil.png     the deck of cloud over the set, and the shade under the text.

The lantern and the rover are written from the top to the end, a table at a time, and the
lantern is lit by its last line (`glow`). The fox is written as a sculptor works: every part
as a bare solid, then how they run into one another and their paint, then its bones.

Only integers and a fixed hash reach the pictures (no clock): python3 make.py writes the
same bytes each time.
"""

import json
import math
import os
import re
import struct
import tomllib
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.join(HERE, "art")

# What the second pass over the fox adds to a part: how it runs into the others, its paint.
REFINES = {"blend", "round", "color", "material"}


def read(name):
    with open(os.path.join(ART, name + ".shape.toml"), encoding="utf-8") as file:
        return file.read().rstrip("\n").split("\n")


def tables(lines):
    """For each line: the table it is in ("", "material", "bone", "part"), that table's name,
    the key it sets (a list set over some lines is one key), and whether it is a comment or
    blank. A comment and a blank belong to the first line after them that is neither."""
    out, kind, name, key, depth = [], "", "", "", 0
    for line in lines:
        idle = depth == 0 and (line.strip() == "" or line.startswith("#"))
        head = re.match(r"\[(\w+)\.(.+)\]\s*$", line) if depth == 0 else None
        if head:
            kind, name, key = head.group(1), head.group(2).strip('"'), ""
        elif not idle and depth == 0:
            key = re.match(r"(\w+)", line).group(1)
        if not idle and not head:
            depth += line.count("[") - line.count("]")
        out.append((kind, name, key, idle))
    for i in range(len(lines) - 2, -1, -1):
        if out[i][3]:
            out[i] = out[i + 1][:3] + (True,)
    return out


def blocks(lines):
    """The lines a table at a time, as they are written: each table with the comment and the
    blank over it, the lines before the first table on their own."""
    found, last = [], None
    for i, row in enumerate(tables(lines)):
        if (row[0], row[1]) != last or not found:
            last = (row[0], row[1])
            found.append({"kind": row[0], "name": row[1], "lines": []})
        found[-1]["lines"].append(i)
    return found


def straight(lines, last_key=None):
    """A file written from its top to its end, a table at a time, its bones in one go; a
    line that sets `last_key`, the last of all."""
    rows, ticks, held = tables(lines), [], []
    for block in blocks(lines):
        late = [i for i in block["lines"] if last_key and rows[i][2] == last_key]
        held += late
        if ticks and block["kind"] == ticks[-1]["kind"] == "bone":
            ticks[-1]["lines"] += block["lines"]
            continue
        ticks.append(dict(block, lines=[i for i in block["lines"] if i not in late]))
    if held:
        ticks.append({"kind": "last", "name": last_key, "lines": held})
    return ticks


def sculpted(lines):
    """The fox, written as a sculptor works: every part as a bare solid; then, a group of
    parts at a time (a group begins at a comment), how they run together and their paint;
    then the bones, and which part each one moves."""
    rows, ticks, groups, bones, table = tables(lines), [], [], [], None
    for block in blocks(lines):
        if block["kind"] == "bone":
            table = table or block["lines"][0]
            bones += block["lines"]
            continue
        if block["kind"] != "part":
            ticks.append(block)
            continue
        mine = block["lines"]
        bones += [i for i in mine if rows[i][2] == "bone"]
        later = [i for i in mine if rows[i][2] in REFINES]
        if any(lines[i].startswith("#") for i in mine) or not groups:
            groups.append({"kind": "paint", "name": block["name"], "lines": [], "from": mine[0]})
        groups[-1]["lines"] += later
        solid = [i for i in mine if i not in later and rows[i][2] != "bone"]
        # The tufts, two at a time: they are many, and small.
        if block["name"].startswith("tuft") and ticks[-1]["name"].startswith("tuft") and not ticks[-1].get("two"):
            ticks[-1] = dict(ticks[-1], lines=ticks[-1]["lines"] + solid, two=True)
            continue
        ticks.append(dict(block, lines=solid))
    return ticks + groups + [{"kind": "bones", "name": "bones", "lines": sorted(bones), "from": table}]


def stages(name, lines, ticks):
    """Writes the file as it stands after each tick that changes the model, but the last,
    which is the finished file itself; answers what text_NAME.luau says of it."""
    have, out, n = set(), [], 0
    parts = max(i for i, tick in enumerate(ticks))
    for t, tick in enumerate(ticks):
        have |= set(tick["lines"])
        model = ""
        if any(ticks[k]["kind"] == "part" for k in range(t + 1)) and tick["kind"] not in ("material", "bone"):
            kept = [line for i, line in enumerate(lines) if i in have]
            if t == parts or len(have) == len(lines):
                assert kept == lines, name + ": the last stage is not the finished file"
                model = "art/%s.shape.toml" % name
            else:
                n += 1
                model = "art/stages/%s.%02d.shape.toml" % (name, n)
                with open(os.path.join(HERE, model), "w", encoding="utf-8") as file:
                    file.write("\n".join(kept) + "\n")
        # The line it is known by, `[part.NAME]`, which the screen keeps at one height.
        first = tick.get("from", tick["lines"][0])
        while first < len(lines) - 1 and (lines[first].startswith("#") or not lines[first]):
            first += 1
        if tick["kind"] == "last":
            first = max(i for i in range(tick["lines"][0]) if lines[i].startswith("["))
        solids = sum(1 for i in tick["lines"] if tick["kind"] == "part" and lines[i].startswith("[part."))
        out.append({"model": model, "kind": tick["kind"], "name": tick["name"], "head": first + 1, "parts": solids, "add": [i + 1 for i in tick["lines"]]})
    assert len(have) == len(lines), name + ": a line is never written"
    return {"file": name, "lines": lines, "ticks": out}


def loads(files):
    """Lists these models in game.toml, in place of the ones it listed."""
    path = os.path.join(HERE, "game.toml")
    with open(path, encoding="utf-8") as file:
        words = file.read()
    head, rest = words.split("models = [\n", 1)
    rest = rest[rest.index("    # The fox's bones"):]
    rows, row = [], "   "
    for name in files:
        if len(row) + len(name) + 4 > 100:
            rows.append(row)
            row = "   "
        row += ' "%s",' % name
    with open(path, "w", encoding="utf-8") as file:
        file.write(head + "models = [\n" + "\n".join(rows + [row]) + "\n" + rest)


def bones(lines):
    """A file's bones as the cook makes them: name and parent; `mirror = "x"` makes a `.l`
    bone's `.r` twin, under its parent's twin where that has one."""
    found, rows = {}, tables(lines)
    for line, (kind, name, key, idle) in zip(lines, rows):
        if kind == "bone" and not idle:
            bone = found.setdefault(name, {"parent": "", "mirror": ""})
            if key in ("parent", "mirror"):
                bone[key] = line.split("=", 1)[1].strip().strip('"')

    def twin(name):
        if name not in found or found[name]["mirror"] != "x":
            return name
        return name[:-1] + ("R" if name[-1] == "L" else "r")

    out = []
    for name, bone in found.items():
        out.append({"name": name, "parent": bone["parent"]})
        if twin(name) != name:
            out.append({"name": twin(name), "parent": twin(bone["parent"])})
    return out


def luau(value, depth=0):
    """A value as Luau source: a table of plain data."""
    pad = "\t" * depth
    if isinstance(value, dict):
        inner = "".join("%s\t%s = %s,\n" % (pad, key, luau(v, depth + 1)) for key, v in value.items())
        return "{\n" + inner + pad + "}"
    if isinstance(value, list):
        if value and all(isinstance(v, int) for v in value):
            return "{ " + ", ".join(str(v) for v in value) + " }"
        return "{\n" + "".join("%s\t%s,\n" % (pad, luau(v, depth + 1)) for v in value) + pad + "}"
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=True)
    return str(value)


# ---- the set: its ground, its sky, the shade under the text ----

SIZE, BASE, WATER = 128.0, 0.4, 0.384
# Hollows made where the picture wants standing water: x, z, half its length, half its
# width, which way its length runs (degrees from +x towards +z), how deep.
POOLS = [
    (0.62, 0.42, 0.42, 0.27, 58, 0.05),
    (2.75, -0.62, 1.05, 0.26, -8, 0.05),
    (-1.55, -0.85, 0.95, 0.24, 6, 0.05),
    (-2.3, 1.1, 0.7, 0.3, 30, 0.05),
    (0.2, -4.1, 1.9, 0.42, 4, 0.07),
    (5.2, -4.6, 1.6, 0.5, -12, 0.07),
    (-4.4, -4.9, 1.7, 0.45, 10, 0.07),
]


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF)


def png(name, width, height, kind, rows):
    """An 8-bit PNG: `kind` 2 is RGB, 6 RGBA."""
    data = b"".join(b"\0" + row for row in rows)
    out = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, kind, 0, 0, 0))
    out += chunk(b"IDAT", zlib.compress(data, 9)) + chunk(b"IEND", b"")
    with open(os.path.join(ART, name), "wb") as file:
        file.write(out)


def hashed(i, j, seed):
    """0 to 1 from two whole numbers, by integer sums alone."""
    n = (i * 374761393 + j * 668265263 + seed * 2147483647) & 0xFFFFFFFF
    n = ((n ^ (n >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((n ^ (n >> 16)) & 0xFFFF) / 65535.0


def noise(x, y, seed):
    """Smooth noise, 0 to 1."""
    i, j = math.floor(x), math.floor(y)
    fx, fy = x - i, y - j
    fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
    a, b, c, d = hashed(i, j, seed), hashed(i + 1, j, seed), hashed(i, j + 1, seed), hashed(i + 1, j + 1, seed)
    top = a + (b - a) * fx
    low = c + (d - c) * fx
    return top + (low - top) * fy


def rolling(x, y, seed, octaves=4):
    total, size, weight = 0.0, 1.0, 0.0
    for o in range(octaves):
        total += noise(x * size, y * size, seed + o) / size
        weight += 1 / size
        size *= 2
    return total / weight


def step(a, b, x):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t * t * (3 - 2 * t)


def height(x, z):
    """The set's ground in metres: all but flat in the middle, where the models stand, with
    hollows a few centimetres deep that hold water; long swells further out, which a rover
    rides over; low mounds from 20 m, which stand pale in the haze."""
    far = math.hypot(x, z)
    h = BASE + 0.022 * (rolling(x / 0.9 + 3.3, z / 0.9 + 8.1, 41, 2) - 0.5)
    for px, pz, long, wide, way, deep in POOLS:
        c, s = math.cos(math.radians(way)), math.sin(math.radians(way))
        u, v = ((x - px) * c + (z - pz) * s) / long, ((z - pz) * c - (x - px) * s) / wide
        ragged = 0.55 * (noise(x * 3.1 + 1.7, z * 3.1 + 5.2, 51) - 0.5)
        h -= deep * (1 - step(0.35, 1.25, math.sqrt(u * u + v * v) + ragged))
    h -= 0.11 * max(0.0, 0.47 - rolling(x / 5.2 + 7.3, z / 2.4 + 3.1, 11, 3)) * step(5.5, 9, far)
    h += 0.15 * (2 * rolling(x / 7 + 2.4, z / 7 + 9.2, 21, 3) - 1) * step(5, 12, far) * step(0, 6, abs(z + 2.6) + 0.2 * abs(x))
    return h + 6.5 * max(0.0, rolling(x / 26 + 5.1, z / 26 + 1.7, 31) - 0.46) * step(20, 46, far)


def ground():
    """art/ground.glb: a sheet of 256 by 256 squares, 7 cm each at the middle and larger
    further out, in the scan of art/earth*.jpg; what lies under WATER is raised to it, a
    flat sheet that wet.wgsl draws as water. And floor.luau: its heights where the models
    stand and drive, in millimetres."""
    side = 257
    warp = [9 * u + 55 * u * u * u for u in ((k - 128) / 128 for k in range(side))]
    tall = [[max(WATER, height(x, z)) for x in warp] for z in warp]
    points, normals, uvs, faces = bytearray(), bytearray(), bytearray(), bytearray()
    lo, hi = 1e9, -1e9
    for j, z in enumerate(warp):
        for i, x in enumerate(warp):
            y = tall[j][i]
            lo, hi = min(lo, y), max(hi, y)
            a, b = max(0, i - 1), min(side - 1, i + 1)
            c, d = max(0, j - 1), min(side - 1, j + 1)
            nx, nz = -(tall[j][b] - tall[j][a]) / (warp[b] - warp[a]), -(tall[d][i] - tall[c][i]) / (warp[d] - warp[c])
            long = math.sqrt(nx * nx + nz * nz + 1)
            points += struct.pack("<3f", x, y, z)
            normals += struct.pack("<3f", nx / long, 1 / long, nz / long)
            uvs += struct.pack("<2f", x / 2.2, z / 2.2)
    for j in range(side - 1):
        for i in range(side - 1):
            a = j * side + i
            faces += struct.pack("<6I", a, a + side, a + 1, a + 1, a + side, a + side + 1)
    pictures = [open(os.path.join(ART, name), "rb").read() for name in ("earth.jpg", "earth_n.jpg", "earth_s.jpg")]
    blob, views = b"", []
    for data in [bytes(points), bytes(normals), bytes(uvs), bytes(faces)] + pictures:
        blob += b"\0" * (-len(blob) % 4)
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob += data
    blob += b"\0" * (-len(blob) % 4)
    count = side * side
    made = {
        "asset": {"version": "2.0", "generator": "fromtext/make.py"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": "ground"}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
        "materials": [{"name": "earth", "normalTexture": {"index": 1}, "occlusionTexture": {"index": 2},
                       "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicRoughnessTexture": {"index": 2}, "metallicFactor": 0}}],
        "textures": [{"source": k, "sampler": 0} for k in range(3)],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
        "images": [{"bufferView": 4 + k, "mimeType": "image/jpeg"} for k in range(3)],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": count, "type": "VEC3", "min": [warp[0], lo, warp[0]], "max": [warp[-1], hi, warp[-1]]},
            {"bufferView": 1, "componentType": 5126, "count": count, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": count, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5125, "count": len(faces) // 4, "type": "SCALAR"},
        ],
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(made, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    with open(os.path.join(ART, "ground.glb"), "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
        file.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
    with open(os.path.join(HERE, "floor.luau"), "w", encoding="utf-8") as file:
        file.write("-- Written by make.py: heights in millimetres, a row a line along x. `floor`: the set's, a\n")
        file.write("-- quarter of a metre apart, from x -14 and z -10. `lane`: where the carrier drives, the\n")
        file.write("-- stones that scene.toml lays there in it, 4 cm apart, from x 0 and z -2.4. Not edited.\n")
        file.write("return {\n\tfloor = {\n")
        for j in range(57):
            row = (round(1000 * max(WATER, height(i / 4 - 14, j / 4 - 10))) for i in range(85))
            file.write("\t\t{ " + ", ".join(str(v) for v in row) + " },\n")
        file.write("\t},\n\tlane = {\n")
        for row in lane():
            file.write("\t\t{ " + ", ".join(str(round(1000 * v)) for v in row) + " },\n")
        file.write("\t},\n}\n")
    print("ground: %.2f to %.2f m" % (lo, hi))


def corners(path):
    """A model's corners and triangles, from a .glb of one mesh."""
    data = open(path, "rb").read()
    long = struct.unpack_from("<I", data, 12)[0]
    made, blob = json.loads(data[20:20 + long]), data[28 + long:]
    points, faces = [], []
    for part in made["meshes"][0]["primitives"]:
        def read_as(accessor, wide, kinds):
            seen = made["accessors"][accessor]
            view = made["bufferViews"][seen["bufferView"]]
            code, size = kinds[seen["componentType"]]
            at = view.get("byteOffset", 0) + seen.get("byteOffset", 0)
            step = view.get("byteStride", size * wide)
            return [struct.unpack_from("<%d%s" % (wide, code), blob, at + k * step) for k in range(seen["count"])]
        base = len(points)
        points += read_as(part["attributes"]["POSITION"], 3, {5126: ("f", 4)})
        index = [base + v[0] for v in read_as(part["indices"], 1, {5123: ("H", 2), 5125: ("I", 4)})]
        faces += [index[k:k + 3] for k in range(0, len(index), 3)]
    return points, faces


def lane():
    """The heights under the carrier's wheels: the ground's, and over it the tops of the
    stones that scene.toml names lane1, lane2 and so on."""
    wide, deep, apart, x0, z0 = 121, 54, 0.04, 0.0, -2.4
    rows = [[max(WATER, height(x0 + i * apart, z0 + j * apart)) for i in range(wide)] for j in range(deep)]
    with open(os.path.join(HERE, "scene.toml"), "rb") as file:
        scene = tomllib.load(file)
    for name, thing in scene.items():
        if not name.startswith("lane"):
            continue
        at = thing["Transform"]
        turn = math.radians(at.get("turn", {}).get("y", 0))
        c, s = math.cos(turn), math.sin(turn)
        points, faces = corners(os.path.join(HERE, thing["Mesh"]["file"]))
        put = []
        for x, y, z in points:
            x, y, z = x * at.get("sx", 1), y * at.get("sy", 1), z * at.get("sz", 1)
            put.append(((at["x"] + x * c + z * s - x0) / apart, at["y"] + y, (at["z"] - x * s + z * c - z0) / apart))
        for face in faces:
            (ax, ay, az), (bx, by, bz), (cx, cy, cz) = (put[k] for k in face)
            whole = (bx - ax) * (cz - az) - (cx - ax) * (bz - az)
            if abs(whole) < 1e-9:
                continue
            for j in range(max(0, math.ceil(min(az, bz, cz))), min(deep - 1, math.floor(max(az, bz, cz))) + 1):
                for i in range(max(0, math.ceil(min(ax, bx, cx))), min(wide - 1, math.floor(max(ax, bx, cx))) + 1):
                    v = ((i - ax) * (cz - az) - (cx - ax) * (j - az)) / whole
                    w = ((bx - ax) * (j - az) - (i - ax) * (bz - az)) / whole
                    if v >= 0 and w >= 0 and v + w <= 1:
                        rows[j][i] = max(rows[j][i], ay + v * (by - ay) + w * (cy - ay))
    return rows


def coded(light):
    """Linear light, 0 to 1, as sRGB from 0 to 255."""
    light = min(1.0, max(0.0, light))
    return 255 * (12.92 * light if light <= 0.0031308 else 1.055 * light ** (1 / 2.4) - 0.055)


def sky(width=1024, tall=512):
    """art/sky.png, the sky all round (+x at the middle, -z a quarter of the way in, y up):
    a deck of cloud a while before dusk, palest low down behind the set, darker overhead,
    and dark under the horizon, so what faces the ground is in shade. Each pixel is moved
    by less than a level, so its slow gradients show no bands."""
    rows = []
    for j in range(tall):
        up = math.pi * (0.5 - (j + 0.5) / tall)
        y, flat = math.sin(up), math.cos(up)
        high = math.degrees(up)
        row = bytearray()
        for i in range(width):
            round_ = 2 * math.pi * ((i + 0.5) / width - 0.5)
            x, z = flat * math.cos(round_), flat * math.sin(round_)
            # How near the pale side: behind the set (-z), a little to the right.
            towards = 0.5 + 0.5 * (0.30 * x - 0.954 * z) / max(flat, 1e-6)
            low = 0.24 + 0.17 * towards * towards
            light = low + (0.105 - low) * step(2, 52, high)
            if high > 1:
                deck = rolling(x / (y + 0.13) * 0.9 + 11, z / (y + 0.13) * 0.9 + 4, 61, 4) - 0.5
                light *= 1 + 0.55 * deck * step(3, 22, high)
            light += (0.012 - light) * step(-3, -26, high) if high < 0 else 0
            warm = 0.5 * towards * (1 - step(0, 16, abs(high)))
            grain = hashed(i, j, 71) - 0.5
            for tint in (0.93 + 0.05 * warm, 1.0, 1.10 - 0.07 * warm):
                row.append(min(255, max(0, round(coded(light * tint) + grain))))
        rows.append(bytes(row))
    png("sky.png", width, tall, 2, rows)


def veil(width=1470, tall=1080):
    """art/veil.png: the shade under the text, whole at the left and gone by the right, at
    the size it is shown. Each pixel is a level or two off, so that its slow gradient shows
    no bands, on the screen or in a film."""
    rows = []
    for j in range(tall):
        row = bytearray()
        for i in range(width):
            shade = 255 * (1 - step(0.38, 1.0, (i + 0.5) / width))
            grain = hashed(i, j, 81) + hashed(i, j, 82) - 1
            tone = round(1.4 * grain)
            row += bytes((9 + tone, 12 + tone, 16 + tone, min(255, max(0, round(shade + 2.4 * grain * (shade > 0.5))))))
        rows.append(bytes(row))
    png("veil.png", width, tall, 6, rows)


def main():
    models = {}
    os.makedirs(os.path.join(ART, "stages"), exist_ok=True)
    for old in sorted(os.listdir(os.path.join(ART, "stages"))):
        os.remove(os.path.join(ART, "stages", old))
    for name, order in (("lantern", lambda lines: straight(lines, "glow")), ("fox", sculpted), ("rover", straight)):
        lines = read(name)
        wide = [line for line in lines if len(line) > 36]
        assert not wide, "%s: a line over 36 columns is cut on the screen: %s" % (name, wide[0])
        models[name] = stages(name, lines, order(lines))
        models[name]["bones"] = bones(lines)
        with open(os.path.join(HERE, "text_%s.luau" % name), "w", encoding="utf-8") as file:
            file.write("-- Written by make.py from art/%s.shape.toml: its lines as they are, and which of\n" % name)
            file.write("-- them came with each tick on the way (line numbers of the finished file). Not edited.\n")
            file.write("return " + luau(models[name]) + "\n")
    loads(sorted("art/stages/" + name for name in os.listdir(os.path.join(HERE, "art/stages"))) + ["art/%s.shape.toml" % name for name in models])
    for name, model in models.items():
        cooks = sum(1 for tick in model["ticks"] if tick["model"])
        print(name, len(model["lines"]), "lines in", len(model["ticks"]), "ticks,", cooks, "cooks,", len(model["bones"]), "bones")
    ground()
    sky()
    veil()


if __name__ == "__main__":
    main()
