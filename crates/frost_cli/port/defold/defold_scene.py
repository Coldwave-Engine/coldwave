#!/usr/bin/env python3
"""Convert a Defold collection (.collection, text protobuf) to a Coldwave scene.

    python3 -I defold_scene.py DEFOLD_PROJECT /main/main.collection OUT_DIR [options]

Reads game.project (title, display size, gravity, the input binding file) and the
collection with its game objects (.go files and embedded ones), child objects and
collection instances (expanded in place), and maps them to things: transforms (Defold's
y grows up, as Coldwave's), sprites (the atlas or tile source frame resolved to its
picture), labels, collision objects (dynamic, kinematic, static, trigger; boxes,
spheres, capsules; groups and masks as layer bits), tilemaps (a Coldwave Tilemap with a
legend and rows), sounds, and a component per script with its go.property values.
Writes OUT_DIR/scene.toml, game.toml (unless --no-project), the pictures and sounds it
names and port-report.json. Standard library only, deterministic, read-only on the
Defold project.

Options:
  --size WxH        the frame (default: game.project's display, else 960x640)
  --scene-file NAME the scene's file name in OUT_DIR (default scene.toml)
  --no-project      write only the scene and the report
  --no-copy         do not copy assets
  --basic-keys      only the key names every frost knows
"""
import argparse
import math
import os
import re
import string
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "common"))

import coldwave_scene as cw  # noqa: E402
from coldwave_scene import Float, num, tidy  # noqa: E402


# Text protobuf -----------------------------------------------------------------------

class Msg:
    """A text-format protobuf message: fields in order, repeated ones kept."""

    def __init__(self):
        self.fields = []

    def get(self, name, default=None):
        for k, v in self.fields:
            if k == name:
                return v
        return default

    def all(self, name):
        return [v for k, v in self.fields if k == name]


_TOK = re.compile(r'\s*(?:(#[^\n]*)|("(?:[^"\\]|\\.)*")|([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?\b)|([A-Za-z_][\w.]*)|(.))', re.S)


def _unescape(s):
    out = []
    i = 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            if n == "n":
                out.append("\n")
            elif n == "t":
                out.append("\t")
            elif n in "01234567" and i + 3 < len(s) + 1:
                digits = s[i + 1:i + 4]
                try:
                    out.append(chr(int(digits, 8)))
                    i += 4
                    continue
                except ValueError:
                    out.append(n)
            else:
                out.append(n)
            i += 2
            continue
        out.append(c)
        i += 1
    return "".join(out)


def parse_proto(text):
    toks = []
    for m in _TOK.finditer(text):
        if m.group(1) is not None or not m.group(0).strip():
            continue
        toks.append(m)
    pos = [0]

    def peek():
        return toks[pos[0]] if pos[0] < len(toks) else None

    def take():
        t = peek()
        pos[0] += 1
        return t

    def message(closing):
        msg = Msg()
        while True:
            t = peek()
            if t is None:
                return msg
            if t.group(5) == "}" and closing:
                take()
                return msg
            name = take().group(0).strip()
            t = peek()
            if t is not None and t.group(5) == ":":
                take()
                t = peek()
            if t is not None and t.group(5) == "{":
                take()
                msg.fields.append((name, message(True)))
                continue
            t = take()
            if t is None:
                return msg
            if t.group(2) is not None:
                s = _unescape(t.group(2)[1:-1])
                while peek() is not None and peek().group(2) is not None:
                    s += _unescape(take().group(2)[1:-1])
                msg.fields.append((name, s))
            elif t.group(3) is not None:
                v = t.group(3)
                msg.fields.append((name, float(v) if any(c in v for c in ".eE") else int(v)))
            else:
                msg.fields.append((name, t.group(0).strip()))
    return message(False)


def parse_ini(text):
    out = {}
    section = ""
    for line in text.replace("\r\n", "\n").split("\n"):
        s = line.strip()
        if not s or s.startswith(("#", ";")):
            continue
        if s.startswith("[") and s.endswith("]"):
            section = s[1:-1]
            continue
        if "=" in s:
            k, _, v = s.partition("=")
            out.setdefault(section, {})[k.strip()] = v.strip()
    return out


