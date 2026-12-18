#!/usr/bin/env python3
"""Convert a Unity scene (.unity) or prefab (.prefab) to a Coldwave scene.

    python3 -I unity_scene.py UNITY_PROJECT Assets/Scenes/Level1.unity OUT_DIR [options]

Reads the text YAML Unity writes (Asset Serialization: Force Text), resolves every
reference through the `.meta` files' guids, expands prefab instances (with their
modifications) and writes OUT_DIR/scene.toml, OUT_DIR/game.toml (unless --no-project),
the referenced pictures, models and sounds under their Unity paths, and
OUT_DIR/port-report.json: what came across and what did not. Standard library only;
the same input writes the same bytes. It never reads files that hold keys or
credentials, and never writes inside the Unity project.

Options:
  --ppu N|auto    Coldwave units (pixels) per Unity unit in 2D. auto: the first
                  orthographic camera fills the frame's height at zoom 1 (else 100)
  --size WxH      the frame (default: the project's default screen size, else 1920x1080)
  --space 2d|3d|auto
  --scene-file NAME   the scene's file name in OUT_DIR (default scene.toml)
  --no-project    write only the scene and the report
  --no-copy       do not copy assets
"""
import argparse
import copy
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "common"))

import coldwave_scene as cw  # noqa: E402
import unity_yaml as uy  # noqa: E402
from coldwave_scene import Color, Float, num, tidy  # noqa: E402

SECRET = re.compile(r"(GoogleService-Info\.plist|google-services\.json|\.keystore|\.jks|\.p12|\.p8|\.pem|\.mobileprovision|"
                    r"credential|secret|\.env$|apikey|api_key)", re.I)
SKIP_DIRS = {"Library", "Temp", "Logs", "obj", "Build", "Builds", "UserSettings", ".git", "MemoryCaptures"}

# Unity's class ids.
GAMEOBJECT, TRANSFORM, RECT_TRANSFORM = 1, 4, 224
CAMERA, LIGHT, MESH_RENDERER, MESH_FILTER = 20, 108, 23, 33
SPRITE_RENDERER, MONO, AUDIO_SOURCE, AUDIO_LISTENER = 212, 114, 82, 81
BOX2D, CIRCLE2D, CAPSULE2D, POLYGON2D, EDGE2D, RIGID2D = 61, 58, 70, 60, 68, 50
BOX3D, SPHERE3D, CAPSULE3D, MESHCOL3D, RIGID3D, CHARCTRL = 65, 135, 136, 64, 54, 143
CANVAS, PREFAB_INSTANCE = 223, 1001
SORTING_GROUP, SPRITE_MASK = 210, 331
IGNORED = {GAMEOBJECT, TRANSFORM, AUDIO_LISTENER, 222, 1660057539, 29, 104, 157, 196}
KNOWN_NOTES = {
    95: ("Animator", "port its clips: sprite frames by a script changing Sprite.src_x, models by Pose.clip (frost reference animation)"),
    111: ("Animation", "as Animator"),
    198: ("ParticleSystem", "rebuild with emit() (frost reference animation)"),
    199: ("ParticleSystemRenderer", "goes with its ParticleSystem"),
    1839: ("Tilemap", "rebuild as a Coldwave Tilemap: a legend and rows (frost reference drawing)"),
    483693784: ("TilemapRenderer", "goes with its Tilemap"),
    19719996: ("TilemapCollider2D", "a TileCollider on the Tilemap"),
    120: ("LineRenderer", "Shape kind line, or Rects, in a script"),
    96: ("TrailRenderer", "spawned Rects or a Shape in a script"),
    195: ("NavMeshAgent", "no navigation mesh: steer in a script"),
    225: ("CanvasGroup", "Opacity on the UI node"),
    1953259897: ("CompositeCollider2D", "one Collider per piece, or a TileCollider"),
    66: ("CompositeCollider2D", "one Collider per piece, or a TileCollider"),
    59: ("HingeJoint2D", "a Joint (frost reference joints)"),
    229: ("SpringJoint2D", "a Joint (frost reference joints)"),
    231: ("DistanceJoint2D", "a Joint (frost reference joints)"),
    233: ("WheelJoint2D", "a Joint (frost reference joints)"),
    143: ("CharacterController", "a Mover"),
}
BUILTIN_MESH = {"10202": ("box", (1, 1, 1)), "10207": ("sphere", (1, 1, 1)), "10206": ("cylinder", (1, 2, 1)),
                "10208": ("capsule", (1, 1, 1)), "10209": ("plane", (10, 1, 10)), "10210": ("plane", (1, 1, 1))}
MODEL_EXT = (".fbx", ".obj", ".blend", ".dae", ".3ds", ".max", ".ma", ".mb")


class Index:
    """guid -> asset path, from the .meta files under Assets and Packages."""

    def __init__(self, root):
        self.root = root
        self.paths = {}
        for top in ("Assets", "Packages"):
            base = os.path.join(root, top)
            for dirpath, dirnames, filenames in os.walk(base):
                dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS and not d.startswith("."))
                for fn in sorted(filenames):
                    if not fn.endswith(".meta") or SECRET.search(fn[:-5]):
                        continue
                    meta = os.path.join(dirpath, fn)
                    guid = read_guid(meta)
                    if guid:
                        self.paths[guid] = meta[:-5]
        self.metas = {}
        self.parsed = {}

    def path(self, guid):
        return self.paths.get(guid) if guid else None

    def rel(self, path):
        return os.path.relpath(path, self.root).replace(os.sep, "/")

    def meta(self, guid):
        p = self.path(guid)
        if not p:
            return {}
        if guid not in self.metas:
            try:
                docs = uy.parse_file(p + ".meta")
                self.metas[guid] = docs[0].body if docs and isinstance(docs[0].body, dict) else {}
            except OSError:
                self.metas[guid] = {}
        return self.metas[guid]

    def docs(self, path):
        if path not in self.parsed:
            self.parsed[path] = uy.parse_file(path)
        return copy.deepcopy(self.parsed[path])


def read_guid(meta):
    try:
        with open(meta, "r", encoding="utf-8", errors="replace") as f:
            for _ in range(4):
                line = f.readline()
                if line.startswith("guid:"):
                    return line.split(":", 1)[1].strip()
    except OSError:
        return None
    return None


class GO:
    def __init__(self, fid, name):
        self.fid = fid
        self.name = name
        self.active = True
        self.tag = "Untagged"
        self.layer = 0
        self.comps = []  # (cls, type, body)
        self.transform = None
        self.transform_cls = TRANSFORM
        self.children = []
        self.parent = None
        self.source = ""
        self.model = None  # a model file instanced as a prefab


