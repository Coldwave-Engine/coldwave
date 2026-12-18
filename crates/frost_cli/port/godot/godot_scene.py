#!/usr/bin/env python3
"""Convert a Godot scene (.tscn, text) to a Coldwave scene.

    python3 -I godot_scene.py GODOT_PROJECT res://main.tscn OUT_DIR [options]

Reads project.godot (title, window size, gravity, the input map) and the scene with
every scene it instances (expanded in place, their overrides applied), maps nodes to
things: transforms (y flipped: Godot's y grows down), sprites, collision shapes merged
into their body, bodies, areas, cameras, labels, groups as Tags, scripts' exported
variables as a component per script, and 3D nodes (meshes, lights, cameras, shapes).
Writes OUT_DIR/scene.toml, game.toml (unless --no-project), the pictures, models and
sounds it names (under their res:// paths) and port-report.json. Standard library
only, deterministic, read-only on the Godot project.

Options:
  --size WxH        the frame (default: project.godot's viewport, else 1152x648)
  --scene-file NAME the scene's file name in OUT_DIR (default scene.toml)
  --no-project      write only the scene and the report
  --no-copy         do not copy assets
  --basic-keys      only the key names every frost knows
"""
import argparse
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "common"))

import coldwave_scene as cw  # noqa: E402
from coldwave_scene import Float, num, tidy  # noqa: E402


# Values ------------------------------------------------------------------------------

class Call:
    """A constructor in Godot's text format: Vector2(1, 2), ExtResource("1"), Color(...)."""
    __slots__ = ("name", "args")

    def __init__(self, name, args):
        self.name = name
        self.args = args

    def __repr__(self):
        return "%s%r" % (self.name, tuple(self.args))


_TOKEN = re.compile(r'\s*(?:(&?"(?:[^"\\]|\\.)*")|(-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)|([A-Za-z_][A-Za-z0-9_]*)|(.))', re.S)


def parse_value(text):
    tokens = [m for m in _TOKEN.finditer(text) if m.group(0).strip()]
    pos = [0]

    def peek():
        return tokens[pos[0]] if pos[0] < len(tokens) else None

    def take():
        t = peek()
        pos[0] += 1
        return t

    def value():
        t = take()
        if t is None:
            return None
        s, n, w, p = t.groups()
        if s is not None:
            body = s[1:-1] if s[0] == '"' else s[2:-1]
            return bytes(body, "utf-8").decode("unicode_escape", errors="replace") if "\\" in body else body
        if n is not None:
            return float(n) if any(c in n for c in ".eE") else int(n)
        if w is not None:
            if w == "true":
                return True
            if w == "false":
                return False
            if w in ("null", "nil"):
                return None
            nxt = peek()
            if nxt is not None and nxt.group(4) == "(":
                take()
                args = []
                while peek() is not None and peek().group(4) != ")":
                    args.append(value())
                    if peek() is not None and peek().group(4) == ":":
                        take()  # Object(Type, "key": value, ...): keys and values alternate in args
                        args.append(value())
                    if peek() is not None and peek().group(4) == ",":
                        take()
                take()
                return Call(w, args)
            return w
        if p == "[":
            out = []
            while peek() is not None and peek().group(4) != "]":
                out.append(value())
                if peek() is not None and peek().group(4) == ",":
                    take()
            take()
            return out
        if p == "{":
            out = {}
            while peek() is not None and peek().group(4) != "}":
                k = value()
                if peek() is not None and peek().group(4) == ":":
                    take()
                out[k if not isinstance(k, Call) else repr(k)] = value()
                if peek() is not None and peek().group(4) == ",":
                    take()
            take()
            return out
        if p == "-":
            v = value()
            return -v if isinstance(v, (int, float)) else v
        return p

    return value()


def _balanced(text):
    depth = 0
    quote = False
    esc = False
    for ch in text:
        if quote:
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                quote = False
            continue
        if ch == '"':
            quote = True
        elif ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
    return depth <= 0 and not quote


_HEAD_ATTR = re.compile(r'(\w+)=("(?:[^"\\]|\\.)*"|\[[^\]]*\]|\w+\([^)]*\)|[^\s\]]+)')


def parse_sections(text):
    """[(kind, attrs, props)] in file order; props keep their order."""
    sections = []
    lines = text.replace("\r\n", "\n").split("\n")
    i = 0
    current = None
    while i < len(lines):
        line = lines[i]
        s = line.strip()
        if s.startswith("[") and not s.startswith("[\"") and current is None or (s.startswith("[") and _is_header(s)):
            head = s
            while not _balanced(head) and i + 1 < len(lines):
                i += 1
                head += " " + lines[i].strip()
            m = re.match(r"\[(\w+)\s*(.*)\]$", head)
            if m:
                attrs = {k: parse_value(v) for k, v in _HEAD_ATTR.findall(m.group(2))}
                current = (m.group(1), attrs, {})
                sections.append(current)
                i += 1
                continue
        if current is not None and "=" in s and not s.startswith(";"):
            key, _, rest = line.partition("=")
            key = key.strip()
            value = rest.strip()
            while not _balanced(value) and i + 1 < len(lines):
                i += 1
                value += "\n" + lines[i]
            current[2][key] = parse_value(value)
        i += 1
    return sections


