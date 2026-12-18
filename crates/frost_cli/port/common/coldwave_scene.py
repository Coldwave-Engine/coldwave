"""Coldwave scene and project writer shared by the port converters.

Standard library only, deterministic: the same input writes the same bytes. A converter
builds a `Port` (things, their components, project settings, notes about what it could
not convert) and calls `Port.write(out_dir)`, which writes `scene.toml` (or the name it
was given), `game.toml` when asked, and `port-report.json` with the counts.
"""
import json
import math
import os
import re
import shutil
import struct

VERSION = 1


class Color(int):
    """A whole number written as 0xRRGGBB."""


class Float(float):
    """A number that must stay a float when declared (`0.0`, not `0`)."""


def color_from_floats(r, g, b):
    def byte(v):
        return max(0, min(255, int(round(float(v) * 255))))
    return Color((byte(r) << 16) | (byte(g) << 8) | byte(b))


def num(v, default=0.0):
    """A float from a parsed scalar, or `default` when it is not a number."""
    try:
        f = float(v)
    except (TypeError, ValueError):
        return default
    return f if math.isfinite(f) else default


def tidy(v):
    """Round away float noise so the written scene reads like a person wrote it."""
    v = round(float(v), 4)
    if v == 0:
        return 0
    if v == int(v) and abs(v) < 1e15:
        return int(v)
    return v


def toml_key(name):
    if re.fullmatch(r"[A-Za-z0-9_-]+", name):
        return name
    return toml_string(name)


def toml_string(s):
    out = ['"']
    for ch in s:
        if ch == '"':
            out.append('\\"')
        elif ch == "\\":
            out.append("\\\\")
        elif ch == "\n":
            out.append("\\n")
        elif ord(ch) < 0x20 or ord(ch) == 0x7F:
            out.append("\\u%04x" % ord(ch))
        else:
            out.append(ch)
    out.append('"')
    return "".join(out)


def toml_value(v, keep_float=False):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, Color):
        return "0x%06x" % (int(v) & 0xFFFFFF)
    if isinstance(v, int):
        return str(v)
    if isinstance(v, float):
        t = tidy(v)
        if isinstance(t, int):
            return "%d.0" % t if keep_float or isinstance(v, Float) else str(t)
        return repr(t)
    if isinstance(v, str):
        return toml_string(v)
    if isinstance(v, (list, tuple)):
        return "[" + ", ".join(toml_value(x, keep_float) for x in v) + "]"
    if isinstance(v, dict):
        return inline_table(v, keep_float)
    raise TypeError("cannot write %r" % (v,))


def inline_table(d, keep_float=False):
    if not d:
        return "{}"
    return "{ " + ", ".join("%s = %s" % (toml_key(k), toml_value(v, keep_float)) for k, v in d.items()) + " }"


def png_size(path):
    """Width and height of a PNG from its header, or None."""
    try:
        with open(path, "rb") as f:
            head = f.read(24)
    except OSError:
        return None
    if len(head) < 24 or head[:8] != b"\x89PNG\r\n\x1a\n" or head[12:16] != b"IHDR":
        return None
    return struct.unpack(">II", head[16:24])


def safe_name(name):
    name = " ".join(str(name).split())
    return name or "thing"


# Quaternions as (x, y, z, w).
def quat_mul(a, b):
    ax, ay, az, aw = a
    bx, by, bz, bw = b
    return (
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    )


def quat_rotate(q, v):
    x, y, z, w = q
    vx, vy, vz = v
    # v + 2w(q x v) + 2 q x (q x v)
    cx, cy, cz = y * vz - z * vy, z * vx - x * vz, x * vy - y * vx
    cx2, cy2, cz2 = y * cz - z * cy, z * cx - x * cz, x * cy - y * cx
    return (vx + 2 * (w * cx + cx2), vy + 2 * (w * cy + cy2), vz + 2 * (w * cz + cz2))