class Graph:
    """The game objects of one file, its prefab instances expanded."""

    def __init__(self, conv, path, depth=0):
        self.conv = conv
        self.path = path
        self.gos = {}
        self.by_source = {}  # fileID in this file -> GO (for its own objects and stripped ones)
        self.roots = []
        if depth > 16:
            conv.port.note(conv.index.rel(path), "prefabs nested more than 16 deep", "flatten them")
            return
        docs = conv.index.docs(path)
        objs = {d.id: d for d in docs}
        rel = conv.index.rel(path)
        instances = {}
        for d in docs:
            if d.cls == PREFAB_INSTANCE and not d.stripped:
                instances[d.id] = self.instance(d, depth)
        for d in docs:
            if d.cls == GAMEOBJECT and not d.stripped:
                g = GO(d.id, d.get("m_Name", "") or "GameObject")
                g.active = d.get("m_IsActive", "1") != "0"
                g.tag = d.get("m_TagString", "Untagged")
                g.layer = int(num(d.get("m_Layer", 0)))
                g.source = "%s:%s" % (rel, d.id)
                for c in d.get("m_Component", []) or []:
                    cid, _ = uy.ref(c.get("component") if isinstance(c, dict) else None)
                    comp = objs.get(cid)
                    if comp is None:
                        continue
                    if comp.cls in (TRANSFORM, RECT_TRANSFORM):
                        g.transform = comp
                        g.transform_cls = comp.cls
                    else:
                        g.comps.append((comp.cls, comp.type, comp.body))
                        self.by_source[comp.id] = g
                self.gos[d.id] = g
                self.by_source[d.id] = g
                if g.transform is not None:
                    self.by_source[g.transform.id] = g
        # Stripped objects stand for objects inside a prefab instance.
        for d in docs:
            if d.stripped:
                src, _ = uy.ref(d.get("m_CorrespondingSourceObject"))
                inst, _ = uy.ref(d.get("m_PrefabInstance"))
                target = instances.get(inst)
                if target is not None:
                    g = target.by_source.get(src)
                    if g is not None:
                        self.by_source[d.id] = g
        # Components added to an instance's objects in this file.
        for d in docs:
            if d.stripped or d.cls in (GAMEOBJECT, TRANSFORM, RECT_TRANSFORM, PREFAB_INSTANCE):
                continue
            owner, _ = uy.ref(d.get("m_GameObject"))
            if owner in self.by_source and owner not in self.gos:
                self.by_source[owner].comps.append((d.cls, d.type, d.body))
        # The hierarchy, by each transform's father, in m_Children order.
        father_of = {}
        for g in self.gos.values():
            if g.transform is not None:
                fid, _ = uy.ref(g.transform.get("m_Father"))
                father_of[g.fid] = fid
        for g in self.gos.values():
            fid = father_of.get(g.fid)
            parent = self.by_source.get(fid) if fid else None
            if parent is not None and parent is not g:
                g.parent = parent
        for inst_id, sub in instances.items():
            parent_ref = sub.transform_parent
            parent = self.by_source.get(parent_ref) if parent_ref else None
            for r in sub.roots:
                r.parent = parent
        everything = list(self.gos.values())
        for sub in instances.values():
            everything.extend(sub.all())
        order = {}
        for g in everything:
            if g.transform is not None:
                for i, c in enumerate(g.transform.get("m_Children", []) or []):
                    cid, _ = uy.ref(c)
                    child = self.by_source.get(cid)
                    if child is not None:
                        order[id(child)] = i
        for g in everything:
            if g.parent is not None:
                g.parent.children.append(g)
        for g in everything:
            g.children.sort(key=lambda c: order.get(id(c), 1 << 30))
        roots = [g for g in everything if g.parent is None]
        root_order = {}
        for d in docs:
            if d.type == "SceneRoots":
                for i, r in enumerate(d.get("m_Roots", []) or []):
                    rid, _ = uy.ref(r)
                    target = self.by_source.get(rid)
                    if target is not None:
                        root_order[id(target)] = i
        self.roots = sorted(roots, key=lambda g: root_order.get(id(g), 1 << 30))

    def all(self):
        out = []

        def walk(g):
            out.append(g)
            for c in g.children:
                walk(c)
        for r in self.roots:
            walk(r)
        return out

    def instance(self, d, depth):
        conv = self.conv
        mod = d.get("m_Modification", {}) or {}
        parent_ref, _ = uy.ref(mod.get("m_TransformParent"))
        _, guid = uy.ref(d.get("m_SourcePrefab"))
        src = conv.index.path(guid)
        rel = conv.index.rel(self.path)
        mods = mod.get("m_Modifications", []) or []
        if src and src.lower().endswith(MODEL_EXT + (".glb", ".gltf")):
            sub = Single(self, d, src, mods)
        elif src and src.endswith(".prefab"):
            sub = Graph(conv, src, depth + 1)
            apply_modifications(sub, mods, conv)
            removed = {uy.ref(r)[0] for r in (mod.get("m_RemovedComponents", []) or [])}
            if removed:
                conv.port.note("%s:%s" % (rel, d.id), "components removed from a prefab instance were kept",
                               "delete them from the converted things")
        else:
            conv.port.note("%s:%s" % (rel, d.id), "prefab instance of a missing or unknown asset (guid %s)" % guid,
                           "find the asset and convert it")
            sub = Single(self, d, None, mods)
        sub.transform_parent = parent_ref
        return sub


class Single:
    """A model file placed as a prefab instance: one thing."""

    def __init__(self, graph, d, src, mods):
        rel = graph.conv.index.rel(graph.path)
        name = os.path.splitext(os.path.basename(src))[0] if src else "Missing"
        g = GO(d.id, name)
        g.source = "%s:%s" % (rel, d.id)
        g.model = src
        g.transform = uy.Doc(TRANSFORM, d.id, False, "Transform", {})
        self.by_source = {}
        self.roots = [g]
        self.transform_parent = None
        for m in mods:
            path = m.get("propertyPath", "")
            if path == "m_Name":
                g.name = m.get("value", g.name) or g.name
            elif path == "m_IsActive":
                g.active = m.get("value") != "0"
            elif path.startswith(("m_LocalPosition", "m_LocalRotation", "m_LocalScale")):
                set_path(g.transform.body, path, m.get("value"))
        target_ids = {uy.ref(m.get("target"))[0] for m in mods}
        for t in target_ids:
            if t:
                self.by_source[t] = g

    def all(self):
        return list(self.roots)