def v3(msg, default=0.0):
    if not isinstance(msg, Msg):
        return (default, default, default)
    return tuple(num(msg.get(k, default), default) for k in ("x", "y", "z"))


def quat(msg):
    if not isinstance(msg, Msg):
        return (0.0, 0.0, 0.0, 1.0)
    return tuple(num(msg.get(k, 1.0 if k == "w" else 0.0)) for k in ("x", "y", "z", "w"))


DEFOLD_KEYS = {"KEY_SPACE": "Space", "KEY_ENTER": "Enter", "KEY_KP_ENTER": "NumpadEnter", "KEY_TAB": "Tab",
               "KEY_ESC": "Escape", "KEY_LEFT": "Left", "KEY_RIGHT": "Right", "KEY_UP": "Up", "KEY_DOWN": "Down",
               "KEY_BACKSPACE": "Backspace", "KEY_DEL": "Delete", "KEY_LSHIFT": "ShiftLeft", "KEY_RSHIFT": "ShiftRight",
               "KEY_LCTRL": "ControlLeft", "KEY_RCTRL": "ControlRight", "KEY_LALT": "AltLeft", "KEY_RALT": "AltRight",
               "MOUSE_BUTTON_LEFT": "MouseLeft", "MOUSE_BUTTON_1": "MouseLeft", "MOUSE_BUTTON_RIGHT": "MouseRight",
               "MOUSE_BUTTON_2": "MouseRight", "MOUSE_BUTTON_MIDDLE": "MouseMiddle", "MOUSE_BUTTON_3": "MouseMiddle",
               "GAMEPAD_RPAD_DOWN": "PadA", "GAMEPAD_RPAD_RIGHT": "PadB", "GAMEPAD_RPAD_LEFT": "PadX",
               "GAMEPAD_RPAD_UP": "PadY", "GAMEPAD_LSHOULDER": "PadL1", "GAMEPAD_RSHOULDER": "PadR1",
               "GAMEPAD_LTRIGGER": "PadL2", "GAMEPAD_RTRIGGER": "PadR2", "GAMEPAD_START": "PadStart",
               "GAMEPAD_BACK": "PadSelect", "GAMEPAD_LSTICK_CLICK": "PadL3", "GAMEPAD_RSTICK_CLICK": "PadR3",
               "GAMEPAD_LPAD_UP": "PadUp", "GAMEPAD_LPAD_DOWN": "PadDown", "GAMEPAD_LPAD_LEFT": "PadLeft",
               "GAMEPAD_LPAD_RIGHT": "PadRight"}
for _f in range(1, 13):
    DEFOLD_KEYS["KEY_F%d" % _f] = "F%d" % _f
LEGEND = string.ascii_letters + string.digits + "#$%&*+-<=>?@^~!"