def _is_header(s):
    return re.match(r"\[(gd_scene|gd_resource|ext_resource|sub_resource|node|connection|editable|resource)\b", s) is not None


def parse_ini(text):
    """project.godot: {section: {key: value}}."""
    out = {}
    section = ""
    lines = text.replace("\r\n", "\n").split("\n")
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if not s or s.startswith(";"):
            i += 1
            continue
        if s.startswith("[") and s.endswith("]") and "=" not in s:
            section = s[1:-1]
            out.setdefault(section, {})
            i += 1
            continue
        if "=" in s:
            key, _, value = s.partition("=")
            while not _balanced(value) and i + 1 < len(lines):
                i += 1
                value += "\n" + lines[i]
            out.setdefault(section, {})[key.strip()] = parse_value(value.strip())
        i += 1
    return out


def vec2(v, default=(0.0, 0.0)):
    if isinstance(v, Call) and v.name in ("Vector2", "Vector2i", "Size2") and len(v.args) >= 2:
        return float(v.args[0]), float(v.args[1])
    return default


def vec3(v, default=(0.0, 0.0, 0.0)):
    if isinstance(v, Call) and v.name in ("Vector3", "Vector3i") and len(v.args) >= 3:
        return tuple(float(a) for a in v.args[:3])
    return default


def color(v):
    if isinstance(v, Call) and v.name == "Color" and len(v.args) >= 3:
        a = float(v.args[3]) if len(v.args) > 3 else 1.0
        return cw.color_from_floats(*v.args[:3]), a
    return None, 1.0


# Nodes -------------------------------------------------------------------------------

BODIES_2D = {"CharacterBody2D", "KinematicBody2D", "RigidBody2D", "StaticBody2D", "AnimatableBody2D", "Area2D"}
BODIES_3D = {"CharacterBody3D", "KinematicBody", "RigidBody3D", "RigidBody", "StaticBody3D", "StaticBody",
             "AnimatableBody3D", "Area3D", "Area"}
SHAPES = {"CollisionShape2D", "CollisionPolygon2D", "CollisionShape3D", "CollisionShape"}
NODE3D = {"Node3D", "Spatial", "MeshInstance3D", "MeshInstance", "Camera3D", "DirectionalLight3D", "OmniLight3D",
          "SpotLight3D", "CSGBox3D", "CSGSphere3D", "CSGCylinder3D", "GPUParticles3D", "WorldEnvironment"} | BODIES_3D
GROUPS = {"Node", "CanvasLayer", "Node2D", "Node3D", "Spatial", "Marker2D", "Marker3D", "Position2D", "Position3D",
          "RemoteTransform2D", "VisibleOnScreenNotifier2D", "YSortNode"}
NOTES = {
    "TileMap": "rebuild as a Coldwave Tilemap: a legend and rows, a TileCollider for solid cells (frost reference drawing)",
    "TileMapLayer": "rebuild as a Coldwave Tilemap: a legend and rows, a TileCollider for solid cells (frost reference drawing)",
    "AnimationPlayer": "port its tracks as tweens or a script (frost reference animation)",
    "AnimationTree": "a script choosing clips (Pose.clip) (frost reference animation)",
    "GPUParticles2D": "emit() (frost reference animation)", "CPUParticles2D": "emit() (frost reference animation)",
    "GPUParticles3D": "emit() (frost reference animation)", "CPUParticles3D": "emit() (frost reference animation)",
    "Timer": "count steps in the script's state (dt is fixed)",
    "NavigationAgent2D": "no navigation: steer in a script", "NavigationRegion2D": "no navigation: steer in a script",
    "Light2D": "no 2D lights: Blend-added sprites", "PointLight2D": "no 2D lights: Blend-added sprites",
    "Line2D": "Shape kind line or Rects", "Polygon2D": "a sprite or Rects",
    "ParallaxBackground": "move layers with the camera in a script", "ParallaxLayer": "move layers with the camera in a script",
    "Path2D": "points in data, followed by a script", "PathFollow2D": "points in data, followed by a script",
    "WorldEnvironment": "Sky, Fog and [render] (frost reference 3d, render)",
    "RayCast2D": "physics.ray in the script", "ShapeCast2D": "physics.cast in the script",
}


class Node:
    def __init__(self, name, type_, path):
        self.name = name
        self.type = type_
        self.path = path
        self.props = {}
        self.groups = []
        self.children = []
        self.parent = None
        self.source = ""
        self.scene = None  # the .tscn this node's resources resolve in
        self.ext = {}
        self.sub = {}