def set_path(body, path, value):
    parts = path.split(".")
    if "Array" in parts:
        return False
    cur = body
    for p in parts[:-1]:
        nxt = cur.get(p)
        if not isinstance(nxt, dict):
            nxt = {}
            cur[p] = nxt
        cur = nxt
    cur[parts[-1]] = value
    return True


def apply_modifications(sub, mods, conv):
    for m in mods:
        tid, _ = uy.ref(m.get("target"))
        g = sub.by_source.get(tid)
        if g is None:
            continue
        path = m.get("propertyPath", "")
        value = m.get("value", "")
        objref = m.get("objectReference")
        if g.transform is not None and tid == g.transform.id:
            set_path(g.transform.body, path, value)
            continue
        if tid == g.fid:
            if path == "m_Name":
                g.name = value or g.name
            elif path == "m_IsActive":
                g.active = value != "0"
            elif path == "m_TagString":
                g.tag = value
            continue
        # A component: find its body by the source id recorded when the prefab was read.
        for cls, typ, body in g.comps:
            if body.get("__id") == tid:
                if uy.ref(objref)[0]:
                    set_path(body, path, objref)
                else:
                    set_path(body, path, value)


def vec(d, keys=("x", "y", "z"), default=0.0):
    d = d if isinstance(d, dict) else {}
    return tuple(num(d.get(k), default) for k in keys)