class Converter:
    def __init__(self, root, collection, args):
        self.root = os.path.abspath(root)
        self.args = args
        if os.path.isfile(collection) and not os.path.isfile(os.path.join(self.root, collection.lstrip("/"))):
            collection = os.path.relpath(os.path.abspath(collection), self.root).replace(os.sep, "/")
        self.collection = "/" + collection.lstrip("/")
        self.port = cw.Port("defold", self.root)
        self.project = {}
        p = os.path.join(self.root, "game.project")
        if os.path.isfile(p):
            with open(p, "r", encoding="utf-8", errors="replace") as f:
                self.project = parse_ini(f.read())
        self.script_props = {}
        self.groups = []
        self.cache = {}

    def fs(self, res):
        return os.path.join(self.root, *str(res).lstrip("/").split("/"))

    def rel(self, res):
        return str(res).lstrip("/")

    def read(self, res):
        if res not in self.cache:
            with open(self.fs(res), "r", encoding="utf-8", errors="replace") as f:
                self.cache[res] = parse_proto(f.read())
        return self.cache[res]

    def run(self):
        port = self.port
        proj = self.project.get("project", {})
        port.title = proj.get("title", "")
        disp = self.project.get("display", {})
        if self.args.size:
            w, h = (int(v) for v in self.args.size.lower().split("x"))
        else:
            w, h = int(num(disp.get("width"), 960)), int(num(disp.get("height"), 640))
        self.frame = (w, h)
        port.window = {"size": [w, h]}
        render = self.project.get("render", {})
        if all(k in render for k in ("clear_color_red", "clear_color_green", "clear_color_blue")):
            port.window["background"] = cw.color_from_floats(render["clear_color_red"], render["clear_color_green"],
                                                             render["clear_color_blue"])
        self.input()
        self.emit_collection(self.collection, None, "", {}, 0)
        self.finish()
        self.collision_bits()
        cw.flatten_bodies(port)
        if port.physics:
            phys = self.project.get("physics", {})
            scale = num(phys.get("scale"), 1) or 1
            port.gravity = [num(phys.get("gravity_x"), 0) / scale, num(phys.get("gravity_y"), -10) / scale]
        return port

    def input(self):
        port = self.port
        res = self.project.get("input", {}).get("game_binding", "/input/game.input_binding")
        if res.endswith("c") and not os.path.isfile(self.fs(res)):
            res = res[:-1]  # game.project names the built file (.input_bindingc)
        if not os.path.isfile(self.fs(res)):
            return
        msg = self.read(res)
        for kind in ("key_trigger", "mouse_trigger", "gamepad_trigger", "touch_trigger"):
            for trig in msg.all(kind):
                action = re.sub(r"[^A-Za-z0-9_]+", "_", str(trig.get("action", ""))).strip("_")
                inp = str(trig.get("input", ""))
                if not action:
                    continue
                key = DEFOLD_KEYS.get(inp)
                if key is None and inp.startswith("KEY_") and len(inp) == 5:
                    key = inp[4]
                if key is None and kind == "touch_trigger":
                    key = "MouseLeft"
                if key is None and inp.startswith(("MOUSE_WHEEL", "GAMEPAD_LSTICK", "GAMEPAD_RSTICK")):
                    port.note(self.rel(res), "%s (%s) is an axis in Coldwave" % (inp, action),
                              "bind PadLeftX/PadLeftY to an axis action and read it with input.get")
                    continue
                if action not in port.actions:
                    port.actions.append(action)
                if key is None:
                    port.note(self.rel(res), "%s for %s has no Coldwave key" % (inp, action), "bind it by hand")
                    continue
                cur = port.keys.get(action)
                lst = [] if cur is None else (cur if isinstance(cur, list) else [cur])
                if key not in lst:
                    lst.append(key)
                port.keys[action] = lst if len(lst) > 1 else lst[0]

    # Collections and objects ---------------------------------------------------------
    def emit_collection(self, res, parent_thing, prefix, overrides, depth):
        port = self.port
        if depth > 16:
            port.note(self.rel(res), "collections nested more than 16 deep", "")
            return
        msg = self.read(res)
        rel = self.rel(res)
        entries = []
        for inst in msg.all("instances"):
            entries.append(("go", inst))
        for inst in msg.all("embedded_instances"):
            entries.append(("embedded", inst))
        child_ids = set()
        for _, inst in entries:
            for c in inst.all("children"):
                child_ids.add(str(c))
        by_id = {str(inst.get("id")): (kind, inst) for kind, inst in entries}
        made = {}

        def emit(id_, parent):
            kind, inst = by_id[id_]
            t = self.emit_object(kind, inst, parent, prefix, rel)
            made[id_] = t
            for c in inst.all("children"):
                if str(c) in by_id and str(c) not in made:
                    emit(str(c), t)
        for kind, inst in entries:
            iid = str(inst.get("id"))
            if iid not in child_ids and iid not in made:
                emit(iid, parent_thing)
        for ci in msg.all("collection_instances"):
            cid = str(ci.get("id"))
            group = port.add(prefix + cid, "%s:%s" % (rel, cid))
            if parent_thing is not None:
                group.parent = parent_thing.name
            self.place(group, ci, parent_thing is not None and parent_thing.has("Transform"))
            target = ci.get("collection")
            if target and os.path.isfile(self.fs(target)):
                self.emit_collection(target, group, prefix + cid + "/", {}, depth + 1)
            else:
                port.note("%s:%s" % (rel, cid), "collection %s not found" % target, "")

    def place(self, t, inst, under_placed):
        x, y, z = v3(inst.get("position"))
        t.set("Transform", x=tidy(x), y=tidy(y))
        a = cw.z_angle(quat(inst.get("rotation")))
        if abs(a) > 1e-3:
            t.set("Rotation", angle=tidy(a))
        s3 = inst.get("scale3")
        sx, sy, _ = v3(s3, 1.0) if isinstance(s3, Msg) else (num(inst.get("scale"), 1),) * 3
        if abs(sx - 1) > 1e-6 or abs(sy - 1) > 1e-6:
            t.set("Scale", x=tidy(sx), y=tidy(sy))
        if z:
            t._z = z

    def emit_object(self, kind, inst, parent, prefix, rel):
        port = self.port
        iid = str(inst.get("id"))
        t = port.add(prefix + iid, "%s:%s" % (rel, iid))
        if parent is not None:
            t.parent = parent.name
        self.place(t, inst, parent is not None)
        if kind == "go":
            proto = inst.get("prototype")
            if not proto or not os.path.isfile(self.fs(proto)):
                port.note(t.source, "game object %s not found" % proto, "")
                return t
            go = self.read(proto)
            go_rel = self.rel(proto)
        else:
            go = parse_proto(str(inst.get("data", "")))
            go_rel = rel
        overrides = {}
        for cp in inst.all("component_properties"):
            overrides[str(cp.get("id"))] = {str(p.get("id")): p.get("value") for p in cp.all("properties")}
        z = getattr(t, "_z", 0)
        for comp in go.all("components"):
            cid = str(comp.get("id"))
            path = str(comp.get("component", ""))
            props = {str(p.get("id")): p.get("value") for p in comp.all("properties")}
            props.update(overrides.get(cid, {}))
            off = v3(comp.get("position"))
            if path.endswith(".script"):
                self.script(t, path, props)
            elif os.path.isfile(self.fs(path)):
                ext = path.rsplit(".", 1)[-1]
                self.component(t, ext, self.read(path), off, z, "%s:%s" % (go_rel, cid))
            else:
                port.note("%s:%s" % (go_rel, cid), "component %s not found" % path, "")
        for comp in go.all("embedded_components"):
            cid = str(comp.get("id"))
            data = parse_proto(str(comp.get("data", "")))
            self.component(t, str(comp.get("type")), data, v3(comp.get("position")), z, "%s:%s" % (go_rel, cid))
        return t

    def component(self, t, kind, data, off, z, src):
        port = self.port
        if kind == "sprite":
            frame = self.frame_of(data, src)
            if frame is None:
                return
            fields = {"image": frame[0]}
            if frame[1] is not None:
                x, y, w, h = frame[1]
                fields.update(src_x=x, src_y=y, src_w=w, src_h=h)
            layer = int(round(z * 10))
            if layer:
                fields["layer"] = layer
            t.set("Sprite", **fields)
            if off[0] or off[1]:
                t.set("Pivot", x=tidy(-off[0]), y=tidy(-off[1]))
        elif kind == "label":
            fields = {"text": str(data.get("text", ""))}
            col = data.get("color")
            if isinstance(col, Msg):
                c = cw.color_from_floats(num(col.get("x"), 1), num(col.get("y"), 1), num(col.get("z"), 1))
                if c != 0xFFFFFF:
                    fields["color"] = c
            pivot = str(data.get("pivot", "PIVOT_CENTER"))
            fields["align"] = 0 if pivot.endswith(("_W", "_NW", "_SW")) else (1 if pivot.endswith(("_E", "_NE", "_SE")) else 0.5)
            sc = v3(data.get("scale"), 1.0)
            fields["size"] = max(1, int(round(2 * sc[0])))
            if t.has("Text"):
                port.note(src, "a second label on '%s'" % t.name, "a child thing for it")
                return
            t.set("Text", **fields)
            port.note(src, "label on '%s' in Coldwave's pixel font" % t.name, "add a [fonts] style for its font (frost reference ui)")
        elif kind == "collisionobject":
            self.collision(t, data, src)
        elif kind == "sound":
            snd = str(data.get("sound", ""))
            rel = self.rel(snd)
            if rel.lower().endswith((".wav", ".ogg")) and os.path.isfile(self.fs(snd)):
                port.sounds.append(port.asset(rel, self.fs(snd)))
                port.note(src, "sound component on '%s'" % t.name, "sound.play(\"%s\") where the script played it" % rel)
            else:
                port.note(src, "sound %s" % snd, "convert it to .wav or .ogg")
        elif kind == "tilemap":
            self.tilemap(t, data, src)
        elif kind in ("factory", "collectionfactory"):
            proto = data.get("prototype")
            port.note(src, "%s for %s on '%s'" % (kind, proto, t.name),
                      "spawn({...}) with the components the converter gives that prototype (convert it as a collection to see them)")
        elif kind in ("model", "mesh"):
            port.note(src, "%s on '%s'" % (kind, t.name), "a 3D game: export glTF and use Mesh (frost reference 3d)")
        else:
            port.note(src, "%s component on '%s'" % (kind, t.name), "no automatic equivalent")

    def frame_of(self, data, src):
        """(picture path in the game, (src_x, src_y, w, h) or None) of a sprite's default animation."""
        port = self.port
        tex = data.get("tile_set")
        if tex is None:
            texs = data.all("textures")
            tex = texs[0].get("texture") if texs else None
        anim = str(data.get("default_animation", ""))
        if not tex or not os.path.isfile(self.fs(tex)):
            port.note(src, "sprite without an atlas or tile source (%s)" % tex, "")
            return None
        if str(tex).endswith(".atlas"):
            atlas = self.read(tex)
            image = None
            for im in atlas.all("images"):
                p = str(im.get("image", ""))
                if os.path.splitext(os.path.basename(p))[0] == anim:
                    image = p
            for a in atlas.all("animations"):
                if str(a.get("id")) == anim:
                    imgs = a.all("images")
                    if imgs:
                        image = str(imgs[0].get("image"))
                        if len(imgs) > 1:
                            port.note(src, "flipbook '%s' (%d frames): its first frame was placed" % (anim, len(imgs)),
                                      "animate by changing Sprite.image or src_* in a script (frost reference animation)")
            if image is None:
                port.note(src, "animation '%s' not in %s" % (anim, tex), "")
                return None
            rel = self.rel(image)
            return port.asset(rel, self.fs(image)), None
        if str(tex).endswith(".tilesource"):
            ts = self.read(tex)
            image = str(ts.get("image", ""))
            tw, th = int(num(ts.get("tile_width"), 16)), int(num(ts.get("tile_height"), 16))
            margin, spacing = int(num(ts.get("tile_margin"), 0)), int(num(ts.get("tile_spacing"), 0))
            tile = 1
            for a in ts.all("animations"):
                if str(a.get("id")) == anim:
                    tile = int(num(a.get("start_tile"), 1))
                    if int(num(a.get("end_tile"), tile)) != tile:
                        port.note(src, "flipbook '%s'" % anim, "animate src_x/src_y in a script (frost reference animation)")
            size = cw.png_size(self.fs(image))
            cols = max(1, (size[0] - 2 * margin + spacing) // (tw + spacing)) if size else 1
            i = tile - 1
            x = margin + (i % cols) * (tw + spacing)
            y = margin + (i // cols) * (th + spacing)
            return port.asset(self.rel(image), self.fs(image)), (x, y, tw, th)
        port.note(src, "sprite texture %s" % tex, "")
        return None

    def collision(self, t, data, src):
        port = self.port
        kind = str(data.get("type", "COLLISION_OBJECT_TYPE_STATIC"))
        if t.has("Collider"):
            port.note(src, "a second collision object on '%s'" % t.name, "a child thing for it")
            return
        tm = data.get("collision")
        if tm and str(tm).endswith(".tilemap"):
            t._tile_solid = True
            t._group = str(data.get("group", "default"))
            t._masks = [str(m) for m in data.all("mask")]
            for g in [t._group] + t._masks:
                if g not in self.groups:
                    self.groups.append(g)
            port.note(src, "collision from tilemap %s: every drawn tile is solid" % tm,
                      "keep only the solid characters in TileCollider.solid")
            return
        ecs = data.get("embedded_collision_shape")
        shapes = ecs.all("shapes") if isinstance(ecs, Msg) else []
        values = [num(v) for v in ecs.all("data")] if isinstance(ecs, Msg) else []
        if not shapes:
            port.note(src, "collision object on '%s' with an external shape (%s)" % (t.name, tm), "write its Collider by hand")
            return
        if len(shapes) > 1:
            port.note(src, "'%s' has %d shapes: only the first was kept" % (t.name, len(shapes)), "child things for the others")
        s = shapes[0]
        st = str(s.get("shape_type"))
        i = int(num(s.get("index"), 0))
        d = values[i:i + int(num(s.get("count"), 0))]
        if st == "TYPE_BOX" and len(d) >= 2:
            fields = {"shape": "box", "w": tidy(2 * d[0]), "h": tidy(2 * d[1])}
        elif st == "TYPE_SPHERE" and d:
            fields = {"shape": "circle", "w": tidy(2 * d[0])}
        elif st == "TYPE_CAPSULE" and len(d) >= 2:
            fields = {"shape": "capsule", "w": tidy(2 * d[0]), "h": tidy(d[1] + 2 * d[0])}
        else:
            port.note(src, "shape %s on '%s'" % (st, t.name), "a box, circle or capsule that covers it")
            return
        off = v3(s.get("position"))
        if off[0] or off[1]:
            port.note(src, "shape offset on '%s' dropped" % t.name, "move the thing or offset its sprite with Pivot")
        if kind.endswith("TRIGGER"):
            fields["sensor"] = True
        elif kind.endswith("DYNAMIC"):
            body = {"kind": "dynamic"}
            if data.get("locked_rotation") in ("true", True):
                body["fixed"] = True
            ld = num(data.get("linear_damping"), 0)
            if ld:
                body["damping"] = tidy(ld)
            t.set("Body", **body)
        elif kind.endswith("KINEMATIC"):
            t.set("Body", kind="kinematic")
            port.note(src, "'%s' is kinematic: Coldwave moves it by Body.vx/vy" % t.name,
                      "if its script resolves its own collisions (a character), make it a Mover instead")
        fr = num(data.get("friction"), 0.1)
        if fr != 0.6:
            fields["friction"] = tidy(fr)
        rest = num(data.get("restitution"), 0.5)
        if kind.endswith("DYNAMIC") and rest:
            fields["bounce"] = tidy(rest)
        t.set("Collider", **fields)
        t._group = str(data.get("group", "default"))
        t._masks = [str(m) for m in data.all("mask")]
        for g in [t._group] + t._masks:
            if g not in self.groups:
                self.groups.append(g)
        port.physics = True

    def collision_bits(self):
        groups = sorted(self.groups)
        if len(groups) > 16:
            self.port.note("collision groups", "more than 16 collision groups", "merge groups")
        bits = {g: 1 << i for i, g in enumerate(groups[:16])}
        for t in self.port.things:
            if not hasattr(t, "_group"):
                continue
            c = t.components.get("Collider") or t.components.get("TileCollider")
            if c is None:
                continue
            c["layer"] = bits.get(t._group, 1)
            c["mask"] = sum(bits.get(m, 0) for m in set(t._masks))

    def tilemap(self, t, data, src):
        port = self.port
        ts_res = data.get("tile_set")
        if not ts_res or not os.path.isfile(self.fs(ts_res)):
            port.note(src, "tilemap without a tile source", "")
            return
        ts = self.read(ts_res)
        image = str(ts.get("image", ""))
        tw, th = int(num(ts.get("tile_width"), 16)), int(num(ts.get("tile_height"), 16))
        if int(num(ts.get("tile_margin"), 0)) or int(num(ts.get("tile_spacing"), 0)):
            port.note(src, "tile source with margins or spacing", "repack its picture without them")
        layers = data.all("layers")
        if len(layers) > 1:
            port.note(src, "tilemap with %d layers: only the first was converted" % len(layers), "a Tilemap thing per layer")
        cells = [(int(num(c.get("x"))), int(num(c.get("y"))), int(num(c.get("tile")))) for c in (layers[0].all("cell") if layers else [])]
        if not cells:
            return
        top = max(tile for _, _, tile in cells)
        if top >= len(LEGEND):
            port.note(src, "more than %d tiles in one map" % len(LEGEND), "split the tile source")
            return
        xs, ys = [c[0] for c in cells], [c[1] for c in cells]
        x0, y0 = min(xs), min(ys)
        wcols, hrows = max(xs) - x0 + 1, max(ys) - y0 + 1
        grid = [["." for _ in range(wcols)] for _ in range(hrows)]
        for x, y, tile in cells:
            grid[hrows - 1 - (y - y0)][x - x0] = LEGEND[tile]
        legend = "".join(LEGEND[i] for i in range(top + 1))
        if "." in legend:
            legend = legend.replace(".", " ")
        tr = t.components["Transform"]
        tr["x"] = tidy(tr["x"] + x0 * tw)
        tr["y"] = tidy(tr["y"] + y0 * th)
        fields = {"image": port.asset(self.rel(image), self.fs(image)), "tile": tw, "legend": legend,
                  "rows": "\n".join("".join(r) for r in grid) + "\n"}
        if th != tw:
            fields["tile_h"] = th
        t.set("Tilemap", **fields)

    def script(self, t, path, props):
        rel = self.rel(path)
        stem = os.path.splitext(os.path.basename(rel))[0]
        cname = "".join(p.capitalize() for p in re.split(r"[^A-Za-z0-9]+", stem) if p) or "Script"
        declared = self.properties(path)
        self.port.declare(cname, declared, rel)
        values = {}
        for k, v in props.items():
            if k in declared:
                d = declared[k]
                if isinstance(d, bool):
                    values[k] = str(v).lower() == "true"
                elif isinstance(d, float):
                    values[k] = Float(num(v))
                elif isinstance(d, int):
                    values[k] = int(num(v))
                else:
                    values[k] = str(v)
        t.set(cname, **{k: v for k, v in values.items() if v != declared[k]})

    def properties(self, path):
        if path in self.script_props:
            return self.script_props[path]
        out = {}
        try:
            with open(self.fs(path), "r", encoding="utf-8", errors="replace") as f:
                text = f.read()
        except OSError:
            text = ""
        for m in re.finditer(r'go\.property\(\s*"(\w+)"\s*,\s*([^)\n]+?)\s*\)\s*$', text, re.M):
            name, value = m.group(1), m.group(2).strip()
            if value in ("true", "false"):
                out[name] = value == "true"
            elif re.fullmatch(r"-?\d+", value):
                out[name] = Float(float(value))  # Lua numbers are floats
            elif re.fullmatch(r"-?\d*\.\d+(e-?\d+)?|-?\d+e-?\d+", value):
                out[name] = Float(float(value))
            elif value.startswith("hash("):
                inner = re.match(r'hash\(\s*"([^"]*)"', value)
                out[name] = inner.group(1) if inner else ""
            else:
                self.port.note(self.rel(path), "go.property %s = %s" % (name, value),
                               "a number field per part (x, y, z) or a string")
        self.script_props[path] = out
        return out

    def finish(self):
        for t in self.port.things:
            if getattr(t, "_tile_solid", False) and t.has("Tilemap"):
                legend = t.components["Tilemap"]["legend"].replace(" ", "")
                t.set("TileCollider", solid=legend)
                self.port.physics = True


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("project")
    ap.add_argument("collection")
    ap.add_argument("out")
    ap.add_argument("--size", default="")
    ap.add_argument("--scene-file", default="scene.toml")
    ap.add_argument("--no-project", action="store_true")
    ap.add_argument("--no-copy", action="store_true")
    ap.add_argument("--basic-keys", action="store_true")
    args = ap.parse_args(argv)
    out = os.path.abspath(args.out)
    proj = os.path.abspath(args.project)
    if os.path.commonpath([out, proj]) == proj:
        print("defold_scene: refusing to write inside the Defold project; choose an output folder outside it", file=sys.stderr)
        return 2
    conv = Converter(args.project, args.collection, args)
    port = conv.run()
    port.basic_keys = args.basic_keys
    report = port.write(out, args.scene_file, project=not args.no_project, copy_assets=not args.no_copy,
                        header="Converted from Defold (%s) by port-from-defold/defold_scene.py. Edit freely." % conv.rel(conv.collection))
    print(cw.summary(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
