#!/usr/bin/env python3
"""A Coldwave 3D scene from an exported glTF level (.glb or .gltf).

    python3 -I gltf_scene.py LEVEL.glb OUT_DIR [--scene-file NAME] [--no-project]

For engines whose levels cannot be read as text (Unreal's .umap): export the level as
glTF from the editor, then this writes a scene with the level as one `Mesh` thing, a
thing for each light (KHR_lights_punctual) and camera in the file, and an empty marker
thing for each node with no mesh (a PlayerStart, a spawn point, a trigger's place), so
scripts can `find` them. glTF is right-handed, y up, metres: Coldwave's own axes, so
places and turns carry over as they are. Standard library only; deterministic.
"""
import argparse
import json
import math
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import coldwave_scene as cw  # noqa: E402
from coldwave_scene import tidy  # noqa: E402


def read_gltf(path):
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] == b"glTF":
        length = struct.unpack("<I", data[12:16])[0]
        if data[16:20] != b"JSON":
            raise SystemExit("gltf_scene: %s has no JSON chunk" % path)
        return json.loads(data[20:20 + length].decode("utf-8"))
    return json.loads(data.decode("utf-8"))


def write_model(src, dst, doc):
    """Copy the level without what Coldwave's model reader refuses: lights and cameras
    (they become things of the scene instead)."""
    doc = json.loads(json.dumps(doc))
    for key in ("extensionsUsed", "extensionsRequired"):
        if key in doc:
            doc[key] = [e for e in doc[key] if e != "KHR_lights_punctual"]
            if not doc[key]:
                del doc[key]
    exts = doc.get("extensions", {})
    exts.pop("KHR_lights_punctual", None)
    if not exts:
        doc.pop("extensions", None)
    doc.pop("cameras", None)
    for n in doc.get("nodes", []):
        n.pop("camera", None)
        ne = n.get("extensions", {})
        ne.pop("KHR_lights_punctual", None)
        if not ne:
            n.pop("extensions", None)
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    with open(src, "rb") as f:
        data = f.read()
    text = json.dumps(doc, separators=(",", ":"), sort_keys=True).encode("utf-8")
    if data[:4] == b"glTF":
        old = struct.unpack("<I", data[12:16])[0]
        rest = data[20 + old:]
        text += b" " * ((4 - len(text) % 4) % 4)
        body = struct.pack("<I", len(text)) + b"JSON" + text + rest
        out = b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body
    else:
        out = text
    with open(dst, "wb") as f:
        f.write(out)


def matrix_trs(m):
    # Column-major 4x4.
    cols = [m[0:3], m[4:7], m[8:11]]
    s = [math.sqrt(sum(v * v for v in c)) or 1.0 for c in cols]
    rows = [[cols[c][r] / s[c] for c in range(3)] for r in range(3)]
    return list(m[12:15]), list(cw.quat_from_basis(rows)), s


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("level")
    ap.add_argument("out")
    ap.add_argument("--scene-file", default="scene.toml")
    ap.add_argument("--no-project", action="store_true")
    args = ap.parse_args(argv)
    doc = read_gltf(args.level)
    port = cw.Port("gltf", os.path.dirname(os.path.abspath(args.level)), space="3d")
    rel = os.path.basename(args.level)
    level = port.add(os.path.splitext(rel)[0], rel)
    level.set("Transform", x=0, y=0, z=0).set("Mesh", file="models/" + rel)
    write_model(os.path.abspath(args.level), os.path.join(args.out, "models", rel), doc)
    if rel.lower().endswith(".gltf"):
        port.note(rel, "a .gltf names .bin and picture files beside it", "copy them into OUT/models too, or export .glb")
    lights = (doc.get("extensions", {}).get("KHR_lights_punctual", {}) or {}).get("lights", [])
    nodes = doc.get("nodes", [])
    parents = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parents[c] = i

    def world(i):
        n = nodes[i]
        if "matrix" in n:
            t, q, s = matrix_trs(n["matrix"])
        else:
            t, q, s = n.get("translation", [0, 0, 0]), n.get("rotation", [0, 0, 0, 1]), n.get("scale", [1, 1, 1])
        if i in parents:
            pt, pq, ps = world(parents[i])
            r = cw.quat_rotate(pq, (t[0] * ps[0], t[1] * ps[1], t[2] * ps[2]))
            return [pt[0] + r[0], pt[1] + r[1], pt[2] + r[2]], list(cw.quat_mul(pq, q)), [ps[k] * s[k] for k in range(3)]
        return list(t), list(q), list(s)

    for i, n in enumerate(nodes):
        if "mesh" in n:
            continue
        name = n.get("name") or "node%d" % i
        light = (n.get("extensions", {}).get("KHR_lights_punctual") or {}).get("light")
        cam = n.get("camera")
        t, q, s = world(i)
        thing = port.add(name, "%s:node %d" % (rel, i))
        fields = {"x": tidy(t[0]), "y": tidy(t[1]), "z": tidy(t[2])}
        if any(abs(v) > 1e-7 for v in q[:3]):
            fields.update(qx=tidy(q[0]), qy=tidy(q[1]), qz=tidy(q[2]), qw=tidy(q[3]))
        thing.set("Transform", **fields)
        if light is not None and light < len(lights):
            L = lights[light]
            kind = {"directional": "sun", "point": "point", "spot": "spot"}.get(L.get("type"), "point")
            col = cw.color_from_floats(*(L.get("color") or [1, 1, 1])[:3])
            energy = L.get("intensity", 1)
            if kind == "sun" and energy > 20:
                energy = energy / 683.0  # lux from an exporter that wrote watts times 683
            f = {"kind": kind, "color": col, "energy": tidy(energy)}
            if kind != "sun":
                f["range"] = tidy(L.get("range", 10))
            if kind == "spot":
                spot = L.get("spot", {})
                f["inner"] = tidy(math.degrees(spot.get("innerConeAngle", 0)))
                f["outer"] = tidy(math.degrees(spot.get("outerConeAngle", math.pi / 4)))
            thing.set("Light", **f)
            port.note(thing.source, "light '%s': glTF intensities are physical units" % name, "tune Light.energy by eye against the original")
        elif cam is not None:
            c = doc.get("cameras", [])[cam]
            persp = c.get("perspective", {})
            thing.set("Camera", fov=tidy(math.degrees(persp.get("yfov", 1.0))), near=tidy(persp.get("znear", 0.1)),
                      far=tidy(persp.get("zfar", 0) or 0))
    if not any(t.has("Camera") for t in port.things):
        cam = port.add("camera", rel)
        cam.set("Transform", x=0, y=2, z=8).set("Camera", fov=60)
        port.note(rel, "no camera in the file: one was added at (0, 2, 8)", "place it as the original's player sees")
    if not any(t.has("Light") for t in port.things):
        sun = port.add("sun", rel)
        sun.set("Transform", x=0, y=10, z=0, qx=-0.5, qy=0, qz=0, qw=0.866).set("Light", kind="sun", energy=3)
        port.note(rel, "no light in the file: a sun was added", "match the original's lighting")
    report = port.write(args.out, args.scene_file, project=not args.no_project,
                        header="Built from the glTF export %s by gltf_scene.py. Edit freely." % rel)
    print(cw.summary(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