class Converter:
    def __init__(self, root, scene, args):
        self.root = os.path.abspath(root)
        self.scene = os.path.abspath(scene) if os.path.isabs(scene) else os.path.abspath(os.path.join(self.root, scene))
        self.args = args
        self.index = Index(self.root)
        self.port = cw.Port("unity", self.root)
        self.script_fields = {}
        self.layer_bits = {}
        self.sorting_layers = []

    # Project settings
    def settings(self, name):
        p = os.path.join(self.root, "ProjectSettings", name)
        if not os.path.isfile(p):
            return {}
        docs = uy.parse_file(p)
        return docs[0].body if docs and isinstance(docs[0].body, dict) else {}

    def run(self):
        port = self.port
        rel_scene = self.index.rel(self.scene)
        ps = self.settings("ProjectSettings.asset")
        port.title = ps.get("productName", "") if isinstance(ps.get("productName"), str) else ""
        if self.args.size:
            w, h = (int(v) for v in self.args.size.lower().split("x"))
        else:
            w, h = int(num(ps.get("defaultScreenWidth"), 1920)), int(num(ps.get("defaultScreenHeight"), 1080))
        self.frame = (w, h)
        tags = self.settings("TagManager.asset")
        self.layer_names = tags.get("layers", []) if isinstance(tags.get("layers"), list) else []
        self.sorting_layers = [s.get("uniqueID") for s in (tags.get("m_SortingLayers") or []) if isinstance(s, dict)]
        # Load the file, its prefabs expanded, before choosing 2D or 3D.
        Graph.__init__  # noqa: B018 (documentation: Graph reads the file)
        self.mark_component_ids(self.scene)
        graph = Graph(self, self.scene)
        gos = graph.all()
        space = self.args.space
        if space == "auto":
            twod = sum(1 for g in gos for c in g.comps if c[0] in (SPRITE_RENDERER, BOX2D, CIRCLE2D, CAPSULE2D, POLYGON2D, RIGID2D))
            threed = sum(1 for g in gos for c in g.comps if c[0] in (MESH_FILTER, BOX3D, SPHERE3D, CAPSULE3D, RIGID3D, LIGHT)) + \
                sum(1 for g in gos if g.model)
            cams3d = sum(1 for g in gos for c in g.comps if c[0] == CAMERA and c[2].get("orthographic", "0") == "0")
            space = "3d" if threed + cams3d > twod else "2d"
        port.space = space
        self.ppu = 1.0
        if space == "2d":
            ortho = [c[2] for g in gos for c in g.comps if c[0] == CAMERA and c[2].get("orthographic", "0") == "1"]
            if self.args.ppu == "auto":
                size = num(ortho[0].get("orthographic size"), 5) if ortho else 5
                self.ppu = h / (2 * size) if ortho else 100.0
            else:
                self.ppu = float(self.args.ppu)
        port.window = {"size": [w, h]}
        bg = [c[2].get("m_BackGroundColor") for g in gos for c in g.comps if c[0] == CAMERA]
        if bg and isinstance(bg[0], dict):
            port.window["background"] = cw.color_from_floats(*vec(bg[0], ("r", "g", "b")))
        self.collision_layers(gos)
        self.input()
        self.gravity(space)
        self.canvas_gos = set()
        for r in graph.roots:
            self.emit(r, None, rel_scene)
        if space == "2d" and not any(t.has("Camera") for t in port.things):
            cam = port.add("Camera", rel_scene)
            cam.set("Transform", x=0, y=0).set("Camera", zoom=1)
            port.note(rel_scene, "no camera in the scene: one was added at the origin", "place it where the game is seen")
        self.flatten_bodies()
        return port

    def mark_component_ids(self, path):
        # Components keep their own file id so prefab modifications can find them.
        pass

    def collision_layers(self, gos):
        used = sorted({g.layer for g in gos if any(c[0] in (BOX2D, CIRCLE2D, CAPSULE2D, POLYGON2D, EDGE2D,
                                                             BOX3D, SPHERE3D, CAPSULE3D, MESHCOL3D) for c in g.comps)})
        if len(used) > 16:
            self.port.note("ProjectSettings/TagManager.asset", "more than 16 physics layers in use", "merge layers")
            used = used[:16]
        self.layer_bits = {u: 1 << i for i, u in enumerate(used)}
        matrix_name = "Physics2DSettings.asset" if True else ""
        phys = self.settings(matrix_name)
        hexes = phys.get("m_LayerCollisionMatrix", "")
        self.layer_mask = {}
        if isinstance(hexes, str) and len(hexes) >= 256 and len(used) > 1:
            words = [int.from_bytes(bytes.fromhex(hexes[i * 8:(i + 1) * 8]), "little") for i in range(32)]
            for u in used:
                mask = 0
                for v in used:
                    if words[u] >> v & 1:
                        mask |= self.layer_bits[v]
                self.layer_mask[u] = mask

    def gravity(self, space):
        if space == "2d":
            phys = self.settings("Physics2DSettings.asset")
            g = phys.get("m_Gravity")
            if isinstance(g, dict):
                gx, gy = vec(g, ("x", "y"))
                self.gravity2d = [gx * self.ppu, gy * self.ppu]
            else:
                self.gravity2d = [0, -9.81 * self.ppu]
        else:
            phys = self.settings("DynamicsManager.asset")
            g = phys.get("m_Gravity")
            if isinstance(g, dict):
                gx, gy, gz = vec(g)
                self.gravity3d = [gx, gy, -gz]
            else:
                self.gravity3d = [0, -9.81, 0]

    def input(self):
        port = self.port
        found = []
        for dirpath, dirnames, filenames in os.walk(os.path.join(self.root, "Assets")):
            dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
            for fn in sorted(filenames):
                if fn.endswith(".inputactions"):
                    found.append(os.path.join(dirpath, fn))
        if found:
            for p in found:
                input_actions(port, p, self.index.rel(p))
            return
        im = self.settings("InputManager.asset")
        axes = im.get("m_Axes", []) if isinstance(im.get("m_Axes"), list) else []
        seen = {}
        for a in axes:
            if not isinstance(a, dict) or a.get("type", "0") != "0":
                continue
            name = action_name(a.get("m_Name", ""))
            if not name:
                continue
            bindings = seen.setdefault(name, [])
            for neg, pos in ((a.get("negativeButton"), a.get("positiveButton")),
                             (a.get("altNegativeButton"), a.get("altPositiveButton"))):
                p = unity_key(pos)
                n = unity_key(neg)
                if p and n:
                    b = {"negative": n, "positive": p}
                elif p:
                    b = p
                else:
                    continue
                if b not in bindings:
                    bindings.append(b)
        for name in sorted(seen):
            if seen[name]:
                port.actions.append(name)
                port.keys[name] = seen[name] if len(seen[name]) > 1 else seen[name][0]

    # Things
    def emit(self, g, parent_thing, rel_scene):
        port = self.port
        if any(c[0] == CANVAS for c in g.comps) or g.transform_cls == RECT_TRANSFORM:
            count = len(self._subtree(g))
            port.note(g.source, "UI canvas '%s' (%d objects) not converted" % (g.name, count),
                      "rebuild it with Coldwave UI nodes (frost reference ui)")
            return
        name = g.name
        if name in port.by_name and parent_thing is not None:
            name = "%s/%s" % (parent_thing.name, g.name)
        t = port.add(name, g.source)
        if parent_thing is not None:
            t.parent = parent_thing.name
        self.transform(g, t)
        if not g.active:
            t.set("Opacity", alpha=0)
            port.note(g.source, "'%s' is inactive in Unity: converted hidden (Opacity 0)" % g.name,
                      "a script shows it when the game would activate it")
        if g.tag and g.tag not in ("Untagged", ""):
            t.set("Tags", list=g.tag)
        if g.model:
            self.model_mesh(t, g.model, g.source)
        for cls, typ, body in g.comps:
            self.component(g, t, cls, typ, body)
        for c in g.children:
            self.emit(c, t, rel_scene)

    def _subtree(self, g):
        out = [g]
        for c in g.children:
            out.extend(self._subtree(c))
        return out

    def transform(self, g, t):
        body = g.transform.body if g.transform is not None else {}
        px, py, pz = vec(body.get("m_LocalPosition"))
        q = vec(body.get("m_LocalRotation"), ("x", "y", "z", "w"), 0.0)
        if q == (0.0, 0.0, 0.0, 0.0):
            q = (0.0, 0.0, 0.0, 1.0)
        sx, sy, sz = vec(body.get("m_LocalScale"), default=1.0)
        if self.port.space == "2d":
            t.set("Transform", x=tidy(px * self.ppu), y=tidy(py * self.ppu))
            angle = cw.z_angle(q)
            if abs(q[0]) > 1e-4 or abs(q[1]) > 1e-4:
                self.port.note(g.source, "'%s' is turned out of the 2D plane: only its turn about z was kept" % g.name, "")
            if abs(angle) > 1e-3:
                t.set("Rotation", angle=tidy(angle))
            if abs(sx - 1) > 1e-6 or abs(sy - 1) > 1e-6:
                t.set("Scale", x=tidy(sx), y=tidy(sy))
        else:
            fields = {"x": tidy(px), "y": tidy(py), "z": tidy(-pz)}
            qx, qy, qz, qw = -q[0], -q[1], q[2], q[3]
            if (qx, qy, qz, qw) != (0, 0, 0, 1) and not (abs(qx) < 1e-7 and abs(qy) < 1e-7 and abs(qz) < 1e-7):
                fields.update(qx=tidy(qx), qy=tidy(qy), qz=tidy(qz), qw=tidy(qw))
            if (sx, sy, sz) != (1, 1, 1):
                fields.update(sx=tidy(sx), sy=tidy(sy), sz=tidy(sz))
            t.set("Transform", **fields)

    def component(self, g, t, cls, typ, body):
        port = self.port
        src = g.source
        twod = port.space == "2d"
        if cls in IGNORED:
            return
        if cls == SPRITE_RENDERER:
            self.sprite(g, t, body)
        elif cls == CAMERA:
            if twod:
                size = num(body.get("orthographic size"), 5)
                zoom = self.frame[1] / (2 * size * self.ppu) if size > 0 else 1
                t.set("Camera", zoom=tidy(zoom))
                if body.get("orthographic", "0") != "1":
                    port.note(src, "a perspective camera in a 2D scene: made orthographic", "")
            else:
                if body.get("orthographic", "0") == "1":
                    port.note(src, "an orthographic camera in 3D: Coldwave's 3D camera is perspective", "pick a fov")
                t.set("Camera", fov=tidy(num(body.get("field of view"), 60)), near=tidy(num(body.get("near clip plane"), 0.3)),
                      far=tidy(num(body.get("far clip plane"), 1000)))
        elif cls == LIGHT:
            kind = {"0": "spot", "1": "sun", "2": "point"}.get(str(body.get("m_Type", "2")))
            if kind is None or twod:
                port.note(src, "a light of type %s not converted" % body.get("m_Type"), "")
                return
            col = cw.color_from_floats(*vec(body.get("m_Color"), ("r", "g", "b"), 1.0))
            fields = {"kind": kind, "color": col, "energy": tidy(num(body.get("m_Intensity"), 1))}
            if kind in ("point", "spot"):
                fields["range"] = tidy(num(body.get("m_Range"), 10))
            if kind == "spot":
                outer = num(body.get("m_SpotAngle"), 30) / 2
                fields["outer"] = tidy(outer)
                fields["inner"] = tidy(num(body.get("m_InnerSpotAngle"), outer * 2 * 0.75) / 2)
            t.set("Light", **fields)
        elif cls == MESH_FILTER:
            fid, guid = uy.ref(body.get("m_Mesh"))
            if guid == "0000000000000000e000000000000000" and fid in BUILTIN_MESH:
                shape, mul = BUILTIN_MESH[fid]
                t.set("Mesh", file=shape)
                if mul != (1, 1, 1):
                    tr = t.components["Transform"]
                    tr["sx"] = tidy(tr.get("sx", 1) * mul[0])
                    tr["sy"] = tidy(tr.get("sy", 1) * mul[1])
                    tr["sz"] = tidy(tr.get("sz", 1) * mul[2])
            else:
                path = self.index.path(guid)
                if path:
                    self.model_mesh(t, path, src)
                else:
                    port.note(src, "a mesh not found (guid %s)" % guid, "export it as glTF")
        elif cls == MESH_RENDERER:
            mats = body.get("m_Materials") or []
            if mats and t.has("Mesh"):
                _, guid = uy.ref(mats[0])
                col = self.material_color(guid)
                if col is not None and col != 0xFFFFFF:
                    t.set("Tint", color=col)
        elif cls in (BOX2D, CIRCLE2D, CAPSULE2D, POLYGON2D, EDGE2D, BOX3D, SPHERE3D, CAPSULE3D, MESHCOL3D):
            self.collider(g, t, cls, body)
        elif cls == RIGID2D:
            kind = {"0": "dynamic", "1": "kinematic", "2": "static"}.get(str(body.get("m_BodyType", "0")), "dynamic")
            fields = {"kind": kind}
            grav = num(body.get("m_GravityScale"), 1)
            if grav != 1:
                fields["gravity"] = tidy(grav)
            damp = num(body.get("m_LinearDamping", body.get("m_LinearDrag")), 0)
            if damp:
                fields["damping"] = tidy(damp)
            if int(num(body.get("m_Constraints"), 0)) & 4:
                fields["fixed"] = True
            if str(body.get("m_CollisionDetection", "0")) == "1":
                fields["bullet"] = True
            t.set("Body", **fields)
            port.physics = True
        elif cls == RIGID3D:
            kind = "kinematic" if body.get("m_IsKinematic", "0") == "1" else "dynamic"
            fields = {"kind": kind}
            if body.get("m_UseGravity", "1") == "0":
                fields["gravity"] = 0
            if int(num(body.get("m_Constraints"), 0)) & 112 == 112:
                fields["fixed"] = True
            t.set("Body", **fields)
            port.physics = True
        elif cls == CHARCTRL:
            t.set("Mover")
            if not t.has("Collider"):
                r = num(body.get("m_Radius"), 0.5)
                t.set("Collider", shape="capsule", w=tidy(2 * r), h=tidy(num(body.get("m_Height"), 2)), d=tidy(2 * r))
            port.physics = True
        elif cls == AUDIO_SOURCE:
            _, guid = uy.ref(body.get("m_audioClip"))
            path = self.index.path(guid)
            if path:
                rel = self.index.rel(path)
                if rel.lower().endswith((".wav", ".ogg")):
                    port.sounds.append(port.asset(rel, path))
                    note = "plays with sound.play(\"%s\")" % rel
                else:
                    note = "%s: convert to .wav or .ogg" % rel
                awake = body.get("m_PlayOnAwake", "1") == "1"
                port.note(src, "AudioSource on '%s'%s" % (g.name, " (play on awake)" if awake else ""),
                          note + ("; loop it from a script" if body.get("Loop", "0") == "1" else ""))
        elif cls == MONO:
            self.mono(g, t, body)
        elif cls == SORTING_GROUP:
            # Gathers what is under it; nested, it has its own place in the group it is in.
            outer = self.sorting_groups(g.parent) if g.parent is not None else []
            at = self.sorted_at(body) if outer else 0
            t.set("Order", group=True, **({"at": at} if at else {}))
            if any(c[0] == SPRITE_RENDERER for c in g.comps):
                port.note(src, "'%s' has a SortingGroup and a SpriteRenderer" % g.name,
                          "its sprite sorts with the group's place: move it to a child to sort it inside")
        elif cls == SPRITE_MASK:
            # The mask's sprite, not drawn but cut where its alpha is half or more.
            self.sprite(g, t, body)
            t.set("Mask")
            cutoff = num(body.get("m_MaskAlphaCutoff"), 0.2)
            if abs(cutoff - 0.5) > 1e-6:
                port.note(src, "the SpriteMask on '%s' cuts at alpha %s" % (g.name, tidy(cutoff)),
                          "a Coldwave Mask cuts at 0.5: make the picture's edge cross 0.5 where it should cut")
            if body.get("m_IsCustomRangeActive", "0") == "1":
                port.note(src, "the SpriteMask on '%s' has a custom sorting range" % g.name,
                          "a Coldwave Mask shows only what is under it (Parent): put those sprites under it")
        else:
            name, todo = KNOWN_NOTES.get(cls, (typ or "class %d" % cls, "no automatic equivalent"))
            port.note(src, "%s on '%s'" % (name, g.name), todo)

    def model_mesh(self, t, path, src):
        port = self.port
        rel = self.index.rel(path)
        if port.space == "2d":
            port.note(src, "a 3D model (%s) in a 2D scene" % rel, "render it to a sprite, or make the game 3D")
            return
        low = rel.lower()
        if low.endswith((".glb", ".gltf")):
            t.set("Mesh", file=port.asset(rel, path))
            if low.endswith(".gltf"):
                port.note(src, "%s may name .bin and picture files beside it" % rel, "copy them too")
        else:
            glb = os.path.splitext(rel)[0] + ".glb"
            t.set("Mesh", file=glb)
            port.note(src, "%s is not glTF: the scene names %s" % (rel, glb),
                      "python3 -I models.py %s %s (or export glTF from the source)" % (rel, glb))

    def material_color(self, guid):
        path = self.index.path(guid)
        if not path or not path.endswith(".mat"):
            return None
        try:
            docs = uy.parse_file(path)
        except OSError:
            return None
        for d in docs:
            props = d.get("m_SavedProperties", {}) or {}
            for entry in props.get("m_Colors", []) or []:
                if isinstance(entry, dict):
                    for key in ("_BaseColor", "_Color"):
                        if key in entry and isinstance(entry[key], dict):
                            return cw.color_from_floats(*vec(entry[key], ("r", "g", "b"), 1.0))
        return None

    def sprite(self, g, t, body):
        port = self.port
        fid, guid = uy.ref(body.get("m_Sprite"))
        path = self.index.path(guid)
        if not path:
            port.note(g.source, "SpriteRenderer on '%s' with no sprite or a missing one" % g.name, "")
            return
        rel = self.index.rel(path)
        if not rel.lower().endswith(".png"):
            port.note(g.source, "%s is not a PNG" % rel, "save it as PNG beside the original and fix Sprite.image")
        meta = self.index.meta(guid)
        ti = meta.get("TextureImporter", {}) if isinstance(meta.get("TextureImporter"), dict) else {}
        sppu = num(ti.get("spritePixelsToUnits"), 100) or 100
        size = cw.png_size(path)
        fields = {"image": port.asset(rel, path)}
        rect = None
        pivot = vec(ti.get("spritePivot"), ("x", "y"), 0.5)
        border = vec(ti.get("spriteBorder"), ("x", "y", "z", "w"))
        if str(ti.get("spriteMode", "1")) == "2":
            sheet = ti.get("spriteSheet", {}) or {}
            ids = {}
            table = ti.get("nameFileIdTable") or {}
            if isinstance(table, dict):
                ids = {str(v): k for k, v in table.items()}
            for s in sheet.get("sprites", []) or []:
                if not isinstance(s, dict):
                    continue
                if str(s.get("internalID")) == fid or ids.get(fid) == s.get("name"):
                    rect = vec(s.get("rect"), ("x", "y", "width", "height"))
                    if str(s.get("alignment", "0")) == "9":
                        pivot = vec(s.get("pivot"), ("x", "y"), 0.5)
                    else:
                        pivot = ALIGN.get(str(s.get("alignment", "0")), (0.5, 0.5))
                    border = vec(s.get("border"), ("x", "y", "z", "w"))
                    break
            if rect is None:
                port.note(g.source, "sprite %s of %s not found in its .meta" % (fid, rel), "set Sprite.src_* by hand")
        else:
            align = str(ti.get("alignment", "0"))
            if align != "9":
                pivot = ALIGN.get(align, (0.5, 0.5))
        if rect is not None:
            x, y, w, h = rect
            if size:
                fields.update(src_x=int(x), src_y=int(size[1] - y - h), src_w=int(w), src_h=int(h))
            else:
                port.note(g.source, "cannot read %s's size: src_y left from Unity's bottom edge" % rel, "")
                fields.update(src_x=int(x), src_y=int(y), src_w=int(w), src_h=int(h))
        else:
            w, h = size if size else (0, 0)
        scale = self.ppu / sppu
        draw_mode = str(body.get("m_DrawMode", "0"))
        if draw_mode != "0":
            sw, sh = vec(body.get("m_Size"), ("x", "y"))
            fields["w"], fields["h"] = tidy(sw * self.ppu), tidy(sh * self.ppu)
            if draw_mode == "1" and any(border):
                t.set("Slice", left=int(border[0]), bottom=int(border[1]), right=int(border[2]), top=int(border[3]))
            elif draw_mode == "2":
                fields["src_w"], fields["src_h"] = int(round(sw * sppu)), int(round(sh * sppu))
                t.set("Repeat")
                if rect is not None:
                    port.note(g.source, "a tiled sprite on '%s' repeats the whole of %s, not its frame" % (g.name, rel),
                              "cut the tile into a picture of its own")
        elif abs(scale - 1) > 1e-6 and w and h:
            fields["w"], fields["h"] = tidy(w * scale), tidy(h * scale)
        col = body.get("m_Color")
        if isinstance(col, dict):
            c = cw.color_from_floats(*vec(col, ("r", "g", "b"), 1.0))
            if c != 0xFFFFFF:
                fields["tint"] = c
            a = num(col.get("a"), 1)
            if a < 1:
                t.set("Opacity", alpha=tidy(a))
        if body.get("m_FlipX", "0") == "1":
            fields["flip_x"] = True
        if body.get("m_FlipY", "0") == "1":
            fields["flip_y"] = True
        # A sorting layer and order are a Coldwave layer. In a SortingGroup, the outermost
        # group's are, and the renderer's own are its `Order.at` among the group's things
        # (the group is `Order = { group = true }`, which gathers them, as Unity's does).
        groups = self.sorting_groups(g)
        layer = self.sorted_at(groups[-1][1] if groups else body)
        if groups and self.sorted_at(body):
            t.set("Order", at=self.sorted_at(body))
        if layer:
            fields["layer"] = layer
        interaction = str(body.get("m_MaskInteraction", "0"))
        if interaction == "1" and not self.masked(g):
            port.note(g.source, "'%s' is shown inside a SpriteMask that it is not under" % g.name,
                      "a Coldwave Mask shows only what is under it (Parent): put it under the mask")
        elif interaction == "2":
            port.note(g.source, "'%s' is shown outside a SpriteMask" % g.name,
                      "no counterpart: a Coldwave Mask shows what is under it inside it")
        t.set("Sprite", **fields)
        if (abs(pivot[0] - 0.5) > 1e-6 or abs(pivot[1] - 0.5) > 1e-6) and w and h:
            dw = fields.get("w", w)
            dh = fields.get("h", h)
            t.set("Pivot", x=tidy((pivot[0] - 0.5) * dw), y=tidy((pivot[1] - 0.5) * dh))

    def sorted_at(self, body):
        """Where a renderer or a SortingGroup sorts, as one layer number: its sorting layer
        and its order in it."""
        order = int(num(body.get("m_SortingOrder"), 0))
        layer_id = body.get("m_SortingLayerID", "0")
        li = self.sorting_layers.index(layer_id) if layer_id in self.sorting_layers else 0
        return li * 1000 + order if len(self.sorting_layers) > 1 else order

    @staticmethod
    def sorting_groups(g):
        """The SortingGroups a game object is in, innermost first: its own, then its
        parents', each (game object, component body)."""
        out = []
        while g is not None:
            out += [(g, body) for cls, _, body in g.comps if cls == SORTING_GROUP]
            g = g.parent
        return out

    @staticmethod
    def masked(g):
        """Whether a game object is under one with a SpriteMask."""
        g = g.parent
        while g is not None:
            if any(cls == SPRITE_MASK for cls, _, _ in g.comps):
                return True
            g = g.parent
        return False

    def collider(self, g, t, cls, body):
        port = self.port
        src = g.source
        if t.has("Collider"):
            port.note(src, "'%s' has more than one collider: only the first was kept" % g.name,
                      "a child thing for each other collider (a static one), or one shape that covers them")
            return
        twod = port.space == "2d"
        trigger = body.get("m_IsTrigger", "0") == "1"
        p = self.ppu if twod else 1
        fields = {}
        if cls == BOX2D:
            w, h = vec(body.get("m_Size"), ("x", "y"), 1)
            fields = {"shape": "box", "w": tidy(w * p), "h": tidy(h * p)}
            off = vec(body.get("m_Offset"), ("x", "y"))
        elif cls == CIRCLE2D:
            r = num(body.get("m_Radius"), 0.5)
            fields = {"shape": "circle", "w": tidy(2 * r * p)}
            off = vec(body.get("m_Offset"), ("x", "y"))
        elif cls == CAPSULE2D:
            w, h = vec(body.get("m_Size"), ("x", "y"), 1)
            fields = {"shape": "capsule", "w": tidy(w * p), "h": tidy(h * p)}
            off = vec(body.get("m_Offset"), ("x", "y"))
        elif cls == POLYGON2D:
            paths = ((body.get("m_Points") or {}).get("m_Paths") or [])
            pts = paths[0] if paths and isinstance(paths[0], list) else []
            pts = [vec(v, ("x", "y")) for v in pts if isinstance(v, dict)]
            off = vec(body.get("m_Offset"), ("x", "y"))
            if 3 <= len(pts) <= 8 and len(paths) == 1:
                fields = {"shape": "polygon", "points": " ".join("%s,%s" % (tidy((x + off[0]) * p), tidy((y + off[1]) * p)) for x, y in pts)}
                off = (0, 0)
                port.note(src, "polygon collider on '%s': Coldwave needs it convex" % g.name, "check frost check's answer")
            else:
                port.note(src, "polygon collider on '%s' with %d points or several paths" % (g.name, len(pts)),
                          "split it into convex pieces of 3 to 8 points")
                return
        elif cls == EDGE2D:
            port.note(src, "edge collider on '%s'" % g.name, "thin boxes along the edge")
            return
        elif cls == BOX3D:
            w, h, d = vec(body.get("m_Size"), default=1)
            fields = {"shape": "box", "w": tidy(w), "h": tidy(h), "d": tidy(d)}
            off = vec(body.get("m_Center"))
        elif cls == SPHERE3D:
            fields = {"shape": "sphere", "w": tidy(2 * num(body.get("m_Radius"), 0.5))}
            off = vec(body.get("m_Center"))
        elif cls == CAPSULE3D:
            r = num(body.get("m_Radius"), 0.5)
            fields = {"shape": "capsule", "w": tidy(2 * r), "h": tidy(num(body.get("m_Height"), 2)), "d": tidy(2 * r)}
            if str(body.get("m_Direction", "1")) != "1":
                port.note(src, "a capsule along x or z on '%s'" % g.name, "Coldwave's capsule stands up: turn the thing")
            off = vec(body.get("m_Center"))
        else:
            port.note(src, "MeshCollider on '%s'" % g.name, "a box, a sphere, a capsule or a Ground")
            return
        if any(abs(o) > 1e-6 for o in off):
            port.note(src, "collider offset on '%s' dropped (Coldwave centres it on Transform)" % g.name,
                      "move the collider to a child thing at the offset, or move the thing")
        if trigger:
            fields["sensor"] = True
        bit = self.layer_bits.get(g.layer)
        if bit and bit != 1:
            fields["layer"] = bit
        mask = self.layer_mask.get(g.layer)
        if mask is not None and mask != sum(self.layer_bits.values()):
            fields["mask"] = mask
        t.set("Collider", **fields)
        port.physics = True

    def mono(self, g, t, body):
        port = self.port
        _, guid = uy.ref(body.get("m_Script"))
        path = self.index.path(guid)
        if "m_text" in body:
            text = body.get("m_text", "")
            col = body.get("m_fontColor")
            fields = {"text": text}
            if isinstance(col, dict):
                fields["color"] = cw.color_from_floats(*vec(col, ("r", "g", "b"), 1.0))
            size = num(body.get("m_fontSize"), 36)
            fields["size"] = max(1, int(round(size * (self.ppu if port.space == "2d" else 1) / 8))) if port.space == "2d" else 1
            t.set("Text", **fields)
            port.note(g.source, "TextMeshPro text on '%s': Coldwave's pixel font, or a [fonts] style" % g.name,
                      "add a Font style for the original typeface (frost reference ui)")
            return
        if not path or not path.endswith(".cs") or not self.index.rel(path).startswith("Assets/"):
            label = self.index.rel(path) if path else "a script from a package (guid %s)" % guid
            port.note(g.source, "%s on '%s'" % (label, g.name), "port what it does, or drop it")
            return
        cls_name = re.sub(r"\W", "", os.path.splitext(os.path.basename(path))[0]) or "Script"
        declared = self.fields_of(path)
        values = {}
        refs = []
        for key, value in body.items():
            if key.startswith("m_") or key in ("serializedVersion",) or key.startswith("__"):
                continue
            kind = declared.get(key)
            if isinstance(value, dict):
                if "fileID" in value:
                    refs.append(key)
                continue
            if isinstance(value, list):
                refs.append(key)
                continue
            if kind is None:
                continue
            values[key] = typed(kind, value)
        defaults = {k: typed(v, None) for k, v in declared.items() if k not in refs}
        port.declare(cls_name, defaults, self.index.rel(path))
        t.set(cls_name, **{k: v for k, v in values.items() if v != defaults.get(k)})
        if refs:
            port.note(g.source, "%s.%s on '%s' reference objects or lists" % (cls_name, ", ".join(refs), g.name),
                      "find them by name in OnScene, or keep them in data")

    def fields_of(self, path):
        if path in self.script_fields:
            return self.script_fields[path]
        try:
            with open(path, "r", encoding="utf-8", errors="replace") as f:
                text = f.read()
        except OSError:
            text = ""
        text = re.sub(r"//[^\n]*", "", text)
        out = {}
        pat = re.compile(r"(?:\bpublic\b|\[SerializeField\])\s+(?:\[[^\]]*\]\s*)*(?:readonly\s+)?"
                         r"(float|int|bool|string|double|long|uint)\s+(\w+)\s*(?:=\s*([^;,]+))?\s*[;,]")
        for m in pat.finditer(text):
            if "static" in text[max(0, m.start() - 30):m.start()] or "const" in text[max(0, m.start() - 12):m.start()]:
                continue
            out[m.group(2)] = (m.group(1), (m.group(3) or "").strip())
        self.script_fields[path] = out
        return out

    def flatten_bodies(self):
        cw.flatten_bodies(self.port)


