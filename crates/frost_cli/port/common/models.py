#!/usr/bin/env python3
"""Make a model Coldwave reads (.glb) from one it does not (.fbx, .obj, .dae, .blend).

    python3 -I models.py SOURCE.fbx OUT.glb [--blender PATH]

glTF (.glb, .gltf) needs nothing: Coldwave reads it as it is. Anything else goes through
Blender with no window (`Blender -b --factory-startup`), when Blender is installed: on
the PATH as `blender`, at /Applications/Blender.app on a Mac, named by --blender or by
the BLENDER environment variable. Without Blender this prints what to do instead and
exits 3; it never downloads or installs anything.
"""
import argparse
import os
import shutil
import subprocess
import sys

SCRIPT = r'''
import bpy, sys
src, out = sys.argv[sys.argv.index("--") + 1:][:2]
bpy.ops.wm.read_factory_settings(use_empty=True)
low = src.lower()
if low.endswith(".fbx"):
    bpy.ops.import_scene.fbx(filepath=src)
elif low.endswith(".obj"):
    try:
        bpy.ops.wm.obj_import(filepath=src)
    except AttributeError:
        bpy.ops.import_scene.obj(filepath=src)
elif low.endswith(".dae"):
    bpy.ops.wm.collada_import(filepath=src)
elif low.endswith(".blend"):
    bpy.ops.wm.open_mainfile(filepath=src)
else:
    raise SystemExit("models.py: cannot read " + src)
bpy.ops.export_scene.gltf(filepath=out, export_format="GLB", export_yup=True, export_apply=True)
'''


def find_blender(given=None):
    for c in (given, os.environ.get("BLENDER"), shutil.which("blender"), shutil.which("Blender"),
              "/Applications/Blender.app/Contents/MacOS/Blender",
              os.path.expanduser("~/Applications/Blender.app/Contents/MacOS/Blender")):
        if c and os.path.isfile(c) and os.access(c, os.X_OK):
            return c
    return None


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("source")
    ap.add_argument("out")
    ap.add_argument("--blender", default=None)
    args = ap.parse_args(argv)
    src = os.path.abspath(args.source)
    out = os.path.abspath(args.out)
    if not os.path.isfile(src):
        print("models.py: no file %s" % src, file=sys.stderr)
        return 2
    if src.lower().endswith((".glb", ".gltf")):
        os.makedirs(os.path.dirname(out), exist_ok=True)
        shutil.copyfile(src, out)
        print("copied %s: glTF needs no conversion (a .gltf may name .bin and pictures beside it: copy them too)" % args.source)
        return 0
    blender = find_blender(args.blender)
    if blender is None:
        print("models.py: Blender is not installed, so %s cannot be converted here.\n"
              "Do one of these, then run `frost check` again:\n"
              "  - export the model as glTF 2.0 (.glb) from the tool it was made in "
              "(Unity: the glTFast or FBX Exporter package; Godot: Scene > Export As > glTF; "
              "Unreal: File > Export Selected > .gltf);\n"
              "  - install Blender yourself and run this again (or pass --blender PATH)." % args.source, file=sys.stderr)
        return 3
    os.makedirs(os.path.dirname(out), exist_ok=True)
    cmd = [blender, "-b", "--factory-startup", "--python-expr", SCRIPT, "--", src, out]
    res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if res.returncode != 0 or not os.path.isfile(out):
        print(res.stdout[-3000:], file=sys.stderr)
        print("models.py: Blender could not convert %s" % args.source, file=sys.stderr)
        return 1
    print("wrote %s from %s with %s" % (args.out, args.source, blender))
    return 0


if __name__ == "__main__":
    sys.exit(main())
