"""Tests of the port skills' converters and tools, on the hand-made projects in fixtures/port.

    python3 -I -m unittest discover -s crates/frost_cli/port/tests

Standard library only. The converted scenes in fixtures/port/*-frost are the goldens: a
converter that writes other bytes fails here, and the games themselves are held by
`frost test fixtures`.
"""
import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PORT = os.path.dirname(HERE)
REPO = os.path.abspath(os.path.join(PORT, "..", "..", ".."))
FIX = os.path.join(REPO, "fixtures", "port")
for sub in ("common", "unity", "godot", "defold", "unreal"):
    sys.path.insert(0, os.path.join(PORT, sub))

import coldwave_scene as cw  # noqa: E402
import defold_scene  # noqa: E402
import gltf_scene  # noqa: E402
import godot_scene  # noqa: E402
import models  # noqa: E402
import port_expect  # noqa: E402
import port_status  # noqa: E402
import unity_scene  # noqa: E402
import unity_yaml  # noqa: E402
import unreal_input  # noqa: E402


def quiet(fn, *args):
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
        code = fn(*args)
    return code, out.getvalue()


def read(path):
    with open(path, "r", encoding="utf-8") as f:
        return f.read()


class Temp(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="port-test-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)


class Writer(unittest.TestCase):
    def test_values_read_as_a_person_wrote_them(self):
        self.assertEqual(cw.toml_value(0.30000000000000004), "0.3")
        self.assertEqual(cw.toml_value(2.0), "2")
        self.assertEqual(cw.toml_value(cw.Float(2.0)), "2.0")
        self.assertEqual(cw.toml_value(cw.Color(0x15171C)), "0x15171c")
        self.assertEqual(cw.toml_value('a "b"\n'), '"a \\"b\\"\\n"')
        self.assertEqual(cw.toml_key("Main Camera"), '"Main Camera"')
        self.assertEqual(cw.inline_table({"x": 1, "flip": True}), "{ x = 1, flip = true }")

    def test_names_stay_unique(self):
        port = cw.Port("godot", "/")
        self.assertEqual([port.add("a").name, port.add("a").name, port.add("a").name], ["a", "a#2", "a#3"])

    def test_key_names(self):
        for given, want in (("a", "A"), ("space", "Space"), ("left ctrl", "ControlLeft"), ("Digit7", "7"),
                            ("mouse 0", "MouseLeft"), ("upArrow", "Up"), ("f5", "F5"), ("weird", None)):
            self.assertEqual(cw.key_name(given), want, given)

    def test_turns(self):
        s = 2 ** -0.5
        self.assertAlmostEqual(cw.z_angle((0, 0, s, s)), 90)
        q = cw.quat_from_basis([[0, 0, 1], [0, 1, 0], [-1, 0, 0]])  # 90 degrees about y
        self.assertAlmostEqual(q[1], s, places=6)
        self.assertAlmostEqual(q[3], s, places=6)
        r = cw.quat_rotate(q, (0, 0, 1))
        self.assertAlmostEqual(r[0], 1, places=6)

    def test_a_walker_gets_an_upright_capsule(self):
        port = cw.Port("godot", "/")
        t = port.add("hero").set("Transform", x=0, y=0).set("Mover").set("Collider", shape="box", w=16, h=8)
        port.fit_movers()
        c = t.components["Collider"]
        self.assertEqual(c["shape"], "capsule")
        self.assertGreater(c["h"], c["w"])

    def test_basic_keys_drop_what_an_older_frost_does_not_name(self):
        port = cw.Port("unity", "/")
        port.actions = ["run", "jump"]
        port.keys = {"run": ["ShiftLeft"], "jump": ["Space", "ControlLeft"]}
        port.drop_extended_keys()
        self.assertEqual(port.keys, {"jump": "Space"})


class UnityYaml(unittest.TestCase):
    def test_documents_flow_maps_and_sequences_at_their_key_s_indent(self):
        docs = unity_yaml.parse(
            "%YAML 1.1\n--- !u!1 &10\nGameObject:\n  m_Component:\n  - component: {fileID: 11}\n"
            "  - component: {fileID: 12}\n  m_Name: Main Camera\n--- !u!4 &11 stripped\nTransform:\n"
            "  m_LocalPosition: {x: 1, y: -2.5, z: 0}\n  m_Sprite: {fileID: 21300000, guid: 0000000000000000e000000000000000, type: 3}\n")
        self.assertEqual([d.id for d in docs], ["10", "11"])
        self.assertEqual(docs[0].body["m_Name"], "Main Camera")
        self.assertEqual([c["component"]["fileID"] for c in docs[0].body["m_Component"]], ["11", "12"])
        self.assertTrue(docs[1].stripped)
        self.assertEqual(docs[1].body["m_LocalPosition"]["y"], "-2.5")
        # A guid of digits and an `e` stays text.
        self.assertEqual(docs[1].body["m_Sprite"]["guid"], "0000000000000000e000000000000000")

    def test_a_meta_file(self):
        docs = unity_yaml.parse_file(os.path.join(FIX, "unity-mini", "Assets", "Art", "tiles.png.meta"))
        sprites = docs[0].body["TextureImporter"]["spriteSheet"]["sprites"]
        self.assertEqual([s["name"] for s in sprites], ["tiles_ground", "tiles_crate"])
        self.assertEqual(sprites[1]["rect"]["x"], "16")


class Converters(Temp):
    def convert(self, module, project, scene, golden):
        out = os.path.join(self.tmp, "out")
        code, said = quiet(module.main, [project, scene, out, "--basic-keys"])
        self.assertEqual(code, 0, said)
        self.assertEqual(read(os.path.join(out, "scene.toml")), read(os.path.join(golden, "scene.toml")))
        again = os.path.join(self.tmp, "again")
        quiet(module.main, [project, scene, again, "--basic-keys"])
        for name in ("scene.toml", "game.toml", "port-report.json"):
            self.assertEqual(read(os.path.join(out, name)), read(os.path.join(again, name)), name)
        return out, json.loads(read(os.path.join(out, "port-report.json")))

    def test_unity_scene_prefabs_sprites_colliders_and_scripts(self):
        out, report = self.convert(unity_scene, os.path.join(FIX, "unity-mini"), "Assets/Scenes/Level.unity",
                                   os.path.join(FIX, "unity-mini-frost"))
        c = report["counts"]
        self.assertEqual((c["things"], c["sprites"], c["colliders"], c["bodies"], c["cameras"]), (6, 4, 4, 3, 1))
        scene = read(os.path.join(out, "scene.toml"))
        self.assertIn('["Crate A"]', scene)  # a prefab instance renamed by its modification
        self.assertIn("layer = 3", scene)  # the second instance's sorting order, modified
        self.assertIn("src_x = 16", scene)  # a sprite of a sheet, by its internalID
        game = read(os.path.join(out, "game.toml"))
        self.assertIn("Hero = { speed = 4.0, lives = 3, canJump = true }", game)
        self.assertIn('horizontal = [{ negative = "Left", positive = "Right" }, { negative = "A", positive = "D" }]', game)
        whats = " ".join(n["what"] for n in report["not_converted"])
        self.assertIn("UI canvas 'HUD'", whats)
        self.assertIn("spawnPoint", whats)
        self.assertTrue(os.path.isfile(os.path.join(out, "Assets", "Art", "hero.png")))

    def test_unity_sprite_masks_and_sorting_groups(self):
        """A SpriteMask is a `Mask` with its sprite, and what is under it is shown in it; a
        SortingGroup is `Order = { group = true }`: its renderers are in its sorting
        layer and order, and their own order is their `Order.at` in it."""
        project = os.path.join(self.tmp, "unity")
        shutil.copytree(os.path.join(FIX, "unity-mini"), project)
        sprite = "{fileID: 21300000, guid: 1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a01, type: 3}"

        def thing(id, name, father, children, *comps):
            kids = "".join("\n  - {fileID: %d}" % (c + 1) for c in children) or " []"
            listed = "".join("\n  - component: {fileID: %d}" % (id + 2 + i) for i in range(len(comps)))
            text = ("--- !u!1 &%d\nGameObject:\n  serializedVersion: 6\n  m_Component:\n  - component: {fileID: %d}%s\n"
                    "  m_Layer: 0\n  m_Name: %s\n  m_TagString: Untagged\n  m_IsActive: 1\n"
                    "--- !u!4 &%d\nTransform:\n  m_GameObject: {fileID: %d}\n  m_LocalRotation: {x: 0, y: 0, z: 0, w: 1}\n"
                    "  m_LocalPosition: {x: 0, y: 0, z: 0}\n  m_LocalScale: {x: 1, y: 1, z: 1}\n  m_Children:%s\n"
                    "  m_Father: {fileID: %d}\n") % (id, id + 1, listed, name, id + 1, id, kids, father)
            for i, (cls, kind, body) in enumerate(comps):
                text += "--- !u!%d &%d\n%s:\n  m_GameObject: {fileID: %d}\n%s" % (cls, id + 2 + i, kind, id, body)
            return text

        def renderer(order, inside=0):
            return (212, "SpriteRenderer", "  m_SortingOrder: %d\n  m_MaskInteraction: %d\n  m_Sprite: %s\n" % (order, inside, sprite))

        scene = "%YAML 1.1\n%TAG !u! tag:unity3d.com,2011:\n" + "".join([
            thing(100, "Window", 0, [110], (331, "SpriteMask", "  m_Sprite: %s\n  m_MaskAlphaCutoff: 0.5\n" % sprite)),
            thing(110, "Sky", 101, [], renderer(0, 1)),
            thing(120, "Stray", 0, [], renderer(0, 1)),
            thing(200, "Knight", 0, [210, 220], (210, "SortingGroup", "  m_SortingOrder: 4\n")),
            thing(210, "Body", 201, [], renderer(0)),
            thing(220, "Arm", 201, [], renderer(1)),
        ])
        with open(os.path.join(project, "Assets", "Scenes", "Masks.unity"), "w", encoding="utf-8") as f:
            f.write(scene)
        out = os.path.join(self.tmp, "out")
        code, said = quiet(unity_scene.main, [project, "Assets/Scenes/Masks.unity", out])
        self.assertEqual(code, 0, said)
        text = read(os.path.join(out, "scene.toml"))
        things = {block.split("]", 1)[0]: block for block in text.split("\n[")}
        self.assertIn("Mask = {}", things["Window"])
        self.assertIn('Parent = { of = "Window" }', things["Sky"])
        self.assertIn("Order = { group = true }", things["Knight"])
        self.assertIn("layer = 4", things["Body"])
        self.assertNotIn("Order", things["Body"])
        self.assertIn("layer = 4", things["Arm"])
        self.assertIn("Order = { at = 1 }", things["Arm"])
        report = json.loads(read(os.path.join(out, "port-report.json")))
        whats = " ".join(n["what"] for n in report["not_converted"])
        self.assertIn("'Stray' is shown inside a SpriteMask that it is not under", whats)
        self.assertNotIn("'Sky'", whats)
        self.assertNotIn("cuts at alpha", whats)

    def test_godot_scene_instances_shapes_groups_and_exports(self):
        out, report = self.convert(godot_scene, os.path.join(FIX, "godot-mini"), "main.tscn", os.path.join(FIX, "godot-mini-frost"))
        c = report["counts"]
        self.assertEqual((c["things"], c["sprites"], c["colliders"], c["movers"], c["texts"]), (11, 4, 4, 1, 1))
        game = read(os.path.join(out, "game.toml"))
        self.assertIn('jump = ["Space", "PadA"]', game)
        self.assertIn("gravity = [0, -600]", game)
        scene = read(os.path.join(out, "scene.toml"))
        self.assertIn("Coin = { value = 5 }", scene)
        self.assertIn('Tags = { list = "coins" }', scene)

    def test_defold_collection_tilemap_triggers_and_groups(self):
        out, report = self.convert(defold_scene, os.path.join(FIX, "defold-mini"), "main/main.collection",
                                   os.path.join(FIX, "defold-mini-frost"))
        c = report["counts"]
        self.assertEqual((c["things"], c["sprites"], c["tilemaps"], c["texts"]), (6, 3, 1, 1))
        scene = read(os.path.join(out, "scene.toml"))
        self.assertIn('TileCollider = { solid = "ab", layer = 2, mask = 4 }', scene)
        self.assertIn('Parent = { of = "coins" }', scene)
        self.assertIn('left = ["Left", "A"]', read(os.path.join(out, "game.toml")))

    def test_refuses_to_write_inside_the_source(self):
        src = os.path.join(FIX, "godot-mini")
        code, said = quiet(godot_scene.main, [src, "main.tscn", os.path.join(src, "out")])
        self.assertEqual(code, 2)
        self.assertFalse(os.path.exists(os.path.join(src, "out")))


class Unreal(Temp):
    def test_a_gltf_level_becomes_a_mesh_its_lights_cameras_and_markers(self):
        out = os.path.join(self.tmp, "out")
        code, said = quiet(gltf_scene.main, [os.path.join(FIX, "unreal-mini", "Exported", "Level.glb"), out])
        self.assertEqual(code, 0, said)
        scene = read(os.path.join(out, "scene.toml"))
        self.assertIn('Mesh = { file = "models/Level.glb" }', scene)
        self.assertIn('Light = { kind = "sun"', scene)
        self.assertIn("[PlayerStart]", scene)
        self.assertIn("Camera = { fov =", scene)
        # The model copy no longer asks for the light extension Coldwave's reader refuses.
        doc = gltf_scene.read_gltf(os.path.join(out, "models", "Level.glb"))
        self.assertNotIn("KHR_lights_punctual", json.dumps(doc))
        self.assertIn("KHR_lights_punctual", json.dumps(gltf_scene.read_gltf(os.path.join(FIX, "unreal-mini", "Exported", "Level.glb"))))

    def test_input_mappings(self):
        port = unreal_input.convert(read(os.path.join(FIX, "unreal-mini", "Config", "DefaultInput.ini")))
        self.assertEqual(port.actions, ["jump", "moveright"])
        self.assertEqual(port.keys["jump"], ["Space", "PadA"])
        self.assertEqual(port.keys["moveright"], ["PadLeftX", {"negative": "A", "positive": "D"}])

    def test_inventory_reads_no_binary(self):
        path = os.path.join(self.tmp, "PORT-STATUS.md")
        quiet(port_status.main, ["inventory", "unreal", os.path.join(FIX, "unreal-mini"), "--out", path])
        _, rows, _ = port_status.load(path)
        items = " ".join(r["item"] for r in rows)
        self.assertIn("Source/Mini/Hero.cpp", items)
        self.assertIn("mapping MoveRight", items)


class Parsers(unittest.TestCase):
    def test_godot_values(self):
        v = godot_scene.parse_value('Object(InputEventKey,"keycode":0,"physical_keycode":65)')
        self.assertEqual(godot_scene.godot_event_key(v), "A")
        self.assertEqual(godot_scene.vec2(godot_scene.parse_value("Vector2( 1, -2.5 )")), (1.0, -2.5))
        self.assertEqual(godot_scene.parse_value('{"a": [1, 2], "b": &"x"}'), {"a": [1, 2], "b": "x"})

    def test_defold_text_protobuf_with_embedded_data(self):
        msg = defold_scene.parse_proto('a { id: "x" data: "b: \\"q\\"\\n" "c: 2\\n" }\nn: 1.5\n')
        inner = defold_scene.parse_proto(msg.get("a").get("data"))
        self.assertEqual((inner.get("b"), inner.get("c"), msg.get("n")), ("q", 2, 1.5))


class Status(Temp):
    def test_inventory_set_next_and_summary(self):
        path = os.path.join(self.tmp, "PORT-STATUS.md")
        code, _ = quiet(port_status.main, ["inventory", "defold", os.path.join(FIX, "defold-mini"), "--out", path])
        self.assertEqual(code, 0)
        meta, rows, _ = port_status.load(path)
        kinds = sorted({r["kind"] for r in rows})
        self.assertEqual(kinds, ["art", "behaviour", "input", "physics", "prefab", "scene", "script"])
        code, said = quiet(port_status.main, ["summary", "--file", path])
        self.assertEqual(code, 1)
        self.assertIn("NOT COMPLETE", said)
        code, said = quiet(port_status.main, ["set", rows[0]["id"], "verified", "--file", path])
        self.assertEqual(code, 2)  # verified needs the check that proves it
        for r in rows[:-1]:
            quiet(port_status.main, ["set", r["id"], "verified", "--by", "a test", "--file", path])
        code, said = quiet(port_status.main, ["next", "--file", path])
        self.assertIn(rows[-1]["id"], said)
        quiet(port_status.main, ["set", rows[-1]["id"], "blocked: no such engine feature", "--file", path])
        code, said = quiet(port_status.main, ["summary", "--file", path])
        self.assertEqual(code, 3)
        quiet(port_status.main, ["set", rows[-1]["id"], "verified", "--by", "a test", "--file", path])
        code, said = quiet(port_status.main, ["summary", "--file", path])
        self.assertEqual(code, 0)
        self.assertIn("COMPLETE", said)
        # A second inventory keeps every status already written.
        quiet(port_status.main, ["inventory", "defold", os.path.join(FIX, "defold-mini"), "--out", path])
        _, again, _ = port_status.load(path)
        self.assertTrue(all(r["status"] == "verified" for r in again))

    def test_credentials_are_listed_never_opened(self):
        src = os.path.join(self.tmp, "proj")
        os.makedirs(os.path.join(src, "Assets"))
        with open(os.path.join(src, "Assets", "google-services.json"), "w") as f:
            f.write("SECRET")
        self.assertEqual(port_status.read(src, "Assets/google-services.json"), "")
        _, facts = port_status.inventory("unity", src)
        self.assertTrue(any("never opened" in f for f in facts))


class Expect(unittest.TestCase):
    def test_comparisons_and_paths(self):
        state = {"main.luau": {"coins": 2, "x": 11.66, "list": [5, 6]}}
        self.assertEqual(port_expect.lookup(state, "main.luau.coins"), 2)
        self.assertEqual(port_expect.lookup(state, "main.luau.list.1"), 6)
        self.assertTrue(port_expect.holds(11.66, "~11.67"))
        self.assertTrue(port_expect.holds(3, ">2"))
        self.assertFalse(port_expect.holds(2, ">2"))
        self.assertTrue(port_expect.holds(True, True))


class Models(Temp):
    def test_gltf_is_copied_and_no_blender_says_what_to_do(self):
        src = os.path.join(self.tmp, "a.glb")
        with open(src, "wb") as f:
            f.write(b"glTF")
        code, _ = quiet(models.main, [src, os.path.join(self.tmp, "out", "a.glb")])
        self.assertEqual(code, 0)
        fbx = os.path.join(self.tmp, "a.fbx")
        with open(fbx, "wb") as f:
            f.write(b"Kaydara")
        found = models.find_blender
        models.find_blender = lambda given=None: None
        try:
            code, said = quiet(models.main, [fbx, os.path.join(self.tmp, "a.glb")])
        finally:
            models.find_blender = found
        self.assertEqual(code, 3)
        self.assertIn("export the model as glTF", said)


if __name__ == "__main__":
    unittest.main()