ALIGN = {"0": (0.5, 0.5), "1": (0, 1), "2": (0.5, 1), "3": (1, 1), "4": (0, 0.5), "5": (1, 0.5),
         "6": (0, 0), "7": (0.5, 0), "8": (1, 0)}


def typed(kind, value):
    typ, default = kind
    raw = default if value is None else value
    if typ in ("float", "double"):
        return Float(num(str(raw).rstrip("fFdD"), 0.0))
    if typ in ("int", "long", "uint"):
        return int(num(raw, 0))
    if typ == "bool":
        return str(raw).strip().lower() in ("1", "true")
    s = str(raw)
    if value is None:
        s = s[1:-1] if len(s) >= 2 and s[0] == s[-1] == '"' else ""
    return s


def action_name(name):
    n = re.sub(r"[^A-Za-z0-9_]+", "_", str(name)).strip("_").lower()
    return n


def unity_key(name):
    if not name:
        return None
    s = str(name).strip().lower()
    m = re.fullmatch(r"joystick(?: \d+)? button (\d+)", s)
    if m:
        i = int(m.group(1))
        pads = ["PadA", "PadB", "PadX", "PadY", "PadL1", "PadR1", "PadSelect", "PadStart", "PadL3", "PadR3"]
        return pads[i] if i < len(pads) else None
    return cw.key_name(s)