def quat_from_basis(m):
    """Unit quaternion from a 3x3 rotation matrix given as rows (scale removed)."""
    (m00, m01, m02), (m10, m11, m12), (m20, m21, m22) = m
    t = m00 + m11 + m22
    if t > 0:
        s = math.sqrt(t + 1.0) * 2
        q = ((m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s)
    elif m00 > m11 and m00 > m22:
        s = math.sqrt(1.0 + m00 - m11 - m22) * 2
        q = (0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s)
    elif m11 > m22:
        s = math.sqrt(1.0 + m11 - m00 - m22) * 2
        q = ((m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s)
    else:
        s = math.sqrt(1.0 + m22 - m00 - m11) * 2
        q = ((m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s)
    n = math.sqrt(sum(c * c for c in q)) or 1.0
    q = tuple(c / n for c in q)
    return q if q[3] >= 0 else tuple(-c for c in q)


def z_angle(q):
    """The turn about z, in degrees anticlockwise, of a quaternion."""
    x, y, z, w = q
    return math.degrees(math.atan2(2 * (w * z + x * y), 1 - 2 * (y * y + z * z)))


class Thing:
    def __init__(self, name, source=""):
        self.name = name
        self.source = source
        self.components = {}
        self.parent = None
        self.comment = ""

    def set(self, component, **fields):
        self.components.setdefault(component, {}).update(fields)
        return self

    def has(self, component):
        return component in self.components


class Port:
    """What one conversion made: things, project settings and notes."""

    def __init__(self, engine, source_root, space="2d"):
        self.engine = engine
        self.source_root = source_root
        self.space = space
        self.things = []
        self.by_name = {}
        self.notes = []  # (source, what was not converted, what to do)
        self.components = {}  # custom component -> {field: default}
        self.component_sources = {}
        self.window = {}
        self.title = ""
        self.actions = []
        self.keys = {}
        self.pointer = None
        self.assets = {}  # path in the game -> absolute source path
        self.sounds = []
        self.images = []
        self.models = []
        self.gravity = None
        self.physics = False
        # A `frost` older than r290 knows only the basic key names; --basic-keys drops the rest.
        self.basic_keys = False

    # Things
    def add(self, name, source=""):
        base = safe_name(name)
        unique = base
        n = 2
        while unique in self.by_name:
            unique = "%s#%d" % (base, n)
            n += 1
        thing = Thing(unique, source)
        self.things.append(thing)
        self.by_name[unique] = thing
        return thing

    def note(self, source, what, todo=""):
        entry = (source, what, todo)
        if entry not in self.notes:
            self.notes.append(entry)

    def declare(self, component, fields, source=""):
        known = self.components.setdefault(component, {})
        for k, v in fields.items():
            known.setdefault(k, v)
        if source:
            self.component_sources.setdefault(component, source)

    def asset(self, game_path, source_path):
        game_path = game_path.replace(os.sep, "/").lstrip("/")
        self.assets[game_path] = source_path
        return game_path

    # Counting
    def counts(self):
        c = {
            "things": len(self.things),
            "transforms": 0,
            "sprites": 0,
            "rects": 0,
            "texts": 0,
            "tilemaps": 0,
            "meshes": 0,
            "lights": 0,
            "cameras": 0,
            "colliders": 0,
            "bodies": 0,
            "movers": 0,
            "parented": 0,
            "tagged": 0,
            "script_components": 0,
            "not_converted": len(self.notes),
        }
        names = {
            "Transform": "transforms",
            "Sprite": "sprites",
            "Rect": "rects",
            "Text": "texts",
            "Tilemap": "tilemaps",
            "TileCollider": "colliders",
            "Mesh": "meshes",
            "Light": "lights",
            "Camera": "cameras",
            "Collider": "colliders",
            "Body": "bodies",
            "Mover": "movers",
            "Tags": "tagged",
        }
        for t in self.things:
            for comp in t.components:
                if comp in names:
                    c[names[comp]] += 1
                elif comp in self.components:
                    c["script_components"] += 1
            if t.parent:
                c["parented"] += 1
        return c

    # Writing
    def scene_text(self, header):
        lines = ["# " + l if l else "#" for l in header.splitlines()]
        lines.append("")
        for t in self.things:
            if t.comment:
                lines.append("# " + t.comment)
            lines.append("[%s]" % toml_key(t.name))
            comps = dict(t.components)
            if t.parent:
                comps = dict(comps)
                comps["Parent"] = {"of": t.parent}
            order = ["Transform", "Parent", "Rotation", "Scale", "Pivot", "Sprite", "Slice", "Rect", "Text",
                     "Tint", "Opacity", "Tilemap", "Mesh", "Light", "Camera", "Body", "Mover", "Collider", "TileCollider", "Tags"]
            keys = [k for k in order if k in comps] + sorted(k for k in comps if k not in order)
            for k in keys:
                lines.append("%s = %s" % (toml_key(k), inline_table(comps[k])))
            lines.append("")
        return "\n".join(lines).rstrip("\n") + "\n"

    def project_text(self, scene_file, header):
        out = ["# " + l if l else "#" for l in header.splitlines()]
        if self.title:
            out.append("title = %s" % toml_string(self.title))
        out.append("scene = %s" % toml_string(scene_file))
        if self.space != "2d":
            out.append('space = "%s"' % self.space)
        out.append("scripts = []")
        for key, items in (("images", self.images), ("models", self.models), ("sounds", self.sounds)):
            if items:
                out.append("%s = %s" % (key, toml_value(sorted(set(items)))))
        out.append("")
        if self.window:
            out.append("[window]")
            for k in ("size", "background", "filter"):
                if k in self.window:
                    out.append("%s = %s" % (k, toml_value(self.window[k])))
            out.append("")
        if self.physics or self.gravity is not None:
            out.append("[physics]")
            if self.gravity is not None:
                out.append("gravity = %s" % toml_value([tidy(g) for g in self.gravity]))
            out.append("")
        if self.components:
            out.append("# One component for each script the source attached, with the values it was given.")
            out.append("[components]")
            for name in sorted(self.components):
                src = self.component_sources.get(name)
                if src:
                    out.append("# from %s" % src)
                out.append("%s = %s" % (toml_key(name), inline_table(self.components[name], keep_float=True)))
            out.append("")
        if self.actions:
            out.append("[input]")
            out.append("actions = %s" % toml_value(self.actions))
            if self.pointer:
                out.append("pointer = %s" % inline_table(self.pointer))
            out.append("")
            bound = [a for a in self.actions if self.keys.get(a)]
            if bound:
                out.append("[input.keys]")
                for a in bound:
                    out.append("%s = %s" % (toml_key(a), toml_value(self.keys[a])))
                out.append("")
        return "\n".join(out).rstrip("\n") + "\n"

    def drop_extended_keys(self):
        def ok(b):
            if isinstance(b, dict):
                return all(ok(v) for k, v in b.items() if k in ("key", "negative", "positive"))
            return b in BASIC_KEYS
        for action in list(self.keys):
            items = self.keys[action] if isinstance(self.keys[action], list) else [self.keys[action]]
            kept = [b for b in items if ok(b)]
            if len(kept) != len(items):
                self.note("input", "keys of '%s' this frost does not name were left out" % action, "bind them on a newer frost")
            if not kept:
                del self.keys[action]
            else:
                self.keys[action] = kept if len(kept) > 1 else kept[0]

    def fit_movers(self):
        """A Mover walks on an upright capsule (E1106): make its collider one, the same size."""
        for t in self.things:
            c = t.components.get("Collider")
            if not t.has("Mover") or c is None:
                continue
            w = c.get("w", 16)
            h = c.get("h", w)
            if c.get("shape") == "capsule" and h > w:
                continue
            if h <= w:
                h, w = w + 1, w if h >= w else h
                w = min(w, h - 1)
            new = {"shape": "capsule", "w": tidy(w), "h": tidy(h)}
            if "d" in c:
                new["d"] = tidy(w)
            for k in ("layer", "mask", "sensor"):
                if k in c:
                    new[k] = c[k]
            self.note(t.source, "'%s' walks (a Mover): its %s collider became an upright capsule %s by %s" % (
                t.name, c.get("shape", "box"), new["w"], new["h"]), "check it still fits the picture")
            t.components["Collider"] = new

    def write(self, out_dir, scene_file="scene.toml", project=True, copy_assets=True, header=""):
        os.makedirs(out_dir, exist_ok=True)
        if self.basic_keys:
            self.drop_extended_keys()
        self.fit_movers()
        head = header or "Converted from %s by the port-from-%s skill. Edit freely; run the converter again\nonly into a fresh folder." % (
            self.engine.capitalize(), self.engine)
        scene_path = os.path.join(out_dir, scene_file)
        os.makedirs(os.path.dirname(scene_path) or out_dir, exist_ok=True)
        with open(scene_path, "w", encoding="utf-8", newline="\n") as f:
            f.write(self.scene_text(head))
        if project:
            with open(os.path.join(out_dir, "game.toml"), "w", encoding="utf-8", newline="\n") as f:
                f.write(self.project_text(scene_file, head))
        copied = []
        if copy_assets:
            for game_path in sorted(self.assets):
                src = self.assets[game_path]
                dst = os.path.join(out_dir, *game_path.split("/"))
                if os.path.isfile(src):
                    os.makedirs(os.path.dirname(dst), exist_ok=True)
                    shutil.copyfile(src, dst)
                    copied.append(game_path)
        report = {
            "engine": self.engine,
            "converter": VERSION,
            "scene": scene_file,
            "space": self.space,
            "counts": self.counts(),
            "assets_copied": copied,
            "not_converted": [{"source": s, "what": w, "todo": t} for s, w, t in self.notes],
        }
        with open(os.path.join(out_dir, "port-report.json"), "w", encoding="utf-8", newline="\n") as f:
            json.dump(report, f, indent=1, sort_keys=True)
            f.write("\n")
        return report


def summary(report):
    c = report["counts"]
    parts = ["%s %d" % (k, c[k]) for k in ("things", "transforms", "sprites", "texts", "tilemaps", "meshes", "lights",
                                            "cameras", "colliders", "bodies", "movers", "script_components")
             if c.get(k)]
    lines = ["converted: " + (", ".join(parts) or "nothing")]
    if report["not_converted"]:
        lines.append("not converted (%d), see port-report.json:" % len(report["not_converted"]))
        for n in report["not_converted"][:12]:
            lines.append("  %s: %s" % (n["source"], n["what"]))
        if len(report["not_converted"]) > 12:
            lines.append("  ...")
    return "\n".join(lines)


# Key names: a source engine's name for a key, folded, to Coldwave's.
_KEYS = {
    "space": "Space", "return": "Enter", "enter": "Enter", "tab": "Tab", "escape": "Escape", "esc": "Escape",
    "left": "Left", "right": "Right", "up": "Up", "down": "Down",
    "leftarrow": "Left", "rightarrow": "Right", "uparrow": "Up", "downarrow": "Down",
    "backspace": "Backspace", "delete": "Delete", "insert": "Insert", "home": "Home", "end": "End",
    "pageup": "PageUp", "pagedown": "PageDown",
    "leftshift": "ShiftLeft", "rightshift": "ShiftRight", "shift": "ShiftLeft", "lshift": "ShiftLeft",
    "rshift": "ShiftRight", "leftctrl": "ControlLeft", "rightctrl": "ControlRight", "ctrl": "ControlLeft",
    "control": "ControlLeft", "lctrl": "ControlLeft", "rctrl": "ControlRight", "leftcontrol": "ControlLeft",
    "rightcontrol": "ControlRight", "leftalt": "AltLeft", "rightalt": "AltRight", "alt": "AltLeft",
    "lalt": "AltLeft", "ralt": "AltRight", "capslock": "CapsLock",
    "comma": "Comma", "period": "Period", "slash": "Slash", "backslash": "Backslash", "minus": "Minus",
    "equals": "Equal", "equal": "Equal", "semicolon": "Semicolon", "quote": "Quote", "backquote": "Backquote",
    "leftbracket": "BracketLeft", "rightbracket": "BracketRight",
    "mouse0": "MouseLeft", "mouse1": "MouseRight", "mouse2": "MouseMiddle",
    "leftbutton": "MouseLeft", "rightbutton": "MouseRight", "middlebutton": "MouseMiddle",
    "mouseleft": "MouseLeft", "mouseright": "MouseRight", "mousemiddle": "MouseMiddle",
    "mousebuttonleft": "MouseLeft", "mousebuttonright": "MouseRight", "mousebuttonmiddle": "MouseMiddle",
    "mousebutton1": "MouseLeft", "mousebutton2": "MouseRight", "mousebutton3": "MouseMiddle",
}
for _i in range(1, 13):
    _KEYS["f%d" % _i] = "F%d" % _i
for _i in range(10):
    _KEYS["keypad%d" % _i] = "Numpad%d" % _i
    _KEYS["kp%d" % _i] = "Numpad%d" % _i
    _KEYS["numpad%d" % _i] = "Numpad%d" % _i


def key_name(name):
    """Coldwave's name for a key, or None when Coldwave has no such key."""
    folded = re.sub(r"[\s_\-\[\]]", "", str(name)).lower()
    for prefix in ("key", "digit", "alpha"):
        if folded.startswith(prefix) and len(folded) > len(prefix):
            rest = folded[len(prefix):]
            if len(rest) == 1 and rest.isalnum():
                folded = rest
    if len(folded) == 1 and folded.isalnum() and folded.isascii():
        return folded.upper()
    return _KEYS.get(folded)


PAD_BUTTONS = ["PadA", "PadB", "PadX", "PadY", "PadL1", "PadR1", "PadL2", "PadR2", "PadSelect", "PadStart",
               "PadL3", "PadR3", "PadUp", "PadDown", "PadLeft", "PadRight"]


BASIC_KEYS = set("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789") | {
    "Space", "Enter", "Tab", "Escape", "Left", "Right", "Up", "Down", "MouseLeft", "MouseRight", "MouseMiddle",
    "PadLeftX", "PadLeftY", "PadRightX", "PadRightY"} | set(PAD_BUTTONS)


"""Bodies cannot be under a placed thing: put them in the world where they were."""
def flatten_bodies(port):
    by = port.by_name
    for t in port.things:
        if not (t.has("Body") or t.has("Mover")) or not t.parent:
            continue
        p = by.get(t.parent)
        if p is None or not p.has("Transform"):
            continue
        if port.space == "2d":
            x, y, a, sx, sy = world2d(t, by)
            t.components["Transform"] = {"x": tidy(x), "y": tidy(y)}
            if abs(a) > 1e-3:
                t.components["Rotation"] = {"angle": tidy(a)}
            else:
                t.components.pop("Rotation", None)
            if abs(sx - 1) > 1e-6 or abs(sy - 1) > 1e-6:
                t.components["Scale"] = {"x": tidy(sx), "y": tidy(sy)}
        else:
            pos, q, s = world3d(t, by)
            fields = {"x": tidy(pos[0]), "y": tidy(pos[1]), "z": tidy(pos[2])}
            if q != (0, 0, 0, 1):
                fields.update(qx=tidy(q[0]), qy=tidy(q[1]), qz=tidy(q[2]), qw=tidy(q[3]))
            if s != (1, 1, 1):
                fields.update(sx=tidy(s[0]), sy=tidy(s[1]), sz=tidy(s[2]))
            t.components["Transform"] = fields
        port.note(t.source, "'%s' has a body under '%s': placed in the world, no longer under it" % (t.name, t.parent),
                  "a body cannot be under a placed thing; move it with its old parent in a script if it must")
        t.parent = None


def world2d(t, by, depth=0):
    tr = t.components.get("Transform", {})
    x, y = tr.get("x", 0), tr.get("y", 0)
    a = t.components.get("Rotation", {}).get("angle", 0)
    sc = t.components.get("Scale", {})
    sx, sy = sc.get("x", 1), sc.get("y", 1)
    p = by.get(t.parent) if t.parent else None
    if p is None or not p.has("Transform") or depth > 32:
        return x, y, a, sx, sy
    px, py, pa, psx, psy = world2d(p, by, depth + 1)
    lx, ly = x * psx, y * psy
    r = math.radians(pa)
    return (px + lx * math.cos(r) - ly * math.sin(r), py + lx * math.sin(r) + ly * math.cos(r), pa + a, psx * sx, psy * sy)


def world3d(t, by, depth=0):
    tr = t.components.get("Transform", {})
    pos = (tr.get("x", 0), tr.get("y", 0), tr.get("z", 0))
    q = (tr.get("qx", 0), tr.get("qy", 0), tr.get("qz", 0), tr.get("qw", 1))
    s = (tr.get("sx", 1), tr.get("sy", 1), tr.get("sz", 1))
    p = by.get(t.parent) if t.parent else None
    if p is None or not p.has("Transform") or depth > 32:
        return pos, q, s
    ppos, pq, ps = world3d(p, by, depth + 1)
    scaled = (pos[0] * ps[0], pos[1] * ps[1], pos[2] * ps[2])
    r = quat_rotate(pq, scaled)
    return ((ppos[0] + r[0], ppos[1] + r[1], ppos[2] + r[2]), quat_mul(pq, q),
            (ps[0] * s[0], ps[1] * s[1], ps[2] * s[2]))