class Converter:
    def __init__(self, root, scene, args):
        self.root = os.path.abspath(root)
        self.args = args
        if not scene.startswith("res://") and os.path.isfile(scene) and not os.path.isfile(os.path.join(self.root, scene)):
            scene = os.path.relpath(os.path.abspath(scene), self.root).replace(os.sep, "/")
        self.scene_res = scene if scene.startswith("res://") else "res://" + scene.lstrip("/")
        self.port = cw.Port("godot", self.root)
        self.project = {}
        p = os.path.join(self.root, "project.godot")
        if os.path.isfile(p):
            with open(p, "r", encoding="utf-8", errors="replace") as f:
                self.project = parse_ini(f.read())
        self.script_vars = {}
        self.format = 3

    def fs(self, res):
        res = str(res)
        if res.startswith("res://"):
            res = res[6:]
        return os.path.join(self.root, *res.split("/"))

    def rel(self, res):
        res = str(res)
        return res[6:] if res.startswith("res://") else res

    def load(self, res, depth=0):
        """The nodes of one .tscn as a tree, its instances expanded. Returns the root Node."""
        path = self.fs(res)
        with open(path, "r", encoding="utf-8", errors="replace") as f:
            sections = parse_sections(f.read())
        ext, sub = {}, {}
        by_path = {}
        root = None
        rel = self.rel(res)
        for kind, attrs, props in sections:
            if kind == "gd_scene":
                self.format = int(num(attrs.get("format"), 3))
            elif kind == "ext_resource":
                ext[str(attrs.get("id"))] = attrs
            elif kind == "sub_resource":
                sub[str(attrs.get("id"))] = (attrs, props)
            elif kind == "node":
                name = str(attrs.get("name", "Node"))
                parent = attrs.get("parent")
                inst = attrs.get("instance")
                path_key = name if parent is None else (name if parent == "." else "%s/%s" % (parent, name))
                if parent is None:
                    path_key = "."
                existing = by_path.get(path_key)
                if existing is not None and "type" not in attrs and inst is None:
                    existing.props.update(props)  # an override of an instanced child
                    continue
                if inst is not None:
                    target = ext.get(str(self.res_id(inst)), {})
                    tres = target.get("path", "")
                    if str(tres).lower().endswith((".glb", ".gltf", ".blend", ".fbx", ".obj")):
                        node = Node(name, "ModelInstance", path_key)
                        node.props["__model"] = tres
                    elif depth < 16 and tres and os.path.isfile(self.fs(tres)):
                        node = self.load(tres, depth + 1)
                        node.name = name
                        node.path = path_key
                        self.rekey(node, path_key, by_path)
                    else:
                        node = Node(name, "Node", path_key)
                        self.port.note("%s:%s" % (rel, name), "instance of %s not found" % tres, "")
                    node.props.update(props)
                else:
                    node = Node(name, str(attrs.get("type", "Node")), path_key)
                    node.props.update(props)
                    node.scene = rel
                    node.ext, node.sub = ext, sub
                if node.scene is None:
                    node.scene = rel
                    node.ext, node.sub = ext, sub
                for k, v in props.items():
                    node.props[k] = v
                if props and inst is not None:
                    node.override_ext, node.override_sub = ext, sub
                node.groups = list(node.groups) + [g for g in (attrs.get("groups") or []) if g not in node.groups]
                node.source = "%s:%s" % (rel, path_key)
                by_path[path_key] = node
                if parent is None:
                    root = node
                else:
                    pkey = "." if parent == "." else str(parent)
                    p = by_path.get(pkey)
                    if p is not None:
                        node.parent = p
                        p.children.append(node)
            elif kind == "connection":
                self.port.note("%s" % rel, "signal %s from %s to %s.%s" % (attrs.get("signal"), attrs.get("from"),
                                                                         attrs.get("to"), attrs.get("method")),
                               "an event: events(\"contact_enter\"/\"sensor_enter\") or send()/events() between scripts")
        if root is None:
            raise SystemExit("godot_scene: %s has no root node" % res)
        return root

    def rekey(self, node, base, by_path):
        for c in node.children:
            key = (base if base != "." else "") + ("/" if base != "." else "") + c.name
            c.path = key
            by_path[key] = c
            self.rekey(c, key, by_path)

    @staticmethod
    def res_id(v):
        if isinstance(v, Call) and v.args:
            return v.args[0]
        return v

    def resource(self, node, value, key=None):
        """An ExtResource's attrs or a SubResource's (attrs, props), resolved in the right file."""
        if not isinstance(value, Call):
            return None
        rid = str(self.res_id(value))
        ext = getattr(node, "override_ext", None) if key and key in getattr(node, "_own", ()) else None
        tables = [(getattr(node, "override_ext", None), getattr(node, "override_sub", None)), (node.ext, node.sub)]
        for ext, sub in tables:
            if ext is None:
                continue
            if value.name == "ExtResource" and rid in ext:
                return ext[rid]
            if value.name == "SubResource" and rid in sub:
                return sub[rid]
        return None

    # Running -------------------------------------------------------------------------
    def run(self):
        port = self.port
        app = self.project.get("application", {})
        port.title = str(app.get("config/name", "")) if app.get("config/name") else ""
        disp = self.project.get("display", {})
        if self.args.size:
            w, h = (int(v) for v in self.args.size.lower().split("x"))
        else:
            w = int(num(disp.get("window/size/viewport_width", disp.get("window/size/width")), 1152))
            h = int(num(disp.get("window/size/viewport_height", disp.get("window/size/height")), 648))
        self.frame = (w, h)
        port.window = {"size": [w, h]}
        render = self.project.get("rendering", {})
        bg, _ = color(render.get("environment/defaults/default_clear_color"))
        if bg is not None:
            port.window["background"] = bg
        if render.get("textures/canvas_textures/default_texture_filter") in (0, "0") or \
                render.get("textures/canvas_textures/default_texture_filter") is None:
            pass
        root = self.load(self.scene_res)
        nodes = []

        def walk(n):
            nodes.append(n)
            for c in n.children:
                walk(c)
        walk(root)
        port.space = "3d" if sum(1 for n in nodes if n.type in NODE3D or n.type == "ModelInstance") > \
            sum(1 for n in nodes if n.type.endswith("2D") or n.type in ("Sprite", "Label")) else "2d"
        self.input()
        self.emit(root, None)
        cw.flatten_bodies(port)
        self.collision_bits()
        phys = self.project.get("physics", {})
        if port.physics:
            if port.space == "2d":
                g = num(phys.get("2d/default_gravity"), 980)
                d = vec2(phys.get("2d/default_gravity_vector"), (0, 1))
                port.gravity = [d[0] * g, -d[1] * g]
            else:
                g = num(phys.get("3d/default_gravity"), 9.8)
                d = vec3(phys.get("3d/default_gravity_vector"), (0, -1, 0))
                port.gravity = [d[0] * g, d[1] * g, d[2] * g]
        return port

    def input(self):
        port = self.port
        section = self.project.get("input", {})
        for action in section:
            spec = section[action]
            events = spec.get("events", []) if isinstance(spec, dict) else []
            name = re.sub(r"[^A-Za-z0-9_]+", "_", action).strip("_")
            if name.startswith("ui_"):
                continue
            bindings = []
            for ev in events:
                key = godot_event_key(ev)
                if key and key not in bindings:
                    bindings.append(key)
                elif key is None and isinstance(ev, Call):
                    port.note("project.godot", "an input event of %s has no Coldwave key" % action, "bind it by hand")
            port.actions.append(name)
            if bindings:
                port.keys[name] = bindings if len(bindings) > 1 else bindings[0]

    # Things --------------------------------------------------------------------------
    def emit(self, n, parent_thing):
        port = self.port
        t_ = n.type
        if t_ in SHAPES and parent_thing is not None and parent_thing.__dict__.get("_body"):
            self.shape(n, parent_thing, merged=True)
            return
        if t_ in ("Control", "Panel", "Button", "TextureRect", "ColorRect", "HBoxContainer", "VBoxContainer",
                  "MarginContainer", "CenterContainer", "NinePatchRect", "ProgressBar", "TextureButton",
                  "RichTextLabel", "LineEdit", "GridContainer", "PanelContainer", "ScrollContainer"):
            count = self.count(n)
            port.note(n.source, "UI %s '%s' (%d nodes) not converted" % (t_, n.name, count),
                      "rebuild it with Coldwave UI nodes (frost reference ui)")
            return
        name = n.name
        if name in port.by_name and parent_thing is not None:
            name = "%s/%s" % (parent_thing.name, n.name)
        t = port.add(name, n.source)
        if parent_thing is not None:
            t.parent = parent_thing.name
        placed = parent_thing is not None and parent_thing.has("Transform")
        if t_ not in ("Node", "CanvasLayer", "Timer", "AnimationPlayer", "AudioStreamPlayer") or "position" in n.props:
            self.transform(n, t, placed)
        if n.props.get("visible") is False:
            t.set("Opacity", alpha=0)
        if n.groups:
            t.set("Tags", list=", ".join(str(g) for g in n.groups))
        self.node(n, t)
        script = n.props.get("script")
        if script is not None:
            self.script(n, t, script)
        for c in n.children:
            self.emit(c, t)

    def count(self, n):
        return 1 + sum(self.count(c) for c in n.children)

    def transform(self, n, t, placed):
        p = n.props
        if self.port.space == "2d":
            if n.type in ("Label",) and ("offset_left" in p or "offset_top" in p):
                l, top = num(p.get("offset_left")), num(p.get("offset_top"))
                r, b = num(p.get("offset_right"), l), num(p.get("offset_bottom"), top)
                x, y = l, (top + b) / 2
            else:
                x, y = vec2(p.get("position"))
            fy = -y if placed else self.frame[1] - y
            t.set("Transform", x=tidy(x), y=tidy(fy))
            rot = p.get("rotation")
            deg = math.degrees(num(rot)) if rot is not None else num(p.get("rotation_degrees"))
            if abs(deg) > 1e-3:
                t.set("Rotation", angle=tidy(-deg))
            sx, sy = vec2(p.get("scale"), (1.0, 1.0))
            if (sx, sy) != (1.0, 1.0):
                t.set("Scale", x=tidy(sx), y=tidy(sy))
        else:
            tr = p.get("transform")
            pos, q, s = (0.0, 0.0, 0.0), (0, 0, 0, 1), (1.0, 1.0, 1.0)
            if isinstance(tr, Call) and tr.name in ("Transform3D", "Transform") and len(tr.args) >= 12:
                a = [float(v) for v in tr.args[:12]]
                rows = [a[0:3], a[3:6], a[6:9]]
                cols = [[rows[r][c] for r in range(3)] for c in range(3)]
                s = tuple(math.sqrt(sum(v * v for v in col)) or 1.0 for col in cols)
                norm = [[rows[r][c] / s[c] for c in range(3)] for r in range(3)]
                q = cw.quat_from_basis(norm)
                pos = tuple(a[9:12])
            elif "position" in p:
                pos = vec3(p.get("position"))
            fields = {"x": tidy(pos[0]), "y": tidy(pos[1]), "z": tidy(pos[2])}
            if not all(abs(c) < 1e-7 for c in q[:3]):
                fields.update(qx=tidy(q[0]), qy=tidy(q[1]), qz=tidy(q[2]), qw=tidy(q[3]))
            if any(abs(c - 1) > 1e-6 for c in s):
                fields.update(sx=tidy(s[0]), sy=tidy(s[1]), sz=tidy(s[2]))
            t.set("Transform", **fields)

    def picture(self, n, value):
        r = self.resource(n, value)
        if isinstance(r, dict) and r.get("path"):
            res = r["path"]
            rel = self.rel(res)
            if not rel.lower().endswith(".png"):
                self.port.note(n.source, "%s is not a PNG" % rel, "save it as PNG and fix Sprite.image")
            return self.port.asset(rel, self.fs(res)), self.fs(res)
        if isinstance(r, tuple) and r[0].get("type") == "AtlasTexture":
            inner = self.picture(n, r[1].get("atlas"))
            region = r[1].get("region")
            if inner and isinstance(region, Call):
                return inner + (tuple(float(v) for v in region.args[:4]),)
            return inner
        return None

    def node(self, n, t):
        port = self.port
        p = n.props
        ty = n.type
        if ty in ("Sprite2D", "Sprite"):
            pic = self.picture(n, p.get("texture"))
            if not pic:
                port.note(n.source, "Sprite2D '%s' without a picture" % n.name, "")
                return
            fields = {"image": pic[0]}
            size = cw.png_size(pic[1])
            region = pic[2] if len(pic) > 2 else None
            if p.get("region_enabled") and isinstance(p.get("region_rect"), Call):
                region = tuple(float(v) for v in p["region_rect"].args[:4])
            hf, vf = int(num(p.get("hframes"), 1)), int(num(p.get("vframes"), 1))
            if region is None and (hf > 1 or vf > 1) and size:
                fw, fh = size[0] // hf, size[1] // vf
                frame = int(num(p.get("frame"), 0))
                region = ((frame % hf) * fw, (frame // hf) * fh, fw, fh)
            if region:
                fields.update(src_x=int(region[0]), src_y=int(region[1]), src_w=int(region[2]), src_h=int(region[3]))
            w, h = (region[2], region[3]) if region else (size or (0, 0))
            if p.get("flip_h"):
                fields["flip_x"] = True
            if p.get("flip_v"):
                fields["flip_y"] = True
            self.tint(n, t, fields, "tint")
            z = int(num(p.get("z_index"), 0))
            if z:
                fields["layer"] = z
            t.set("Sprite", **fields)
            ox, oy = vec2(p.get("offset"))
            centered = p.get("centered", True)
            px, py = ox, -oy
            if centered is False:
                px, py = px + w / 2, py - h / 2
            if px or py:
                # The picture's centre sits (px, py) from Transform: the point on Transform is the opposite.
                t.set("Pivot", x=tidy(-px), y=tidy(-py))
        elif ty == "AnimatedSprite2D":
            frames = self.resource(n, p.get("sprite_frames"))
            anim = str(p.get("animation", "default"))
            first = None
            if isinstance(frames, tuple):
                for a in frames[1].get("animations", []) or []:
                    if isinstance(a, dict) and (str(a.get("name")) == anim or first is None):
                        fl = a.get("frames") or []
                        if fl and isinstance(fl[0], dict):
                            first = fl[0].get("texture")
                        if str(a.get("name")) == anim:
                            break
            pic = self.picture(n, first) if first is not None else None
            if pic:
                fields = {"image": pic[0]}
                if len(pic) > 2:
                    r = pic[2]
                    fields.update(src_x=int(r[0]), src_y=int(r[1]), src_w=int(r[2]), src_h=int(r[3]))
                z = int(num(p.get("z_index"), 0))
                if z:
                    fields["layer"] = z
                if p.get("flip_h"):
                    fields["flip_x"] = True
                t.set("Sprite", **fields)
            port.note(n.source, "AnimatedSprite2D '%s': its first frame of '%s' was placed" % (n.name, anim),
                      "animate by a script changing Sprite.src_x/src_y or frame (frost reference animation)")
        elif ty == "Label":
            fields = {"text": str(p.get("text", "")), "align": 0}
            fs = num(p.get("theme_override_font_sizes/font_size"), 16)
            fields["size"] = max(1, int(round(fs / 8)))
            c, _ = color(p.get("theme_override_colors/font_color"))
            if c is not None:
                fields["color"] = c
            t.set("Text", **fields)
        elif ty in ("ColorRect",):
            pass
        elif ty in ("Camera2D",):
            zx, zy = vec2(p.get("zoom"), (1.0, 1.0))
            zoom = zx if self.format >= 3 else (1.0 / zx if zx else 1.0)
            t.set("Camera", zoom=tidy(zoom))
            if p.get("anchor_mode") == 0:
                port.note(n.source, "Camera2D with a fixed top-left anchor", "move the camera by half the frame")
        elif ty in ("Camera3D", "Camera"):
            t.set("Camera", fov=tidy(num(p.get("fov"), 75)), near=tidy(num(p.get("near"), 0.05)), far=tidy(num(p.get("far"), 4000)))
        elif ty in ("DirectionalLight3D", "OmniLight3D", "SpotLight3D", "DirectionalLight", "OmniLight", "SpotLight"):
            kind = "sun" if "Directional" in ty else ("point" if "Omni" in ty else "spot")
            c, _ = color(p.get("light_color"))
            fields = {"kind": kind, "color": c if c is not None else cw.Color(0xFFFFFF), "energy": tidy(num(p.get("light_energy"), 1))}
            if kind == "point":
                fields["range"] = tidy(num(p.get("omni_range"), 5))
            if kind == "spot":
                fields["range"] = tidy(num(p.get("spot_range"), 5))
                fields["outer"] = tidy(num(p.get("spot_angle"), 45))
                fields["inner"] = tidy(num(p.get("spot_angle"), 45) * 0.8)
            if p.get("shadow_enabled"):
                fields["shadows"] = True
            t.set("Light", **fields)
        elif ty in ("MeshInstance3D", "MeshInstance"):
            mesh = self.resource(n, p.get("mesh"))
            if isinstance(mesh, tuple):
                mtype = mesh[0].get("type")
                prim = {"BoxMesh": "box", "SphereMesh": "sphere", "CylinderMesh": "cylinder", "CapsuleMesh": "capsule",
                        "PlaneMesh": "plane"}.get(mtype)
                if prim:
                    t.set("Mesh", file=prim)
                    size = {"BoxMesh": vec3(mesh[1].get("size"), (1, 1, 1)),
                            "PlaneMesh": (vec2(mesh[1].get("size"), (2, 2))[0], 1, vec2(mesh[1].get("size"), (2, 2))[1]),
                            "SphereMesh": (2 * num(mesh[1].get("radius"), 0.5), num(mesh[1].get("height"), 1), 2 * num(mesh[1].get("radius"), 0.5)),
                            "CylinderMesh": (2 * num(mesh[1].get("top_radius"), 0.5), num(mesh[1].get("height"), 2), 2 * num(mesh[1].get("top_radius"), 0.5)),
                            "CapsuleMesh": (2 * num(mesh[1].get("radius"), 0.5), num(mesh[1].get("height"), 2) / 2, 2 * num(mesh[1].get("radius"), 0.5))}[mtype]
                    self.scale_by(t, size)
                    mat = self.resource(n, mesh[1].get("material")) or self.resource(n, p.get("surface_material_override/0"))
                    if isinstance(mat, tuple):
                        c, _ = color(mat[1].get("albedo_color"))
                        if c is not None and c != 0xFFFFFF:
                            t.set("Tint", color=c)
                else:
                    port.note(n.source, "mesh %s on '%s'" % (mtype, n.name), "export it as glTF and name it in Mesh.file")
            elif isinstance(mesh, dict) and mesh.get("path"):
                self.model(n, t, mesh["path"])
        elif ty == "ModelInstance":
            self.model(n, t, p["__model"])
        elif ty in ("CharacterBody2D", "KinematicBody2D", "CharacterBody3D", "KinematicBody"):
            t.set("Mover")
            t._body = True
            port.physics = True
        elif ty in ("RigidBody2D", "RigidBody3D", "RigidBody"):
            fields = {"kind": "dynamic"}
            gs = num(p.get("gravity_scale"), 1)
            if gs != 1:
                fields["gravity"] = tidy(gs)
            if p.get("lock_rotation"):
                fields["fixed"] = True
            if p.get("freeze") or p.get("mode") in (1, 3):
                fields["kind"] = "kinematic" if p.get("freeze_mode") == 1 else "static"
            ld = num(p.get("linear_damp"), 0)
            if ld > 0:
                fields["damping"] = tidy(ld)
            t.set("Body", **fields)
            t._body = True
            port.physics = True
        elif ty in ("StaticBody2D", "StaticBody3D", "StaticBody"):
            t._body = True
            port.physics = True
        elif ty in ("AnimatableBody2D", "AnimatableBody3D"):
            t.set("Body", kind="kinematic")
            t._body = True
            port.physics = True
        elif ty in ("Area2D", "Area3D", "Area"):
            t._body = True
            t._sensor = True
            port.physics = True
        elif ty in SHAPES:
            self.shape(n, t, merged=False)
        elif ty in ("AudioStreamPlayer", "AudioStreamPlayer2D", "AudioStreamPlayer3D"):
            r = self.resource(n, p.get("stream"))
            if isinstance(r, dict) and r.get("path"):
                rel = self.rel(r["path"])
                if rel.lower().endswith((".wav", ".ogg")):
                    port.sounds.append(port.asset(rel, self.fs(r["path"])))
                    todo = "sound.play(\"%s\") or music.play from a script" % rel
                else:
                    todo = "%s: convert to .wav or .ogg" % rel
                port.note(n.source, "%s '%s'%s" % (ty, n.name, " (autoplay)" if p.get("autoplay") else ""), todo)
        elif ty in GROUPS:
            pass
        else:
            port.note(n.source, "%s '%s'" % (ty, n.name), NOTES.get(ty, "no automatic equivalent"))
        if hasattr(t, "_body"):
            self.layers(n, t)

    def layers(self, n, t):
        t._layer = int(num(n.props.get("collision_layer"), 1))
        t._mask = int(num(n.props.get("collision_mask"), 1))

    def scale_by(self, t, size):
        tr = t.components["Transform"]
        for k, v in zip(("sx", "sy", "sz"), size):
            if abs(v - 1) > 1e-6:
                tr[k] = tidy(tr.get(k, 1) * v)

    def model(self, n, t, res):
        rel = self.rel(res)
        if rel.lower().endswith((".glb", ".gltf")):
            t.set("Mesh", file=self.port.asset(rel, self.fs(res)))
        else:
            glb = os.path.splitext(rel)[0] + ".glb"
            t.set("Mesh", file=glb)
            self.port.note(n.source, "%s is not glTF: the scene names %s" % (rel, glb),
                           "python3 -I models.py %s %s" % (rel, glb))

    def tint(self, n, t, fields, key):
        c, a = color(n.props.get("modulate"))
        c2, a2 = color(n.props.get("self_modulate"))
        if c2 is not None:
            c, a = (c2 if c is None else cw.Color(((c >> 16) * (c2 >> 16) // 255) << 16 | ((c >> 8 & 255) * (c2 >> 8 & 255) // 255) << 8 | (c & 255) * (c2 & 255) // 255)), a * a2
        if c is not None and c != 0xFFFFFF:
            fields[key] = c
        if a < 1:
            t.set("Opacity", alpha=tidy(a))

    def shape(self, n, t, merged):
        port = self.port
        if t.has("Collider"):
            port.note(n.source, "'%s' has more than one shape: only the first was kept" % t.name,
                      "a child thing for each other shape, or one shape that covers them")
            return
        if n.props.get("disabled"):
            port.note(n.source, "a disabled shape on '%s' was skipped" % t.name, "")
            return
        p = n.props
        fields = None
        twod = self.port.space == "2d"
        if n.type == "CollisionPolygon2D":
            pts = p.get("polygon")
            vals = [float(v) for v in pts.args] if isinstance(pts, Call) else []
            pairs = list(zip(vals[0::2], vals[1::2]))
            if 3 <= len(pairs) <= 8:
                fields = {"shape": "polygon", "points": " ".join("%s,%s" % (tidy(x), tidy(-y)) for x, y in pairs)}
            else:
                port.note(n.source, "a polygon of %d points on '%s'" % (len(pairs), t.name), "split it into convex pieces of 3 to 8")
                return
        else:
            r = self.resource(n, p.get("shape"))
            if not isinstance(r, tuple):
                port.note(n.source, "a shape on '%s' that is not in the file" % t.name, "")
                return
            st, sp = r[0].get("type"), r[1]
            if st == "RectangleShape2D":
                w, h = vec2(sp.get("size"), (20, 20))
                if "extents" in sp:
                    w, h = (2 * v for v in vec2(sp.get("extents"), (10, 10)))
                fields = {"shape": "box", "w": tidy(w), "h": tidy(h)}
            elif st == "CircleShape2D":
                fields = {"shape": "circle", "w": tidy(2 * num(sp.get("radius"), 10))}
            elif st == "CapsuleShape2D":
                rr = num(sp.get("radius"), 10)
                hh = num(sp.get("height"), 30)
                if self.format < 3:
                    hh += 2 * rr
                fields = {"shape": "capsule", "w": tidy(2 * rr), "h": tidy(hh)}
            elif st in ("BoxShape3D", "BoxShape"):
                size = vec3(sp.get("size"), (1, 1, 1))
                fields = {"shape": "box", "w": tidy(size[0]), "h": tidy(size[1]), "d": tidy(size[2])}
            elif st in ("SphereShape3D", "SphereShape"):
                fields = {"shape": "sphere", "w": tidy(2 * num(sp.get("radius"), 0.5))}
            elif st in ("CapsuleShape3D", "CapsuleShape"):
                rr = num(sp.get("radius"), 0.5)
                fields = {"shape": "capsule", "w": tidy(2 * rr), "h": tidy(num(sp.get("height"), 2)), "d": tidy(2 * rr)}
            elif st in ("CylinderShape3D",):
                rr = num(sp.get("radius"), 0.5)
                fields = {"shape": "cylinder", "w": tidy(2 * rr), "h": tidy(num(sp.get("height"), 2)), "d": tidy(2 * rr)}
            else:
                port.note(n.source, "shape %s on '%s'" % (st, t.name), "a box, circle or capsule that covers it")
                return
        if merged:
            off = vec2(p.get("position")) if twod else vec3(p.get("position"))
            if any(abs(v) > 1e-6 for v in off) or ("transform" in p and not twod):
                port.note(n.source, "shape offset on '%s' dropped (Coldwave centres the collider on Transform)" % t.name,
                          "move the body so the shape is centred, or offset its sprite with Pivot")
            if p.get("rotation") or p.get("scale"):
                port.note(n.source, "a turned or scaled shape on '%s'" % t.name, "size the collider by hand")
        if getattr(t, "_sensor", False):
            fields["sensor"] = True
        if p.get("one_way_collision"):
            fields["one_way"] = True
        t.set("Collider", **fields)
        if not merged:
            t._layer, t._mask = 1, 1
        port.physics = True

    def collision_bits(self):
        cols = [t for t in self.port.things if t.has("Collider")]
        pairs = {(getattr(t, "_layer", 1), getattr(t, "_mask", 1)) for t in cols}
        if pairs <= {(1, 1)}:
            return
        for t in cols:
            layer, mask = getattr(t, "_layer", 1), getattr(t, "_mask", 1)
            if (layer | mask) >> 16:
                self.port.note(t.source, "collision layers above 16 on '%s' were dropped" % t.name, "renumber its layers")
            c = t.components["Collider"]
            if layer & 0xFFFF != 1:
                c["layer"] = layer & 0xFFFF or 1
            c["mask"] = mask & 0xFFFF

    def script(self, n, t, value):
        r = self.resource(n, value)
        if not isinstance(r, dict) or not r.get("path"):
            self.port.note(n.source, "a script inside the scene on '%s'" % n.name, "move it to a .gd file, then port it")
            return
        res = r["path"]
        rel = self.rel(res)
        stem = os.path.splitext(os.path.basename(rel))[0]
        cname = "".join(part.capitalize() for part in re.split(r"[^A-Za-z0-9]+", stem) if part) or "Script"
        exported = self.exports(self.fs(res))
        self.port.declare(cname, {k: v for k, v in exported.items()}, rel)
        values = {}
        for k, default in exported.items():
            if k in n.props:
                v = n.props[k]
                if isinstance(default, bool):
                    values[k] = bool(v)
                elif isinstance(default, float):
                    values[k] = Float(num(v))
                elif isinstance(default, int):
                    values[k] = int(num(v))
                elif isinstance(default, str) and isinstance(v, str):
                    values[k] = v
        t.set(cname, **{k: v for k, v in values.items() if v != exported[k]})

    def exports(self, path):
        if path in self.script_vars:
            return self.script_vars[path]
        out = {}
        try:
            with open(path, "r", encoding="utf-8", errors="replace") as f:
                text = f.read()
        except OSError:
            text = ""
        pat = re.compile(r"^\s*(?:@export(?:_\w+)?(?:\([^)]*\))?\s+|export(?:\s*\(([^)]*)\))?\s+)(?:@\w+\s+)*var\s+(\w+)"
                         r"\s*(?::\s*(\w+))?\s*(?::?=\s*([^#\n]+))?", re.M)
        for m in pat.finditer(text):
            hint, name, typ, default = m.group(1), m.group(2), m.group(3), (m.group(4) or "").strip()
            typ = (typ or (hint or "").split(",")[0].strip() or "").lower()
            v = parse_value(default) if default else None
            if typ == "float" or (typ == "" and isinstance(v, float)):
                out[name] = Float(num(v))
            elif typ == "int" or (typ == "" and isinstance(v, int) and not isinstance(v, bool)):
                out[name] = int(num(v))
            elif typ == "bool" or isinstance(v, bool):
                out[name] = bool(v)
            elif typ in ("string", "stringname") or isinstance(v, str):
                out[name] = v if isinstance(v, str) else ""
        self.script_vars[path] = out
        return out


GODOT_KEYS = {4194319: "Left", 4194321: "Right", 4194320: "Up", 4194322: "Down", 32: "Space", 4194309: "Enter",
              4194310: "Enter", 4194305: "Escape", 4194306: "Tab", 4194308: "Backspace", 4194312: "Delete",
              4194325: "ShiftLeft", 4194326: "ControlLeft", 4194328: "AltLeft",
              # Godot 3's scancodes
              16777231: "Left", 16777233: "Right", 16777232: "Up", 16777234: "Down", 16777221: "Enter",
              16777217: "Escape", 16777218: "Tab", 16777237: "ShiftLeft", 16777238: "ControlLeft", 16777240: "AltLeft"}
for _f in range(12):
    GODOT_KEYS[4194332 + _f] = "F%d" % (_f + 1)


def godot_event_key(ev):
    if not isinstance(ev, Call) or ev.name != "Object" or not ev.args:
        return None
    kind = ev.args[0]
    props = {}
    rest = ev.args[1:]
    for i in range(0, len(rest) - 1, 2):
        props[str(rest[i])] = rest[i + 1]
    if kind == "InputEventKey":
        code = int(num(props.get("physical_keycode") or props.get("keycode") or props.get("scancode")
                       or props.get("physical_scancode"), 0))
        if 48 <= code <= 57 or 65 <= code <= 90:
            return chr(code)
        if 97 <= code <= 122:
            return chr(code - 32)
        return GODOT_KEYS.get(code)
    if kind == "InputEventMouseButton":
        return {1: "MouseLeft", 2: "MouseRight", 3: "MouseMiddle"}.get(int(num(props.get("button_index"), 0)))
    if kind == "InputEventJoypadButton":
        i = int(num(props.get("button_index"), -1))
        order = ["PadA", "PadB", "PadX", "PadY", "PadSelect", None, "PadStart", "PadL3", "PadR3", "PadL1", "PadR1",
                 "PadUp", "PadDown", "PadLeft", "PadRight"]
        return order[i] if 0 <= i < len(order) else None
    if kind == "InputEventJoypadMotion":
        axis = int(num(props.get("axis"), -1))
        return {0: "PadLeftX", 1: "PadLeftY", 2: "PadRightX", 3: "PadRightY", 4: "PadL2", 5: "PadR2"}.get(axis)
    return None


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("project")
    ap.add_argument("scene")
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
        print("godot_scene: refusing to write inside the Godot project; choose an output folder outside it", file=sys.stderr)
        return 2
    conv = Converter(args.project, args.scene, args)
    port = conv.run()
    port.basic_keys = args.basic_keys
    report = port.write(out, args.scene_file, project=not args.no_project, copy_assets=not args.no_copy,
                        header="Converted from Godot (%s) by port-from-godot/godot_scene.py. Edit freely." % conv.rel(conv.scene_res))
    print(cw.summary(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