PAD_PATHS = {"buttonsouth": "PadA", "buttoneast": "PadB", "buttonwest": "PadX", "buttonnorth": "PadY",
             "leftshoulder": "PadL1", "rightshoulder": "PadR1", "lefttrigger": "PadL2", "righttrigger": "PadR2",
             "select": "PadSelect", "start": "PadStart", "leftstickpress": "PadL3", "rightstickpress": "PadR3",
             "dpad/up": "PadUp", "dpad/down": "PadDown", "dpad/left": "PadLeft", "dpad/right": "PadRight"}


def binding_key(path):
    m = re.match(r"<(\w+)>/(.+)", path or "")
    if not m:
        return None
    device, control = m.group(1).lower(), m.group(2).lower()
    if device == "keyboard":
        return cw.key_name(control)
    if device in ("mouse", "pointer"):
        return {"leftbutton": "MouseLeft", "rightbutton": "MouseRight", "middlebutton": "MouseMiddle",
                "press": "MouseLeft"}.get(control)
    if device == "touchscreen" and control in ("press", "primarytouch/press"):
        return "MouseLeft"
    if device == "gamepad":
        if control in ("leftstick/x", "leftstick/left", "leftstick/right"):
            return "PadLeftX"
        if control in ("leftstick/y", "leftstick/up", "leftstick/down"):
            return "PadLeftY"
        if control in ("rightstick/x",):
            return "PadRightX"
        if control in ("rightstick/y",):
            return "PadRightY"
        if control in ("leftstick", "rightstick"):
            return "Pad" + control[:-5].capitalize() + "*"
        return PAD_PATHS.get(control)
    return None


def input_actions(port, path, rel):
    import json
    try:
        with open(path, "r", encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, ValueError):
        port.note(rel, "cannot read the input actions", "bind them by hand")
        return
    for amap in data.get("maps", []):
        actions = {a.get("id"): a for a in amap.get("actions", [])}
        binds = amap.get("bindings", [])
        i = 0
        while i < len(binds):
            b = binds[i]
            action = actions.get(b.get("action")) or next((a for a in actions.values() if a.get("name") == b.get("action")), None)
            if action is None:
                i += 1
                continue
            name = action_name(action.get("name"))
            if b.get("isComposite"):
                parts = {}
                j = i + 1
                while j < len(binds) and binds[j].get("isPartOfComposite"):
                    parts.setdefault(binds[j].get("name", "").lower(), []).append(binding_key(binds[j].get("path")))
                    j += 1
                comp = (b.get("path") or "").lower()
                pairs = []
                if comp.startswith(("2dvector", "dpad")):
                    pairs = [("%s_x" % name, "left", "right"), ("%s_y" % name, "down", "up")]
                else:
                    pairs = [(name, "negative", "positive")]
                for target, neg, pos in pairs:
                    for n, p in zip(parts.get(neg, []), parts.get(pos, [])):
                        if not n or not p:
                            continue
                        if n == p and n.startswith("Pad") and n[-1] in "XY":
                            add_binding(port, target, n)
                        else:
                            add_binding(port, target, {"negative": n, "positive": p})
                i = j
                continue
            key = binding_key(b.get("path"))
            if key:
                if key.endswith("*"):
                    add_binding(port, name + "_x", key[:-1] + "X")
                    add_binding(port, name + "_y", key[:-1] + "Y")
                else:
                    add_binding(port, name, key)
            elif b.get("path") and not re.match(r"<(XRController|Joystick|HMD|Pen)>", b.get("path")):
                port.note(rel, "binding %s for %s has no Coldwave key" % (b.get("path"), name), "")
            i += 1


def add_binding(port, action, binding):
    if action not in port.actions:
        port.actions.append(action)
    cur = port.keys.get(action)
    if cur is None:
        port.keys[action] = binding
    else:
        lst = cur if isinstance(cur, list) else [cur]
        if binding not in lst:
            lst.append(binding)
        port.keys[action] = lst


def _keep_component_ids():
    # Prefab modifications name components by file id; keep it on each body as it is read.
    original = uy.parse_file

    def parse_file(path):
        docs = original(path)
        for d in docs:
            if isinstance(d.body, dict):
                d.body["__id"] = d.id
        return docs
    uy.parse_file = parse_file


_keep_component_ids()


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("project")
    ap.add_argument("scene")
    ap.add_argument("out")
    ap.add_argument("--ppu", default="auto")
    ap.add_argument("--size", default="")
    ap.add_argument("--space", default="auto", choices=["auto", "2d", "3d"])
    ap.add_argument("--scene-file", default="scene.toml")
    ap.add_argument("--no-project", action="store_true")
    ap.add_argument("--no-copy", action="store_true")
    ap.add_argument("--basic-keys", action="store_true", help="only the key names every frost knows")
    args = ap.parse_args(argv)
    out = os.path.abspath(args.out)
    if os.path.commonpath([out, os.path.abspath(args.project)]) == os.path.abspath(args.project):
        print("unity_scene: refusing to write inside the Unity project; choose an output folder outside it", file=sys.stderr)
        return 2
    conv = Converter(args.project, args.scene, args)
    port = conv.run()
    port.basic_keys = args.basic_keys
    if port.space == "2d":
        port.gravity = conv.gravity2d if port.physics else None
    else:
        port.gravity = conv.gravity3d if port.physics else None
    report = port.write(out, args.scene_file, project=not args.no_project, copy_assets=not args.no_copy,
                        header="Converted from Unity (%s) by port-from-unity/unity_scene.py.\n"
                               "1 Unity unit = %s units. Edit freely." % (conv.index.rel(conv.scene),
                                                                           cw.toml_value(tidy(conv.ppu))))
    print(cw.summary(report))
    return 0


if __name__ == "__main__":
    sys.exit(main())
